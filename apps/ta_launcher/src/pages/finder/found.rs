//! What the box for everything finds for what is typed in it, and what can be done with each of them.
//!
//! What is typed is a name, or a name with what is wished of it: "coast", "quick battle on coast to
//! coast", "turn off naval". A thing answers to its own names, in the player's language and in English, by
//! how near they come ([`crate::matching`]), and to the words it is known by besides. A verb counts only for
//! what it can be done to now, as the thing's own menu in its library has it: the button of it is then the
//! first. With nothing found at all, what is but a slip away.

use std::ffi::OsString;

use egui::{Color32, Context};
use ta_ui::i18n::{n, t, tf};
use ta_ui::settings::{Category, Setting};

use crate::app::{Action, LauncherApp, PAGES, PROJECT_URL, Page, page_label};
use crate::battles::Record;
use crate::fields::Field;
use crate::library::menu::{Icon, Menu};
use crate::maps;
use crate::matching::{Asked, INITIALS, KNOWN, NEARLY, Rank, plain};
use crate::mod_library::{self, Item};
use crate::pages::maps::{MapChoice, map_detail};
use crate::pages::mods::ModChoice;
use crate::pages::play::{BattleWay, MODES};
use crate::pages::reels::{Reel, reels};
use crate::pages::settings::{Place, page_words};
use crate::pages::skins::{self, SkinChoice};
use crate::theme::*;

/// How many of a kind are listed among others, and of the only kind there is: the rest are a press away, in
/// their library.
const FEW: usize = 5;
const ALONE: usize = 12;

/// A thing the box has.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum What {
    /// A battle a press away: to go on with, or again.
    Way(BattleWay),
    /// A way into the game, by its number ([`MODES`]).
    Mode(usize),
    Page(Page),
    /// A map by its key, and where the library has it now.
    Map { key: String, at: usize },
    Mod(String),
    Skin(String),
    Battle(Reel),
    Setting(Category, String),
    Do(Command),
    /// Another commander of this computer, by id.
    Commander(String),
    ModSet(String),
    /// The rest of what a library has of what was typed: how many in all, and what its own search is given.
    All { page: Page, count: usize, text: String },
}

impl What {
    /// Whether `other` is the same thing, whatever has changed about it since.
    pub fn is(&self, other: &What) -> bool {
        match (self, other) {
            (What::Map { key, .. }, What::Map { key: other, .. }) => key == other,
            (What::Battle(reel), What::Battle(other)) => reel.record().path == other.record().path,
            _ => self == other,
        }
    }
}

/// What the launcher does when told, wherever it is done otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Command {
    Play,
    Surprise,
    Music,
    LoadOrder,
    ModsOff,
    WithoutMods,
    SafeGraphics,
    UpdateMods,
    InstallMod,
    ModFolders,
    ImportMaps,
    NewMap,
    SupremeCommander,
    ImportSkin,
    NewSkin,
    CheckForUpdates,
    WhatsNew,
    Shortcuts,
    Benchmark,
    QuickRun,
    CopySystemInfo,
    ReportProblem,
    Credits,
    Records,
    SavesFolder,
    ReplaysFolder,
    PicturesFolder,
    SkinsFolder,
    ProfileFolder,
}

impl Command {
    const ALL: [Command; 29] = {
        use Command::*;
        [Play, Surprise, Music, LoadOrder, ModsOff, WithoutMods, SafeGraphics, UpdateMods, InstallMod, ModFolders, ImportMaps, NewMap, SupremeCommander, ImportSkin, NewSkin,
            CheckForUpdates, WhatsNew, Shortcuts, Benchmark, QuickRun, CopySystemInfo, ReportProblem, Credits, Records, SavesFolder, ReplaysFolder, PicturesFolder, SkinsFolder, ProfileFolder]
    };

    /// Its name and what it does (marked), as the launcher has them wherever else it offers it; what else it
    /// may be called, comma by comma (in English: in the player's own language it goes by its name and the words of
    /// what it does); and the page it is of.
    fn words(self) -> (&'static str, &'static str, &'static str, Page) {
        match self {
            Command::Play => (n("PLAY"), n("Start the game"), "start the game,launch the game,run the game,new game", Page::Play),
            Command::Surprise => (n("SURPRISE ME"), n("A quick battle on a random map: one of your favourites, if you have any"), "random map,random battle,quick battle", Page::Maps),
            Command::Music => (n("LAUNCHER MUSIC"), n("The music: what plays, its volume, the next track"), "music on,music off,mute", Page::Settings),
            Command::LoadOrder => (n("LOAD ORDER"), n("Which mods are on, and which wins where two change the same thing"), "mod order,mods order", Page::Mods),
            Command::ModsOff => (n("TURN OFF EVERY MOD"), n("The game as it came: the mods stay installed, and one press turns them on again"), "mods off,no mods,turn off mods,turn off all mods,disable mods,disable all mods,all mods off,vanilla", Page::Mods),
            Command::WithoutMods => (n("TRY WITHOUT MODS"), n("Starts the game once without the mods that are on: they stay on for the next start"), "play without mods,play vanilla,no mods", Page::Mods),
            Command::SafeGraphics => (n("SAFE GRAPHICS"), n("Starts the game once in a window, at the Low graphics level, without ray tracing and with vsync: your settings stay as they are"), "safe mode", Page::Play),
            Command::UpdateMods => (n("UPDATE ALL"), n("Download and install the tested releases newer than yours"), "update mods,update all mods", Page::Mods),
            Command::InstallMod => (n("INSTALL FROM FILE…"), n("Install a mod you have downloaded (or drop it on this window)"), "install a mod,add a mod,import a mod", Page::Mods),
            Command::ModFolders => (n("MOD FOLDERS…"), n("The folders mods are looked for in"), "mods folder,open mods folder", Page::Mods),
            Command::ImportMaps => (n("IMPORT MAPS…"), n("Add maps from map archives (UFO, HPI, ZIP, 7z or RAR), one or several. You can also drop them on this page."), "install maps,add maps,add a map", Page::Maps),
            Command::NewMap => (n("NEW MAP"), n("Open the map editor on a new map."), "map editor,make a map,create a map", Page::Maps),
            Command::SupremeCommander => (n("SUPREME COMMANDER…"), crate::supcom::BUTTON_NOTE, "forged alliance,import supreme commander", Page::Maps),
            Command::ImportSkin => (n("IMPORT SKIN…"), n("Add a skin someone shared (a .taskin file). You can also drop one on this page."), "install a skin,add a skin", Page::Skins),
            Command::NewSkin => (n("NEW SKIN"), n("Paint a skin of your own in the editor"), "skin editor,make a skin,create a skin", Page::Skins),
            Command::CheckForUpdates => (n("CHECK FOR UPDATES"), n("Whether a newer TA Reborn is out"), "update,update the game,new version", Page::About),
            Command::WhatsNew => (n("WHAT'S NEW"), n("Everything this version brings"), "changelog,release notes,news", Page::About),
            Command::Shortcuts => (n("KEYBOARD SHORTCUTS"), n("Every key the launcher answers to"), "keys,hotkeys,help", Page::About),
            Command::Benchmark => (n("RUN BENCHMARK"), n("Every scene and both tests: about five minutes; Esc in the game stops it"), "benchmark,performance test,full run", Page::Benchmark),
            Command::QuickRun => (n("QUICK RUN"), n("The scores alone: about a minute and a half"), "quick benchmark", Page::Benchmark),
            Command::CopySystemInfo => (n("COPY SYSTEM INFO"), n("The version, this computer, the game's folder and the mods in use, for a bug report"), "system info,version", Page::About),
            Command::ReportProblem => (n("REPORT A PROBLEM ↗"), n("Tell us what happened on the project's page (copy the details first)"), "report a bug,bug report,feedback,issue", Page::About),
            Command::Credits => (n("WATCH THE CREDITS"), n("Opens the game on its credits: every team, TA's and TA Reborn's, filmed in battle to their song"), "credits", Page::About),
            Command::Records => (n("ALL SAVES AND REPLAYS"), n("The game's own list of your saved games and replays: load, watch or delete them"), "load game,saved games,replays", Page::Play),
            Command::SavesFolder => (n("OPEN SAVES FOLDER"), n("Where your saved games are kept"), "saves,saved games folder", Page::Play),
            Command::ReplaysFolder => (n("OPEN REPLAYS FOLDER"), n("Where your battles' replays are kept"), "replays folder", Page::Play),
            Command::PicturesFolder => (n("OPEN PICTURES FOLDER"), n("Where your photos and screenshots are kept"), "pictures,photos,screenshots", Page::Play),
            Command::SkinsFolder => (n("OPEN SKINS FOLDER"), n("Where your skins are kept"), "skins folder", Page::Skins),
            Command::ProfileFolder => (n("OPEN PROFILE FOLDER"), n("Where this profile's settings, saved games, replays and pictures are kept"), "profile folder,settings folder", Page::Profile),
        }
    }

