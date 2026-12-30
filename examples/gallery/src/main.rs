//! The design system, shown. Nothing here has a coordinate or a size.

use rd_sdk::design::{
    Align, App, Art, Cell, Date, Drawing, Figures, Height, Icon, Justify, Page, Paint, Piece,
    Shows, TextStyle, Tile, Tone, dialog, item, menu, run,
};
use rd_sdk::{Device, Typed};

#[derive(Clone, Copy, PartialEq, Default)]
enum Tab {
    #[default]
    Controls,
    Lists,
    Writing,
    Parts,
    Long,
}

#[derive(Clone, PartialEq, Default)]
struct Gallery {
    tab: Tab,
    switched: bool,
    checked: bool,
    asking: bool,
    presses: u32,
    choosing: bool,
    sheet: bool,
    refreshing: bool,
    panes: bool,
    detail: bool,
    volume: u32,
    size: u32,
    way: usize,
    /// Minutes from midnight.
    alarm: u32,
    date: Option<Date>,
    name: String,
    text: String,
    number: String,
    query: String,
    month: Option<Date>,
    order: Option<[&'static str; 3]>,
    picked: usize,
    open: bool,
    secret: String,
    /// Which of the chips are on.
    chips: [bool; 4],
    /// The rows swiped away, as bits, and the last of them.
    gone: u32,
    last: Option<u32>,
}

const NAMES: [&str; 3] = ["First", "Second", "Third"];

const FIRST_DAY: Date = Date {
    year: 2027,
    month: 1,
    day: 1,
};

#[derive(Clone)]
enum Msg {
    Show(Tab),
    Switch,
    Check,
    Press,
    Ask,
    Cancel,
    Reset,
    Choose,
    Sheet(bool),
    Refresh,
    Refreshed,
    Panes(bool),
    Detail(bool),
    Volume(u32),
    Size(u32),
    Way(usize),
    Alarm(u32),
    Day(Date),
    Month(Date),
    Move(usize, usize),
    Name(Typed),
    Text(String),
    Number(String),
    Query(String),
    Open,
    Pick(usize),
    Secret(Typed),
    Chip(usize),
    Away(u32),
    Undo,
}

fn write(into: &mut String, typed: Typed) {
    match typed {
        Typed::Char(c) => into.push(c),
        Typed::Enter => into.push('\n'),
        Typed::Delete => {
            into.pop();
        }
        Typed::Copy | Typed::Paste | Typed::Cut => {}
    }
}

impl Gallery {
    /// Controls change one thing. Name what a button does, not "OK".
    fn controls(&self, page: Page<Msg>) -> Page<Msg> {
        page.header("Switch: takes effect at once")
            .item(item("Airplane mode").switch(self.switched, Msg::Switch))
            .header("Check: one of several choices")
            .item(item("Include pictures").check(self.checked, Msg::Check))
            .header("Radio: the one chosen of several")
            .item(item("Automatic").radio(!self.checked, Msg::Check))
            .header("Buttons: one main action to a page")
            .button(format!("Pressed {}", self.presses), Msg::Press, Tone::Usual)
            .button("Beside the main choice", Msg::Press, Tone::Quiet)
            .button("Reset", Msg::Ask, Tone::Danger)
            .button("Cannot be used now", Msg::Press, Tone::Usual)
            .enabled(false)
            .item(
                item("Neither can this")
                    .switch(true, Msg::Press)
                    .enabled(false),
            )
            .header("Chips: any number of a few")
            .chips(
                ["Photos", "Music", "Documents", "Downloads"]
                    .iter()
                    .enumerate()
                    .map(|(at, name)| (name.to_string(), self.chips[at], Msg::Chip(at))),
            )
            .header("Row and card: parts side by side")
            .card(|card| {
                card.text("A card holds what belongs together.").row(|row| {
                    row.button("No", Msg::Press, Tone::Quiet)
                        .button("Yes", Msg::Press, Tone::Usual)
                })
            })
            .header("Weight, justify and align")
            .row(|row| {
                row.input(&self.name, "A wide box", Msg::Name)
                    .weight(3)
                    .button("Go", Msg::Press, Tone::Usual)
            })
            .row(|row| {
                row.button("Cancel", Msg::Press, Tone::Quiet)
                    .weight(0)
                    .button("Save", Msg::Press, Tone::Usual)
                    .weight(0)
            })
            .justify(Justify::End)
            .align(Align::Middle)
            .header("Your own: text, a card to tap and a box that scrolls")
            .card(|card| {
                card.label("Tap this card", TextStyle::Heading)
                    .note("Its parts need not answer.")
            })
            .tap(Msg::Press)
            .scroll(160, |within| {
                within.items((1..=8).map(|n| item(format!("Inside {n}")).tap(Msg::Press)))
            })
            .divider()
            .header("Progress")
            .progress((self.presses * 100).min(1000))
    }

