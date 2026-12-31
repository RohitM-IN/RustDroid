//! The way to the whole pages and the dialogs, and the text styles.

use crate::msg::Msg;
use crate::state::{Ask, Gallery, Screen};
use rd_sdk::design::{Page, TextStyle, Tone, item};

impl Gallery {
    pub(crate) fn screens(&self, page: Page<Msg>) -> Page<Msg> {
        text_styles(dialogs(whole_pages(page)))
    }
}

fn whole_pages(page: Page<Msg>) -> Page<Msg> {
    let open = |name: &str, detail: &str, screen| item(name).detail(detail).tap(Msg::Go(screen));
    page.section(
        "Whole pages",
        [
            open(
                "Tabs and navigation",
                "Bars above and below",
                Screen::Places,
            ),
            open(
                "Floating bar",
                "Round buttons, and the three dots",
                Screen::Floating,
            ),
            open("A form", "A cross and a tick", Screen::Form),
            open("Tools", "A bar of things to do", Screen::Tools),
            open("Two panes", "Side by side when wide", Screen::Panes),
            open("Nothing here", "What an empty page says", Screen::Empty),
            open("Keys of its own", "No box to type into", Screen::Keys),
            open("En français", "The system's words", Screen::French),
            open("Picture", "Zoom and move", Screen::Viewer),
            open(
                "Ready to type",
                "The keyboard comes up by itself",
                Screen::Ready,
            ),
        ],
    )
}

fn dialogs(page: Page<Msg>) -> Page<Msg> {
    page.header("Dialogs")
        .button("Ask for a name", Msg::Dialog(Ask::Name), Tone::Quiet)
        .button("A long job", Msg::Dialog(Ask::Job), Tone::Quiet)
        .button("A list of choices", Msg::Dialog(Ask::Menu), Tone::Quiet)
}

fn text_styles(page: Page<Msg>) -> Page<Msg> {
    let page = page.header("Text styles");
    [
        ("Display", TextStyle::Display),
        ("Figure", TextStyle::Figure),
        ("Title", TextStyle::Title),
        ("Result", TextStyle::Result),
        ("Heading", TextStyle::Heading),
        ("Subtitle", TextStyle::Subtitle),
        ("Body", TextStyle::Body),
        ("Action", TextStyle::Action),
        ("Detail", TextStyle::Detail),
        ("Caption", TextStyle::Caption),
    ]
    .into_iter()
    .fold(page, |page, (name, style)| page.label(name, style))
}
