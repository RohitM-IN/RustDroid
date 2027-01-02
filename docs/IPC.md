# IPC

Defined in `crates/rd-ipc-core`. Transport-independent.

## Subscriptions

A service can name one method of an interface as a subscription: no arguments, and a `u64` reply.
Once the handler has allowed the call, the server sends that reply again, with the same ID, each
time the version changes. The connection carries nothing else, and the subscriber ends it by
closing. Only the latest version matters, so changes are not queued one by one. What changed is
asked for over another connection.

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
- Services give an application at most 8 connections, and all applications together 32.
- At most 64 connections by default, 16 per user; a stalled or idle one is closed after 30 s.
- A client is unusable after a transport or protocol error, so a late reply is never misread.
- A request may carry up to 4 open files (`SCM_RIGHTS`), attached to its frame. More closes the
  connection. Responses carry none.

Known limit: a peer sending one byte at a time within the timeout keeps its slot.

## Services

A service manager listens on `/run/rd/servicemanager.sock`. Services register a name and a socket
in `/run/rd`, and clients look names up there.

- A name may be registered only by the user that owns it (`rd_interfaces::ids`) or root.
  A live name cannot be taken over.
- Dead services are dropped when next looked up or listed.
- Services re-register every second, so a restarted manager recovers.

| Interface | Methods |
|---|---|
| `rustdroid.manager` | `Register`, `Lookup`, `List` |
| `rustdroid.log` | `Write` |
| `rustdroid.config` | `Get`, `Set`, `Watch` |
| `rustdroid.events` | `Publish`, `Since` |
| `rustdroid.hello` | `Greet` |
| `rustdroid.window` | `Info`, `Create`, `Commit` (a changed area), `Destroy`, `NextEvents`, `SetForeground`, `Poll` (without waiting), `Restyle`, `Ready`, `Shift`, `Typing`, `Type` (keyboard), `Copy`, `Paste` |
| `rustdroid.storage` | `Volumes` |
| `rustdroid.network` | `Interfaces`, `ActiveProxy`; for the system alone, `Status`, `Scan`, `Join`, `Forget`, `Saved` (Wi-Fi), `ReadSetup`, `Configure` (address, name servers and proxy), `Using`, `Enable`, `Disconnect`, `Add`, `ReadModes`, `SetAirplane`, `EnableWired` |
| `rustdroid.power` | `Status` (the battery) |
| `rustdroid.sensors` | `Read` |
| `rustdroid.apps` | `Open`, `Home`, `List`, `Current`, `Stop`, `Size`, `OpenFile`, `TakeFile`, `SaveState`, `TakeState`, `TextTargets`, `SendText`, `TakeText`, `FileTargets` |
| `rustdroid.audio` | `Play`, `Pause`, `Stop`, `Seek`, `SetVolume`, `Status`, `Probe`, `PlayOver` |
| `rustdroid.index` | `Watch`, `List` |
| `rustdroid.time` | `Set`, `Cancel`, `List`, `TakeFired`, `CancelAll` |
| `rustdroid.lock` | `Lock` |
| `rustdroid.notifications` | `Post`, `Cancel`, `List`, `Dismiss`, `Block`, `Blocked`, `Watch` |
| `rustdroid.permissions` | `Request`, `Status`, `Check`, `Set` (Settings), `Wait`, `Decide` (dialog), `List` |
| `rustdroid.init` (socket `init.sock`) | `Start`, `Stop`, `Running` |
| `rustdroid.packages` | `Install` (with the package file), `Remove`, `List` |

Definitions are in `crates/rd-interfaces`; `window` is at version 14, `apps` at 9, `packages` at 6, `network` at 7, `sensors` at 2, `events` and `permissions` at 3,
`init` at 2, the rest at 1.

`NextEvents` holds the call for up to a second until there is an event. A surface belongs to the
process that created it and goes away when that process exits.
