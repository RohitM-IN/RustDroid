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
permissions = []            # "network-state", "storage-info"
```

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

An application is an ordinary static program. It opens a window the size of the screen, leaves the
bottom 72 pixels for the Home bar, and receives `Visible` events as it enters and leaves the
foreground. `crates/rd-sketch` is an example.

The program runs as `/app/app`, with its assets in `/app/assets`, inside a sandbox
([ARCHITECTURE.md](ARCHITECTURE.md#sandbox)): it has no other files to read, cannot write any, and
is ended by a system call the sandbox does not allow. It gets no environment variables.

For a permission, list it in the manifest, and call `rustdroid.permissions` `Request` when the
user does something that needs it; use `Status` to look without asking. While the answer is
`Asking`, look again with `Status`. Expect a permission to be taken away later. `crates/rd-info` is an example.
