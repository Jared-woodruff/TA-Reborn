//! The design system (`design/`: written by `tools/design/build.py` out of this crate, its guides and pages by hand) held to the
//! interface it is taken from, and to itself: its colours, lamps and measures are the code's, its guides name what is there, its
//! pages use what the web kit has and show the whole of it, and what it copies is still what it was copied from.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}")).replace("\r\n", "\n")
}

/// The files of a folder with that ending, by their paths from the repository's root.
fn files(folder: &str, ending: &str) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(root().join(folder)).unwrap_or_else(|e| panic!("{folder}: {e}")).map(|f| f.unwrap().file_name().into_string().unwrap()).filter(|f| f.ends_with(ending)).collect();
    all.sort();
    all.iter().map(|f| format!("{folder}/{f}")).collect()
}

/// What stands between each `before` and the next `after` in a text.
fn between<'a>(text: &'a str, before: &str, after: &str) -> Vec<&'a str> {
    text.split(before).skip(1).filter_map(|rest| rest.split_once(after)).map(|(what, _)| what).collect()
}

fn hex(rgb: &str) -> String {
    let rgb: Vec<u8> = rgb.split(',').map(|n| n.trim().parse().unwrap()).collect();
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

/// The interface's colours as its code has them.
fn palette() -> BTreeMap<String, String> {
    let of = |line: &str| {
        let (name, rest) = line.strip_prefix("pub const ")?.split_once(": Color32 = Color32::from_rgb(")?;
        Some((name.to_lowercase().replace('_', "-"), hex(rest.split_once(')')?.0)))
    };
    let all: BTreeMap<_, _> = read("crates/ta_ui/src/theme.rs").lines().filter_map(of).collect();
    assert!(all.len() > 20, "the colours are written otherwise now: {all:?}");
    all
}

#[test]
fn the_tokens_are_the_codes() {
    let (css, json, page) = (read("design/web/tokens.css"), read("design/tokens.json"), read("design/index.html"));
    let mut told = BTreeMap::new();
    for line in css.lines() {
        if let Some((name, value)) = line.trim().strip_prefix("--ta-").and_then(|l| l.split_once(": "))
            && value.starts_with('#')
        {
            told.insert(name.to_owned(), value[..7].to_owned());
        }
    }
    assert_eq!(told, palette(), "run tools/design/build.py --only tokens");
    for (name, value) in palette() {
        let block = json.split_once(&format!("\n    \"{name}\": {{")).unwrap_or_else(|| panic!("{name} is not among the tokens")).1;
        assert_eq!(between(block, "\"hex\": \"", "\"")[0], value, "{name}: run tools/design/build.py --only tokens");
        assert!(page.contains(&format!(">{name}</span><small>{value}</small>")), "design/index.html does not show {name} as {value}");
    }

    let shades = read("crates/ta_ui/src/steel.rs");
    let shades = shades.split_once("fn shades(").unwrap().1;
    for lamp in ["Green", "Red", "Amber"] {
        let of: Vec<String> = between(between(shades, &format!("Lamp::{lamp} => ["), "],\n")[0], "(", ")").iter().take(3).map(|rgb| hex(rgb)).collect();
        assert!(css.contains(&format!("--ta-lamp-{}: linear-gradient({});", lamp.to_lowercase(), of.join(", "))), "{lamp}: {of:?}: run tools/design/build.py --only tokens");
    }

    let pace = ta_ui::motion::Pace::FULL;
    for (name, seconds) in [("page-in", pace.page_in), ("page-out", pace.page_out), ("dialog-in", pace.dialog_in), ("dialog-out", pace.dialog_out), ("stagger", pace.stagger), ("glide", pace.glide)] {
        assert!(css.contains(&format!("--ta-time-{name}: {}ms;", (seconds * 1000.0).round())), "{name}: run tools/design/build.py --only tokens");
    }
    assert!(css.contains(&format!("--ta-conduit: {}px;", ta_ui::steel::CONDUIT)));
}

/// The heading's own address on GitHub's page.
fn address(heading: &str) -> String {
    heading.trim().to_lowercase().chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).map(|c| if c == ' ' { '-' } else { c }).collect()
}

#[test]
fn the_guides_name_what_is_there() {
    let guides = files("design", ".md");
    assert_eq!(guides, ["design/README.md", "design/TRAILERS.md", "design/VOICE.md"]);
    let pages: Vec<String> = files("design", ".html").into_iter().chain(files("design/video", ".html")).collect();
    let sheets: Vec<String> = files("design/web", ".css").into_iter().chain(files("design/video", ".css")).collect();
    let mut missing = Vec::new();
    let mut named = 0;
    for file in guides.iter().chain(&pages).chain(&sheets) {
        let text = read(file);
        let mut targets: Vec<&str> = Vec::new();
        if file.ends_with(".md") {
            targets.extend(between(&text, "](", ")"));
        } else {
            for before in ["src=\"", "href=\"", "poster=\"", "url(\""] {
                targets.extend(between(&text, before, "\""));
            }
        }
        for target in targets.into_iter().filter(|t| !t.is_empty() && *t != "…" && !t.contains("://") && !t.starts_with("data:")) {
            named += 1;
            let (path, place) = target.split_once('#').unwrap_or((target, ""));
            let path = path.split('?').next().unwrap();
            let there = if path.is_empty() { root().join(file) } else { root().join(file).parent().unwrap().join(path) };
            if !there.exists() {
                missing.push(format!("{file}: {target}"));
            } else if !place.is_empty() {
                let text = std::fs::read_to_string(&there).unwrap();
                let found = if there.extension().is_some_and(|e| e == "md") { text.lines().any(|l| l.starts_with('#') && address(l.trim_start_matches('#')) == place) } else { text.contains(&format!("id=\"{place}\"")) };
                if !found {
                    missing.push(format!("{file}: {target}: no such place in it"));
                }
            }
        }
    }
    assert!(named > 100, "only {named} looked at");
    assert!(missing.is_empty(), "{missing:#?}");
}

