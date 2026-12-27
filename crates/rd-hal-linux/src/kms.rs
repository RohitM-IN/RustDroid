//! The screen through DRM/KMS, with two buffers: draw into the hidden one, then flip to it.

use drm::Device as BasicDevice;
use drm::buffer::{Buffer, DrmFourcc};
use drm::control::dumbbuffer::DumbBuffer;
use drm::control::{Device, Event, ModeTypeFlags, PageFlipFlags, connector, crtc, framebuffer};
use rd_hal::{DisplayHal, DisplayInfo, Frame, Layer};
use rd_interfaces::window::Placement;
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
    surfaces: [Surface; 2],
    /// Index of the surface being shown.
    front: usize,
    /// What the last frame changed: the hidden buffer has not seen it yet.
    previous: Vec<Placement>,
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
            stride: surfaces[0].buffer.pitch(),
        };
        // Neither buffer has been drawn yet.
        let previous = vec![screen(info)];
        Ok(Self {
            card,
            crtc,
            info,
            state: Mutex::new(State {
                surfaces,
                front: 0,
                previous,
            }),
        })
    }
}

fn screen(info: DisplayInfo) -> Placement {
    Placement {
        x: 0,
        y: 0,
        width: info.width,
        height: info.height,
    }
}

/// Fills an area of the screen with one colour.
fn paint(frame: &mut [u8], info: DisplayInfo, area: Placement, rgb: u32) {
    let Some(area) = area.intersect(&screen(info)) else {
        return;
    };
    let pixel = rgb.to_le_bytes();
    let rows = frame.chunks_exact_mut(info.stride as usize);
    for row in rows.skip(area.y as usize).take(area.height as usize) {
        let start = area.x as usize * 4;
        for target in row[start..start + area.width as usize * 4].chunks_exact_mut(4) {
            target.copy_from_slice(&pixel);
        }
    }
}

/// Whether every pixel of `area` is within the layer.
fn covers(layer: &Layer, area: Placement) -> bool {
    let at = Placement {
        x: layer.x,
        y: layer.y,
        width: layer.width,
        height: layer.height,
    };
    let whole = u64::from(layer.width) * u64::from(layer.height) * 4;
    layer.pixels.len() as u64 == whole && at.intersect(&area) == Some(area)
}

/// Copies the part of the layer that is on screen and inside `area`.
fn blit(frame: &mut [u8], info: DisplayInfo, area: Placement, layer: &Layer) {
    let at = Placement {
        x: layer.x,
        y: layer.y,
        width: layer.width,
        height: layer.height,
    };
    let Some(shared) = area.intersect(&screen(info)).and_then(|a| a.intersect(&at)) else {
        return;
    };
    let length = shared.width as usize * 4;
    for y in shared.y..shared.y + shared.height {
        let from =
            ((y - layer.y) as usize * layer.width as usize + (shared.x - layer.x) as usize) * 4;
        let to = y as usize * info.stride as usize + shared.x as usize * 4;
        let (under, over) = (
            &mut frame[to..to + length],
            &layer.pixels[from..from + length],
        );
        if layer.blend {
            mix(under, over);
        } else {
            under.copy_from_slice(over);
        }
    }
}

/// Lays translucent pixels over opaque ones.
fn mix(under: &mut [u8], over: &[u8]) {
    for (target, pixel) in under.chunks_exact_mut(4).zip(over.chunks_exact(4)) {
        let alpha = u32::from(pixel[3]);
        for (t, &p) in target.iter_mut().zip(&pixel[..3]) {
            *t = ((u32::from(p) * alpha + u32::from(*t) * (255 - alpha) + 127) / 255) as u8;
        }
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

impl DisplayHal for Kms {
    fn info(&self) -> io::Result<DisplayInfo> {
        Ok(self.info)
    }

    /// Shown at the next vertical blank. The hidden buffer is two frames old, so the areas
    /// changed by this frame and the one before are drawn.
    fn present(&self, frame: &Frame) -> io::Result<()> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let back = 1 - state.front;
        let state = &mut *state;
        let surface = &mut state.surfaces[back];
        {
            let mut pixels = self.card.map_dumb_buffer(&mut surface.buffer)?;
            // What changed both times is drawn once.
            let before = state.previous.iter().filter(|a| !frame.damage.contains(a));
            for &area in before.chain(&frame.damage) {
                // The background is not seen under a layer that hides the whole area.
                let hidden = frame.layers.iter().any(|l| !l.blend && covers(l, area));
                if !hidden {
                    paint(&mut pixels, self.info, area, frame.background);
                }
                for layer in &frame.layers {
                    let length = u64::from(layer.width) * u64::from(layer.height) * 4;
                    if layer.pixels.len() as u64 == length {
                        blit(&mut pixels, self.info, area, layer);
                    }
                }
            }
            if let Some((x, y)) = frame.pointer {
                let x = to_pixel(x, self.info.width);
                let y = to_pixel(y, self.info.height);
                draw_cursor(&mut pixels, self.info, x, y);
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
        state.previous.clone_from(&frame.damage);
        Ok(())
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
            stride: 12,
        };
        let mut frame = [9; 24];
        paint(&mut frame, info, screen(info), 0x0011_2233);
        let row = [0x33, 0x22, 0x11, 0, 0x33, 0x22, 0x11, 0, 9, 9, 9, 9];
        assert_eq!(frame.to_vec(), row.repeat(2));
    }

    #[test]
    fn the_cursor_is_clipped_at_the_edges() {
        let info = DisplayInfo {
            width: 2,
            height: 2,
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
    fn layers_are_clipped() {
        let info = DisplayInfo {
            width: 2,
            height: 2,
            stride: 8,
        };
        let layer = |x, y| Layer {
            x,
            y,
            width: 2,
            height: 2,
            pixels: vec![1; 16].into(),
            blend: false,
        };
        let mut frame = [0; 16];
        blit(&mut frame, info, screen(info), &layer(1, 1));
        assert_eq!(frame[..12], [0; 12]);
        assert_eq!(frame[12..], [1; 4]);
        blit(&mut frame, info, screen(info), &layer(5, 0));
        assert_eq!(frame[..12], [0; 12]);

        // Only the damaged pixel is copied.
        let mut frame = [0; 16];
        let corner = Placement {
            x: 1,
            y: 0,
            width: 1,
            height: 1,
        };
        blit(&mut frame, info, corner, &layer(0, 0));
        assert_eq!(frame[4..8], [1; 4]);
        assert_eq!(frame.iter().filter(|&&b| b != 0).count(), 4);
    }

    #[test]
    fn translucent_layers_show_what_is_beneath() {
        let mut under = [200, 200, 200, 0].repeat(3);
        mix(&mut under, &[0, 0, 0, 0, 0, 0, 0, 255, 0, 0, 0, 128]);
        assert_eq!(under, [200, 200, 200, 0, 0, 0, 0, 0, 100, 100, 100, 0]);
    }
}
