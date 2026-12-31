//! Icon packs. A pack is data: how the tiles are coloured and the shapes of its symbols. One
//! that is not the system's must draw every icon in [`REQUIRED`]; any other symbol it leaves
//! out is the system's. Four come with the system; others are added while it runs.

use super::Glyph;
use crate::look::{self, Look};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

/// The icons every pack must draw: those of the applications a phone always has.
pub const REQUIRED: &[&str] = &[
    "settings",
    "themes",
    "browser",
    "files",
    "clock",
    "calculator",
    "notes",
    "music",
    "info",
    "sketch",
    "phone",
    "messages",
    "camera",
    "photos",
    "calendar",
];

/// The most packs a program holds, those replaced by newer ones included.
const MOST: usize = 256;
/// The most shapes in one symbol, and points in one line.
const SHAPES: usize = 64;
const POINTS: usize = 32;
/// The most points in one outline or stroke, and in all of a symbol's.
pub const OUTLINE: usize = 200;
pub const DETAIL: usize = 900;

/// One stroke of a symbol, on a square of 100 units whose middle is (0, 0).
#[derive(Debug, PartialEq)]
pub(super) enum Shape {
    /// What closed outlines hold, their points in tenths of a unit.
    Fill {
        contours: Vec<Vec<(i32, i32)>>,
        even_odd: bool,
        colour: Option<u32>,
    },
    /// A line along points in tenths of a unit, `width` tenths wide, its ends and corners round.
    Stroke {
        points: Vec<(i32, i32)>,
        width: i32,
        colour: Option<u32>,
    },
    Line {
        points: Vec<(i32, i32)>,
        width: i32,
    },
    /// Part of a circle, in degrees clockwise from the right.
    Arc {
        centre: (i32, i32),
        radius: i32,
        from: i32,
        to: i32,
        width: i32,
    },
    /// A whole circle, which clears what is inside it.
    Ring {
        centre: (i32, i32),
        radius: i32,
    },
    /// A rounded rectangle; a hole shows what is behind the symbol.
    Box {
        at: (i32, i32),
        size: (i32, i32),
        round: i32,
        hole: bool,
    },
    Dot {
        centre: (i32, i32),
        radius: i32,
        hole: bool,
    },
}

impl Shape {
    /// The same shape in the pack's ink.
    pub(super) fn inked(&self) -> Self {
        match self {
            Self::Fill {
                contours, even_odd, ..
            } => Self::Fill {
                contours: contours.clone(),
                even_odd: *even_odd,
                colour: None,
            },
            Self::Stroke { points, width, .. } => Self::Stroke {
                points: points.clone(),
                width: *width,
                colour: None,
            },
            // The others have no colour of their own, and are never asked.
            _ => Self::Fill {
                contours: Vec::new(),
                even_odd: false,
                colour: None,
            },
        }
    }
}

/// What part of a tile is painted with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Colour {
    /// The application's own.
    App,
    Accent,
    OnAccent,
    /// White under light colours and nearly black under dark ones.
    Paper,
    Fixed(u32),
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Rules {
    pub tile: Colour,
    pub ink: Colour,
    pub border: Option<Colour>,
    pub comet: Option<Colour>,
    /// Roundness of the tile's corners, as a part of its width out of 100.
    pub corner: u8,
}

struct Def {
    id: String,
    name: String,
    about: String,
    author: String,
    rules: Rules,
    symbols: BTreeMap<&'static str, Vec<Shape>>,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawShape {
    line: Option<Vec<[i32; 2]>>,
    arc: Option<[i32; 5]>,
    ring: Option<[i32; 3]>,
    #[serde(rename = "box")]
    rect: Option<[i32; 5]>,
    dot: Option<[i32; 3]>,
    fill: Option<Vec<Vec<[i32; 2]>>>,
    stroke: Option<Vec<[i32; 2]>>,
    /// Its own colour, for a fill or a stroke; without it, the pack's ink.
    color: Option<String>,
    #[serde(default)]
    even_odd: bool,
    #[serde(default)]
    hole: bool,
    width: Option<i32>,
}

/// The `[icons]` part of a `.rdtheme` file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Section {
    tile: Option<String>,
    ink: Option<String>,
    border: Option<String>,
    comet: Option<String>,
    corner: Option<u8>,
    #[serde(default)]
    symbols: BTreeMap<String, Vec<RawShape>>,
}

/// A pack's part of a file, checked.
pub(crate) struct Drawn {
    rules: Rules,
    symbols: BTreeMap<&'static str, Vec<Shape>>,
}

