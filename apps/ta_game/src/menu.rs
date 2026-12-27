//! Front end: the title menu, its plates on the wall under the game's name (or over the film, or a
//! battle: MENU BACKDROP), and the pages it leads to.

use egui::{Align2, Color32, CornerRadius, Margin, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use ta_ui::i18n::{n, t, tf};
use ta_ui::panel::{self, Exit, Panel};
use ta_ui::scroll::{self, Behind};
use ta_ui::sound::{self, UiSound};
use ta_ui::steel::Lamp;
use ta_ui::title;
use ta_ui::widgets::{self as w, ActionButton, ListLook};

use crate::setup::{Assets, Controller, GameSetup, REBORN_AI, SlotSetup};
use crate::theme::*;

mod medals;
mod record_prompt;
pub(crate) mod rules;
pub(crate) mod scenarios;
mod skirmish;
mod way_back;

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::assets as test_assets;

pub use record_prompt::installed_now;
pub(crate) use rules::{ModPreset, mutator_tags, read_mod_presets};
pub(crate) use skirmish::{free_marker, marker, on_the_wall, spanning_tree, you_label};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Title,
    Tutorial,
    Conquest,
    Skirmish,
    Scenarios,
    Campaign,
    Multiplayer,
    Lobby,
    Records,
    Credits,
    /// The unit encyclopaedia.
    Units,
    /// The Galactic War: the TA universe's story as a timeline.
    Timeline,
}

impl Page {
    /// How deep in the menus the page is: going to a shallower one is going back.
    fn depth(self) -> u8 {
        match self {
            Page::Title => 0,
            Page::Lobby => 2,
            _ => 1,
        }
    }
}

/// What the title menu lists: its few main entries, or one of its two groups in their place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TitleMenu {
    #[default]
    Main,
    /// Playing alone: a skirmish, the campaigns, Conquest, the scenarios, the tutorial and the
    /// saved games.
    SinglePlayer,
    /// The units, the galactic war, replays, the map editor, the credits and the intro.
    Extras,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SlotKind {
    Closed,
    Human,
    AiEasy,
    AiNormal,
    AiHard,
    /// A computer player a mod brings (the seat's `computer` says which).
    ModAi,
}

impl SlotKind {
    /// Its name in `skirmish.toml`.
    fn key(self) -> &'static str {
        match self {
            SlotKind::Closed => "closed",
            SlotKind::Human => "player",
            SlotKind::AiEasy => "easy",
            SlotKind::AiNormal => "normal",
            SlotKind::AiHard => "hard",
            SlotKind::ModAi => "mod",
        }
    }

    fn from_key(key: &str) -> Option<SlotKind> {
        [SlotKind::Closed, SlotKind::Human, SlotKind::AiEasy, SlotKind::AiNormal, SlotKind::AiHard, SlotKind::ModAi].into_iter().find(|k| k.key() == key)
    }

    /// Who plays the seat, as its drop-down names them: TA Reborn's own computer player is
    /// "Reborn AI" (its difficulty is chosen under it); a mod's goes by its own name, [`Slot::label`].
    fn label(self) -> &'static str {
        match self {
            SlotKind::Closed => t("Closed"),
            SlotKind::Human => t("You"),
            SlotKind::AiEasy | SlotKind::AiNormal | SlotKind::AiHard => t(REBORN_AI),
            SlotKind::ModAi => t("Computer"),
        }
    }

    /// A computer player's difficulty (none: the player's seat, or a closed one).
    fn difficulty(self) -> Option<ta_ai::Difficulty> {
        match self {
            SlotKind::AiEasy => Some(ta_ai::Difficulty::Easy),
            SlotKind::AiNormal => Some(ta_ai::Difficulty::Normal),
            SlotKind::AiHard => Some(ta_ai::Difficulty::Hard),
            SlotKind::Closed | SlotKind::Human | SlotKind::ModAi => None,
        }
    }

    /// A computer's seat: TA Reborn's own at a level, or a mod's computer player.
    fn is_computer(self) -> bool {
        matches!(self, SlotKind::AiEasy | SlotKind::AiNormal | SlotKind::AiHard | SlotKind::ModAi)
    }

    fn computer(difficulty: ta_ai::Difficulty) -> SlotKind {
        match difficulty {
            ta_ai::Difficulty::Easy => SlotKind::AiEasy,
            ta_ai::Difficulty::Normal => SlotKind::AiNormal,
            ta_ai::Difficulty::Hard => SlotKind::AiHard,
        }
    }
}

struct Slot {
    kind: SlotKind,
    side: usize,
    color: u8,
    team: u8,
    /// How its computer player plays (a computer's seat).
    persona: ta_ai::Persona,
    /// Its computer player's bonus (a computer's seat).
    bonus: ta_sim::AiBonus,
    /// The mod's computer player playing it (a seat of the kind `ModAi`): which, and the choices
    /// made for its options (its bonus is the seat's).
    computer: Option<crate::setup::ModComputer>,
    /// The start the player chose for it on the skirmish's map (its index among the map's
    /// starts); none: dealt as the others are ([`crate::setup::pin_starts`]).
    start: Option<usize>,
}

impl Slot {
    /// Who plays it, as its drop-down names them: a mod's computer player by its name.
    fn label(&self) -> String {
        match (&self.computer, self.kind) {
            (Some(m), SlotKind::ModAi) => ta_ui::i18n::td(&m.name).to_string(),
            _ => self.kind.label().to_string(),
        }
    }

    /// Whether `offered` plays it.
    fn played_by(&self, offered: &crate::mod_ai::Offered) -> bool {
        self.kind == SlotKind::ModAi && self.computer.as_ref().is_some_and(|m| offered.is(m))
    }
}

/// Gives every open seat of `seats` a colour of its own: two players of one colour cannot be
/// told apart. A seat sharing its colour with an open seat before it takes the next free one;
/// `opened`, a seat just opened from its drop-down, is the one to move when it clashes, whatever
/// its place, so that the seats already playing keep their colours. (A closed seat keeps the
/// colour it had while another took it; opening it, or a map with more starts bringing a seat
/// back into view, gave two players one colour.)
fn settle_colours(seats: &mut [Slot], opened: Option<usize>) {
    let mut order: Vec<usize> = (0..seats.len()).filter(|&i| Some(i) != opened).collect();
    order.extend(opened.filter(|&n| n < seats.len()));
    let mut settled: Vec<usize> = Vec::new();
    for i in order {
        if seats[i].kind == SlotKind::Closed {
            continue;
        }
        if settled.iter().any(|&k| seats[k].color == seats[i].color) {
            let taken: Vec<u8> = seats.iter().enumerate().filter(|&(j, s)| j != i && s.kind != SlotKind::Closed).map(|(_, s)| s.color).collect();
            seats[i].color = crate::palette::next_free_colour(seats[i].color, |c| taken.contains(&c));
        }
        settled.push(i);
    }
}

/// The skirmish last set up, kept beside the settings (`Menu::keep_skirmish`).
const KEPT_SKIRMISH: &str = "skirmish.toml";

#[derive(serde::Serialize, serde::Deserialize, Default)]
#[serde(default)]
struct KeptSkirmish {
    map: String,
    slots: Vec<KeptSlot>,
    rules: Option<ta_sim::GameRules>,
    /// How its units move was chosen for it, other than the settings had it: else it goes by the settings of the day it is
    /// fought again. (Kept before there was the setting: chosen where it was TA's movement.)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    own_movement: Option<bool>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct KeptSlot {
    kind: String,
    /// The side's key (ARM, CORE, a mod's).
    side: String,
    color: u8,
    team: u8,
    /// A computer player's persona (`ta_ai::Persona::key`; kept before personas: none, Balanced).
    #[serde(default)]
    persona: String,
    /// A computer player's bonus, in percent (0, 25, 50 or 100; kept before bonuses, or any
    /// other number: none).
    #[serde(default)]
    bonus: u8,
    /// A mod's computer player (the kind `mod`): its mod's id, its own id among the mod's and the
    /// choices made for its options, by the option's id.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    mod_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    computer: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    options: Vec<(String, String)>,
    /// The start chosen for it on the map (none: dealt).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    start: Option<usize>,
}

// (One action a frame at most: the size difference between its variants costs nothing.)
#[allow(clippy::large_enum_variant)]
pub enum MenuAction {
    None,
    Start(GameSetup),
    PlayIntro,
    Quit,
    /// Play (Some) or stop (None) a briefing narration.
    Narrate(Option<String>),
    /// A multiplayer game starts with this lockstep session.
    StartNet(GameSetup, ta_net::Session),
    /// Continue a saved game or watch a replay.
    Play(crate::replay::Record),
    /// Turn these mods on (and only these, in this order), and start the game again on the
    /// saved game or replay at `path` (`replay`: to watch).
    RestartWithMods { path: std::path::PathBuf, replay: bool, order: Vec<String> },
    /// Open the launcher's Mods page on this mod (one a record needs that is not installed).
    GetModInLauncher(String),
    /// Turn these mods on (and only these, in this order), and start the game again joining the
    /// multiplayer game at `address` (with its `password`): the host's mods.
    RestartToJoin { address: String, password: String, order: Vec<String> },
    /// Open the options panel.
    Options,
    /// Play a tutorial lesson.
    StartTutorial(usize),
    /// Open the map editor.
    Editor,
    /// The encyclopaedia's showroom: show this unit (a type's name) in this world (map) at
    /// these hours of the day, doing this.
    Show { unit: String, map: String, hours: f32, act: crate::showroom::Act },
    /// The Units page closed: back to the battle behind the menu.
    LeaveShowroom,
    /// A wallpaper of the unit on show, this size, its words on it or not.
    Wallpaper { width: u32, height: u32, words: bool },
    /// Open or close the jukebox.
    Jukebox,
    /// The film behind the title menu plays on its own, the menu stepped aside.
    Watch,
}

/// How far in from the left the hints stand in the bars under a film.
const HINT_LEFT: f32 = 64.0;

/// The scale the menus are drawn at in a window of `size` points, for the player's own INTERFACE
/// SCALE. They are composed for a window 1080 points tall: a taller one (1440 or 2160 lines at the
/// screen's own scale) shows them as much larger, at most twice, so that the title and its menu,
/// the film's subject and every page stand in it as they do in one of 1080. A larger scale of the
/// player's own counts as it is; under 100% it makes them that much smaller.
pub fn menus_scale(size: egui::Vec2, player: f32) -> f32 {
    // (Not in a window too narrow for the pages at that size.)
    let tall = (size.y / 1080.0).min(size.x / 1440.0).clamp(1.0, 2.0);
    if player < 1.0 { player * tall } else { player.max(tall) }
}

/// The name taken from the sky of the loading screen the game started under, on its way to its place
/// on the title screen ([`title::between`]), and the menu coming in after it.
struct Landing {
    sky: ta_ui::loading::opening::Sky,
    /// How long it has been on its way (seconds), as of which frame.
    since: f32,
    frame: Option<u64>,
}

impl Landing {
    /// How long the title screen takes to be all there (seconds); its entries begin to build up so long
    /// before the name is in its place.
    const WHOLE: f32 = 0.9;
    const ENTRIES: f32 = title::FLIGHT * 0.7;

    /// On to the frame `ctx` is at. (A slow one, the first after a load above all, is not all counted:
    /// the name does not jump.)
    fn step(&mut self, ctx: &egui::Context) {
        let frame = ctx.cumulative_frame_nr();
        if self.frame.is_some_and(|f| f != frame) {
            self.since += ctx.input(|i| i.unstable_dt).clamp(0.0, 0.05);
        }
        self.frame = Some(frame);
        ctx.request_repaint();
    }

    /// How much of what the menu's plates hang in, and of its foot, is there (0..1).
    fn settled(&self) -> f32 {
        ta_ui::motion::smooth(self.since / Self::WHOLE)
    }
}

/// How long each of the title menu's plates comes in after the one before it (seconds).
const ENTRY_STAGGER: f32 = 0.035;

/// What the title says over its plates: a name in capitals, and a line about it.
type Said = (String, String);

/// The title menu's plates as they are laid out: each comes in a moment after the one before it,
/// and answers once it is half there ([`Self::entry`]).
struct MenuItems {
    since: f64,
    layout: title::Layout,
    /// This list has only just come in the place of another: a click of the pointer now is the second of a
    /// double one, meant for the plate that stood there.
    turned: bool,
    count: usize,
    /// Where the arrow keys start, and a gamepad: the way back into the war, else the first plate.
    first: Option<Response>,
    /// What is said of the plate under the pointer, and of the one with the keyboard's focus (its place).
    pointed: Option<Said>,
    focused: Option<(usize, Said)>,
}

impl MenuItems {
    fn new(layout: title::Layout, since: f64, turned: bool) -> MenuItems {
        MenuItems { since, layout, turned, count: 0, first: None, pointed: None, focused: None }
    }

