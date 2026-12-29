//! How much room there is.

use super::Device;
use rd_interfaces::storage;
use rd_service::connect;

impl Device {
    /// Every volume and the bytes free on it. `None` without [`crate::Permission::StorageInfo`].
    pub fn volumes(&mut self) -> Option<Vec<(String, u64)>> {
        let found = connect(storage::NAME)
            .and_then(|mut c| Ok(c.invoke::<storage::Volumes>(&())?))
            .ok()?;
        Some(
            found
                .into_iter()
                .map(|v| (v.mount_point, v.available_bytes))
                .collect(),
        )
    }

    /// Bytes free for data. `None` without [`crate::Permission::StorageInfo`].
    pub fn free_storage(&mut self) -> Option<u64> {
        let data = self.volumes()?.into_iter().find(|(at, _)| at == "/data")?;
        Some(data.1)
    }
}
