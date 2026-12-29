//! The design system, shown. Nothing here has a coordinate or a size.

use rd_sdk::design::{App, Page, Tone, dialog, item, run};
use rd_sdk::{Device, Typed};

#[derive(Clone, Copy, PartialEq, Default)]
enum Tab {
    #[default]
    Controls,
    Lists,
    Writing,
}

#[derive(Clone, PartialEq, Default)]
struct Gallery {
    tab: Tab,
    switched: bool,
    checked: bool,
    asking: bool,
    presses: u32,
    name: String,
    text: String,
}

#[derive(Clone, Copy)]
enum Msg {
    Show(Tab),
    Switch,
    Check,
    Press,
    Ask,
    Cancel,
    Reset,
    Name(Typed),
    Text(Typed),
}

fn write(into: &mut String, typed: Typed) {
    match typed {
        Typed::Char(c) => into.push(c),
        Typed::Enter => into.push('\n'),
        Typed::Delete => {
            into.pop();
        }
        Typed::Copy | Typed::Paste => {}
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
            .header("Progress")
            .progress((self.presses * 100).min(1000))
    }

    /// Lists are many of the same thing.
    fn lists(&self, page: Page<Msg>) -> Page<Msg> {
        page.section(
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
            .header("Editor: fills what is left")
            .editor(&self.text, Msg::Text)
    }
}

impl App for Gallery {
    type Msg = Msg;

    fn page(&self) -> Page<Msg> {
        let tabs = [
            ("Controls", Msg::Show(Tab::Controls)),
            ("Lists", Msg::Show(Tab::Lists)),
            ("Writing", Msg::Show(Tab::Writing)),
        ];
        let page = Page::new("Gallery").tabs(self.tab as usize, tabs);
        let page = match self.tab {
            Tab::Controls => self.controls(page),
            Tab::Lists => self.lists(page),
            Tab::Writing => self.writing(page),
        };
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
            Msg::Cancel => self.asking = false,
            Msg::Reset => *self = Self::default(),
            Msg::Name(Typed::Enter) => {}
            Msg::Name(typed) => write(&mut self.name, typed),
            Msg::Text(typed) => write(&mut self.text, typed),
        }
    }
}

fn main() {
    run(Gallery::default())
}
