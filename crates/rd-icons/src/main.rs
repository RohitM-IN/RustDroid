//! `rd-icons FOLDER OUT.rdtheme`: an icon pack from a folder of SVG drawings, and a picture of it.
//! `rd-icons --app ICON.svg OUT.rdicon`: one application's own icon, for its package.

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

fn app(svg: &Path, out: &Path) -> Result<(), String> {
    let drawn =
        std::fs::read_to_string(svg).map_err(|e| format!("cannot read {}: {e}", svg.display()))?;
    let made = convert::app_icon(&drawn)?;
    for warning in &made.warnings {
        eprintln!("rd-icons: {warning}");
    }
    std::fs::write(out, made.text).map_err(|e| format!("cannot write {}: {e}", out.display()))
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let done = match &args[..] {
        [flag, svg, out] if flag == "--app" => app(Path::new(svg), Path::new(out)),
        [folder, out] => run(Path::new(folder), Path::new(out)),
        _ => {
            eprintln!("usage: rd-icons FOLDER OUT.rdtheme | --app ICON.svg OUT.rdicon");
            return ExitCode::FAILURE;
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("rd-icons: {error}");
            ExitCode::FAILURE
        }
    }
}
