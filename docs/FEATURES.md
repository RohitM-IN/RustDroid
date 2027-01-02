# Features, compared with Android

The aim is what Android does, written in Rust, with our own API. Android is the guide to what a
feature does, not to how it is built. Some parts stay in other languages: the Linux kernel and
its drivers, firmware, and probably a browser engine.

**Done** works today. **Partly** works with limits. A number is the planned version
([ROADMAP.md](ROADMAP.md)).

## System

| Feature | Status |
|---|---|
| Boot, supervision, orderly shutdown | Done |
| Services and messages between processes | Partly: the file index, settings and notifications push changes; the rest are asked |
| Settings and configuration | Partly: few settings |
| Updates with two system slots and rollback | Partly: in the virtual machine only; real device 0.10 |
| Verified boot | 0.10 |
| Ending applications when memory is short, resource limits | Partly: fixed limits per application; 0.10 |
| Power and battery | Partly: the battery's state, simulated; no suspend or wake locks |

## Applications

| Feature | Status |
|---|---|
| Signed packages: install, update, remove | Done |
| A screen to install packages | Done: developers are not yet verified |
| Lifecycle: foreground, background, stopped | Done |
| Saved state | Partly: Calculator, Notes and Files; kept until restart |
| Permissions, asked when first used | Partly: network list and storage figures only |
| A user and a sandbox for each application | Done |
| Intents, share and "Open with" | Done: text, or one file, handed to an application the user chooses |
| Alarms | Done: they ring although the application is stopped |
| Background work, wake locks | Partly: one-off and repeating work, waiting for network or power; no wake locks |
| Notifications | Partly: title and a line of text, with sound, a pop-up and up to three buttons; turned off per application, or quietened with "Do Not Disturb". No choice of sound or ranking |
| SDK for developers | Partly: native Rust only ([UI toolkit](UI-TOOLKIT.md)) |
| Store and automatic updates | Not scheduled |
| Running Android applications | Later |

## Screen and input

| Feature | Status |
|---|---|
| Windows, system bars, dialogs | Partly: one application at a time |
| Touch | Done: several fingers |
| Gestures | Partly: home (the application follows the finger), recent applications, back, the panel and unlock |
| Recent applications | Partly: swipe up from the Home bar and hold for pictures of those used lately, to open or remove; not kept across a restart |
| Status bar and quick settings | Partly: time, network, battery, notifications and alarms; network, brightness, theme and lock from the panel |
| Keyboard | Partly: one for the system; English only, no suggestions |
| Clipboard | Partly: text only |
| Themes | Done |
| GPU drawing | 0.10 |
| Rotation, other screen sizes, several screens | Not scheduled |
| Home screen widgets, split screen | Not scheduled |

## Files and media

| Feature | Status |
|---|---|
| Shared folder and SD card, file manager | Done |
| File index, kept up to date as files change | Done: shared folder and SD card |
| Media library with track details and thumbnails | Partly: pictures and sounds in the shared folder and on the SD card; no video |
| File picker | Partly: "Open" and "Save to" one file, copied; no multiple files, folders or lasting access |
| Sound playback | Done: common formats |
| Audio focus | Done: sound waits for an alarm, or is lowered under a short sound |
| Media controls | Partly: previous, play and next in the panel, on the lock screen and from media keys; no cover art or slider there |
| Sound recording | 0.11 |
| Video | Not scheduled |
| Camera | 0.11 |

## Network and devices

| Feature | Status |
|---|---|
| List of network interfaces | Done |
| Internet for applications, network setup | Partly: applications that ask get the network; address, name servers and proxy set in Settings (IPv4 only) |
| Wi-Fi | Partly: simulated; open, WPA2 and WPA3 networks, hidden ones too, in Settings. More settings 0.8 |
| Bluetooth, location, telephony and SMS | 0.11 |
| Sensors | Partly: accelerometer, light and proximity, replayed from a real phone; nothing acts on them yet |
| Fingerprint and face unlock | 0.11; face not scheduled |
| NFC, USB modes | Not scheduled |

## Security, care and reach

| Feature | Status |
|---|---|
| Lock screen, encrypted data | Partly: swipe or PIN to unlock; data is not encrypted; the rest in 0.10 |
| SELinux-like policy | Not scheduled |
| Backup, restore, factory reset | Partly: factory reset; backup and restore 0.9 |
| Developer tool like `adb`, logs, crash reports | Partly: `rdb` installs, starts, copies files and reads logs and crashes, which Settings shows too; no shell |
| Accessibility | Partly: larger text and high contrast; no screen reader (1.0) |
| Other languages, scripts and input methods | 1.0 |
| Several users, work profile | Not scheduled |
