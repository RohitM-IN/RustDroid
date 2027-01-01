# rd-browser

The web browser: an address bar, a menu, tabs, a start page of shortcuts and recent sites, and search
through DuckDuckGo. [Servo](https://servo.org/) 0.9.0 loads, lays out and runs the pages.

- `src/browser/`: what the application is doing, and what taps and keys do to it.
- `src/ui/`: what is on the screen and what is where: `chrome.rs` (address and buttons),
  `menu.rs` (the three dots),
  `start.rs` (start page), `tabs.rs` (tab list).
- `src/engine/`: Servo: `tabs.rs`, `navigation.rs`, `input.rs` and `delegate.rs`, what Servo asks
  of the application.
- `src/address.rs`, `src/history.rs`: where typed text leads, and the recent sites.
- `pages/`: pages that come with it. Type `demo` for one that shows layout and JavaScript.

Unlike the rest of the system it needs glibc, C++ libraries and Mesa, so it is a workspace of its
own. [scripts/build-browser.sh](../../scripts/build-browser.sh), run by `scripts/build.sh`, puts it
and its libraries on `dist/rustdroid-browser.img`, mounted read only at `/opt/browser`. Recent
sites are kept in `/data/rd-browser`.

To look into a site without building the system, run this in the build container. It loads the
page headlessly, prints its console and what a script finds there, and leaves its
picture in `dist/probe.ppm`:

```sh
docker compose run --rm dev scripts/probe-browser.sh https://example.org [SECONDS [SCRIPT]]
```

Limits:

- **No video or sound.** YouTube says "Your browser can't play this video": Servo 0.9.0 has no
  Media Source Extensions, which its player needs, and is built without a media backend.
- It runs in a sandbox with its own user and group, sees only the files its profile lists, and is
  refused what applications are refused. The profile is in
  [rd-sandbox](../rd-sandbox/src/service.rs).
- Some sites do not draw: github.com stays blank below its header.
- The keyboard can cover the field being typed in.