    pub fn page(self) -> Page {
        self.words().3
    }
}

/// What may be wished of a thing by a word typed with its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Wish {
    Play,
    SetUp,
    On,
    Off,
    Get,
    Watch,
    GoOn,
    Edit,
    Yours,
    Enemy,
    Details,
    Star,
    Remove,
    Unstar,
    Hide,
    Show,
    Files,
    Web,
    Export,
    SwitchTo,
    Open,
}

/// The words between a verb and a name, in English ("quick battle on the map Metal Heck"); in the player's
/// language every short one is taken for one ("auf der").
const LINKS: &str = "on with the a to my map mod skin";

impl Wish {
    const ALL: [Wish; 21] = {
        use Wish::*;
        [Play, SetUp, On, Off, Get, Watch, GoOn, Edit, Yours, Enemy, Details, Star, Remove, Unstar, Hide, Show, Files, Web, Export, SwitchTo, Open]
    };

    /// The words that tell it, in English, one of which is typed; those that go with them; and what its button
    /// says, whose words tell it in the player's language, but for those of the button that does the opposite.
    fn words(self) -> (&'static str, &'static str, &'static [&'static str], &'static str) {
        match self {
            Wish::Play => ("play battle fight start launch", "quick", &["PLAY", "QUICK BATTLE"], ""),
            Wish::SetUp => ("skirmish setup set", "up set", &["SET UP SKIRMISH"], ""),
            Wish::On => ("on enable activate use", "turn switch", &["TURN ON"], "TURN OFF"),
            Wish::Off => ("off disable deactivate", "turn switch", &["TURN OFF"], "TURN ON"),
            Wish::Get => ("get download install update", "", &["UPDATE"], ""),
            Wish::Watch => ("watch replay", "", &["WATCH"], ""),
            Wish::GoOn => ("continue load resume", "", &["CONTINUE"], ""),
            Wish::Edit => ("edit change modify customize customise", "", &["EDIT"], ""),
            Wish::Yours => ("wear use mine", "for units", &["USE FOR YOUR UNITS"], "USE FOR ENEMIES"),
            Wish::Enemy => ("enemy enemies", "use for units", &["USE FOR ENEMIES"], "USE FOR YOUR UNITS"),
            Wish::Details => ("details info", "view", &["VIEW DETAILS"], ""),
            Wish::Star => ("favourite favourites favorite favorites star", "add", &["Add to favourites"], "Remove from favourites"),
            Wish::Remove => ("remove delete uninstall", "", &["REMOVE"], ""),
            Wish::Unstar => ("unfavourite unfavorite unstar favourites favorites", "remove from", &["Remove from favourites"], "Add to favourites"),
            Wish::Hide => ("hide", "from battles library", &[], ""),
            Wish::Show => ("unhide show offer", "in battles", &["SHOW"], ""),
            Wish::Files => ("files folder", "show source", &[], ""),
            Wish::Web => ("website web page", "", &["WEBSITE"], ""),
            Wish::Export => ("export share", "", &["EXPORT…"], ""),
            Wish::SwitchTo => ("switch become", "commander", &["SWITCH TO"], ""),
            Wish::Open => ("open show go see change set", "page setting", &["OPEN"], ""),
        }
    }

    /// The words that tell it, in English and in the player's language.
    fn tells(self) -> String {
        let (tells, _, labels, other) = self.words();
        let opposite = plain(t(other));
        let mut tells = tells.to_string();
        // (In English they are among those already, or go with them: "turn", "your".)
        for label in labels.iter().filter(|label| t(label) != **label) {
            for word in plain(t(label)).split(' ').filter(|word| !opposite.split(' ').any(|known| known == *word)) {
                tells = format!("{tells} {word}");
            }
        }
        tells
    }

    /// The other of the two, where it is one of two: what can be done once it is as this has it.
    fn other(self) -> Wish {
        match self {
            Wish::On => Wish::Off,
            Wish::Off => Wish::On,
            Wish::Star => Wish::Unstar,
            Wish::Unstar => Wish::Star,
            Wish::Hide => Wish::Show,
            Wish::Show => Wish::Hide,
            wish => wish,
        }
    }

    /// Whether it can be granted by one of a library's `menu`, or is so already: what was turned off by its
    /// name goes on answering to those words.
    fn within<A: Clone>(self, menu: &Menu<A>) -> bool {
        menu.entries().filter_map(|entry| Wish::of(entry.icon())).any(|wish| wish == self || wish == self.other())
    }

    /// What an entry of a library's menu is, by its mark.
    fn of(icon: Icon) -> Option<Wish> {
        Some(match icon {
            Icon::Play => Wish::Play,
            Icon::Setup => Wish::SetUp,
            Icon::Switch(true) => Wish::On,
            Icon::Switch(false) => Wish::Off,
            Icon::Download => Wish::Get,
            Icon::Edit | Icon::Copy => Wish::Edit,
            Icon::Yours(_) => Wish::Yours,
            Icon::Enemy(_) => Wish::Enemy,
            Icon::Details => Wish::Details,
            Icon::Star(true) => Wish::Star,
            Icon::Star(false) => Wish::Unstar,
            Icon::Remove => Wish::Remove,
            Icon::Eye(false) => Wish::Hide,
            Icon::Eye(true) => Wish::Show,
            Icon::Folder => Wish::Files,
            Icon::Web => Wish::Web,
            Icon::Export => Wish::Export,
            _ => return None,
        })
    }
}