    /// The next plate (the place among them it has, and where it stands), `add`ed as it comes in. Until it
    /// is half there it takes no click and no key: what was clicked was the bare wall it comes up on, or
    /// the sky, on the way out of a loading screen, and it quit the game or began a battle.
    fn entry(&mut self, ui: &mut Ui, add: impl FnOnce(&mut Ui, usize, Rect) -> Response) -> Response {
        let ctx = ui.ctx().clone();
        let (since, count) = (self.since, self.count);
        self.count += 1;
        let place = self.layout.entries[count.min(title::ENTRIES - 1)];
        let add = move |ui: &mut Ui| add(ui, count, place);
        let gone_by = ctx.input(|i| i.time) - f64::from(count as f32 * ENTRY_STAGGER);
        let there = ta_ui::motion::reduced(&ctx) || ta_ui::motion::out_cubic(ta_ui::motion::progress(gone_by, since, panel::PAGE_TIME)) >= 0.5;
        if there && !(self.turned && ctx.input(|i| i.pointer.any_click())) {
            return panel::stagger(ui, since, count, ENTRY_STAGGER, egui::Vec2::ZERO, add);
        }
        // (Nor is anything heard of it.)
        let heard = sound::take(&ctx);
        let response = panel::stagger(ui, since, count, ENTRY_STAGGER, egui::Vec2::ZERO, add);
        sound::take(&ctx);
        if let Some(heard) = heard {
            sound::play(&ctx, heard);
        }
        ui.interact(response.rect, ui.id().with(("not there yet", count)), Sense::CLICK);
        ta_ui::fresh::answer(response, true)
    }

    /// A plate, and what is `said` of it over them all while it is the one looked at.
    fn plate(&mut self, ui: &mut Ui, label: &str, said: (&str, &str), enabled: bool, lamps: title::Lamps) -> Response {
        let place = self.count;
        let response = self.entry(ui, |ui, k, at| title::entry(ui, k, at, label, enabled, lamps));
        if !label.is_empty() {
            let (name, line) = said;
            let words = || (name.to_owned(), line.to_owned());
            if response.hovered() {
                self.pointed = Some(words());
            }
            if response.has_focus() {
                self.focused = Some((place, words()));
            }
            // (A screen reader hears it with the plate's own word.)
            let more = if name == t(label) { line.to_owned() } else { format!("{name} · {line}") };
            if !line.is_empty() {
                ui.ctx().accesskit_node_builder(response.id, |node| node.set_description(more));
            }
        }
        if enabled && !label.is_empty() && self.first.is_none() {
            self.first = Some(response.clone());
        }
        response
    }

    fn menu_item(&mut self, ui: &mut Ui, label: &str, detail: Option<&str>, enabled: bool) -> Response {
        self.menu_item_beacon(ui, label, detail, enabled, false)
    }

    /// [`Self::menu_item`], its lamps breathing as the place to start when `beacon`.
    fn menu_item_beacon(&mut self, ui: &mut Ui, label: &str, detail: Option<&str>, enabled: bool, beacon: bool) -> Response {
        self.plate(ui, label, (t(label), detail.unwrap_or_default()), enabled, if beacon { title::Lamps::Beacon } else { title::Lamps::None })
    }

    /// The way back into the war, its lamps alight (`None`: a dark plate in its place, while it is not
    /// known what it leads to).
    fn way_back(&mut self, ui: &mut Ui, back: Option<&way_back::WayBack>) -> Response {
        let Some(back) = back else { return self.plate(ui, "", ("", ""), false, title::Lamps::None) };
        let response = self.plate(ui, back.label, (&back.name, &back.line), true, title::Lamps::Lit);
        self.first = Some(response.clone());
        response
    }

    /// Out of a group, back to the main plates.
    fn back(&mut self, ui: &mut Ui) -> Response {
        let (foot, scale) = (self.layout.foot, self.layout.scale);
        self.entry(ui, |ui, _, _| title::back(ui, foot, scale))
    }
}

/// `ui`'s painter, `by` as strong.
fn faded(ui: &Ui, by: f32) -> egui::Painter {
    let mut painter = ui.painter().clone();
    painter.multiply_opacity(by);
    painter
}