impl std::fmt::Debug for Drawn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} symbols", self.symbols.len())
    }
}

impl Drawn {
    /// The required icons it does not draw.
    pub(crate) fn missing(&self) -> Vec<&'static str> {
        let drawn = |name: &&str| !self.symbols.contains_key(*name);
        REQUIRED.iter().copied().filter(drawn).collect()
    }
}

impl Section {
    pub(crate) fn draw(self) -> Result<Drawn, String> {
        let corner = self.corner.unwrap_or(32);
        if corner > 50 {
            return Err("corner is from 0, square, to 50, round".into());
        }
        let rules = Rules {
            tile: colour(self.tile.as_deref().unwrap_or("app"))?,
            ink: colour(self.ink.as_deref().unwrap_or("white"))?,
            border: optional(self.border.as_deref())?,
            comet: optional(self.comet.as_deref())?,
            corner,
        };
        Ok(Drawn {
            rules,
            symbols: symbols(self.symbols)?,
        })
    }
}

fn within(values: &[i32], low: i32, high: i32) -> Result<(), String> {
    if values.iter().all(|v| (low..=high).contains(v)) {
        Ok(())
    } else {
        Err(format!("{values:?} is outside {low} to {high}"))
    }
}

fn outline(points: Vec<[i32; 2]>, least: usize) -> Result<Vec<(i32, i32)>, String> {
    if !(least..=OUTLINE).contains(&points.len()) {
        return Err(format!("an outline has {least} to {OUTLINE} points"));
    }
    within(points.as_flattened(), -600, 600)?;
    Ok(points.into_iter().map(|[x, y]| (x, y)).collect())
}

fn shape(raw: RawShape) -> Result<Shape, String> {
    let colour = match &raw.color {
        Some(written) => Some(
            written
                .strip_prefix('#')
                .and_then(crate::theme::colour)
                .ok_or_else(|| format!("`{written}` is not a colour"))?,
        ),
        None => None,
    };
    if raw.fill.is_some() || raw.stroke.is_some() {
        let others = raw.line.is_some()
            || raw.arc.is_some()
            || raw.ring.is_some()
            || raw.rect.is_some()
            || raw.dot.is_some();
        if others || (raw.fill.is_some() && raw.stroke.is_some()) {
            return Err("a shape is one kind".into());
        }
        if let Some(contours) = raw.fill {
            if contours.is_empty() {
                return Err("a fill has an outline".into());
            }
            let contours: Result<Vec<_>, _> = contours.into_iter().map(|c| outline(c, 3)).collect();
            return Ok(Shape::Fill {
                contours: contours?,
                even_odd: raw.even_odd,
                colour,
            });
        }
        let width = raw.width.unwrap_or(40);
        within(&[width], 5, 300)?;
        return Ok(Shape::Stroke {
            points: outline(raw.stroke.unwrap_or_default(), 2)?,
            width,
            colour,
        });
    }
    if colour.is_some() {
        return Err("only a fill or a stroke has its own color".into());
    }
    let width = raw.width.unwrap_or(4);
    within(&[width], 2, 12)?;
    let kinds = [
        raw.line.is_some(),
        raw.arc.is_some(),
        raw.ring.is_some(),
        raw.rect.is_some(),
        raw.dot.is_some(),
    ];
    if kinds.iter().filter(|&&given| given).count() != 1 {
        return Err("a shape is one of fill, stroke, line, arc, ring, box and dot".into());
    }
    if let Some(points) = raw.line {
        if !(2..=POINTS).contains(&points.len()) {
            return Err(format!("a line has 2 to {POINTS} points"));
        }
        within(points.as_flattened(), -50, 50)?;
        let points = points.into_iter().map(|[x, y]| (x, y)).collect();
        return Ok(Shape::Line { points, width });
    }
    if let Some([x, y, radius, from, to]) = raw.arc {
        within(&[x, y], -50, 50)?;
        within(&[radius], 1, 60)?;
        within(&[from, to], -360, 720)?;
        return Ok(Shape::Arc {
            centre: (x, y),
            radius,
            from,
            to,
            width,
        });
    }
    if let Some([x, y, radius]) = raw.ring {
        within(&[x, y], -50, 50)?;
        within(&[radius], 5, 46)?;
        return Ok(Shape::Ring {
            centre: (x, y),
            radius,
        });
    }
    if let Some([x, y, wide, high, round]) = raw.rect {
        within(&[x, y], -50, 50)?;
        within(&[wide, high], 1, 100)?;
        within(&[round], 0, 50)?;
        return Ok(Shape::Box {
            at: (x, y),
            size: (wide, high),
            round,
            hole: raw.hole,
        });
    }
    let [x, y, radius] = raw.dot.unwrap_or_default();
    within(&[x, y], -50, 50)?;
    within(&[radius], 1, 50)?;
    Ok(Shape::Dot {
        centre: (x, y),
        radius,
        hole: raw.hole,
    })
}

