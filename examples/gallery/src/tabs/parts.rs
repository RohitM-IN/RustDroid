//! The larger parts.

use crate::msg::Msg;
use crate::state::{Gallery, NAMES};
use rd_sdk::design::{
    Art, Cell, Drawing, Figures, Height, Icon, Page, Paint, Piece, TextStyle, Tone, item,
};

impl Gallery {
    pub(crate) fn parts(&self, page: Page<Msg>) -> Page<Msg> {
        let page = self.figures_and_grids(page);
        let page = self.words_and_symbols(page);
        let page = self.clock_and_calendar(page);
        let page = self.set_by_hand(page);
        let page = self.stepped_and_dialled(page);
        self.passing(page)
    }

    /// Large figures, grids of cells and segments.
    fn figures_and_grids(&self, page: Page<Msg>) -> Page<Msg> {
        let keys = (1..=6).map(|n| Cell::key(n.to_string(), Msg::Press, n % 3 == 0));
        let figures = Figures::default()
            .line(self.presses.to_string(), TextStyle::Figure)
            .muted("presses", TextStyle::Caption)
            .card();
        let buttons = vec![
            Cell::word("Cells"),
            Cell::blank(),
            Cell::button("Button", Msg::Press, Tone::Usual).hold(Msg::Ask),
            Cell::chip("Chip", Art::Folder(0x6D_5BD0), Msg::Press),
        ];
        let ended = Figures::default()
            .line("12:30", TextStyle::Display)
            .at_end()
            .height(Height::Units(100))
            .hold(Msg::Ask);
        page.figures(figures)
            .figures(ended)
            .grid(4, Height::Units(100), buttons)
            .grid(3, Height::Units(100), keys.collect())
            .segmented(
                self.way,
                [
                    ("Day", Msg::Way(0)),
                    ("Week", Msg::Way(1)),
                    ("Month", Msg::Way(2)),
                ],
            )
    }

    /// Text of many styles, and buttons that are a symbol.
    fn words_and_symbols(&self, page: Page<Msg>) -> Page<Msg> {
        page.rich([
            Piece::new("Rich text: "),
            Piece::new("strong").strong(),
            Piece::new(", "),
            Piece::new("quiet").muted(),
            Piece::new(" and "),
            Piece::new("a link").link(Msg::Press),
        ])
        .row(|row| {
            row.icon(Icon::Add, "Add", Msg::Press)
                .icon(Icon::Close, "Close", Msg::Press)
                .icon(Icon::Check, "Done", Msg::Press)
                .icon(Icon::Menu, "Menu", Msg::Press)
        })
        .row(|row| {
            row.icon(Icon::More, "More", Msg::Press)
                .icon(Icon::Search, "Search", Msg::Press)
                .icon(Icon::Previous, "Previous", Msg::Press)
                .icon(Icon::Next, "Next", Msg::Press)
        })
        .row(|row| {
            row.icon(Icon::Play, "Play", Msg::Press)
                .icon(Icon::Pause, "Pause", Msg::Press)
                .icon(Icon::Stop, "Stop", Msg::Press)
                .icon(Icon::Flag, "Lap", Msg::Press)
                .icon(Icon::Reset, "Reset", Msg::Press)
        })
        .row(|row| {
            row.icon(Icon::Alarm, "Alarm", Msg::Press)
                .icon(Icon::Globe, "World", Msg::Press)
                .icon(Icon::Stopwatch, "Stopwatch", Msg::Press)
                .icon(Icon::Hourglass, "Timer", Msg::Press)
        })
    }

    /// Times and days chosen from grids.
    fn clock_and_calendar(&self, page: Page<Msg>) -> Page<Msg> {
        page.clock(self.alarm, Msg::Alarm)
            .calendar(self.day(), self.shown(), Msg::Month, Msg::Day)
            .header("Weeks that begin on Sunday")
            .calendar_from(true, self.day(), self.shown(), Msg::Month, Msg::Day)
    }

    /// Rows put in order, a slider, a stepper and a drawing.
    fn set_by_hand(&self, page: Page<Msg>) -> Page<Msg> {
        page.reorderable(self.order.unwrap_or(NAMES).map(item), Msg::Move)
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
    }

    /// Times and days stepped, and clock faces.
    fn stepped_and_dialled(&self, page: Page<Msg>) -> Page<Msg> {
        page.time(self.alarm, Msg::Alarm)
            .date(self.day(), Msg::Day)
            .dial(self.alarm, Msg::Alarm)
    }

    /// A sheet, a spinner and a passing word.
    fn passing(&self, page: Page<Msg>) -> Page<Msg> {
        page.button("A sheet", Msg::Sheet(true), Tone::Quiet)
            .header("Waiting")
            .spinner()
            .toast(if self.presses > 0 { "A toast" } else { "" })
    }
}
