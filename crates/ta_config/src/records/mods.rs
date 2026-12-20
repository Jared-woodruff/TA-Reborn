//! What the mods of now make of those a record was made with ([`RecordMod`], kept from record
//! version 46): which it needs that are missing, off or another copy, and which are on that it
//! was made without. The game's saved games and replays and the launcher's battles tell a player
//! from this, in their lists and as a record is opened.
//!
//! A record's data hash says whether its battle can be played back as it was; this says why not,
//! where mods are why, and what would put it right.
//!
//! A mod that gives a battle nothing (its digest [`GIVES_NOTHING`]: translations, a menu theme,
//! particle effects) is no mod a record needs, whether it names it or not, nor one more on: it
//! stays on as it is, as map packs do.

use std::collections::BTreeSet;

use super::RecordMod;

/// What became of a mod a record was made with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Need {
    /// On, the same copy: the same files (or, where the files could not be compared, the same
    /// version).
    Same,
    /// On, the same version, but its files differ.
    OtherFiles,
    /// On, another version: this one.
    OtherVersion(String),
    /// Installed but off: its version, and whether its files are the record's (`None`: not known).
    Off { version: String, same: Option<bool> },
    /// Not installed.
    Missing,
}

/// A record's mods against those of now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModCheck {
    /// The record's mods in its load order, each with what became of it.
    pub needed: Vec<(RecordMod, Need)>,
    /// Mods on now that the record was made without, in today's load order (map packs of the
    /// Maps page among them, which change no battle but one on their maps, and mods that give a
    /// battle nothing, named in the record or not: [`ModCheck::others`] leaves them out).
    pub extra: Vec<RecordMod>,
    /// Its mods are on, but in another load order.
    pub reordered: bool,
}

impl ModCheck {
    /// The mods of now are the record's, in its order (copies as they were, where that can be
    /// told; map packs it was made without aside).
    pub fn matches(&self) -> bool {
        self.needed.iter().all(|(_, need)| *need == Need::Same) && self.others().next().is_none() && !self.reordered
    }

    /// The same, where the mods on now that it was made without are known to give a battle nothing
    /// (`gives_nothing`, by id: by their files' names) before their digests are: the launcher works
    /// out none, the game may not have yet. Those are no more mods. (The mods it was made with are
    /// compared as they were: a record made before digests left those mods' files out knows them
    /// by their versions, or by the earlier digest.)
    pub fn knowing_what_gives_nothing(mut self, gives_nothing: impl Fn(&str) -> bool) -> ModCheck {
        for m in self.extra.iter_mut().filter(|m| !m.digest_known() && gives_nothing(&m.id)) {
            m.digest = GIVES_NOTHING;
        }
        self
    }

    /// The same, where the mods on now that it was made without include mods that count only in a
    /// battle that seats one of their computer players (`only_where_seated`, by id:
    /// `ta_vfs::mods::counts_only_where_seated`): a record names such a mod when its battle seated
    /// one, so one it does not name gave its battle nothing. It is no more mod, and it stays on as
    /// the record's mods are put back, as one that gives a battle nothing does.
    pub fn knowing_what_counts_only_where_seated(mut self, only_where_seated: impl Fn(&str) -> bool) -> ModCheck {
        for m in self.extra.iter_mut().filter(|m| only_where_seated(&m.id)) {
            m.digest = GIVES_NOTHING;
        }
        self
    }

    /// The mods on now that it was made without, but map packs ([`is_map_pack`]) and those that
    /// give a battle nothing ([`gives_nothing`]).
    pub fn others(&self) -> impl Iterator<Item = &RecordMod> {
        self.extra.iter().filter(|m| !stays_on(m))
    }

    /// The mods it needs that are not installed.
    pub fn missing(&self) -> impl Iterator<Item = &RecordMod> {
        self.needed.iter().filter(|(_, need)| *need == Need::Missing).map(|(m, _)| m)
    }