/// What was typed, taken as a name, and as a name with a verb.
struct Sought {
    asked: Asked,
    /// The verbs it may hold, each with what is left of it for the name.
    with: Vec<(Wish, Vec<Asked>)>,
    /// Names that are but a slip away answer, and they alone.
    loose: bool,
}

/// How a thing answers: how near, what is wished of it, and which of what was typed is its name.
struct Answer {
    rank: Rank,
    wish: Option<Wish>,
    by: Asked,
}

impl Sought {
    fn new(text: &str) -> Sought {
        let asked = Asked::new(text);
        let with = Wish::ALL.iter().filter_map(|wish| {
            let left = asked.without(&wish.tells())?;
            let left = left.without(wish.words().1).unwrap_or(left);
            let (bare, long) = (left.without(LINKS), left.longer_than(3));
            Some((*wish, [Some(left), bare, long].into_iter().flatten().collect()))
        }).collect();
        Sought { asked, with, loose: false }
    }

    /// How a thing called one of `names`, `known` by other words besides, answers. `can`: whether that can be
    /// done to it.
    fn answer(&self, names: &[&str], known: &str, can: impl Fn(Wish) -> bool) -> Option<Answer> {
        if self.loose {
            let plain = self.asked.nearly(names).then(|| Answer { rank: NEARLY, wish: None, by: self.asked.clone() });
            return plain.or_else(|| self.with.iter().find_map(|(wish, left)| {
                let by = left.iter().find(|left| left.nearly(names))?;
                can(*wish).then(|| Answer { rank: NEARLY, wish: Some(*wish), by: by.clone() })
            }));
        }
        let plain = self.asked.rank(names, known);
        // (By its name alone, not by a word it is known by; and only where that comes nearer than all of it.)
        let mut with: Vec<(Rank, Wish, &Asked)> = self.with.iter()
            .filter_map(|(wish, left)| left.iter().filter_map(|left| Some((left.rank(names, "")?, *wish, left))).min_by_key(|(rank, ..)| *rank))
            .filter(|(rank, ..)| *rank <= INITIALS && plain.is_none_or(|plain| *rank < plain)).collect();
        with.sort_by_key(|(rank, ..)| *rank);
        with.into_iter().find(|(_, wish, _)| can(*wish)).map(|(rank, wish, by)| Answer { rank, wish: Some(wish), by: by.clone() })
            .or_else(|| plain.map(|rank| Answer { rank, wish: None, by: self.asked.clone() }))
    }
}

/// A thing that was found, or that is at hand.
#[derive(Clone, Debug)]
pub(super) struct Hit {
    pub what: What,
    pub rank: Rank,
    /// What was wished of it with its name.
    pub wish: Option<Wish>,
    /// What of that was typed was its name.
    pub by: Asked,
}

impl Hit {
    fn at_hand(what: What) -> Hit {
        Hit { what, rank: KNOWN, wish: None, by: Asked::default() }
    }
}

/// Things of a kind.
#[derive(Clone, Debug)]
pub(super) struct Group {
    /// Marked for translation.
    pub title: &'static str,
    pub hits: Vec<Hit>,
}

/// Things as they are found, each with what it is put in order by after how near it came: how it stands, and
/// how long its name is (or its place in the order they are in already).
#[derive(Default)]
struct Pile(Vec<(Hit, u8, usize)>);

impl Pile {
    fn add(&mut self, what: What, answer: Option<Answer>, standing: u8, length: usize) {
        if let Some(Answer { rank, wish, by }) = answer {
            self.0.push((Hit { what, rank, wish, by }, standing, length));
        }
    }

    fn group(mut self, title: &'static str) -> Group {
        self.0.sort_by_key(|(hit, standing, length)| (hit.rank, *standing, *length));
        Group { title, hits: self.0.into_iter().map(|(hit, ..)| hit).collect() }
    }
}

/// What a thing is told by: on its row, and beside the list.
#[derive(Clone, Debug, Default)]
pub(super) struct Said {
    /// What it goes by, and a line on it.
    pub name: String,
    pub detail: String,
    /// What it is; its name in full size; its figures; what there is to tell of it.
    pub kind: String,
    pub title: String,
    pub facts: String,
    pub text: String,
    /// Its lamp, lit or out, where it has one.
    pub lamp: Option<(Color32, bool)>,
    /// It is there to be had now.
    pub there: bool,
}

/// Something that can be done with a thing.
#[derive(Clone, Debug)]
pub(super) struct Verb {
    /// Translated, in capitals.
    pub label: String,
    pub wish: Option<Wish>,
    /// Why it cannot be done now (translated).
    pub why_not: Option<String>,
    pub tip: String,
    pub does: Does,
    /// The box stays: what it changes is seen in it.
    pub stays: bool,
    /// Offered only to whom asks for it by its own word.
    asked_for: bool,
}

impl Verb {
    fn new(label: &str, does: Does) -> Verb {
        Verb { label: ta_ui::i18n::upper(t(label)), wish: None, why_not: None, tip: String::new(), does, stays: false, asked_for: false }
    }

    fn wish(mut self, wish: Wish) -> Verb {
        self.wish = Some(wish);
        self
    }

    fn unless(mut self, why: Option<&str>) -> Verb {
        self.why_not = why.map(str::to_string);
        self
    }

    fn tip(mut self, tip: impl Into<String>) -> Verb {
        self.tip = tip.into();
        self
    }

    fn stays(mut self) -> Verb {
        self.stays = true;
        self
    }
}

/// What a verb comes to.
#[derive(Clone, Debug)]
pub(super) enum Does {
    Do(Action),
    Way(BattleWay),
    /// A battle of the player's opened, to go on with (`--load`) or to watch (`--replay`).
    Battle(Record, &'static str),
    Go(Place),
    /// A library's own search for the words.
    Search(Page, String),
    Setting(Category, String),
    Command(Command),
    SwitchTo(String),
    RemoveSkin(String),
}

/// What a page is for, in a line (marked).
fn page_line(page: Page) -> &'static str {
    match page {
        Page::Play => n("Into battle: the last one, another, or a campaign"),
        Page::Mods => n("Mods change Total Annihilation's units, maps and look, or bring computer players of their own. Lower in the load order wins."),
        Page::Maps => n("Explore your installed worlds, manage battle maps and create your own."),
        Page::Skins => n("Browse your collection, preview the finish and outfit each army."),
        Page::Profile => n("Your commander: rank, achievements and every battle fought"),
        Page::Settings => n("Graphics, sound, controls and all the rest"),
        Page::Benchmark => n("How fast the game runs here, and the settings that suit it"),
        Page::About => n("The version, what is new, and who made it"),
    }
}