    /// Lists are many of the same thing.
    fn lists(&self, page: Page<Msg>) -> Page<Msg> {
        let kept = (1..=3).filter(|n| self.gone & (1 << n) == 0);
        let page = match self.last {
            Some(n) => page.snackbar(format!("Removed {n}"), "Undo", Msg::Undo),
            None => page,
        };
        page.floating("Add", Msg::Press)
            .section(
                "Swipe one away",
                kept.map(|n| item(format!("Message {n}")).dismiss(Msg::Away(n))),
            )
            .section(
                "Items",
                [
                    item("A title only").tap(Msg::Press),
                    item("With detail")
                        .detail("A second, quieter line")
                        .tap(Msg::Press),
                    item("Hold me")
                        .detail("For what is done less often")
                        .hold(Msg::Ask),
                ],
            )
            .section(
                "Enough to scroll",
                (1..=12).map(|n| item(format!("Row {n}"))),
            )
    }

    fn writing(&self, page: Page<Msg>) -> Page<Msg> {
        page.header("Input: one line")
            .input(&self.name, "Your name", Msg::Name)
            .password(&self.secret, "A password", Msg::Secret)
            .field(&self.number, "A number", Msg::Number)
            .keyboard(rd_sdk::Keys::Number)
            .search(&self.query, Msg::Query)
            .dropdown(
                "Drop-down",
                &["One", "Two", "Three"],
                self.picked,
                self.open,
                Msg::Open,
                Msg::Pick,
            )
            .header("Editor: fills what is left")
            .text_area(&self.text, Msg::Text)
    }
}

impl Gallery {
    /// The larger parts.
    fn parts(&self, page: Page<Msg>) -> Page<Msg> {
        let keys = (1..=6).map(|n| Cell::key(n.to_string(), Msg::Press, n % 3 == 0));
        let figures = Figures::default()
            .line(self.presses.to_string(), TextStyle::Figure)
            .muted("presses", TextStyle::Caption)
            .card();
        page.figures(figures)
            .grid(3, Height::Units(100), keys.collect())
            .segmented(
                self.way,
                [
                    ("Day", Msg::Way(0)),
                    ("Week", Msg::Way(1)),
                    ("Month", Msg::Way(2)),
                ],
            )
            .rich([
                Piece::new("Rich text: "),
                Piece::new("strong").strong(),
                Piece::new(", "),
                Piece::new("quiet").muted(),
                Piece::new(" and "),
                Piece::new("a link").link(Msg::Press),
            ])
            .row(|row| {
                row.icon(Icon::Add, "Add", Msg::Press)
                    .icon(Icon::Search, "Search", Msg::Press)
                    .icon(Icon::More, "More", Msg::Press)
            })
            .clock(self.alarm, Msg::Alarm)
            .calendar(
                self.date.unwrap_or(FIRST_DAY),
                self.month.unwrap_or(FIRST_DAY),
                Msg::Month,
                Msg::Day,
            )
            .reorderable(self.order.unwrap_or(NAMES).map(item), Msg::Move)
            .slider(self.volume, Msg::Volume)
            .stepper(
                "Size",
                self.size.to_string(),
                Msg::Size(self.size.saturating_sub(1)),
                Msg::Size(self.size + 1),
            )
            .drawing(
                Drawing::new(Height::Units(48), |paint: Paint| {
                    let accent = paint.theme.accent;
                    paint
                        .canvas
                        .round(paint.area, paint.units.px(24) as f32, accent, 90);
                })
                .key(0)
                .tap(|_| Msg::Press),
            )
            .time(self.alarm, Msg::Alarm)
            .date(self.date.unwrap_or(FIRST_DAY), Msg::Day)
            .header("Waiting")
            .dial(self.alarm, Msg::Alarm)
            .button("A sheet", Msg::Sheet(true), Tone::Quiet)
            .button("Two panes", Msg::Panes(true), Tone::Quiet)
            .spinner()
            .button("A list of choices", Msg::Choose, Tone::Quiet)
            .toast(if self.presses > 0 { "A toast" } else { "" })
    }

