# rd-clock

| File | Contents |
|---|---|
| `src/main.rs` | The application and what can be chosen in it |
| `src/model.rs` | What it knows, what a tap does and how it is kept |
| `src/alarms.rs`, `src/draft.rs`, `src/date.rs` | Alarms, the one being edited, days and dates |
| `src/wheels.rs`, `src/world.rs` | The wheels a time is set on, the cities |
| `src/store.rs` | Keeping it all, and the system's alarms in step |
| `src/settings.rs` | Ringtones, how long and how loud alarms ring, the week's first day |
| `src/ring.rs` | The notification and sound |
| `src/view/` | A file for each tab, for the settings and deleting, and what they draw |
| `manifest.toml` | Its package manifest |

The stopwatch and timer are kept in its own data, and `rd-timed` opens it when the timer is up.