/// What else a battle a press away may be called, in English (in the player's language it goes by its name, its
/// map's and what a press does).
fn way_words(way: &BattleWay) -> (&'static str, &'static str) {
    match way {
        BattleWay::Continue(_) => ("continue", "load resume saved game save last battle go on"),
        BattleWay::Rematch(_) => ("rematch", "again last skirmish"),
        BattleWay::Mission(_) => ("next mission", "campaign continue try again"),
        BattleWay::Watch(_) => ("watch", "replay last battle"),
        BattleWay::Day(_) => ("map of the day", "quick battle daily"),
        BattleWay::Lessons => ("tutorial", "lessons new"),
        BattleWay::First(_) => ("first battle", "quick battle new"),
    }
}

fn args(args: &[&str]) -> Vec<OsString> {
    args.iter().map(|arg| arg.into()).collect()
}

impl LauncherApp {
    /// What answers `text`, in groups of a kind, the one with the nearest first; of nothing typed, what is at
    /// hand.
    pub(super) fn find(&self, text: &str, settings: &[Setting]) -> Vec<Group> {
        let mut sought = Sought::new(text);
        if sought.asked.is_empty() {
            return self.at_hand();
        }
        let found = self.look_for(text, &sought, settings);
        if !found.is_empty() {
            return found;
        }
        sought.loose = true;
        self.look_for(text, &sought, settings)
    }

    /// The battles a press away and the ways into the game, the pages, and a few of what the launcher does.
    fn at_hand(&self) -> Vec<Group> {
        let hand = |title: &'static str, what: Vec<What>| Group { title, hits: what.into_iter().map(Hit::at_hand).collect() };
        let commands = [Command::Surprise, Command::WhatsNew, Command::CheckForUpdates, Command::Shortcuts, Command::Music];
        let commands = hand(n("LAUNCHER"), commands.into_iter().filter(|command| self.has_command(*command)).map(What::Do).collect());
        let pages = hand(n("PAGES"), PAGES.into_iter().map(What::Page).collect());
        // (With no game found there is nothing to play yet.)
        if self.detection.install().is_none() {
            return vec![commands, pages];
        }
        let ways = self.battle_ways().into_iter().filter(|way| !matches!(way, BattleWay::Lessons | BattleWay::Mission(None))).map(What::Way);
        let play = ways.chain([What::Do(Command::Play)]).chain((0..MODES.len()).map(What::Mode)).collect();
        vec![hand(n("PLAY"), play), commands, pages]
    }

    fn look_for(&self, text: &str, sought: &Sought, settings: &[Setting]) -> Vec<Group> {
        // (Where two come as near, in this order.)
        let mut groups: Vec<(Group, Option<Page>)> = vec![
            (self.play_found(sought), None),
            (self.maps_found(sought), Some(Page::Maps)),
            (self.mods_found(sought), Some(Page::Mods)),
            (self.skins_found(sought), Some(Page::Skins)),
            (self.battles_found(sought), None),
            (self.pages_found(sought), None),
            (self.commands_found(sought), None),
            (settings_found(sought, settings), Some(Page::Settings)),
        ];
        groups.retain(|(group, _)| !group.hits.is_empty());
        groups.sort_by_key(|(group, _)| group.hits[0].rank);
        let few = if groups.len() == 1 { ALONE } else { FEW };
        groups.into_iter().map(|(mut group, library)| {
            // (One more takes no more room than saying that there is one more.)
            if group.hits.len() > few + 1 {
                let (first, count, rank) = (&group.hits[0], group.hits.len(), group.hits[few].rank);
                // (A library has no verbs in its search: the name alone.)
                let text = if first.wish.is_some() { first.by.text().to_string() } else { text.trim().to_string() };
                group.hits.truncate(few);
                if let Some(page) = library {
                    group.hits.push(Hit { what: What::All { page, count, text }, rank, wish: None, by: Asked::default() });
                }
            }
            group
        }).collect()
    }

    /// The battles a press away, the launcher's PLAY among them, and the ways into the game.
    fn play_found(&self, sought: &Sought) -> Group {
        let mut pile = Pile::default();
        let mut ways = self.battle_ways();
        // (Those the banner has not got now as well: asked for by name.)
        for way in [self.battles.rematch.clone().map(BattleWay::Rematch), self.battles.next_mission.clone().map(|next| BattleWay::Mission(Some(next))), self.day.map.clone().map(BattleWay::Day)].into_iter().flatten() {
            if !ways.iter().any(|known| std::mem::discriminant(known) == std::mem::discriminant(&way)) {
                ways.push(way);
            }
        }
        for (place, way) in ways.into_iter().enumerate() {
            let Some(told) = self.told_of(&way).filter(|_| !matches!(way, BattleWay::Lessons)) else { continue };
            let (called, known) = way_words(&way);
            let known = format!("{known} {} {}", told.name, told.tip);
            pile.add(What::Way(way), sought.answer(&[told.caption, called], &known, |_| false), 0, place);
        }
        for (place, mode) in MODES.iter().enumerate() {
            let answer = sought.answer(&[mode.label, t(mode.label)], &format!("{} {}", mode.hint, t(mode.hint)), |wish| matches!(wish, Wish::Play | Wish::Open));
            pile.add(What::Mode(place), answer, 1, place);
        }
        pile.add(What::Do(Command::Play), self.command_answer(sought, Command::Play), 0, 0);
        pile.group(n("PLAY"))
    }

    fn maps_found(&self, sought: &Sought) -> Group {
        let mut pile = Pile::default();
        for (at, entry) in self.maps.catalogue.entries.iter().enumerate().filter(|(_, entry)| !entry.shadowed) {
            let can = |wish: Wish| wish.within(&self.map_menu_entries(entry, false));
            let answer = sought.answer(&[&entry.title, &entry.stem], &format!("{} {} {}", entry.planet, ta_ui::i18n::td(&entry.planet), entry.source), can);
            if answer.is_some() {
                // (Those to play on first, the favourites before the others; then the campaigns' missions, and what has to be put right first.)
                let standing = match (entry.available(&self.config.maps), entry.campaign) {
                    (true, _) => u8::from(!self.config.maps.is_favourite(&entry.stem)),
                    (false, true) => 2,
                    (false, false) => 3,
                };
                pile.add(What::Map { key: entry.key.clone(), at }, answer, standing, entry.title.chars().count());
            }
        }
        pile.group(n("MAPS"))
    }

    fn mods_found(&self, sought: &Sought) -> Group {
        let mut pile = Pile::default();
        for item in mod_library::items(&self.mods) {
            if self.config.mods.is_hidden(&item.id) && !self.config.mods.enabled.contains(&item.id) {
                continue;
            }
            let (english, team, tags) = item.catalogue.map_or(("", "", String::new()), |entry| (entry.name, entry.team, entry.tags.iter().flat_map(|tag| [*tag, t(tag)]).collect::<Vec<_>>().join(" ")));
            let own = self.mods.get(&item.id).map_or("", |entry| entry.info.manifest.name.as_str());
            let kind = item.kind(&self.mods).label();
            let can = |wish: Wish| wish.within(&self.mod_menu_entries(&item.id, Some(&item), false, false)) || wish == Wish::Get && item.catalogue.is_some();
            let answer = sought.answer(&[&item.name, english, own, &item.id], &format!("{kind} {} {team} {tags}", t(kind)), can);
            // (On or off makes no difference to its place: it does not jump about as it is switched here.)
            let (standing, length) = (u8::from(!item.installed), item.name.chars().count());
            pile.add(What::Mod(item.id), answer, standing, length);
        }
        pile.group(n("MODS"))
    }

