//! Reading the SVGs and writing the pack.

use crate::flat::{self, Point};
use rd_ui::icons::{AppIcon, Glyph, REQUIRED, is_icon_name};
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Rect};
use serde::Deserialize;
use std::fmt::Write;
use std::fs;
use std::path::Path;
use usvg::tiny_skia_path::PathSegment;

/// How far, in tenths of a unit, a thinned outline may stray from the drawn one.
const SLACK: f32 = 3.0;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, default)]
struct About {
    name: String,
    author: String,
    about: String,
    tile: String,
    ink: String,
    border: String,
    comet: String,
    corner: u8,
    /// How much of the tile the drawing's square fills.
    scale: u8,
}

impl Default for About {
    fn default() -> Self {
        Self {
            name: String::new(),
            author: "Unknown".into(),
            about: String::new(),
            tile: "white".into(),
            ink: "app".into(),
            border: "none".into(),
            comet: "none".into(),
            corner: 32,
            scale: 64,
        }
    }
}

#[derive(Debug)]
pub struct Made {
    pub text: String,
    pub warnings: Vec<String>,
}

/// One painted part of a drawing, in tenths of a unit.
struct Part {
    /// Each outline, and whether it was closed.
    outlines: Vec<(Vec<Point>, bool)>,
}

/// Black and `currentColor` follow the pack's ink.
fn colour(paint: &usvg::Paint, name: &str, warnings: &mut Vec<String>) -> Option<Option<u32>> {
    let rgb =
        |c: usvg::Color| (u32::from(c.red) << 16) | (u32::from(c.green) << 8) | u32::from(c.blue);
    let stops = match paint {
        usvg::Paint::Color(c) => return Some(Some(rgb(*c)).filter(|&c| c != 0)),
        usvg::Paint::LinearGradient(g) => g.stops(),
        usvg::Paint::RadialGradient(g) => g.stops(),
        usvg::Paint::Pattern(_) => {
            warnings.push(format!("{name}: a pattern is left out"));
            return None;
        }
    };
    warnings.push(format!("{name}: a gradient became one colour"));
    let count = stops.len().max(1) as u32;
    let mean = |shift: u32| {
        let sum: u32 = stops.iter().map(|s| (rgb(s.color()) >> shift) & 0xFF).sum();
        (sum / count) << shift
    };
    Some(Some(mean(16) | mean(8) | mean(0)))
}

fn outlines(path: &usvg::Path, place: &impl Fn(f32, f32) -> Point) -> Part {
    let mut found = Part {
        outlines: Vec::new(),
    };
    let mut run: Vec<Point> = Vec::new();
    let end = |run: &mut Vec<Point>, closed: bool, found: &mut Part| {
        if run.len() > 1 {
            found.outlines.push((flat::thinned(run, SLACK), closed));
        }
        run.clear();
    };
    let mut start = (0.0, 0.0);
    for segment in path.data().segments() {
        let at = |p: usvg::tiny_skia_path::Point| place(p.x, p.y);
        // After a closed outline the pen is back where that one began.
        if run.is_empty() && !matches!(segment, PathSegment::MoveTo(_)) {
            run.push(start);
        }
        let from = run.last().copied().unwrap_or(start);
        match segment {
            PathSegment::MoveTo(p) => {
                end(&mut run, false, &mut found);
                start = at(p);
                run.push(start);
            }
            PathSegment::LineTo(p) => run.push(at(p)),
            PathSegment::QuadTo(c, p) => flat::quadratic(from, at(c), at(p), &mut run),
            PathSegment::CubicTo(a, b, p) => flat::cubic(from, at(a), at(b), at(p), &mut run),
            PathSegment::Close => {
                run.push(start);
                end(&mut run, true, &mut found);
            }
        }
    }
    end(&mut run, false, &mut found);
    found
}

fn written(points: &[Point]) -> String {
    let points: Vec<_> = points
        .iter()
        .map(|p| format!("[{},{}]", p.0.round() as i32, p.1.round() as i32))
        .collect();
    format!("[{}]", points.join(","))
}

