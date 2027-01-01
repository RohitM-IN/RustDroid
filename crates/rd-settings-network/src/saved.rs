//! The Wi-Fi networks kept, in range or not.

use crate::wifi;
use rd_settings_kit::{Error, Panel, Row, Section, group};

#[derive(Default)]
pub struct Page {
    names: Vec<String>,
}

impl Panel for Page {
    fn title(&self) -> String {
        "Saved networks".into()
    }

    fn load(&mut self) -> Result<(), Error> {
        self.names = wifi::saved()?;
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        if self.names.is_empty() {
            return group(vec![Row::new("No saved networks", "")]);
        }
        let row = |name: &String| Row::new(name, "").opens(format!("network/wifi/{name}"));
        group(self.names.iter().map(row).collect())
    }

    /// A network kept is not a setting to search for.
    fn searchable(&self) -> bool {
        false
    }
}