fn symbols(
    raw: BTreeMap<String, Vec<RawShape>>,
) -> Result<BTreeMap<&'static str, Vec<Shape>>, String> {
    let mut found = BTreeMap::new();
    for (name, shapes) in raw {
        let glyph = Glyph::named(&name).ok_or_else(|| format!("no symbol `{name}`"))?;
        if shapes.is_empty() || shapes.len() > SHAPES {
            return Err(format!("`{name}` has 1 to {SHAPES} shapes"));
        }
        let shapes: Result<Vec<_>, _> = shapes.into_iter().map(shape).collect();
        let shapes = shapes.map_err(|why| format!("`{name}`: {why}"))?;
        let points: usize = shapes
            .iter()
            .map(|shape| match shape {
                Shape::Fill { contours, .. } => contours.iter().map(Vec::len).sum(),
                Shape::Stroke { points, .. } => points.len(),
                _ => 0,
            })
            .sum();
        if points > DETAIL {
            return Err(format!("`{name}` has more than {DETAIL} points"));
        }
        found.insert(glyph.name(), shapes);
    }
    Ok(found)
}

fn colour(written: &str) -> Result<Colour, String> {
    Ok(match written {
        "app" => Colour::App,
        "accent" => Colour::Accent,
        "on-accent" => Colour::OnAccent,
        "paper" => Colour::Paper,
        "white" => Colour::Fixed(0xFF_FFFF),
        other => other
            .strip_prefix('#')
            .and_then(crate::theme::colour)
            .map(Colour::Fixed)
            .ok_or_else(|| format!("`{other}` is not a colour"))?,
    })
}

fn optional(written: Option<&str>) -> Result<Option<Colour>, String> {
    match written {
        None | Some("none") => Ok(None),
        Some(text) => colour(text).map(Some),
    }
}

fn define(look: Look, text: &str) -> Result<Def, String> {
    let drawn = look.icons.ok_or("it has no icons")?;
    Ok(Def {
        id: look.id,
        name: look.name,
        about: look.about,
        author: look.author,
        rules: drawn.rules,
        symbols: drawn.symbols,
        text: text.to_owned(),
    })
}

/// The system's own shapes, for every symbol.
static BASE: LazyLock<BTreeMap<&'static str, Vec<Shape>>> = LazyLock::new(|| {
    #[derive(Deserialize)]
    struct Base {
        symbols: BTreeMap<String, Vec<RawShape>>,
    }
    let base: Base = toml::from_str(include_str!("symbols.toml")).expect("the system's symbols");
    symbols(base.symbols).expect("the system's symbols")
});

/// The packs that are part of the system, in the order of the constants below.
const BUILT: [(&str, &str); 4] = [
    ("orbit", include_str!("packs/orbit.rdtheme")),
    ("line", include_str!("packs/line.rdtheme")),
    ("mono", include_str!("packs/mono.rdtheme")),
    ("comet", include_str!("packs/comet.rdtheme")),
];

static PACKS: LazyLock<Mutex<Vec<&'static Def>>> = LazyLock::new(|| {
    let built = BUILT.map(|(id, text)| {
        let def = look::read(id, text).and_then(|look| define(look, text));
        let def = def.expect("the system's icon packs");
        &*Box::leak(Box::new(def))
    });
    Mutex::new(built.to_vec())
});

