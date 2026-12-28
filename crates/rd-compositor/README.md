# rd-compositor

Owns the screen and the input devices. Every picture on screen is a window it composes, and it decides who receives each touch and key.

| File | Contents |
|---|---|
| `src/lib.rs` | The window manager's state. No I/O, so it and the three below can be tested |
| `src/surfaces.rs` | Creating, filling and removing windows; composing the screen |
| `src/stacking.rs` | Which windows are shown, and in what order |
| `src/motion.rs` | Applications opening and closing, and surfaces the system slides |
| `src/splash.rs` | The boot logo and the way from it to the home screen |
| `src/typing.rs` | The on-screen keyboard and the clipboard |
| `src/input.rs` | Where pointer and keys go; focus and events |
| `src/main.rs` | Threads for input, drawing and cleaning up, and the `rustdroid.window` calls |
| `src/tests.rs` | Tests of `lib.rs` |
