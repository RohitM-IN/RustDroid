//! What `rd-packaged` does with a package. The input is tried as it is, and also as the archive
//! of a properly signed package, or nothing past the signature would be reached.

#![no_main]

use ed25519_dalek::{Signer, SigningKey};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|archive: &[u8]| {
    let _ = rd_package::verify(archive);
    let key = SigningKey::from_bytes(&[7; 32]);
    let signature = key.sign(&[b"rustdroid package 1\0".as_slice(), archive].concat());
    let signed = [
        archive,
        b"RDPKG001",
        key.verifying_key().as_bytes(),
        &signature.to_bytes(),
    ]
    .concat();
    let _ = rd_package::verify(&signed);
});
