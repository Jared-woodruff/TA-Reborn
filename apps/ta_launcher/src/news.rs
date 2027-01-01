//! What is new: the changelog that ships with the game (`docs/CHANGELOG.md` in the package's
//! resources, or the repository's own in a build folder), its newest release's heading and the
//! paragraph that sums it up (the launcher shows it once after an update), and a release's
//! whole section taken apart ([`notes`]) for the dialog that shows it (`app/whats_new.rs`).

use std::path::{Path, PathBuf};

/// A release, as the changelog has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    /// "2.1.0".
    pub version: String,
    /// "2026-10-20".
    pub date: String,
    /// The paragraph under its heading (its lines joined).
    pub summary: String,
}

/// Where the changelog is: macOS bundle Resources, `docs` beside the programs, beside
/// them in older portable packages, or at the repository root above a Cargo build folder.
pub fn changelog(app_dir: &Path) -> Option<PathBuf> {
    ta_vfs::bundle_resource_dir(app_dir).map(|dir| dir.join("docs/CHANGELOG.md")).into_iter()
        .chain([app_dir.join("docs/CHANGELOG.md"), app_dir.join("CHANGELOG.md")])
        .chain(app_dir.ancestors().skip(1).take(3).map(|dir| dir.join("CHANGELOG.md")))
        .find(|path| path.is_file())
}

/// Separate the release date without splitting a prerelease version such as 2.1.0-rc.1.
fn release_heading(heading: &str) -> (&str, &str) {
    let (version, date) = heading.split_once(" — ").or_else(|| heading.split_once(" - ")).unwrap_or((heading, ""));
    (version.trim(), date.trim())
}

/// The newest release in a changelog (the "Unreleased" section skipped).
pub fn newest(text: &str) -> Option<Release> {
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let Some(heading) = line.strip_prefix("## ") else { continue };
        let (version, date) = release_heading(heading);
        if !version.starts_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        // The first paragraph after the heading.
        let mut summary = String::new();
        for line in lines.by_ref() {
            let line = line.trim();
            if line.is_empty() {
                if summary.is_empty() {
                    continue;
                }
                break;
            }
            if line.starts_with('#') || line.starts_with("- ") {
                break;
            }
            if !summary.is_empty() {
                summary.push(' ');
            }
            summary.push_str(line);
        }
        // (Its words as they read: a bold title, code or a link in it not shown as marks.)
        return Some(Release { version: version.to_string(), date: date.to_string(), summary: plain(&summary) });
    }
    None
}

/// Every release a changelog has, its version and its date, the newest first ("Unreleased" is none).
pub fn releases(text: &str) -> Vec<(String, String)> {
    text.lines().filter_map(|line| line.strip_prefix("## ")).map(release_heading)
        .filter(|(version, _)| version.starts_with(|c: char| c.is_ascii_digit())).map(|(version, date)| (version.to_string(), date.to_string())).collect()
}

/// A release's whole section (the lines under its heading, to the next release's).
pub fn section(text: &str, version: &str) -> Option<String> {
    let mut lines = text.lines();
    lines.by_ref().find(|l| l.strip_prefix("## ").is_some_and(|h| release_heading(h).0 == version))?;
    let body: Vec<&str> = lines.take_while(|l| !l.starts_with("## ")).collect();
    Some(body.join("\n").trim().to_string())
}

/// A summary in a few sentences at most (a long one cut at a sentence's end).
pub fn brief(summary: &str, sentences: usize) -> String {
    let mut out = String::new();
    for (k, sentence) in summary.split_inclusive(". ").enumerate() {
        if k == sentences {
            break;
        }
        out.push_str(sentence);
    }
    out.trim().to_string()
}