/// The commands the guides give have the options they give them.
#[test]
fn the_guides_commands_are_there() {
    let mut looked = 0;
    for file in files("design", ".md").into_iter().chain(["design/index.html".to_owned(), "tools/film/example.toml".to_owned()]) {
        for line in read(&file).lines() {
            let Some(at) = line.find("python ").filter(|_| line.contains(".py ")) else { continue };
            let words: Vec<&str> = line[at..].split_whitespace().collect();
            let script = read(words[1]);
            // (A template's own words and pictures are options as well; what stands after a lone `--` is the game's.)
            let template = if words[1] == "design/video/render.py" { read(&format!("design/video/{}.html", words[2])) } else { String::new() };
            for option in words.iter().take_while(|w| **w != "--").map(|w| w.trim_matches(['[', ']', '`', '|'])).filter(|w| w.starts_with("--")) {
                let named = |mark: &str| template.contains(&format!("{mark}=\"{}\"", &option[2..]));
                assert!(script.contains(&format!("\"{option}\"")) || named("data-word") || named("data-picture"), "{file}: {} has no {option}", words[1]);
            }
            looked += 1;
        }
    }
    assert!(looked >= 6, "only {looked} looked at");
}

fn classes(text: &str) -> BTreeSet<String> {
    between(text, "class=\"", "\"").iter().flat_map(|c| c.split_whitespace()).filter(|c| c.starts_with("ta-")).map(str::to_owned).collect()
}

#[test]
fn the_pages_use_what_the_kit_has_and_show_the_whole_of_it() {
    let mut kit = BTreeSet::new();
    for rest in read("design/web/ta-reborn.css").split(".ta-").skip(1) {
        kit.insert(format!("ta-{}", rest.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).next().unwrap()));
    }
    let page = classes(&read("design/index.html"));
    assert_eq!(kit.difference(&page).collect::<Vec<_>>(), Vec::<&String>::new(), "the kit has them, design/index.html does not show them");
    for file in ["design/index.html".to_owned(), "design/README.md".to_owned()].into_iter().chain(files("design/video", ".html")) {
        assert_eq!(classes(&read(&file)).difference(&kit).collect::<Vec<_>>(), Vec::<&String>::new(), "{file} uses them, the kit does not have them");
    }
}

#[test]
fn what_is_copied_is_still_what_it_was_copied_from() {
    let same = |copy: &str, of: &str| assert!(std::fs::read(root().join(copy)).unwrap() == std::fs::read(root().join(of)).unwrap(), "{copy} is not {of}: run tools/design/build.py --only logo,pictures");
    same("design/logo/emblem.svg", "branding/emblem.svg");
    same("design/logo/emblem-512.png", "branding/emblem-512.png");
    same("design/logo/favicon.png", "branding/emblem-32.png");
    for name in ["skirmish", "campaign", "scenarios", "conquest", "multiplayer"] {
        same(&format!("design/pictures/{name}.jpg"), &format!("apps/ta_launcher/posters/{name}.jpg"));
    }
}

/// Every part of the steelwork stands in its table with its own size, and what may be cut off it leaves something between.
#[test]
fn the_steel_has_its_table() {
    let table = read("design/steel/steel.json");
    let parts = files("design/steel", ".png");
    assert_eq!(between(&table, "\"file\": \"", "\"").len(), parts.len());
    for part in parts {
        let name = part.rsplit('/').next().unwrap();
        let of = between(&table, &format!("\"file\": \"{name}\""), "}").pop().unwrap_or_else(|| panic!("{name} is not in the table"));
        let numbers = |key: &str| between(of, &format!("\"{key}\": ["), "]").first().map(|n| n.split(", ").map(|n| n.parse::<u32>().unwrap()).collect::<Vec<_>>());
        let png = std::fs::read(root().join(&part)).unwrap();
        let side = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
        let (wide, high) = (side(16), side(20));
        assert_eq!(numbers("size"), Some(vec![wide, high]), "{name}");
        for key in ["cut", "edge"] {
            if let Some(n) = numbers(key) {
                assert!(n.len() == 4 && n[0] + n[2] < high && n[1] + n[3] < wide, "{name}: {key} {n:?} of {wide} × {high}");
            }
        }
    }
}

/// What lies in a repository stays in it for good: films and large pictures belong elsewhere.
#[test]
fn the_folder_stays_small() {
    fn size(folder: &Path) -> u64 {
        std::fs::read_dir(folder).unwrap().map(|f| f.unwrap()).map(|f| if f.file_type().unwrap().is_dir() { size(&f.path()) } else { f.metadata().unwrap().len() }).sum()
    }
    let all = size(&root().join("design"));
    assert!(all < 24_000_000, "design/ holds {all} bytes");
}
