//! What lies over the bottom of a page: the passing word and the floating button.

use crate::Rect;
use crate::design::{Measure, Page, TextStyle, Units};

pub(super) struct Overlays {
    pub(super) toast: Option<Rect>,
    /// The part of the toast that does something.
    pub(super) offer: Option<Rect>,
    pub(super) floating: Option<Rect>,
}

/// `under` is where the part of the page that scrolls ends.
pub(super) fn place<M>(
    page: &Page<M>,
    measure: &dyn Measure,
    units: Units,
    under: u32,
) -> Overlays {
    let px = |u| units.px(u);
    let (left, width) = units.column();
    let (x, inner) = (left + px(12), width.saturating_sub(px(24)));
    let toast = (!page.toast.is_empty()).then(|| {
        let label = page.offer.as_ref().map_or(0, |(label, _)| {
            measure.width(label, TextStyle::Action, true) + px(24)
        });
        let text = measure.width(&page.toast, TextStyle::Caption, false);
        let wide = (text + label + px(32)).min(width);
        let high = px(if label > 0 { 48 } else { 36 });
        let at = Rect::new(
            left + (width - wide) / 2,
            under.saturating_sub(high + px(8)),
            wide,
            high,
        );
        let offer = (label > 0).then(|| {
            let from = (at.x + at.width).saturating_sub(label + px(8));
            Rect::new(from, at.y, label, high)
        });
        (at, offer)
    });
    let (toast, offer) = toast.map_or((None, None), |(at, offer)| (Some(at), offer));
    let floating = page.floating.as_ref().map(|(label, _)| {
        let wide = measure.width(label, TextStyle::Action, true) + px(40);
        let wide = wide.max(px(56)).min(inner);
        // Above the passing word, where there is one.
        let bottom = toast.map_or(under, |at| at.y);
        Rect::new(
            (x + inner).saturating_sub(wide + px(4)),
            bottom.saturating_sub(px(64)),
            wide,
            px(56),
        )
    });

    Overlays {
        toast,
        offer,
        floating,
    }
}
