//! Sketch: a drawing application. It is an installed package: the application manager starts
//! it, and the system bar takes the user home from it.

mod app;
mod book;
mod sketch;
mod view;

fn main() {
    let book = book::Book::open();
    rd_sdk::design::run(app::Sketch::new(book))
}
