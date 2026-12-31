//! `rd-icons FOLDER OUT.rdtheme`: an icon pack from a folder of SVG drawings, and a picture of it.

mod convert;
mod flat;

use std::path::Path;
use std::process::ExitCode;

fn run(folder: &Path, out: &Path) -> Result<(), String> {
    let id = out
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("the output needs a name")?;
    let made = convert::pack(folder, id)?;
    for warning in &made.warnings {
        eprintln!("rd-icons: {warning}");
    }
    let preview = out.with_extension("png");
    convert::preview(id, &made.text, &preview)?;
    std::fs::write(out, &made.text).map_err(|e| format!("cannot write {}: {e}", out.display()))?;
    println!(
        "wrote {} ({} KiB) and {}",
        out.display(),
        made.text.len().div_ceil(1024),
        preview.display()
    );
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [folder, out] = &args[..] else {
        eprintln!("usage: rd-icons FOLDER OUT.rdtheme");
        return ExitCode::FAILURE;
    };
    match run(Path::new(folder), Path::new(out)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("rd-icons: {error}");
            ExitCode::FAILURE
        }
    }
}
