# Code structure plan

Rule: one crate has one job, and something that will keep growing is built so that the part
you are not using costs nothing.

## Settings

One application, one process, one window. Inside it, each section is a crate of its own that
behaves like a small app.

| Crate | Contains |
|---|---|
| `rd-settings-kit` | What a section is: rows, groups, and the `Panel` trait |
| `rd-settings-network` | Network & internet |
| `rd-settings-apps` | Apps, and each app's page |
| `rd-settings-privacy` | Permission manager and each permission choice |
| `rd-settings-storage` | Storage |
| `rd-settings-display` | Display |
| `rd-settings` | The shell: home page, About phone, navigation, search and drawing |

- A section's page is created when it is opened and dropped when it is left. Before that it
  reads nothing and holds nothing.
- The home page asks each section only for its one-line summary.
- Sections do not depend on each other. One links to another's page by name, such as
  `privacy/storage-info/com.example.tally`.
- Search opens every section once, when the search page is opened.
- About phone stays in the shell, as part of the device's own information.

Adding a section: a new crate with `ENTRY`, `summary` and `open`, then one line in the shell's
list.

Why not a process for each section: starting a process and its window on every tap would make
opening a section slower, and search would have to start them all. Sections are our own code, so
there is nothing to isolate them from. If someone else's code ever adds settings, that is when a
section should become a process.

## The rest

All of these are done.

| Found | Change |
|---|---|
| Launcher, bar, dialog and settings shared one crate | A crate each |
| `rd-hello-service` held the example service and the test programs | The test programs moved to `rd-probe` |
| `rd-interfaces` was one long file | A file for each interface |
| `rd-compositor`'s window manager was one long file | Files for surfaces, stacking and input |
| `rd-system-services` held four services' logic in one file | A file for each service |

`rd-system-services` and `rd-hal-services` stay one crate each. Their services are already
separate programs and processes, and each is small; splitting them into crates would add files
and no independence.

Left as they are: init, the package, permission and application services, the sandbox, IPC and
the hardware layer each have one job.

## Keeping it this way

- A program or a settings section gets its own crate.
- A file that has two subjects is two files.
- Every crate has a README.