/// A summary cut to what `fits` (the lines there is room for): its first sentences, as many whole
/// as do; where the first alone runs on, as many of its clauses as do, unless they leave much of
/// the room empty, else of its words. An "…" where a sentence is cut short, and never mid-word.
pub fn cut(summary: &str, fits: impl Fn(&str) -> bool) -> String {
    let summary = summary.trim();
    // Where each sentence ends (Chinese and Japanese stops have no space after them), and each
    // word: the last of a clause among them, outside brackets.
    let (mut sentences, mut words) = (Vec::new(), Vec::new());
    let (mut brackets, mut before) = (0i32, ' ');
    for (at, c) in summary.char_indices() {
        if c.is_whitespace() && !before.is_whitespace() {
            let clause = brackets == 0 && (matches!(before, ',' | ';' | ':') || summary[at..].trim_start().starts_with(['—', '–']));
            words.push((at, clause));
            if matches!(before, '.' | '!' | '?') { sentences.push(at); }
        }
        match c {
            '(' => brackets += 1,
            ')' => brackets -= 1,
            '。' | '！' | '？' => sentences.push(at + c.len_utf8()),
            _ => {}
        }
        before = c;
    }
    sentences.push(summary.len());
    let whole = sentences.partition_point(|&end| fits(&summary[..end]));
    if whole > 0 {
        return summary[..sentences[whole - 1]].to_string();
    }
    let short = |end: usize| format!("{}…", summary[..end].trim_end_matches(|c: char| c.is_whitespace() || ",;:.—–(".contains(c)));
    let fitting = &words[..words.partition_point(|&(end, _)| fits(&short(end)))];
    let Some(&(last, _)) = fitting.last() else { return short(words.first().map_or(summary.len(), |&(end, _)| end)) };
    let clause = fitting.iter().rev().find(|(_, clause)| *clause).map(|&(end, _)| end).filter(|end| end * 5 >= last * 3);
    short(clause.unwrap_or(last))
}

/// A release's notes taken apart: what stands before their first heading, and a part for each heading.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notes {
    /// The paragraphs they begin with, as their words read.
    pub summary: Vec<String>,
    pub parts: Vec<Part>,
}

/// What stands under one of their headings.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// "Added".
    pub heading: String,
    pub blocks: Vec<Block>,
}

/// A piece of them as it is set, its words without markdown's marks.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// A line in bold, or a list's item all in bold: what follows is under it.
    Heading(String),
    /// A list's item, so deep in (0: not inside another).
    Entry(usize, String),
    Words(String),
}

impl Part {
    /// How many things it tells of: its entries, not those inside others.
    pub fn count(&self) -> usize { self.blocks.iter().filter(|block| matches!(block, Block::Entry(0, _))).count() }
}

/// Changelog text (or a release's notes) taken apart: `##` and `###` headings, lines in bold (and list items all in bold),
/// `- ` lists (nested ones too, an item's lines run on), paragraphs.
pub fn notes(text: &str) -> Notes {
    let mut notes = Notes::default();
    let mut lines: Vec<String> = Vec::new();
    // (Where a list item stands: not one, or one so deep in.)
    let mut bullet: Option<usize> = None;
    fn flush(notes: &mut Notes, lines: &mut Vec<String>, bullet: Option<usize>) {
        if lines.is_empty() { return; }
        let words = plain(&std::mem::take(lines).join(" "));
        if words.trim().is_empty() { return; }
        match (notes.parts.last_mut(), bullet) {
            (Some(part), Some(depth)) => part.blocks.push(Block::Entry(depth, words)),
            (Some(part), None) => part.blocks.push(Block::Words(words)),
            (None, _) => notes.summary.push(words),
        }
    }
    let heading = |notes: &mut Notes, words: &str| {
        let words = plain(words).trim_end_matches(':').to_string();
        match notes.parts.last_mut() { Some(part) => part.blocks.push(Block::Heading(words)), None => notes.summary.push(words) }
    };
    let bold = |s: &str| s.len() > 4 && s.starts_with("**") && s.ends_with("**") && !s[2..s.len() - 2].contains("**");
    for line in text.lines() {
        let trimmed = line.trim();
        let depth = (line.len() - line.trim_start().len()) / 2;
        if let Some(words) = trimmed.strip_prefix("### ").or_else(|| trimmed.strip_prefix("## ")) {
            flush(&mut notes, &mut lines, bullet);
            bullet = None;
            notes.parts.push(Part { heading: plain(words), blocks: Vec::new() });
        } else if bold(trimmed) {
            flush(&mut notes, &mut lines, bullet);
            bullet = None;
            heading(&mut notes, trimmed);
        } else if let Some(item) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
            flush(&mut notes, &mut lines, bullet);
            if bold(item.trim()) {
                heading(&mut notes, item.trim());
                bullet = None;
            } else {
                bullet = Some(depth);
                lines.push(item.to_string());
            }
        } else if trimmed.is_empty() {
            flush(&mut notes, &mut lines, bullet);
            bullet = None;
        } else {
            // (A list item's lines run on, indented; a paragraph's run on as they are.)
            if bullet.is_some() && !line.starts_with(' ') {
                flush(&mut notes, &mut lines, bullet);
                bullet = None;
            }
            lines.push(trimmed.to_string());
        }
    }
    flush(&mut notes, &mut lines, bullet);
    notes.parts.retain(|part| !part.blocks.is_empty());
    notes
}

