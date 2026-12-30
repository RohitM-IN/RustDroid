//! A tree of views that something else lays out, such as a renderer from another toolkit. It
//! says what each view is and where, and changes the tree one step at a time: create, update,
//! insert, remove and delete, as React Native's Fabric does. Applications written in Rust use
//! [`crate::design`] instead, which decides where things go.
//!
//! An application holds a [`Views`], draws it in [`crate::App::draw`] and asks [`Views::hit`]
//! which view a touch landed on.

use crate::{Canvas, Fonts, Rect};
use std::collections::HashMap;

/// What a view is known by. Its maker chooses it.
pub type Tag = u32;

/// The view that is there from the start, and holds all that is shown.
pub const ROOT: Tag = 0;

/// What a view shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// A box, which shows nothing of its own without a colour.
    Box { colour: Option<u32>, radius: u32 },
    /// Text from the top left, a line for each line of it. The maker measures and breaks it.
    Text {
        text: String,
        size: f32,
        colour: u32,
        strong: bool,
    },
}

/// Why a change was not made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// There is no view by that tag.
    Unknown(Tag),
    /// There is one already.
    Taken(Tag),
    /// It is held by another view, or would come to hold itself.
    Held(Tag),
    /// The view named does not hold it.
    NotHeld(Tag),
}

#[derive(Debug, Clone, PartialEq)]
struct View {
    kind: Kind,
    /// Within the view that holds it.
    frame: Rect,
    parent: Option<Tag>,
    /// From the one underneath to the one on top.
    children: Vec<Tag>,
}

impl View {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            frame: Rect::new(0, 0, 0, 0),
            parent: None,
            children: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Views {
    views: HashMap<Tag, View>,
}

impl Default for Views {
    fn default() -> Self {
        let root = View::new(Kind::Box {
            colour: None,
            radius: 0,
        });
        Self {
            views: HashMap::from([(ROOT, root)]),
        }
    }
}

impl Views {
    fn view(&mut self, tag: Tag) -> Result<&mut View, Error> {
        self.views.get_mut(&tag).ok_or(Error::Unknown(tag))
    }

    /// Makes a view, which is not shown until it is inserted.
    pub fn create(&mut self, tag: Tag, kind: Kind) -> Result<(), Error> {
        if self.views.contains_key(&tag) {
            return Err(Error::Taken(tag));
        }
        self.views.insert(tag, View::new(kind));
        Ok(())
    }

    pub fn update(&mut self, tag: Tag, kind: Kind) -> Result<(), Error> {
        self.view(tag)?.kind = kind;
        Ok(())
    }

    /// Says where a view is within the one that holds it.
    pub fn place(&mut self, tag: Tag, frame: Rect) -> Result<(), Error> {
        self.view(tag)?.frame = frame;
        Ok(())
    }

    /// Puts a view in another, `at` places from the one underneath.
    pub fn insert(&mut self, parent: Tag, child: Tag, at: usize) -> Result<(), Error> {
        if child == ROOT || self.view(child)?.parent.is_some() {
            return Err(Error::Held(child));
        }
        let mut above = Some(parent);
        while let Some(tag) = above {
            if tag == child {
                return Err(Error::Held(child));
            }
            above = self.view(tag)?.parent;
        }
        let children = &mut self.view(parent)?.children;
        children.insert(at.min(children.len()), child);
        self.view(child)?.parent = Some(parent);
        Ok(())
    }

    /// Takes a view out of the one holding it, to be inserted again or deleted.
    pub fn remove(&mut self, parent: Tag, child: Tag) -> Result<(), Error> {
        if self.view(child)?.parent != Some(parent) {
            return Err(Error::NotHeld(child));
        }
        self.view(parent)?.children.retain(|&tag| tag != child);
        self.view(child)?.parent = None;
        Ok(())
    }

    /// Ends a view that nothing holds. What it held is left to be deleted or inserted.
    pub fn delete(&mut self, tag: Tag) -> Result<(), Error> {
        if tag == ROOT || self.view(tag)?.parent.is_some() {
            return Err(Error::Held(tag));
        }
        for child in std::mem::take(&mut self.view(tag)?.children) {
            self.view(child)?.parent = None;
        }
        self.views.remove(&tag);
        Ok(())
    }

    /// Calls `seen` for each view shown, with where it is within `area`, those underneath
    /// first.
    fn walk(&self, area: Rect, seen: &mut dyn FnMut(Tag, &View, Rect)) {
        let mut left = vec![(ROOT, area.x, area.y)];
        while let Some((tag, x, y)) = left.pop() {
            let Some(view) = self.views.get(&tag) else {
                continue;
            };
            let at = if tag == ROOT {
                area
            } else {
                let frame = view.frame;
                Rect::new(x + frame.x, y + frame.y, frame.width, frame.height)
            };
            seen(tag, view, at);
            left.extend(view.children.iter().rev().map(|&tag| (tag, at.x, at.y)));
        }
    }

    /// The view on top at a point, of those within `area`.
    pub fn hit(&self, area: Rect, x: i32, y: i32) -> Option<Tag> {
        let mut top = None;
        self.walk(area, &mut |tag, _, at| {
            if at.contains(x, y) {
                top = Some(tag);
            }
        });
        top
    }

    /// Draws the views into `area`.
    pub fn draw(&self, canvas: &mut Canvas, fonts: &Fonts, area: Rect) {
        self.walk(area, &mut |_, view, at| match &view.kind {
            Kind::Box { colour, radius } => {
                if let Some(colour) = *colour {
                    canvas.round(at, *radius as f32, colour, 255);
                }
            }
            Kind::Text {
                text,
                size,
                colour,
                strong,
            } => {
                let font = if *strong {
                    &fonts.semibold
                } else {
                    &fonts.regular
                };
                let step = (size * 1.2) as u32;
                for (line, said) in (0u32..).zip(text.lines()) {
                    canvas.text(font, said, at.x, at.y + line * step, *size, *colour);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(0, 0, 100, 100);

    fn boxed() -> Kind {
        Kind::Box {
            colour: None,
            radius: 0,
        }
    }

    #[test]
    fn a_touch_lands_on_the_view_on_top() {
        let mut views = Views::default();
        for tag in [1, 2] {
            views.create(tag, boxed()).unwrap();
            views.place(tag, Rect::new(10, 10, 50, 50)).unwrap();
        }
        views.insert(ROOT, 1, 0).unwrap();
        views.insert(1, 2, 0).unwrap();
        assert_eq!(views.hit(AREA, 25, 25), Some(2));
        assert_eq!(views.hit(AREA, 15, 15), Some(1));
        assert_eq!(views.hit(AREA, 5, 5), Some(ROOT));
    }

    #[test]
    fn a_view_cannot_come_to_hold_itself() {
        let mut views = Views::default();
        views.create(1, boxed()).unwrap();
        views.create(2, boxed()).unwrap();
        views.insert(1, 2, 0).unwrap();
        assert_eq!(views.insert(2, 1, 0), Err(Error::Held(1)));
        assert_eq!(views.delete(2), Err(Error::Held(2)));
        views.remove(1, 2).unwrap();
        assert_eq!(views.delete(2), Ok(()));
    }
}
