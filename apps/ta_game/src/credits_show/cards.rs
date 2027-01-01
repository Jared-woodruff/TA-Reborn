//! The roll of the credits dealt out to the film's shots: as many cards as there are shots, every
//! section opening with its title, the longest lists shared out, whoever led a team alone on a
//! card as far as there are shots to spare ([`deal`]); TA Reborn's own, written for its shots one
//! by one ([`reborn`]); and a card set out as the lines of a sign ([`arrangements`]).

use ta_ui::credits as own;
use ta_ui::i18n::{t, tf, upper_name};

use crate::credits::{Block, Section};
use crate::steel_letters::{Arrangement, Line, Paint};

/// What a card shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardKind {
    /// A section's title, and where it comes from.
    Title,
    /// Roles and the names in them.
    Names,
    /// A few lines of words.
    Prose,
}

/// A role and its names (a role may be empty: lines on their own).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Group {
    pub role: String,
    pub lines: Vec<String>,
    /// A small line under them: whose they are.
    pub after: String,
}

/// What one shot shows of the roll.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub kind: CardKind,
    pub groups: Vec<Group>,
    /// A title's second line.
    pub source: Option<String>,
}

/// A line longer than this many characters is words, not a name; words are broken into lines this
/// long.
const LONG: usize = 34;
const WRAP: usize = 30;
/// How large what they did, words and a title's second line are set, beside a name.
const ROLE: f32 = 0.46;
const WORDS: f32 = 0.72;
const SOURCE: f32 = 0.27;
const SOURCE_LONG: f32 = 0.37;
/// What a role costs beside a name (it is set smaller), and room between two roles.
const ROLE_COST: f32 = 0.7;
const GAP: f32 = 0.6;

