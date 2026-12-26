# rd-system-services

The basic services everything else relies on.

| File | Contents |
|---|---|
| `src/lib.rs` | What their rules share |
| `src/registry.rs` | The service manager's rules |
| `src/log.rs` | The log's rules |
| `src/config.rs` | The configuration's rules |
| `src/events.rs` | The event bus's rules |
| `src/bin/rd-servicemanager.rs` | Maps service names to sockets |
| `src/bin/rd-logd.rs` | Writes log records to the console |
| `src/bin/rd-configd.rs` | Keeps settings |
| `src/bin/rd-eventd.rs` | Passes events between programs |
| `tests/services.rs` | Tests of the services together |
