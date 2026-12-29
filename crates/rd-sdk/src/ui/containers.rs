//! Parts that hold other parts.

use super::view::Kind;
use super::view::View;
use rd_interfaces::device::sized;

/// Room left empty.
pub fn space<M>() -> View<M> {
    View::of(Kind::Space)
}

/// Parts one below another.
pub fn column<M>(parts: Vec<View<M>>) -> View<M> {
    View::of(Kind::Column(parts, 0))
}

/// Parts side by side.
pub fn row<M>(parts: Vec<View<M>>) -> View<M> {
    View::of(Kind::Row(parts, 0))
}

/// Rows of equally sized parts, `gap` apart across and down.
pub fn grid<M>(rows: Vec<Vec<View<M>>>, gap: (u32, u32)) -> View<M> {
    let rows = rows
        .into_iter()
        .map(|parts| View::of(Kind::Row(parts, gap.0)))
        .collect();
    View::of(Kind::Column(rows, gap.1))
}

/// Items of one height that scroll. See [`most_scroll`].
pub fn list<M>(items: Vec<View<M>>, height: u32, gap: u32, scroll: u32) -> View<M> {
    tiles(items, 1, height, gap, scroll)
}

/// Like [`list`], with `columns` items side by side, `gap` apart both ways: a grid of pictures.
pub fn tiles<M>(items: Vec<View<M>>, columns: u32, height: u32, gap: u32, scroll: u32) -> View<M> {
    View::of(Kind::List {
        items,
        columns: columns.max(1),
        height,
        gap,
        scroll,
    })
}

/// The furthest a list of `count` items scrolls in `room` pixels.
pub fn most_scroll(count: usize, height: u32, gap: u32, room: u32) -> u32 {
    (count as u32 * (sized(height) + sized(gap))).saturating_sub(room)
}
