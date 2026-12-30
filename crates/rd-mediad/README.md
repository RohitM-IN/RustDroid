# rd-mediad

The media library: the pictures and sounds in the shared folder and on the SD card, with their
details and thumbnails. It follows the [file index](../rd-indexd), reads only what has changed and
keeps what it found in `/data/rd-mediad`. Thumbnails are kept as JPEG, up to 32 MB of them, the
oldest going first. The interface is `rustdroid.media` in
[`rd-interfaces`](../rd-interfaces/src/media.rs).

It reads files that came from anywhere, which is why it is a service of its own: a file that
crashes it is marked, and skipped when init has started it again.

A WAV file is listed by its name: symphonia 0.6.1 drops the tags it reads from one.
