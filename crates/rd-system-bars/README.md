# rd-system-bars

The system's bars: the status bar (time and network) along the top, which is pulled down for a panel of quick settings, and the Home bar along the bottom. The compositor keeps them above every application, so there is always a way home. The panel also asks [rd-lockscreen](../rd-lockscreen/README.md) to lock. The panel also lists notifications, newest first: a tap opens the application, the cross takes one away.

| File | Contents |
|---|---|
| `src/main.rs` | The three windows and what touching them does |
| `src/view.rs` | What they look like |