    /// Every mod it needs is installed, and some are off, or others on, or the order is
    /// another: turning on its mods, in its order, and only those ([`ModCheck::load_order`])
    /// gives the battle its mods back (copies as installed: another version stays another).
    pub fn switchable(&self) -> bool {
        !self.matches()
            && self.missing().next().is_none()
            && (self.reordered || self.others().next().is_some() || self.needed.iter().any(|(_, need)| matches!(need, Need::Off { .. })))
    }

    /// The load order that gives the battle its mods: the record's, as the settings keep it, and
    /// after them the map packs on now that it was made without ([`is_map_pack`]: they change no
    /// battle but one on their maps, which would have named them) and the mods on that give a
    /// battle nothing ([`gives_nothing`]: the player's translations stay). But of those, one whose
    /// ties the order would break goes off with the others ([`Ties`], from the manifests: `ties`
    /// gives them by id, `None` for a mod it does not know): one that depends on a mod the order
    /// leaves off, or that cannot be on with one of its mods; and so one that depends on it.
    pub fn load_order(&self, ties: impl Fn(&str) -> Option<Ties>) -> Vec<String> {
        let mut order: Vec<String> = self.needed.iter().map(|(m, _)| m.id.clone()).collect();
        let mut kept: Vec<String> = self.extra.iter().filter(|m| stays_on(m)).map(|m| m.id.clone()).collect();
        let known: std::collections::BTreeMap<String, Ties> = order.iter().chain(&kept).filter_map(|id| ties(id).map(|t| (id.clone(), t))).collect();
        // (Whether `id` may be on with the mods `on`: what it depends on there, none it cannot be on
        // with, nor one there that cannot be on with it.)
        let fits = |on: &BTreeSet<&str>, id: &str| {
            let own = known.get(id).is_none_or(|t| t.depends.iter().all(|d| on.contains(d.as_str())) && !t.conflicts.iter().any(|c| c != id && on.contains(c.as_str())));
            own && !on.iter().any(|&other| other != id && known.get(other).is_some_and(|t| t.conflicts.iter().any(|c| c == id)))
        };
        loop {
            let left: Vec<String> = {
                let on: BTreeSet<&str> = order.iter().chain(&kept).map(String::as_str).collect();
                kept.iter().filter(|id| fits(&on, id)).cloned().collect()
            };
            if left.len() == kept.len() {
                break;
            }
            kept = left;
        }
        order.extend(kept);
        order
    }

    /// Of the mods it needs, those on now but not as they were (another version, other files).
    pub fn changed(&self) -> impl Iterator<Item = &(RecordMod, Need)> {
        self.needed.iter().filter(|(_, need)| matches!(need, Need::OtherFiles | Need::OtherVersion(_)))
    }
}

/// Whether a mod is maps the launcher's Maps page imported (`map-pack-<digest>`): maps alone,
/// which change no battle but one on them.
pub fn is_map_pack(id: &str) -> bool {
    id.starts_with("map-pack-")
}

/// What a mod asks of the mods on with it, from its manifest (`ta_vfs::mods::ModManifest`): the
/// mods it depends on, and those it says must not be on with it. A load order that breaks either
/// does not resolve (`ta_vfs::mods::resolve_load_order`): the mod is not mounted, nor the others.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ties {
    pub depends: Vec<String>,
    pub conflicts: Vec<String>,
}

/// The digest ([`RecordMod::digest`]) of a mod that gives a battle nothing: one of whose files the
/// game reads none in a battle (its translations, `lang/`; a menu theme, `menus/`; particle
/// effects, `effects/`; documents and pictures), that renames no folder and replaces nothing of
/// the original game. `ta_vfs::mods::content_digest` gives every such mod this one, the digest of
/// nothing (`ta_vfs::mods::gives_battle_nothing` tells them by their files' names).
pub const GIVES_NOTHING: [u8; 16] = [0x6b, 0x08, 0xf8, 0x78, 0xb7, 0xda, 0x6a, 0xbb, 0x84, 0x24, 0x25, 0x9c, 0x42, 0xf5, 0xc3, 0x96];

