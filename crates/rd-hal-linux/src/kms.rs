//! The screen through DRM/KMS, with two buffers: draw into the hidden one, then flip to it.

use drm::Device as BasicDevice;
use drm::buffer::{Buffer, DrmFourcc};
use drm::control::dumbbuffer::DumbBuffer;
use drm::control::{Device, Event, ModeTypeFlags, PageFlipFlags, connector, crtc, framebuffer};
use rd_hal::{DisplayHal, Image};
use rd_interfaces::display::DisplayInfo;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::{AsFd, BorrowedFd};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

struct Card(File);

impl AsFd for Card {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

impl BasicDevice for Card {}
impl Device for Card {}

struct Surface {
    buffer: DumbBuffer,
    framebuffer: framebuffer::Handle,
}

struct State {
    background: u32,
    image: Option<Image>,
    /// Where the pointer is, once it has moved, scaled to the full `u16` range.
    pointer: Option<(u16, u16)>,
    surfaces: [Surface; 2],
    /// Index of the surface being shown.
    front: usize,
}

/// One connected screen at its preferred mode. Opening it takes control of the display,
/// which lasts, with the buffers, until the process exits.
pub struct Kms {
    card: Card,
    crtc: crtc::Handle,
    info: DisplayInfo,
    state: Mutex<State>,
}

fn missing(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, what)
}

impl Kms {
    pub const DEVICE: &str = "/dev/dri/card0";

    pub fn open(device: impl AsRef<Path>) -> io::Result<Self> {
        let card = Card(OpenOptions::new().read(true).write(true).open(device)?);
        let resources = card.resource_handles()?;
        let connector = resources
            .connectors()
            .iter()
            .filter_map(|&handle| card.get_connector(handle, true).ok())
            .find(|c| c.state() == connector::State::Connected)
            .ok_or_else(|| missing("no connected screen"))?;
        let mode = *connector
            .modes()
            .iter()
            .find(|m| m.mode_type().contains(ModeTypeFlags::PREFERRED))
            .or_else(|| connector.modes().first())
            .ok_or_else(|| missing("the screen has no modes"))?;
        let crtc = connector
            .encoders()
            .iter()
            .filter_map(|&handle| card.get_encoder(handle).ok())
            .find_map(|e| resources.filter_crtcs(e.possible_crtcs()).first().copied())
            .ok_or_else(|| missing("no display controller for the screen"))?;

        let (width, height) = mode.size();
        let size = (u32::from(width), u32::from(height));
        let surface = || -> io::Result<Surface> {
            let mut buffer = card.create_dumb_buffer(size, DrmFourcc::Xrgb8888, 32)?;
            card.map_dumb_buffer(&mut buffer)?.fill(0);
            let framebuffer = card.add_framebuffer(&buffer, 24, 32)?;
            Ok(Surface {
                buffer,
                framebuffer,
            })
        };
        let surfaces = [surface()?, surface()?];
        card.set_crtc(
            crtc,
            Some(surfaces[0].framebuffer),
            (0, 0),
            &[connector.handle()],
            Some(mode),
        )?;

        let info = DisplayInfo {
            width: size.0,
            height: size.1,
            bits_per_pixel: 32,
            stride: surfaces[0].buffer.pitch(),
        };
        Ok(Self {
            card,
            crtc,
            info,
            state: Mutex::new(State {
                background: 0,
                image: None,
                pointer: None,
                surfaces,
                front: 0,
            }),
        })
    }

    /// Changes what is on screen, then draws a whole frame and shows it at the next vertical
    /// blank. Buffers hold stale frames, so everything is drawn every time.
    fn update(&self, change: impl FnOnce(&mut State)) -> io::Result<()> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        change(&mut state);
        let back = 1 - state.front;
        let State {
            background,
            image,
            pointer,
            surfaces,
            ..
        } = &mut *state;
        let surface = &mut surfaces[back];
        {
            let mut frame = self.card.map_dumb_buffer(&mut surface.buffer)?;
            paint(&mut frame, self.info, *background);
            if let Some(image) = image {
                blit(&mut frame, self.info, image);
            }
            if let Some((x, y)) = *pointer {
                draw_cursor(
                    &mut frame,
                    self.info,
                    to_pixel(x, self.info.width),
                    to_pixel(y, self.info.height),
                );
            }
        }
        self.card
            .page_flip(self.crtc, surface.framebuffer, PageFlipFlags::EVENT, None)?;
        // The old front buffer is free to draw on only once the flip has happened.
        while !self
            .card
            .receive_events()?
            .any(|e| matches!(e, Event::PageFlip(_)))
        {}
        state.front = back;
        Ok(())
    }
}

