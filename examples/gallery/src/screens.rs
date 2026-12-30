//! What takes a whole page: bars, two panes, nothing to show, keys of one's own and another
//! language. Also the text styles and the dialogs.

use crate::{Ask, Gallery, Msg, Screen};
use rd_sdk::Typed;
use rd_sdk::design::{Page, TextStyle, Tone, Words, dialog, item, menu, type_at};

const FRENCH: Words = Words {
    months: [
        "janvier",
        "février",
        "mars",
        "avril",
        "mai",
        "juin",
        "juillet",
        "août",
        "septembre",
        "octobre",
        "novembre",
        "décembre",
    ],
    week: ["lu", "ma", "me", "je", "ve", "sa", "di"],
    year: "Année",
    month: "Mois",
    day: "Jour",
    hour: "Heure",
    minute: "Minute",
    search: "Chercher",
    clear: "Effacer",
};

impl Gallery {
    pub fn screens(&self, page: Page<Msg>) -> Page<Msg> {
        let open =
            |name: &str, detail: &str, screen| item(name).detail(detail).tap(Msg::Go(screen));
        let page = page.section(
            "Whole pages",
            [
                open(
                    "Tabs and navigation",
                    "Bars above and below",
                    Screen::Places,
                ),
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
        );
        let page = page
            .header("Dialogs")
            .button("Ask for a name", Msg::Dialog(Ask::Name), Tone::Quiet)
            .button("A long job", Msg::Dialog(Ask::Job), Tone::Quiet)
            .button("A list of choices", Msg::Dialog(Ask::Menu), Tone::Quiet)
            .header("Text styles");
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

    /// Tabs look at one thing in several ways; the bottom bar moves between places.
    pub fn places(&self) -> Page<Msg> {
        Page::new("Places")
            .key("places")
            .back(Msg::Leave)
            .action("Add", Msg::Press)
            .tabs(self.way, [("Day", Msg::Way(0)), ("Week", Msg::Way(1))])
            .text(format!("Place {}, way {}", self.place + 1, self.way + 1))
            .nav(
                self.place,
                [
                    ("Inbox", Msg::Place(0)),
                    ("Sent", Msg::Place(1)),
                    ("Bin", Msg::Place(2)),
                ],
            )
            .badge(0, 3)
    }

    pub fn tools(&self) -> Page<Msg> {
        Page::new("Tools")
            .back(Msg::Leave)
            .danger("Delete", Msg::Dialog(Ask::Reset))
            .text(format!("Pressed {} times", self.presses))
            .tool("Copy", Msg::Press, Tone::Quiet)
            .tool("Share", Msg::Press, Tone::Usual)
    }

    pub fn two_panes(&self) -> Page<Msg> {
        let back = if self.detail {
            Msg::Detail(false)
        } else {
            Msg::Leave
        };
        Page::new("Panes").back(back).panes(
            self.detail,
            |list| list.item(item("Open the detail").tap(Msg::Detail(true))),
            |detail| detail.text("The detail, beside the list where there is room."),
        )
    }

    pub fn empty() -> Page<Msg> {
        Page::new("Empty")
            .back(Msg::Leave)
            .empty("Nothing here yet", "What is added shows on this page.")
    }

    /// The box a page is opened for takes what is typed without being tapped first.
    pub fn ready(&self) -> Page<Msg> {
        Page::new("Ready to type")
            .back(Msg::Leave)
            .text("The second box has the keyboard.")
            .field(&self.email, "An address", Msg::Email)
            .field(&self.name, "Your name", Msg::Name)
            .focus()
    }

    /// The keyboard types into the page itself, which keeps the text and where it is.
    pub fn keys(&self) -> Page<Msg> {
        Page::new("Keys")
            .back(Msg::Leave)
            .typing(true, Msg::Key)
            .text(format!("{}|", self.raw))
    }

    pub fn french(&self) -> Page<Msg> {
        Page::new("En français")
            .language(&FRENCH)
            .back(Msg::Leave)
            .search(&self.query, Msg::Query)
            .calendar(self.day(), self.shown(), Msg::Month, Msg::Day)
            .time(self.alarm, Msg::Alarm)
    }

    pub fn typed(&mut self, key: Typed) {
        if let Some((text, _)) = type_at(&self.raw, self.raw.len(), key, true) {
            self.raw = text;
        }
    }

    pub fn asked(&self) -> Option<rd_sdk::design::Dialog<Msg>> {
        let cancel = ("Cancel", Msg::Cancel);
        Some(match self.asking? {
            // A question is for what cannot be undone.
            Ask::Reset => dialog(
                "Reset the gallery?",
                "Everything typed is lost.",
                cancel,
                ("Reset", Msg::Reset, Tone::Danger),
            ),
            Ask::Menu => menu("Choose one", cancel)
                .choice("This", Msg::Cancel, Tone::Usual)
                .choice("That", Msg::Cancel, Tone::Usual),
            Ask::Name => menu("Your name", cancel)
                .field(&self.name, "Name", Msg::Name)
                .submit(Msg::Cancel)
                .choice("Keep", Msg::Cancel, Tone::Usual),
            Ask::Job => menu("Copying", cancel)
                .text("Tapping outside leaves it to go on.")
                .progress((self.presses * 100 + 300).min(1000))
                .dismiss(Msg::Cancel),
        })
    }
}
