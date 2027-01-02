# Application packages

A package (`.rdpkg`) is a tar archive followed by its developer's signature. It is built, signed
and checked by `crates/rd-package`, and installed by `rd-packaged`. The launcher lists what is
installed.

## Making one

Put these in a directory:

| Path | Contents |
|---|---|
| `manifest.toml` | Who the application is (below) |
| `app` | The program: a static Linux executable |
| `assets/` | Optional data files |

```toml
id = "com.example.notes"    # two or more lowercase parts; never changes
name = "Notes"              # shown in the launcher, at most 30 characters
version = 1                 # an update must be higher
icon = "notes"              # optional; a symbol of the system's icon pack
permissions = []            # "network-state", "storage-info"
internet = false            # whether it may use the network; given at install, without asking
```

The icon pack has `settings`, `info`, `sketch`, `tally`, `browser`, `camera`, `phone`,
`messages`, `music`, `calendar`, `files`, `photos`, `clock`, `calculator`, `notes`, `maps`,
`weather`, `tasks`, `terminal`, `packages`, `recorder`, `monitor`, `network` and `vault`. Without
`icon`, or with a name the pack does not have, the application is shown by its initial.

Then, from the repository:

```sh
cargo run -p rd-package -- keygen developer.key
cargo run -p rd-package -- build my-app developer.key notes.rdpkg
cargo run -p rd-package -- verify notes.rdpkg
```

Keep `developer.key` secret and backed up, and out of version control. Updates must be signed with
the same key; a lost key cannot be replaced.