/// Copies the part of the image that is on screen.
fn blit(frame: &mut [u8], info: DisplayInfo, image: &Image) {
    let columns = image.width.min(info.width.saturating_sub(image.x)) as usize;
    let rows = image.height.min(info.height.saturating_sub(image.y));
    if columns == 0 {
        return;
    }
    let source = image.pixels.chunks_exact(image.width as usize * 4);
    for (row, line) in (image.y..image.y + rows).zip(source) {
        let at = row as usize * info.stride as usize + image.x as usize * 4;
        frame[at..at + columns * 4].copy_from_slice(&line[..columns * 4]);
    }
}

/// The nearest pixel to a position scaled to the full `u16` range.
fn to_pixel(position: u16, size: u32) -> u32 {
    let max = u64::from(u16::MAX);
    ((u64::from(position) * u64::from(size.saturating_sub(1)) + max / 2) / max) as u32
}

/// `X` is black, `.` is white. The top left corner is the point that clicks.
const CURSOR: [&[u8]; 17] = [
    b"X",
    b"XX",
    b"X.X",
    b"X..X",
    b"X...X",
    b"X....X",
    b"X.....X",
    b"X......X",
    b"X.......X",
    b"X........X",
    b"X.....XXXXX",
    b"X..X..X",
    b"X.X X..X",
    b"XX  X..X",
    b"X    X..X",
    b"     X..X",
    b"      XX",
];

fn draw_cursor(frame: &mut [u8], info: DisplayInfo, x: u32, y: u32) {
    for (dy, line) in (0..).zip(CURSOR) {
        for (dx, &shade) in (0..).zip(line) {
            let (column, row) = (x + dx, y + dy);
            if shade == b' ' || column >= info.width || row >= info.height {
                continue;
            }
            let colour: u32 = if shade == b'X' { 0 } else { 0x00FF_FFFF };
            let at = (row * info.stride + column * 4) as usize;
            frame[at..at + 4].copy_from_slice(&colour.to_le_bytes());
        }
    }
}

fn paint(frame: &mut [u8], info: DisplayInfo, rgb: u32) {
    let pixel = rgb.to_le_bytes();
    for row in frame.chunks_exact_mut(info.stride as usize) {
        for target in row[..info.width as usize * 4].chunks_exact_mut(4) {
            target.copy_from_slice(&pixel);
        }
    }
}

impl DisplayHal for Kms {
    fn info(&self) -> io::Result<DisplayInfo> {
        Ok(self.info)
    }

    fn fill(&self, rgb: u32) -> io::Result<()> {
        self.update(|state| state.background = rgb)
    }

    fn show(&self, image: Image) -> io::Result<()> {
        let length = u64::from(image.width) * u64::from(image.height) * 4;
        if image.width == 0 || image.pixels.len() as u64 != length {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.update(|state| state.image = Some(image))
    }

    fn move_pointer(&self, x: u16, y: u16) -> io::Result<()> {
        self.update(|state| state.pointer = Some((x, y)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn painting_leaves_row_padding_alone() {
        let info = DisplayInfo {
            width: 2,
            height: 2,
            bits_per_pixel: 32,
            stride: 12,
        };
        let mut frame = [9; 24];
        paint(&mut frame, info, 0x0011_2233);
        let row = [0x33, 0x22, 0x11, 0, 0x33, 0x22, 0x11, 0, 9, 9, 9, 9];
        assert_eq!(frame.to_vec(), row.repeat(2));
    }

    #[test]
    fn the_cursor_is_clipped_at_the_edges() {
        let info = DisplayInfo {
            width: 2,
            height: 2,
            bits_per_pixel: 32,
            stride: 8,
        };
        let mut frame = [9; 16];
        draw_cursor(&mut frame, info, 1, 1);
        assert_eq!(frame[..12], [9; 12]);
        assert_eq!(frame[12..], [0; 4]);
        assert_eq!(to_pixel(u16::MAX, 1280), 1279);
        assert_eq!(to_pixel(0, 1280), 0);
    }

    #[test]
    fn images_are_clipped() {
        let info = DisplayInfo {
            width: 2,
            height: 2,
            bits_per_pixel: 32,
            stride: 8,
        };
        let image = |x, y| Image {
            x,
            y,
            width: 2,
            height: 2,
            pixels: vec![1; 16],
        };
        let mut frame = [0; 16];
        blit(&mut frame, info, &image(1, 1));
        assert_eq!(frame[..12], [0; 12]);
        assert_eq!(frame[12..], [1; 4]);
        blit(&mut frame, info, &image(5, 0));
        assert_eq!(frame[..12], [0; 12]);
    }
}
