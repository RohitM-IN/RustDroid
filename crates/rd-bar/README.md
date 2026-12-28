# rd-bar

The system's bars: the status bar (time and network) along the top, which is pulled down for a panel of quick settings, and the Home bar along the bottom. The compositor keeps them above every application, so there is always a way home.

| File | Contents |
|---|---|
| `src/main.rs` | The three windows and what touching them does |
| `src/sheet.rs` | How the panel follows a finger and settles |
| `src/view.rs` | What they look like |
