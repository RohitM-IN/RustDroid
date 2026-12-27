# rd-indexd

Indexes the shared folder and the SD card, so that applications need not walk them. It reads
them once when it starts, then rereads only a folder that inotify says has changed.

Only callers in the shared files group, and the system, are answered. Hidden entries (including
the recycle bins) are left out, links are not followed, and it stops at 20,000 entries or 16
folders deep.