    fn skins_found(&self, sought: &Sought) -> Group {
        let mut pile = Pile::default();
        for entry in &self.skins.catalog.entries {
            let name = super::super::builtin_skin_name(&entry.id).unwrap_or_else(|| entry.name.clone());
            let can = |wish: Wish| wish.within(&self.skin_menu_entries(entry, false));
            let answer = sought.answer(&[&name, &entry.name], &format!("{} {}", entry.author, skins::card_detail(entry)), can);
            pile.add(What::Skin(entry.id.clone()), answer, 0, name.chars().count());
        }
        pile.group(n("SKINS"))
    }

    fn battles_found(&self, sought: &Sought) -> Group {
        let mut pile = Pile::default();
        for (place, reel) in reels(&self.battles, &self.debriefs).into_iter().enumerate() {
            let (name, details) = reel.words();
            let known = format!("{} {} {}", reel.stands().0, details.first().map_or("", String::as_str), if reel.save.is_some() { "saved game save" } else { "replay battle" });
            let can = |wish| match wish {
                Wish::GoOn => reel.save.is_some(),
                Wish::Watch => reel.replay.is_some(),
                _ => false,
            };
            let answer = sought.answer(&[&name], &known, can);
            pile.add(What::Battle(reel), answer, 0, place);
        }
        pile.group(n("YOUR BATTLES"))
    }

    fn pages_found(&self, sought: &Sought) -> Group {
        let mut pile = Pile::default();
        for (place, page) in PAGES.into_iter().enumerate() {
            let (label, about) = (page_label(page), page_words(page));
            pile.add(What::Page(page), sought.answer(&[label, t(label)], &format!("{about} {}", t(about)), |wish| wish == Wish::Open), 0, place);
        }
        pile.group(n("PAGES"))
    }

    /// What the launcher does, its commanders and its mod sets.
    fn commands_found(&self, sought: &Sought) -> Group {
        let mut pile = Pile::default();
        for (place, command) in Command::ALL.into_iter().enumerate().filter(|(_, command)| *command != Command::Play && self.has_command(*command)) {
            pile.add(What::Do(command), self.command_answer(sought, command), 0, place);
        }
        for (place, commander) in self.other_commanders().enumerate() {
            let answer = sought.answer(&[&commander.name], &format!("commander profile switch {} {}", t("COMMANDER"), t("SWITCH TO")), |wish| wish == Wish::SwitchTo);
            pile.add(What::Commander(commander.id.clone()), answer, 1, place);
        }
        for (place, set) in self.config.mods.sets.iter().enumerate() {
            let answer = sought.answer(&[&set.name], &format!("mod set {}", t("MOD SET")), |wish| wish == Wish::On);
            pile.add(What::ModSet(set.name.clone()), answer, 1, place);
        }
        pile.group(n("LAUNCHER"))
    }

    fn command_answer(&self, sought: &Sought, command: Command) -> Option<Answer> {
        let (name, does, called, _) = command.words();
        let names: Vec<&str> = [name, t(name)].into_iter().chain(called.split(',')).collect();
        sought.answer(&names, &format!("{does} {}", t(does)), |_| false)
    }

    /// Whether there is anything for `command` to do here.
    fn has_command(&self, command: Command) -> bool {
        match command {
            Command::Music => self.has_music(),
            Command::ModsOff | Command::WithoutMods => !self.config.mods.enabled.is_empty(),
            Command::UpdateMods => self.mod_updates() > 0,
            Command::Records => self.battles.save.is_some() || self.battles.replay.is_some(),
            _ => true,
        }
    }

    /// The mods with an update waiting that UPDATE ALL gets, as the library counts them.
    fn mod_updates(&self) -> usize {
        crate::catalogue::MODS.iter().filter(|entry| self.installer.stages.get(entry.id).is_none_or(|stage| !stage.active())
            && mod_library::waiting_update(entry, self.mods.updatable_version(entry.id), self.config.mods.rolled_back.get(entry.id)).is_some() && !self.config.mods.is_hidden(entry.id)).count()
    }

    /// The map `key`, by where it was when it was found.
    pub(super) fn map_at(&self, key: &str, at: usize) -> Option<&maps::Entry> {
        let entries = &self.maps.catalogue.entries;
        entries.get(at).filter(|entry| entry.key == key).or_else(|| entries.iter().find(|entry| entry.key == key))
    }

    /// The land a thing is of, for its picture in relief.
    pub(super) fn land_of(&self, what: &What) -> Option<Field> {
        match what {
            // (One that shares its name with another map is known only by its own flat picture.)
            What::Map { key, at } => self.map_at(key, *at).filter(|entry| entry.active && !entry.namesake).map(|entry| {
                Field { map: entry.stem.clone(), mods: self.mods.get(&entry.layer).map(|_| entry.layer.clone()).into_iter().collect() }
            }),
            What::Battle(reel) => self.field_of(reel.record()),
            What::Way(BattleWay::Continue(record) | BattleWay::Watch(record)) => self.field_of(record),
            What::Way(BattleWay::Rematch(rematch)) => Some(self.field_now(rematch.map.clone())),
            What::Way(BattleWay::Day(map) | BattleWay::First(map)) => Some(self.field_now(map.clone())),
            _ => None,
        }
    }

