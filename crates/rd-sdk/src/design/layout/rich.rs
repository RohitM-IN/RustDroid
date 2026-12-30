//! Where the pieces of a paragraph of many styles go, a line at a time.

use crate::Rect;
use crate::design::{Measure, Piece, TextStyle, Units};

/// A run of one piece on one line.
pub(super) struct Run {
    pub(super) piece: usize,
    pub(super) text: String,
    pub(super) at: Rect,
}

/// The runs of `pieces` in `width`, broken between words, and the height they take.
pub(super) fn set<M>(
    pieces: &[Piece<M>],
    units: Units,
    measure: &dyn Measure,
    width: u32,
) -> (Vec<Run>, u32) {
    let step = units.px(24);
    let (mut runs, mut x, mut y) = (Vec::<Run>::new(), 0, 0);
    for (piece, part) in pieces.iter().enumerate() {
        let wide = |text: &str| measure.width(text, TextStyle::Body, part.strong);
        if part.picture.is_some() {
            if x > 0 && x + step > width {
                (x, y) = (0, y + step);
            }
            runs.push(Run {
                piece,
                text: String::new(),
                at: Rect::new(x, y, step.min(width), step),
            });
            x += step;
            continue;
        }
        for (nth, written) in part.text.split('\n').enumerate() {
            if nth > 0 {
                (x, y) = (0, y + step);
            }
            // Each word with the space after it.
            for word in written.split_inclusive(' ') {
                let long = wide(word);
                if x > 0 && x + wide(word.trim_end()) > width {
                    (x, y) = (0, y + step);
                }
                match runs.last_mut() {
                    // Measured together, as it is drawn: the words one by one can come short.
                    Some(run) if run.piece == piece && run.at.y == y => {
                        run.text.push_str(word);
                        let whole = wide(&run.text);
                        run.at.width = whole;
                        x = run.at.x + whole;
                    }
                    _ => {
                        runs.push(Run {
                            piece,
                            text: word.into(),
                            at: Rect::new(x, y, long.min(width), step),
                        });
                        x += long;
                    }
                }
            }
        }
    }
    (runs, y + step)
}
