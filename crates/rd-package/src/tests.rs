//! Packages that must be accepted, and hostile ones that must not.

use super::*;

const GOOD: &[u8] = b"id = 'com.example.notes'\nname = 'Notes'\nversion = 1\n";
const ELF: &[u8] = b"\x7fELF program";

fn key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn files() -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([
        (PROGRAM.into(), ELF.to_vec()),
        ("assets/icons/a.png".into(), vec![1; 700]),
    ])
}

/// An archive with exactly these headers, however hostile.
fn archive(entries: &[(&str, tar::EntryType, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for &(path, kind, contents) in entries {
        let mut header = tar::Header::new_ustar();
        header.as_mut_bytes()[..path.len()].copy_from_slice(path.as_bytes());
        header.set_entry_type(kind);
        header.set_size(contents.len() as u64);
        header.set_cksum();
        out.extend_from_slice(header.as_bytes());
        out.extend_from_slice(contents);
        out.resize(out.len().next_multiple_of(512), 0);
    }
    out.resize(out.len() + 1024, 0);
    out
}

/// Verifies a correctly signed package holding the usual files and one more entry.
fn with_extra(path: &str, kind: tar::EntryType, contents: &[u8]) -> Result<(), Error> {
    let regular = tar::EntryType::Regular;
    let package = sign(
        archive(&[
            (MANIFEST, regular, GOOD),
            (PROGRAM, regular, ELF),
            (path, kind, contents),
        ]),
        &key(1),
    );
    verify(&package).map(|_| ())
}

#[test]
fn a_built_package_verifies_and_is_reproducible() {
    let package = build(GOOD, &files(), &key(1)).unwrap();
    assert_eq!(package, build(GOOD, &files(), &key(1)).unwrap());

    let read = verify(&package).unwrap();
    assert_eq!(read.manifest.id, "com.example.notes");
    assert_eq!(read.developer, key(1).verifying_key().to_bytes());
    assert_eq!(read.files[PROGRAM], ELF);
    assert_eq!(read.files["assets/icons/a.png"], vec![1; 700]);
    assert_eq!(read.files.len(), 2);
}

#[test]
fn any_change_is_noticed() {
    let package = build(GOOD, &files(), &key(1)).unwrap();
    let length = package.len();
    // In a header, in a file, in the padding, the magic, the key and the signature.
    for at in [
        0,
        512,
        length - TRAILER - 1,
        length - TRAILER,
        length - 80,
        length - 1,
    ] {
        let mut changed = package.clone();
        changed[at] ^= 1;
        assert!(verify(&changed).is_err(), "byte {at}");
    }
    assert!(verify(&package[..length - 1]).is_err());
    assert!(verify(&package[1..]).is_err());
    assert!(verify(&[]).is_err());

    // Someone else's key over the same contents names them as the developer.
    let resigned = sign(package[..length - TRAILER].to_vec(), &key(2));
    assert_ne!(
        verify(&resigned).unwrap().developer,
        key(1).verifying_key().to_bytes()
    );
}

#[test]
fn hostile_archives_are_refused_even_when_signed() {
    use tar::EntryType as Kind;
    assert!(with_extra("assets/ok", Kind::Regular, b"x").is_ok());
    for path in [
        "/etc/passwd",
        "../app",
        "assets/../../x",
        "assets/./x",
        "assets//x",
        "assets/.hidden",
        "assets/",
        "lib.so",
        "app",
        "manifest.toml",
    ] {
        assert!(with_extra(path, Kind::Regular, b"x").is_err(), "{path}");
    }
    for kind in [
        Kind::Symlink,
        Kind::Link,
        Kind::Char,
        Kind::Block,
        Kind::Fifo,
        Kind::Directory,
        Kind::GNULongName,
        Kind::XHeader,
        Kind::GNUSparse,
    ] {
        assert!(with_extra("assets/x", kind, b"").is_err(), "{kind:?}");
    }
}

#[test]
fn incomplete_or_impossible_contents_are_refused() {
    let regular = tar::EntryType::Regular;
    let refused = |entries: &[(&str, tar::EntryType, &[u8])]| {
        verify(&sign(archive(entries), &key(1))).is_err()
    };
    assert!(refused(&[(PROGRAM, regular, ELF)]));
    assert!(refused(&[(MANIFEST, regular, GOOD)]));
    assert!(refused(&[
        (MANIFEST, regular, GOOD),
        (PROGRAM, regular, b"#!/bin/sh")
    ]));
    assert!(refused(&[
        (MANIFEST, regular, GOOD),
        (PROGRAM, regular, ELF),
        ("assets/a", regular, b"x"),
        ("assets/a/b", regular, b"x"),
    ]));

    // A header that claims more than there is.
    let mut short = archive(&[(MANIFEST, regular, GOOD), (PROGRAM, regular, ELF)]);
    short.truncate(3 * 512 + 4);
    assert!(verify(&sign(short, &key(1))).is_err());

    let mut many: Vec<_> = vec![(MANIFEST.to_owned(), GOOD), (PROGRAM.to_owned(), ELF)];
    many.extend((0..MAX_FILES).map(|i| (format!("assets/{i}"), &b""[..])));
    let many: Vec<_> = many
        .iter()
        .map(|(p, c)| (p.as_str(), regular, *c))
        .collect();
    assert!(refused(&many));

    assert_eq!(
        verify(&vec![0; MAX_PACKAGE + 1]).unwrap_err(),
        Error::TooLarge
    );
}

#[test]
fn a_package_of_looks_is_checked_before_it_is_taken() {
    const LOOKS: &[u8] = b"id = 'com.example.looks'\nname = 'Looks'\nversion = 1\nkind = 'looks'\n";
    const CHALK: &[u8] = include_bytes!("../../../examples/chalk/assets/chalk.rdtheme");
    let built = |path: &str, contents: &[u8]| {
        let files = BTreeMap::from([(path.to_owned(), contents.to_vec())]);
        build(LOOKS, &files, &key(1))
    };
    let why = |result: Result<Vec<u8>, Error>| result.unwrap_err().to_string();
    let good = built("assets/chalk.rdtheme", CHALK).unwrap();
    assert!(verify(&good).unwrap().manifest.looks_only());
    // An icon pack without a required icon.
    let chalk = String::from_utf8_lossy(CHALK).replace('\r', "");
    let from = chalk.find("clock = [").unwrap();
    let to = from + chalk[from..].find("\n]\n").unwrap() + 3;
    let less = format!("{}{}", &chalk[..from], &chalk[to..]);
    let refused = why(built("assets/chalk.rdtheme", less.as_bytes()));
    assert!(refused.contains("no icon for: clock"), "{refused}");
    assert!(why(built(PROGRAM, ELF)).contains("no program"));
    assert!(why(built("assets/a.png", b"x")).contains("no .rdtheme"));
}