    /// What is told of `what`, on its row and beside the list.
    pub(super) fn told(&self, hit: &Hit) -> Said {
        let there = Said { there: true, ..Said::default() };
        match &hit.what {
            What::Way(way) => {
                let Some(told) = self.told_of(way) else { return Said::default() };
                let facts = told.details.first().cloned().unwrap_or_default();
                let detail = [told.name.as_str(), facts.as_str()].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ");
                Said { name: told.caption.to_string(), detail, kind: told.caption.to_string(), title: told.name, facts, text: told.tip.to_string(), ..there }
            }
            What::Mode(place) => {
                let mode = &MODES[*place];
                Said { name: t(mode.label).to_string(), detail: t(mode.hint).to_string(), kind: t("PLAY").to_string(), title: t(mode.label).to_string(), text: t(mode.hint).to_string(), ..there }
            }
            What::Page(page) => {
                let (name, line) = (t(page_label(*page)).to_string(), t(page_line(*page)).to_string());
                Said { detail: line.clone(), kind: t("PAGE").to_string(), title: name.clone(), name, text: line, ..there }
            }
            What::Map { key, at } => {
                let Some(entry) = self.map_at(key, *at) else { return Said::default() };
                let (available, facts) = (entry.available(&self.config.maps), map_detail(entry, self.maps.size_of(entry)));
                // (What keeps it from a battle is said first: a campaign's mission says that it is one.)
                let status = (!available && !entry.campaign).then(|| t(entry.status(&self.config.maps)));
                let detail = status.into_iter().chain([facts.as_str()]).collect::<Vec<_>>().join(" · ");
                let favourite = self.config.maps.is_favourite(&entry.stem);
                Said { name: entry.title.clone(), detail, kind: t(if favourite { "FAVOURITE MAP" } else { "MAP" }).to_string(), title: entry.title.clone(), facts, text: ta_ui::i18n::of_map(&entry.blurb), lamp: None, there: entry.active && entry.unreadable.is_none() }
            }
            What::Mod(id) => {
                let Some(item) = Item::of(&self.mods, id) else { return Said::default() };
                let on = self.config.mods.enabled.contains(id);
                let kind = t(item.kind(&self.mods).label()).to_string();
                // (On its way: how far it has got.)
                let state = match self.installer.stages.get(id).filter(|stage| stage.active()) {
                    Some(stage) => super::super::getmods::stage_progress(stage, self.installer.own(id)).1,
                    None => t(if on { n("ON") } else if item.installed { n("OFF") } else { n("NOT INSTALLED") }).to_string(),
                };
                let (version, by, text) = match (self.mods.get(id), item.catalogue) {
                    (Some(entry), catalogue) => (super::super::version_shown(&entry.info.manifest.version), catalogue.map_or("", |entry| entry.team), match catalogue {
                        Some(entry) => t(entry.pitch).to_string(),
                        None => crate::supcom::mod_description(&entry.info.manifest).to_string(),
                    }),
                    (None, Some(entry)) => (entry.release().version.to_string(), entry.team, t(entry.pitch).to_string()),
                    (None, None) => (String::new(), "", String::new()),
                };
                let facts = [version.as_str(), by].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ");
                let lamp = item.installed.then_some((GREEN, on));
                Said { detail: format!("{kind} · {state}"), name: item.name.clone(), kind, title: item.name, facts: [state, facts].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · "), text, lamp, there: true }
            }
            What::Skin(id) => {
                let Some(entry) = self.skins.catalog.entries.iter().find(|entry| entry.id == *id) else { return Said::default() };
                let name = super::super::builtin_skin_name(id).unwrap_or_else(|| entry.name.clone());
                let (own, enemy) = (self.config.graphics.unit_skin == *id, self.config.graphics.enemy_skin() == id);
                let facts = [skins::card_detail(entry).as_str(), skins::armies(own, enemy)].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ");
                let lamp = Some(if enemy && !own { (WARN, true) } else { (GREEN, own) });
                Said { detail: facts.clone(), kind: t("SKIN").to_string(), title: name.clone(), name, facts, text: skins::description(entry), lamp, there: true }
            }
            What::Battle(reel) => {
                let (name, details) = reel.words();
                let (stands, lamp) = reel.stands();
                let facts = details.first().cloned().unwrap_or_default();
                let note = self.note_of(reel.record()).map(|(note, _)| note).unwrap_or_default();
                Said { detail: format!("{stands} · {facts}"), kind: stands.to_string(), title: name.clone(), name, facts, text: note, lamp: Some((lamp.unwrap_or(STEEL), lamp.is_some())), there: reel.record().playable }
            }
            What::Setting(category, name) => {
                let hint = self.finder.settings.iter().find(|setting| setting.category == *category && setting.name == *name).map(|setting| setting.hint.clone()).unwrap_or_default();
                let kind = t(category.label()).to_string();
                Said { name: name.clone(), detail: if hint.is_empty() { kind.clone() } else { hint.clone() }, kind, title: name.clone(), text: hint, ..there }
            }
            What::Do(command) => {
                let (name, does, _, page) = command.words();
                let does = t(does).to_string();
                let facts = match command {
                    Command::Music => t(if self.config.audio.launcher_music { n("ON") } else { n("OFF") }).to_string(),
                    Command::UpdateMods => tf("Updates waiting: {n}", &[("n", &self.mod_updates())]),
                    Command::ModsOff | Command::WithoutMods => super::super::listed(&self.config.mods.enabled.iter().map(|id| self.mod_name(id)).collect::<Vec<_>>()),
                    _ => String::new(),
                };
                let lamp = (*command == Command::Music).then_some((GREEN, self.config.audio.launcher_music));
                Said { name: t(name).to_string(), detail: does.clone(), kind: t(page_label(page)).to_string(), title: t(name).to_string(), facts, text: does, lamp, there: true }
            }
            What::Commander(id) => {
                let Some(commander) = self.other_commanders().find(|other| other.id == *id) else { return Said::default() };
                let (name, side) = (commander.name.clone(), commander.allegiance.label().to_string());
                Said { detail: format!("{} · {side}", t("Commander")), kind: t("COMMANDER").to_string(), title: name.clone(), name, facts: side, text: t("Their own settings, mods, saved games and career").to_string(), ..there }
            }
            What::ModSet(name) => {
                let mods = self.config.mods.sets.iter().find(|set| set.name == *name).map(|set| set.mods.iter().map(|id| self.mod_name(id)).collect::<Vec<_>>()).unwrap_or_default();
                let mods = if mods.is_empty() { t("No mods").to_string() } else { super::super::listed(&mods) };
                Said { name: name.clone(), detail: mods.clone(), kind: t("MOD SET").to_string(), title: name.clone(), facts: String::new(), text: mods, ..there }
            }
            What::All { page, count, text } => {
                let name = tf("All {count} with “{text}”", &[("count", count), ("text", text)]);
                Said { name: name.clone(), detail: t(page_label(*page)).to_string(), kind: t(page_label(*page)).to_string(), title: name, text: t(page_line(*page)).to_string(), ..there }
            }
        }
    }

    /// What can be done with `hit`, what was wished of it first, else what it is most wanted for.
    pub(super) fn verbs(&self, hit: &Hit) -> Vec<Verb> {
        let mut verbs = match &hit.what {
            What::Way(way) => {
                let label = match way { BattleWay::Day(_) => n("QUICK BATTLE"), BattleWay::First(_) | BattleWay::Lessons => n("PLAY"), BattleWay::Continue(_) => n("CONTINUE"), BattleWay::Rematch(_) => n("REMATCH"), BattleWay::Watch(_) => n("WATCH"), BattleWay::Mission(_) => n("PLAY") };
                let tip = self.told_of(way).map_or("", |told| told.tip);
                let mut verbs = vec![Verb::new(label, Does::Way(way.clone())).tip(tip).unless(self.no_start())];
                if let BattleWay::Day(map) = way {
                    verbs.extend(self.maps.catalogue.entries.iter().find(|entry| entry.active && !entry.shadowed && entry.stem.eq_ignore_ascii_case(map)).map(|entry| Verb::new(n("VIEW DETAILS"), Does::Go(Place::Map(entry.key.clone())))));
                }
                verbs
            }
            What::Mode(place) => vec![Verb::new(n("PLAY"), Does::Do(Action::PlayWith(args(MODES[*place].args)))).wish(Wish::Play).tip(t(MODES[*place].hint)).unless(self.no_start())],
            What::Page(page) => vec![Verb::new(n("OPEN"), Does::Go(Place::Page(*page))).wish(Wish::Open)],
            What::Map { key, at } => self.map_verbs(key, *at),
            What::Mod(id) => self.mod_verbs(id),
            What::Skin(id) => self.skin_verbs(id),
            What::Battle(reel) => {
                let gone = (!reel.record().playable).then(|| t("Made by an earlier version of the game: it no longer plays"));
                let on = reel.save.as_ref().map(|save| Verb::new(n("CONTINUE"), Does::Battle(save.clone(), "--load")).wish(Wish::GoOn).tip(t("Go on with this battle from where it was saved")));
                let watched = reel.replay.as_ref().filter(|replay| reel.save.is_none() || replay.playable)
                    .map(|replay| Verb::new(n("WATCH"), Does::Battle(replay.clone(), "--replay")).wish(Wish::Watch).tip(t("Watch this battle's replay")));
                on.into_iter().chain(watched).map(|verb| verb.unless(gone.or(self.no_start()))).collect()
            }
            What::Setting(category, name) => vec![Verb::new(n("OPEN"), Does::Setting(*category, name.clone())).wish(Wish::Open)],
            What::Do(command) => vec![self.command_verb(*command)],
            What::Commander(id) => vec![Verb::new(n("SWITCH TO"), Does::SwitchTo(id.clone())).wish(Wish::SwitchTo).unless(self.profile_blocked())],
            What::ModSet(name) => {
                let on = self.config.mods.set_of(&self.config.mods.enabled).is_some_and(|set| set.name == *name);
                vec![Verb::new(n("TURN ON"), Does::Do(Action::UseModSet(name.clone()))).wish(Wish::On).unless(on.then(|| t("This set is on already"))).stays()]
            }
            What::All { page, text, .. } => vec![Verb::new(n("SHOW"), Does::Search(*page, text.clone()))],
        };
        // What was asked for by its own word, and only then what is only asked for so.
        verbs.retain(|verb| !verb.asked_for || hit.wish.is_some() && verb.wish == hit.wish);
        if let Some(wish) = hit.wish {
            let place = |wish: Wish| verbs.iter().position(|verb| verb.wish == Some(wish));
            // (It is as was wished already, by this very Enter it may be: another does nothing but show it.)
            if let Some(at) = place(wish).or_else(|| place(Wish::Details)) {
                verbs[..=at].rotate_right(1);
            }
        }
        verbs
    }

    /// Why no battle and no page of the game can be opened now, whatever it is.
    pub(in crate::pages) fn no_start(&self) -> Option<&'static str> {
        if self.detection.install().is_none() {
            Some(t("Find your Total Annihilation install on the Play page first."))
        } else if self.game_running() {
            Some(t("The game is running. Close it to launch again."))
        } else {
            self.start_waits_for().map(t)
        }
    }

