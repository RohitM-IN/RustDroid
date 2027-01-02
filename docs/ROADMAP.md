# Roadmap

Where RustDroid stands, what is next, and what is left. As of 2 January 2027.
[FEATURES.md](FEATURES.md) compares what there is with Android, feature by feature.

## Progress

| Target | By effort | By feature count |
|---|---|---|
| **Matching AOSP, the end goal** | **about 14%** | under 45% |
| 1.0, a phone usable every day | about 37% | 57% |

AOSP `███░░░░░░░░░░░░░░░░░` 14%\
1.0&nbsp; `███████░░░░░░░░░░░░░` 37%

### By effort

Each area has a size in points, relative to the others, and a share done. Both are judgement, not
measurement, so read the totals as rough: they could easily be out by a third, and the AOSP one is
more likely too high than too low.

| Needed for 1.0 | Size | Done |
|---|---|---|
| Boot, init, services and IPC | 8 | 90% |
| Compositor, input, home screen and system bars | 10 | 75% |
| Application platform, sandbox, SDK and toolkit | 12 | 70% |
| Services for applications | 10 | 65% |
| Included applications | 8 | 60% |
| Network | 6 | 70% |
| Browser | 8 | 30% |
| A real phone and its drivers | 20 | 10% |
| GPU drawing | 8 | 0% |
| Camera, Bluetooth, telephony, location, fingerprint | 20 | 0% |
| Encryption, verified boot and updates | 8 | 20% |
| Recent apps, developer tool, backup and reset | 6 | 80% |
| Accessibility and languages | 8 | 5% |
| Stability and security review | 6 | 10% |
| **Total to 1.0** | **138** | **37%** |

| Needed for AOSP as well | Size | Done |
|---|---|---|
| Android applications: ART, framework bridge and services | 150 | 0% |
| Compatibility testing | 20 | 0% |
| Rotation, screen sizes, split screen, widgets | 10 | 0% |
| Video and codecs | 8 | 0% |
| NFC and USB modes | 4 | 0% |
| SELinux-like policy and face unlock | 8 | 0% |
| Several users and work profile | 6 | 0% |
| A stable platform API | 5 | 0% |
| **Total to AOSP, with the above** | **349** | **14%** |

Change the sizes or shares as work shows them to be wrong, and work the totals out again as the
sum of size times share, over the sum of sizes. React Native is not part of AOSP and is not counted.

### By feature count

| Area | Done | Partly | Not started | Complete |
|---|---|---|---|---|
| Applications | 6 | 5 | 0 | 77% |
| Files and media | 4 | 3 | 2 | 61% |
| System | 1 | 5 | 1 | 50% |
| Screen and input | 2 | 6 | 1 | 56% |
| Network and devices | 1 | 3 | 2 | 42% |
| Security, care and reach | 0 | 4 | 1 | 40% |
| **All, to 1.0** | **14** | **26** | **7** | **57%** |

Each row of [FEATURES.md](FEATURES.md) counts once, "Done" as 1, "Partly" as a half and anything
else as nothing. The figure to 1.0 leaves out the 8 rows marked "Later" or "Not scheduled"; the
AOSP one counts them. It reads higher than effort does because the largest jobs, such as running
Android applications, are one row each. Update the table when a row of FEATURES.md changes.

## Versions

