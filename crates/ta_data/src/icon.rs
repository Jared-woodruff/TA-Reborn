//! Strategic icons a mod chooses (TA Reborn's own keys, under the Spring engine's names). A unit's
//! `IconType=<name>` (in its `[UNITINFO]`) names one of the shapes the game draws ([`SHAPES`]), or
//! an icon type the mod defines in `gamedata/icontypes.tdf` ([`ICON_TYPES`]), a section a type:
//!
//! ```text
//! [artillery]
//! {
//!     shape=hexagon;
//!     size=1.3;
//! }
//! ```
//!
//! `shape` is one of [`SHAPES`] (none: the shape the game gives the unit); `size` multiplies the
//! size the game gives the unit's icon (by what the unit is and what it costs), from [`MIN_SIZE`]
//! to [`MAX_SIZE`] (none: 1). A type of the mod's comes before a shape of the same name. A unit
//! without the key, or naming nothing there is, keeps the icon the game gives it (ta_game's
//! `strategic::icon_of`). Presentation only: the simulation never reads them.

use std::collections::BTreeMap;

use ta_formats::tdf::{TdfDocument, TdfSection};
use ta_vfs::Vfs;

/// The file a mod defines its icon types in.
pub const ICON_TYPES: &str = "gamedata/icontypes.tdf";

/// The shapes a strategic icon may take, by name, as a unit's `IconType` or a type's `shape` names
/// them (ta_render's `IconShape::named`: a test in ta_game holds the two together).
pub const SHAPES: [&str; 12] = ["circle", "square", "triangle", "diamond", "star", "hexagon", "hollowsquare", "hollowcircle", "cross", "chevron", "octagon", "bar"];

/// The least and the most an icon type's `size` multiplies an icon by (one past them is held to
/// them).
pub const MIN_SIZE: f64 = 0.25;
pub const MAX_SIZE: f64 = 4.0;

/// The keys an icon type is read by.
const KEYS: [&str; 2] = ["shape", "size"];

/// A unit's strategic icon as its `IconType` chooses it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconType {
    /// One of [`SHAPES`]; none: the shape the game gives the unit.
    pub shape: Option<&'static str>,
    /// What the size the game gives the unit's icon is multiplied by.
    pub size: f64,
}

impl Default for IconType {
    fn default() -> Self {
        IconType { shape: None, size: 1.0 }
    }
}

/// Something in an icon type the game reads otherwise than written.
#[derive(Clone, Debug, PartialEq)]
pub enum IconProblem {
    /// Its `shape` is none of [`SHAPES`]: the unit's own shape is kept.
    UnknownShape(String),
    /// Its `size` is no number above 0: 1 is taken.
    BadSize(String),
    /// Its `size` is outside [`MIN_SIZE`]..=[`MAX_SIZE`]: held to them.
    SizeOutside(f64),
    /// A key the game does not read (the Spring engine's `bitmap`, `radiusadjust`, `distance`).
    UnknownKey(String),
    /// Neither a shape nor a size: it changes nothing.
    Empty,
}

/// The shape of that name (case aside), one of [`SHAPES`].
pub fn shape(name: &str) -> Option<&'static str> {
    let name = name.trim();
    SHAPES.into_iter().find(|s| s.eq_ignore_ascii_case(name))
}

/// An icon type, `[<name>]` in [`ICON_TYPES`], as the game reads it, and what it reads otherwise
/// than written.
pub fn read(section: &TdfSection) -> (IconType, Vec<IconProblem>) {
    let mut problems = Vec::new();
    let mut icon = IconType::default();
    let given = |key: &str| section.get(key).map(str::trim).filter(|v| !v.is_empty());
    if let Some(name) = given("shape") {
        icon.shape = shape(name);
        if icon.shape.is_none() {
            problems.push(IconProblem::UnknownShape(name.to_string()));
        }
    }
    if let Some(value) = given("size") {
        match value.parse::<f64>() {
            Ok(size) if size.is_finite() && size > 0.0 => {
                icon.size = size.clamp(MIN_SIZE, MAX_SIZE);
                if icon.size != size {
                    problems.push(IconProblem::SizeOutside(size));
                }
            }
            _ => problems.push(IconProblem::BadSize(value.to_string())),
        }
    }
    for (key, _) in &section.entries {
        let key = key.trim();
        if !KEYS.iter().any(|k| k.eq_ignore_ascii_case(key)) && !problems.iter().any(|p| matches!(p, IconProblem::UnknownKey(k) if k.eq_ignore_ascii_case(key))) {
            problems.push(IconProblem::UnknownKey(key.to_string()));
        }
    }
    if given("shape").is_none() && given("size").is_none() {
        problems.push(IconProblem::Empty);
    }
    (icon, problems)
}