    /// A map's: what its card's menu has, a battle first.
    fn map_verbs(&self, key: &str, at: usize) -> Vec<Verb> {
        let Some(entry) = self.map_at(key, at) else { return Vec::new() };
        let menu = self.map_menu_entries(entry, false);
        let mut verbs: Vec<(u8, Verb)> = menu.entries().map(|other| {
            let does = match other.action() {
                MapChoice::Details => Does::Go(Place::Map(entry.key.clone())),
                // (The one the game plays in its place.)
                MapChoice::Do(Action::Maps(maps::Action::Show(key))) => Does::Go(Place::Map(key.clone())),
                MapChoice::Do(action) => Does::Do(action.clone()),
            };
            let stays = matches!(other.action(), MapChoice::Do(Action::Maps(maps::Action::Favourite(_) | maps::Action::Toggle(_)) | Action::EnableMod(_)));
            let wish = Wish::of(other.icon());
            let order = if other.is_main() { 0 } else { match wish { Some(Wish::Details) => 1, Some(Wish::SetUp) => 2, _ => 3 } };
            let tip = if wish == Some(Wish::Play) && other.is_main() && other.enabled() { self.quick_battle_tip(entry.players) } else { String::new() };
            (order, Verb { label: other.label().to_string(), wish, why_not: other.why_not().map(str::to_string), tip, does, stays, asked_for: order == 3 })
        }).collect();
        verbs.sort_by_key(|(order, _)| *order);
        verbs.into_iter().map(|(_, verb)| verb).collect()
    }

    /// A mod's: its page, what it is most wanted for (got, updated), its switch, the game with it.
    fn mod_verbs(&self, id: &str) -> Vec<Verb> {
        let item = Item::of(&self.mods, id);
        let menu = self.mod_menu_entries(id, item.as_ref(), false, false);
        let mut verbs: Vec<(u8, Verb)> = menu.entries().filter_map(|other| {
            let does = match other.action() {
                ModChoice::Details => Does::Go(Place::Mod(id.to_string())),
                ModChoice::Do(action) => Does::Do(action.clone()),
                ModChoice::Move(_) => return None,
            };
            let stays = matches!(other.action(), ModChoice::Do(Action::EnableMod(_) | Action::DisableMod(_) | Action::GetMod(_) | Action::HideMod(..) | Action::CancelInstall(_)));
            let wish = Wish::of(other.icon());
            let order = match wish {
                Some(Wish::Details) => 0,
                Some(Wish::Get) => 1,
                Some(Wish::Web) if other.is_main() => 1,
                Some(Wish::On | Wish::Off) => 2,
                Some(Wish::Play) => 3,
                _ => 4,
            };
            Some((order, Verb { label: other.label().to_string(), wish, why_not: other.why_not().map(str::to_string), tip: String::new(), does, stays, asked_for: order == 4 }))
        }).collect();
        verbs.sort_by_key(|(order, _)| *order);
        verbs.into_iter().map(|(_, verb)| verb).collect()
    }

    /// A skin's: worn by the player's army, by the enemy's, and its page (first, once it is worn).
    fn skin_verbs(&self, id: &str) -> Vec<Verb> {
        let Some(entry) = self.skins.catalog.entries.iter().find(|entry| entry.id == id) else { return Vec::new() };
        let worn = self.config.graphics.unit_skin == id;
        let mut verbs: Vec<(u8, Verb)> = self.skin_menu_entries(entry, false).entries().map(|other| {
            let does = match other.action() {
                SkinChoice::Details => Does::Go(Place::Skin(id.to_string())),
                SkinChoice::Do(action) => Does::Do(action.clone()),
                SkinChoice::Remove => Does::RemoveSkin(id.to_string()),
            };
            let wish = Wish::of(other.icon());
            let stays = matches!(wish, Some(Wish::Yours | Wish::Enemy));
            let order = match wish {
                Some(Wish::Yours) => if worn { 2 } else { 0 },
                Some(Wish::Enemy) => 1,
                Some(Wish::Details) => if worn { 0 } else { 2 },
                _ => 3,
            };
            (order, Verb { label: other.label().to_string(), wish, why_not: other.why_not().map(str::to_string), tip: String::new(), does, stays, asked_for: order == 3 })
        }).collect();
        verbs.sort_by_key(|(order, _)| *order);
        verbs.into_iter().map(|(_, verb)| verb).collect()
    }