pub struct Menu {
    pub page: Page,
    pub campaign: crate::campaign::CampaignPage,
    pub conquest: crate::conquest_ui::ConquestPage,
    pub connect: crate::lobby::ConnectForm,
    pub lobby: Option<crate::lobby::NetLobby>,
    /// Saved games and replays on disk (refreshed when the page opens).
    records: Vec<(std::path::PathBuf, crate::replay::RecordSummary)>,
    records_loading: Option<std::sync::mpsc::Receiver<(Vec<(std::path::PathBuf, crate::replay::RecordSummary)>, Vec<ta_config::records::RecordMod>)>>,
    record_loading: Option<std::sync::mpsc::Receiver<(std::path::PathBuf, anyhow::Result<crate::replay::Record>, Vec<ta_config::records::RecordMod>)>>,
    pub record_error: Option<String>,
    /// A record made with other mods or game data, asked about before it is opened.
    pub record_prompt: Option<record_prompt::RecordPrompt>,
    /// Something that went wrong out of sight (a replay not kept, progress or settings not
    /// saved, the map editor or a scenario not starting): a dialog's title and words.
    pub failure: Option<(&'static str, String)>,
    /// The files of the scenarios folder that could not be read, and why.
    scenarios_unread: Vec<(String, String)>,
    /// The scenarios (read again when their page opens), the one picked and the difficulty.
    scenarios: Vec<crate::scenario::Entry>,
    scenario_selected: usize,
    scenario_difficulty: ta_ai::Difficulty,
    selected_map: usize,
    /// The maps the list shows: words, origins, order.
    map_choice: crate::map_list::Choice,
    slots: Vec<Slot>,
    /// The map the seats' chosen starts are on (chosen on another, they are dealt again).
    starts_map: String,
    /// The skirmish's rules are open in their dialog.
    rules_open: bool,
    /// The dialog of the maps, while the skirmish's is being chosen.
    choosing: Option<crate::map_dialog::Choosing>,
    seed: u64,
    pub rules: ta_sim::GameRules,
    /// What the rules are in a new skirmish, with what the settings give of them ([`crate::setup::new_rules`]).
    usual: ta_sim::GameRules,
    /// The newest saved game, for "Continue": its file, when it was written, and its title
    /// (re-read only when a newer file appears).
    latest_save: Option<(std::path::PathBuf, std::time::SystemTime, crate::replay::SaveCard)>,
    /// The saves have been looked at once: with no `latest_save`, there is none.
    saves_known: bool,
    /// The map of the skirmish last fought, as it was kept (`skirmish.toml`).
    fought: Option<String>,
    /// When the saves folder was last looked at.
    saves_checked: Option<std::time::Instant>,
    latest_cache: crate::replay::LatestSaveCache,
    #[allow(clippy::type_complexity)]
    latest_loading: Option<std::sync::mpsc::Receiver<(Option<(std::path::PathBuf, std::time::SystemTime, crate::replay::SaveCard)>, crate::replay::LatestSaveCache)>>,
    /// A record whose delete button was clicked once (the second click deletes it).
    delete_armed: Option<std::path::PathBuf>,
    /// The page drawn last (a new one slides in from the side the player went).
    shown: Page,
    /// A page has just come into view: its list scrolls to the entry chosen (once).
    reveal: bool,
    /// The title menu: the frame it was last drawn (none: its plates are to come in afresh), and
    /// when it came into view (they come in from then).
    title_pass: Option<u64>,
    title_since: f64,
    /// What the title menu lists.
    pub title_menu: TitleMenu,
    /// Which of its plates had the keyboard's focus last frame, and whether the focus moved last (else
    /// the pointer did): which of the two the title speaks of.
    title_keys: (Option<usize>, bool),
    /// The menus stand on the wall (`MenuBackdrop::Wall`), not over a picture: said each frame.
    pub wall: bool,
    /// A menu theme's own pictures stand behind the menus: said each frame.
    pub themed: bool,
    /// The page now stands on the wall, which covers whatever the menus stand on: the skirmish's, drawn this frame.
    pub walled: bool,
    /// Saved games or replays: which the records page lists.
    records_kind: crate::replay::RecordKind,
    /// The page the records page goes back to: the one it was opened from.
    records_back: Page,
    /// A gamepad is in use (the title's footer says how it works the menus).
    pub pad: bool,
    /// The records page's search (by name or map) and its list's order.
    records_filter: String,
    records_sort: RecordSort,
    /// DELETE ALL clicked: the files it would remove (those shown), while it asks.
    delete_all_asked: Option<Vec<std::path::PathBuf>>,
    /// What the credits' film shows over the picture this frame (`credits_show.rs`), when it plays.
    pub credits: Option<crate::credits_show::Showing>,
    /// FROM THE TOP clicked: the film starts again (the app takes it); and the right arrow pressed:
    /// it goes on to the next act.
    pub credits_restart: bool,
    pub credits_skip: bool,
    /// TA Reborn's closing words, which the film shows over its emblem.
    pub credits_disclaimer: Option<String>,
    /// The unit encyclopaedia.
    pub encyclopaedia: crate::encyclopaedia::Encyclopaedia,
    /// Units' portraits for the pages (the Archives', Conquest's veterans).
    pub portraits: crate::encyclopaedia::Portraits,
    /// The timeline of the TA universe.
    timeline: crate::timeline::Timeline,
    /// What the film behind the menu shows this frame (`backdrop.rs`), when one plays.
    pub film: Option<crate::backdrop::Showing>,
    /// How far the title screen is in (0..1): back from a page, its logo, menu and foot come in as
    /// the page goes.
    title_fade: f32,
    /// The name coming in from the loading screen's sky.
    landing: Option<Landing>,
}

/// The black bars the film plays between on its own (2.39:1, none in a window as wide), coming in
/// from the window's edges as it steps forward (`watch`, 0..1; with reduced motion, fading in).
fn film_bars(ui: &Ui, screen: Rect, watch: f32) {
    let full = ((screen.height() - screen.width() / 2.39) / 2.0).max(0.0);
    if full < 1.0 {
        return;
    }
    let ease = egui::emath::easing::cubic_in_out(watch.clamp(0.0, 1.0));
    let still = ta_ui::motion::still(ui.ctx());
    let (height, alpha) = if still { (full, ease) } else { (full * ease, 1.0) };
    let black = Color32::from_black_alpha((alpha * 255.0).round() as u8);
    let painter = ui.painter();
    painter.rect_filled(Rect::from_min_max(screen.min, pos2(screen.max.x, screen.min.y + height)), 0.0, black);
    painter.rect_filled(Rect::from_min_max(pos2(screen.min.x, screen.max.y - height), screen.max), 0.0, black);
}

/// The film's caption on the right, its last line ending at `foot`: the world's name in cream capitals,
/// a rule before it, over the moment, rising a little as it fades in (`alpha`).
fn film_caption(ui: &Ui, screen: Rect, world: &str, moment: &str, alpha: f32, foot: f32) {
    let still = ta_ui::motion::still(ui.ctx());
    let mut painter = ui.painter().clone();
    painter.multiply_opacity(alpha.clamp(0.0, 1.0));
    let name = w::galley(ui, RichText::new(world.to_uppercase()).font(display(15.0)));
    let line = w::galley(ui, RichText::new(moment).font(body(13.5)));
    let right = screen.max.x - 26.0;
    let rise = if still { 0.0 } else { (1.0 - alpha) * 6.0 };
    let foot = foot + rise;
    let line_at = pos2((right - line.size().x).round(), (foot - line.size().y).round());
    let name_at = pos2((right - name.size().x).round(), (line_at.y - name.size().y - 1.0).round());
    let rule_at = pos2(name_at.x - 38.0, name_at.y + name.size().y * 0.5 - 1.5).round();
    let rule = Rect::from_min_size(rule_at, vec2(28.0, 3.0));
    painter.rect_filled(rule.expand(1.0), CornerRadius::ZERO, ta_ui::metal::STEEL_EDGE);
    painter.add(ta_ui::metal::vgrad(rule, CREAM, CREAM_DIM));
    ta_ui::metal::outlined(&painter, name_at, name, CREAM);
    ta_ui::metal::outlined(&painter, line_at, line, TEXT);
}

/// While the film plays on its own, at first: how to bring the menu back (or, with none under it, how to
/// leave: `leaves`), in the bar over the picture's foot, on the left.
fn film_hint(ui: &Ui, screen: Rect, leaves: bool, alpha: f32) {
    let words = if leaves { t("Esc or a click goes back to the launcher") } else { t("Any key, click or move brings the menu back") };
    film_hint_with(ui, screen, words, alpha);
}

/// A hint in the bar over the picture's foot, on the left.
fn film_hint_with(ui: &Ui, screen: Rect, words: &str, alpha: f32) {
    let mut painter = ui.painter().clone();
    painter.multiply_opacity(alpha.clamp(0.0, 1.0));
    let text = w::galley(ui, RichText::new(words).font(body(12.5)));
    let at = pos2(screen.min.x + HINT_LEFT, (screen.max.y - 30.0 - text.size().y).round());
    ta_ui::metal::outlined(&painter, at, text, STEEL);
}

/// What the title's foot says of the mods that are on, `names` as they load, in the player's
/// language: all of them where that `fits`, else the first ones and how many more there are,
/// else only how many are on.
fn mods_line(names: &[&str], fits: impl Fn(&str) -> bool) -> String {
    let count = names.len();
    let all = match names {
        [name] => tf("1 mod on: {name}", &[("name", name)]),
        _ => tf("{n} mods on: {names}", &[("n", &count), ("names", &names.join(", "))]),
    };
    if fits(&all) {
        return all;
    }
    let first = |shown: usize| tf("{n} mods on: {names} and {more} more", &[("n", &count), ("names", &names[..shown].join(", ")), ("more", &(count - shown))]);
    (1..count).map(first).take_while(|words| fits(words)).last()
        .unwrap_or_else(|| if count == 1 { t("1 mod on").to_string() } else { tf("{n} mods on", &[("n", &count)]) })
}

/// The line in the middle of the title's foot: the version and the build it is, and the mods that are on, round `middle`
/// where the `room` lets it be, as much of it as there is room for (the build goes first, then the mods' names).
fn foot_line(ui: &mut Ui, room: Rect, middle: f32, scale: f32, opacity: f32) {
    const APART: f32 = 18.0;
    const NEAR: f32 = 7.0;
    let font = body((14.0 * scale).max(11.5));
    let set = |words: &str| w::galley(ui, RichText::new(words).font(font.clone()));
    let label = crate::version_label();
    let (version, build) = label.split_once(" (").map_or((label.as_str(), None), |(version, build)| (version, Some(build.trim_end_matches(')'))));
    let version = set(&tf("Version {version}", &[("version", &version)]));
    let problem = crate::mod_problem();
    let warning = problem.as_ref().map_or(0.0, |_| APART + w::tag_width(ui, t("MODS NOT LOADED")));
    let names: Vec<&str> = crate::mod_names().iter().map(|name| ta_ui::i18n::td(name)).collect();
    let all = if names.is_empty() { 0.0 } else { APART + set(&mods_line(&names, |_| true)).size().x };
    let build = build.map(&set).filter(|build| version.size().x + NEAR + build.size().x + all + warning <= room.width());
    let left = room.width() - version.size().x - build.as_ref().map_or(0.0, |build| NEAR + build.size().x) - warning - APART;
    let mods = (!names.is_empty()).then(|| set(&mods_line(&names, |words| set(words).size().x <= left))).filter(|mods| mods.size().x <= left);
    let wide = room.width() - left - APART + mods.as_ref().map_or(0.0, |mods| APART + mods.size().x);
    if wide > room.width() {
        return;
    }
    let about = t("The version of TA Reborn and the build it was made from: give both when reporting a problem");
    let mut x = (middle - wide * 0.5).clamp(room.min.x, room.max.x - wide);
    let painter = faded(ui, opacity);
    let pieces = [(Some(version), 0.0, STEEL, about.to_owned()), (build, NEAR, STEEL_DIM, about.to_owned()), (mods, APART, STEEL, names.join("\n"))];
    for (k, (words, before, colour, about)) in pieces.into_iter().enumerate() {
        let Some(words) = words else { continue };
        x += before;
        let rect = Rect::from_min_size(pos2(x, room.center().y - words.size().y * 0.5).round(), words.size());
        x += words.size().x;
        let response = ui.interact(rect, ui.id().with(("title's foot", k)), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, words.text()));
        ta_ui::metal::outlined(&painter, rect.min, words, colour);
        response.on_hover_text(about);
    }
    if let Some(problem) = problem {
        let rect = Rect::from_x_y_ranges(x + APART..=x + warning + 1.0, room.y_range());
        let mut place = ui.new_child(egui::UiBuilder::new().id_salt("mods not loaded").max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
        place.multiply_opacity(opacity);
        w::tag(&mut place, t("MODS NOT LOADED"), RED).on_hover_text(tf("The mods that are on could not be loaded together, so this is the original game: {problem}. Put it right in the launcher's load order.", &[("problem", &problem)]));
    }
}

/// The numerals of the acts.
fn roman(n: usize) -> String {
    const NUMERALS: [(usize, &str); 5] = [(10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")];
    let (mut n, mut out) = (n, String::new());
    for (value, text) in NUMERALS {
        while n >= value {
            out.push_str(text);
            n -= value;
        }
    }
    out
}

/// The card between acts, on the black: the act's number, the world's name in worn cream metal, the
/// moment under it.
fn chapter_card(ui: &Ui, screen: Rect, chapter: &crate::credits_show::Chapter) {
    let mut painter = ui.painter().clone();
    painter.multiply_opacity(chapter.alpha.clamp(0.0, 1.0));
    let still = ta_ui::motion::still(ui.ctx());
    let rise = if still { 0.0 } else { (1.0 - chapter.alpha) * 10.0 };
    let middle = screen.center().x;
    let top = screen.min.y + screen.height() * 0.4 + rise;
    let number = w::galley(ui, RichText::new(roman(chapter.number)).font(display(26.0)));
    let world = painter.layout_no_wrap(chapter.world.to_uppercase(), display(if screen.height() < 700.0 { 40.0 } else { 56.0 }), Color32::WHITE);
    let moment = w::galley(ui, RichText::new(t(chapter.moment)).font(body(18.0)));
    let number_at = pos2((middle - number.size().x / 2.0).round(), top.round());
    ta_ui::metal::outlined(&painter, number_at, number, CREAM);
    let rule = Rect::from_center_size(pos2(middle, top + 44.0), vec2(56.0, 3.0));
    painter.rect_filled(rule.expand(1.0), CornerRadius::ZERO, ta_ui::metal::STEEL_EDGE);
    painter.add(ta_ui::metal::vgrad(rule, CREAM, CREAM_DIM));
    let (name_top, name_foot) = ta_ui::metal::cap_band(&world);
    let at = pos2((middle - world.size().x / 2.0).round(), (top + 66.0 - name_top).round());
    let name_height = name_foot - name_top;
    ta_ui::metal::embossed(&painter, at, world, CREAM_BRIGHT);
    ta_ui::metal::outlined(&painter, pos2((middle - moment.size().x / 2.0).round(), (top + 66.0 + name_height + 24.0).round()), moment, TEXT);
}

/// TA Reborn's closing words over the finale's emblem: what it needs, and what it is not.
fn credits_disclaimer(ui: &Ui, screen: Rect, text: Option<&str>, alpha: f32) {
    let mut painter = ui.painter().clone();
    painter.multiply_opacity(alpha.clamp(0.0, 1.0));
    let width = (screen.width() - 160.0).clamp(320.0, 820.0);
    let first = painter.layout(t("TA Reborn needs your own copy of Total Annihilation to play.").to_string(), strong(24.0), CREAM_BRIGHT, width);
    let second = text.map(|text| painter.layout(text.to_string(), body(18.5), TEXT_BRIGHT, width));
    let height = first.size().y + second.as_ref().map_or(0.0, |s| s.size().y + 8.0);
    let top = screen.max.y - 84.0 - height;
    let panel = Rect::from_min_size(pos2(screen.center().x - width / 2.0 - 26.0, top - 16.0), vec2(width + 52.0, height + 32.0));
    painter.add(panel::scrim(panel));
    let first_height = first.size().y;
    painter.galley(pos2(screen.center().x - first.size().x / 2.0, top), first, CREAM_BRIGHT);
    if let Some(second) = second {
        painter.galley(pos2(screen.center().x - second.size().x / 2.0, top + first_height + 8.0), second, TEXT_BRIGHT);
    }
}

/// TA's own last word, on the black at the end.
fn credits_last_word(ui: &Ui, screen: Rect, alpha: f32) {
    let mut painter = ui.painter().clone();
    painter.multiply_opacity(alpha.clamp(0.0, 1.0));
    let thanks = painter.layout_no_wrap(t("Thank you for playing.").to_string(), body(24.0), TEXT_BRIGHT);
    let nice = painter.layout_no_wrap(t("Have a nice day.").to_string(), strong(18.0), CREAM);
    let top = screen.center().y - 34.0;
    let thanks_height = thanks.size().y;
    painter.galley(pos2(screen.center().x - thanks.size().x / 2.0, top), thanks, TEXT_BRIGHT);
    painter.galley(pos2(screen.center().x - nice.size().x / 2.0, top + thanks_height + 12.0), nice, CREAM);
}

impl Menu {
    pub fn new(assets: &Assets) -> Menu {
        let default_map = assets.selectable_maps.iter().position(|m| m.name.eq_ignore_ascii_case("Painted Desert")).unwrap_or(0);
        Menu {
            page: Page::Title,
            campaign: Default::default(),
            conquest: crate::conquest_ui::ConquestPage::loaded(),
            connect: Default::default(),
            lobby: None,
            records: Vec::new(),
            records_loading: None,
            record_loading: None,
            record_error: None,
            record_prompt: None,
            failure: None,
            scenarios_unread: Vec::new(),
            scenarios: crate::scenario::catalogue(assets),
            scenario_selected: 0,
            scenario_difficulty: ta_ai::Difficulty::Normal,
            selected_map: default_map,
            map_choice: Default::default(),
            slots: vec![
                Slot { kind: SlotKind::Human, side: 0, color: 0, team: 0, persona: Default::default(), bonus: Default::default(), computer: None, start: None },
                Slot { kind: SlotKind::AiNormal, side: 1, color: 1, team: 1, persona: Default::default(), bonus: Default::default(), computer: None, start: None },
            ],
            starts_map: String::new(),
            rules_open: false,
            choosing: None,
            // A new series of games every session (the computer players draw from it).
            seed: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64),
            rules: Default::default(),
            usual: Default::default(),
            latest_save: None,
            saves_known: false,
            fought: None,
            saves_checked: None,
            latest_loading: None,
            latest_cache: Default::default(),
            delete_armed: None,
            shown: Page::Title,
            reveal: false,
            title_pass: None,
            title_since: 0.0,
            title_menu: TitleMenu::Main,
            title_keys: (None, false),
            wall: true,
            themed: false,
            walled: false,
            records_kind: crate::replay::RecordKind::Save,
            records_back: Page::Title,
            pad: false,
            records_filter: String::new(),
            records_sort: RecordSort::Newest,
            delete_all_asked: None,
            credits: None,
            credits_restart: false,
            credits_skip: false,
            credits_disclaimer: None,
            encyclopaedia: crate::encyclopaedia::Encyclopaedia::new(assets),
            portraits: Default::default(),
            timeline: Default::default(),
            film: None,
            title_fade: 1.0,
            landing: None,
        }
    }

    /// Looks for a newer saved game every few seconds (the folder listing only).
    fn refresh_latest_save(&mut self, assets: &Assets) {
        if let Some(receiver) = &self.latest_loading {
            match receiver.try_recv() {
                Ok((latest, cache)) => { self.latest_save = latest; self.latest_cache = cache; self.latest_loading = None; self.saves_known = true; }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => { self.latest_loading = None; self.saves_known = true; }
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
            }
        }
        if self.saves_checked.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(3)) {
            return;
        }
        self.saves_checked = Some(std::time::Instant::now());
        let (send, receive) = std::sync::mpsc::channel();
        let mut cache = std::mem::take(&mut self.latest_cache);
        let assets = assets.clone();
        self.latest_loading = Some(receive);
        std::thread::spawn(move || {
            let latest = crate::replay::Record::latest_save(&assets, &mut cache);
            let _ = send.send((latest, cache));
        });
    }

    fn records_page(&mut self, ui: &mut egui::Ui, assets: &Assets) -> MenuAction {
        let action = MenuAction::None;
        let ctx = ui.ctx().clone();
        let mut delete = None;
        let mut delete_all = None;
        let mut arm = None;
        let mut skirmish = false;
        let mut open = None;
        let saves = self.records.iter().filter(|(_, r)| r.kind == crate::replay::RecordKind::Save).count();
        let replays = self.records.len() - saves;
        let subtitle = tf("SAVED GAMES: {saves} · REPLAYS: {replays}", &[("saves", &saves), ("replays", &replays)]);
        let page = Panel::new("SAVED GAMES & REPLAYS").subtitle(&subtitle).width(860.0).exit(Exit::Back);
        let response = panel::page(&ctx, "records", page, |ui| {
            // Saved games or replays (the entry that opened the page picks which).
            ui.horizontal(|ui| {
                w::segmented(ui, &mut self.records_kind, &[(crate::replay::RecordKind::Save, "SAVED GAMES"), (crate::replay::RecordKind::Replay, "REPLAYS")]);
            });
            ui.add_space(8.0);
            if self.records_loading.is_some() {
                ui.label(t("Reading saved games and replays…"));
                panel::busy_bar(ui);
                return;
            }
            let kind = self.records_kind;
            if !self.records.iter().any(|(_, r)| r.kind == kind) {
                // None yet: what this list is for, and a way to start making some.
                let save = kind == crate::replay::RecordKind::Save;
                let bodies = [ta_ui::i18n::t("Save a battle from its pause menu to carry it on from here later."), ta_ui::i18n::t("Every battle you play is kept here as a replay: watch it again, and jump through it with the bar.")];
                let (heading, body_text) = if save { (ta_ui::i18n::t("NO SAVED GAMES YET"), bodies[0]) } else { (ta_ui::i18n::t("NO REPLAYS YET"), bodies[1]) };
                panel::well(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add_space(22.0);
                    ui.vertical_centered(|ui| {
                        let (emblem, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                        records_emblem(ui.painter(), emblem, save, STEEL_DIM);
                        ui.add_space(10.0);
                        ui.label(RichText::new(heading).font(strong(14.0)).color(STEEL));
                        // (A column of its own: a centred layout's maximum width is no cap.) As
                        // tall as the longer of the two kinds' sentences, so the page keeps its
                        // height when the kind is switched; its lines even.
                        let width = ui.available_width().min(560.0);
                        let text = |body: &str| RichText::new(body).color(STEEL_DIM);
                        let tallest = bodies.iter().map(|b| w::wrapped_galley(ui, text(b), width).size().y).fold(0.0, f32::max);
                        ui.allocate_ui_with_layout(vec2(width, tallest), egui::Layout::top_down(egui::Align::Center), |ui| {
                            ui.set_min_height(tallest);
                            w::balanced_label(ui, text(body_text));
                        });
                        ui.add_space(14.0);
                        let start = ui.add(ActionButton::secondary("START A SKIRMISH").min_width(210.0).height(34.0));
                        ta_ui::pad::main_control(&start);
                        skirmish |= start.clicked();
                    });
                    ui.add_space(22.0);
                });
                return;
            }
            // Those the search finds, in the order chosen; over them the search, the order
            // and DELETE ALL (those shown).
            let words = self.records_filter.trim().to_lowercase();
            let mut shown: Vec<usize> = self.records.iter().enumerate()
                .filter(|(_, (_, r))| r.kind == kind && (words.is_empty() || r.title.to_lowercase().contains(&words) || r.setup.map.to_lowercase().contains(&words)))
                .map(|(i, _)| i)
                .collect();
            match self.records_sort {
                // (As read.)
                RecordSort::Newest => {}
                RecordSort::Oldest => shown.reverse(),
                RecordSort::Longest => shown.sort_by_key(|&i| std::cmp::Reverse(self.records[i].1.end_tick)),
                RecordSort::Name => shown.sort_by_cached_key(|&i| self.records[i].1.title.to_lowercase()),
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let search = w::search_field(ui, &mut self.records_filter, t("Search by name or map…"), 300.0, None);
                let width = w::combo_width(ui, RecordSort::ALL.iter().map(|s| t(s.label())), 150.0);
                egui::ComboBox::from_id_salt("records_sort").selected_text(t(self.records_sort.label())).width(width).show_list(ui, |ui| {
                    for sort in RecordSort::ALL {
                        ui.selectable_value(&mut self.records_sort, sort, t(sort.label()));
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let hover = if words.is_empty() { t("Delete every one of them") } else { t("Delete every one the search finds") };
                    if ui.add_enabled(!shown.is_empty(), ActionButton::secondary("DELETE ALL").height(search.rect.height())).on_hover_text(hover).clicked() {
                        delete_all = Some(shown.iter().map(|&i| self.records[i].0.clone()).collect::<Vec<_>>());
                    }
                });
            });
            ui.add_space(8.0);
            if shown.is_empty() {
                ui.add(egui::Label::new(RichText::new(t("No battle matches. Try another word, or clear the search.")).color(STEEL)).wrap());
                ui.add_space(4.0);
                if ui.add(ActionButton::secondary("CLEAR")).clicked() {
                    self.records_filter.clear();
                }
                return;
            }
            // (As tall as the window lets it be, whatever the page's height was last frame: an
            // area's contents have that much room, and a list given what is left shrank with it.)
            let height = panel::fit_height(&ctx, 260.0, 160.0, 540.0);
            scroll::show(ui, egui::ScrollArea::vertical().max_height(height).min_scrolled_height(height), Behind::Plate, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for (k, &i) in shown.iter().enumerate() {
                    let (path, r) = &self.records[i];
                    let save = r.kind == crate::replay::RecordKind::Save;
                    let (autosave, title) = record_heading(path, save, &r.title);
                    let Some(verdict) = &r.verdict else { continue };
                    let (hash_matches, simulation_matches) = (verdict.data, verdict.simulation);
                    // (A saved game of another simulation cannot carry on; one of other data or
                    // mods is asked about as it is opened.)
                    let openable = !save || simulation_matches;
                    let compatible = !save || hash_matches && simulation_matches;
                    let approximate = !save && (!hash_matches || !simulation_matches
                        || r.metadata.as_ref().is_none_or(|m| m.engine_build != crate::version_label()));
                    // Its mods: which, when they are as they were; else what is not.
                    let mods_line = match &verdict.mods {
                        Some(check) if hash_matches => (!check.needed.is_empty()).then(|| ta_ui::record_mods::Line {
                            tone: ta_ui::record_mods::Tone::Fine,
                            text: tf("Mods: {mods}", &[("mods", &ta_ui::record_mods::names(&check.needed.iter().map(|(m, _)| m.clone()).collect::<Vec<_>>()))]),
                        }),
                        Some(check) => ta_ui::record_mods::summary(check),
                        None => None,
                    };
                    let armed = self.delete_armed.as_ref() == Some(path);
                    // (The rows come in one after another as the page does.)
                    panel::list_entry(ui, k, |ui| egui::Frame::new()
                        .fill(PANEL)
                        .stroke(Stroke::new(1.0, if armed { RED.gamma_multiply(0.6) } else { LINE }))
                        .inner_margin(Margin { left: 8, right: 10, top: 7, bottom: 7 })
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                record_picture(ui, assets, &r.setup.map, save, if compatible { 1.0 } else { 0.5 });
                                ui.add_space(4.0);
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(title).font(strong(15.0)).color(if compatible { TEXT_BRIGHT } else { STEEL }));
                                        // (The autosave tagged so: its title is the battle's alone.)
                                        if autosave {
                                            w::tag(ui, ta_ui::i18n::n("AUTOSAVE"), GREEN);
                                        }
                                    });
                                    let mut line = tf("{length} long · {age}", &[("length", &r.duration()), ("age", &format_age(r.saved_at))]);
                                    // (Its computer players' bonuses, where any had one.)
                                    if let Some(who) = r.setup.bonus_words() {
                                        line = format!("{line} · {}", tf("Computer bonus: {who}", &[("who", &who)]));
                                    }
                                    if !openable {
                                        // (Said below.)
                                    } else if approximate && (hash_matches || verdict.mods.is_none()) {
                                        line = format!("{line} · {}", t("Compatibility playback"));
                                    } else if !compatible && mods_line.as_ref().is_none_or(|l| l.tone == ta_ui::record_mods::Tone::Fine) {
                                        line = format!("{line} · {}", t("made with different game data or mods"));
                                    }
                                    ui.label(RichText::new(line).font(body(12.5)).color(STEEL));
                                    if !openable {
                                        ui.add(egui::Label::new(RichText::new(t("Made by an earlier version of the game: it no longer plays")).font(body(12.5)).color(WARN)).truncate());
                                    } else if let Some(mods) = &mods_line {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            if mods.tone != ta_ui::record_mods::Tone::Fine {
                                                let (rect, _) = ui.allocate_exact_size(vec2(10.0, 14.0), Sense::hover());
                                                ui.painter().add(ta_ui::metal::lamp(rect.center(), 3.5, mods.tone.color(), 1.0));
                                            }
                                            let color = if mods.tone == ta_ui::record_mods::Tone::Fine { STEEL_DIM } else { mods.tone.color() };
                                            ui.add(egui::Label::new(RichText::new(&mods.text).font(body(12.5)).color(color)).truncate());
                                        });
                                    }
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if armed {
                                        if ui.add(ActionButton::danger("DELETE")).on_hover_text(t("To the Recycle Bin, if this drive has one")).clicked() {
                                            delete = Some(path.clone());
                                        }
                                        // (Nor does the bin's double click take back what its first asked.)
                                        let fresh = ta_ui::fresh::just_up(ui.ctx(), egui::Id::new(("record_delete_asked", path)));
                                        if ui.add(ActionButton::primary("KEEP").answers(fresh)).clicked() {
                                            arm = Some(None);
                                        }
                                    } else {
                                        if w::icon_button(ui, w::Glyph::Trash, true).on_hover_text(ta_ui::i18n::t("Delete")).clicked() {
                                            arm = Some(Some(path.clone()));
                                        }
                                        let verb = if save { ta_ui::i18n::n("LOAD") } else { ta_ui::i18n::n("WATCH") };
                                        let button = if save { ActionButton::primary(verb) } else { ActionButton::secondary(verb) };
                                        let hover = if !hash_matches {
                                            t("Made with other mods or game data: you are told what that means before it opens")
                                        } else if approximate {
                                            t("Recorded with different game data or an older engine. AI, physics and outcomes may differ.")
                                        } else { "" };
                                        let opens = ui.add_enabled(openable && self.record_loading.is_none(), button.min_width(96.0).height(32.0));
                                        ta_ui::pad::main_control(&opens);
                                        if opens.on_disabled_hover_text(t("Made by an earlier version of the game: it no longer plays"))
                                            .on_hover_text(hover).clicked() {
                                            open = Some(path.clone());
                                        }
                                    }
                                });
                            });
                        }));
                }
            });
        });
        if response.exit {
            self.delete_armed = None;
            self.delete_all_asked = None;
            self.page = self.records_back;
        }
        if let Some(armed) = arm {
            self.delete_armed = armed;
        }
        if skirmish {
            sound::play(&ctx, UiSound::Skirmish);
            self.delete_armed = None;
            self.page = Page::Skirmish;
        }
        if let Some(path) = delete {
            self.recycle_records(&[path]);
        }
        if let Some(paths) = delete_all {
            self.delete_armed = None;
            self.delete_all_asked = Some(paths);
        }
        if let Some(paths) = self.delete_all_asked.clone() {
            // (How many, and where they go.)
            let save = self.records_kind == crate::replay::RecordKind::Save;
            let (mut go, mut keep) = (false, false);
            let title = if save { n("DELETE THESE SAVED GAMES?") } else { n("DELETE THESE REPLAYS?") };
            let asked = panel::modal(&ctx, "records_delete_all", Panel::new(title).width(480.0).exit(Exit::Close).lamps(Lamp::Red), true, |ui| {
                let count = if save { tf("Saved games to delete: {n}", &[("n", &paths.len())]) } else { tf("Replays to delete: {n}", &[("n", &paths.len())]) };
                ui.label(RichText::new(count).font(strong(14.0)).color(TEXT_BRIGHT));
                ui.add_space(4.0);
                ui.add(egui::Label::new(RichText::new(t("They go to the Recycle Bin, if this drive has one.")).color(TEXT)).wrap());
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    go = ui.add(ActionButton::danger("DELETE")).clicked();
                    keep = ui.add(ActionButton::primary("KEEP THEM")).clicked();
                });
            });
            if go {
                self.recycle_records(&paths);
            }
            if go || keep || asked.exit {
                self.delete_all_asked = None;
            }
        }
        if let Some(path) = open { self.load_record(path); }
        action
    }

    /// Saved games or replays to the Recycle Bin (where they can go), and out of the list;
    /// why not, in a dialog.
    fn recycle_records(&mut self, paths: &[std::path::PathBuf]) {
        match ta_ui::recycle::recycle_all(paths) {
            Ok(outcome) => log::info!("{} saved games or replays removed ({outcome:?})", paths.len()),
            Err(error) => self.record_error = Some(tf("Could not delete: {error}", &[("error", &error)])),
        }
        // (Those gone leave the list, whatever was said: some may have gone before a failure.)
        self.records.retain(|(path, _)| path.exists());
        self.delete_armed = None;
        self.saves_checked = None;
    }

    /// Reads a saved game or replay off the interface's thread, to be opened (or asked about) as
    /// it comes: from its page, and WATCH in the commander's dossier.
    pub(crate) fn load_record(&mut self, path: std::path::PathBuf) {
        if self.record_loading.is_some() { return; }
        let (send, receive) = std::sync::mpsc::channel();
        self.record_loading = Some(receive);
        // (With the mods installed now: what it needs is told against them.)
        std::thread::spawn(move || { let record = crate::replay::Record::read(&path); let _ = send.send((path, record, installed_now())); });
    }

    /// Opens the Conquest page (its state read from disk again).
    pub fn open_conquest(&mut self) {
        self.conquest.open();
        self.page = Page::Conquest;
    }

    /// What the settings give the rules of new battles, as the game starts and whenever they change: the skirmish being set up
    /// has the change too, and keeps what was chosen for it while they stay as they are.
    pub fn take_settings(&mut self, gameplay: &ta_config::Gameplay) {
        let usual = crate::setup::new_rules(gameplay);
        if usual.unit_limit != self.usual.unit_limit {
            self.rules.unit_limit = usual.unit_limit;
        }
        if usual.give_way != self.usual.give_way {
            self.rules.give_way = usual.give_way;
        }
        self.usual = usual;
        self.connect.rules = crate::setup::hosted_rules(gameplay);
    }

    /// A profile's allegiance is the initial choice, not a restriction on playable factions.
    pub fn use_profile(&mut self, assets: &Assets, profile: &ta_config::profiles::Profile) {
        self.connect.name = profile.name.clone();
        let allegiance = match profile.allegiance { ta_config::profiles::Allegiance::Arm => "ARM", ta_config::profiles::Allegiance::Core => "CORE" };
        if let Some(side) = crate::setup::side_choices(&assets.data).iter().position(|s| s.key.eq_ignore_ascii_case(allegiance)) {
            if let Some(slot) = self.slots.first_mut() { slot.side = side; }
        }
        self.restore_skirmish(assets);
    }

    /// Jumps straight to the skirmish setup page.
    pub fn open_skirmish(&mut self) {
        self.page = Page::Skirmish;
    }

    /// The skirmish's computer players made Easy (a first battle after the lessons).
    pub fn easy_opponents(&mut self) {
        for slot in &mut self.slots {
            if matches!(slot.kind, SlotKind::AiNormal | SlotKind::AiHard) {
                slot.kind = SlotKind::AiEasy;
            }
        }
    }

    /// The map chosen on the skirmish setup page (its name), of the maps on offer now.
    pub fn skirmish_map(&self, assets: &Assets) -> Option<String> {
        assets.selectable_maps.get(self.selected_map).map(|m| m.name.clone())
    }

    /// The maps on offer changed (the map editor saved one, which joins them in title order):
    /// the map chosen before, `map`, chosen still where it is now (the choice was kept by its
    /// place in the list, and so went to another map).
    pub fn keep_skirmish_map(&mut self, assets: &Assets, map: &str) {
        if let Some(index) = assets.selectable_maps.iter().position(|m| m.name.eq_ignore_ascii_case(map)) {
            self.selected_map = index;
        }
    }

    /// Chooses `map` (its name without extension, any case) on the skirmish setup page, if it
    /// is one of the maps on offer; its row is brought into view.
    pub fn choose_skirmish_map(&mut self, assets: &Assets, map: &str) {
        if let Some(index) = assets.selectable_maps.iter().position(|m| m.name.eq_ignore_ascii_case(map.trim())) {
            self.selected_map = index;
            self.reveal = true;
            // (The list shows it: all of them, if it did not.)
            if !self.map_choice.accepts(&assets.selectable_maps[index]) {
                self.map_choice.clear();
            }
        }
    }

    /// Seats a mod's computer player, `wanted` (`<mod id>/<its id>`), as the launcher's PLAY
    /// AGAINST IT asks (`--skirmish-ai`): in every computer's seat of a team other than the
    /// player's (its options as they were where it played the seat already, else at their
    /// defaults); where there is none, in a seat opened for it on a team of its own, as + ADD
    /// PLAYER opens one; where the map has no room for one more, in the last of the player's allies
    /// among the computers, made an enemy. Only the seats the chosen map has room for, the page's.
    /// Its mod must be on and the game must offer it ([`crate::mod_ai::offered`]); else nothing
    /// changes and the log says why. Whether it was seated.
    pub fn choose_skirmish_computer(&mut self, assets: &Assets, wanted: &str) -> bool {
        let Some((mod_id, id)) = wanted.trim().split_once('/').map(|(m, i)| (m.trim(), i.trim())) else {
            log::warn!("--skirmish-ai {wanted:?}: name a computer player as <mod id>/<its id>");
            return false;
        };
        let Some(offered) = crate::mod_ai::on_offer(assets).iter().find(|o| o.mod_id.eq_ignore_ascii_case(mod_id) && o.player.id == id) else {
            log::warn!("--skirmish-ai {wanted:?}: no computer player of that name is on offer (its mod must be on, and the computer player complete: the mod's check says what)");
            return false;
        };
        let seat = |kept: Option<&crate::setup::ModComputer>| {
            let options = kept.filter(|m| offered.is(m)).map_or_else(|| offered.player.defaults(), |m| offered.player.settle(&m.options));
            crate::setup::ModComputer { options, ..offered.seat() }
        };
        let room = self.seats_room(assets);
        self.seat_player_in(room);
        let player = self.slots.iter().take(room).find(|s| s.kind == SlotKind::Human).map(|s| s.team);
        let mut seated = false;
        for slot in self.slots.iter_mut().take(room) {
            if slot.kind.is_computer() && Some(slot.team) != player {
                slot.computer = Some(seat(slot.computer.as_ref()));
                slot.kind = SlotKind::ModAi;
                seated = true;
            }
        }
        if seated {
            return true;
        }
        // (Every computer an ally, or none: a team of its own.)
        let playing = |s: &&Slot| s.kind != SlotKind::Closed;
        let color = (0..10u8).find(|c| !self.slots.iter().filter(playing).any(|s| s.color == *c)).unwrap_or(0);
        let team = (0..10u8).find(|t| !self.slots.iter().filter(playing).any(|s| s.team == *t)).unwrap_or(0);
        let opened = |at: usize| Slot { kind: SlotKind::ModAi, side: at % 2, color, team, persona: Default::default(), bonus: Default::default(), computer: Some(seat(None)), start: None };
        match self.slots.iter().take(room).position(|s| s.kind == SlotKind::Closed) {
            Some(at) => self.slots[at] = opened(at),
            None if self.slots.len() < room => self.slots.push(opened(self.slots.len())),
            None => {
                let Some(at) = self.slots.iter().take(room).rposition(|s| s.kind.is_computer()) else {
                    log::warn!("--skirmish-ai {wanted:?}: the map has no seat to give it");
                    return false;
                };
                let slot = &mut self.slots[at];
                slot.computer = Some(seat(slot.computer.as_ref()));
                (slot.kind, slot.team) = (SlotKind::ModAi, team);
            }
        }
        true
    }

    /// How many seats the chosen map has room for (its start positions, ten at most; two while
    /// none is chosen): the seats the skirmish page shows and plays.
    fn seats_room(&self, assets: &Assets) -> usize {
        assets.selectable_maps.get(self.selected_map).map_or(2, |m| m.start_positions.min(10))
    }

    /// Keeps the player among the seats a map with `room` for so many plays: on a seat past them
    /// (a map with fewer starts was chosen) they change places with the last of those, or the last
    /// that leaves two teams to fight (START BATTLE started the battle without them, to watch).
    fn seat_player_in(&mut self, room: usize) {
        let shown = self.slots.len().min(room.max(2));
        let Some(me) = self.slots.iter().position(|s| s.kind == SlotKind::Human).filter(|&me| me >= shown) else { return };
        let fought = |at: &usize| (0..shown).any(|k| k != *at && self.slots[k].kind != SlotKind::Closed && self.slots[k].team != self.slots[me].team);
        let at = (0..shown).rev().find(fought).unwrap_or(shown - 1);
        self.slots.swap(me, at);
    }

    /// Opens the saved games and replays page (read from disk now) on one kind of the two.
    pub fn open_records(&mut self, kind: crate::replay::RecordKind) {
        if self.records_loading.is_none() {
            let (send, receive) = std::sync::mpsc::channel();
            self.records_loading = Some(receive);
            std::thread::spawn(move || {
                let mut records = crate::replay::Record::list(crate::replay::RecordKind::Save);
                records.extend(crate::replay::Record::list(crate::replay::RecordKind::Replay));
                let _ = send.send((records, installed_now()));
            });
        }
        self.records_kind = kind;
        self.records_back = if self.page == Page::Skirmish { Page::Skirmish } else { Page::Title };
        self.page = Page::Records;
    }

    /// Shows the title menu with one of its lists, whose plates come in one after another.
    pub fn show_title_menu(&mut self, menu: TitleMenu) {
        if menu != self.title_menu {
            self.title_menu = menu;
            // (From the next frame on.)
            self.title_pass = None;
        }
        self.page = Page::Title;
    }

    /// The title screen is up, its menu on it.
    pub fn at_title(&self) -> bool {
        self.page == Page::Title && self.film.as_ref().is_none_or(|f| f.watch <= 0.0)
    }

    /// The title screen takes the name from the `sky` it stands in on the loading screen, to bring it to
    /// its place (none: it is there).
    pub fn take_name(&mut self, sky: Option<ta_ui::loading::opening::Sky>) {
        self.landing = sky.map(|sky| Landing { sky, since: 0.0, frame: None });
        self.title_pass = None;
    }

    /// How much of what stands round the title menu is there (0..1): it comes in with the name.
    pub fn settled(&self) -> f32 {
        self.landing.as_ref().map_or(1.0, Landing::settled)
    }

    /// What the title stands on.
    pub fn ground(&self) -> title::Ground {
        if self.wall { title::Ground::Wall } else { title::Ground::Picture }
    }

    /// The unit encyclopaedia, from the Archives.
    pub fn open_units(&mut self) {
        self.encyclopaedia.opened();
        self.page = Page::Units;
    }

    pub fn draw(&mut self, ui: &mut egui::Ui, assets: &Assets, progress: &ta_config::CampaignProgress, game: &crate::game::Game) -> MenuAction {
        if let Some(receiver) = &self.records_loading {
            match receiver.try_recv() {
                Ok((mut records, installed)) => {
                    for (_, record) in &mut records {
                        record.verdict = Some(record.verdict_now(assets, &installed));
                    }
                    self.records = records;
                    self.records_loading = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.records_loading = None;
                    self.record_error = Some(t("Could not read saved games and replays").to_string());
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => ui.ctx().request_repaint_after(std::time::Duration::from_millis(50)),
            }
        }
        if let Some(receiver) = &self.record_loading {
            match receiver.try_recv() {
                Ok((path, result, installed)) => {
                    self.record_loading = None;
                    match result {
                        Ok(record) => if let Some(action) = self.offer(path, record, assets, &installed) { return action },
                        Err(error) => self.record_error = Some(tf("This battle could not be opened: {error}", &[("error", &format!("{error:#}"))])),
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.record_loading = None;
                    self.record_error = Some(t("Could not read saved games and replays").to_string());
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => ui.ctx().request_repaint_after(std::time::Duration::from_millis(50)),
            }
        }
        if let Some(error) = &self.record_error {
            let mut close = false;
            let response = panel::modal(ui.ctx(), "record_error", Panel::new("SAVED GAMES AND REPLAYS").width(520.0).exit(Exit::Close).lamps(Lamp::Red), true, |ui| {
                ui.add(egui::Label::new(RichText::new(error.as_str()).color(TEXT)).wrap());
                ui.add_space(8.0);
                close = ui.add(ActionButton::primary("CLOSE")).clicked();
            });
            if close || response.exit { self.record_error = None; }
        } else if let Some((title, text)) = &self.failure {
            let mut close = false;
            let response = panel::modal(ui.ctx(), "menu_failure", Panel::new(title).width(520.0).exit(Exit::Close).lamps(Lamp::Red), true, |ui| {
                ui.add(egui::Label::new(RichText::new(text.as_str()).color(TEXT)).wrap());
                ui.add_space(8.0);
                close = ui.add(ActionButton::primary("CLOSE")).clicked();
            });
            if close || response.exit { self.failure = None; }
        } else if self.record_loading.is_some() {
            panel::modal(ui.ctx(), "reading_record", Panel::new(&ta_ui::i18n::upper(t("Reading battle…"))).width(360.0), false, |ui| {
                ui.label(t("Reading the battle…"));
                panel::busy_bar(ui);
            });
        }
        // A record made with other mods or game data, asked about before it opens.
        let asked = if self.record_error.is_none() && self.failure.is_none() { self.record_prompt_dialog(ui.ctx(), assets) } else { MenuAction::None };
        // A picture behind (the film, a battle, a menu theme's): shaded where the title's menu stands,
        // dimmed behind a page (not the showroom's world, which is the page's subject; the credits and
        // Conquest's space cover it), each fading into the other as the page comes in. The wall is as it is.
        let screen = ui.max_rect();
        let ctx = ui.ctx().clone();
        let ease = egui::emath::easing::cubic_out;
        let title = ctx.animate_bool_with_time_and_easing(egui::Id::new("menu_title_shade"), self.page == Page::Title, panel::PAGE_TIME, ease);
        self.title_fade = if ta_ui::motion::reduced(&ctx) { 1.0 } else { title };
        let behind_page = !matches!(self.page, Page::Title | Page::Units | Page::Credits | Page::Conquest);
        let dim = ctx.animate_bool_with_time_and_easing(egui::Id::new("menu_page_dim"), behind_page, panel::PAGE_TIME, ease);
        // (The skirmish's page is set in a wall of its own, whatever the menus stand on: it comes up behind it. In a menu
        // theme it is on the theme's pictures.)
        let set_in = self.page == Page::Skirmish && !self.themed;
        let walled = ctx.animate_bool_with_time_and_easing(egui::Id::new("menu_page_wall"), set_in, panel::PAGE_TIME, ease);
        let watch = self.film.as_ref().map_or(0.0, |f| f.watch);
        if let Some(landing) = &mut self.landing {
            landing.step(&ctx);
        }
        self.landing.take_if(|l| self.page != Page::Title || l.since >= Landing::WHOLE);
        let settled = self.settled();
        let ground = self.ground();
        if ground == title::Ground::Picture {
            let stands = title * (1.0 - watch) * settled;
            if stands > 0.0 {
                title::shade(ui.painter(), screen, &title::Layout::new(screen, ground), stands);
            }
            if dim > 0.0 && walled < 1.0 {
                panel::page_backdrop(ui.painter(), screen, dim);
            }
            if walled > 0.0 {
                title::wall(&faded(ui, walled), screen, 0.0);
            }
            self.walled = walled >= 1.0;
        }
        // The film's cut from scene to scene, through black (under the menus; on the wall as far as the
        // film has come from behind it).
        let black = self.film.as_ref().map_or(0.0, |f| f.black) * if ground == title::Ground::Wall { watch } else { 1.0 };
        if black > 0.0 {
            ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha((black * 255.0).round() as u8));
        }
        // A new page slides in from the right going deeper in, from the left coming back.
        if self.page != self.shown {
            let back = self.page.depth() < self.shown.depth() || self.shown == Page::Records && self.page == self.records_back;
            panel::set_direction(ui.ctx(), if back { panel::Direction::Back } else { panel::Direction::Forward });
            self.shown = self.page;
            self.reveal = true;
            self.campaign.reveal = true;
        }
        let action = match self.page {
            Page::Title => self.title(ui, assets, progress, game),
            Page::Conquest => match self.conquest.draw(ui, assets, &mut self.portraits) {
                crate::conquest_ui::ConquestAction::None => MenuAction::None,
                crate::conquest_ui::ConquestAction::Back => {
                    self.page = Page::Title;
                    MenuAction::None
                }
                crate::conquest_ui::ConquestAction::Start(mut setup) => {
                    setup.rules.give_way = self.usual.give_way;
                    MenuAction::Start(setup)
                }
            },
            Page::Tutorial => match crate::tutorial::page(ui.ctx(), &progress.tutorials) {
                crate::tutorial::PageAction::None => MenuAction::None,
                crate::tutorial::PageAction::Back => {
                    self.page = Page::Title;
                    MenuAction::None
                }
                crate::tutorial::PageAction::Start(n) => MenuAction::StartTutorial(n),
            },
            Page::Skirmish => self.skirmish(ui, assets),
            Page::Scenarios => self.scenarios_page(ui, assets, progress),
            Page::Campaign => match self.campaign.draw(ui, assets, progress) {
                crate::campaign::CampaignAction::None => MenuAction::None,
                crate::campaign::CampaignAction::Back => {
                    self.page = Page::Title;
                    MenuAction::Narrate(None)
                }
                crate::campaign::CampaignAction::Start(setup) => MenuAction::Start(setup),
                crate::campaign::CampaignAction::Narrate(n) => MenuAction::Narrate(n),
            },
            Page::Multiplayer => match self.connect.draw(ui, assets) {
                crate::lobby::ConnectAction::None => MenuAction::None,
                crate::lobby::ConnectAction::Back => {
                    self.page = Page::Title;
                    MenuAction::None
                }
                crate::lobby::ConnectAction::Lobby(l) => {
                    self.lobby = Some(l);
                    self.page = Page::Lobby;
                    MenuAction::None
                }
                crate::lobby::ConnectAction::RestartWithMods { address, password, order } => MenuAction::RestartToJoin { address, password, order },
            },
            Page::Records => self.records_page(ui, assets),
            Page::Credits => self.credits_page(ui),
            Page::Timeline => match self.timeline.draw(ui, assets, progress) {
                crate::timeline::TimelineAction::None => MenuAction::None,
                crate::timeline::TimelineAction::Back => {
                    self.show_title_menu(TitleMenu::Extras);
                    MenuAction::None
                }
                crate::timeline::TimelineAction::Play { campaign, mission } => {
                    self.campaign.select(assets, &campaign, mission);
                    self.campaign.set_difficulty(&progress.difficulty);
                    self.page = Page::Campaign;
                    MenuAction::None
                }
            },
            Page::Units => match self.encyclopaedia.draw(ui, assets, game, &mut self.portraits) {
                crate::encyclopaedia::Action::None => MenuAction::None,
                crate::encyclopaedia::Action::Back => {
                    self.show_title_menu(TitleMenu::Extras);
                    MenuAction::LeaveShowroom
                }
                crate::encyclopaedia::Action::Show { unit, map, hours, act } => MenuAction::Show { unit, map, hours, act },
                crate::encyclopaedia::Action::Wallpaper { width, height, words } => MenuAction::Wallpaper { width, height, words },
            },
            Page::Lobby => {
                let Some(lobby) = self.lobby.as_mut() else {
                    self.page = Page::Multiplayer;
                    return MenuAction::None;
                };
                match lobby.draw(ui, assets, &mut self.portraits) {
                    crate::lobby::LobbyAction::None => MenuAction::None,
                    crate::lobby::LobbyAction::Leave => {
                        self.lobby = None;
                        self.page = Page::Multiplayer;
                        MenuAction::None
                    }
                    crate::lobby::LobbyAction::Closed(why) => {
                        self.lobby = None;
                        self.connect.tell(why);
                        self.page = Page::Multiplayer;
                        MenuAction::None
                    }
                    crate::lobby::LobbyAction::Start(setup, session) => {
                        self.lobby = None;
                        self.page = Page::Title;
                        MenuAction::StartNet(setup, session)
                    }
                }
            }
        };
        if matches!(asked, MenuAction::None) { action } else { asked }
    }

    /// The credits' page: the film plays behind it (`credits_show.rs`); this is what it shows over
    /// the picture, and how it is left (Escape, BACK).
    fn credits_page(&mut self, ui: &mut Ui) -> MenuAction {
        let screen = ui.max_rect();
        let leave_key = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if ui.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
            self.credits_skip = true;
        }
        match self.credits.clone() {
            Some(s) => {
                let painter = ui.painter().clone();
                if s.black > 0.0 {
                    painter.rect_filled(screen, 0.0, Color32::from_black_alpha((s.black.clamp(0.0, 1.0) * 255.0).round() as u8));
                }
                if let Some(chapter) = &s.chapter {
                    chapter_card(ui, screen, chapter);
                }
                if let Some((world, moment, alpha)) = &s.caption {
                    film_caption(ui, screen, world, t(moment), *alpha, screen.max.y - 52.0);
                }
                if s.disclaimer > 0.0 {
                    credits_disclaimer(ui, screen, self.credits_disclaimer.as_deref(), s.disclaimer);
                }
                if s.last_word > 0.0 {
                    credits_last_word(ui, screen, s.last_word);
                }
                if s.hint > 0.0 {
                    film_hint_with(ui, screen, t("Esc leaves the credits, the right arrow skips ahead"), s.hint);
                }
                // How far the film has got: a thin line along the window's foot.
                if s.progress > 0.0 {
                    let line = Rect::from_min_size(pos2(screen.min.x, screen.max.y - 3.0), vec2(screen.width() * s.progress, 3.0));
                    painter.rect_filled(line, 0.0, LIVE_DIM.gamma_multiply(0.7));
                }
                if s.buttons {
                    let again = egui::Area::new(egui::Id::new("credits_again")).anchor(Align2::CENTER_BOTTOM, [0.0, -56.0]).show(ui.ctx(), |ui| ui.add(ActionButton::secondary("FROM THE TOP")).clicked()).inner;
                    if again {
                        self.credits_restart = true;
                    }
                }
            }
            None => {
                ui.painter().rect_filled(screen, 0.0, Color32::BLACK);
            }
        }
        // Back, top right; Escape too.
        let back = egui::Area::new(egui::Id::new("credits_back")).anchor(Align2::RIGHT_TOP, [-28.0, 24.0]).show(ui.ctx(), |ui| ta_ui::panel::back_button(ui, "BACK").on_hover_text(t("Back (Esc)")).clicked()).inner;
        if back || leave_key {
            self.page = Page::Title;
            self.credits = None;
        }
        MenuAction::None
    }

    fn title(&mut self, ui: &mut egui::Ui, assets: &Assets, progress: &ta_config::CampaignProgress, game: &crate::game::Game) -> MenuAction {
        let mut action = MenuAction::None;
        let (screen, ctx, ground) = (ui.max_rect(), ui.ctx().clone(), self.ground());
        let layout = title::Layout::new(screen, ground);
        // The film playing on its own: the menu stepped aside (`shown` of it left), black bars
        // above and below the picture, its caption in the lower one.
        let film = self.film.clone();
        let watch = film.as_ref().map_or(0.0, |f| f.watch);
        // (The menu gone before the bars are in: no ghost of it over the picture.)
        let shown = 1.0 - egui::emath::easing::cubic_out((watch / 0.6).clamp(0.0, 1.0));
        if watch > 0.0 {
            film_bars(ui, screen, watch);
        }
        if let Some((world, moment, alpha)) = film.as_ref().and_then(|f| f.caption.as_ref()) {
            // (Behind the menu it stands over the plates; from behind the wall it comes with the film.)
            let in_the_bar = screen.max.y - 30.0;
            let (alpha, foot) = match ground {
                title::Ground::Wall => (alpha * watch, in_the_bar),
                title::Ground::Picture => (*alpha, egui::lerp(layout.words.min.y - 14.0 * layout.scale..=in_the_bar, watch.clamp(0.0, 1.0))),
            };
            film_caption(ui, screen, world, moment, alpha, foot);
        }
        if let Some(film) = film.as_ref().filter(|f| f.hint > 0.0) {
            film_hint(ui, screen, film.leaves, film.hint);
        }
        if shown < 0.02 {
            // (Nothing of the menu to click while it is away: the first key or click brings it
            // back.)
            self.title_pass = None;
            return action;
        }
        // (Back from a page, the logo and the menu come in as the page goes.)
        let (fade, settled) = (shown * self.title_fade, self.settled());
        title::steelwork(&faded(ui, fade * settled), screen, &layout);
        // The name on its plate; from the loading screen's sky it comes to its place by itself first.
        let landing = self.landing.as_ref().map(|l| (l.since, l.sky.light(screen)));
        let (plate, made_for) = match landing {
            Some((since, _)) => (title::between(screen, layout.plate, since), title::made_for(screen)),
            None => (layout.plate, layout.plate.width()),
        };
        let ready = ta_ui::logo::great_ready(&ctx, made_for);
        // (There from the first where its pictures came with it from the loading screen.)
        let there = ctx.animate_bool_with_time(egui::Id::new("title_logo"), ready, 0.3);
        let moving = !ta_ui::motion::still(&ctx);
        if ready {
            let built = ta_ui::logo::Built { share: 1.0, time: moving.then(|| ui.input(|i| i.time).rem_euclid(3_600.0) as f32) };
            let (light, night) = landing.map_or((title::Light { sun: screen.center(), dawn: 1.0 }, 0.0), |(since, light)| {
                (light, 1.0 - ta_ui::motion::in_out_cubic(ta_ui::motion::clamp01(since / title::FLIGHT)))
            });
            let painter = faded(ui, fade * there);
            title::skyborne(&painter, plate, made_for, built, light, night);
            ta_ui::seasonal::logo_great(&painter, plate);
        }
        if moving || !ready {
            ta_ui::motion::next_frame(&ctx, std::time::Duration::from_millis(33));
        }

        // The plates come in one after another whenever the menu comes into view, or shows another of
        // its lists.
        let pass = ctx.cumulative_pass_nr();
        if self.title_pass.is_none_or(|last| last + 1 < pass) {
            // (After the name, when that is on its way here.)
            self.title_since = ui.input(|i| i.time) + if landing.is_some() { f64::from(Landing::ENTRIES) } else { 0.0 };
        }
        self.title_pass = Some(pass);
        // Escape goes back from a group to the main plates.
        if self.title_menu != TitleMenu::Main && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            sound::play(&ctx, UiSound::Back);
            self.show_title_menu(TitleMenu::Main);
        }
        // (The newest saved game: CONTINUE picks it up, and a player with one is no newcomer.)
        self.refresh_latest_save(assets);
        let list = self.title_menu;
        let turned = ta_ui::fresh::turned(&ctx, egui::Id::new("title_menu"), egui::Id::new(("title_menu", list)));
        let mut items = MenuItems::new(layout, self.title_since, turned);
        let own = ui.scope(|ui| {
            ta_ui::pad::list_on(ui.ctx(), ui.layer_id(), egui::Id::new(list));
            ui.multiply_opacity(fade);
            // (Each list's plates are its own: the keyboard's focus comes back to the one that
            // opened the other.)
            let own = ui.push_id(list, |ui| match list {
                TitleMenu::Main => self.main_entries(ui, &mut items, assets, progress, &mut action),
                TitleMenu::SinglePlayer => self.single_player_entries(ui, &mut items, assets, progress),
                TitleMenu::Extras => self.extras_entries(ui, &mut items, game, &mut action),
            }).inner;
            if let Some(first) = &items.first {
                // The arrow keys start on the first plate when nothing has the keyboard (then move
                // between them; Enter picks one).
                let arrows = [egui::Key::ArrowDown, egui::Key::ArrowUp, egui::Key::ArrowLeft, egui::Key::ArrowRight];
                if ui.input(|i| arrows.into_iter().any(|key| i.key_pressed(key))) && ui.ctx().memory(|m| m.focused().is_none()) {
                    first.request_focus();
                }
                // (With a gamepad they are on it as the menu comes up.)
                ta_ui::pad::main_control(first);
            }
            own
        }).inner;
        // Over the plates: of the one looked at, by the pointer or the keyboard, whichever moved last; else
        // the list's own.
        let focus = items.focused.as_ref().map(|(place, _)| *place);
        if focus != self.title_keys.0 {
            self.title_keys = (focus, focus.is_some());
        }
        if ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO) {
            self.title_keys.1 = false;
        }
        let (pointed, focused) = (items.pointed.take(), items.focused.take().map(|(_, said)| said));
        let looked_at = if self.title_keys.1 { focused.or(pointed) } else { pointed.or(focused) };
        if let Some((name, line)) = looked_at.or(own) {
            title::say(ui, &faded(ui, fade * settled), &layout, &name, &line);
        }

        // Along the foot: the film's WATCH on the left, the jukebox on the right, the version and the mods
        // that are on between them (where a group has its way back).
        let there = settled >= 0.5;
        let margin = (24.0 * layout.scale).max(12.0);
        let ends = Rect::from_x_y_ranges(screen.min.x + margin..=screen.max.x - margin, layout.foot.y_range());
        let mut end = |id: &str, layout: egui::Layout| {
            let mut end = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(ends).layout(layout.with_cross_align(egui::Align::Center)));
            end.multiply_opacity(fade * settled);
            end
        };
        let mut left = end("title_left", egui::Layout::left_to_right(egui::Align::Center));
        let mut right = end("title_right", egui::Layout::right_to_left(egui::Align::Center));
        if film.is_some() && w::footer_link_with(&mut left, n("Watch"), w::FooterGlyph::Play).on_hover_text(t("The menu steps aside and the film plays on its own; any key, click or move brings the menu back")).clicked() && there {
            action = MenuAction::Watch;
        }
        if w::footer_link(&mut right, n("Jukebox")).on_hover_text(t("Jukebox: TA's music and your own")).clicked() && there {
            action = MenuAction::Jukebox;
        }
        if self.pad {
            // (A gamepad in use: how it works the menus, where there is room beside the middle.)
            let words = w::galley(&right, RichText::new(t("D-pad: move · A: choose · B: back")).font(strong(12.0)));
            let room = ends.width() * 0.5 - (90.0 * layout.scale).max(64.0) - 16.0;
            if right.min_rect().width() + 16.0 + words.size().x <= room {
                right.add_space(10.0);
                let (rect, _) = right.allocate_exact_size(words.size(), Sense::hover());
                ta_ui::metal::outlined(right.painter(), rect.min, words, STEEL);
            }
        }
        if list == TitleMenu::Main {
            // (Clear of the conduits, which come down either side of the plates.)
            let rows = (layout.entries[0].min.x, layout.entries[title::ACROSS - 1].max.x);
            let room = Rect::from_x_y_ranges((left.min_rect().max.x + 16.0).max(rows.0)..=(right.min_rect().min.x - 16.0).min(rows.1), layout.foot.y_range());
            foot_line(ui, room, screen.center().x, layout.scale, fade * settled);
        }
        action
    }

    /// A player new to the game: nothing played, nothing saved.
    fn newcomer(&self, progress: &ta_config::CampaignProgress) -> bool {
        progress.tutorials.is_empty() && progress.completed.values().all(|&n| n == 0) && progress.scenarios.is_empty() && self.latest_save.is_none()
    }

    /// The main plates: playing alone, the way back into the war (the newest saved game, the campaign's next
    /// mission, a newcomer's first lesson: `way_back`), the extras; playing with others, leaving, the
    /// options. Returns what is said while none of them is looked at: where the way back leads.
    fn main_entries(&mut self, ui: &mut Ui, items: &mut MenuItems, assets: &Assets, progress: &ta_config::CampaignProgress, action: &mut MenuAction) -> Option<Said> {
        if items.menu_item(ui, "SINGLE PLAYER", Some(t("Skirmish · campaign · Conquest · scenarios")), true).clicked() {
            self.show_title_menu(TitleMenu::SinglePlayer);
        }
        let back = self.way_back(assets, progress);
        // (Its place kept while the saved games are looked at, a moment.)
        let said = if back.is_some() || !self.saves_known {
            let said = back.as_ref().map(|back| (back.name.clone(), back.line.clone()));
            if items.way_back(ui, back.as_ref()).clicked() && let Some(back) = back {
                *action = self.go_back(back.way, assets, progress);
            }
            said
        } else {
            let line = self.skirmish_line(assets);
            if items.menu_item(ui, "SKIRMISH", Some(&line), true).clicked() {
                sound::play(ui.ctx(), UiSound::Skirmish);
                self.page = Page::Skirmish;
            }
            Some((t("SKIRMISH").to_owned(), line))
        };
        if items.menu_item(ui, "EXTRAS", Some(t("Units · the galactic war · replays · map editor")), true).clicked() {
            self.show_title_menu(TitleMenu::Extras);
        }
        if items.menu_item(ui, "MULTIPLAYER", Some(t("Host a battle or join one over the network")), true).clicked() {
            sound::play(ui.ctx(), UiSound::Multiplayer);
            self.page = Page::Multiplayer;
        }
        if items.menu_item(ui, "QUIT", Some(t("Back to your desktop")), true).clicked() {
            sound::play(ui.ctx(), UiSound::Exit);
            *action = MenuAction::Quit;
        }
        if items.menu_item(ui, "OPTIONS", Some(t("Graphics, sound, keys, and how the game plays")), true).clicked() {
            sound::play(ui.ctx(), UiSound::Options);
            *action = MenuAction::Options;
        }
        said
    }

    /// What is said of a skirmish: the last one's battlefield, or what there is.
    fn skirmish_line(&self, assets: &Assets) -> String {
        let maps = assets.selectable_maps.len();
        let fought = self.fought.as_ref().and_then(|map| assets.selectable_maps.iter().find(|m| m.name.eq_ignore_ascii_case(map)));
        match fought {
            Some(m) => tf("Last fought on {map} · {n} maps", &[("map", &m.title), ("n", &maps)]),
            None => tf("{n} maps, against up to 9 computer players", &[("n", &maps)]),
        }
    }

    /// Playing alone: a skirmish, the campaigns, Conquest; the scenarios, the tutorial, the saved games.
    fn single_player_entries(&mut self, ui: &mut Ui, items: &mut MenuItems, assets: &Assets, progress: &ta_config::CampaignProgress) -> Option<Said> {
        if items.menu_item(ui, "SKIRMISH", Some(&self.skirmish_line(assets)), true).clicked() {
            sound::play(ui.ctx(), UiSound::Skirmish);
            self.page = Page::Skirmish;
        }
        // Where the campaign would pick up.
        let campaign = assets.campaigns.get(self.campaign.campaign).map(|c| {
            let next = progress.unlocked(&c.id).min(c.missions.len().saturating_sub(1));
            tf("{campaign} · mission {n} of {total}", &[("campaign", &crate::campaign::campaign_title(&c.title)), ("n", &(next + 1)), ("total", &c.missions.len())])
        });
        if items.menu_item(ui, "CAMPAIGN", campaign.as_deref(), !assets.campaigns.is_empty()).clicked() {
            // Resume at the furthest unlocked mission of the current campaign.
            if let Some(c) = assets.campaigns.get(self.campaign.campaign) {
                let next = progress.unlocked(&c.id).min(c.missions.len().saturating_sub(1));
                let id = c.id.clone();
                self.campaign.select(assets, &id, next);
            }
            self.campaign.set_difficulty(&progress.difficulty);
            self.page = Page::Campaign;
        }
        let conquest = crate::conquest_ui::menu_detail(self.conquest.state.as_ref());
        if items.menu_item(ui, "CONQUEST", Some(&conquest), true).clicked() {
            self.open_conquest();
        }
        let played = self.scenarios.iter().filter(|e| progress.scenarios.get(&e.scenario.id).is_some_and(|r| !r.won.is_empty() || !r.best.is_empty())).count();
        let detail = tf("{n} battles with a goal of their own · {done} done", &[("n", &self.scenarios.len()), ("done", &played)]);
        if items.menu_item(ui, "SCENARIOS", Some(&detail), !self.scenarios.is_empty()).clicked() {
            sound::play(ui.ctx(), UiSound::Skirmish);
            self.open_scenarios(assets);
        }
        let lessons = crate::tutorial::LESSONS.len();
        let done = progress.tutorials.iter().filter(|&&d| (d as usize) < lessons).count();
        let newcomer = self.newcomer(progress);
        let detail = if newcomer {
            tf("New to Total Annihilation? Start here: {lessons} short lessons", &[("lessons", &lessons)])
        } else if done == lessons {
            t("All lessons complete").to_string()
        } else {
            tf("{lessons} short lessons · {done} done", &[("lessons", &lessons), ("done", &done)])
        };
        if items.menu_item_beacon(ui, "TUTORIAL", Some(&detail), true, newcomer).clicked() {
            self.page = Page::Tutorial;
        }
        if items.menu_item(ui, "LOAD GAME", Some(t("Take up a battle where you saved it")), true).clicked() {
            self.open_records(crate::replay::RecordKind::Save);
        }
        if items.back(ui).clicked() {
            self.show_title_menu(TitleMenu::Main);
        }
        Some((t("SINGLE PLAYER").to_owned(), t("Skirmish · campaign · Conquest · scenarios").to_owned()))
    }

    /// The rest: the units in their worlds, the galactic war, replays; the map editor, the credits and the
    /// intro.
    fn extras_entries(&mut self, ui: &mut Ui, items: &mut MenuItems, game: &crate::game::Game, action: &mut MenuAction) -> Option<Said> {
        let units = game.sim.types.types.iter().filter(|t| !t.def.side.trim().is_empty() && !t.def.display_name.trim().is_empty()).count();
        if items.menu_item(ui, "UNITS", Some(&tf("{n} units, each in a world of your choosing", &[("n", &units)])), true).clicked() {
            self.open_units();
        }
        if items.menu_item(ui, "THE GALACTIC WAR", Some(t("The war's chronicle, its archive and its campaigns")), true).clicked() {
            self.page = Page::Timeline;
        }
        if items.menu_item(ui, "REPLAYS", Some(t("Your battles again, from any side")), true).clicked() {
            self.open_records(crate::replay::RecordKind::Replay);
        }
        if items.menu_item(ui, "MAP EDITOR", Some(t("Make a battlefield of your own")), true).clicked() {
            *action = MenuAction::Editor;
        }
        if items.menu_item(ui, "CREDITS", Some(t("Everyone and everything behind it")), true).clicked() {
            self.page = Page::Credits;
        }
        if items.menu_item(ui, "WATCH THE INTRO", Some(t("The war's beginning, as TA told it")), true).clicked() {
            *action = MenuAction::PlayIntro;
        }
        if items.back(ui).clicked() {
            self.show_title_menu(TitleMenu::Main);
        }
        Some((t("EXTRAS").to_owned(), t("Units · the galactic war · replays · map editor").to_owned()))
    }

    /// Keeps the skirmish as set up for the next (`skirmish.toml`, the profile's): its map,
    /// players and rules.
    fn keep_skirmish(&mut self, assets: &Assets, map: &str) {
        self.fought = Some(map.to_string());
        let sides = crate::setup::side_choices(&assets.data);
        let kept = KeptSkirmish {
            map: map.to_string(),
            slots: self
                .slots
                .iter()
                .map(|s| {
                    let computer = s.computer.as_ref().filter(|_| s.kind == SlotKind::ModAi);
                    KeptSlot {
                        kind: s.kind.key().to_string(),
                        side: sides.get(s.side).map_or_else(String::new, |c| c.key.clone()),
                        color: s.color,
                        team: s.team,
                        persona: s.persona.key().to_string(),
                        bonus: s.bonus.percent(),
                        mod_id: computer.map_or_else(String::new, |m| m.mod_id.clone()),
                        computer: computer.map_or_else(String::new, |m| m.id.clone()),
                        options: computer.map_or_else(Vec::new, |m| m.options.clone()),
                        start: s.start,
                    }
                })
                .collect(),
            rules: Some(self.rules.clone()),
            own_movement: Some(self.rules.give_way != self.usual.give_way),
        };
        match toml::to_string(&kept) {
            Ok(text) => {
                if let Err(e) = ta_config::write_atomic(&ta_config::player_data_dir().join(KEPT_SKIRMISH), &text) {
                    log::warn!("could not keep the skirmish set up: {e}");
                }
            }
            Err(e) => log::warn!("could not keep the skirmish set up: {e}"),
        }
    }

    /// The skirmish last set up (see [`Menu::keep_skirmish`]), if any: its map, players and
    /// rules, but the unit limit the settings give, and their movement unless it had one of its own.
    pub fn restore_skirmish(&mut self, assets: &Assets) {
        self.fought = None;
        let Ok(text) = std::fs::read_to_string(ta_config::player_data_dir().join(KEPT_SKIRMISH)) else { return };
        let kept: KeptSkirmish = match toml::from_str(&text) {
            Ok(k) => k,
            Err(e) => {
                log::warn!("the skirmish kept from last time is unreadable: {e}");
                return;
            }
        };
        if let Some(i) = assets.selectable_maps.iter().position(|m| m.name.eq_ignore_ascii_case(&kept.map)) {
            self.selected_map = i;
        }
        // (The starts kept were chosen on the map kept.)
        self.starts_map = kept.map.clone();
        self.fought = Some(kept.map.clone());
        let sides = crate::setup::side_choices(&assets.data);
        let slots: Vec<Slot> = kept
            .slots
            .iter()
            .take(10)
            .filter_map(|k| {
                let mut kind = SlotKind::from_key(&k.kind)?;
                let side = sides.iter().position(|s| s.key.eq_ignore_ascii_case(&k.side)).unwrap_or(0);
                let persona = ta_ai::Persona::from_key(&k.persona).unwrap_or_default();
                let bonus = ta_sim::AiBonus::from_percent(k.bonus).unwrap_or_default();
                // (A mod's computer player, with the choices kept for its options: TA Reborn's own,
                // normal, in its place when its mod is no longer on, or brings it no more.)
                let computer = (kind == SlotKind::ModAi).then(|| crate::mod_ai::on_offer(assets).iter().find(|o| o.mod_id == k.mod_id && o.player.id == k.computer)).flatten()
                    .map(|o| crate::setup::ModComputer { options: o.player.settle(&k.options), ..o.seat() });
                if kind == SlotKind::ModAi && computer.is_none() {
                    log::info!("the skirmish kept from last time had the computer player {:?} of the mod {:?}, not on offer now: TA Reborn's own plays its seat", k.computer, k.mod_id);
                    kind = SlotKind::AiNormal;
                }
                Some(Slot { kind, side, color: k.color.min(9), team: k.team.min(9), persona, bonus, computer, start: k.start.filter(|&s| s < 10) })
            })
            .collect();
        // (One of them the player's, at most, and the first.)
        if slots.len() >= 2 && slots.iter().filter(|s| s.kind == SlotKind::Human).count() <= 1 && slots[0].kind != SlotKind::Closed {
            self.slots = slots;
        }
        if let Some(rules) = kept.rules {
            let own = kept.own_movement.unwrap_or(!rules.give_way);
            let give_way = if own { rules.give_way } else { self.usual.give_way };
            self.rules = ta_sim::GameRules { unit_limit: self.rules.unit_limit, give_way, ..rules };
        }
    }

    /// The skirmish last set up, as [`Menu::restore_skirmish`] took it in, ready to start again
    /// at once (`--rematch`, the launcher's REMATCH): None when there is none to play again (none
    /// kept, its map no longer on offer, or its seats no battle as START BATTLE would have it).
    pub fn rematch(&mut self, assets: &Assets) -> Option<GameSetup> {
        let text = std::fs::read_to_string(ta_config::player_data_dir().join(KEPT_SKIRMISH)).ok()?;
        let kept: KeptSkirmish = toml::from_str(&text).ok()?;
        let index = assets.selectable_maps.iter().position(|m| m.name.eq_ignore_ascii_case(&kept.map))?;
        self.selected_map = index;
        let (map, max_players) = (assets.selectable_maps[index].name.clone(), assets.selectable_maps[index].start_positions.min(10));
        self.seat_player_in(max_players);
        let seats: Vec<&Slot> = self.slots.iter().take(max_players).filter(|s| s.kind != SlotKind::Closed).collect();
        let teams: std::collections::BTreeSet<u8> = seats.iter().map(|s| s.team).collect();
        if seats.len() < 2 || seats.iter().filter(|s| s.kind == SlotKind::Human).count() > 1 || teams.len() < 2 {
            return None;
        }
        Some(self.build_setup(assets, &map, max_players))
    }

    fn build_setup(&mut self, assets: &Assets, map: &str, max_players: usize) -> GameSetup {
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let sides = crate::setup::side_choices(&assets.data);
        let mut players = Vec::new();
        let mut pins = Vec::new();
        let mut local = None;
        // (Starts chosen on another map are no choice on this one.)
        let chosen_here = self.starts_map.eq_ignore_ascii_case(map);
        for slot in self.slots.iter().take(max_players).filter(|s| s.kind != SlotKind::Closed) {
            pins.push(slot.start.filter(|_| chosen_here));
            let controller = match (slot.kind, &slot.computer) {
                (SlotKind::Human, _) => {
                    local = Some(players.len() as u8);
                    Controller::Human
                }
                // (A mod's computer player: the choices made for each of its options, in its order.)
                (SlotKind::ModAi, Some(m)) => {
                    let own = crate::mod_ai::on_offer(assets).iter().find(|o| o.is(m));
                    let options = own.map_or_else(|| m.options.clone(), |o| o.player.settle(&m.options));
                    Controller::ModAi(crate::setup::ModComputer { options, bonus: slot.bonus, ..m.clone() })
                }
                (kind, _) => Controller::Ai(kind.difficulty().unwrap_or(ta_ai::Difficulty::Normal), slot.persona, slot.bonus),
            };
            let side = sides[slot.side.min(sides.len() - 1)].key.clone();
            players.push(SlotSetup { side, color: slot.color, controller, start: players.len(), team: slot.team, name: String::new() });
        }
        let seed = self.seed ^ 0x5EED;
        let spots = crate::setup::start_spots(assets, map);
        crate::setup::assign_starts(&mut players, max_players, seed, self.rules.random_starts, &spots);
        // (The starts the player chose on the map: none with random starts.)
        if !self.rules.random_starts {
            crate::setup::pin_starts(&mut players, &pins, max_players, &spots);
        }
        GameSetup { map: map.to_string(), players, local_player: local, seed, mission: None, rules: self.rules.clone(), conquest: None, scenario: None }
    }
}

