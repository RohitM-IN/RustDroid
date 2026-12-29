//! What is using the room.

use super::Msg;
use super::list::mark;
use crate::{Files, size};
use rd_sdk::design::{self, Page, Tone};

pub(super) fn page(files: &Files) -> Page<Msg> {
    let total: u64 = files.summary.bytes.iter().sum();
    let used = format!("{} in {} files of yours", size(total), files.summary.files);
    let crumbs = files
        .crumbs()
        .into_iter()
        .map(|(depth, name)| (name, Msg::Crumb(depth)));
    let mut page = Page::new("Storage").crumbs(crumbs).note(used);
    if files.usage.free.is_empty() {
        page = page.button("Show free space", Msg::FreeSpace, Tone::Quiet);
    } else {
        let volumes = files.usage.free.iter();
        for (at, bytes) in volumes.filter(|(at, _)| at == "/data" || at == "/sdcard") {
            let name = if at == "/sdcard" { "SD card" } else { "Device" };
            page = page.item(design::item(name).detail(format!("{} free", size(*bytes))));
        }
    }
    let most = files.usage.biggest.first().map_or(1, |(_, b)| (*b).max(1));
    let biggest = files.usage.biggest.iter().enumerate();
    page.section(
        "Taking the most",
        biggest.map(|(at, (item, bytes))| {
            design::item(item.name.as_str())
                .detail(size(*bytes))
                .art(mark(item))
                .progress((bytes * 1000 / most) as u32)
                .tap(Msg::Big(at))
        }),
    )
}
