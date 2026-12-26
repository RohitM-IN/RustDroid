# IPC

Defined in `crates/rd-ipc-core`. Transport-independent; the Unix socket transport is next.

## Frame

| Bytes | Field |
|---|---|
| 2 | Protocol version, little-endian (currently 1) |
| 4 | Payload length, little-endian, at most 64 KiB |
| n | One `Message`, encoded with [postcard](https://docs.rs/postcard) |

## Messages

- `Request`: `id`, `interface`, interface `version`, `method`, `body`
- `Response`: `id`, and either the return `body` or a `CallError`

Method arguments and return values are serde types encoded into `body`.

## Rules

- Peer input is untrusted: the length is checked before allocating, and trailing bytes are rejected.
- After a `FrameError`, close the connection.
- Postcard is not self-describing. Append enum variants only; never reorder them. Any change to
  the layout of an existing type needs a new protocol or interface version.
- Read timeouts and caller identity are the transport's job.