/// "5 min ago", "3 h ago", "2 days ago".
/// The emblem of an empty list of records, in `rect`: a disk for saved games, a film reel for
/// replays, stamped as the interface's icons are (a dark drop under them).
/// The order of the saved games and replays page's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RecordSort {
    Newest,
    Oldest,
    Longest,
    Name,
}

impl RecordSort {
    const ALL: [Self; 4] = [Self::Newest, Self::Oldest, Self::Longest, Self::Name];

    fn label(self) -> &'static str {
        match self {
            Self::Newest => n("Newest first"),
            Self::Oldest => n("Oldest first"),
            Self::Longest => n("Longest first"),
            Self::Name => n("By name"),
        }
    }
}

/// A record's battlefield (the map `name`), at the head of its row: the middle of its picture in a
/// steel rim, `alpha` of its colours. Of a map no longer here, the emblem of its kind of record.
fn record_picture(ui: &mut Ui, assets: &Assets, name: &str, save: bool, alpha: f32) {
    const SIZE: egui::Vec2 = vec2(82.0, 46.0);
    let (rect, _) = ui.allocate_exact_size(SIZE + egui::Vec2::splat(4.0), Sense::hover());
    // (Read and drawn only for the rows in sight.)
    if !ui.is_rect_visible(rect) {
        return;
    }
    let inside = rect.shrink(2.0);
    ui.painter().add(ta_ui::metal::well(inside, INSET));
    let picture = assets.maps.iter().any(|m| m.name.eq_ignore_ascii_case(name)).then(|| crate::map_preview::picture_soon(ui.ctx(), assets, name, SIZE.x * 1.5)).flatten();
    match picture {
        Some(picture) => {
            ui.painter().image(picture.texture.id(), inside, picture.filling(SIZE.x / SIZE.y), Color32::WHITE.gamma_multiply(alpha));
            ui.painter().rect_stroke(inside, CornerRadius::ZERO, Stroke::new(1.0, Color32::from_black_alpha(150)), StrokeKind::Inside);
        }
        None => records_emblem(ui.painter(), Rect::from_center_size(inside.center(), egui::Vec2::splat(26.0)), save, STEEL_DIM),
    }
    ui.painter().rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.5, ta_ui::metal::STEEL_EDGE), StrokeKind::Inside);
    ui.painter().rect_stroke(rect.shrink(0.5), CornerRadius::ZERO, Stroke::new(1.0, LINE_HI), StrokeKind::Inside);
}