pub fn wrap(text: &str, width: usize) -> Vec<String> {
    // (Written without spaces, as Chinese and Japanese are: broken by the letter, which is twice as wide.)
    if text.chars().filter(|c| !c.is_ascii()).count() * 2 > text.chars().count() && text.split_whitespace().any(|w| w.chars().count() > width) {
        let letters: Vec<char> = text.chars().collect();
        let mut lines: Vec<String> = Vec::new();
        for c in letters {
            match lines.last_mut() {
                // (Nor does a line begin with what closes one.)
                Some(line) if line.chars().count() < width / 2 || "、。，；：！？）」』”".contains(c) => line.push(c),
                _ => lines.push(c.to_string()),
            }
        }
        return lines.into_iter().map(|l| l.trim().to_string()).collect();
    }
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

/// Words in lines about as long as each other: as few as hold them, and no wider than they need be.
fn balanced(text: &str, width: usize) -> Vec<String> {
    let count = wrap(text, width).len();
    (width / 2..=width).map(|w| wrap(text, w)).find(|l| l.len() == count).unwrap_or_else(|| wrap(text, width))
}

/// A section's title in lines: at its colon, else (when long) at the space nearest its middle.
fn title_lines(title: &str) -> Vec<String> {
    if let Some((a, b)) = title.split_once(':') {
        return vec![a.trim().to_string(), b.trim().to_string()];
    }
    if title.chars().count() > 12 {
        let middle = title.len() / 2;
        if let Some(at) = title.match_indices(' ').map(|(i, _)| i).min_by_key(|&i| i.abs_diff(middle)) {
            return vec![title[..at].to_string(), title[at + 1..].to_string()];
        }
    }
    vec![title.to_string()]
}

/// A role as it goes on a card.
fn group(b: &Block) -> (Group, bool) {
    if b.names.iter().any(|l| l.chars().count() > LONG) {
        return (Group { role: b.role.clone(), lines: b.names.iter().flat_map(|l| balanced(l, WRAP)).collect(), after: String::new() }, true);
    }
    (Group { role: b.role.clone(), lines: b.names.clone(), after: String::new() }, false)
}

/// How much of a card a role with that many names takes.
fn cost(role: &str, names: usize, words: bool) -> f32 {
    let role = if role.is_empty() { 0.0 } else { ROLE_COST };
    role + names as f32 * if words { WORDS } else { 1.0 }
}

/// What a card holds: its groups, whether they are words.
type Hand = Vec<(Group, bool)>;

fn weight(hand: &Hand) -> f32 {
    hand.iter().enumerate().map(|(i, (g, words))| if i > 0 { GAP } else { 0.0 } + cost(&g.role, g.lines.len(), *words)).sum()
}

/// The groups on as few cards as hold them with at most `most` on each, in their order; a list too
/// long for one goes on on the next.
fn pack(groups: &[(Group, bool)], most: f32) -> Vec<Hand> {
    let mut hands: Vec<Hand> = Vec::new();
    for (g, words) in groups {
        let room = ((most - cost(&g.role, 0, *words)) / if *words { WORDS } else { 1.0 }).floor().max(1.0) as usize;
        // (Words are never shared out; a list in parts as long as each other.)
        let parts = if *words { 1 } else { g.lines.len().div_ceil(room).max(1) };
        let each = g.lines.len().div_ceil(parts).max(1);
        for lines in g.lines.chunks(each) {
            let part = Group { lines: lines.to_vec(), ..g.clone() };
            match hands.last_mut() {
                Some(hand) if !*words && !hand.iter().any(|(_, w)| *w) && weight(hand) + GAP + cost(&part.role, part.lines.len(), *words) <= most => hand.push((part, *words)),
                _ => hands.push(vec![(part, *words)]),
            }
        }
    }
    hands
}

/// A section's roles on exactly `count` cards, or on as many as there can be.
fn share(blocks: &[Block], count: usize) -> Vec<Hand> {
    let groups: Vec<(Group, bool)> = blocks.iter().filter(|b| !b.names.is_empty()).map(group).collect();
    if groups.is_empty() || count == 0 { return Vec::new(); }
    // The least a card must hold for them all to go on so many.
    let mut most = 1.7;
    let mut hands = pack(&groups, most);
    while hands.len() > count && most < 200.0 {
        most += 0.1;
        hands = pack(&groups, most);
    }
    // (Words keep to cards of their own: too few cards for that, and they are put together.)
    while hands.len() > count {
        let k = (1..hands.len()).min_by(|a, b| (weight(&hands[*a - 1]) + weight(&hands[*a])).total_cmp(&(weight(&hands[*b - 1]) + weight(&hands[*b])))).unwrap_or(1);
        let next = hands.remove(k);
        hands[k - 1].extend(next);
    }
    // Shots to spare: the fullest cards are shared out, those who led (the first) before others.
    while hands.len() < count {
        let part = |h: &Hand| h.len() > 1 || h.iter().any(|(g, words)| !*words && g.lines.len() > 1);
        let worth = |k: usize| weight(&hands[k]) + if k < 5 { 2.5 - 0.5 * k as f32 } else { 0.0 };
        let Some(k) = (0..hands.len()).filter(|k| part(&hands[*k])).max_by(|a, b| worth(*a).total_cmp(&worth(*b))) else { break };
        let hand = hands.remove(k);
        let (first, second) = if hand.len() > 1 {
            // (Where its halves are nearest to each other.)
            let at = (1..hand.len()).min_by(|a, b| {
                let off = |at: usize| (weight(&hand[..at].to_vec()) - weight(&hand[at..].to_vec())).abs();
                off(*a).total_cmp(&off(*b))
            }).unwrap_or(1);
            (hand[..at].to_vec(), hand[at..].to_vec())
        } else {
            let (g, words) = &hand[0];
            let (a, b) = g.lines.split_at(g.lines.len().div_ceil(2));
            let with = |lines: &[String]| vec![(Group { lines: lines.to_vec(), ..g.clone() }, *words)];
            (with(a), with(b))
        };
        hands.insert(k, second);
        hands.insert(k, first);
    }
    hands
}

/// The roll on `shots` cards at most, in its order: each section's title, then its roles, more of the cards going to
/// the section with more to say.
pub fn deal(sections: &[Section], shots: usize) -> Vec<Card> {
    let sections: Vec<&Section> = sections.iter().filter(|s| !s.blocks.is_empty() || !s.title.is_empty()).collect();
    if sections.is_empty() || shots == 0 { return Vec::new(); }
    // (Too few for a card of names after every title: the first title alone.)
    let titled = |k: usize| k == 0 || shots >= sections.len() * 2;
    let titles = (0..sections.len()).filter(|k| titled(*k)).count();
    let says: Vec<f32> = sections.iter().map(|s| s.blocks.iter().map(|b| { let (g, words) = group(b); cost(&g.role, g.lines.len(), words) + GAP }).sum::<f32>()).collect();
    let all: f32 = says.iter().sum::<f32>().max(1e-3);
    let left = shots.saturating_sub(titles);
    let mut counts: Vec<usize> = says.iter().map(|w| if *w > 0.0 { ((left as f32 * w / all).floor() as usize).max(1) } else { 0 }).collect();
    // What rounding left over, to whose cards are the fullest; what it took too many, from whose are the emptiest.
    while counts.iter().sum::<usize>() < left {
        let Some(k) = (0..counts.len()).filter(|k| says[*k] > 0.0).max_by(|a, b| (says[*a] / counts[*a] as f32).total_cmp(&(says[*b] / counts[*b] as f32))) else { break };
        counts[k] += 1;
    }
    while counts.iter().sum::<usize>() > left {
        let Some(k) = (0..counts.len()).filter(|k| counts[*k] > 0).min_by(|a, b| (says[*a] / counts[*a] as f32).total_cmp(&(says[*b] / counts[*b] as f32))) else { break };
        counts[k] -= 1;
    }
    let mut cards = Vec::new();
    for (k, s) in sections.iter().enumerate() {
        if titled(k) {
            cards.push(Card { kind: CardKind::Title, groups: vec![Group { lines: title_lines(&s.title), ..Default::default() }], source: Some(s.source.clone()).filter(|s| !s.is_empty()) });
        }
        for hand in share(&s.blocks, counts[k]) {
            let words = hand.iter().all(|(_, w)| *w);
            cards.push(Card { kind: if words { CardKind::Prose } else { CardKind::Names }, groups: hand.into_iter().map(|(g, _)| g).collect(), source: None });
        }
    }
    cards
}

/// TA Reborn's own cards, one for each shot after the song's long note (three in the quiet of the first
/// light, nine at noon): short enough to be read on a sign in the three seconds it stands, the shortest where a Krogoth
/// walks through it.
pub fn reborn() -> Vec<Card> {
    let group = |role: &str, lines: Vec<String>, after: String| Group { role: role.into(), lines, after };
    let names = |lines: &[&str]| lines.iter().map(|l| l.to_string()).collect::<Vec<String>>();
    // (Words, in lines of about a name's length.)
    let words = |text: &str| balanced(text, 21);
    let card = |groups: Vec<Group>| Card { kind: CardKind::Names, groups, source: None };
    let one = |role: &str, lines: Vec<String>| card(vec![group(role, lines, String::new())]);
    // Everyone of a role: a model at work on it after the other, the newest first, and who makes them.
    let shift = |role: &'static str| {
        let who: Vec<&own::Shift> = own::SHIFTS.iter().filter(|s| s.role == role).collect();
        let maker = who.first().map_or("", |s| s.maker);
        group(t(role), who.iter().map(|s| s.name.to_string()).collect(), tf("by {maker}", &[("maker", &maker)]))
    };
    let team = |role: &str| own::TEAM.iter().filter(|c| c.role == role).map(|c| c.name.to_string()).collect::<Vec<String>>();
    vec![
        Card { kind: CardKind::Title, groups: vec![group("", names(&["TA REBORN"]), String::new())], source: Some(t("An unofficial reimplementation of Total Annihilation").into()) },
        one(t("PROJECT LEAD"), team("PROJECT LEAD")),
        card(vec![shift("DEVELOPMENT"), shift("QUALITY ASSURANCE")]),
        one(t("MUSIC"), vec![own::BAND.into(), format!("\u{201c}{}\u{201d}", own::SONG)]),
        one(t("CONTRIBUTORS"), names(&own::CONTRIBUTORS)),
        one(t("VOICE"), team("VOICE")),
        // (The libraries by what they do: the language, graphics and the interface, sound, speed and data.)
        one(t("BUILT WITH"), names(&["Rust", "wgpu · winit · egui", "symphonia · cpal", "glam · rayon · serde"])),
        one(t("ORIGINAL ART"), words(t("Made in Blender"))),
        card(vec![
            group(t("DEVELOPMENT TOOLS"), names(&["Claude Code · Codex", "Python · RenderDoc"]), String::new()),
            group(t("TYPEFACE"), names(&["Sofia Sans"]), tf("by {maker}", &[("maker", &"Lettersoup")])),
            group(t("MAP DATA"), names(&["Natural Earth"]), String::new()),
        ]),
        card(vec![
            group(t("TRANSLATIONS"), words(&tf("{count} languages", &[("count", &ta_data::lang::LANGUAGES.len())])), String::new()),
            group(t("TESTING"), words(t("Everyone who played and wrote back")), String::new()),
        ]),
        one(t("THANKS"), vec![t("Map makers").into(), t("Unit makers").into(), t("Modders").into(), t("Everyone who plays").into()]),
        one(t("ALIVE SINCE 1997"), words(t("The Total Annihilation community"))),
    ]
}

