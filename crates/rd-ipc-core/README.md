# rd-ipc-core

The messages processes exchange, without any way of carrying them. The protocol is in [docs/IPC.md](../../docs/IPC.md).

| File | Contents |
|---|---|
| `src/message.rs` | Requests and replies |
| `src/frame.rs` | Reading and writing a message as bytes |
| `src/method.rs` | Typed methods, and `dispatch` for servers |
| `src/error.rs` | What can go wrong |
| `tests/protocol.rs` | Tests of the wire format |
