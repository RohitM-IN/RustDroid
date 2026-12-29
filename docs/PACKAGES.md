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
can uninstall; there is no screen for installing. Applications built into the image cannot be
removed.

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

`run` attaches the package to that boot, as there is no screen for installing. It stays installed
on the data partition afterwards. Running it again replaces it, even at the same version; a lower
version or a different key is refused.

The program runs as `/app/app`, with its assets in `/app/assets`, inside a sandbox
([ARCHITECTURE.md](ARCHITECTURE.md#sandbox)): it has no other files to read, none to write but its own saved data, and
is ended by a system call the sandbox does not allow. It gets no environment variables.

A permission must be listed in the manifest. Call `Device::ask` when the user does something that
needs it, and `Device::access` to look without asking. Expect it to be taken away later.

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
| `input`, `editor` | One line, or all the rest of the screen |
| `note`, `progress`, `empty` | How something went, how far it is, that there is nothing yet |
| `dialog` | A question before what cannot be undone |
| `text`, `note` | A paragraph, and a quiet line. Both wrap |
| `list(count, ..)` | Very many rows: only those on screen are made |
| `tiles(count, columns, ..)` | A grid of pictures with names, likewise |
| `grid` | Buttons, number-pad keys or chips in columns |
| `figures` | Large lines, as a clock's |
| `segmented`, `slider`, `stepper` | One of a few ways, a value along a track, a number up and down |
| `picture`, `viewer` | A picture on the page, or one to zoom and move about |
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

[examples/gallery](../examples/gallery/) shows every part; [Notes](../crates/rd-notes/src/main.rs)
is a complete application. Titles, details and notes are one line each, cut short if long.

A game or a drawing application implements `rd_sdk::App` instead and draws for itself.

## Toolkit

`rd_sdk::ui` describes a screen as a tree of rows, columns, grids, lists, labels and buttons, each
with the message to give when tapped or held. `screen.show(&view)` draws it, and
`view.tapped(rd_sdk::area(), x, y)` says what was chosen, so an application needs no coordinates.
It is laid out in the room the system gives, `rd_sdk::area()`. Calculator, Clock and Notes are written
with it.

It also has raised and dimming panels, quiet and dangerous buttons, text fields, progress bars,
sliders, pictures and grids of them. Files draws its menus and questions with it.

## Looks

An application says what a thing is, such as a heading or a dangerous button, not how it looks.
Colours are the theme's (`rd_ui::theme`); corners and text sizes are a `Design`, and each control
is painted by a `Skin` (`rd_ui::skin`). A new look implements `Skin`, overriding only what differs,
and is listed in `Look`; applications do not change.

## Screens and sharing

`rd_sdk::nav::Stack` holds the screens gone through, so that back behaves alike everywhere.

`device.share(text)` puts up "Share with", listing the applications whose manifest says
`takes_text = true`; the one chosen is opened and reads `device.received_text()`. Only the
application on screen can share, and at most 16 KiB.

`device.open_with(path)` is the same for a shared file, listing those whose manifest says
`takes_files = true`. Both the sender and the one chosen need `shared_files`.
