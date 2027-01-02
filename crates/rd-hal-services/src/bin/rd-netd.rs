//! Network service: keeps the interfaces configured, lists them, and joins Wi-Fi networks.
//!
//! Init starts it as root with the user and group to become, `rd-netd UID GID`, so that it can
//! keep the right to configure the network and nothing else.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use rd_hal::NetworkHal;
    use rd_hal_linux::SysfsNetwork;
    use rd_hal_services::setups::Setups;
    use rd_hal_services::wifi::Supplicant;
    use rd_hal_services::{Current, allow, hardware_error, keep_connected, keep_network};
    use rd_interfaces::network::{
        ActiveProxy, Add, Configure, Disconnect, Enable, EnableWired, Forget, Interfaces, Join,
        Manual, NAME, ReadModes, ReadSetup, Saved, Scan, SetAirplane, Setup, Status, Using, Wifi,
    };
    use rd_interfaces::permissions::{INTERNET, NETWORK_STATE};
    use rd_ipc_core::{CallError, Method, dispatch};
    use std::path::Path;
    use std::sync::{Arc, Mutex, PoisonError};

    /// The interface QEMU's network card appears as.
    const WIRED: &str = "eth0";
    /// The first Wi-Fi radio.
    const WIRELESS: &str = "wlan0";
    /// Where the networks joined are kept, or only until restart without a data partition.
    const KEPT: &str = "/data/rd-netd";

    let ids: Vec<u32> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    let [uid, gid] = ids[..] else {
        return Err(std::io::Error::other("usage: rd-netd UID GID"));
    };
    keep_network(uid, gid)?;

    let kept = Path::new(KEPT);
    let folder = if kept.is_dir() {
        kept
    } else {
        Path::new("/run/rd")
    };
    let setups = Arc::new(Mutex::new(Setups::open(folder.join("networks.toml"))));
    let radio = Path::new("/sys/class/net").join(WIRELESS).exists();
    let supplicant = radio
        .then(|| {
            Supplicant::start(WIRELESS, &folder.join("wpa.conf"))
                .inspect_err(|e| println!("[NETD] cannot start Wi-Fi: {e}"))
                .ok()
        })
        .flatten();
    let wireless = supplicant.is_some();
    // It starts connecting by itself, so is told not to if it was left off.
    let off = !setups
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .wifi_enabled();
    if let Some(radio) = supplicant.as_ref().filter(|_| off)
        && let Err(error) = radio.disconnect()
    {
        println!("[NETD] cannot switch Wi-Fi off: {error}");
    }
    // Asking and answering share one socket, so one at a time.
    let supplicant = Arc::new(Mutex::new(supplicant));
    // The Wi-Fi network joined, if any.
    let joined = {
        let supplicant = supplicant.clone();
        move || {
            let supplicant = supplicant.lock().unwrap_or_else(PoisonError::into_inner);
            supplicant.as_ref().map_or(Ok(None), Supplicant::joined)
        }
    };
    let setup = {
        let setups = setups.clone();
        move |network: Option<&str>| {
            let setups = setups.lock().unwrap_or_else(PoisonError::into_inner);
            setups.get(network)
        }
    };

    let mut links = vec![(WIRED, Current::default())];
    let wired = setups.clone();
    keep_connected(WIRED, links[0].1.clone(), move || {
        let setups = wired.lock().unwrap_or_else(PoisonError::into_inner);
        let on = setups.wired_enabled() && !setups.airplane();
        Ok(on.then(|| (None, setups.get(None).manual)))
    });
    let has_wired = Path::new("/sys/class/net").join(WIRED).exists();
    if wireless {
        let current = Current::default();
        links.push((WIRELESS, current.clone()));
        let (joined, setup) = (joined.clone(), setup.clone());
        keep_connected(WIRELESS, current, move || {
            Ok(joined()?.map(|name| {
                let manual = setup(Some(&name)).manual;
                (Some(name), manual)
            }))
        });
    }

    let network = SysfsNetwork::default();
    rd_service::publish_to_apps(NAME, move |peer, request, _| {
        if request.method == Interfaces::ID {
            allow(peer.uid, NETWORK_STATE)?;
            return dispatch::<Interfaces>(request, |()| {
                let mut found = network.interfaces().map_err(hardware_error)?;
                for (name, current) in &links {
                    let lease = current.lock().unwrap_or_else(PoisonError::into_inner);
                    if let Some(interface) = found.iter_mut().find(|i| i.name == *name) {
                        interface.address = lease.as_ref().map(|l| l.address.to_string());
                    }
                }
                Ok(found)
            });
        }
        if request.method == ActiveProxy::ID {
            allow(peer.uid, INTERNET)?;
            return dispatch::<ActiveProxy>(request, |()| {
                let name = joined().map_err(hardware_error)?;
                Ok(setup(name.as_deref()).proxy)
            });
        }
        if !rd_service::is_system(peer.uid) {
            return Err(CallError::PermissionDenied);
        }
        let supplicant = supplicant.lock().unwrap_or_else(PoisonError::into_inner);
        let radio = || {
            supplicant
                .as_ref()
                .ok_or_else(|| CallError::Failed("there is no Wi-Fi".into()))
        };
        // Puts the radio as what is kept says.
        let switch_radio = |on: bool| match supplicant.as_ref() {
            Some(radio) if on => radio.reconnect().map_err(hardware_error),
            Some(radio) => radio.disconnect().map_err(hardware_error),
            None => Ok(()),
        };
        match request.method {
            ReadModes::ID => dispatch::<ReadModes>(request, |()| {
                let setups = setups.lock().unwrap_or_else(PoisonError::into_inner);
                Ok(rd_interfaces::network::Modes {
                    airplane: setups.airplane(),
                    wired: has_wired.then(|| setups.wired_enabled()),
                })
            }),
            SetAirplane::ID => dispatch::<SetAirplane>(request, |on| {
                println!("[NETD] airplane mode {}", if on { "on" } else { "off" });
                let mut setups = setups.lock().unwrap_or_else(PoisonError::into_inner);
                setups.set_airplane(on).map_err(hardware_error)?;
                switch_radio(setups.wifi_enabled())
            }),
            EnableWired::ID => dispatch::<EnableWired>(request, |on| {
                println!("[NETD] wired network {}", if on { "on" } else { "off" });
                let mut setups = setups.lock().unwrap_or_else(PoisonError::into_inner);
                setups.enable_wired(on).map_err(hardware_error)
            }),
            Status::ID => dispatch::<Status>(request, |()| {
                let enabled = setups
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .wifi_enabled();
                let Some(radio) = supplicant.as_ref() else {
                    return Ok(None);
                };
                // Nothing is looked for while it is off.
                if !enabled {
                    return Ok(Some(Wifi {
                        enabled,
                        connected: None,
                        networks: Vec::new(),
                    }));
                }
                radio.status().map(Some).map_err(hardware_error)
            }),
            Enable::ID => dispatch::<Enable>(request, |on| {
                println!("[NETD] Wi-Fi {}", if on { "on" } else { "off" });
                radio()?;
                switch_radio(on)?;
                let mut setups = setups.lock().unwrap_or_else(PoisonError::into_inner);
                setups.enable_wifi(on).map_err(hardware_error)
            }),
            Disconnect::ID => {
                dispatch::<Disconnect>(request, |()| radio()?.disconnect().map_err(hardware_error))
            }
            Using::ID => dispatch::<Using>(request, |name| {
                // The link it would be on, if it is the network connected.
                let interface = match &name {
                    Some(name) => {
                        let joined = supplicant.as_ref().map(Supplicant::joined);
                        let joined = joined.transpose().map_err(hardware_error)?.flatten();
                        (joined.as_ref() == Some(name)).then_some(WIRELESS)
                    }
                    None => Some(WIRED),
                };
                let link = links.iter().find(|(n, _)| Some(*n) == interface);
                Ok(link.and_then(|(_, current)| {
                    let lease = current.lock().unwrap_or_else(PoisonError::into_inner);
                    lease.as_ref().map(|l| Manual {
                        address: l.address,
                        prefix: l.prefix,
                        gateway: l.gateway,
                        dns: l.dns.clone(),
                    })
                }))
            }),
            Scan::ID => dispatch::<Scan>(request, |()| radio()?.scan().map_err(hardware_error)),
            Join::ID => dispatch::<Join>(request, |(ssid, password)| {
                println!("[NETD] joining {ssid}");
                radio()?
                    .join(&ssid, password.as_deref())
                    .map_err(hardware_error)
            }),
            Add::ID => dispatch::<Add>(request, |(ssid, security, password)| {
                println!("[NETD] adding {ssid}");
                radio()?
                    .create(&ssid, security, password.as_deref(), true)
                    .map_err(hardware_error)
            }),
            Forget::ID => dispatch::<Forget>(request, |ssid| {
                radio()?.forget(&ssid).map_err(hardware_error)?;
                let mut setups = setups.lock().unwrap_or_else(PoisonError::into_inner);
                let forgotten = setups.set(Some(&ssid), Setup::default());
                forgotten.map_err(hardware_error)
            }),
            Saved::ID => dispatch::<Saved>(request, |()| {
                let saved = supplicant.as_ref().map(Supplicant::saved);
                Ok(saved
                    .transpose()
                    .map_err(hardware_error)?
                    .unwrap_or_default())
            }),
            ReadSetup::ID => dispatch::<ReadSetup>(request, |name| Ok(setup(name.as_deref()))),
            _ => dispatch::<Configure>(request, |(name, new)| {
                let shown = name.as_deref().unwrap_or("the wired network");
                println!("[NETD] setting up {shown}");
                let mut setups = setups.lock().unwrap_or_else(PoisonError::into_inner);
                setups.set(name.as_deref(), new).map_err(hardware_error)
            }),
        }
    })
}

#[cfg(not(target_os = "linux"))]
fn main() {}