| Version | Theme | Contents | Status |
|---|---|---|---|
| 0.1 | Bootable foundation | Linux boot, Rust init, supervision, QEMU x86-64 | Done |
| 0.2 | Infrastructure | IPC core and Unix socket transport, service manager, logging, configuration, events, platform API | Done |
| 0.2.1 | Hardening | A user per service, per-user connection limit, persistent data partition | Done |
| 0.3 | Hardware abstraction | Display, input, storage and network interfaces | Done |
| 0.4 | Graphics | Compositor, window manager, input manager, launcher, settings | Done |
| 0.5 | Application platform | Native runtime, lifecycle, package manager, permissions | Done |
| 0.6 | Mobile hardware | ARM64, display, touch, Wi-Fi, audio, sensors, power | Done, simulated |
| 0.7 | System services for applications | Alarms, notifications, saved state, media library, file picker, clipboard, keyboard, audio focus, background work | Done |
| **0.8** | **Network** | Internet permission, network setup, Wi-Fi settings, network time, HTTPS, downloads | Done, simulated |
| 0.9 | Daily use and developers | `adb`-like tool, logs, recent apps, status bar, media controls, default apps, screenshots, backup, reset, initial setup | In progress: 12 of 14, and initial setup but for restoring |
| 0.10 | Real device | A first phone, GPU drawing, memory limits, lock screen, encrypted data, verified boot, updates | |
| 0.11 | Phone hardware | Sensors, location, recording, camera, Bluetooth, telephony, fingerprint | |
| 1.0 | Usable as a daily phone | Languages, accessibility, browser, stability and security review | Browser started early |
| Later | [AOSP parity](#aosp-parity-the-end-goal) | Android applications, and the rest of what AOSP does | |
| Later | [React Native](#react-native-applications) | Applications written with React Native | |
| Later | [Augmented reality](#augmented-reality) | Placing things in the camera's view of the room |

Versions after 0.8 are an order of work, not a promise of dates, and will change as we learn.

## 0.8, network

In the order to do them. Each builds on those above it.

Done:

- [x] Wi-Fi networks listed and joined in Settings (simulated; open and WPA2)
- [x] Internet permission for installed applications (`internet = true` in the manifest), which
      the user can turn off in Settings

To do:

1. [x] Network setup: address, name servers and proxy set by hand, and saved networks listed and
       forgotten. Laid out as Android does it, with a Wi-Fi switch and a details page for each network.
       The proxy has not been tried with a real one, and the browser takes a change to it
       only when it starts
2. [x] More Wi-Fi settings: hidden networks and WPA3
3. [x] The right icon in the status bar over Wi-Fi, which shows the wired network's too
4. [x] Airplane mode, and network switches in quick settings that switch something. With no modem,
      the emulator's wired network stands in for mobile data, and airplane mode switches it off too
5. [x] Tests for a wrong password, forgetting a network and joining again after a restart. A
      network refusing its password now asks for it again
6. [x] Network time, as secure connections are refused when the clock is wrong. Asked of
      `pool.ntp.org`, and switched off in Settings under Date & time
7. [x] Secure connections (HTTPS) for applications in the SDK and for the Theme Store
8. [x] Downloads: carried on in the background, with progress in a notification, whose cross
       stops them

Not decided, and holding nothing up: how an application is verified. The internet is meant to be on
by default only for verified ones; until then it is on for every application that asks.

## What is left, by version

0.8 is above. What is partly built and still open is under
[Known issues](#known-issues-and-where-to-carry-on). Each list is in the order to do it.

### 0.9: daily use and developers

Tools first, as they make everything after them quicker to build.

- [x] An `adb`-like developer tool, [`rdb`](BUILDING.md#the-developer-tool)
- [x] A reader for logs and crash reports, on that tool and on the device (About phone)
- [x] Recent apps: swipe up from the Home bar and hold
- [x] A fuller status bar and quick settings: brightness, every notification, and icons for
      notifications and alarms. The [buttons left](#quick-settings-buttons-still-to-implement) come
      with what they switch
- [x] [Look and feel](#look-and-feel-brought-forward): ripple, page transitions, swipe up to go home
- [x] Notifications with sound, buttons and pop-ups, with "Do Not Disturb" and "Mute"
- [x] Media controls: previous, play and next in the panel, on the lock screen and from media
      keys, with songs that follow on while Music is stopped
- [x] Share and "Open with": an application says which files it opens, and one that cannot read
      the shared folder is given a copy
- [x] Default apps: "Always" on "Open with", listed and forgotten in Settings
- [x] A screen to install packages: Settings > Apps, from downloads or the SD card, showing
      what it will have first
- [x] Screenshots: power and volume down, or the Print Screen key, kept in the shared folder
- [ ] Backup and restore. Planned: one file on the SD card or in the shared folder, encrypted with
      a passphrase the user types (forgotten, the backup cannot be restored), holding what apps
      have saved, shared files, settings, permissions and saved networks; restored from Settings or
      in setup. Installed packages are not kept, so an app's data returns once it is installed
      again
- [x] Factory reset: About phone > Erase all data, after the PIN if there is one; the SD card is
      kept
- [ ] Initial setup, below: done but for restoring a backup

#### Initial setup (important)

What a new or reset device walks through before the home screen, as Android's setup wizard does. It
comes last in 0.9, as it uses Wi-Fi (0.8), backup and factory reset. The steps, in the order shown:

1. [x] Language: only English until 1.0
2. [x] Country or region, which sets time zone, formats and later Wi-Fi channels
3. [x] Join Wi-Fi
4. [x] Date, time and time zone, filled in from the network
5. [x] Check for a system update: the step is there but skipped internally for now, until updates
       work on a device (0.10)
6. [ ] Restore from a backup
7. [x] Set a screen lock

Steps that can wait can be skipped, and setup is shown only once.
Done but for restoring, which waits for backups: the launcher opens it until it has been
finished.

### 0.10: real device

- [ ] Choose a first phone (a decision to make early, as its drivers shape the rest)
- [ ] Boot on it, with display, touch, storage and Wi-Fi drivers
- [ ] GPU drawing
- [ ] End applications when memory is short
- [ ] Suspend and wake locks
- [ ] A key service, then encrypted data
- [ ] A full lock screen, with passwords and patterns
- [ ] Verified boot
- [ ] Updates and rollback on the device, and the setup step that checks for them

### 0.11: phone hardware

- [ ] Sensors that act on something, such as rotation or brightness
- [ ] Location
- [ ] Sound recording
- [ ] Camera
- [ ] Bluetooth
- [ ] Telephony and SMS
- [ ] Fingerprint, which needs the key service of 0.10

### 1.0: usable as a daily phone

- [ ] Other languages, scripts and input methods, with fonts for them
- [ ] Keyboard suggestions
- [ ] A screen reader and other accessibility
- [ ] Browser: the ARM64 build
- [ ] Browser: sites that do not draw
- [ ] Browser: video and sound
- [ ] Stability review
- [ ] Security review

## Known issues and where to carry on

Also done since 0.7: Clock rebuilt, alarms ringing over the lock screen, the Theme Store with
icon packs and fonts, Music, Files, Settings, Themes and Sketch redesigned, hardening of the kernel
and sandboxes, the ARM64 build, and the light theme put right.

Before the merge into `main` on 1 January 2027 the whole suite and the ROM flashing test passed, and
on ARM64 the build and the `restart`, `shutdown`, `hardware-permissions` and `wifi` boot tests.

Status bar and quick settings:

- [ ] Brightness dims the picture, as QEMU has no backlight; a real device must set its own (0.10)
- [ ] Scrolling the notifications has no boot test, and a list that scrolls cannot be swiped
      closed by its cards
- [ ] A notification shows as its application's icon, not one of its own

Media controls:

- [ ] Only 24 songs are queued ahead and 8 behind, so with Music stopped that is as far as it goes
- [ ] The players in the panel and on the lock screen have no cover art or slider
- [ ] A headset's buttons have not been tried; only a keyboard's media keys in QEMU

Recent apps:

- [ ] The overview opens when the finger is lifted, and does not follow it up as Android does
- [ ] The list and the pictures are lost at a restart, and an application stopped for being long
      in the background has no picture
- [ ] A card cannot be pinned, split with another or have its text copied

Developer tool:

- [ ] A computer is not asked to be trusted, as Android asks: needed before a real device (0.10)
- [ ] No shell, screenshots or forwarding of ports
- [ ] What an application prints does not reach the log, so a crash report says how it ended and
      not why. An application's report has the error's type, its causes and the stack
      ([PACKAGES.md](PACKAGES.md#crash-reports)); the system's own programs are built without names
      and line numbers, and its services report nothing of themselves
- [ ] The pages on the device cannot be filtered, shared or cleared, and list the newest 100
- [ ] Not run from Windows itself

Downloads:

- [ ] Nothing lists them for the user, or offers a failed one again
- [ ] The browser does not use them
- [ ] Carrying on after a restart, and stopping when an application is uninstalled or loses
      the network, have no boot test

Notifications, permissions and applications:

- [ ] A button on a notification always opens its application; none acts without that
- [ ] There is one notification sound; applications cannot choose it or rank their
      notifications, and "Do Not Disturb" lets no application through
- [ ] Buttons are not offered on the lock screen
- [ ] Permissions cover only the network list and storage figures
- [ ] Only Calculator, Notes and Files save their state, and only until restart

Default apps and installing packages:

- [ ] A default is kept for files only, by ending and by the app that sends them
- [ ] A developer is shown as not verified, until how apps are verified is decided
- [ ] A package cannot be opened from Files or from its download; it is found under Settings > Apps,
      no more than two folders deep

Screenshots:

- [ ] An app cannot keep its screen out of a screenshot or of recent applications
- [ ] Power and volume down have only been sent by QEMU

Setup and factory reset:

- [ ] A country sets the time zone only, not formats or Wi-Fi channels
- [ ] Joining Wi-Fi and setting a PIN from within setup have no boot test
- [ ] A reset removes files without overwriting them, so they could be recovered from the flash
      until data is encrypted (0.10)

Picking files:

- [ ] Several files or a whole folder cannot be picked
- [ ] An application cannot keep access to what was picked

Theme Store:

- [ ] A store that is not on the computer running the emulator
- [ ] Downloadable fonts, and Always On Display with its own tab
- [ ] A standard list of icon names (`mail`, `maps`, `bank`, `shopping` and so on), so that
  packs and applications use the same words
- [ ] A small preview file for each pack in the store, which now downloads whole packs to list
  them and holds them all in memory; a large pack has not been tried

Browser (it has the three dots and a floating bar now):

- [ ] Chinese and other scripts draw as boxes: the system ships no font for them

File picker:

- [ ] A file is passed as a copy: an application cannot write back to the one it opened
- [ ] No screen test of the picker uses an application without `shared_files`, or the SD card, or
      scrolls the list
- [ ] "Share" carries text only, and "Open with" one file at a time

Media library:

- [ ] A progressive JPEG over 24 megapixels has no thumbnail, and TIFF is not read
- [ ] Tags in WAV files are not read, so those are listed by name
- [ ] Music cannot yet browse by artist or album
- [ ] A file's own cover art has been looked at in Music's list, not in its players
- [ ] Very large JPEGs have not been opened inside the running system, only in the picture code

Look and applications (black theme with a coral accent, Clock redone; still to do):

- [ ] Sketch's paper does not fill the width: it keeps the shape drawings were saved in
- [ ] Music lost its moving extras: the page sliding up, the bars over the song playing and the
  glow behind the play button
- [ ] The volume keys have only been sent by QEMU's monitor, the level does not show over the
  lock screen, and there is no mute key
- [ ] Clock: snooze running out and the calendar have not been tried on screen
- [ ] A ringing alarm or timer left unanswered stays over the lock screen until answered
- [ ] The screen tests cover a timer over the lock screen, but not an alarm or a PIN

Design system ([UI-TOOLKIT.md](UI-TOOLKIT.md) lists what is missing beside Android's):

- [ ] Not tried on screen: tooltips, holding a card, drag to reorder, pinch zoom in the picture
  viewer, the send and email keyboards, and two panes side by side, which needs a wider screen
- [ ] Not tried on screen: closing the drawer by back or by tapping outside, tapping chips,
  typing a password, and badges (nothing shows one)
- [ ] Only the gallery uses `drawer`
- [ ] The gallery test opens each part but works few of them: it follows what is shown, not
  whether it is drawn right

Audio focus:

- [ ] Nothing calls `chime` yet, so lowering is covered by a unit test only
- [ ] A chime is cut off if the track under it ends first
- [ ] While an alarm rings, Music and the media controls show it as what is playing
- [ ] Not yet listened to by ear

Building on Windows:

- [ ] Screen tests time out when run from the mounted Windows folder; run them from a copy on
  the container's own disk

## AOSP parity: the end goal

The aim is to match AOSP. 1.0, a phone usable every day, is a stage on the way and not the end.

Get these right early, as each costs more to change the more is built on it:

| Area | Why early | Planned |
|---|---|---|
| A real device and ARM64 | QEMU does not show how drivers, the GPU, power or memory pressure behave. Phone drivers are mostly written for Android's interfaces, so the choice of the first phone matters | 0.6 step 6, 0.10 |
| GPU drawing | The system draws in software, and changing that touches the compositor and the SDK | 0.10 |
| Services that behave as Android's do | Android applications will need them behind the framework bridge | From 0.7 |
| A stable platform API | Applications from others must not break between versions | Not scheduled |

What AOSP has that no version above covers:

- [ ] Android applications: ART, the framework bridge and the framework services behind it
- [ ] Compatibility testing: a measure of how close we are, such as parts of Android's compatibility tests
- [ ] Screens and windows: rotation, other sizes, several screens
- [ ] Split screen and home screen widgets
- [ ] Video, and the codecs that go with it
- [ ] NFC
- [ ] USB modes
- [ ] An SELinux-like policy
- [ ] Face unlock
- [ ] Several users and a work profile
- [ ] A stable platform API
- [ ] A store and automatic updates for applications from others, which AOSP itself leaves to others

"Partly" in [FEATURES.md](FEATURES.md) is a gap too: many such features are simulated or cover
only the simplest case.

## React Native applications

The aim is to support applications written with React Native. It is not scheduled. Today
applications are Rust programs built on `rd_sdk`, and there is no React Native port for them.
[REACT-NATIVE-PLAN.md](REACT-NATIVE-PLAN.md) has the plan.

| Step | Contents |
|---|---|
| 1 | A tree of nodes in the design system, with flexbox layout ([UI-TOOLKIT.md](UI-TOOLKIT.md)) |
| 2 | A JavaScript engine, such as Hermes, built for the system and packaged for applications |
| 3 | A renderer from React components to `rd_sdk::design` |
| 4 | Bridges to the system APIs, under the same permissions as Rust applications. [Craby](https://github.com/leegeunhyeok/craby), which makes bindings for native modules in Rust, is a candidate, not yet tried |
| 5 | Packaging and developer tools, so that a React Native project builds into a package |

## Augmented reality

Asked for, and not scheduled. It is not part of AOSP, so it is not counted in the percentages:
Android phones get it from ARCore, which is Google's and closed, so RustDroid cannot ship it and
would need its own. It rests on things not yet built:

| Step | Contents | Comes with |
|---|---|---|
| 1 | Camera, with the time of each frame | 0.11 |
| 2 | Gyroscope and accelerometer, calibrated and timed against the camera | 0.11 |
| 3 | GPU drawing | 0.10 |
| 4 | Tracking where the phone is, from both, and finding flat surfaces | New work, the hardest part |
| 5 | An API for applications to draw into the scene | SDK |

None of it can be judged in QEMU, which has no camera moving through a room.

## Quick settings: buttons still to implement

The panel is laid out as a phone's is. These are drawn, and only say "Work in progress":

- [ ] Edit (rearrange the buttons) and More
- [ ] Vibrate
- [ ] Bluetooth, Auto-rotate, Flashlight, Location and Hotspot

Wi-Fi, mobile data, airplane mode, the brightness, Mute, Do Not Disturb and the track buttons
do something. The rest, vibrate among them, come with their hardware.

## Look and feel: brought forward

Done: a status bar with a pull-down panel of quick settings, apps animating as they open and
close, the panel following the finger, and lists in applications carrying on after a flick.
How it feels has not been judged by eye yet.

Also done: a ripple under the finger in Settings and in applications written with the design
system; pages that give way to one another in Settings, on the way in and back; applications
growing out of the icon tapped and shrinking back to it; the stretch at the end of a list; and the
application on screen coming up with a finger that swipes up to go home. Still to do, and to
judge by eye on a real screen:

- [ ] In applications the page left does not move as the next comes in, as it does in Settings
- [ ] An application opened from the drawer grows from where it was tapped there, and one from a
      notification or recent applications from its middle

Done, brought forward from v0.10: a basic lock screen, shown at start and from the panel, swiped
up to unlock, with a ripple under the finger. A PIN can be set; passwords and patterns are not offered.

Notifications (v0.7 step 3) and the battery figure (v0.6 step 4) are in the status bar.

All six steps of v0.6 are done.

## Internal services first

Most features rest on services applications never see. Each is built before the first feature
that needs it, in this order. Those in a group depend on the groups above.

Running today: supervision, service manager, log, configuration, events, compositor, packages,
application manager, permissions, time, storage and network information, audio, file index, media library,
file picker, downloads, the debugging bridge,
boot health,
push delivery, alarms, kept logs and crash records.

| Group | Service | Does | Needed by |
|---|---|---|---|
| 1. Foundations | Push delivery, in IPC | Tells a subscriber of a change | Nearly everything below |
| 1. Foundations | Time | Clock, time zone, wake-ups at a given time | Alarms, background work, network time |
| 1. Foundations | Power | Wake locks, suspend, battery state | Alarms, playback, downloads |
| 1. Foundations | Devices | Notices hardware added or removed; today it is found only at start | SD card, USB, sensors, network |
| 1. Foundations | Logs and crashes | Keeps them across restarts | Developer tool, fixing everything else |
| 2. Core | Resources | Control groups, memory pressure, ending applications | Background work, a real device |
| 2. Core | Jobs | Runs work when its conditions are met | Downloads, sync, backup |
| 2. Core | Keys | Holds secrets and encrypts data | Lock screen, accounts, encryption |
| 2. Core | Network manager | Connects and configures, and reports it | Internet, Wi-Fi, downloads |
| 3. For applications | Notifications | Takes, keeps and shows them | Alarms, downloads, messages |
| 3. For applications | Media library | Track details and thumbnails over the file index | Music, gallery, picker |
| 3. For applications | Broker | Gives one application one file or item the user chose | Picker, share, clipboard |
| 3. For applications | Input method | The one keyboard | Every text field, languages |
| 3. For applications | Updates | Fetches and applies system updates | Real devices |

Push delivery, time and logs came first: alarms needed the first two, and the third makes every
later service quicker to debug. Of the rest, the network manager is wanted in 0.8, and resources,
keys and updates in 0.10.

# History

The plans of versions already finished, and their checklists.

## Before v0.6

- [x] All five boot tests pass with the SD card and the new Files (CI on `main`)
- [x] JPG and PNG pictures, not only BMP
- [x] A data disk large enough to copy big files into the shared folder (now 1 GiB)

## Virtual ROM flashing

After the list above and before v0.6. A new system is installed into the inactive one of two
slots, booted, and dropped for the old one if it does not come up. It runs in Docker on x86-64;
ARM64 is the last step of v0.6.

| Step | Contents |
|---|---|
| 1 | Done: `rd-health` reports a successful boot to the host over `virtio-serial`, once everything has started and stayed up |
| 2 | Done: a `.rdrom` file: manifest, kernel and initramfs. The manifest holds the SHA-256 of each file and is signed with Ed25519, as packages are |
| 3 | Done: `rdvm create` and `flash`: two slots, and a device state written atomically |
| 4 | Done: `rdvm boot` and `rollback`: a new slot is kept only after a successful boot, and dropped after two failed attempts |
| 5 | Done: the data disk is copied before the first boot of a new slot, so that rollback can restore what the old system can read |

- Flashing keeps the data disk. It overwrites the inactive slot, so after a successful upgrade the
  next flash replaces the older system, and the running one is what there is to fall back to.
- Slot selection is done on the host. It tests the workflow, and does not stand for a bootloader.

## Before v0.6: push messages and alarms

Done: steps 1 and 2 of the v0.7 plan, brought forward because the Clock timer was lost, and logs
and crash records that are kept across restarts. Push messages are used for the file index and
settings so far.

## v0.6 plan: simulated hardware

There is no physical device, so everything is built and tested in QEMU. The devices named are
the intended ones; none has been tried yet.

| Step | Contents | Simulated with |
|---|---|---|
| 1 | Done: an audio service and a Music app, for the common sound formats | `virtio-sound`; VNC clients mostly carry no sound, so tests record to a WAV file |
| 2 | Done: display and multi-touch, pinch to zoom pictures in Files | `virtio-gpu` and `virtio-multitouch` |
| 3 | Done: Wi-Fi, listed and joined in Settings (`RD_WIFI=1`). The wired interface gets online over DHCP | The kernel's `mac80211_hwsim` radios, and `hostapd` as the router |
| 4 | Done: power and battery, in the status bar and Settings | The kernel's `test_power` supply |
| 5 | Done: sensors, shown in Settings. Reads the kernel's industrial I/O devices where there are any | The service replays recorded values |
| 6 | Done: ARM64 build and boot (`RD_ARCH=aarch64`). Not yet the browser, ROM flashing or a real device | `qemu-system-aarch64 -machine virt`, emulated on an x86-64 host and so slower |

## v0.7 plan: system services for applications

A job every application would otherwise do itself belongs to the system. Android is the guide to
which jobs those are and how they behave. Its API is not copied, and compatibility with it stays
a later, separate layer.

Rules for every such service:

- It gives a caller only what that caller may do itself, or what the user has just chosen. It
  is never a way round a permission.
- It tells applications when something changes, rather than being asked again and again.
- It keeps working while the application that asked is stopped.

| Step | Contents | As in Android |
|---|---|---|
| 1 | Done: messages pushed from services to applications, replacing polling | Broadcasts, content observers |
| 2 | Done: alarms and timers that ring although the application is stopped. Fixes Clock, whose timer is lost after five minutes in the background | `AlarmManager` |
| 3 | Done: notifications, which the user can turn off for each application | `NotificationManager` |
| 4 | Done: an application saves its state on leaving, and is given it on return | Saved instance state |
| 5 | Done: media library on the file index: track details and thumbnails ([MEDIA-PLAN.md](MEDIA-PLAN.md)) | `MediaStore` |
| 6 | Done: file picker ("Open"), "Save to" and "Share": the user's choice gives access to one file | Storage Access Framework, intents |
| 7 | Done: clipboard, read only by the application on screen | `ClipboardManager` |
| 8 | Done: one system keyboard | Input method service |
| 9 | Done: audio focus: an alarm pauses other sound, which carries on after it; a short sound can lower it instead | `AudioManager` |
| 10 | Done: background work the system schedules. Nothing suspends the device yet, so there are no wake locks | `WorkManager`, wake locks |

Already in place in some form: packages (`PackageManager`), permissions asked when first used,
application lifecycle (`ActivityManager`), one user and a sandbox per application, sound played
by the system, and an index of the shared files.

## v0.1 release checklist

- [x] Workspace builds; format, Clippy and unit tests pass
- [x] Both executables are statically linked
- [x] Kernel and compressed initramfs are produced
- [x] QEMU boots with `rd-init` as PID 1
- [x] The service starts and prints heartbeats
- [x] Service exit is detected and the service restarts
- [x] Ten-minute stability test passes
- [x] Clean rebuild succeeds
- [x] CI passes on GitHub

## v0.2 checklist

- [x] Typed, versioned IPC over Unix sockets
- [x] Service manager: register, discover, drop dead services
- [x] Independent processes call each other through typed interfaces
- [x] Log, configuration and event services
- [x] Platform API with a Linux implementation
- [x] Init: service files, start order, crash-loop backoff, orderly shutdown
- [x] QEMU restart and shutdown tests pass
- [x] Ten-minute stability test passes
- [x] Clean rebuild succeeds
- [x] CI passes on GitHub

## v0.2.1 checklist

- [x] A user ID per service; shipped configuration runs none as root
- [x] Per-user connection limit
- [x] Data partition: configuration survives a reboot

## v0.3 checklist

- [x] Display, input, storage and network interfaces
- [x] Linux implementations and a service for each
- [x] QEMU tests: screen pixels and key press verified
- [x] Ten-minute stability test passes
- [x] Clean rebuild succeeds
- [x] CI passes on GitHub

## v0.4 checklist

- [x] DRM/KMS display with page flips
- [x] Keyboard and absolute pointer input
- [x] Shared buffers between processes
- [x] Compositor: windows, stacking, focus, input routing
- [x] Launcher and settings with text
- [x] Ten-minute stability test passes
- [x] Clean rebuild succeeds
- [x] CI passes on GitHub
