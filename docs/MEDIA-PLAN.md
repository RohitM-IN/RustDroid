# Media library plan

Step 5 of the [v0.7 plan](ROADMAP.md): track details and thumbnails over the file index, as
Android's `MediaStore` gives them. The file picker (step 6) builds on it.

## What an application gets

```rust
device.media_version();           // Differs whenever the library changes.
device.media(Kind::Sound);        // Path, size, time changed, and the details below.
device.thumbnail(path);           // Made (at most 256 pixels a side), None or Unknown.
```

| Kind | Details | Thumbnail |
|---|---|---|
| Picture (PNG, JPEG, BMP) | width, height | The picture, scaled down |
| Sound | title, artist, album, duration | Cover art from the file, if it has any |

Where a file has no tags, the title is its name. Video is left out, as it is not scheduled.

Only applications whose manifest has `shared_files = true` are answered, as with the file index.

## The service

A new service, `rd-mediad`, apart from `rd-indexd`. It reads files that came from anywhere, so a
file that crashes it must not take the index down with it.

- It watches the index, and reads only files whose size or time changed.
- It keeps what it found in its data folder, so a restart does not read everything again.
- It answers while still reading: a file appears at once, and its details follow.
- A file it cannot read is recorded as such and not tried again until it changes. A file is marked
  before it is read, so one that crashes the service is skipped after the restart.
- It limits what it decodes: pictures as `Picture::decode` does now, cover art to 4 MiB.

## The interface

`rustdroid.media`, in `rd-interfaces`:

| Method | Takes | Returns |
|---|---|---|
| `Watch` | nothing | the version, then again on each change |
| `List` | kind, position | a page of items, at most 48 KiB, as the index does |
| `Thumbnail` | path, and a memory file to fill | whether there is one |

A message holds 64 KiB and a 256-pixel thumbnail is larger, so the caller sends a memory file and
the service writes the thumbnail into it. Calls already carry files; `Probe` in the audio service
works this way.

## Steps

Each step builds and passes its tests before the next.

| Step | Contents | Checked by |
|---|---|---|
| 1 | Move `Picture` from `rd-sdk` to a new crate, `rd-picture`, still exported by `rd-sdk`, so a service can use it without the app toolkit | Existing picture tests |
| 2 | A `shared_files` setting for services in `rd-init`: the shared folder and SD card are open to their group only, and no service can join it yet | Unit test, boot tests |
| 3 | `rd-mediad`: scan, sound tags, thumbnails, cache; its interface, user ID and service file | Unit tests on sample files |
| 4 | The SDK calls above | Unit tests, `sdk` boot test |
| 5 | Music shows titles, artists and cover art, and stops asking for each duration itself | `music` boot test |
| 6 | Files shows picture thumbnails from the service | Screenshots |
| 7 | Update `ROADMAP.md` and `FEATURES.md` | |

## Left out

- Browsing by artist or album in Music: the details are there for it, the screens are not.
- A gallery application.
- Access to single files for applications without `shared_files`: that is the picker ([PACKAGES.md](PACKAGES.md)).
