# rd-hal-services

Services that report on hardware. An application needs the user's permission to call them.

| File | Contents |
|---|---|
| `src/bin/rd-storaged.rs` | Space on volumes |
| `src/bin/rd-netd.rs` | Network interfaces; it configures nothing yet |
| `src/lib.rs` | The permission check and error mapping they share |
