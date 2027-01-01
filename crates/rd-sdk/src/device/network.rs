//! Whether the network can be reached.

use super::Device;
use crate::Proxy;
use rd_interfaces::network;
use rd_service::connect;

impl Device {
    /// Every network interface and whether it is up, leaving out the machine talking to
    /// itself. `None` without [`crate::Permission::NetworkState`].
    pub fn networks(&mut self) -> Option<Vec<(String, bool)>> {
        let found = connect(network::NAME)
            .and_then(|mut c| Ok(c.invoke::<network::Interfaces>(&())?))
            .ok()?;
        let others = found.into_iter().filter(|i| i.name != "lo");
        Some(others.map(|i| (i.name, i.up)).collect())
    }

    /// The proxy web requests are to go through on the network in use. `None` if there is
    /// none, or if the application may not use the network.
    pub fn proxy(&mut self) -> Option<Proxy> {
        let mut service = connect(network::NAME).ok()?;
        service.invoke::<network::ActiveProxy>(&()).ok()?
    }

    /// Whether a network is up. `None` without [`crate::Permission::NetworkState`].
    pub fn online(&mut self) -> Option<bool> {
        Some(self.networks()?.iter().any(|(_, up)| *up))
    }
}