/// The icon types of [`ICON_TYPES`]'s document, by name (lower case; of two of a name, the later),
/// and what each reads otherwise than written.
pub fn read_all(doc: &TdfDocument) -> (BTreeMap<String, IconType>, Vec<(String, IconProblem)>) {
    let mut types = BTreeMap::new();
    let mut problems = Vec::new();
    for s in &doc.sections {
        let name = s.name.trim().to_ascii_lowercase();
        if name.is_empty() {
            continue;
        }
        let (icon, found) = read(s);
        problems.extend(found.into_iter().map(|p| (s.name.trim().to_string(), p)));
        types.insert(name, icon);
    }
    (types, problems)
}

/// The mods' icon types ([`ICON_TYPES`]), what each reads otherwise than written logged.
pub fn load(vfs: &Vfs) -> BTreeMap<String, IconType> {
    let Some(bytes) = vfs.read_opt(ICON_TYPES) else { return BTreeMap::new() };
    let (types, problems) = read_all(&ta_formats::tdf::parse_bytes(&bytes));
    for (name, problem) in problems {
        log::warn!("{ICON_TYPES}: [{name}]: {problem:?}");
    }
    types
}

/// The icon a unit's `IconType` names: a type of `types` (the mod's), else one of [`SHAPES`] at
/// the unit's own size; none where it names nothing (or nothing there is).
pub fn resolve(name: &str, types: &BTreeMap<String, IconType>) -> Option<IconType> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    types.get(&name.to_ascii_lowercase()).copied().or_else(|| shape(name).map(|shape| IconType { shape: Some(shape), size: 1.0 }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(text: &str) -> TdfDocument {
        ta_formats::tdf::parse_bytes(text.as_bytes())
    }

    /// An icon type gives a shape of the game's and a size, each optional; what it gets wrong is
    /// told, and read as the game reads it.
    #[test]
    fn an_icon_type_is_read_as_its_shape_and_size() {
        let (types, problems) = read_all(&doc("[Artillery]{shape=Hexagon;size=1.3;} [big]{size=2;} [odd]{shape=blob;size=-1;bitmap=icons/odd.tga;} [huge]{size=9;} [none]{}"));
        assert_eq!(types["artillery"], IconType { shape: Some("hexagon"), size: 1.3 });
        assert_eq!(types["big"], IconType { shape: None, size: 2.0 }, "a size alone keeps the unit's own shape");
        assert_eq!(types["odd"], IconType::default(), "an unknown shape and a bad size change nothing");
        assert_eq!(types["huge"].size, MAX_SIZE, "held to the most");
        let told = |name: &str| problems.iter().filter(|(n, _)| n == name).map(|(_, p)| p.clone()).collect::<Vec<_>>();
        assert!(told("Artillery").is_empty() && told("big").is_empty());
        assert_eq!(told("odd"), vec![IconProblem::UnknownShape("blob".into()), IconProblem::BadSize("-1".into()), IconProblem::UnknownKey("bitmap".into())]);
        assert_eq!(told("huge"), vec![IconProblem::SizeOutside(9.0)]);
        assert_eq!(told("none"), vec![IconProblem::Empty]);
    }

    /// A unit's `IconType` names the mod's type before a shape of the game's; a shape alone keeps
    /// the unit's own size; nothing named, or nothing there is, keeps the unit's own icon.
    #[test]
    fn a_units_icon_type_is_the_mods_type_or_a_shape() {
        let (types, _) = read_all(&doc("[artillery]{shape=cross;size=1.5;} [star]{shape=octagon;}"));
        assert_eq!(resolve("ARTILLERY", &types), Some(IconType { shape: Some("cross"), size: 1.5 }));
        assert_eq!(resolve(" chevron ", &types), Some(IconType { shape: Some("chevron"), size: 1.0 }));
        assert_eq!(resolve("star", &types), Some(IconType { shape: Some("octagon"), size: 1.0 }), "the mod's type of a shape's name first");
        assert_eq!(resolve("", &types), None);
        assert_eq!(resolve("default", &types), None, "nothing there is: the unit's own");
        assert!(SHAPES.iter().all(|s| shape(&s.to_ascii_uppercase()) == Some(*s)));
    }
}
