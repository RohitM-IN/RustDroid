//! A tree of views that something else lays out, such as a renderer from another toolkit. It
//! says what each view is and where, and changes the tree one step at a time: create, update,
//! insert, remove and delete, as React Native's Fabric does. Applications written in Rust use
//! [`crate::design`] instead, which decides where things go.
//!
//! An application holds a [`Views`], draws it in [`crate::App::draw`] and asks [`Views::hit`]
//! which view a touch landed on.

use crate::Rect;
use std::collections::HashMap;

mod kind;
mod shown;
#[cfg(test)]
mod tests;

pub use kind::{Error, Kind, ROOT, Tag};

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
}