    fn command_verb(&self, command: Command) -> Verb {
        let (name, does, ..) = command.words();
        let folder = |dir: std::path::PathBuf| Verb::new(n("OPEN"), Does::Do(Action::OpenFolder(dir)));
        let own = |verb: Verb| verb.tip(t(does));
        match command {
            Command::Play => own(Verb::new(name, Does::Do(Action::Play))).unless(self.no_start()),
            Command::Surprise => own(Verb::new(n("QUICK BATTLE"), Does::Do(Action::Maps(maps::Action::Surprise))))
                // (Opened, the box has the maps looked for: until they are there, there is none to draw from.)
                .unless(self.no_start().or_else(|| (self.maps.loaded_for.is_none() || self.maps.catalogue.entries.is_empty() && self.maps.busy()).then(|| t("Looking for installed maps…")))),
            Command::Music => Verb::new(if self.config.audio.launcher_music { n("TURN OFF") } else { n("TURN ON") }, Does::Command(command)).stays(),
            Command::LoadOrder => Verb::new(n("OPEN"), Does::Command(command)),
            Command::ModsOff => own(Verb::new(n("TURN OFF"), Does::Command(command))).unless(self.game_running().then(|| t("The game is running."))),
            Command::WithoutMods => own(Verb::new(n("PLAY"), Does::Do(Action::PlayWith(args(&["--no-mods"]))))).unless(self.no_start()),
            Command::SafeGraphics => own(Verb::new(n("PLAY"), Does::Do(Action::PlayWith(args(&["--safe-graphics"]))))).unless(self.no_start()),
            Command::UpdateMods => own(Verb::new(name, Does::Do(Action::UpdateAll))).unless(self.downloads_wait()),
            Command::ModFolders | Command::Shortcuts | Command::WhatsNew => Verb::new(n("OPEN"), Does::Command(command)),
            Command::InstallMod => own(Verb::new(name, Does::Do(Action::BrowsePackage))).unless(self.maps.importing().then(|| t("Wait for the maps being imported"))),
            Command::ImportMaps => own(Verb::new(name, Does::Do(Action::Maps(maps::Action::Browse)))).unless(self.map_import_blocked()),
            Command::NewMap => own(Verb::new(n("OPEN"), Does::Do(Action::Maps(maps::Action::New)))).unless(self.no_start()),
            Command::SupremeCommander => Verb::new(n("OPEN"), Does::Do(Action::SupcomOpen(crate::supcom::Tab::Maps))),
            Command::ImportSkin => own(Verb::new(name, Does::Command(command))).unless(self.skins.busy().then(|| t("Wait for the skin being read or saved."))),
            Command::NewSkin => own(Verb::new(n("OPEN"), Does::Command(command))).unless(self.skins.busy().then(|| t("Wait for the skin being read or saved."))),
            Command::CheckForUpdates => own(Verb::new(n("CHECK NOW"), Does::Command(command))),
            Command::Benchmark => own(Verb::new(name, Does::Do(Action::Benchmark))).unless(self.no_start()),
            Command::QuickRun => own(Verb::new(name, Does::Do(Action::QuickBenchmark))).unless(self.no_start()),
            Command::CopySystemInfo => own(Verb::new(n("COPY IT"), Does::Command(command))),
            Command::ReportProblem => own(Verb::new(n("OPEN"), Does::Do(Action::OpenUrl(format!("{PROJECT_URL}/issues/new"))))),
            Command::Credits => own(Verb::new(n("WATCH"), Does::Do(Action::PlayWith(args(&["--open", "credits"]))))).unless(self.no_start()),
            Command::Records => own(Verb::new(n("OPEN"), Does::Do(Action::PlayWith(args(&["--skip-intro", "--open", "records"]))))).unless(self.no_start()),
            Command::SavesFolder => folder(self.battles.saves_dir.clone()),
            Command::ReplaysFolder => folder(self.battles.replays_dir.clone()),
            Command::PicturesFolder => folder(self.battles.pictures_dir.clone()),
            Command::SkinsFolder => folder(self.store.dir().join("skins")),
            Command::ProfileFolder => folder(self.commander_dir()),
        }
    }

    /// Does what a verb comes to.
    pub(super) fn do_it(&mut self, ctx: &Context, does: Does) {
        match does {
            Does::Do(action) => self.push(action),
            Does::Way(way) => self.take_way(way),
            Does::Battle(record, how) => self.open_battle(record, how),
            Does::Go(place) => self.go_to(place, ""),
            Does::Search(Page::Settings, text) => {
                self.open_page(Page::Settings);
                self.settings_view.set_search(&text);
            }
            Does::Search(page, text) => self.go_to(Place::Library(page), &text),
            Does::Setting(category, name) => {
                self.open_page(Page::Settings);
                self.settings_view.open(category);
                self.settings_view.set_search(&name);
            }
            Does::SwitchTo(id) => {
                self.switch_profile(&id);
            }
            Does::RemoveSkin(id) => {
                self.open_page(Page::Skins);
                self.skins.ask = Some(crate::skins::Ask::Delete(id));
            }
            Does::Command(command) => match command {
                Command::Music => self.config.audio.launcher_music = !self.config.audio.launcher_music,
                Command::LoadOrder => self.show_load_order(),
                Command::ModsOff => {
                    let before = self.config.mods.enabled.clone();
                    self.notify_with(t("Every mod is off"), WARN, n("UNDO"), Action::UseModOrder(before));
                    self.push(Action::UseModOrder(Vec::new()));
                }
                Command::ModFolders => self.show_mod_folders = true,
                Command::CopySystemInfo => {
                    let report = self.system_report(super::super::about::computer(ctx));
                    self.push(Action::Copy(report));
                }
                Command::Shortcuts => self.show_shortcuts = true,
                Command::WhatsNew => self.open_whats_new(),
                Command::ImportSkin => {
                    self.open_page(Page::Skins);
                    self.push(Action::BrowseSkin);
                }
                Command::NewSkin => {
                    self.open_page(Page::Skins);
                    self.push(Action::NewSkin);
                }
                Command::CheckForUpdates => {
                    self.open_page(Page::About);
                    self.push(Action::CheckUpdates);
                }
                _ => {}
            },
        }
        ctx.request_repaint();
    }
}

/// The settings, by their names and by all that is said of them.
fn settings_found(sought: &Sought, settings: &[Setting]) -> Group {
    let mut pile = Pile::default();
    for (place, setting) in settings.iter().enumerate() {
        let category = setting.category.label();
        let known = format!("{} {category} {}", setting.words, t(category));
        pile.add(What::Setting(setting.category, setting.name.clone()), sought.answer(&[&setting.name], &known, |wish| wish == Wish::Open), 0, place);
    }
    pile.group(n("SETTINGS"))
}
