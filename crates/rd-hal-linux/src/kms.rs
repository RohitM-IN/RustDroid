//! The screen through DRM/KMS, with two buffers: draw into the hidden one, then flip to it.

use drm::Device as BasicDevice;
use drm::buffer::{Buffer, DrmFourcc};
use drm::control::dumbbuffer::DumbBuffer;
use drm::control::{Device, Event, ModeTypeFlags, PageFlipFlags, connector, crtc, framebuffer};
use rd_hal::DisplayHal;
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
            state: Mutex::new(State { surfaces, front: 0 }),
        })
    }

    /// Draws a whole frame and shows it at the next vertical blank. `draw` receives
    /// XRGB8888 pixels in rows of [`DisplayInfo::stride`] bytes, holding stale contents.
    pub fn present(&self, draw: impl FnOnce(&mut [u8])) -> io::Result<()> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let back = 1 - state.front;
        let surface = &mut state.surfaces[back];
        draw(&mut self.card.map_dumb_buffer(&mut surface.buffer)?);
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
        self.present(|frame| paint(frame, self.info, rgb))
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
}