/// Whether a mod gives a battle nothing ([`GIVES_NOTHING`]): no record needs it.
pub fn gives_nothing(m: &RecordMod) -> bool {
    m.digest == GIVES_NOTHING
}

/// Whether a mod on now stays on whatever the record's mods: a map pack, or one that gives a
/// battle nothing.
fn stays_on(m: &RecordMod) -> bool {
    is_map_pack(&m.id) || gives_nothing(m)
}

/// Whether two copies of a mod have the same files: `None` when either could not be read.
pub fn same_copy(a: &RecordMod, b: &RecordMod) -> Option<bool> {
    (a.digest_known() && b.digest_known()).then(|| a.digest == b.digest)
}

/// Checks a record's mods (`record`, in its load order) against the mods on now (`on`, in load
/// order) and every mod installed (`installed`: on or off; digests may be unknown).
pub fn check(record: &[RecordMod], on: &[RecordMod], installed: &[RecordMod]) -> ModCheck {
    check_against(record, on, installed, &[])
}

/// [`check`], where `earlier` gives mods on now (by id) their digest by the rule records were made
/// with before (`ta_vfs::mods::content_digests`): a record made then knows the same copy by it.
pub fn check_against(record: &[RecordMod], on: &[RecordMod], installed: &[RecordMod], earlier: &[(String, [u8; 16])]) -> ModCheck {
    // (Of the record's mods, those that gave its battle something: one of translations alone, a
    // menu theme, is none it needs.)
    let record: Vec<&RecordMod> = record.iter().filter(|m| !gives_nothing(m)).collect();
    let needed: Vec<(RecordMod, Need)> = record.iter().map(|&wanted| {
        let need = if let Some(now) = on.iter().find(|m| m.id == wanted.id) {
            let earlier_same = wanted.digest_known() && earlier.iter().any(|(id, digest)| *id == now.id && *digest == wanted.digest);
            match same_copy(wanted, now).map(|same| same || earlier_same) {
                // (The same files under another version's name are the same mod to the battle.)
                Some(true) => Need::Same,
                Some(false) if now.version == wanted.version => Need::OtherFiles,
                None if now.version == wanted.version => Need::Same,
                _ => Need::OtherVersion(now.version.clone()),
            }
        } else if let Some(there) = installed.iter().find(|m| m.id == wanted.id) {
            Need::Off { version: there.version.clone(), same: same_copy(wanted, there) }
        } else {
            Need::Missing
        };
        (wanted.clone(), need)
    }).collect();
    let extra = on.iter().filter(|m| !record.iter().any(|r| r.id == m.id)).cloned().collect();
    // (The order of the mods both have, each way.)
    let theirs: Vec<&str> = record.iter().filter(|r| on.iter().any(|m| m.id == r.id)).map(|r| r.id.as_str()).collect();
    let ours: Vec<&str> = on.iter().filter(|m| record.iter().any(|r| r.id == m.id)).map(|m| m.id.as_str()).collect();
    ModCheck { needed, extra, reordered: theirs != ours }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(id: &str, version: &str, digest: u8) -> RecordMod {
        RecordMod { id: id.into(), name: id.to_uppercase(), version: version.into(), digest: [digest; 16] }
    }

    /// A record made before the mods' digests left out what the game does not read knows the same
    /// copy by its digest of then; another copy is another all the same.
    #[test]
    fn a_record_of_the_earlier_digests_knows_the_same_copy() {
        let record = [m("a", "1", 1)];
        let on = [m("a", "1", 2)];
        assert_eq!(check(&record, &on, &on).needed[0].1, Need::OtherFiles);
        assert!(check_against(&record, &on, &on, &[("a".into(), [1; 16])]).matches());
        assert_eq!(check_against(&record, &on, &on, &[("a".into(), [3; 16])]).needed[0].1, Need::OtherFiles);
        assert_eq!(check_against(&record, &on, &on, &[("b".into(), [1; 16])]).needed[0].1, Need::OtherFiles, "another mod's");
    }

    #[test]
    fn the_same_mods_in_the_same_order_match() {
        let mods = [m("a", "1", 1), m("b", "2", 2)];
        let check = check(&mods, &mods, &mods);
        assert!(check.matches() && !check.switchable());
        assert!(super::check(&[], &[], &[m("a", "1", 1)]).matches(), "made without mods, none on: whatever is installed");
    }

    #[test]
    fn missing_off_and_other_copies_are_told_apart() {
        let record = [m("gone", "1", 1), m("off", "2", 2), m("newer", "3", 3), m("edited", "4", 4), m("unread", "5", 5)];
        let on = [m("newer", "3.1", 9), m("edited", "4", 8), m("unread", "5", 0)];
        let installed = [m("off", "2", 2), on[0].clone(), on[1].clone(), on[2].clone()];
        let check = check(&record, &on, &installed);
        let needs: Vec<&Need> = check.needed.iter().map(|(_, n)| n).collect();
        assert_eq!(needs, [
            &Need::Missing,
            &Need::Off { version: "2".into(), same: Some(true) },
            &Need::OtherVersion("3.1".into()),
            &Need::OtherFiles,
            // (Its files could not be read now: the same version is taken for the same copy.)
            &Need::Same,
        ]);
        assert_eq!(check.missing().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["gone"]);
        assert_eq!(check.changed().count(), 2);
        assert!(!check.matches());
        assert!(!check.switchable(), "a mod it needs is not installed");
    }

    #[test]
    fn the_same_files_under_another_version_are_the_same_mod() {
        let check = check(&[m("a", "1.0", 1)], &[m("a", "1.0-final", 1)], &[]);
        assert!(check.matches());
    }

    #[test]
    fn mods_it_was_made_without_and_another_order_are_told() {
        let record = [m("a", "1", 1), m("b", "1", 2)];
        let installed = [m("a", "1", 1), m("b", "1", 2), m("c", "1", 3)];
        // Made with a and b; b and a are on now, and c.
        let check = check(&record, &[m("b", "1", 2), m("a", "1", 1), m("c", "1", 3)], &installed);
        assert!(check.reordered);
        assert_eq!(check.extra, [m("c", "1", 3)]);
        assert!(check.switchable());
        assert_eq!(check.load_order(|_| None), ["a", "b"]);
        // Made without mods, one on now.
        let none = super::check(&[], &[m("c", "1", 3)], &installed);
        assert!(!none.matches() && none.switchable() && none.load_order(|_| None).is_empty());
        // Maps imported on the launcher's Maps page stay on: they change no other battle.
        let packs = super::check(&record[..1], &[m("map-pack-1f", "", 7), m("a", "1", 1), m("c", "1", 3)], &installed);
        assert_eq!(packs.load_order(|_| None), ["a", "map-pack-1f"]);
        assert!(is_map_pack("map-pack-1f") && !is_map_pack("mappack"));
        let pack_only = super::check(&record[..1], &[m("a", "1", 1), m("map-pack-1f", "", 7)], &installed);
        assert!(pack_only.matches() && !pack_only.switchable(), "a map pack more is no other battle");
    }

    /// A mod that gives a battle nothing (translations, a menu theme: the digest of nothing) is
    /// never needed, whether the record names it or not, nor one more on; it stays on when the
    /// record's mods are put back. One that gave the battle something, or gives it now, counts.
    #[test]
    fn a_mod_that_gives_a_battle_nothing_is_neither_needed_nor_one_more() {
        let nothing = |id: &str| RecordMod { id: id.into(), name: id.to_uppercase(), version: "1".into(), digest: GIVES_NOTHING };
        let (a, words) = (m("a", "1", 1), nothing("words"));
        // Made with it, opened without it: nothing asked, nothing said of it.
        let without = check(&[a.clone(), words.clone()], &[a.clone()], &[a.clone()]);
        assert!(without.matches() && without.needed.len() == 1 && without.missing().next().is_none(), "{without:?}");
        assert!(check(&[words.clone()], &[], &[]).matches(), "made with it alone, nothing on");
        // Made without it, opened with it on (before the others, too): the same battle.
        let with = check(&[a.clone()], &[words.clone(), a.clone()], &[a.clone(), words.clone()]);
        assert!(with.matches() && !with.reordered && with.others().next().is_none(), "{with:?}");
        // Another mod off: it is turned on, and the translations stay on after it.
        let off = check(&[a.clone(), words.clone()], &[words.clone()], &[a.clone(), words.clone()]);
        assert!(off.switchable());
        assert_eq!(off.load_order(|_| None), ["a", "words"]);
        // A mod with a unit file as well as its translations gave the battle something: needed.
        let unit = m("unit", "1", 9);
        let missing = check(&[a.clone(), unit.clone()], &[a.clone()], &[a.clone()]);
        assert_eq!(missing.missing().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["unit"]);
        assert!(!missing.matches());
        // Recorded when it gave nothing, on now with units of its own: one more mod on.
        let grown = check(&[words.clone()], &[m("words", "2", 7)], &[]);
        assert!(!grown.matches() && grown.others().count() == 1);
        // Recorded with units, on now with its translations alone: another copy.
        let shrunk = check(&[m("words", "1", 7)], &[words.clone()], &[]);
        assert_eq!(shrunk.needed[0].1, Need::OtherFiles);
        // Digests not known (the launcher's, the game's before it has worked them out): told by
        // name, those that give nothing are no more mods; those it was made with are compared by
        // version, as before, an earlier digest in the record or not.
        let unknown = |id: &str| m(id, "1", 0);
        let told = |id: &str| id == "words";
        let named = check(&[a.clone()], &[unknown("words"), unknown("a")], &[]).knowing_what_gives_nothing(told);
        assert!(named.matches() && named.load_order(|_| None) == ["a", "words"], "{named:?}");
        assert!(!check(&[a.clone()], &[unknown("a"), unknown("b")], &[]).knowing_what_gives_nothing(told).matches(), "b gives something");
        let earlier = check(&[m("words", "1", 5)], &[unknown("words")], &[]).knowing_what_gives_nothing(told);
        assert!(earlier.matches() && earlier.needed[0].1 == Need::Same, "{earlier:?}");
        assert!(!check(&[m("words", "1", 5)], &[], &[]).knowing_what_gives_nothing(told).matches(), "still needed, as before");
    }

    /// A mod kept on as the record's mods are put back (one that gives a battle nothing, a map
    /// pack) stays on only with what it depends on: one that depends on a mod the record's order
    /// leaves off goes off with the others, else that order would not resolve and nothing would
    /// open. One whose dependency the record has stays on; so does one whose ties are not known.
    #[test]
    fn a_mod_kept_on_goes_off_with_the_mods_it_depends_on() {
        let nothing = |id: &str| RecordMod { id: id.into(), name: id.into(), version: "1".into(), digest: GIVES_NOTHING };
        let gameplay = m("gameplay", "1", 4);
        let ties = |depends: &[&str], conflicts: &[&str]| Some(Ties { depends: depends.iter().map(|d| d.to_string()).collect(), conflicts: conflicts.iter().map(|c| c.to_string()).collect() });
        let on = [gameplay.clone(), nothing("translations")];
        let manifests = |id: &str| match id {
            "translations" => ties(&["gameplay"], &[]),
            "gameplay" => ties(&[], &[]),
            _ => None,
        };
        // Enabled [gameplay, translations], the translations depending on it; a replay made
        // without mods: the translations go off with it.
        let without = check(&[], &on, &on);
        assert!(!without.matches() && without.switchable(), "{without:?}");
        assert!(without.load_order(manifests).is_empty(), "{:?}", without.load_order(manifests));
        assert_eq!(without.load_order(|_| None), ["translations"], "ties not known: kept, as before");
        // Made with the mod they depend on: they stay on.
        let with = check(&[gameplay.clone()], &[gameplay.clone(), nothing("translations"), m("other", "1", 5)], &on);
        assert_eq!(with.load_order(manifests), ["gameplay", "translations"]);
        // One kept on that depends on another kept on that goes: both go; a map pack too.
        let chain = |id: &str| match id {
            "more" => ties(&["translations"], &[]),
            "map-pack-1f" => ties(&["gameplay"], &[]),
            other => manifests(other),
        };
        let all = [gameplay.clone(), nothing("translations"), nothing("more"), m("map-pack-1f", "", 6), nothing("alone")];
        assert_eq!(check(&[], &all, &all).load_order(chain), ["alone"]);
        // One that cannot be on with a mod of the record's goes; so does one a mod of the record's
        // cannot be on with.
        let clash = |id: &str| match id {
            "rival" => ties(&[], &["gameplay"]),
            "gameplay" => ties(&[], &["shunned"]),
            _ => ties(&[], &[]),
        };
        let both = [gameplay.clone(), nothing("rival"), nothing("shunned"), nothing("fine")];
        assert_eq!(check(&[gameplay.clone()], &both, &both).load_order(clash), ["gameplay", "fine"]);
    }

    /// A mod of computer players that counts only where seated, on now, is no more mod to a record
    /// that does not name it (its battle seated none of them), and stays on as the record's mods are
    /// put back; one the record names (its battle seated it) is needed as any other.
    #[test]
    fn a_computer_players_mod_counts_only_where_its_battle_seated_it() {
        let (a, bots) = (m("a", "1", 1), m("bots", "1", 2));
        let only = |id: &str| id == "bots";
        let unseated = check(&[a.clone()], &[a.clone(), bots.clone()], &[a.clone(), bots.clone()]).knowing_what_counts_only_where_seated(only);
        assert!(unseated.matches(), "{unseated:?}");
        let off = check(&[a.clone()], &[bots.clone()], &[a.clone(), bots.clone()]).knowing_what_counts_only_where_seated(only);
        assert_eq!(off.load_order(|_| None), ["a", "bots"], "it stays on");
        let seated = check(&[a.clone(), bots.clone()], &[a.clone()], &[a.clone(), bots.clone()]).knowing_what_counts_only_where_seated(only);
        assert_eq!(seated.needed[1].1, Need::Off { version: "1".into(), same: Some(true) });
        assert!(!seated.matches() && seated.switchable());
        let other = check(&[bots.clone()], &[m("bots", "2", 3)], &[]).knowing_what_counts_only_where_seated(only);
        assert_eq!(other.needed[0].1, Need::OtherVersion("2".into()), "another copy of a mod it seated");
        assert!(!check(&[a.clone()], &[a.clone(), bots.clone()], &[]).matches(), "a mod that counts wherever it is on");
    }

    #[test]
    fn a_mod_off_can_be_turned_on_and_an_other_version_on_cannot_be_switched_to() {
        let record = [m("a", "1", 1)];
        let off = check(&record, &[], &[m("a", "1", 1)]);
        assert_eq!(off.needed[0].1, Need::Off { version: "1".into(), same: Some(true) });
        assert!(off.switchable());
        let other_off = check(&record, &[], &[m("a", "2", 2)]);
        assert_eq!(other_off.needed[0].1, Need::Off { version: "2".into(), same: Some(false) });
        assert!(other_off.switchable(), "turned on, it is at least the mod");
        let other_on = check(&record, &[m("a", "2", 2)], &[m("a", "2", 2)]);
        assert!(!other_on.switchable(), "on already: only another copy would do");
    }
}
