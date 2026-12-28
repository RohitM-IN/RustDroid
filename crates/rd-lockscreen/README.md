# rd-lockscreen

The lock screen service. It covers the screen at start and when asked through `rustdroid.lock`, and leaves when swiped up. It shows the newest notifications. It has no PIN or password, so it guards against stray touches and not against people.

| File | Contents |
|---|---|
| `src/main.rs` | The service: what it is asked and when the screen is up |
| `src/screen.rs` | The window and what a finger does to it |
| `src/view.rs` | What it looks like |
| `src/ripple.rs` | The mark under a finger |
