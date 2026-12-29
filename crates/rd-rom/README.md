# rd-rom

The system as one file, `.rdrom`, to be installed into a virtual device.

```text
8    magic "RDROM001"
4    length of the manifest, little endian
n    manifest (TOML): version, architecture, profile, kernel command line, and the size and
     SHA-256 of each image
32   developer's Ed25519 public key
64   signature of the manifest
     kernel, then initramfs, then the browser disk if it has one
```

The signature covers the manifest and the manifest covers the images, so changing any of them is
noticed. As with packages, a good signature says who built the ROM, not that it is safe: whoever
installs one decides which developer to accept.

```sh
# After scripts/build.sh: writes dist/rustdroid.rdrom and checks it.
# The browser is included; RD_BROWSER=0 makes a much smaller ROM without it.
docker compose run --rm dev scripts/rom.sh
```

| File | Contents |
|---|---|
| `src/lib.rs` | The format: building and checking |
| `src/bin/rd-rom.rs` | The command line tool |