    /// Thousands of rows, of which only those on screen are made.
    fn long(page: Page<Msg>) -> Page<Msg> {
        page.tiles(6, 3, |n| {
            let shows = Shows::Art(Art::Folder(0x6D_5BD0));
            Tile::new(format!("Folder {n}"), shows).tap(Msg::Press)
        })
        .list(5000, true, |n| {
            item(format!("Row {n}"))
                .detail("Made as it comes into view")
                .art(Art::Tag("TXT".into(), 0x17_9C8B))
                .tap(Msg::Press)
        })
    }
}

impl Gallery {
    fn two_panes(&self) -> Page<Msg> {
        let back = if self.detail {
            Msg::Detail(false)
        } else {
            Msg::Panes(false)
        };
        Page::new("Panes").back(back).panes(
            self.detail,
            |list| list.item(item("Open the detail").tap(Msg::Detail(true))),
            |detail| detail.text("The detail, beside the list where there is room."),
        )
    }
}

impl App for Gallery {
    type Msg = Msg;

    fn page(&self) -> Page<Msg> {
        if self.panes {
            return self.two_panes();
        }
        let tabs = [
            ("Controls", Msg::Show(Tab::Controls)),
            ("Lists", Msg::Show(Tab::Lists)),
            ("Writing", Msg::Show(Tab::Writing)),
            ("Parts", Msg::Show(Tab::Parts)),
            ("Long", Msg::Show(Tab::Long)),
        ];
        let page = Page::new("Gallery").drawer(self.tab as usize, tabs);
        let page = match self.tab {
            Tab::Controls => self.controls(page),
            Tab::Lists => self.lists(page),
            Tab::Writing => self.writing(page),
            Tab::Parts => self.parts(page),
            Tab::Long => Self::long(page),
        };
        let page = page.refresh(self.refreshing, Msg::Refresh);
        let page = if self.refreshing {
            page.snackbar("Pulled to refresh", "Done", Msg::Refreshed)
        } else {
            page
        };
        if self.sheet {
            return page.sheet(Msg::Sheet(false), |sheet| {
                sheet
                    .label("A sheet", TextStyle::Subtitle)
                    .text("It holds any parts. Tap outside it to put it away.")
                    .button("Done", Msg::Sheet(false), Tone::Usual)
            });
        }
        if self.choosing {
            return page.dialog(Some(
                menu("Choose one", ("Cancel", Msg::Cancel))
                    .choice("This", Msg::Cancel, Tone::Usual)
                    .choice("That", Msg::Cancel, Tone::Usual),
            ));
        }
        // A question is for what cannot be undone.
        page.dialog(self.asking.then(|| {
            dialog(
                "Reset the gallery?",
                "Everything typed is lost.",
                ("Cancel", Msg::Cancel),
                ("Reset", Msg::Reset, Tone::Danger),
            )
        }))
    }

    fn update(&mut self, message: Msg, _device: &mut Device) {
        match message {
            Msg::Show(tab) => self.tab = tab,
            Msg::Switch => self.switched = !self.switched,
            Msg::Check => self.checked = !self.checked,
            Msg::Press => self.presses += 1,
            Msg::Ask => self.asking = true,
            Msg::Cancel => (self.asking, self.choosing) = (false, false),
            Msg::Choose => self.choosing = true,
            Msg::Sheet(up) => self.sheet = up,
            Msg::Refresh => self.refreshing = true,
            Msg::Refreshed => self.refreshing = false,
            Msg::Panes(panes) => (self.panes, self.detail) = (panes, false),
            Msg::Detail(open) => self.detail = open,
            Msg::Volume(volume) => self.volume = volume,
            Msg::Size(size) => self.size = size,
            Msg::Way(way) => self.way = way,
            Msg::Alarm(minutes) => self.alarm = minutes,
            Msg::Day(date) => self.date = Some(date),
            Msg::Reset => *self = Self::default(),
            Msg::Name(Typed::Enter) => {}
            Msg::Name(typed) => write(&mut self.name, typed),
            Msg::Text(text) => self.text = text,
            Msg::Number(number) => self.number = number,
            Msg::Query(query) => self.query = query,
            Msg::Month(month) => self.month = Some(month),
            Msg::Move(from, to) => {
                let mut order = self.order.unwrap_or(NAMES);
                if from < to {
                    order[from..=to].rotate_left(1);
                } else {
                    order[to..=from].rotate_right(1);
                }
                self.order = Some(order);
            }
            Msg::Open => self.open = !self.open,
            Msg::Pick(at) => (self.picked, self.open) = (at, false),
            Msg::Secret(Typed::Enter) => {}
            Msg::Secret(typed) => write(&mut self.secret, typed),
            Msg::Chip(at) => self.chips[at] = !self.chips[at],
            Msg::Away(n) => {
                self.gone |= 1 << n;
                self.last = Some(n);
            }
            Msg::Undo => {
                if let Some(n) = self.last.take() {
                    self.gone &= !(1 << n);
                }
            }
        }
    }
}

fn main() {
    run(Gallery::default())
}
