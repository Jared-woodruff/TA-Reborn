//! What the credits say of the original's makers. It opens with Total Annihilation's own credits
//! screen, in its own words (`guis/credits.gui`: the name, the copyright line and "Have a nice day",
//! which the film's armies say at its end), and goes on with the teams of The Core Contingency,
//! Battle Tactics and the TA editor as their readmes in the player's install list them. All of it is
//! read from the install when the credits open; none of it is in TA Reborn. (Text is translated as
//! it is put together.) The credits are played as a film, `credits_show.rs`, whose cards for TA
//! Reborn's own makers are `credits_show/cards.rs`'s.

use std::path::Path;

use ta_ui::i18n::{n, t, tf};
use ta_vfs::Vfs;

/// A part of the roll: a title, where it comes from, and its roles with their names.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub title: String,
    pub source: String,
    pub blocks: Vec<Block>,
}

/// A role and the people in it (a role may be empty: a line on its own).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Block {
    pub role: String,
    pub names: Vec<String>,
}

impl Block {
    pub fn new(role: impl Into<String>, names: Vec<String>) -> Block {
        Block { role: role.into(), names }
    }
}

/// The original game's: TA's own credits screen, then the expansions' and the editor's
/// teams from their readmes (those the install has).
pub fn original(vfs: &Vfs, root: Option<&Path>) -> Vec<Section> {
    let mut sections = Vec::new();
    // TA's credits screen: its name, and the line under it. (Its last one is [`last_word`].)
    if let [name, under @ .., _] = &screen_lines(vfs)[..] {
        let under = under.iter().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>();
        sections.push(Section { title: name.to_uppercase(), source: under.join(" · "), blocks: Vec::new() });
    }
    // (Each with what its names are, in the words of the screen's own above: not its file's.)
    let readmes = [
        ("taccread.txt", "TOTAL ANNIHILATION: THE CORE CONTINGENCY", n("The expansion's team, from its readme")),
        ("btreadme.txt", "TOTAL ANNIHILATION: BATTLE TACTICS", n("The mission pack's team, from its readme")),
        ("taeread.txt", "THE TOTAL ANNIHILATION EDITOR", n("The editor's team, from its readme")),
    ];
    for (file, title, source) in readmes {
        let Some(text) = root.and_then(|r| read_insensitive(r, file)) else { continue };
        let blocks = readme_credits(&text);
        if !blocks.is_empty() {
            sections.push(Section { title: title.into(), source: t(source).into(), blocks });
        }
    }
    sections
}

/// Every line of TA's credits screen but its caption and its button.
fn screen_lines(vfs: &Vfs) -> Vec<String> {
    let Some(gui) = vfs.read_opt("guis/credits.gui") else { return Vec::new() };
    latin1(&gui)
        .lines()
        .filter_map(|l| l.trim().strip_prefix("text=").map(|v| v.trim_end_matches(';').trim().to_string()))
        .filter(|v| !v.is_empty() && !v.eq_ignore_ascii_case("credits") && !v.eq_ignore_ascii_case("ok"))
        .collect()
}

/// What TA's credits screen ends with: "Have a nice day". (The film's armies say it in the end: `tools/credits/acts.py`.)
#[cfg(test)]
pub fn last_word(vfs: &Vfs) -> Option<String> {
    screen_lines(vfs).pop()
}

/// The band whose song the credits play, and the song (`credits_song.rs`): names, not translated.
pub const HADAL_STATIC: &str = ta_ui::credits::BAND;
pub const SONG: &str = ta_ui::credits::SONG;

