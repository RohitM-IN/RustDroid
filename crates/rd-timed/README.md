# rd-timed

Keeps wake-ups for applications (`rustdroid.time`): at the time an application asked for, it is
opened again, even if it had been stopped. They are kept on the data partition, so they survive a
restart; one that came due while the device was off goes off at the next start.

An application sets, cancels and lists only its own, 16 at most, and only it is opened by them,
no more than once in ten seconds.

| File | Contents |
|---|---|
| `src/alarms.rs` | The alarms, when each is due, and their file form. No I/O |
| `src/service.rs` | The interface, saving, and opening applications |

Force stopping an application cancels its alarms.
