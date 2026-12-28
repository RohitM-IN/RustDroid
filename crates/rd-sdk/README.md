# rd-sdk

What an application is written against. Implement `App` and pass it to `run`.

| File | Contents |
|---|---|
| `src/lib.rs` | `App`, `Screen`, `Device` and permissions |
| `src/alarms.rs` | Being opened at a chosen time, through `rd-timed` |
| `src/notifications.rs` | Posting notifications, through `rd-notifyd` |
| `src/runtime.rs` | The window and the event loop behind `run` |

A complete example is in [examples/tally](../../examples/tally/); see [docs/PACKAGES.md](../../docs/PACKAGES.md#writing-one).
