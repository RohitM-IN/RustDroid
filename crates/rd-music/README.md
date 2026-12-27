# rd-music

Music: plays the sound files on the SD card and in the shared folder (MP3, AAC, M4A, ALAC, FLAC,
Ogg Vorbis, Opus, WAV, AIFF, CAF, MP2), listed by song or by folder.

The audio service does the playing, so a track goes on while another application is on screen.
The next one starts only while Music is on screen.

Made for a finger: the list scrolls with momentum and has a small player under it; a tap on that,
or on the song playing, opens a full screen with cover art made from the title, a slider to drag
through the song and another for the volume, shuffle and repeat. Swipe down or in from a side to
put it away; swipe across to change song. It comes up as a sheet, the cover turns and grows
while playing, and touched buttons ripple.

| File | Contents |
|---|---|
| `src/player.rs` | State, and what each touch changes |
| `src/view.rs` | The two screens, and where things are on them |
| `src/art.rs` | Cover art and symbols |
| `src/motion.rs` | Values that move over time |
| `src/library.rs` | Finding the tracks |
