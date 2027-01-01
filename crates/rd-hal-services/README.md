# rd-hal-services

Services that report on hardware. An application needs the user's permission to call them.

| File | Contents |
|---|---|
| `src/bin/rd-storaged.rs` | Space on volumes |
| `src/bin/rd-netd.rs` | Network interfaces: addresses from DHCP or set by hand, Wi-Fi and proxy |
| `src/setups.rs` | How the user set up each network, kept in a file |
| `src/lib.rs` | The permission check and error mapping they share |
