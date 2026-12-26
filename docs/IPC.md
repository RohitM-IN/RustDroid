# IPC

Defined in `crates/rd-ipc-core`. Transport-independent.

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

## Unix socket transport

`crates/rd-ipc-local`, Linux only.

- The server runs one thread per connection; a client makes one call at a time.
- The caller is identified by kernel credentials (`SO_PEERCRED`: PID, UID, GID), recorded at
  connect time. Authorize by UID or GID; a PID can be reused.
- The socket file mode decides who may connect.
- At most 64 connections by default; a stalled or idle one is closed after 30 s.
- A client is unusable after a transport or protocol error, so a late reply is never misread.

Known limits: the connection cap is shared, so one user can take every slot; a peer sending one
byte at a time within the timeout keeps its slot.

## Services

A service manager listens on `/run/rd/servicemanager.sock`. Services register a name and a socket
in `/run/rd`, and clients look names up there.

- Only root or the manager's user may register. A live name cannot be taken over.
- Dead services are dropped when next looked up or listed.
- Services re-register every second, so a restarted manager recovers.

| Interface | Methods |
|---|---|
| `rustdroid.manager` | `Register`, `Lookup`, `List` |
| `rustdroid.log` | `Write` |
| `rustdroid.config` | `Get`, `Set` |
| `rustdroid.events` | `Publish`, `Since` |
| `rustdroid.hello` | `Greet` |

Definitions are in `crates/rd-interfaces`; each is at version 1.