fn packs() -> MutexGuard<'static, Vec<&'static Def>> {
    PACKS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One of the packs this program knows. The same id with other contents is another pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pack(u16);

impl Pack {
    /// White symbols on colour: the default.
    pub const ORBIT: Self = Self(0);
    pub const LINE: Self = Self(1);
    pub const MONO: Self = Self(2);
    pub const COMET: Self = Self(3);
    /// Those that are part of the system.
    pub const BUILT: &[Self] = &[Self::ORBIT, Self::LINE, Self::MONO, Self::COMET];

    /// Takes in a pack from a file. The system's own cannot be replaced.
    pub fn add(id: &str, text: &str) -> Result<Self, String> {
        if BUILT.iter().any(|(built, _)| *built == id) {
            return Err(format!("`{id}` is one of the system's"));
        }
        let mut packs = packs();
        let same = |def: &&Def| def.id == id && def.text == text;
        if let Some(at) = packs.iter().position(same) {
            return Ok(Self(at as u16));
        }
        if packs.len() >= MOST {
            return Err("too many icon packs".into());
        }
        // Kept for as long as the program runs, so that a theme can name one by number.
        let def = Box::leak(Box::new(define(look::parse(id, text)?, text)?));
        packs.push(def);
        Ok(Self((packs.len() - 1) as u16))
    }

    /// The pack called `id`, the newest if it has been replaced.
    pub fn named(id: &str) -> Option<Self> {
        let at = packs().iter().rposition(|def| def.id == id)?;
        Some(Self(at as u16))
    }

    fn def(self) -> &'static Def {
        let packs = packs();
        packs.get(usize::from(self.0)).unwrap_or(&packs[0])
    }

    /// Whether it is part of the system.
    pub fn built(self) -> bool {
        usize::from(self.0) < BUILT.len()
    }

    /// As the setting holds it: its file's name, not the [`Pack::title`] in it.
    #[allow(clippy::misnamed_getters)]
    pub fn name(self) -> &'static str {
        &self.def().id
    }

    /// As the user sees it.
    pub fn title(self) -> &'static str {
        &self.def().name
    }

    pub fn author(self) -> &'static str {
        &self.def().author
    }

    pub fn about(self) -> &'static str {
        &self.def().about
    }

    /// Its file.
    pub fn text(self) -> &'static str {
        &self.def().text
    }

    pub(super) fn rules(self) -> Rules {
        self.def().rules
    }

    /// The shapes of a symbol: the pack's own, or else the system's.
    pub(super) fn shapes(self, glyph: Glyph) -> &'static [Shape] {
        self.def()
            .symbols
            .get(glyph.name())
            .or_else(|| BASE.get(glyph.name()))
            .map_or(&[], Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pack with a dot for every required icon, and one of them drawn further.
    fn candy() -> String {
        let mut text = String::from(
            "name = \"Candy\"\nauthor = \"A Designer\"\n[icons]\ncorner = 50\n[icons.symbols]\n",
        );
        for name in REQUIRED {
            let shapes = if *name == "music" {
                "[{ dot = [0, 0, 20] }, { line = [[0, 0], [0, -30]], width = 8 }]"
            } else {
                "[{ dot = [0, 0, 20] }]"
            };
            text.push_str(&format!("{name} = {shapes}\n"));
        }
        text
    }

    #[test]
    fn every_symbol_has_the_systems_shapes() {
        for &glyph in Glyph::ALL {
            assert!(!Pack::ORBIT.shapes(glyph).is_empty(), "{glyph:?}");
        }
        assert!(REQUIRED.iter().all(|name| Glyph::named(name).is_some()));
    }

    #[test]
    fn a_pack_draws_its_own_and_leaves_the_rest() {
        let added = Pack::add("candy", &candy()).unwrap();
        assert_eq!(Pack::add("candy", &candy()), Ok(added));
        assert_eq!(Pack::named("candy"), Some(added));
        assert_eq!(added.shapes(Glyph::Music).len(), 2);
        assert_eq!(added.shapes(Glyph::Vault), Pack::ORBIT.shapes(Glyph::Vault));
        assert!(!added.built());
    }

    #[test]
    fn a_pack_without_a_required_icon_is_refused() {
        let less = candy().replace("clock = ", "vault = ");
        let why = Pack::add("less", &less).unwrap_err();
        assert_eq!(why, "it has no icon for: clock");
        assert_eq!(Pack::named("less"), None);
    }

    #[test]
    fn a_pack_that_breaks_the_rules_is_refused() {
        let why = |text: &str| Pack::add("bad", text).unwrap_err();
        let candy = candy();
        assert!(why(&candy.replace("music", "toaster")).contains("symbol"));
        assert!(why(&candy.replace("20] }", "900] }")).contains("outside"));
        assert!(why(&candy.replace("corner = 50", "corner = 90")).contains("corner"));
        assert!(why(&format!("run = 1\n{candy}")).contains("unknown field"));
        assert!(why(&format!("{candy}#{}", "x".repeat(look::LOOK_LIMIT))).contains("large"));
        assert!(Pack::add("orbit", &candy).is_err());
    }
}
