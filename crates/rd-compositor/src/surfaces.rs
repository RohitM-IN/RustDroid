//! Surfaces: creating them, filling them, taking them away and composing the screen.

use crate::{APP_SURFACES, Manager, Owner, SURFACES, SURFACES_PER_APP, SURFACES_PER_USER, Surface};
use rd_hal::{Effect, Frame, Layer};
use rd_interfaces::ids;
use rd_interfaces::window::Placement;
use rd_ipc_core::CallError;
use std::sync::Arc;

/// A window's pixels, and its width and height.
pub type Picture = (Arc<Vec<u8>>, (u32, u32));

impl Manager {
    pub fn create(&mut self, owner: Owner, at: Placement) -> Result<u32, CallError> {
        let (width, height) = self.screen;
        let fits = (1..=width).contains(&at.width)
            && (1..=height).contains(&at.height)
            && at.x < width
            && at.y < height;
        if !fits {
            return Err(CallError::InvalidArguments);
        }
        let held = self.surfaces.iter().filter(|s| s.owner.uid == owner.uid);
        let app = !ids::is_system(owner.uid);
        let limit = if app {
            SURFACES_PER_APP
        } else {
            SURFACES_PER_USER
        };
        let apps_full = app
            && self
                .surfaces
                .iter()
                .filter(|s| !ids::is_system(s.owner.uid))
                .count()
                >= APP_SURFACES;
        if held.count() >= limit || self.surfaces.len() >= SURFACES || apps_full {
            return Err(CallError::Failed("too many surfaces".into()));
        }
        self.last_id += 1;
        let surface = Surface {
            id: self.last_id,
            owner,
            at,
            pixels: None,
            shift: 0,
        };
        self.surfaces.push(surface);
        self.restack();
        self.events.entry(owner).or_default();
        // Nothing typed or held reaches what the lock screen covers.
        if Some(owner.uid) == self.lock {
            self.focus_on(Some(self.last_id));
            (self.grab, self.edge) = (None, None);
        }
        Ok(self.last_id)
    }

    /// Only the owner may touch a surface. Others are told it does not exist.
    pub(crate) fn owned(&mut self, owner: Owner, id: u32) -> Result<&mut Surface, CallError> {
        self.surfaces
            .iter_mut()
            .find(|s| s.id == id && s.owner == owner)
            .ok_or_else(|| CallError::Failed("no such surface".into()))
    }

    /// The size a buffer committed to this surface must have.
    pub fn size(&mut self, owner: Owner, id: u32) -> Result<(u32, u32), CallError> {
        let at = self.owned(owner, id)?.at;
        Ok((at.width, at.height))
    }

    /// Replaces an area of a surface. `pixels` are the rows of that area alone.
    pub fn commit(
        &mut self,
        owner: Owner,
        id: u32,
        area: Placement,
        pixels: Vec<u8>,
    ) -> Result<(), CallError> {
        let surface = self.owned(owner, id)?;
        let at = surface.at;
        let whole = Placement { x: 0, y: 0, ..at };
        let length = u64::from(area.width) * u64::from(area.height) * 4;
        if area.intersect(&whole) != Some(area) || pixels.len() as u64 != length {
            return Err(CallError::InvalidArguments);
        }
        let first = surface.pixels.is_none();
        let uid = surface.owner.uid;
        if area == whole {
            surface.pixels = Some(Arc::new(pixels));
        } else {
            // The first commit must be of the whole surface.
            let Some(current) = surface.pixels.as_mut() else {
                return Err(CallError::InvalidArguments);
            };
            // Copies only if the frame being drawn still holds the old pixels.
            let current = Arc::make_mut(current);
            let row = area.width as usize * 4;
            for (y, line) in (area.y..).zip(pixels.chunks_exact(row)) {
                let start = (y as usize * at.width as usize + area.x as usize) * 4;
                current[start..start + row].copy_from_slice(line);
            }
        }
        self.damage.push(Placement {
            x: at.x.saturating_add(area.x),
            y: at.y.saturating_add(area.y),
            ..area
        });
        if first && self.shown(uid) {
            self.transition(id, false);
        }
        Ok(())
    }

