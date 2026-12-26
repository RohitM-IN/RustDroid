# rd-buffer

Pictures that one process draws and another reads, held in memory files. They are read and written, never mapped, so no `unsafe` is needed.

| File | Contents |
|---|---|
| `src/lib.rs` | `Buffer`: create one, write an area, hand its file over, read an area |
