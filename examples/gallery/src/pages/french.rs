//! The words the system writes, in another language.

use crate::msg::Msg;
use crate::state::Gallery;
use rd_sdk::design::{Page, Words};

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
    pub(crate) fn french(&self) -> Page<Msg> {
        Page::new("En français")
            .language(&FRENCH)
            .back(Msg::Leave)
            .search(&self.query, Msg::Query)
            .calendar(self.day(), self.shown(), Msg::Month, Msg::Day)
            .time(self.alarm, Msg::Alarm)
    }
}