/// The credits in a readme: what follows its "Credits" heading (the last one: the first may
/// be the contents) up to the legal small print. Roles sit on a line of their own with the
/// names under them, or before a colon with the names after it ("Programming: A, B and C").
pub fn readme_credits(text: &str) -> Vec<Block> {
    let lines: Vec<&str> = text.lines().map(|l| l.trim_end_matches('\r')).collect();
    let heading = |l: &str| {
        let l = l.trim().trim_matches('*').trim().to_ascii_lowercase();
        l == "credits" || l.ends_with(" credits") && l.split_whitespace().count() <= 3
    };
    let Some(start) = lines.iter().rposition(|l| heading(l)) else { return Vec::new() };
    let mut blocks = Vec::new();
    let mut group: Vec<String> = Vec::new();
    let flush = |group: &mut Vec<String>, blocks: &mut Vec<Block>| {
        if group.is_empty() {
            return;
        }
        if group.iter().all(|l| l.contains(':')) {
            for line in group.iter() {
                let (role, names) = line.split_once(':').unwrap_or_default();
                let names: Vec<String> = names.split(',').flat_map(|n| n.split(" and ")).map(|n| n.trim().trim_end_matches('.').to_string()).filter(|n| !n.is_empty()).collect();
                blocks.push(Block::new(role.trim(), names));
            }
        } else {
            let mut names: Vec<String> = Vec::new();
            for name in &group[1..] {
                // ("and" on a line of its own goes with the name after it.)
                match names.last_mut() {
                    Some(last) if last == "and" => *last = format!("and {name}"),
                    _ => names.push(name.clone()),
                }
            }
            blocks.push(Block::new(group[0].clone(), names));
        }
        group.clear();
    };
    for line in &lines[start + 1..] {
        let line = line.trim();
        if line.to_ascii_lowercase().starts_with("this program is protected") {
            break;
        }
        if line.is_empty() {
            flush(&mut group, &mut blocks);
        } else {
            group.push(line.to_string());
        }
    }
    flush(&mut group, &mut blocks);
    blocks
}

/// The readmes are Windows Latin-1 text.
fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).collect()
}

/// A file in `dir` by its name in any case.
fn read_insensitive(dir: &Path, name: &str) -> Option<String> {
    let entry = std::fs::read_dir(dir).ok()?.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name))?;
    std::fs::read(entry.path()).ok().map(|b| latin1(&b))
}

/// What the original's makers are named by, in the order they are told: TA's own credits screen, then the
/// expansions' and the editor's teams. (TA Reborn's own are the film's: `credits_show::cards::reborn`.)
pub fn sections(vfs: &Vfs) -> Vec<Section> {
    original(vfs, crate::install_root())
}

/// TA Reborn's closing words, which the film's last page shows: whose the song and the game are.
pub fn small_print() -> Vec<String> {
    vec![
        format!("\u{201c}{SONG}\u{201d} {}", tf("© {band} · with permission", &[("band", &HADAL_STATIC)])),
        t("Total Annihilation is © its respective owners. TA Reborn is an unofficial fan project, not affiliated with or endorsed by them.").into(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readme_credits_read_both_ways() {
        let cc = "Contents\r\n\u{95}\tCredits\r\n\r\nblah\r\n**Credits**\r\n\r\nProject Leader\r\nChris\r\n\r\nSpecial Thanks\r\nShelley\r\nand\r\nKrogoth\r\n\r\n\r\nThis program is protected by law.\r\n";
        let blocks = readme_credits(cc);
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0], Block::new("Project Leader", vec!["Chris".into()]));
        assert_eq!(blocks[1].names, vec!["Shelley".to_string(), "and Krogoth".to_string()]);
        let tae = "TAE CREDITS\r\n\r\nProgramming: Jason, Rick, Jon\r\n\r\nAlso thanks to: Chris, Rick Smith and Steve.\r\n";
        let blocks = readme_credits(tae);
        assert_eq!(blocks[0], Block::new("Programming", vec!["Jason".into(), "Rick".into(), "Jon".into()]));
        assert_eq!(blocks[1].names, vec!["Chris".to_string(), "Rick Smith".to_string(), "Steve".to_string()]);
    }

    #[test]
    fn the_install_has_its_credits() {
        let Ok(install) = ta_vfs::install::discover(None) else {
            eprintln!("TA install not found; skipping");
            return;
        };
        let mut vfs = Vfs::new();
        vfs.mount_game_dir(&install.root, "base").unwrap();
        let sections = original(&vfs, Some(&install.root));
        for s in &sections {
            println!("{} ({}): {} roles", s.title, s.source, s.blocks.len());
        }
        assert!(sections.iter().any(|s| s.title == "TOTAL ANNIHILATION" && s.source.contains("1997")));
        assert_eq!(last_word(&vfs).map(|w| w.to_lowercase()).as_deref(), Some("have a nice day"));
        assert!(sections.iter().any(|s| s.blocks.iter().any(|b| b.role == "Musical Composition")), "the Core Contingency's credits");
    }
}