fn shapes(
    group: &usvg::Group,
    name: &str,
    place: &impl Fn(&usvg::Path, f32, f32) -> Point,
    scale: f32,
    out: &mut Vec<String>,
    warnings: &mut Vec<String>,
) {
    if group.clip_path().is_some() || group.mask().is_some() || !group.filters().is_empty() {
        warnings.push(format!("{name}: clipping, masks and filters are ignored"));
    }
    if group.opacity().get() < 1.0 {
        warnings.push(format!("{name}: see-through paint is drawn solid"));
    }
    for node in group.children() {
        match node {
            usvg::Node::Group(inner) => shapes(inner, name, place, scale, out, warnings),
            usvg::Node::Path(path) if path.is_visible() => {
                let part = outlines(path, &|x, y| place(path, x, y));
                let tint = |own: Option<u32>| {
                    own.map_or_else(String::new, |c| format!(", color = \"#{c:06x}\""))
                };
                let fill = path.fill().filter(|f| f.opacity().get() > 0.05);
                if let Some(fill) = fill
                    && let Some(own) = colour(fill.paint(), name, warnings)
                {
                    let held: Vec<_> = part
                        .outlines
                        .iter()
                        .filter(|(points, _)| points.len() > 2)
                        .map(|(points, _)| written(points))
                        .collect();
                    if !held.is_empty() {
                        let even = if fill.rule() == usvg::FillRule::EvenOdd {
                            ", even_odd = true"
                        } else {
                            ""
                        };
                        out.push(format!(
                            "{{ fill = [{}]{even}{} }}",
                            held.join(","),
                            tint(own)
                        ));
                    }
                }
                let stroke = path.stroke().filter(|s| s.opacity().get() > 0.05);
                if let Some(stroke) = stroke
                    && let Some(own) = colour(stroke.paint(), name, warnings)
                {
                    let t = path.abs_transform();
                    // How much the drawing's transforms widen a line.
                    let grown = (t.sx * t.sy - t.kx * t.ky).abs().sqrt();
                    let width = (stroke.width().get() * grown * scale).round() as i32;
                    for (points, _) in &part.outlines {
                        out.push(format!(
                            "{{ stroke = {}, width = {}{} }}",
                            written(points),
                            width.clamp(5, 300),
                            tint(own)
                        ));
                    }
                }
            }
            usvg::Node::Path(_) => {}
            usvg::Node::Image(_) | usvg::Node::Text(_) => {
                warnings.push(format!("{name}: text and pictures are left out"));
            }
        }
    }
}

/// The shapes of one drawing, its square `scale` hundredths of the tile.
fn drawing(
    svg: &str,
    name: &str,
    scale: u8,
    warnings: &mut Vec<String>,
) -> Result<Vec<String>, String> {
    // `currentColor` with nothing to say what it is comes out black, which is the ink.
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default(), &usvg::Resolvers::default())
        .map_err(|e| format!("{name}.svg: {e}"))?;
    if svg.contains("<text") {
        warnings.push(format!("{name}: text is left out; turn it into paths"));
    }
    let size = tree.size();
    let tenths = f32::from(scale.clamp(20, 100)) * 10.0 / size.width().max(size.height());
    let place = |path: &usvg::Path, x: f32, y: f32| {
        let t = path.abs_transform();
        let (x, y) = (t.sx * x + t.kx * y + t.tx, t.ky * x + t.sy * y + t.ty);
        let from = |v: f32, full: f32| ((v - full / 2.0) * tenths).clamp(-600.0, 600.0);
        (from(x, size.width()), from(y, size.height()))
    };
    let mut out = Vec::new();
    shapes(tree.root(), name, &place, tenths, &mut out, warnings);
    if out.is_empty() {
        return Err(format!("{name}.svg has nothing to draw"));
    }
    Ok(out)
}

fn quoted(text: &str) -> String {
    toml::Value::String(text.to_owned()).to_string()
}

/// The pack made of the drawings in `folder`, checked as the device will check it.
pub fn pack(folder: &Path, id: &str) -> Result<Made, String> {
    let mut about: About = match fs::read_to_string(folder.join("pack.toml")) {
        Ok(text) => toml::from_str(&text).map_err(|e| format!("pack.toml: {}", e.message()))?,
        Err(_) => About::default(),
    };
    if about.name.is_empty() {
        about.name = id.to_owned();
    }
    let drawn = |name: &str| folder.join(format!("{name}.svg"));
    let missing: Vec<_> = REQUIRED.iter().filter(|n| !drawn(n).is_file()).collect();
    if !missing.is_empty() {
        let names: Vec<_> = missing.iter().map(|n| format!("{n}.svg")).collect();
        return Err(format!(
            "these are required and missing: {}",
            names.join(", ")
        ));
    }
    let mut warnings = Vec::new();
    let mut files: Vec<_> = fs::read_dir(folder)
        .map_err(|e| format!("cannot read {}: {e}", folder.display()))?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "svg"))
        .collect();
    files.sort();
    let mut text = format!(
        "name = {}\nauthor = {}\nabout = {}\n\n[icons]\ntile = {}\nink = {}\nborder = {}\ncomet = {}\ncorner = {}\n\n[icons.symbols]\n",
        quoted(&about.name),
        quoted(&about.author),
        quoted(&about.about),
        quoted(&about.tile),
        quoted(&about.ink),
        quoted(&about.border),
        quoted(&about.comet),
        about.corner,
    );
    for file in files {
        let name = file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if !is_icon_name(name) {
            warnings.push(format!(
                "{name}.svg is left out: a name is up to 32 of a-z, 0-9, - and _"
            ));
            continue;
        }
        let svg = fs::read_to_string(&file).map_err(|e| format!("{name}.svg: {e}"))?;
        let shapes = drawing(&svg, name, about.scale, &mut warnings)?;
        let _ = writeln!(text, "{name} = [{}]", shapes.join(","));
    }
    rd_ui::look::parse(id, &text).map_err(|why| format!("the pack made breaks a rule: {why}"))?;
    warnings.dedup();
    Ok(Made { text, warnings })
}