/// What the armies say at the end, in Total Annihilation's own last words ([`crate::credits`]), where they cannot.
pub fn last_word() -> Card {
    Card { kind: CardKind::Title, groups: vec![Group { lines: vec!["HAVE A".into(), "NICE DAY".into()], ..Default::default() }], source: None }
}

/// Every way a card may be set out on a sign; the sign takes the one that makes its letters the largest.
pub fn arrangements(card: &Card) -> Vec<Arrangement> {
    let role = |words: &str, gap: f32| Line { words: upper_name(words), size: ROLE, paint: Paint::Lichen, gap, cut: false };
    let line = |words: &str, size: f32, cut: bool| Line { words: upper_name(words), size, paint: Paint::Cream, gap: 0.0, cut };
    let after = |g: &Group| (!g.after.is_empty()).then(|| Line { words: upper_name(&g.after), size: SOURCE, paint: Paint::Lichen, gap: 0.04, cut: false });
    match card.kind {
        CardKind::Title => {
            let mut lines: Vec<Line> = card.groups.iter().flat_map(|g| g.lines.iter().map(|l| line(l, 1.0, true))).collect();
            for l in lines.iter_mut().skip(1) { l.gap = 0.05; }
            if let Some(source) = &card.source {
                // (A long one on more lines than one, and larger: it is no wider than the title then.)
                let rows = balanced(&upper_name(source), 31);
                let size = if rows.len() > 1 { SOURCE_LONG } else { SOURCE };
                for (k, words) in rows.into_iter().enumerate() {
                    lines.push(Line { words, size, paint: Paint::Lichen, gap: if k == 0 { 0.16 } else { 0.03 }, cut: false });
                }
            }
            vec![Arrangement { head: Vec::new(), columns: vec![lines] }]
        }
        CardKind::Prose => {
            let mut lines = Vec::new();
            for g in &card.groups {
                if !g.role.is_empty() { lines.push(role(&g.role, if lines.is_empty() { 0.0 } else { GAP })); }
                lines.extend(g.lines.iter().map(|l| line(l, WORDS, false)));
            }
            vec![Arrangement { head: Vec::new(), columns: vec![lines] }]
        }
        CardKind::Names => {
            let alone = card.groups.len() == 1 && card.groups[0].lines.len() == 1;
            let column = |groups: &[Group]| {
                let mut lines = Vec::new();
                for g in groups {
                    if !g.role.is_empty() { lines.push(role(&g.role, if lines.is_empty() { 0.0 } else { GAP })); }
                    lines.extend(g.lines.iter().map(|l| line(l, 1.0, alone)));
                    lines.extend(after(g));
                }
                lines
            };
            let mut ways = vec![Arrangement { head: Vec::new(), columns: vec![column(&card.groups)] }];
            if let [g] = &card.groups[..] {
                // One list in two columns or three under what they did.
                for n in 2..=3usize.min(g.lines.len()) {
                    let each = g.lines.len().div_ceil(n);
                    let head = if g.role.is_empty() { Vec::new() } else { vec![role(&g.role, 0.0)] };
                    ways.push(Arrangement { head, columns: g.lines.chunks(each).map(|names| names.iter().map(|l| line(l, 1.0, false)).collect()).collect() });
                }
            } else {
                // Several beside each other, each way of parting them in their order.
                for n in 2..=3usize.min(card.groups.len()) {
                    let whole = weight(&card.groups.iter().map(|g| (g.clone(), false)).collect());
                    let mut columns: Vec<Vec<Group>> = vec![Vec::new()];
                    let mut held = 0.0;
                    for (k, g) in card.groups.iter().enumerate() {
                        let own = cost(&g.role, g.lines.len(), false);
                        let left = card.groups.len() - k;
                        let full = held + own / 2.0 > whole / n as f32 * columns.len() as f32;
                        if !columns[columns.len() - 1].is_empty() && columns.len() < n && (full || left == n - columns.len()) { columns.push(Vec::new()); }
                        held += own + GAP;
                        let last = columns.len() - 1;
                        columns[last].push(g.clone());
                    }
                    ways.push(Arrangement { head: Vec::new(), columns: columns.iter().map(|c| column(c)).collect() });
                }
            }
            ways
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(role: &str, names: usize) -> Block {
        Block::new(role, (0..names).map(|k| format!("{role} NAME {k}")).collect())
    }

    fn roll() -> Vec<Section> {
        vec![
            Section { title: "TOTAL ANNIHILATION: THE CORE CONTINGENCY".into(), source: "its team".into(), blocks: [1, 1, 1, 4, 6, 3, 24, 19, 2, 5].iter().enumerate().map(|(k, n)| block(&format!("ROLE {k}"), *n)).collect() },
            Section { title: "THE EDITOR".into(), source: "its team".into(), blocks: vec![block("CODE", 3), block("THANKS", 6)] },
        ]
    }

    /// Every name on a card, once, in its order, on exactly as many cards as there are shots (or as names can fill).
    #[test]
    fn every_name_is_dealt_once_to_just_so_many_shots() {
        let sections = roll();
        let names: Vec<String> = sections.iter().flat_map(|s| s.blocks.iter().flat_map(|b| b.names.clone())).collect();
        for shots in [4, 7, 12, 20, 32, 50] {
            let cards = deal(&sections, shots);
            assert_eq!(cards.len(), shots, "{shots} shots");
            let dealt: Vec<String> = cards.iter().filter(|c| c.kind != CardKind::Title).flat_map(|c| c.groups.iter().flat_map(|g| g.lines.clone())).collect();
            assert_eq!(dealt, names, "{shots} shots");
            assert_eq!(cards.iter().filter(|c| c.kind == CardKind::Title).count(), 2);
            // (Every part of a list says what they did.)
            assert!(cards.iter().filter(|c| c.kind == CardKind::Names).all(|c| c.groups.iter().all(|g| !g.role.is_empty() && !g.lines.is_empty())));
        }
        // More shots than there are names: a card a name, and no more.
        assert_eq!(deal(&sections, 200).len(), names.len() + 2);
        assert!(deal(&[], 5).is_empty() && deal(&sections, 0).is_empty());
        // With shots to spare whoever leads stands alone, and no card is far fuller than the others.
        let cards = deal(&sections, 32);
        assert!(cards[1].groups.len() == 1 && cards[1].groups[0].lines.len() == 1, "{:?}", cards[1]);
        let most = cards.iter().map(|c| c.groups.iter().map(|g| g.lines.len()).sum::<usize>()).max().unwrap();
        assert!(most <= 5, "{most} names on a card");
    }

    /// Words keep to a card of their own, in lines about as long as each other, and are never shared out.
    #[test]
    fn words_keep_together() {
        let long = "The Total Annihilation community, whose decades of file-format research made this possible";
        let s = Section { title: "TA REBORN".into(), source: "".into(), blocks: vec![block("LEAD", 1), Block::new("THANKS", vec![long.into()]), block("TOOLS", 2)] };
        let cards = deal(&[s], 9);
        let words: Vec<&Card> = cards.iter().filter(|c| c.kind == CardKind::Prose).collect();
        assert_eq!(words.len(), 1);
        assert_eq!(words[0].groups[0].lines.join(" "), long);
        let wide: Vec<usize> = words[0].groups[0].lines.iter().map(|l| l.chars().count()).collect();
        assert!(wide.iter().all(|w| (12..=WRAP).contains(w)), "{wide:?}");
        assert_eq!(cards[0].source, None);
        // (Without spaces between its words, broken by the letter.)
        let chinese = "感谢每一位从一九九七年起就让这款游戏保持活力的地图作者、单位作者、模组作者和玩家们，谢谢你们。";
        let lines = wrap(chinese, WRAP);
        assert!(lines.len() >= 3 && lines.iter().all(|l| l.chars().count() <= WRAP / 2 + 1) && lines.concat() == chinese);
    }

    #[test]
    fn a_card_may_be_set_out_in_several_ways() {
        let names = |n: usize| Group { role: "ROLE".into(), lines: (0..n).map(|k| format!("NAME {k}")).collect(), after: String::new() };
        let count = |w: &Arrangement| w.head.iter().chain(w.columns.iter().flatten()).filter(|l| l.paint == Paint::Cream).count();
        let one = arrangements(&Card { kind: CardKind::Names, groups: vec![names(7)], source: None });
        assert_eq!(one.iter().map(|w| w.columns.len()).collect::<Vec<_>>(), [1, 2, 3]);
        assert!(one.iter().all(|w| count(w) == 7));
        let several = arrangements(&Card { kind: CardKind::Names, groups: vec![names(1), names(3), names(2)], source: None });
        assert_eq!(several.iter().map(|w| w.columns.len()).collect::<Vec<_>>(), [1, 2, 3]);
        assert!(several.iter().all(|w| count(w) == 6));
        let title = arrangements(&Card { kind: CardKind::Title, groups: vec![Group { lines: title_lines("TOTAL ANNIHILATION: BATTLE TACTICS"), ..Default::default() }], source: Some("from its readme".into()) });
        assert_eq!(title[0].columns[0].len(), 3);
        assert_eq!(title_lines("TOTAL ANNIHILATION"), ["TOTAL", "ANNIHILATION"]);
    }
}