/// A paragraph's sentences, each by itself. (A full stop inside brackets ends none.)
pub fn sentences(text: &str) -> Vec<&str> {
    let (mut found, mut from, mut brackets) = (Vec::new(), 0, 0i32);
    for (at, c) in text.char_indices() {
        match c {
            '(' | '[' => brackets += 1,
            ')' | ']' => brackets -= 1,
            '.' | '!' | '?' if brackets <= 0 && text[at + 1..].starts_with(' ') => {
                found.push(text[from..=at].trim());
                from = at + 1;
            }
            _ => {}
        }
    }
    found.push(text[from..].trim());
    found.retain(|sentence| !sentence.is_empty());
    found
}

/// An entry's first words, up to its first colon or full stop, and what it says after them (nothing, where it is all one
/// sentence). Not the colon of a name ("TA: Escalation"), nor one inside brackets.
pub fn lead(entry: &str) -> (&str, &str) {
    const NAMES: [&str; 2] = ["TA", "Supreme Commander"];
    let mut brackets = 0i32;
    for (at, c) in entry.char_indices() {
        match c {
            '(' | '[' => brackets += 1,
            ')' | ']' => brackets -= 1,
            ':' | '.' if brackets <= 0 && entry[at + 1..].starts_with(' ') => {
                let before = &entry[..at];
                let named = c == ':' && NAMES.iter().any(|name| before.strip_suffix(name).is_some_and(|rest| !rest.ends_with(char::is_alphanumeric)));
                if !named { return (before, entry[at + 1..].trim_start()); }
            }
            _ => {}
        }
    }
    (entry.strip_suffix('.').unwrap_or(entry), "")
}

