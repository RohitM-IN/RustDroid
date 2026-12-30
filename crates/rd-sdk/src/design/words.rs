//! The words the system writes itself, for an application in another language to give its own.

/// What parts such as [`crate::design::Page::calendar`] and [`crate::design::Page::search`]
/// say. Give a page others with [`crate::design::Page::language`]; what is not changed stays
/// English.
///
/// ```ignore
/// const FRENCH: Words = Words { search: "Chercher", clear: "Effacer", ..Words::ENGLISH };
/// Page::new("Carnet").language(&FRENCH).search(&self.query, Msg::Query)
/// ```
///
/// The fonts have the letters of Latin, and nothing is set from right to left.
#[derive(Debug, Clone, Copy)]
pub struct Words {
    /// From January.
    pub months: [&'static str; 12],
    /// From Monday, each short.
    pub week: [&'static str; 7],
    pub year: &'static str,
    pub month: &'static str,
    pub day: &'static str,
    pub hour: &'static str,
    pub minute: &'static str,
    pub search: &'static str,
    pub clear: &'static str,
}

impl Words {
    pub const ENGLISH: Self = Self {
        months: [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ],
        week: ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
        year: "Year",
        month: "Month",
        day: "Day",
        hour: "Hour",
        minute: "Minute",
        search: "Search",
        clear: "Clear",
    };
}
