# rd-ui

Drawing for programs with a window: text, shapes, the theme and the window itself.

| File | Contents |
|---|---|
| `src/lib.rs` | `Canvas`, `Rect`, fonts, text, and finding what changed between two pictures |
| `src/paint.rs` | Smooth shapes, shadows, gradients and strokes |
| `src/theme.rs` | The dark and light colours |
| `src/window.rs` | A window on the compositor, which sends only changed areas |
| `src/notices.rs` | The system's list of notifications and the card that shows one |
| `src/sheet.rs` | A sheet that follows a finger up and down the screen and settles |

Also here, for every program with a window: `keep_running`, which reconnects after the compositor
restarts, and `theme::current`, the theme the user chose.
