//! Builds, signs and checks application packages. Runs on the developer's computer.
//!
//! ```text
//! rd-pack keygen KEY              makes a new developer key
//! rd-pack build DIRECTORY KEY OUT packs DIRECTORY (manifest.toml, app, assets/)
//! rd-pack verify PACKAGE          checks a package and says what is in it
//! ```

use rd_package::{MANIFEST, MAX_PACKAGE, PROGRAM, hex, parse_key};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn keygen(path: &Path) -> Result<()> {
    println!("developer {}", rd_package::keygen(path)?);
    println!("Keep {} secret, and a copy of it safe.", path.display());
    Ok(())
}

/// Reads a file that must be ordinary and small enough to be part of a package.
fn read(path: &Path) -> Result<Vec<u8>> {
    let named = |e: std::io::Error| format!("{}: {e}", path.display());
    if !fs::symlink_metadata(path).map_err(named)?.is_file() {
        return Err(format!("{}: not an ordinary file", path.display()).into());
    }
    let mut contents = Vec::new();
    fs::File::open(path)
        .map_err(named)?
        .take(MAX_PACKAGE as u64 + 1)
        .read_to_end(&mut contents)
        .map_err(named)?;
    if contents.len() > MAX_PACKAGE {
        return Err(format!("{}: too large", path.display()).into());
    }
    Ok(contents)
}

/// Adds every file below `directory`, under `prefix`.
fn collect(directory: &Path, prefix: &str, files: &mut BTreeMap<String, Vec<u8>>) -> Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_str().ok_or("a file name is not UTF-8")?;
        let path = format!("{prefix}/{name}");
        if entry.file_type()?.is_dir() {
            collect(&entry.path(), &path, files)?;
        } else {
            files.insert(path, read(&entry.path())?);
        }
    }
    Ok(())
}

fn build(directory: &Path, key: &Path, out: &Path) -> Result<()> {
    let key = parse_key(&fs::read_to_string(key)?).ok_or("not a key file")?;
    let manifest = read(&directory.join(MANIFEST))?;
    let mut files = BTreeMap::new();
    // A package of looks has no program; `build` says if one is missing or out of place.
    if directory.join(PROGRAM).exists() {
        files.insert(PROGRAM.to_owned(), read(&directory.join(PROGRAM))?);
    }
    let assets = directory.join("assets");
    if assets.is_dir() {
        collect(&assets, "assets", &mut files)?;
    }
    let package = rd_package::build(&manifest, &files, &key)?;
    fs::write(out, &package)?;
    println!("wrote {} ({} bytes)", out.display(), package.len());
    Ok(())
}

fn verify(path: &Path) -> Result<()> {
    let bytes = read(path)?;
    let package = rd_package::verify(&bytes)?;
    let manifest = &package.manifest;
    println!("{} {} \"{}\"", manifest.id, manifest.version, manifest.name);
    println!("developer {}", hex(&package.developer));
    println!("permissions {:?}", manifest.permissions);
    for (path, contents) in &package.files {
        println!("{:>10}  {path}", contents.len());
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let paths: Vec<&Path> = args.iter().map(Path::new).collect();
    let result = match (args.first().and_then(|a| a.to_str()), &paths[..]) {
        (Some("keygen"), [_, key]) => keygen(key),
        (Some("build"), [_, directory, key, out]) => build(directory, key, out),
        (Some("verify"), [_, package]) => verify(package),
        _ => Err("usage: rd-pack keygen KEY | build DIRECTORY KEY OUT | verify PACKAGE".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("rd-pack: {error}");
            ExitCode::FAILURE
        }
    }
}