    /// Sets how bright the screen is, in percent. Returns whether that changed it.
    pub fn set_brightness(&mut self, percent: u8) -> bool {
        // Never quite dark, so that the slider can be found again.
        let light = 40 + u32::from(percent.min(100)) * 215 / 100;
        let dim = (255 - light) as u8;
        if dim == self.dim {
            return false;
        }
        self.dim = dim;
        let (width, height) = self.screen;
        self.damage.push(Placement {
            x: 0,
            y: 0,
            width,
            height,
        });
        true
    }

    /// The pixels of the largest window a user has, whether shown or not, and its size.
    pub fn picture(&self, uid: u32) -> Option<Picture> {
        let mine = self.surfaces.iter().filter(|s| s.owner.uid == uid);
        let largest = mine
            .filter_map(|s| Some((s.pixels.as_ref()?, s.at)))
            .max_by_key(|(_, at)| u64::from(at.width) * u64::from(at.height))?;
        let (pixels, at) = largest;
        Some((Arc::clone(pixels), (at.width, at.height)))
    }

    pub fn destroy(&mut self, owner: Owner, id: u32) -> Result<(), CallError> {
        self.owned(owner, id)?;
        self.remove(|s| s.id == id);
        Ok(())
    }

    pub(crate) fn remove(&mut self, gone: impl Fn(&Surface) -> bool) -> bool {
        let before = self.surfaces.len();
        let uncovered = self.surfaces.iter().filter(|s| gone(s)).map(|s| s.at);
        self.damage.extend(uncovered);
        self.surfaces.retain(|s| !gone(s));
        let exists = |id: &u32| self.surfaces.iter().any(|s| s.id == *id);
        self.focus = self.focus.filter(exists);
        self.grab = self.grab.filter(exists);
        self.wanting.retain(|id, _| exists(id));
        let keys = self.update_keyboard();
        keys || self.surfaces.len() != before
    }

    /// Forgets clients that have exited. Returns whether the screen changed.
    pub fn retain_clients(&mut self, alive: impl Fn(Owner) -> bool) -> bool {
        self.events.retain(|&owner, _| alive(owner));
        self.remove(|s| !alive(s.owner))
    }

    /// Everything on screen now, and what changed since the last call. Cheap: pixels are
    /// shared, not copied.
    pub fn frame(&mut self) -> Frame {
        Frame {
            damage: std::mem::take(&mut self.damage),
            ..self.all()
        }
    }

    /// Everything on screen now, with nothing said of what changed.
    pub fn all(&self) -> Frame {
        Frame {
            damage: Vec::new(),
            background: self.background,
            dim: self.dim,
            layers: self
                .surfaces
                .iter()
                // What is closing is still seen, though nothing reaches it.
                .filter(|s| {
                    self.shown(s.owner.uid) || self.transitions.iter().any(|t| t.surface == s.id)
                })
                .filter_map(|s| {
                    let moving = self.transitions.iter().find(|t| t.surface == s.id);
                    let effect = moving
                        .map(|t| t.effect())
                        .or_else(|| self.lifted(s.owner.uid).map(|pose| pose.effect(255)))
                        .or((s.shift != 0).then_some(Effect {
                            opacity: 255,
                            scale: 1000,
                            right: 0,
                            down: s.shift,
                        }));
                    s.pixels.as_ref().map(|pixels| Layer {
                        effect,
                        x: s.at.x,
                        y: s.at.y,
                        width: s.at.width,
                        height: s.at.height,
                        pixels: Arc::clone(pixels),
                        // Only the system may be seen through: an application could otherwise
                        // pass its own picture off as part of another. That is the dialog, the
                        // keyboard, and what the system bar shows narrower than the screen (the
                        // volume); the rest of its surfaces are solid.
                        blend: [self.dialog, self.keyboard].contains(&Some(s.owner.uid))
                            || (Some(s.owner.uid) == self.bar && s.at.width < self.screen.0),
                    })
                })
                .collect(),
            pointer: self.pointer.filter(|_| !self.touching),
        }
    }
}
