# rd-notifyd

The notification service, `rustdroid.notifications`. Applications post and cancel their own; the system lists and dismisses them, and can turn an application's off. They are not kept across a restart; which applications are turned off is, in `/data/rd-notifyd/blocked`.

| File | Contents |
|---|---|
| `src/main.rs` | Entry point |
| `src/service.rs` | Who may call what, and what is kept on disk |
| `src/notices.rs` | The notifications themselves and their limits |