A package with `kind = "looks"` in its manifest holds themes and icon packs and no program. See
[Themes and icon packs](THEMES.md#making-a-theme-app).

## Format

| Bytes | Field |
|---|---|
| n | tar (ustar) archive |
| 8 | `RDPKG001` |
| 32 | Developer's Ed25519 public key |
| 64 | Signature of `rustdroid package 1\0` followed by the archive |

## What is refused

The signature is checked before the archive is read. Developers sign with their own keys, so a
valid signature identifies the developer and does not make the contents trustworthy:

- Anything but ordinary files: links, devices, directories, long-name and sparse extensions.
- Paths other than `manifest.toml`, `app` and `assets/...`; `..`, hidden names, over 100 bytes.
- A path listed twice, or a file that is also another's directory.
- More than 256 files, or a package over 32 MiB.
- A missing or invalid manifest, or a program that is not an ELF executable.

## Installing

`rd-packaged` serves `rustdroid.packages`. Only Settings (or root) may install and remove. Settings
uninstalls, and installs from Settings > Apps > "Install a package", which lists the `.rdpkg` files
in the shared folder and on the SD card. It shows what the application will have before anything is
installed, and installs the bytes it showed. A signature says that updates come from the same key,
not who holds it, so the developer is shown as not verified. Applications built into the image
cannot be removed.

- Each application is kept in `/data/apps/<id>/`, readable by all and writable only by the service.
- It gets a user ID from 10100, kept across updates and never given to another application.
- An update needs the same developer key and a higher version.
- Every change is prepared aside and renamed into place in one step. Unfinished work is deleted at
  the next start.

## Writing one

An application is an ordinary static program that depends on `crates/rd-sdk`: implement `App`
(how to draw, what a tap does) and pass it to `rd_sdk::run`. The SDK opens the window above the
Home bar, follows the theme, redraws only when the application's state changes and asks for
permissions.

For typing, `App::keyboard` asks for the system's keyboard and `App::typed` receives what is typed;
`Screen::field` draws a line of text. Pasting arrives through `App::typed` too: `App::multiline` says
whether it may break lines, `App::copy` gives what the copy key takes and `Device::copy` puts any
text on the clipboard. `Device::notify` posts a notification and `Device::cancel_notification` takes
it back.

The system stops an application left in the background. `App::save` returns what was showing, at most
16 KiB, and `App::restore` is given it after the next start. It is dropped when the user force stops
the application or the device restarts. What must last belongs in `Device::storage`. `Device::storage` keeps named files between runs, `App::drag` receives
scrolling, `Device::shared` gives the shared folder to an application whose manifest says
`shared_files = true`, `App::every` asks for regular updates and `Device::system` describes the device.
The same applications can ask for the shared pictures and sounds with their details (`Device::media`,
and `Device::media_version` to learn of changes) and for a small picture of one (`Device::thumbnail`, whose `picture()` is that picture if there is one).

For what must happen while the application is not on screen, `Device::schedule` leaves `Work` with
the system and `App::work` does it. The work has a number of the application's own, and may wait
(`after`), repeat (`every`, at most once in 15 minutes) and need a network or external power. The
system starts the application for it, without showing it, if it has been stopped, and keeps the
work across restarts of the device. `work` returns `false` to have it tried again later: after
30 seconds, then twice as long each time, up to an hour. Nothing else in the application happens
while it works, so it must be quick. An application may leave 16; force stopping it drops them.

[examples/tally](../examples/tally/) is a complete application in a workspace of its own. Copy it,
change the `id` and `name` in `manifest.toml`, and point the `rd-sdk` dependency at this
repository. Then, after `scripts/build.sh` has made the system image:

```sh
# Build and pack: writes dist/tally.rdpkg.
docker compose run --rm dev scripts/app.sh examples/tally
# The same, then boot with it installed and see the screen (see BUILDING.md).
docker compose run --rm -e RD_VNC=1 --publish 127.0.0.1:5999:5900 dev scripts/app.sh examples/tally run
```

The container sees only this repository, so the application's directory has to be inside it.

The first build makes a developer key, `dist/developer.key` (`RD_KEY` names another). Move it
somewhere safe for anything you give to others.

`run` attaches the package to that boot, so nothing has to be tapped. It stays installed
on the data partition afterwards. Running it again replaces it, even at the same version; a lower
version or a different key is refused.

The program runs as `/app/app`, with its assets in `/app/assets`, inside a sandbox
([ARCHITECTURE.md](ARCHITECTURE.md#sandbox)): it has no other files to read, none to write but its own saved data, and
is ended by a system call the sandbox does not allow. It gets no environment variables.
It may use 384 MB of memory, and is ended if it takes more, 64 threads, and 512 MB of storage.

A permission must be listed in the manifest. Call `Device::ask` when the user does something that
needs it, and `Device::access` to look without asking. Expect it to be taken away later.

An application whose manifest says `internet = true` may use the network, through Rust's
`std::net`. As on Android, it is given at install without asking. The user can turn it off in
Settings, on the application's page or under Privacy, which stops the application so that it takes
effect. Calls that wait for the network stop the screen, so keep them short or on a thread of
their own.

To fetch from the web, `rd_sdk::fetch(address, limit)` takes an `https` or `http` address, goes
through the network's proxy if it has one, follows redirects (never from HTTPS to HTTP) and
gives back the whole body. A server is trusted if its certificate leads to an authority Mozilla
trusts. It sends only a plain request for the address: for anything else, use `std::net` and a
library. Without the
network, whether never asked for or turned off, making a network socket fails with "permission
denied".

## Design system

`rd_sdk::design` is the way to make an application. You say what is on the screen; the system
decides how large it is, where it goes, how it scrolls, when the keyboard shows and what the back
gesture does. No coordinate or size is written.

```rust,ignore
use rd_sdk::design::{App, Page, item, run};
use rd_sdk::Device;

#[derive(Clone, PartialEq, Default)]
struct Lamp { on: bool }

#[derive(Clone)]
enum Msg { Toggle }

impl App for Lamp {
    type Msg = Msg;
    fn page(&self) -> Page<Msg> {
        Page::new("Lamp").item(item("Power").switch(self.on, Msg::Toggle))
    }
    fn update(&mut self, _: Msg, _: &mut Device) {
        self.on = !self.on;
    }
}

fn main() {
    run(Lamp::default())
}
```

| Part | Use it for |
|---|---|
| `Page::new(title)` | One screen. `back` gives it a way back, `action` and `danger` buttons in the bar (two beside back) |
| `tabs` | Ways of looking at the same thing |
| `header`, `item`, `items`, `section` | Many of the same thing. An item has `detail`, `art`, `progress`, `tap`, `hold` |
| `item(..).switch` | A setting that takes effect at once |
| `item(..).check` | Something included or not |
| `item(..).radio` | The one chosen of several |
| `gap` | Room between groups that have no header |
| `button` | The one main action of a page (`Tone::Usual`), another beside it (`Quiet`), what cannot be undone (`Danger`) |
| `field`, `secret_field`, `text_area` | One line, a password, or several lines, with a cursor. `keyboard` and `submit` say what is typed and what Enter does |
| `dropdown`, `search`, `chips` | One of many, something to look for, filters |
| `row`, `column`, `card`, `scroll`, `panes` | Parts side by side, together, in a box of their own, or in two panes |
| `sheet`, `drawer`, `floating`, `snackbar` | What lies over the page |
| `close`, `confirm`, `more`, `popup` | A form over the page, the three dots and short lists that drop down |
| `nav_symbols`, `round` | A floating bar with symbols, and round buttons for what is done here |
| `refresh`, `reorderable` | Pulled down to fetch again, dragged into another order |
| `calendar`, `clock`, `dial` | A date or time chosen from a grid or a clock face |
| `icon`, `rich`, `tip` | A symbol button, text of several styles, a name shown under a resting finger |
| `note`, `progress`, `empty` | How something went, how far it is, that there is nothing yet |
| `dialog` | A question before what cannot be undone |
| `text`, `note` | A paragraph, and a quiet line. Both wrap |
| `list(count, ..)` | Very many rows: only those on screen are made |
| `tiles(count, columns, ..)` | A grid of pictures with names, likewise |
| `grid` | Buttons, number-pad keys or chips in columns |
| `figures` | Large lines, as a clock's |
| `segmented`, `slider`, `stepper` | One of a few ways, a value along a track, a number up and down |
| `picture`, `viewer` | A picture on the page, or one to zoom and move about |
| `time`, `date` | A time of day or a date, set by stepping each of its parts |
| `spinner` | Something waited for, with no telling how long |
| `crumbs` | The way to where this is |
| `tool`, `nav` | A bar that stays at the bottom |
| `toast` | A passing word over the bottom |
| `dialog`, `menu` | A question, or a list of choices. May hold an input or a progress bar |
| `drawing` | What no other part shows: the application draws it, and may take taps and drags |
| `typing` | The keyboard for an editor the application draws |

`Height::Fill` shares what the other parts leave, so a page can fill the screen.

Sizes are in units. Each device model has a profile ([board/qemu-x86_64/device.conf](../board/qemu-x86_64/device.conf))
with its screen's width, height and pixels to a unit, and the heights of the status bar, Home bar and
keyboard, so parts are as large on a denser screen. Content is one column, at most 600 units wide. How it looks is the theme's look (below).

[examples/gallery](../examples/gallery/) shows every part. Calculator, Clock, Notes, Files,
Settings and Device info are written with it. Paragraphs, notes, a row's detail and a dialog's text
wrap; titles are one line, cut short if long. A page with another title or `key` slides in by itself.

A game or a drawing application implements `rd_sdk::App` instead and draws for itself.

## Downloads

For a file the user keeps, `Device::download(url, name)` has the system fetch it into the shared
`Download` folder, as Android's `DownloadManager` does. It carries on when the application is
closed and after a restart, waits while there is no network, and asks for only the rest of a
file that was cut off, if the server allows. A notification shows how far it has got, and its
cross stops it. A file of the same name is not replaced: the new one is numbered.

It needs `internet = true`, and not `shared_files`: an application without that cannot read the
file back. `Device::downloads` lists this application's, and `Device::cancel_download` stops or
forgets one. An application may have 16 unfinished. [examples/download](../examples/download/)
is a sample.

## Crash reports

When an application panics or otherwise ends as it should not have, the system keeps a report: how
it ended, its version, where it panicked and the stack. An error it catches and deals with is
reported the same way:

```rust,ignore
if let Err(error) = send_request() {
    rd_sdk::report(&error);
}
```

That report has the error's type, which variant it was, the chain of what caused it
(`Error::source`) and the stack where it was reported. A Rust error does not remember where it was
made, so report it close to where it arose.

A developer reads reports with [`rdb crashes`](BUILDING.md#the-developer-tool), and the user under
Settings > About phone > Crash reports. Nothing sends them anywhere.

**For a stack with names and line numbers**, the application keeps them, in its `Cargo.toml`:

```toml
[profile.release]
debug = "line-tables-only"
strip = false
```

A report may reach anyone, so it takes only what cannot hold a secret:

- Names of types and functions, files and line numbers, which come from the compiled program.
- A panic's message only if written in the source: `panic!("no account")` is kept,
  `panic!("no account {name}")` and `expect` are not. An error's message is never kept, nor its data.
- Nothing the application prints.

The system also clears a panic's message of what looks like a key, an address or a long number,
which is a second guard and cannot know every secret: write none into your source.
[examples/crash](../examples/crash/) is a sample.

## Looks

The user may also ask for larger text or high contrast, which applications get without doing
anything. An application says what a thing is, such as a heading or a dangerous button, not how it looks.
Colours are the theme's (`rd_ui::theme`); corners and text sizes are a `Design`, and each control
is painted by a `Skin` (`rd_ui::skin`). A new look implements `Skin`, overriding only what differs,
and is listed in `Look`; applications do not change.

## Screens and sharing

`rd_sdk::nav::Stack` holds the screens gone through, so that back behaves alike everywhere.

`device.share(text)` puts up "Share with", listing the applications whose manifest says
`takes_text = true`; the one chosen is opened and reads `device.received_text()`. Only the
application on screen can share, and at most 16 KiB.

`device.open_with(path)` does the same with a file, listing the applications whose manifest says
`takes_files = true` and whose `file_types`, such as `["txt", "md"]`, hold the file's ending;
one with no `file_types` takes any file. Neither needs `shared_files`. The one chosen reads
`device.opened()`: the file itself where both have `shared_files`, and otherwise a copy in its
own storage, kept until the next one, so writing to it changes nothing of the sender's.

The user may choose "Always" on that sheet. The choice is for files of that ending from that
application only, so that no application decides who is given another's files. It is listed, and
forgotten, under "Default apps" at the end of Settings > Apps.

`device.pick(&["txt"])` puts up the system's file picker, and `device.save_to("name.txt", bytes)`
asks where to keep a file. `App::update` then finds how it went in `device.chosen()`: for a file
opened, the path of a copy in the application's own storage, kept until the next one. Neither
needs `shared_files` nor a permission: the user's choice gives access to that one file. Only the
application on screen can ask, and a file of up to 512 MB can be passed.