fn records_emblem(painter: &egui::Painter, rect: Rect, save: bool, color: Color32) {
    let s = rect.width() / 64.0;
    let p = |x: f32, y: f32| rect.min + vec2(x * s, y * s);
    let hollow = INSET;
    for (offset, color) in [(vec2(0.0, 1.5), Color32::from_black_alpha(170)), (egui::Vec2::ZERO, color)] {
        let q = |x: f32, y: f32| p(x, y) + offset;
        if save {
            // A disk: its corner cut, the shutter at its top, the label window below.
            painter.add(egui::Shape::convex_polygon(vec![q(8.0, 8.0), q(46.0, 8.0), q(56.0, 18.0), q(56.0, 56.0), q(8.0, 56.0)], color, Stroke::NONE));
            if offset == egui::Vec2::ZERO {
                painter.rect_filled(Rect::from_min_max(q(18.0, 8.0), q(42.0, 22.0)), CornerRadius::ZERO, hollow);
                painter.rect_filled(Rect::from_min_max(q(34.0, 10.0), q(39.0, 19.0)), CornerRadius::ZERO, color);
                painter.rect_filled(Rect::from_min_max(q(16.0, 32.0), q(48.0, 50.0)), CornerRadius::ZERO, hollow);
            }
        } else {
            // A film reel: windows round its hub, the film running off it.
            painter.rect_filled(Rect::from_min_max(q(29.0, 50.0), q(60.0, 60.0)), CornerRadius::ZERO, color);
            painter.circle_filled(q(29.0, 29.0), 24.0 * s, color);
            if offset == egui::Vec2::ZERO {
                painter.circle_filled(q(29.0, 29.0), 4.0 * s, hollow);
                for k in 0..6 {
                    let a = (-90.0 + 60.0 * k as f32).to_radians();
                    painter.circle_filled(q(29.0 + 14.0 * a.cos(), 29.0 + 14.0 * a.sin()), 6.2 * s, hollow);
                }
                for x in [36.0, 44.0, 52.0] {
                    painter.rect_filled(Rect::from_min_max(q(x, 53.0), q(x + 4.0, 57.0)), CornerRadius::ZERO, hollow);
                }
            }
        }
    }
}

/// A saved game or replay in the list as it is headed: whether it is the game's autosave (its file
/// `autosave.tasav`, tagged AUTOSAVE), and its title, the battle's (earlier versions began an
/// autosave's "Autosave · ", in English whatever the language).
pub(crate) fn record_heading<'a>(path: &std::path::Path, save: bool, title: &'a str) -> (bool, &'a str) {
    let autosave = save && path.file_stem().is_some_and(|stem| stem.eq_ignore_ascii_case("autosave"));
    let title = if autosave { title.strip_prefix("Autosave · ").filter(|battle| !battle.trim().is_empty()).unwrap_or(title) } else { title };
    (autosave, title)
}

fn format_age(unix: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let s = now.saturating_sub(unix);
    match s {
        0..60 => t("just now").to_string(),
        60..3600 => tf("{n} min ago", &[("n", &(s / 60))]),
        3600..86400 => tf("{n} h ago", &[("n", &(s / 3600))]),
        86400..172800 => t("yesterday").to_string(),
        _ => tf("{n} days ago", &[("n", &(s / 86400))]),
    }
}
