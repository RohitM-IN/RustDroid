//! What a finger and the buttons do.

use crate::book::Book;
use crate::sketch::{Fit, Sheet, Stroke, encode};
use crate::view;
use rd_sdk::Device;
use rd_sdk::design::{App, Page, Point};
use std::cell::RefCell;
use std::rc::Rc;

/// What can be chosen on the screen.
#[derive(Clone, Copy)]
pub enum Message {
    /// A finger on the paper went from one point to another.
    Draw(Point, Point),
    Lift,
    /// By its place among the colours.
    Colour(usize),
    Brush(usize),
    Eraser,
    Undo,
    Redo,
    Menu,
    CloseMenu,
    New,
    Export,
    Clear,
    Gallery,
    CloseGallery,
    Open(u32),
}

/// One of the drawings in the gallery.
pub struct Kept {
    pub number: u32,
    pub strokes: Rc<Vec<Stroke>>,
    /// Changes when the drawing does.
    pub key: Vec<u8>,
}

#[derive(Clone)]
pub struct Sketch {
    pub book: Rc<RefCell<Book>>,
    pub sheet: Rc<RefCell<Sheet>>,
    /// Goes up with every choice. The drawing is not copied to see whether it changed.
    revision: u64,
    /// A finger is drawing.
    in_stroke: bool,
    pub menu: bool,
    pub gallery: Option<Rc<Vec<Kept>>>,
}

impl PartialEq for Sketch {
    fn eq(&self, other: &Self) -> bool {
        self.revision == other.revision
    }
}

impl Sketch {
    pub fn new(book: Book) -> Self {
        Self {
            book: Rc::new(RefCell::new(book)),
            sheet: Rc::default(),
            revision: 0,
            in_stroke: false,
            menu: false,
            gallery: None,
        }
    }

    fn strokes_changed(&self) {
        let book = self.book.borrow();
        book.save();
        println!("[SKETCH] strokes: {}", book.drawing.strokes.len());
    }

    fn draw_to(&mut self, from: Point, to: Point) {
        let fit = Fit::new(to.width, to.height);
        let mut book = self.book.borrow_mut();
        if !self.in_stroke {
            // Beside the paper draws nothing.
            if !fit.holds((from.x, from.y)) {
                return;
            }
            book.drawing.begin(fit.on_paper((from.x, from.y)));
            self.in_stroke = true;
        }
        book.drawing.extend(fit.on_paper((to.x, to.y)));
    }

    fn open_gallery(&mut self) {
        let book = self.book.borrow();
        let kept: Vec<Kept> = book
            .numbers()
            .into_iter()
            .map(|number| {
                let strokes = book.read(number);
                Kept {
                    number,
                    key: encode(&strokes),
                    strokes: Rc::new(strokes),
                }
            })
            .collect();
        println!("[SKETCH] gallery: {}", kept.len());
        self.gallery = Some(Rc::new(kept));
    }
}

impl App for Sketch {
    type Msg = Message;

    fn page(&self) -> Page<Message> {
        match &self.gallery {
            Some(kept) => view::gallery(kept),
            None => view::drawing(self),
        }
    }

    fn start(&mut self, _device: &mut Device) {
        println!("[SKETCH] opened");
    }

    fn update(&mut self, message: Message, _device: &mut Device) {
        self.revision += 1;
        self.menu = false;
        match message {
            Message::Draw(from, to) => self.draw_to(from, to),
            Message::Lift => {
                if std::mem::take(&mut self.in_stroke) {
                    self.strokes_changed();
                }
            }
            Message::Colour(colour) => {
                let drawing = &mut self.book.borrow_mut().drawing;
                (drawing.colour, drawing.erasing) = (colour, false);
            }
            Message::Brush(brush) => self.book.borrow_mut().drawing.brush = brush,
            Message::Eraser => {
                let drawing = &mut self.book.borrow_mut().drawing;
                drawing.erasing = !drawing.erasing;
            }
            Message::Undo => {
                self.book.borrow_mut().drawing.undo();
                self.strokes_changed();
            }
            Message::Redo => {
                self.book.borrow_mut().drawing.redo();
                self.strokes_changed();
            }
            Message::Clear => {
                self.book.borrow_mut().drawing.show(Vec::new());
                self.strokes_changed();
            }
            Message::Menu => self.menu = true,
            Message::CloseMenu => {}
            Message::Export => self.book.borrow().export(),
            Message::New => {
                self.book.borrow_mut().another();
                self.gallery = None;
                self.strokes_changed();
            }
            Message::Gallery => self.open_gallery(),
            Message::CloseGallery => self.gallery = None,
            Message::Open(number) => {
                self.book.borrow_mut().take(number);
                self.gallery = None;
                self.strokes_changed();
            }
        }
    }

    fn visibility(&mut self, visible: bool, _device: &mut Device) {
        self.in_stroke = false;
        println!("[SKETCH] visible: {visible}");
    }
}
