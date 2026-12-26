//! Storage.

use rd_interfaces::storage::Volume;
use rd_settings_kit::{Entry, Error, Icon, Panel, Row, Section, group};

pub const ENTRY: Entry = Entry {
    title: "Storage",
    icon: Icon::Storage,
    route: "storage",
    keywords: "space memory",
};

#[cfg(target_os = "linux")]
fn volumes() -> Result<Vec<Volume>, Error> {
    use rd_interfaces::storage::{NAME, Volumes};
    Ok(rd_service::connect(NAME)?.invoke::<Volumes>(&())?)
}

#[cfg(not(target_os = "linux"))]
fn volumes() -> Result<Vec<Volume>, Error> {
    Ok(Vec::new())
}

/// The room left where data is kept.
pub fn summary() -> String {
    let found = volumes().ok();
    let data = found.iter().flatten().find(|v| v.mount_point == "/data");
    data.map_or_else(String::new, |v| {
        format!("{} MB free", v.available_bytes >> 20)
    })
}

pub fn open(rest: &str) -> Option<Box<dyn Panel>> {
    rest.is_empty()
        .then(|| Box::<Storage>::default() as Box<dyn Panel>)
}

#[derive(Default)]
struct Storage {
    volumes: Vec<Volume>,
}

impl Panel for Storage {
    fn title(&self) -> String {
        ENTRY.title.into()
    }

    fn load(&mut self) -> Result<(), Error> {
        self.volumes = volumes()?;
        Ok(())
    }

    fn sections(&self) -> Vec<Section> {
        let rows = self
            .volumes
            .iter()
            .map(|v| {
                let free = v.available_bytes >> 20;
                let total = v.total_bytes >> 20;
                Row::new(&v.mount_point, format!("{free} MB free of {total}"))
                    .bar(total.saturating_sub(free), total)
                    .found_by("space memory disk")
            })
            .collect();
        group(rows)
    }
}
