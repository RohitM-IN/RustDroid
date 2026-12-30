//! What the media service and applications do with a picture file.

#![no_main]

use libfuzzer_sys::fuzz_target;
use rd_picture::Picture;

fuzz_target!(|file: &[u8]| {
    let _ = Picture::measure(file);
    let _ = Picture::decode(file);
    if let Some(small) = Picture::thumbnail(file, 256) {
        let _ = small.encode_jpeg();
    }
});
