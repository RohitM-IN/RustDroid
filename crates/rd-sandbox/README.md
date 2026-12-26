# rd-sandbox

Shuts an installed application in before running it: its own file tree and namespaces, limits and a list of allowed system calls.

| File | Contents |
|---|---|
| `src/main.rs` | Builds the view, drops to the application's user and starts it |
| `src/filter.rs` | The system calls an application may make |

Anything not listed in `filter.rs` ends the application. See [docs/ARCHITECTURE.md](../../docs/ARCHITECTURE.md#sandbox).
