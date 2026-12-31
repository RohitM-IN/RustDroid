# rd-picker

The file picker, "Open" and "Save to". An application with no access to the shared files asks
for one, the user chooses it here, and only that file is copied, to or from a file the
application sent with its request.

| File | Contents |
|---|---|
| `src/main.rs` | Starting the service and the screen |
| `src/request.rs` | Who may ask, and the request being answered |
| `src/folders.rs` | Listing the shared folder and the SD card, and copying |
| `src/screen.rs` | The picker on screen |
