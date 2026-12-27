# rd-health

Decides whether a boot succeeded, and tells the host.

It asks the compositor whether everything has started and the home screen is drawn, then watches
that no service goes away for a few seconds. The result is one line on the console and, when the
machine has the `org.rustdroid.control` serial port, a line of JSON on it (see
`rd-interfaces/src/boot.rs`). After three minutes without success it reports failure.

| File | Contents |
|---|---|
| `src/main.rs` | Asking and reporting |
| `src/watch.rs` | When a boot counts as successful |