/// One application's own icon, from its drawing.
pub fn app_icon(svg: &str) -> Result<Made, String> {
    let mut warnings = Vec::new();
    let shapes = drawing(svg, "icon", About::default().scale, &mut warnings)?;
    let text = format!("shapes = [{}]\n", shapes.join(","));
    rd_ui::icons::check_app_icon(&text)
        .map_err(|why| format!("the icon made breaks a rule: {why}"))?;
    warnings.dedup();
    Ok(Made { text, warnings })
}

/// A picture of every symbol in the pack, as the dark theme shows it.
pub fn preview(id: &str, text: &str, to: &Path) -> Result<(), String> {
    const CELL: u32 = 128;
    const ACROSS: u32 = 5;
    let pack = rd_ui::icons::Pack::add(id, text)?;
    let theme = Theme::named(None).with_pack(pack);
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
    let drawn = table["icons"]["symbols"].as_table().into_iter().flatten();
    let icons: Vec<_> = Glyph::ALL
        .iter()
        .map(|g| AppIcon::of("", g.name()))
        .chain(
            drawn
                .filter(|(name, _)| Glyph::named(name).is_none())
                .map(|(name, _)| AppIcon::of("", name)),
        )
        .collect();
    let count = icons.len() as u32;
    let (width, height) = (ACROSS * CELL, count.div_ceil(ACROSS) * CELL);
    let mut canvas = Canvas::new(width, height);
    canvas.gradient(0x20_2228, 0x20_2228);
    for (at, &icon) in (0..).zip(&icons) {
        let area = Rect::new(at % ACROSS * CELL + 8, at / ACROSS * CELL + 8, 112, 112);
        canvas.symbol_icon(&theme, icon, area);
    }
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            pixels.extend_from_slice(&canvas.colour_at(x, y).to_be_bytes()[1..]);
        }
    }
    let file = fs::File::create(to).map_err(|e| format!("cannot write {}: {e}", to.display()))?;
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&pixels))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
<circle cx="12" cy="12" r="9" fill="#ff3366"/>
<path d="M6 12h12" stroke="currentColor" stroke-width="2" fill="none"/></svg>"##;

    #[test]
    fn colours_are_kept_and_black_follows_the_ink() {
        let mut warnings = Vec::new();
        let shapes = drawing(DOT, "music", 64, &mut warnings).unwrap();
        assert_eq!(shapes.len(), 2);
        assert!(shapes[0].starts_with("{ fill") && shapes[0].contains("#ff3366"));
        assert!(shapes[1].starts_with("{ stroke") && !shapes[1].contains("color"));
        // Two units of 24, on 64 hundredths of the tile, in tenths.
        assert!(shapes[1].contains("width = 53"), "{}", shapes[1]);
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    #[test]
    fn a_folder_without_a_required_drawing_makes_nothing() {
        let folder = std::env::temp_dir().join(format!("rd-icons-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        for name in REQUIRED.iter().filter(|n| **n != "clock") {
            fs::write(folder.join(format!("{name}.svg")), DOT).unwrap();
        }
        let why = pack(&folder, "dots").unwrap_err();
        assert_eq!(why, "these are required and missing: clock.svg");
        fs::write(folder.join("clock.svg"), DOT).unwrap();
        assert!(
            pack(&folder, "dots")
                .unwrap()
                .text
                .contains("clock = [{ fill")
        );
        fs::remove_dir_all(folder).unwrap();
    }
}