/// Markdown's marks taken out of a line: bold and code marks, a link as its words, a picture
/// as nothing.
pub(crate) fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let picture = open > 0 && rest[..open].ends_with('!');
        let link = rest[open..].find("](").and_then(|mid| rest[open + mid..].find(')').map(|end| (open + mid, open + mid + end)));
        match link {
            Some((mid, end)) if !rest[open + 1..mid].contains('[') => {
                out.push_str(&rest[..if picture { open - 1 } else { open }]);
                if !picture {
                    out.push_str(&rest[open + 1..mid]);
                }
                rest = &rest[end + 1..];
            }
            _ => {
                out.push_str(&rest[..=open]);
                rest = &rest[open + 1..];
            }
        }
    }
    out.push_str(rest);
    out.replace("**", "").replace('`', "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packaged_changelog_resolves_in_bundles_portables_and_target_builds() {
        let root = std::env::temp_dir().join(format!("ta_news_resources_{}", std::process::id()));
        let app = root.join("TA Reborn.app/Contents");
        let bundled = app.join("Resources/docs/CHANGELOG.md");
        std::fs::create_dir_all(bundled.parent().unwrap()).unwrap();
        std::fs::write(&bundled, "bundled release notes").unwrap();
        std::fs::create_dir_all(app.join("MacOS/docs")).unwrap();
        std::fs::write(app.join("MacOS/docs/CHANGELOG.md"), "stale adjacent notes").unwrap();
        assert_eq!(changelog(&app.join("MacOS")), Some(bundled));

        let portable = root.join("portable");
        std::fs::create_dir_all(portable.join("docs")).unwrap();
        std::fs::write(portable.join("docs/CHANGELOG.md"), "portable notes").unwrap();
        assert_eq!(changelog(&portable), Some(portable.join("docs/CHANGELOG.md")));
        std::fs::remove_file(portable.join("docs/CHANGELOG.md")).unwrap();
        std::fs::write(portable.join("CHANGELOG.md"), "legacy portable notes").unwrap();
        assert_eq!(changelog(&portable), Some(portable.join("CHANGELOG.md")));

        let source = root.join("source");
        std::fs::create_dir_all(source.join("target/aarch64-apple-darwin/release")).unwrap();
        std::fs::write(source.join("CHANGELOG.md"), "development notes").unwrap();
        assert_eq!(changelog(&source.join("target/release")), Some(source.join("CHANGELOG.md")));
        assert_eq!(changelog(&source.join("target/aarch64-apple-darwin/release")), Some(source.join("CHANGELOG.md")));
        assert_eq!(changelog(&root.join("missing/one/two/three")), None);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_newest_release_is_read() {
        let text = "# Changelog\n\n## Unreleased\n\n- Something coming.\n\n## 2.1.0 — 2026-10-20\n\nA closer look at\neverything.\n\n### Part\n\n- A fix.\n\n## 2.0.0 — 2026-10-05\n\nOlder.\n";
        assert_eq!(newest(text), Some(Release { version: "2.1.0".into(), date: "2026-10-20".into(), summary: "A closer look at everything.".into() }));
        assert_eq!(newest("## 1.0.0\n- Only a list.\n").map(|r| r.summary), Some(String::new()));
        assert_eq!(newest("# Nothing released\n"), None);
        assert_eq!(section(text, "2.1.0").as_deref(), Some("A closer look at\neverything.\n\n### Part\n\n- A fix."));
        assert_eq!(section(text, "9.9.9"), None);
        assert_eq!(brief("One. Two. Three. Four.", 2), "One. Two.");
        // (A summary reads as words, not marks.)
        let marked = "## 2.2.0 — 2026-12-20\n\n**TA Reborn 2.2.0** brings `ta-tools` and [the kit](https://example.com/kit).\n";
        assert_eq!(newest(marked).map(|r| r.summary).as_deref(), Some("TA Reborn 2.2.0 brings ta-tools and the kit."));
    }

    /// A release's notes taken apart: what they begin with, and under each heading its entries with their lines run on.
    #[test]
    fn notes_are_taken_apart() {
        let notes = notes("**TA Reborn** brings\n`two` things.\n\nAnd a word more.\n\n### Added\n\n- One thing: it runs\n  on.\n  - A part of it.\n- **The world**\n- Another.\n\n### Nothing\n\n### Fixed\n- A fix.\n\nA paragraph.\n");
        assert_eq!(notes.summary, ["TA Reborn brings two things.", "And a word more."]);
        let names: Vec<(&str, usize)> = notes.parts.iter().map(|part| (part.heading.as_str(), part.count())).collect();
        assert_eq!(names, [("Added", 2), ("Fixed", 1)], "an empty part is none");
        assert_eq!(notes.parts[0].blocks, [Block::Entry(0, "One thing: it runs on.".into()), Block::Entry(1, "A part of it.".into()), Block::Heading("The world".into()), Block::Entry(0, "Another.".into())]);
        assert_eq!(notes.parts[1].blocks[1], Block::Words("A paragraph.".into()));
        assert_eq!(super::notes(""), Notes::default());
    }

    #[test]
    fn a_paragraphs_sentences_are_told_apart() {
        assert_eq!(sentences("Version 1.2.0 is out. Games of 1.1.6 (saved. or not) can't be resumed. So?"), ["Version 1.2.0 is out.", "Games of 1.1.6 (saved. or not) can't be resumed.", "So?"]);
        assert_eq!(sentences("One"), ["One"]);
        assert!(sentences(" ").is_empty());
    }

    /// An entry's first words end at its first colon or full stop: none in a name, in brackets or in a number.
    #[test]
    fn an_entrys_first_words_stand_by_themselves() {
        for (entry, first, rest) in [
            ("HOW UNITS MOVE (Settings, GAMEPLAY): in formation, or as in TA.", "HOW UNITS MOVE (Settings, GAMEPLAY)", "in formation, or as in TA."),
            ("Battles with TA: Escalation load in half the time. They took a minute.", "Battles with TA: Escalation load in half the time", "They took a minute."),
            ("Supreme Commander: Forged Alliance's menus: three looks.", "Supreme Commander: Forged Alliance's menus", "three looks."),
            ("Rain (it was dry: a fault) falls again. Everywhere.", "Rain (it was dry: a fault) falls again", "Everywhere."),
            ("Games of 1.1.6 and 1.2.0 can't play together.", "Games of 1.1.6 and 1.2.0 can't play together", ""),
            ("No end", "No end", ""),
        ] {
            assert_eq!(lead(entry), (first, rest));
        }
    }

    /// A summary is cut to its room at a sentence's end, else a clause's, else a word's: whole
    /// sentences as many as fit, "…" only where one is cut short, a clause that leaves most of
    /// the room empty passed over, none ended inside brackets.
    #[test]
    fn a_summary_is_cut_at_a_sentence_a_clause_or_a_word() {
        let cut_to = |summary: &str, letters: usize| cut(summary, |words| words.chars().count() <= letters);
        let summary = "Far more can be given a key of your own, turning and moving the view among them, and buildings can be planned over trees, rocks and wrecks, which the constructor reclaims first. On a Mac, two fingers pan. More follows.";
        assert_eq!(cut_to(summary, 1000), summary, "whole where it fits");
        assert!(cut_to(summary, 210).ends_with("reclaims first. On a Mac, two fingers pan."), "whole sentences: {}", cut_to(summary, 210));
        assert!(cut_to(summary, 200).ends_with("reclaims first."), "{}", cut_to(summary, 200));
        assert_eq!(cut_to(summary, 150), "Far more can be given a key of your own, turning and moving the view among them, and buildings can be planned over trees, rocks and wrecks…");
        assert_eq!(cut_to(summary, 100), "Far more can be given a key of your own, turning and moving the view among them…");
        // (A clause that leaves most of the room empty: as many words as fit.)
        assert_eq!(cut_to("In short, everything that was slow before is now a great deal faster than it was", 50), "In short, everything that was slow before is now…");
        // (Not at the comma inside the brackets.)
        assert_eq!(cut_to("Six new maps (Obsidian Wastes, Highland Rift and four more) come with the game now", 50), "Six new maps (Obsidian Wastes, Highland Rift and…");
        assert_eq!(cut_to("A dash ends a clause too — what comes after it is left out here", 40), "A dash ends a clause too…");
        assert_eq!(cut_to("TA Reborn 已更新。更新日志说明了此版本的新内容。", 20), "TA Reborn 已更新。");
        for letters in 1..summary.chars().count() {
            let short = cut_to(summary, letters);
            let kept = short.trim_end_matches('…');
            assert!(summary.starts_with(kept) && !summary[kept.len()..].starts_with(char::is_alphanumeric), "mid-word at {letters}: {short}");
        }
        assert_eq!(cut_to("", 10), "");
    }

    #[test]
    fn release_notes_match_the_complete_version() {
        let text = "## 2.1.01 — 2026-10-21\nOther patch.\n## 2.1.0-rc.1 - 2026-10-20\nPreview.\n## 2.1.0 — 2026-10-19\nStable.";
        assert_eq!(section(text, "2.1.0").as_deref(), Some("Stable."));
        let preview_version = "2.1.0-rc.1";
        assert_eq!(section(text, preview_version).as_deref(), Some("Preview."));
        assert_eq!(section(text, "2.1"), None);
        let preview = newest("## 2.1.0-rc.1 — 2026-10-20\nPreview.").unwrap();
        assert_eq!((preview.version.as_str(), preview.date.as_str()), ("2.1.0-rc.1", "2026-10-20"));
    }

    #[test]
    fn markdown_marks_are_taken_out() {
        assert_eq!(plain("**Bold** and `code`"), "Bold and code");
        assert_eq!(plain("Under the [GNU GPL](https://www.gnu.org/licenses/gpl-3.0.html), v3"), "Under the GNU GPL, v3");
        assert_eq!(plain("A picture ![emblem](docs/e.png) gone"), "A picture  gone");
        assert_eq!(plain("[not a link] and a ] alone ("), "[not a link] and a ] alone (");
    }

    /// The repository's changelog reads, and its newest release is this version or the one
    /// before it (the version is bumped as a release is cut).
    #[test]
    fn the_changelog_that_ships_reads() {
        let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("CHANGELOG.md")).unwrap();
        let release = newest(&text).expect("a release");
        assert!(!release.summary.is_empty(), "{release:?}");
        assert!(!crate::update::newer(&release.version, env!("CARGO_PKG_VERSION")), "{} is newer than this build", release.version);
        // (Taken apart, nothing of it is lost: a summary, and parts that each have something to say.)
        let notes = notes(&section(&text, &release.version).expect("its section"));
        assert!(!notes.summary.is_empty() && notes.parts.iter().all(|part| part.count() > 0), "{:?}", notes.parts.iter().map(|part| (&part.heading, part.count())).collect::<Vec<_>>());
    }
}
