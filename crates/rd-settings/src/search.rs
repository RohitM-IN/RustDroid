//! Finding a setting by name, on whatever page it is.
//!
//! An [`Index`] is made once, when the search page is opened, by walking the pages from the home
//! one. Typing then only filters it.

use rd_settings_kit::{Action, Icon, Panel, Row, Section, group};
use std::collections::{HashSet, VecDeque};

/// The most results worth listing.
const RESULTS: usize = 50;

struct Found {
    title: String,
    /// The pages that lead to it, for showing.
    place: String,
    /// Everything it can be found by, in lower case.
    words: String,
    icon: Icon,
    route: String,
}

#[derive(Default)]
pub struct Index(Vec<Found>);

impl Index {
    /// Walks every page reachable from `root`, using `open` to get each. A page that cannot be
    /// read is left out.
    pub fn build(root: &str, open: impl Fn(&str) -> Option<Box<dyn Panel>>) -> Self {
        let mut index = Vec::new();
        let mut seen = HashSet::from([root.to_owned()]);
        let mut listed = HashSet::new();
        let mut pages = VecDeque::from([(root.to_owned(), String::new(), Icon::None)]);
        while let Some((route, path, inherited)) = pages.pop_front() {
            let Some(mut page) = open(&route) else {
                continue;
            };
            if !page.searchable() || page.load().is_err() {
                continue;
            }
            for row in page.sections().into_iter().flat_map(|s| s.rows) {
                let icon = if row.icon == Icon::None {
                    inherited
                } else {
                    row.icon
                };
                // A result only ever opens a page: nothing is changed by choosing it.
                let target = match &row.action {
                    Some(Action::Open(next)) => next.clone(),
                    _ => route.clone(),
                };
                if let Some(Action::Open(next)) = &row.action
                    && seen.insert(next.clone())
                {
                    let below = if path.is_empty() {
                        row.title.clone()
                    } else {
                        format!("{path} › {}", row.title)
                    };
                    pages.push_back((next.clone(), below, icon));
                }
                if !listed.insert((row.title.clone(), target.clone())) {
                    continue;
                }
                let words = format!("{} {} {path}", row.title, row.keywords).to_lowercase();
                index.push(Found {
                    place: if path.is_empty() {
                        "Settings".into()
                    } else {
                        path.clone()
                    },
                    title: row.title,
                    words,
                    icon,
                    route: target,
                });
            }
        }
        Self(index)
    }

    /// The settings that match every word, those matching in their title first.
    pub fn find(&self, query: &str) -> Vec<Section> {
        let words: Vec<_> = query.split_whitespace().map(str::to_lowercase).collect();
        if words.is_empty() {
            return Vec::new();
        }
        let (mut first, mut then) = (Vec::new(), Vec::new());
        for found in &self.0 {
            if !words.iter().all(|w| found.words.contains(w.as_str())) {
                continue;
            }
            let row = Row::new(&found.title, &found.place)
                .icon(found.icon)
                .opens(&found.route);
            let title = found.title.to_lowercase();
            if words.iter().any(|w| title.contains(w.as_str())) {
                first.push(row);
            } else {
                then.push(row);
            }
        }
        first.append(&mut then);
        first.truncate(RESULTS);
        if first.is_empty() {
            first.push(Row::new("No settings found", ""));
        }
        group(first)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(Vec<Row>);

    impl Panel for Fake {
        fn title(&self) -> String {
            String::new()
        }

        fn sections(&self) -> Vec<Section> {
            group(self.0.clone())
        }
    }

    fn pages(route: &str) -> Option<Box<dyn Panel>> {
        let rows = match route {
            "" => vec![Row::new("Display", "").icon(Icon::Display).opens("display")],
            "display" => vec![Row::new("Dark theme", "On").does("theme")],
            _ => return None,
        };
        Some(Box::new(Fake(rows)))
    }

    #[test]
    fn settings_below_the_home_page_are_found_and_only_opened() {
        let index = Index::build("", pages);
        let found =
            |query| -> Vec<Row> { index.find(query).into_iter().flat_map(|s| s.rows).collect() };
        let dark = found("DARK the");
        assert_eq!(dark[0].title, "Dark theme");
        assert_eq!(dark[0].subtitle, "Display");
        assert_eq!(dark[0].icon, Icon::Display);
        assert_eq!(dark[0].action, Some(Action::Open("display".into())));
        assert_eq!(found("zzz")[0].title, "No settings found");
        assert!(found("  ").is_empty());
    }
}
