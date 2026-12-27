# rd-system-services

The basic services everything else relies on.

| File | Contents |
|---|---|
| `src/lib.rs` | What their rules share |
| `src/registry.rs` | The service manager's rules |
| `src/log.rs` | The log's rules: what is kept, and pages of it |
| `src/limit.rs` | How often a caller's records are kept |
| `src/config.rs` | The configuration's rules |
| `src/events.rs` | The event bus's rules |
| `src/bin/rd-servicemanager.rs` | Maps service names to sockets |
| `src/bin/rd-logd/` | Prints log records, keeps them and crashes on the data partition |
| `src/bin/rd-configd.rs` | Keeps settings |
| `src/bin/rd-eventd.rs` | Passes events between programs |
| `tests/services.rs` | Tests of the services together |
