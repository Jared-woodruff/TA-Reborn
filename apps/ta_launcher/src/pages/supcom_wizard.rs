//! The Supreme Commander dialog's wizard (`crate::supcom_wizard`), in the dialog's own plate: its
//! steps (the game found, what to make, the import, what it came to), what drives its import from
//! the app's update ([`LauncherApp::wizard_tick`]: each part's choice set as its tab would set it,
//! then its tab's own import started, once the part before has ended), and its ways in: the Mods
//! page's offer of it and UPDATE ALL there, and the tabs' own.

use std::collections::BTreeSet;
use std::path::PathBuf;

use egui::{Color32, CornerRadius, RichText, ScrollArea, Sense, Stroke, Ui, vec2};
use ta_ui::i18n::{n, t, tf};
use ta_ui::panel::{Exit, Panel};
use ta_ui::tooltip::TooltipExt as _;

use super::supcom::{Asked, Pick, beside, failed_list, low, pick_card, progress_words};
use super::supcom_made::{Raised, Tile, TileBox};
use super::supcom_stage::{Caption, Scene, Shown, coming_now};
use crate::app::{Action, LauncherApp};
use crate::supcom::{self, Installed, Phase, State, Tab, Went};
use crate::supcom_wizard::{Fate, Kind, ORDER, Part, Step};
use crate::theme::*;
use crate::widgets::{self, ActionButton, Glyph, Mark};

/// The wizard's size at most: as large on every step, for the picture on its stage.
const WIDTH: f32 = 1160.0;
const HEIGHT: f32 = 780.0;
/// The footer's height until it has been laid out (its row of buttons).
const FOOTER: f32 = 44.0;
/// A part's picture in the choice's cards, and a card's height at least.
const PICTURE: f32 = 56.0;
const ROW: f32 = PICTURE + 16.0;

/// What a part of the wizard makes, as its tab's look found it.
pub(crate) enum Choice {
    /// Its look not in yet.
    Looking,
    /// The game not found.
    NoGame,
    /// What it makes (`chosen`), in words, and about what it takes on the disk and how long to
    /// make (seconds), as its tab estimates them.
    Make { chosen: Chosen, detail: String, bytes: u64, seconds: u64 },
    /// Nothing to make: why (an update of maps no longer in the game's folder nor the player's).
    Nothing(String),
    /// It cannot be made from this copy of the game: why.
    Cannot(String),
}

/// What a part's import is given to make: its tab's choice.
pub(crate) enum Chosen {
    Maps(BTreeSet<PathBuf>),
    Factions(BTreeSet<String>),
    /// The music, the menus' look: made whole.
    Whole,
}

/// What the wizard's footer shows, taken before it is drawn.
struct Footer {
    step: Step,
    kind: Kind,
    /// Why IMPORT cannot be pressed now (on the game's step: what is waited for), in words beside it.
    why: Option<String>,
    /// What the parts ticked take, where it can be.
    takes: Option<String>,
    /// The part in hand, STOP pressed, and the part in hand installing what it made.
    in_hand: Option<Tab>,
    stopping: bool,
    installing: bool,
    /// The factions or the maps were made: PLAY starts a skirmish's setup, on one of the maps
    /// made where there are some (its name, as the game lists it).
    skirmish: bool,
    map: Option<String>,
    /// Why PLAY cannot be pressed now.
    play: Option<&'static str>,
    /// UPDATE ALL's import held until the game is found: nothing to stop.
    awaiting: bool,
}

impl LauncherApp {
    /// The wizard in the dialog's place of the tabs (the dialog's own plate, its size the same on
    /// every step, its buttons in sight under a body that scrolls).
    pub(super) fn wizard_dialog(&mut self, ctx: &egui::Context) {
        let width = (ctx.content_rect().width() - 80.0).clamp(1.0, WIDTH);
        let height = (ctx.content_rect().height() - 24.0).clamp(1.0, HEIGHT);
        let footer = self.wizard_footer_state();
        let footer_id = egui::Id::new("launcher_supcom_wizard_footer");
        let footer_height = ctx.data(|d| d.get_temp::<f32>(footer_id)).unwrap_or(FOOTER);
        let mut actions = Vec::new();
        let mut asked = Asked::default();
        let panel = Panel::new("SUPREME COMMANDER").exit(Exit::Close).width(width).max_height(height).low(low(ctx));
        let response = ta_ui::panel::modal_with_footer(ctx, "launcher_supcom", panel, true, footer_height, |ui| self.wizard_body(ui, &mut actions), |ui| {
            let laid = ui.scope(|ui| wizard_footer(ui, &footer, &mut asked)).response.rect.height();
            if (laid - footer_height).abs() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(footer_id, laid));
                ui.ctx().request_discard("the Supreme Commander wizard's footer changed its height");
            }
        });
        // (Not while the question over it is up: Escape is its.)
        if (response.exit && self.supcom.confirm_replace.is_none()) || asked.close {
            self.supcom.close();
        }
        for a in actions.into_iter().chain(asked.actions) {
            self.push(a);
        }
    }

    /// The wizard's body: its steps in a row, and the one shown under them, scrolling there.
    fn wizard_body(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        ui.spacing_mut().item_spacing.y = 6.0;
        let (kind, step) = (self.supcom.wizard.kind, self.supcom.wizard.step);
        // (With little height the step shown is named alone. What else there is to do on the choice's stands at the
        // row's end: the tabs, and which copy of the game it is.)
        let low = low(ui.ctx());
        ui.horizontal(|ui| {
            steps_row(ui, kind, step, low || ui.available_width() < 560.0);
            if step == Step::Choose {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    self.source_mark(ui);
                    self.in_detail(ui, actions);
                });
            }
        });
        if !low {
            ui.add_space(space::XS);
        }
        // (All the room left: the dialog as tall on every step.)
        let room = (ui.available_height() - 1.0).max(ROW);
        let area = ScrollArea::vertical().id_salt(("supcom_wizard", step.label())).max_height(room).min_scrolled_height(room).auto_shrink([false, false]);
        ta_ui::scroll::show(ui, area, ta_ui::scroll::Behind::Plate, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            match step {
                Step::Game => self.wizard_game(ui, actions, room),
                Step::Choose => self.wizard_choose(ui, actions, room),
                Step::Import | Step::Done => self.wizard_parts(ui, actions, room),
            }
        });
    }

    /// The game's step: what the wizard does, and the scope over the parts it makes, dark, while a copy of the game is
    /// looked for (found, what to make is shown by itself: [`LauncherApp::wizard_tick`]); or what is needed without one.
    fn wizard_game(&mut self, ui: &mut Ui, actions: &mut Vec<Action>, room: f32) {
        let top = ui.cursor().min.y;
        ui.add(egui::Label::new(RichText::new(t("Supreme Commander: Forged Alliance's factions, maps, soundtrack and look for the menus, made into TA Reborn's from your own copy of the game: one after another, each into a mod of its own, turned on once made.")).color(TEXT)).wrap());
        ui.add_space(space::XS);
        let failed = self.supcom.look_failed_at(Tab::Maps);
        let missing = self.supcom.game_at(Tab::Maps) == Some(None) || failed;
        // (A folder chosen is looked through: that is looking, too.)
        let checking = self.supcom.checking().map(|folder| tf("Looking through {folder}…", &[("folder", &folder.display())]));
        let left = room - (ui.cursor().min.y - top);
        if missing && !failed && checking.is_none() && self.game_missing(ui, actions, left) {
            return;
        }
        let tiles = ORDER.map(|tab| Tile { words: vec![(what_it_is(tab).to_string(), STEEL)], ..Tile::of(tab) });
        let shown = |looking: bool, title: String| Shown { scene: Scene::Scope { looking }, caption: Caption { title, ..Default::default() }, part: None };
        // (Looked for, the stage says so, where there is room for it; else its line does.)
        if !missing || checking.is_some() {
            let title = checking.unwrap_or_else(|| t("Looking for Supreme Commander: Forged Alliance…").to_string());
            if self.stage_and_plates(ui, left, &tiles, |_, _| shown(true, title)).is_ok() {
                return;
            }
        }
        self.supcom_source_of(ui, actions, Tab::Maps, false);
        ui.add_space(space::S);
        let left = room - (ui.cursor().min.y - top);
        if self.stage_and_plates(ui, left, &tiles, |_, _| shown(false, String::new())).is_err() && !missing {
            // (No room for them either, nothing: they are told of on the next step.)
            let _ = self.part_tiles(ui, left, &tiles);
        }
    }

    /// What to make: the parts offered side by side, ticked, each with what it makes and takes (or why it cannot be
    /// made), under the stage that shows what each brings; which copy of the game they are made from, and the way to the
    /// tabs to choose in detail.
    fn wizard_choose(&mut self, ui: &mut Ui, actions: &mut Vec<Action>, room: f32) {
        let top = ui.cursor().min.y;
        if !low(ui.ctx()) {
            let words = match self.supcom.wizard.kind {
                Kind::Rest => t("The parts not imported yet: each one ticked is made in turn, into a mod of its own, turned on once made."),
                _ => t("Each part ticked is made in turn, into a mod of its own, turned on once made."),
            };
            ui.add(egui::Label::new(RichText::new(words).color(TEXT)).wrap());
        }
        if !self.source_known(ui.ctx()) {
            self.supcom_source_of(ui, actions, Tab::Maps, false);
            ui.add_space(space::S);
        }
        let choices: Vec<(Tab, Choice)> = self.supcom.wizard.offered.iter().map(|&tab| (tab, self.wizard_choice(tab))).collect();
        let tiles: Vec<Tile> = choices.iter().map(|(tab, choice)| self.choice_tile(*tab, choice)).collect();
        let left = room - (ui.cursor().min.y - top);
        let staged = self.stage_and_plates(ui, left, &tiles, |app, ctx| app.choice_shown(ctx, &choices));
        match staged.or_else(|()| self.part_tiles(ui, left, &tiles)) {
            Ok(None) => {}
            Ok(Some(tab)) => {
                let on = !self.supcom.wizard.is_ticked(tab);
                self.supcom.wizard.tick(tab, on);
            }
            // (No height for the pictures: a row each, their pictures small.)
            Err(()) => {
                let width = ui.available_width();
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    for (tab, choice) in &choices {
                        self.part_card(ui, *tab, choice, width);
                    }
                });
            }
        }
    }

    /// What the stage shows of the `choices`: what each part that can be made brings, the one looked at or each in turn.
    fn choice_shown(&mut self, ctx: &egui::Context, choices: &[(Tab, Choice)]) -> Shown {
        let offered: Vec<Tab> = choices.iter().filter(|(_, choice)| matches!(choice, Choice::Make { .. })).map(|(tab, _)| *tab).collect();
        let part = self.part_in_turn(ctx, &offered);
        let Some((tab, Choice::Make { detail, bytes, seconds, .. })) = choices.iter().find(|(tab, _)| Some(*tab) == part) else {
            let looking = choices.iter().any(|(_, choice)| matches!(choice, Choice::Looking));
            return Shown { scene: Scene::Scope { looking }, caption: Caption::default(), part: None };
        };
        let end = format!("{} · {}", supcom::size_text(*bytes), supcom::time_text(*seconds));
        Shown { scene: Scene::Part(*tab), caption: Caption { title: t(tab.label()).to_string(), words: detail.clone(), end }, part }
    }

    /// CHOOSE IN DETAIL…, the way to the tabs.
    fn in_detail(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        if widgets::text_link(ui, "CHOOSE IN DETAIL…").hover_tip(t("The dialog's tabs: the maps one by one (your own too), the factions you choose, each part made or made again on its own.")).clicked() {
            actions.push(Action::SupcomTabs);
        }
    }

    /// What is said of a part in the choice: what it makes and takes, or why it cannot be made, a line each, and
    /// what holds it unticked, where something does.
    fn choice_lines(&self, tab: Tab, choice: &Choice) -> (Vec<(String, Color32)>, Option<String>) {
        let looking = || t("Looking for Supreme Commander: Forged Alliance…").to_string();
        let missing = || t("Waiting for Supreme Commander: Forged Alliance to be found.").to_string();
        match choice {
            Choice::Looking => (vec![(looking(), STEEL)], Some(looking())),
            Choice::NoGame => (vec![(missing(), WARN)], Some(missing())),
            Choice::Nothing(words) => (vec![(words.clone(), STEEL)], Some(words.clone())),
            Choice::Cannot(why) => (vec![(why.clone(), WARN)], Some(why.clone())),
            Choice::Make { detail, bytes, seconds, .. } => {
                if let Some(blocked) = self.part_blocked_for_good(tab) {
                    return (vec![(detail.clone(), TEXT), (blocked.to_string(), WARN)], Some(blocked.to_string()));
                }
                let estimate = tf("About {size} on the disk, {time} to make", &[("size", &supcom::size_text(*bytes)), ("time", &supcom::time_text(*seconds))]);
                let mut lines = vec![(detail.clone(), TEXT), (estimate, STEEL)];
                // (What it switches in the settings once made, said before it is.)
                if let Some(switch) = self.part_switches(tab) {
                    lines.push((switch.to_string(), CREAM));
                }
                (lines, None)
            }
        }
    }

    /// A part of the choice as its picture shows it: what it makes and takes in a few words under it, all there is
    /// to say of that under the pointer (and for a screen reader).
    fn choice_tile(&self, tab: Tab, choice: &Choice) -> Tile {
        let (mut words, held) = self.choice_lines(tab, choice);
        let said: Vec<&str> = words.iter().map(|(words, _)| words.as_str()).collect();
        let spoken = std::iter::once(t(tab.label())).chain(said.iter().copied()).collect::<Vec<_>>().join(", ");
        let more = said.join("\n\n");
        if let Choice::Make { chosen, bytes, seconds, .. } = choice {
            let few = self.few_words(tab, chosen);
            if !few.is_empty() {
                words[0].0 = few;
            }
            if held.is_none() {
                words[1].0 = format!("{} · {}", supcom::size_text(*bytes), supcom::time_text(*seconds));
                if let Some(switch) = words.get_mut(2) {
                    let setting = if tab == Tab::Music { t("SOUNDTRACK") } else { t("MENU THEME") };
                    switch.0 = tf("Switches {setting} to it", &[("setting", &setting)]);
                }
            }
        }
        let ticked = held.is_none() && self.supcom.wizard.is_ticked(tab);
        Tile { raised: if ticked { Raised::WHOLE } else { Raised::DARK }, words, more, pick: Some(TileBox { ticked, held, spoken }), ..Tile::of(tab) }
    }

    /// What the part `tab` makes of what is `chosen` for it, in a few words (none where only its own sentence says
    /// it).
    fn few_words(&self, tab: Tab, chosen: &Chosen) -> String {
        match (tab, chosen) {
            (_, Chosen::Factions(sides)) if sides.len() > 1 => {
                let units: usize = self.supcom.factions.found().map_or(0, |found| found.factions.iter().filter(|e| sides.contains(e.side())).map(|e| e.units()).sum());
                tf("{n} factions, {units} units", &[("n", &sides.len()), ("units", &ta_ui::i18n::grouped(units as u64))])
            }
            (_, Chosen::Maps(folders)) if folders.len() > 1 => tf("{n} skirmish maps", &[("n", &folders.len())]),
            (Tab::Music, Chosen::Whole) => self.supcom.music.found().map(|found| {
                tf("{n} tracks, {minutes} minutes", &[("n", &found.tracks.len()), ("minutes", &((found.seconds() / 60.0).round() as u64))])
            }).unwrap_or_default(),
            (Tab::Menus, Chosen::Whole) => self.supcom.menus.found().and_then(|found| found.contents.as_ref().map(|c| {
                if c.film {
                    tf("Its film, panels, {pictures} pictures and {sounds} sounds", &[("pictures", &c.pictures.len()), ("sounds", &c.sounds.len())])
                } else {
                    tf("Its colours, {pictures} pictures and {sounds} sounds", &[("pictures", &c.pictures.len()), ("sounds", &c.sounds.len())])
                }
            })).unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// A part's row in the choice, where there is no height for its picture: its box (ticked: it is made), a small
    /// picture, its name, what it makes and takes; held unticked, and said why, where it cannot be made.
    fn part_card(&mut self, ui: &mut Ui, tab: Tab, choice: &Choice, width: f32) {
        let (lines, held) = self.choice_lines(tab, choice);
        let lines: Vec<(&str, Color32)> = lines.iter().map(|(words, colour)| (words.as_str(), *colour)).collect();
        let mut ticked = held.is_none() && self.supcom.wizard.is_ticked(tab);
        let (picture, glyph) = self.part_picture(ui.ctx(), tab, choice);
        let title = t(tab.label());
        let spoken = std::iter::once(title).chain(lines.iter().map(|(words, _)| *words)).collect::<Vec<_>>().join(", ");
        let pick = Pick { id: egui::Id::new(("supcom_wizard_part", tab.label())), width, height: ROW, picture, glyph, picture_side: PICTURE, title, lines: &lines, spoken: &spoken, held: held.as_deref() };
        let (toggled, _) = pick_card(ui, &pick, &mut ticked);
        if toggled && held.is_none() {
            self.supcom.wizard.tick(tab, ticked);
        }
    }

    /// A part's picture in its card: a map of those it makes (Seton's Clutch where it is one), a
    /// faction's commander, one of the menus' pictures; the music a loudspeaker.
    fn part_picture(&mut self, ctx: &egui::Context, tab: Tab, choice: &Choice) -> (Option<egui::TextureHandle>, Option<Glyph>) {
        match (tab, choice) {
            (Tab::Maps, Choice::Make { chosen: Chosen::Maps(folders), .. }) => {
                let shown = folders.iter().find(|f| f.file_name().is_some_and(|n| n.eq_ignore_ascii_case("SCMP_009"))).or_else(|| folders.iter().next()).cloned();
                (shown.and_then(|folder| self.supcom.texture(ctx, &folder)), None)
            }
            (Tab::Factions, Choice::Make { chosen: Chosen::Factions(sides), .. }) => {
                let side = self.supcom.factions.found().and_then(|found| found.factions.iter().map(|e| e.side()).find(|side| sides.contains(*side)));
                (side.and_then(|side| self.supcom.factions.texture(ctx, side)), None)
            }
            (Tab::Menus, Choice::Make { .. }) => {
                let first = self.supcom.menus.found().and_then(|found| found.contents.as_ref().and_then(|c| c.pictures.first().copied()));
                (first.and_then(|name| self.supcom.menus.texture(ctx, name)), None)
            }
            (Tab::Music, _) => (None, Some(Glyph::Speaker)),
            _ => (None, None),
        }
    }

    /// The import's step and its last: what is made on the stage as it is made, and each part's picture under it as it
    /// stands (dark until its turn, raised as it is made, in its colours with a tick once it is), with its words; over them
    /// how far all of it is, and under them at the last what could not be made and what to do next. Without the game, what
    /// is needed: the import waits for it.
    fn wizard_parts(&mut self, ui: &mut Ui, actions: &mut Vec<Action>, room: f32) {
        let top = ui.cursor().min.y;
        let done = self.supcom.wizard.step == Step::Done;
        let words = match (done, self.supcom.wizard.kind) {
            (true, _) => t("What each part came to: those made are installed, and turned on."),
            (false, Kind::Update) => t("Each part an older TA Reborn made is made again from your copy of the game, in turn, as before."),
            (false, _) => t("Each part ticked is made in turn, into a mod of its own, turned on once made."),
        };
        // (UPDATE ALL held until the game is found: what is needed, each part waiting for it.)
        let awaiting = self.supcom.wizard.awaiting_game;
        let waiting_for_game = !done && (awaiting || self.supcom.wizard.next().is_some_and(|tab| self.supcom.game_at(tab) == Some(None)));
        if done || awaiting || waiting_for_game {
            ui.add(egui::Label::new(RichText::new(words).color(TEXT)).wrap());
            if waiting_for_game {
                self.supcom_source_of(ui, actions, Tab::Maps, false);
            }
        } else {
            self.wizard_under_way(ui, words);
        }
        ui.add_space(space::S);
        let stopping = self.supcom.wizard.stopping;
        let parts: Vec<Part> = if awaiting {
            let why = self.wizard_game_why().unwrap_or_default();
            self.supcom.wizard.offered.iter().map(|&tab| Part { tab, fate: Fate::Waiting(Some(why.clone())), estimate: None }).collect()
        } else {
            self.supcom.wizard.parts.clone()
        };
        // (Under them at the last: what could not be made, folded, and what to do next.)
        let next = done.then(|| t("SUPREME COMMANDER… on the Mods and Maps pages makes or removes each part on its own: more of the game's maps and your own, the factions you choose, a part made again."));
        let folded = parts.iter().filter(|part| matches!(&part.fate, Fate::Ended { failed, .. } if !failed.is_empty())).count();
        let under = next.map_or(0.0, |next| widgets::wrapped_galley(ui, RichText::new(next), ui.available_width()).size().y + space::M + 6.0) + folded as f32 * 26.0;
        let left = room - (ui.cursor().min.y - top) - under;
        let tiles: Vec<Tile> = parts.iter().map(|part| self.fate_tile(ui.ctx(), part, stopping, done)).collect();
        let staged = self.stage_and_plates(ui, left, &tiles, |app, ctx| app.parts_shown(ctx, &parts, done)).is_ok();
        if !staged && self.part_tiles(ui, left, &tiles).is_err() {
            for part in &parts {
                self.part_line(ui, part, stopping);
            }
        } else {
            for part in &parts {
                if let Fate::Ended { failed, .. } = &part.fate {
                    failed_list(ui, part.tab, failed, "supcom_wizard_failed");
                }
            }
        }
        if let Some(next) = next {
            ui.add_space(space::XS);
            ui.add(egui::Label::new(RichText::new(next).color(STEEL)).wrap());
        }
        // (Without the stage: its maps in hand, all of them come up in what room is left; nothing where the parts have
        // taken it all.)
        let maps = !staged && !done && self.supcom.wizard.fate(Tab::Maps) == Some(&Fate::Making);
        let shown = ta_ui::motion::glide(ui.ctx(), egui::Id::new("supcom_wizard_wall"), if maps { 1.0 } else { 0.0 }, 0.4);
        let left = room - (ui.cursor().min.y - top) - 2.0 * space::S;
        if maps && left >= super::supcom_made::LEAST_SHEET {
            ui.add_space(space::S);
            ui.scope(|ui| {
                ui.multiply_opacity(shown);
                self.maps_wall(ui, left);
            });
        }
    }

    /// What the stage shows of the import's `parts`: the thing in hand; before and between them what the next brings; at the
    /// last (`done`) what was made, the part looked at or each in turn, with what it came to.
    fn parts_shown(&mut self, ctx: &egui::Context, parts: &[Part], done: bool) -> Shown {
        if done {
            let made = |part: &&Part| matches!(part.fate, Fate::Ended { went: Went::Well | Went::Partly, .. });
            let offered: Vec<Tab> = parts.iter().filter(made).map(|part| part.tab).collect();
            let part = self.part_in_turn(ctx, &offered);
            let words = part.and_then(|tab| parts.iter().find(|part| part.tab == tab)).and_then(|part| match &part.fate {
                Fate::Ended { words, .. } => Some(words.clone()),
                _ => None,
            });
            let title = part.map(|tab| t(tab.label()).to_string()).unwrap_or_default();
            return Shown { scene: part.map_or(Scene::Scope { looking: false }, Scene::Part), caption: Caption { title, words: words.unwrap_or_default(), end: String::new() }, part };
        }
        let Some(tab) = self.supcom.wizard.in_hand().or_else(|| self.supcom.wizard.next()) else {
            return Shown { scene: Scene::Scope { looking: self.supcom.scanning_at(Tab::Maps) }, caption: Caption::default(), part: None };
        };
        if self.supcom.wizard.fate(tab) != Some(&Fate::Making) {
            return Shown { scene: Scene::Part(tab), caption: Caption { title: t(tab.label()).to_string(), ..Default::default() }, part: Some(tab) };
        }
        self.making_shown(tab)
    }

    /// What the stage shows of the part `tab` while it is made: the thing in hand, by its name.
    pub(super) fn making_shown(&self, tab: Tab) -> Shown {
        let label = || t(tab.label()).to_string();
        let progress = self.supcom.progress_at(tab);
        // (The thing in hand by its name; before the first and after the last, what is done.)
        let named = progress.phase == Phase::Making && !progress.current.is_empty();
        let count = if named { tf("{i} of {n}", &[("i", &progress.number()), ("n", &progress.total)]) } else { String::new() };
        let saying = || progress_words(tab, &progress, self.supcom.stopping_at(tab));
        let (scene, title, words) = match tab {
            Tab::Factions => {
                let chosen = self.supcom.factions.chosen_entries();
                let at = coming_now(&progress.unit, chosen.first().map(|entry| entry.side()));
                let side = crate::supcom_reel::FORCES[at].side;
                // (Its faction's name stands before a unit's own: it is said under it here.)
                let unit = progress.current.strip_prefix(side).map_or(progress.current.as_str(), str::trim_start);
                (Scene::Coming(at), if named { unit.to_string() } else { label() }, if named { side.to_string() } else { saying() })
            }
            Tab::Maps if named || progress.phase == Phase::Installing => return Shown { scene: Scene::Painting, caption: Caption::default(), part: Some(tab) },
            Tab::Music if named => (Scene::Part(tab), progress.current.clone(), label()),
            _ => (Scene::Part(tab), label(), saying()),
        };
        Shown { scene, caption: Caption { title, words, end: count }, part: Some(tab) }
    }

    /// The import under way, over its parts: which of how many is in hand (`words` between two), about how long is
    /// left, and a rail for all of them.
    fn wizard_under_way(&mut self, ui: &mut Ui, words: &str) {
        let wizard = &self.supcom.wizard;
        let words = match wizard.part_number().zip(wizard.in_hand()) {
            Some(((n, count), tab)) => tf("Making part {n} of {count}: {part}.", &[("n", &n), ("count", &count), ("part", &t(tab.part()))]),
            None => words.to_string(),
        };
        let share = self.wizard_share();
        // (The time first, at the line's end; the words in what is left of it.)
        let (mut line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        if let Some((_, left)) = share {
            let mut end = ui.new_child(egui::UiBuilder::new().max_rect(line).layout(egui::Layout::right_to_left(egui::Align::Center)));
            end.label(RichText::new(supcom::time_text(left)).font(strong(14.0)).color(CREAM_BRIGHT));
            end.label(widgets::caption("TIME LEFT"));
            line.max.x = (end.min_rect().left() - space::L).max(line.left() + 1.0);
        }
        ui.new_child(egui::UiBuilder::new().max_rect(line).layout(egui::Layout::left_to_right(egui::Align::Center)))
            .add(egui::Label::new(RichText::new(words).color(TEXT)).truncate());
        let (rail, response) = ui.allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover());
        let share = share.map(|(share, _)| ta_ui::motion::glide(ui.ctx(), egui::Id::new("supcom_wizard_share"), share, 0.4));
        ta_ui::progress::paint(ui, rail, share, true);
        if let Some((bytes, seconds)) = self.wizard_total() {
            response.hover_tip(tf("In all: about {size} on the disk, and {time} to make.", &[("size", &supcom::size_text(bytes)), ("time", &supcom::time_text(seconds))]));
        }
    }

    /// A part of the import as its picture shows it: how far it is raised, what became of it, and its words (what it
    /// made, and what that switched once the whole import is `done`; all there is to say of it under the pointer).
    fn fate_tile(&self, ctx: &egui::Context, part: &Part, stopping: bool, done: bool) -> Tile {
        let tab = part.tab;
        let left = || (t("Not made: the import was stopped before it.").to_string(), STEEL);
        let (raised, mark, words, lines) = match &part.fate {
            Fate::Waiting(_) if stopping => (Raised::DARK, None, left(), None),
            Fate::Waiting(Some(why)) => (Raised::DARK, None, (why.clone(), STEEL), None),
            Fate::Waiting(None) => (Raised::DARK, None, (t("Waiting").to_string(), STEEL), None),
            Fate::Asking => (Raised::DARK, None, (t("Waiting for your answer: another mod of its id is installed.").to_string(), WARN), None),
            Fate::Making => {
                let progress = self.supcom.progress_at(tab);
                (Raised::to(self.part_share(ctx, tab)), None, (progress_words(tab, &progress, self.supcom.stopping_at(tab)), TEXT), Some(2))
            }
            Fate::Ended { went, words, .. } => {
                let (raised, mark) = match went {
                    Went::Well => (Raised::WHOLE, Some((Glyph::Tick, GREEN))),
                    Went::Partly => (Raised::WHOLE, Some((Glyph::Tick, WARN))),
                    Went::Badly => (Raised::DARK, Some((Glyph::Close, RED))),
                    Went::Nothing => (Raised::DARK, None),
                };
                // (The tick says it went well: its words are to be read, not a sign.)
                (raised, mark, (words.clone(), if *went == Went::Well { TEXT } else { went.colour() }), None)
            }
            Fate::Failed(why) => (Raised::DARK, Some((Glyph::Close, RED)), (why.clone(), RED), None),
            Fate::Left => (Raised::DARK, None, left(), None),
        };
        if let Fate::Ended { went: Went::Well, words: said, short, .. } = &part.fate && !short.is_empty() {
            let words = short.iter().take(if done { short.len() } else { 1 }).enumerate().map(|(i, line)| (line.clone(), if i == 0 { TEXT } else { STEEL })).collect();
            return Tile { raised, mark, words, lines, more: said.clone(), ..Tile::of(tab) };
        }
        Tile { raised, mark, words: vec![words], lines, ..Tile::of(tab) }
    }

    /// A part of the import as it stands: its mark, its name, and its words (its progress and rail
    /// while it is made; its import's own words once made, what it could not make folded under
    /// them).
    fn part_line(&mut self, ui: &mut Ui, part: &Part, stopping: bool) {
        let tab = part.tab;
        egui::Frame::new().fill(Color32::from_black_alpha(60)).stroke(Stroke::new(1.0, LINE)).corner_radius(CornerRadius::ZERO).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                fate_mark(ui, &part.fate);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.label(RichText::new(t(tab.label())).font(strong(14.0)).color(TEXT_BRIGHT));
                    let line = |ui: &mut Ui, words: &str, colour: Color32| {
                        ui.add(egui::Label::new(RichText::new(words).color(colour)).wrap());
                    };
                    match &part.fate {
                        Fate::Waiting(_) if stopping => line(ui, t("Not made: the import was stopped before it."), STEEL),
                        Fate::Waiting(Some(why)) => line(ui, why, STEEL),
                        Fate::Waiting(None) => line(ui, t("Waiting"), STEEL),
                        Fate::Asking => line(ui, t("Waiting for your answer: another mod of its id is installed."), WARN),
                        Fate::Making => {
                            let progress = self.supcom.progress_at(tab);
                            line(ui, &progress_words(tab, &progress, self.supcom.stopping_at(tab)), TEXT);
                            let (rail, _) = ui.allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover());
                            ta_ui::progress::paint(ui, rail, progress.fraction(), true);
                        }
                        Fate::Ended { went, words, failed, .. } => {
                            line(ui, words, went.colour());
                            failed_list(ui, tab, failed, "supcom_wizard_failed");
                        }
                        Fate::Failed(why) => line(ui, why, RED),
                        Fate::Left => line(ui, t("Not made: the import was stopped before it."), STEEL),
                    }
                });
            });
        });
    }

    /// What the import's parts take in all, about (bytes on the disk, seconds to make): each
    /// started as its choice was then, each still waiting as its choice is now; none where none
    /// is known.
    fn wizard_total(&self) -> Option<(u64, u64)> {
        let mut known = false;
        let (mut bytes, mut seconds) = (0u64, 0u64);
        for part in &self.supcom.wizard.parts {
            let estimate = match (&part.fate, part.estimate) {
                (Fate::Failed(_) | Fate::Left, _) => None,
                (_, Some(estimate)) => Some(estimate),
                (Fate::Waiting(_), None) => match self.wizard_choice(part.tab) {
                    Choice::Make { bytes, seconds, .. } => Some((bytes, seconds)),
                    _ => None,
                },
                _ => None,
            };
            if let Some((b, s)) = estimate {
                (known, bytes, seconds) = (true, bytes + b, seconds + s);
            }
        }
        known.then_some((bytes, seconds))
    }

    /// What the parts ticked take in all, in words; none with nothing ticked that can be made.
    fn wizard_takes(&self) -> Option<String> {
        let wizard = &self.supcom.wizard;
        let (mut bytes, mut seconds, mut parts) = (0u64, 0u64, 0usize);
        for &tab in wizard.offered.iter().filter(|tab| wizard.is_ticked(**tab) && self.part_makeable(**tab)) {
            if let Choice::Make { bytes: b, seconds: s, .. } = self.wizard_choice(tab) {
                (bytes, seconds, parts) = (bytes + b, seconds + s, parts + 1);
            }
        }
        (parts > 0).then(|| tf("In all: about {size} on the disk, and {time} to make.", &[("size", &supcom::size_text(bytes)), ("time", &supcom::time_text(seconds))]))
    }

    /// What the wizard's footer shows.
    fn wizard_footer_state(&self) -> Footer {
        let wizard = &self.supcom.wizard;
        let in_hand = wizard.in_hand();
        let why = match wizard.step {
            Step::Game => self.wizard_game_why(),
            Step::Choose => self.wizard_import_why(),
            Step::Import if wizard.awaiting_game => self.wizard_game_why(),
            Step::Import | Step::Done => None,
        };
        let takes = (wizard.step == Step::Choose).then(|| self.wizard_takes()).flatten();
        let made = |tab: Tab| wizard.fate(tab).is_some_and(|f| matches!(f, Fate::Ended { went: Went::Well | Went::Partly, .. }));
        let play = if self.detection.install().is_none() {
            Some(t("Find your Total Annihilation install on the Play page first."))
        } else if self.game_running() {
            Some(t("The game is running."))
        } else {
            None
        };
        Footer {
            step: wizard.step,
            kind: wizard.kind,
            why,
            takes,
            in_hand,
            stopping: wizard.stopping,
            installing: in_hand.is_some_and(|tab| self.supcom.progress_at(tab).phase == Phase::Installing),
            skirmish: made(Tab::Factions) || made(Tab::Maps),
            map: made(Tab::Maps).then(|| self.map_made()).flatten(),
            play,
            awaiting: wizard.awaiting_game,
        }
    }

    /// A map the maps' part made, by its name as the game lists it: Seton's Clutch where it is
    /// one of them, else the first.
    fn map_made(&self) -> Option<String> {
        let made = &self.supcom.outcome.as_ref()?.made;
        let found = self.supcom.found()?;
        let entries: Vec<&supcom::Entry> = found.maps.iter().filter(|e| e.folder.file_name().is_some_and(|f| made.iter().any(|m| f.to_string_lossy().eq_ignore_ascii_case(m)))).collect();
        let entry = entries.iter().find(|e| e.folder.file_name().is_some_and(|f| f.eq_ignore_ascii_case("SCMP_009"))).or(entries.first())?;
        Some(ta_supcom::convert::stem(&entry.scenario, entry.players_own))
    }

    /// What the game's step waits for: the game being looked for, or not found.
    fn wizard_game_why(&self) -> Option<String> {
        if self.supcom.scanning_at(Tab::Maps) || self.supcom.checking().is_some() || self.supcom.game_at(Tab::Maps).is_none() {
            Some(t("Looking for Supreme Commander: Forged Alliance…").to_string())
        } else if self.supcom.game_at(Tab::Maps) == Some(None) {
            Some(t("Waiting for Supreme Commander: Forged Alliance to be found.").to_string())
        } else {
            None
        }
    }

    /// Why IMPORT cannot be pressed: nothing ticked that can be made (where none can be ticked,
    /// why: the game not found, say), a part still looked for, or what keeps the first part from
    /// starting now (the game running, an install, an import).
    fn wizard_import_why(&self) -> Option<String> {
        let ticked: Vec<Tab> = self.supcom.wizard.offered.iter().copied().filter(|tab| self.supcom.wizard.is_ticked(*tab)).collect();
        if ticked.iter().any(|tab| matches!(self.wizard_choice(*tab), Choice::Looking)) {
            return Some(t("Looking for Supreme Commander: Forged Alliance…").to_string());
        }
        let makeable: Vec<Tab> = ticked.into_iter().filter(|tab| self.part_makeable(*tab)).collect();
        let Some(first) = makeable.first() else { return Some(self.nothing_ticked_why()) };
        self.tab_blocked(*first).map(str::to_string)
    }

    /// Why nothing ticked can be made: a part to tick, where one can be; else why none can (each
    /// box held): the reason they share, the game not found say, or that each card says its own.
    fn nothing_ticked_why(&self) -> String {
        let offered = &self.supcom.wizard.offered;
        if offered.iter().any(|tab| self.part_makeable(*tab)) {
            return t("Tick a part to make.").to_string();
        }
        let reasons: Vec<String> = offered.iter().map(|&tab| match self.wizard_choice(tab) {
            Choice::Looking => t("Looking for Supreme Commander: Forged Alliance…").to_string(),
            Choice::NoGame => t("Waiting for Supreme Commander: Forged Alliance to be found.").to_string(),
            Choice::Nothing(why) | Choice::Cannot(why) => why,
            Choice::Make { .. } => self.part_blocked_for_good(tab).unwrap_or_default().to_string(),
        }).collect();
        match reasons.first() {
            Some(first) if reasons.iter().all(|why| why == first) => first.clone(),
            _ => t("None of the parts can be made now: each one says why.").to_string(),
        }
    }

    /// Whether the part `tab` can be made now, as its card shows it: something to make, nothing
    /// in its way for good.
    fn part_makeable(&self, tab: Tab) -> bool {
        matches!(self.wizard_choice(tab), Choice::Make { .. }) && self.part_blocked_for_good(tab).is_none()
    }

    /// What the part `tab` makes, as its tab's look found it: for the first import and the rest,
    /// the game's own maps not imported yet (the player's own are the MAPS tab's to choose) and
    /// every faction; for an update, the maps an older converter made and the factions the mod
    /// holds; the music and the menus' look whole.
    pub(crate) fn wizard_choice(&self, tab: Tab) -> Choice {
        let update = self.supcom.wizard.kind == Kind::Update;
        if self.supcom.scanning_at(tab) {
            return Choice::Looking;
        }
        match self.supcom.game_at(tab) {
            // (A look that failed says so, not that it is still looking.)
            None if self.supcom.look_failed_at(tab) => return Choice::Cannot(t("Looking for the game failed.").to_string()),
            None => return Choice::Looking,
            Some(None) => return Choice::NoGame,
            Some(Some(_)) => {}
        }
        match tab {
            Tab::Maps => {
                let Some(found) = self.supcom.found() else { return Choice::Looking };
                let only = self.supcom.wizard.maps_only.as_ref();
                let entries: Vec<&supcom::Entry> = found.maps.iter()
                    .filter(|e| if update { e.state == State::Outdated } else { !e.players_own && e.state != State::Imported })
                    .filter(|e| only.is_none_or(|names| e.folder.file_name().is_some_and(|f| names.iter().any(|n| f.to_string_lossy().eq_ignore_ascii_case(n)))))
                    .collect();
                if entries.is_empty() {
                    return if let Some(error) = &found.error {
                        Choice::Cannot(error.clone())
                    } else if update {
                        Choice::Nothing(t("None of the maps an older TA Reborn made is in this copy of the game or your own maps' folders now: the pack keeps them as they are.").to_string())
                    } else if found.maps.iter().any(|e| !e.players_own) {
                        Choice::Nothing(t("The game's maps are imported already.").to_string())
                    } else {
                        Choice::Cannot(t("No skirmish maps were found in this copy of the game.").to_string())
                    };
                }
                // (Some made already, by an import that stopped half way: how many of the game's are
                // left, not as if they were all it has.)
                let all = found.maps.iter().filter(|e| !e.players_own).count();
                let detail = if update {
                    tf("The {n} maps an older TA Reborn made, made again", &[("n", &entries.len())])
                } else if entries.len() < all {
                    tf("{n} of the game's {all} skirmish maps, those still to be made (your own maps are on the MAPS tab)", &[("n", &entries.len()), ("all", &all)])
                } else {
                    tf("The game's {n} skirmish maps (your own maps are on the MAPS tab)", &[("n", &entries.len())])
                };
                Choice::Make { bytes: supcom::size_estimate(&entries), seconds: supcom::time_estimate(&entries), chosen: Chosen::Maps(entries.iter().map(|e| e.folder.clone()).collect()), detail }
            }
            Tab::Factions => {
                let Some(found) = self.supcom.factions.found() else { return Choice::Looking };
                let entries: Vec<crate::supcom_factions::Entry> = found.factions.iter().filter(|e| !update || e.state != State::New).cloned().collect();
                if entries.is_empty() {
                    return match (&found.error, update) {
                        (Some(error), _) => Choice::Cannot(error.clone()),
                        (None, true) => Choice::Nothing(t("The factions' mod holds none of this copy's factions: nothing to make again.").to_string()),
                        (None, false) => Choice::Cannot(t("No units of the four factions were found in this copy of the game.").to_string()),
                    };
                }
                let sides: Vec<&str> = entries.iter().map(|e| e.side()).collect();
                let units: usize = entries.iter().map(|e| e.units()).sum();
                let detail = tf("{factions}: {units} units, each faction a side to play in skirmish", &[("factions", &super::listed(&sides)), ("units", &units)]);
                Choice::Make {
                    bytes: crate::supcom_factions::size_estimate(&entries),
                    seconds: crate::supcom_factions::time_estimate(&entries),
                    chosen: Chosen::Factions(sides.iter().map(|s| s.to_string()).collect()),
                    detail,
                }
            }
            Tab::Music => {
                let Some(found) = self.supcom.music.found() else { return Choice::Looking };
                if found.tracks.is_empty() {
                    return Choice::Cannot(found.error.clone().unwrap_or_else(|| t("No tracks were found to import.").to_string()));
                }
                let minutes = (found.seconds() / 60.0).round() as u64;
                let detail = tf("The soundtrack's {n} tracks, {minutes} minutes, a lossless file each: SOUNDTRACK plays them", &[("n", &found.tracks.len()), ("minutes", &minutes)]);
                Choice::Make { bytes: crate::supcom_music::size_estimate(&found.tracks), seconds: crate::supcom_music::time_estimate(&found.tracks), chosen: Chosen::Whole, detail }
            }
            Tab::Menus => {
                let Some(found) = self.supcom.menus.found() else { return Choice::Looking };
                let Some(contents) = &found.contents else {
                    return Choice::Cannot(found.error.clone().unwrap_or_else(|| t("Nothing of the look was found to import.").to_string()));
                };
                Choice::Make { bytes: crate::supcom_menus::SIZE, seconds: crate::supcom_menus::SECONDS, chosen: Chosen::Whole, detail: crate::supcom_menus::detail(contents) }
            }
        }
    }

    /// What making the part `tab` switches in the settings, said before it is made: SOUNDTRACK to
    /// Forged Alliance's music, MENU THEME to its look. Only as their mods are turned on (as
    /// `supcom_music::follow` and `supcom_menus::follow` have it): one already on leaves them be.
    fn part_switches(&self, tab: Tab) -> Option<&'static str> {
        let on = |id: &str| self.config.mods.enabled.iter().any(|e| e == id);
        match tab {
            Tab::Music if !on(crate::supcom_music::MOD_ID) && self.config.audio.soundtrack == ta_config::Soundtrack::TotalAnnihilation => {
                Some(t("Once made, SOUNDTRACK is FORGED ALLIANCE: change that in Settings, Sound."))
            }
            Tab::Menus if !on(crate::supcom_menus::MOD_ID) && self.config.gameplay.menu_theme != ta_config::MenuTheme::ForgedAlliance => {
                Some(t("Once made, MENU THEME is FORGED ALLIANCE: change that in Settings, Interface."))
            }
            _ => None,
        }
    }

    /// What keeps the part `tab` from being made at all, until the player does something about it:
    /// TA's own install not found (the maps are made of its features), or the copy of its mod an
    /// import cannot replace (in TA Reborn's program folder, or an archive).
    fn part_blocked_for_good(&self, tab: Tab) -> Option<&'static str> {
        if tab == Tab::Maps && self.detection.install().is_none() {
            return Some(t("Find your Total Annihilation install on the Play page first."));
        }
        let (id, name) = tab.mod_of();
        Installed::listed(&self.mods, id, name).and_then(|copy| copy.blocks())
    }

    /// What keeps the tab `tab`'s import from starting now, in its tab's words.
    fn tab_blocked(&self, tab: Tab) -> Option<&'static str> {
        match tab {
            Tab::Maps => self.supcom_blocked(),
            Tab::Factions => self.factions_blocked(),
            Tab::Music => self.music_blocked(),
            Tab::Menus => self.menus_blocked(),
        }
    }

    /// The Supreme Commander imports not made yet (their mods not installed as an import made
    /// them), in the wizard's order.
    pub(crate) fn supcom_missing(&self) -> Vec<Tab> {
        ORDER.into_iter().filter(|tab| {
            let (id, name) = tab.mod_of();
            Installed::listed(&self.mods, id, name).is_none_or(|copy| !copy.ours)
        }).collect()
    }

    /// Those an older TA Reborn made, to be made again (UPDATE ALL), in the wizard's order.
    pub(crate) fn supcom_outdated(&self) -> Vec<Tab> {
        ORDER.into_iter().filter(|tab| supcom::update_tab(&self.mods, tab.mod_of().0).is_some()).collect()
    }

    // ---- The wizard's actions --------------------------------------------------------------

    /// Opens the dialog at the wizard as `kind`: every part, those not imported yet, or those an
    /// older TA Reborn made (its import begun at once); at it as it is, where its import is under
    /// way or what it came to is not seen yet; at the tabs, where there is nothing to offer or a
    /// tab's import is under way.
    pub(crate) fn open_supcom_wizard(&mut self, kind: Kind) {
        let roots = self.supcom_roots();
        let tab = self.supcom.tab;
        if self.supcom.wizard.running() || self.supcom.wizard.unseen {
            self.supcom.show_wizard_again(tab, roots);
            return;
        }
        let parts = match kind {
            Kind::First => ORDER.to_vec(),
            Kind::Rest => self.supcom_missing(),
            Kind::Update => self.supcom_outdated(),
        };
        if parts.is_empty() || self.supcom.any_importing() {
            self.open_supcom(tab);
            return;
        }
        self.supcom.show_wizard(kind, &parts, tab, roots);
    }

    /// `--show supcom-wizard[:<step>[:<maps>]]` (and `supcom-rest`, `supcom-update`): the wizard
    /// as `kind`, gone on by itself to `step` once the game is looked through (`choose`; `import`
    /// and `done` begin its import, every part ticked), its maps' part making only the maps
    /// named in `maps` (their folders, a comma between). Whether it imports (a capture waits for
    /// it).
    pub(crate) fn show_supcom_wizard(&mut self, kind: Kind, step: &str, maps: &str) -> bool {
        let parts = match kind {
            Kind::First => ORDER.to_vec(),
            Kind::Rest => self.supcom_missing(),
            Kind::Update => self.supcom_outdated(),
        };
        let roots = self.supcom_roots();
        let tab = self.supcom.tab;
        // (Nothing of the kind to make: the tabs, as UPDATE ALL and IMPORT IN ONE GO… open them.)
        if parts.is_empty() {
            self.open_supcom(tab);
            return false;
        }
        self.supcom.show_wizard(kind, &parts, tab, roots);
        self.supcom.wizard.auto = match step {
            "choose" => Some(Step::Choose),
            "import" => Some(Step::Import),
            "done" => Some(Step::Done),
            _ => None,
        };
        if !maps.is_empty() {
            self.supcom.wizard.maps_only = Some(maps.split(',').map(|m| m.trim().to_string()).filter(|m| !m.is_empty()).collect());
        }
        matches!(self.supcom.wizard.auto, Some(Step::Import | Step::Done)) || kind == Kind::Update
    }

    /// To the game's step or the choice's, while the import has not begun.
    fn wizard_go(&mut self, step: Step) {
        let wizard = &mut self.supcom.wizard;
        if wizard.shown && matches!(wizard.step, Step::Game | Step::Choose) && matches!(step, Step::Game | Step::Choose) {
            wizard.step = step;
        }
    }

    /// IMPORT: the parts ticked that can be made, made one after another (the first starts in the
    /// app's update, at once).
    pub(crate) fn begin_wizard_import(&mut self) {
        if !self.supcom.wizard.shown || self.supcom.wizard.step != Step::Choose || self.wizard_import_why().is_some() {
            return;
        }
        let parts: Vec<Tab> = self.supcom.wizard.offered.iter().copied().filter(|tab| self.supcom.wizard.is_ticked(*tab) && self.part_makeable(*tab)).collect();
        if !parts.is_empty() {
            self.supcom.wizard.begin(parts);
        }
    }

    /// STOP: the import ends once the part in hand is made; the maps' import (the last part, and
    /// the longest) once the map in hand is, the maps made so far kept.
    pub(crate) fn stop_wizard(&mut self) {
        self.supcom.wizard.stop();
        if self.supcom.wizard.in_hand() == Some(Tab::Maps) {
            self.supcom.stop();
        }
    }

    /// CHOOSE IN DETAIL… (and BACK from the parts not imported yet): the tabs in the wizard's
    /// place, at the tab the dialog was opened at.
    pub(crate) fn supcom_tabs(&mut self) {
        if self.supcom.wizard.running() {
            return;
        }
        self.supcom.wizard = Default::default();
        let tab = self.supcom.tab;
        self.supcom.set_tab(tab);
    }

    /// The Mods page's offer taken up (the dialog opens, at the wizard) or put away: not made
    /// again either way (the settings keep it).
    pub(crate) fn take_supcom_offer(&mut self, take: bool) {
        self.supcom.offer.done = true;
        if let Err(e) = supcom::save_offered(&self.store.dir()) {
            log::warn!("the Supreme Commander offer could not be kept in the settings: {e}");
        }
        if take {
            self.open_supcom(Tab::Factions);
        }
    }

    /// The wizard's parts not made yet as the launcher closes (waiting their turn, asked about
    /// or in hand), kept in the settings to be offered again at the next start; the maps' part's
    /// maps with it (those made by then are let go of once the game's maps are next listed).
    pub(crate) fn keep_wizard_pending(&mut self) {
        if !self.supcom.wizard.running() {
            return;
        }
        let parts: Vec<Tab> = self.supcom.wizard.parts.iter().filter(|p| !p.fate.over()).map(|p| p.tab).collect();
        if let Err(e) = supcom::save_pending(&self.store.dir(), &parts) {
            log::warn!("the Supreme Commander parts still to make could not be kept in the settings: {e}");
        }
        self.supcom.pending = parts;
        // (In hand, the maps its import was given; its turn not come, those its choice would give.)
        let folders = match self.supcom.wizard.fate(Tab::Maps) {
            Some(Fate::Making | Fate::Asking) => self.supcom.chosen.clone().unwrap_or_default(),
            Some(Fate::Waiting(_)) => match self.wizard_choice(Tab::Maps) {
                Choice::Make { chosen: Chosen::Maps(folders), .. } => folders,
                _ => BTreeSet::new(),
            },
            _ => BTreeSet::new(),
        };
        let maps: Vec<String> = folders.iter().filter_map(|folder| Some(folder.file_name()?.to_string_lossy().to_ascii_lowercase())).collect();
        if let Err(e) = supcom::save_pending_maps(&self.store.dir(), &maps) {
            log::warn!("the Supreme Commander maps still to make could not be kept in the settings: {e}");
        }
        self.supcom.pending_maps = maps;
    }

    /// The parts and maps left waiting as the launcher last closed, forgotten (in the settings
    /// too).
    fn forget_pending(&mut self) {
        if !self.supcom.pending.is_empty() {
            self.supcom.pending.clear();
            if let Err(e) = supcom::save_pending(&self.store.dir(), &[]) {
                log::warn!("the Supreme Commander parts still to make could not be forgotten in the settings: {e}");
            }
        }
        if !self.supcom.pending_maps.is_empty() {
            self.supcom.pending_maps.clear();
            if let Err(e) = supcom::save_pending_maps(&self.store.dir(), &[]) {
                log::warn!("the Supreme Commander maps still to make could not be forgotten in the settings: {e}");
            }
        }
    }

    /// The parts left waiting as the launcher last closed that are still to make: those not
    /// imported since, and the maps' part while maps it left are not made.
    fn pending_parts(&self) -> Vec<Tab> {
        let missing = self.supcom_missing();
        self.supcom.pending.iter().copied().filter(|tab| missing.contains(tab) || (*tab == Tab::Maps && !self.supcom.pending_maps.is_empty())).collect()
    }

    /// The Mods page's word on the parts left waiting taken up (the wizard opens, at the game's
    /// step where nothing is imported, else at what to make, those parts ticked) or put away:
    /// forgotten either way.
    pub(crate) fn take_supcom_pending(&mut self, take: bool) {
        let parts = self.pending_parts();
        let maps = self.supcom.pending_maps.clone();
        self.forget_pending();
        if !take {
            return;
        }
        let missing = self.supcom_missing();
        let kind = if missing.len() == Tab::ALL.len() { Kind::First } else { Kind::Rest };
        // (The maps' part offered again while maps it left wait, the pack made or not: those
        // maps alone.)
        if parts.contains(&Tab::Maps) && !missing.contains(&Tab::Maps) && !self.supcom.wizard.running() && !self.supcom.wizard.unseen && !self.supcom.any_importing() {
            let offered: Vec<Tab> = ORDER.into_iter().filter(|tab| missing.contains(tab) || *tab == Tab::Maps).collect();
            let (tab, roots) = (self.supcom.tab, self.supcom_roots());
            self.supcom.show_wizard(kind, &offered, tab, roots);
        } else {
            self.open_supcom_wizard(kind);
        }
        if self.supcom.wizard.shown && !self.supcom.wizard.running() {
            for tab in self.supcom.wizard.offered.clone() {
                self.supcom.wizard.tick(tab, parts.contains(&tab));
            }
            if parts.contains(&Tab::Maps) && !maps.is_empty() {
                self.supcom.wizard.maps_only = Some(maps);
            }
        }
    }

    /// The Mods page's UPDATE ALL bar put away (NOT NOW), until the next version of TA Reborn.
    pub(crate) fn put_away_supcom_update(&mut self) {
        if let Err(e) = self.supcom.offer.put_away_update(&self.store.dir()) {
            log::warn!("the Supreme Commander update could not be put away in the settings: {e}");
        }
    }

    // ---- The wizard's import, driven from the app's update ---------------------------------

    /// The wizard's import, a step on: the part in hand taken in once its import has ended (or
    /// once the question over another mod of its id is answered), then the next part started:
    /// its look in, its choice set as its tab's, nothing in its way (it waits for what passes,
    /// and fails, said why, for what does not), its tab's own import started. Once every part's
    /// turn is past, its last step, and a notice where the dialog is closed. (A capture's steps
    /// first.)
    pub(crate) fn wizard_tick(&mut self) {
        self.wizard_auto();
        // (The game found, its step is past: what to make is shown, with where it was found.)
        let wizard = &self.supcom.wizard;
        if wizard.shown && wizard.step == Step::Game && !self.supcom.scanning_at(Tab::Maps) && self.supcom.game_at(Tab::Maps).is_some_and(|game| game.is_some()) {
            self.wizard_go(Step::Choose);
        }
        self.supcom.wizard.reckon(std::time::Instant::now());
        // (The maps left waiting that were made since, or are gone, let go of in the settings.)
        if std::mem::take(&mut self.supcom.pending_maps_changed)
            && let Err(e) = supcom::save_pending_maps(&self.store.dir(), &self.supcom.pending_maps)
        {
            log::warn!("the Supreme Commander maps still to make could not be kept in the settings: {e}");
        }
        // (UPDATE ALL's import, held until every part's look has found the game: nothing under way
        // meanwhile, nothing to finish.)
        if self.supcom.wizard.awaiting_game {
            // (Every part's look in, or failed: a part whose look failed says so as its turn comes.)
            let offered = self.supcom.wizard.offered.clone();
            let looked = offered.iter().all(|&tab| !self.supcom.scanning_at(tab) && (self.supcom.game_at(tab).is_some() || self.supcom.look_failed_at(tab)));
            let found = looked && offered.iter().any(|&tab| self.supcom.game_at(tab).is_some_and(|game| game.is_some()));
            if !self.supcom.wizard.begin_found(found) {
                return;
            }
        }
        if self.supcom.wizard.step != Step::Import {
            return;
        }
        if let Some(tab) = self.supcom.wizard.in_hand() {
            let importing = self.supcom.importing_at(tab);
            match self.supcom.wizard.fate(tab) {
                // (KEEP, or the question closed: not made. REPLACE AND IMPORT made it under way as it
                // was pressed, `Action::SupcomReplace`.)
                Some(Fate::Asking) if importing => self.supcom.wizard.set(tab, Fate::Making),
                Some(Fate::Asking) if self.supcom.confirm_replace.is_some() => return,
                Some(Fate::Asking) => self.supcom.wizard.set(tab, Fate::Failed(t("Not made: the other mod of its id was kept.").to_string())),
                _ if importing => return,
                _ => {
                    let fate = self.part_outcome(tab);
                    self.supcom.wizard.set(tab, fate);
                }
            }
            if self.supcom.wizard.in_hand().is_some() {
                return;
            }
        }
        if self.supcom.wizard.stopping {
            self.supcom.wizard.leave_rest();
        }
        // (A run under way takes the place of the parts left waiting as the launcher last closed;
        // not one stopping as it closes now, whose parts were just kept.)
        if self.supcom.wizard.running() && !self.closing() {
            self.forget_pending();
        }
        while let Some(tab) = self.supcom.wizard.next() {
            let fate = self.start_part(tab);
            let over = fate.over();
            self.supcom.wizard.set(tab, fate);
            if !over {
                return;
            }
        }
        if self.supcom.wizard.step == Step::Import && !self.supcom.wizard.running() {
            let open = self.supcom.open;
            self.supcom.wizard.finish(open);
            self.supcom.stage.begin();
            if !open {
                let went = self.supcom.wizard.went();
                let words = match went {
                    Went::Well => t("The Supreme Commander imports are made and turned on: SUPREME COMMANDER… on the Mods page says what each came to."),
                    Went::Nothing => t("The Supreme Commander imports were stopped before anything was made."),
                    _ => t("The Supreme Commander imports are done, but not all went well: SUPREME COMMANDER… on the Mods page says why."),
                };
                self.notify(words, went.colour());
            }
        }
    }

    /// A capture's wizard, gone on by itself once every tab's look is in: to what to make, or its
    /// import begun.
    fn wizard_auto(&mut self) {
        let Some(target) = self.supcom.wizard.auto else { return };
        if !self.supcom.wizard.shown {
            self.supcom.wizard.auto = None;
            return;
        }
        if Tab::ALL.into_iter().any(|tab| self.supcom.scanning_at(tab) || self.supcom.game_at(tab).is_none()) {
            return;
        }
        if matches!(target, Step::Choose | Step::Import | Step::Done) {
            self.wizard_go(Step::Choose);
        }
        if matches!(target, Step::Import | Step::Done) {
            self.begin_wizard_import();
        }
        self.supcom.wizard.auto = None;
    }

    /// The part `tab` started, as far as it can be now: its fate.
    fn start_part(&mut self, tab: Tab) -> Fate {
        let looking = || Fate::Waiting(Some(t("Looking for Supreme Commander: Forged Alliance…").to_string()));
        // Its look: under way, not made (or made with the dialog closed), failed, or without the
        // game.
        if self.supcom.scanning_at(tab) {
            return looking();
        }
        if self.supcom.look_failed_at(tab) {
            return Fate::Failed(t("Looking for the game failed.").to_string());
        }
        match self.supcom.game_at(tab) {
            None => {
                self.supcom.rescan_tab(tab);
                return looking();
            }
            Some(None) => return Fate::Waiting(Some(t("Waiting for Supreme Commander: Forged Alliance to be found.").to_string())),
            Some(Some(_)) => {}
        }
        // Its choice, as its tab's (what it takes kept for the total).
        let choice = self.wizard_choice(tab);
        if let Choice::Make { bytes, seconds, .. } = &choice {
            self.supcom.wizard.set_estimate(tab, *bytes, *seconds);
        }
        match choice {
            Choice::Looking | Choice::NoGame => return looking(),
            Choice::Nothing(words) => return Fate::Ended { went: Went::Nothing, words, short: Vec::new(), failed: Vec::new() },
            Choice::Cannot(why) => return Fate::Failed(why),
            Choice::Make { chosen: Chosen::Maps(folders), .. } => self.supcom.chosen = Some(folders),
            Choice::Make { chosen: Chosen::Factions(sides), .. } => self.supcom.factions.chosen = Some(sides),
            Choice::Make { chosen: Chosen::Whole, .. } => {}
        }
        if let Some(why) = self.part_blocked_for_good(tab) {
            return Fate::Failed(why.to_string());
        }
        // (The game started meanwhile, a mod being installed: it waits for them, said why.)
        if let Some(why) = self.tab_blocked(tab) {
            return Fate::Waiting(Some(why.to_string()));
        }
        // (What it came to is its own from here: an earlier import's left behind would be
        // taken for it.)
        self.forget_outcome(tab);
        match self.begin_supcom_import(tab, false) {
            Err(why) => Fate::Failed(why.to_string()),
            Ok(()) if self.supcom.importing_at(tab) => Fate::Making,
            Ok(()) if self.supcom.confirm_replace.is_some() => Fate::Asking,
            Ok(()) => Fate::Failed(self.outcome_error(tab).unwrap_or_else(|| t("The import stopped unexpectedly.").to_string())),
        }
    }

    /// What the part `tab`'s import came to, in its own words, with what it could not make.
    fn part_outcome(&self, tab: Tab) -> Fate {
        let told = match tab {
            Tab::Maps => self.supcom.outcome.as_ref().map(|o| (o.went(), o.summary(), o.failed.clone())),
            Tab::Factions => self.supcom.factions.outcome.as_ref().map(|o| (o.went(), o.summary(), o.skipped.clone())),
            Tab::Music => self.supcom.music.outcome.as_ref().map(|o| (o.went(), o.summary(), o.skipped.clone())),
            Tab::Menus => self.supcom.menus.outcome.as_ref().map(|o| (o.went(), o.summary(), o.skipped.clone())),
        };
        match told {
            Some((went, words, failed)) => Fate::Ended { went, words, short: self.made_lines(tab), failed },
            None => Fate::Failed(t("The import stopped unexpectedly.").to_string()),
        }
    }

    /// What the part `tab`'s import made, in few words, a line each: under its picture where all went well.
    fn made_lines(&self, tab: Tab) -> Vec<String> {
        let now = |setting: &str| tf("{setting} is now FORGED ALLIANCE", &[("setting", &setting)]);
        let grouped = |n: usize| ta_ui::i18n::grouped(n as u64);
        let mut lines = Vec::new();
        match tab {
            Tab::Factions => if let Some(outcome) = &self.supcom.factions.outcome {
                let units = grouped(outcome.units);
                if let [one] = outcome.factions.as_slice() {
                    lines.push(format!("{one} · {}", tf("{n} units", &[("n", &units)])));
                    lines.push(t("A side to play in skirmish").to_string());
                } else {
                    lines.push(tf("{n} factions, {units} units", &[("n", &outcome.factions.len()), ("units", &units)]));
                    lines.push(t("Each a side to play in skirmish").to_string());
                }
            },
            Tab::Maps => if let Some(outcome) = &self.supcom.outcome {
                let made = outcome.imported.len();
                lines.push(if made == 1 { t("1 map").to_string() } else { tf("{n} skirmish maps", &[("n", &made)]) });
                lines.push(t("In the map library and in skirmish").to_string());
            },
            Tab::Music => {
                lines.push(self.few_words(tab, &Chosen::Whole));
                if self.supcom.music.outcome.as_ref().is_some_and(|outcome| outcome.switched) {
                    lines.push(now(t("SOUNDTRACK")));
                }
            }
            Tab::Menus => {
                lines.push(self.few_words(tab, &Chosen::Whole));
                lines.push(now(t("MENU THEME")));
            }
        }
        lines.retain(|line| !line.is_empty());
        lines
    }

    /// The tab `tab`'s last import forgotten, before the wizard starts it again.
    fn forget_outcome(&mut self, tab: Tab) {
        match tab {
            Tab::Maps => self.supcom.outcome = None,
            Tab::Factions => self.supcom.factions.outcome = None,
            Tab::Music => self.supcom.music.outcome = None,
            Tab::Menus => self.supcom.menus.outcome = None,
        }
    }

    /// Why the tab `tab`'s import could not start, as it said it.
    fn outcome_error(&self, tab: Tab) -> Option<String> {
        match tab {
            Tab::Maps => self.supcom.outcome.as_ref().and_then(|o| o.error.clone()),
            Tab::Factions => self.supcom.factions.outcome.as_ref().and_then(|o| o.error.clone()),
            Tab::Music => self.supcom.music.outcome.as_ref().and_then(|o| o.error.clone()),
            Tab::Menus => self.supcom.menus.outcome.as_ref().and_then(|o| o.error.clone()),
        }
    }

    // ---- Its ways in ----------------------------------------------------------------------

    /// The tabs' ways to the wizard, at the top of their contents: UPDATE ALL for the parts an
    /// older TA Reborn made, and the parts not imported yet in one go (held while an import is
    /// under way).
    pub(super) fn wizard_offers(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let held = self.supcom.any_importing().then(|| t("Held until the import ends"));
        for (kind, parts) in [(Kind::Update, self.supcom_outdated()), (Kind::Rest, self.supcom_missing())] {
            if parts.is_empty() {
                continue;
            }
            let named = parts_named(&parts);
            let (words, colour, label, tip) = match kind {
                Kind::Update => (tf("Made by an older TA Reborn: {parts}.", &[("parts", &named)]), WARN, n("UPDATE ALL"), t("Makes each of them again from your copy of the game, one after another, as before.")),
                _ => (tf("Not imported yet: {parts}.", &[("parts", &named)]), STEEL, n("IMPORT IN ONE GO…"), t("Makes them one after another, each into a mod of its own, turned on once made.")),
            };
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.add(egui::Label::new(RichText::new(words).color(colour)).wrap());
                let button = ui.add_enabled(held.is_none(), ActionButton::secondary(label).height(26.0));
                let button = match held {
                    Some(why) => button.disabled_tip(why),
                    None => button.hover_tip(tip),
                };
                if button.clicked() {
                    actions.push(Action::SupcomWizard(kind));
                }
            });
            ui.add_space(space::XS);
        }
    }

    /// The Mods page's word on the Supreme Commander imports, a line above the library: UPDATE ALL where
    /// an older TA Reborn made some; else, once, the offer of the wizard where the game is found
    /// on this computer and nothing of it is imported (until taken up or put away).
    pub(super) fn supcom_offers(&mut self, ui: &mut Ui) {
        const NAME: &str = "SUPREME COMMANDER";
        let busy = self.supcom.any_importing() || self.supcom.wizard.running();
        let outdated = self.supcom_outdated();
        if !outdated.is_empty() {
            // (Put away, until the next version: the dialog's tabs keep their UPDATE ALL.)
            if busy || self.supcom.offer.update_later(&self.store.dir()) {
                return;
            }
            // (The game looked for first: without it, nothing can be made again, and it says so.)
            self.supcom.offer.seek();
            self.supcom.offer.poll(ui.ctx());
            let running = self.game_running();
            let words = if self.supcom.offer.found == Some(false) {
                tf("Made by an older TA Reborn: {parts}. Updating needs the game, which was not found on this computer.", &[("parts", &parts_named(&outdated))])
            } else {
                tf("Made by an older TA Reborn: {parts}.", &[("parts", &parts_named(&outdated))])
            };
            let update = super::note_bar(ui, WARN, Some(NAME), &words, |ui| {
                let button = ui.add_enabled(!running, ActionButton::secondary("UPDATE ALL").height(24.0));
                let button = if running { button.disabled_tip(t("Close the game first: it may be using these mods.")) } else { button.hover_tip(t("Makes each of them again from your copy of the game, one after another, as before.")) };
                if button.clicked() {
                    return Some(Action::SupcomWizard(Kind::Update));
                }
                put_away(ui, t("Not offered again until the next version of TA Reborn: SUPREME COMMANDER…, in the menu above, makes them again whenever you like.")).then_some(Action::SupcomUpdateLater)
            });
            if let Some(action) = update {
                self.push(action);
            }
            return;
        }
        // (The wizard's parts left waiting as the launcher last closed, while still not made;
        // forgotten once all are, by the tabs or another run.)
        if !self.supcom.pending.is_empty() && !busy {
            let parts = self.pending_parts();
            if parts.is_empty() {
                self.forget_pending();
            } else {
                let running = self.game_running();
                let words = tf("The import stopped as the launcher closed, before {parts} were made.", &[("parts", &parts_named(&parts))]);
                let taken = super::note_bar(ui, WARN, Some(NAME), &words, |ui| {
                    let import = ui.add_enabled(!running, ActionButton::secondary("IMPORT IN ONE GO…").height(24.0));
                    let import = if running { import.disabled_tip(t("Close the game first: it may be using these mods.")) } else { import.hover_tip(t("Makes them one after another, each into a mod of its own, turned on once made.")) };
                    if import.clicked() {
                        return Some(Action::SupcomPending(true));
                    }
                    put_away(ui, t("Not offered again: SUPREME COMMANDER…, in the menu above, makes it whenever you like.")).then_some(Action::SupcomPending(false))
                });
                if let Some(action) = taken {
                    self.push(action);
                }
                return;
            }
        }
        // (Over the library alone: not where mods are put in order, nor over the hidden ones.)
        let library = self.mods_tab == crate::app::ModsTab::Library && !self.mod_library.hidden_view;
        if !library || self.supcom.offer.done || busy || self.supcom_missing().len() < Tab::ALL.len() {
            return;
        }
        self.supcom.offer.seek();
        self.supcom.offer.poll(ui.ctx());
        if self.supcom.offer.found != Some(true) {
            return;
        }
        let taken = super::note_bar(ui, LIVE, Some(NAME), t("Bring in its maps, factions, music and menus from the copy on this computer."), |ui| {
            if ui.add(ActionButton::secondary("IMPORT…").height(24.0)).hover_tip(t("Opens the Supreme Commander import: the game found, what to make, and the import, one part after another.")).clicked() {
                return Some(Action::SupcomOffer(true));
            }
            put_away(ui, t("Not offered again: SUPREME COMMANDER…, in the menu above, makes it whenever you like.")).then_some(Action::SupcomOffer(false))
        });
        if let Some(action) = taken {
            self.push(action);
        }
    }
}

/// The cross at a line's end that puts it away (NOT NOW), and what that means under the pointer (`about`).
fn put_away(ui: &mut Ui, about: &str) -> bool {
    widgets::mark_button_about(ui, widgets::Glyph::Close, 24.0, t("NOT NOW"), about).clicked()
}

/// A line over the Mods library with no name of its own before its words: [`super::note_bar`].
pub(super) fn offer_bar(ui: &mut Ui, lamp: Color32, words: &str, buttons: impl Fn(&mut Ui) -> Option<Action>) -> Option<Action> {
    super::note_bar(ui, lamp, None, words, buttons)
}

/// What a part of the import brings, before anything is known of the copy it is made from.
fn what_it_is(tab: Tab) -> &'static str {
    match tab {
        Tab::Factions => t("The UEF, Cybran, Aeon and Seraphim, each a side to play"),
        Tab::Music => t("The game's soundtrack, for your battles"),
        Tab::Menus => t("The game's look for the menus and battles"),
        Tab::Maps => t("The game's skirmish maps"),
    }
}

/// The parts named as a sentence names them ("the factions and the music").
fn parts_named(parts: &[Tab]) -> String {
    super::listed(&parts.iter().map(|tab| t(tab.part())).collect::<Vec<_>>())
}

/// The wizard's steps in a row, numbered, the one shown lit; `brief`, it alone is named.
fn steps_row(ui: &mut Ui, kind: Kind, step: Step, brief: bool) {
    let steps = Step::of(kind);
    let at = steps.iter().position(|s| *s == step).unwrap_or(0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = if brief { 8.0 } else { 10.0 };
        for (i, s) in steps.iter().enumerate() {
            if i > 0 {
                ui.label(RichText::new("›").font(strong(13.0)).color(STEEL_DIM));
            }
            let colour = if i == at { CREAM_BRIGHT } else if i < at { STEEL } else { STEEL_DIM };
            let words = if brief && i != at { (i + 1).to_string() } else { format!("{}  {}", i + 1, t(s.label())) };
            ui.label(RichText::new(words).font(strong(12.0)).color(colour));
        }
    });
}

/// A part's mark as it stands: a lamp while it waits (dim) or is made (lit), a check once made
/// well, amber where only some was made, a cross where nothing was.
fn fate_mark(ui: &mut Ui, fate: &Fate) {
    let lamp = |ui: &mut Ui, colour: Color32, on: f32| {
        let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
        ui.painter().add(ta_ui::metal::lamp(rect.center(), 4.0, colour, on));
    };
    match fate {
        Fate::Waiting(_) => lamp(ui, STEEL, 0.0),
        Fate::Asking | Fate::Making => lamp(ui, WARN, 1.0),
        Fate::Ended { went: Went::Well, .. } => {
            widgets::status_mark_named(ui, Mark::Ok, None);
        }
        Fate::Ended { went: Went::Partly, .. } => lamp(ui, WARN, 1.0),
        Fate::Ended { went: Went::Badly, .. } | Fate::Failed(_) => {
            widgets::status_mark_named(ui, Mark::Error, None);
        }
        Fate::Ended { went: Went::Nothing, .. } | Fate::Left => {
            widgets::status_mark_named(ui, Mark::Absent, None);
        }
    }
}

/// The wizard's buttons: IMPORT on the choice's step (and BACK, where it was opened from the tabs); STOP while it
/// imports (STOP AFTER THIS MAP with the maps in hand), saying that it goes on closed; PLAY (a
/// skirmish's setup where factions or maps were made) at the end; CLOSE on every step; what the parts ticked
/// take, or why IMPORT cannot be pressed, in words beside them.
fn wizard_footer(ui: &mut Ui, footer: &Footer, asked: &mut Asked) {
    ui.spacing_mut().item_spacing.y = 6.0;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let why = footer.why.clone().unwrap_or_default();
        match footer.step {
            Step::Game => {
                if ui.add(ActionButton::secondary("CLOSE")).clicked() {
                    asked.close = true;
                }
            }
            Step::Choose => {
                let import = ui.add_enabled(footer.why.is_none(), ActionButton::primary("IMPORT")).hover_tip(t("Makes the parts ticked one after another; the import goes on with this closed.")).disabled_tip(why.as_str());
                if import.clicked() {
                    asked.actions.push(Action::SupcomWizardImport);
                }
                if footer.kind != Kind::First && ui.add(ActionButton::secondary("BACK")).clicked() {
                    asked.actions.push(Action::SupcomTabs);
                }
                let close = ui.add(ActionButton::secondary("CLOSE"));
                if close.clicked() {
                    asked.close = true;
                }
                if let Some(takes) = footer.takes.as_deref().filter(|_| why.is_empty()) {
                    beside(ui, takes, close.rect.height());
                }
            }
            Step::Import if footer.awaiting => {
                if ui.add(ActionButton::secondary("CLOSE")).clicked() {
                    asked.close = true;
                }
            }
            Step::Import => {
                let maps = footer.in_hand == Some(Tab::Maps);
                let label = if footer.stopping { n("STOPPING…") } else if maps { n("STOP AFTER THIS MAP") } else { n("STOP") };
                let tip = if maps { t("The maps made so far are kept.") } else { t("The part being made is finished first; those after it are not made.") };
                let held = maps && footer.installing;
                let stop = ui.add_enabled(!footer.stopping && !held, ActionButton::secondary(label)).hover_tip(tip);
                let stop = if held { stop.disabled_tip(t("Installing cannot be stopped.")) } else { stop };
                if stop.clicked() {
                    asked.actions.push(Action::SupcomWizardStop);
                }
                let goes_on = t("The import goes on with this closed: the launcher's footer shows how far it has got.");
                let close = ui.add(ActionButton::secondary("CLOSE"));
                if close.clicked() {
                    asked.close = true;
                }
                // (Under the pointer in a low window: the row it would take there is the pictures'.)
                if low(ui.ctx()) {
                    close.hover_tip(goes_on);
                } else {
                    ui.add(egui::Label::new(RichText::new(goes_on).color(STEEL)).wrap());
                }
            }
            Step::Done => {
                let label = if footer.skirmish { n("PLAY A SKIRMISH") } else { n("PLAY") };
                let play = ui.add_enabled(footer.play.is_none(), ActionButton::primary(label));
                let play = match (footer.play, &footer.map) {
                    (Some(why), _) => play.disabled_tip(why),
                    (None, Some(map)) if footer.skirmish => play.hover_tip(tf("Starts the game at a new skirmish's setup on {map}: choose a Supreme Commander faction there.", &[("map", map)])),
                    (None, None) if footer.skirmish => play.hover_tip(t("Starts the game at a new skirmish's setup: choose a Supreme Commander faction or map there.")),
                    (None, _) => play,
                };
                if play.clicked() {
                    let action = match (&footer.map, footer.skirmish) {
                        (Some(map), true) => Action::PlayWith(vec!["--skip-intro".into(), "--skirmish-map".into(), map.into()]),
                        (None, true) => Action::PlayWith(vec!["--skip-intro".into(), "--open-skirmish".into()]),
                        _ => Action::Play,
                    };
                    asked.actions.push(action);
                    asked.close = true;
                }
                if ui.add(ActionButton::secondary("CLOSE")).clicked() {
                    asked.close = true;
                }
            }
        }
        // (Why IMPORT cannot be pressed, in words: a greyed button takes no keys to say it.)
        if !why.is_empty() {
            ui.add(egui::Label::new(RichText::new(why).color(STEEL)).wrap());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use clap::Parser;
    use eframe::App as _;
    use egui::{Pos2, Rect};
    use ta_supcom::install::{Install, Store};

    use crate::supcom::Import;
    use crate::{supcom_factions as factions, supcom_menus as menus, supcom_music as music};

    type Texts = Vec<(String, Rect, Rect)>;

    fn launcher(name: &str) -> (PathBuf, egui::Context, LauncherApp) {
        let root = std::env::temp_dir().join(format!("ta-supcom-wizard-{name}-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&root).unwrap();
        let ctx = egui::Context::default();
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", root.join("config.toml").to_str().unwrap()]);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        ta_ui::motion::set_reduced(&ctx, true);
        // (Never this computer's copy of the game: every look canned, none found until a test
        // says what.)
        app.supcom.look.canned = Some(Arc::new(|| (supcom::Found::default(), Default::default())));
        app.supcom.factions.look.canned = Some(Arc::new(|| (factions::Found::default(), Default::default())));
        app.supcom.music.look.canned = Some(Arc::new(|| (music::Found::default(), Default::default())));
        app.supcom.menus.look.canned = Some(Arc::new(|| (menus::Found::default(), Default::default())));
        STARTED.with(|started| started.borrow_mut().clear());
        (root, ctx, app)
    }

    /// TA's own install, as the launcher finds it (the maps are made of its features).
    fn fake_ta(app: &mut LauncherApp, root: &Path) {
        let game = root.join("fake_game");
        std::fs::create_dir_all(&game).unwrap();
        for file in ta_vfs::install::REQUIRED_FILES {
            std::fs::write(game.join(file), b"").unwrap();
        }
        app.config.game_dir = Some(game.clone());
        app.detection = crate::detect::detect(Some(&game), true);
    }

    fn gog() -> Install {
        Install { root: PathBuf::from("C:/Game"), store: Store::Gog }
    }

    /// Five of the game's maps and one of the player's own, as `states` has them.
    fn maps_found(states: [State; 6]) -> supcom::Found {
        let maps = (0..6).map(|i| {
            let (folder, own) = if i < 5 { (format!("C:/Game/maps/SCMP_{i:03}"), false) } else { ("D:/Own/maps/mine.v0001".to_string(), true) };
            let name = Path::new(&folder).file_name().unwrap().to_string_lossy().into_owned();
            let scenario = ta_supcom::map::Scenario { folder: name, name: format!("Map {i:03}"), size: (512, 512), armies: vec!["ARMY_1".into(), "ARMY_2".into()], ..Default::default() };
            supcom::Entry { folder: PathBuf::from(folder), players_own: own, scenario, state: states[i] }
        }).collect();
        supcom::Found { install: Some(gog()), copies: vec![gog()], maps, installed: states.iter().any(|s| *s != State::New), ..Default::default() }
    }

    fn factions_found(states: [State; 4]) -> factions::Found {
        let factions = ta_supcom::unit::Faction::PLAYABLE.into_iter().zip(states).map(|(faction, state)| factions::Entry { faction, buildings: 47, land: 20, air: 12, naval: 10, state }).collect();
        factions::Found { install: Some(gog()), copies: vec![gog()], factions, ..Default::default() }
    }

    fn music_found(state: State) -> music::Found {
        use ta_supcom::soundtrack::{Part, Track};
        let tracks = (1..=7).map(|i| Track { part: if i == 1 { Part::Menu } else { Part::Battle }, number: i, stem: format!("track_{i}"), bank: "Music.xwb", wave: 0, seconds: 150.0, bytes: 40_000_000 }).collect();
        music::Found { install: Some(gog()), copies: vec![gog()], tracks, state, ..Default::default() }
    }

    fn menus_found(state: State) -> menus::Found {
        let contents = ta_supcom::menus::Contents { skin: ta_supcom::menus::Skin { colours: Vec::new() }, pictures: vec!["space_1"], panel: true, sounds: vec!["UI_Back_MouseDown"], music_seconds: Some(80.0), film: true, letters: true, steel: vec!["uef", "cybran", "aeon", "seraphim"] };
        menus::Found { install: Some(gog()), copies: vec![gog()], contents: Some(contents), state, ..Default::default() }
    }

    /// Every tab's look finds the game, with these.
    fn with_the_game(app: &mut LauncherApp, maps: supcom::Found, factions: factions::Found, music: music::Found, menus: menus::Found) {
        let previews: supcom::Previews = maps.maps.iter().map(|e| (e.folder.clone(), egui::ColorImage::filled([8, 8], Color32::RED))).collect();
        app.supcom.look.canned = Some(Arc::new(move || (maps.clone(), previews.clone())));
        app.supcom.factions.look.canned = Some(Arc::new(move || (factions.clone(), Default::default())));
        app.supcom.music.look.canned = Some(Arc::new(move || (music.clone(), Default::default())));
        app.supcom.menus.look.canned = Some(Arc::new(move || (menus.clone(), Default::default())));
    }

    /// An import's mod installed as its import names it, made by the converter of `version`.
    fn installed(root: &Path, tab: Tab, version: &str) {
        let (id, name) = tab.mod_of();
        let folder = root.join("mods").join(id);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("mod.toml"), format!("id = \"{id}\"\nname = \"{name}\"\nversion = \"{version}\"\n")).unwrap();
    }

    thread_local! {
        /// The parts the wizard started, in order, each with what its tab chose then (the maps'
        /// folders, the factions' sides).
        static STARTED: RefCell<Vec<(Tab, Vec<String>)>> = const { RefCell::new(Vec::new()) };
        /// What lets the factions' import held by [`pretend_held`] end, installed.
        static HELD: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
    }

    fn record(import: &Import, tab: Tab) {
        let chosen = match tab {
            Tab::Maps => import.chosen.iter().flatten().map(|f| f.file_name().unwrap().to_string_lossy().into_owned()).collect(),
            Tab::Factions => import.factions.chosen.iter().flatten().cloned().collect(),
            Tab::Music | Tab::Menus => Vec::new(),
        };
        STARTED.with(|started| started.borrow_mut().push((tab, chosen)));
    }

    /// Each part's import, ending at once, made.
    fn pretend_at_once(import: &mut Import, tab: Tab) {
        record(import, tab);
        match tab {
            Tab::Maps => import.pretend_import_ending(supcom::Outcome { imported: vec!["Map 001".into()], made: vec!["scmp_001".into()], ..Default::default() }),
            Tab::Factions => import.factions.pretend_imported(factions::Outcome { factions: vec!["UEF".into(), "AEON".into()], units: 178, ..Default::default() }),
            Tab::Music => import.music.pretend_imported(music::Outcome { tracks: 7, ..Default::default() }),
            Tab::Menus => import.menus.pretend_imported(menus::Outcome { made: true, ..Default::default() }),
        }
    }

    /// The factions' import held until [`HELD`] is set (then installed, whatever STOP said), the
    /// maps' until asked to stop; the others at once.
    fn pretend_held(import: &mut Import, tab: Tab) {
        match tab {
            Tab::Factions => {
                record(import, tab);
                import.factions.pretend_installing(HELD.with(|held| held.borrow().clone().expect("held")));
            }
            Tab::Maps => {
                record(import, tab);
                import.pretend_importing(&["scmp_001"]);
            }
            Tab::Music | Tab::Menus => pretend_at_once(import, tab),
        }
    }

    fn texts_of(shapes: &[egui::epaint::ClippedShape]) -> Texts {
        fn walk(shape: &egui::Shape, clip: Rect, into: &mut Texts) {
            match shape {
                egui::Shape::Text(text) => into.push((text.galley.text().to_string(), text.galley.rect.translate(text.pos.to_vec2()), clip)),
                egui::Shape::Vec(shapes) => for shape in shapes { walk(shape, clip, into); },
                _ => {}
            }
        }
        let mut texts = Vec::new();
        for shape in shapes {
            walk(&shape.shape, shape.clip_rect, &mut texts);
        }
        texts
    }

    /// A frame of the launcher's update and the dialog, `size` points large, the actions asked for
    /// applied after it: the words drawn.
    fn frame(ctx: &egui::Context, app: &mut LauncherApp, size: egui::Vec2, events: Vec<egui::Event>) -> Texts {
        let mut window = eframe::Frame::_new_kittest();
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), events, ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| {
            app.logic(ui.ctx(), &mut window);
            app.supcom_dialog(ui.ctx());
            app.supcom_replace_dialog(ui.ctx());
        });
        for action in std::mem::take(&mut app.actions) {
            app.apply(action, &window);
        }
        output.textures_delta.clear();
        texts_of(&output.shapes)
    }

    /// A frame of the whole launcher (its page under the dialog): the words drawn.
    fn whole(ctx: &egui::Context, app: &mut LauncherApp, events: Vec<egui::Event>) -> Texts {
        let mut window = eframe::Frame::_new_kittest();
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1120.0, 720.0))), events, ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| {
            app.logic(ui.ctx(), &mut window);
            app.ui(ui, &mut window);
        });
        output.textures_delta.clear();
        texts_of(&output.shapes)
    }

    /// Where the button a screen reader calls `name` is in the whole launcher (one of a drawn mark has no
    /// words to find it by).
    fn spoken(ctx: &egui::Context, app: &mut LauncherApp, name: &str) -> Option<Pos2> {
        ctx.enable_accesskit();
        let mut window = eframe::Frame::_new_kittest();
        let mut tree = None;
        for _ in 0..2 {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1120.0, 720.0))), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| {
                app.logic(ui.ctx(), &mut window);
                app.ui(ui, &mut window);
            });
            output.textures_delta.clear();
            tree = output.platform_output.accesskit_update.take();
        }
        // (Not the copy laid out far off to be measured.)
        tree?.nodes.iter().filter(|(_, node)| node.role() == egui::accesskit::Role::Button && node.label() == Some(name))
            .filter_map(|(_, node)| node.bounds()).find(|at| at.x0 >= 0.0).map(|at| egui::pos2(((at.x0 + at.x1) / 2.0) as f32, ((at.y0 + at.y1) / 2.0) as f32))
    }

    #[test]
    fn a_notice_takes_a_second_line_before_its_words_are_cut() {
        // (On one line where there is the width, on two where there is not, cut only at the second's end; its buttons
        // whole at the end of it each time, and its name left out before it takes half the line.)
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.run_ui(Default::default(), |_| {}).drop_without_applying_deltas();
        let words = "Made by an older TA Reborn: factions, maps, music and menus. Updating needs the game, which was not found on this computer.";
        for (width, lines, whole, named) in [(1300.0, 1, true, true), (800.0, 2, true, true), (340.0, 2, false, false)] {
            let (mut tall, mut button) = (0.0, Rect::NOTHING);
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 200.0))), ..Default::default() }, |ui| {
                ui.set_max_width(width);
                let top = ui.cursor().top();
                super::super::note_bar(ui, WARN, Some("SUPREME COMMANDER"), words, |ui| {
                    let response = ui.add(ActionButton::secondary("UPDATE ALL").height(24.0));
                    if ui.is_visible() { ui.ctx().data_mut(|data| data.insert_temp(egui::Id::new("notice_button"), response.rect)); }
                    response.clicked().then_some(())
                });
                tall = ui.min_rect().bottom() - top;
                button = ui.ctx().data(|data| data.get_temp(egui::Id::new("notice_button"))).unwrap_or(Rect::NOTHING);
            });
            output.textures_delta.clear();
            fn laid(shape: &egui::Shape, out: &mut Vec<(String, usize, bool, Rect)>) {
                match shape {
                    egui::Shape::Text(text) => out.push((text.galley.job.text.clone(), text.galley.rows.len(), text.galley.elided, text.visual_bounding_rect())),
                    egui::Shape::Vec(shapes) => for shape in shapes { laid(shape, out); },
                    _ => {}
                }
            }
            let mut texts = Vec::new();
            for shape in &output.shapes { laid(&shape.shape, &mut texts); }
            let (_, rows, cut, place) = texts.iter().find(|(text, ..)| text == words).unwrap_or_else(|| panic!("{width}: {texts:?}"));
            assert_eq!((*rows, *cut), (lines, !whole), "{width}: its lines, cut only where two are too few");
            assert_eq!(texts.iter().any(|(text, ..)| text == "SUPREME COMMANDER"), named, "{width}: its name");
            assert!(tall <= if lines == 1 { 40.0 } else { 52.0 }, "{width}: as tall as its lines: {tall}");
            assert!(place.right() < button.left() && button.right() <= width + 0.5, "{width}: the button after the words, whole: {place:?} {button:?}");
        }
    }

    /// A few frames (a dialog lays itself out over its first), the last one's words.
    fn settled(ctx: &egui::Context, app: &mut LauncherApp, size: egui::Vec2) -> Texts {
        for _ in 0..4 {
            frame(ctx, app, size, Vec::new());
        }
        frame(ctx, app, size, Vec::new())
    }

    fn has(texts: &Texts, words: &str) -> bool {
        texts.iter().any(|(text, _, _)| text == words)
    }

    fn words(texts: &Texts) -> Vec<&String> {
        texts.iter().map(|(text, _, _)| text).collect()
    }

    /// Where `words` are drawn (their middle).
    fn at(texts: &Texts, words: &str) -> Pos2 {
        texts.iter().find(|(text, _, _)| text == words).map(|(_, rect, _)| rect.center()).unwrap_or_else(|| panic!("{words}: {:?}", self::words(texts)))
    }

    /// A click on `words`, as the pointer gives it (pressed, then let go a frame later).
    fn click(ctx: &egui::Context, app: &mut LauncherApp, size: egui::Vec2, texts: &Texts, words: &str) {
        let at = at(texts, words);
        let press = |pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(ctx, app, size, vec![egui::Event::PointerMoved(at), press(true)]);
        frame(ctx, app, size, vec![press(false)]);
    }

    /// A click there, and what is drawn after it.
    fn click_at(ctx: &egui::Context, app: &mut LauncherApp, size: egui::Vec2, at: Pos2) -> Texts {
        let press = |pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(ctx, app, size, vec![egui::Event::PointerMoved(at), press(true)]);
        frame(ctx, app, size, vec![press(false)]);
        settled(ctx, app, size)
    }

    /// Frames until the wizard's import has ended.
    fn until_done(ctx: &egui::Context, app: &mut LauncherApp, size: egui::Vec2) {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while (app.supcom.wizard.running() || app.supcom.any_importing()) && std::time::Instant::now() < until {
            frame(ctx, app, size, Vec::new());
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(!app.supcom.wizard.running() && !app.supcom.any_importing(), "the import ended");
    }

    fn started() -> Vec<(Tab, Vec<String>)> {
        STARTED.with(|started| started.borrow().clone())
    }

    /// With nothing imported, SUPREME COMMANDER… opens the wizard, at what to make once the game is found: the copy
    /// it is made from (its store, CHANGE FOLDER…), a picture for each part, ticked, saying what it makes (the
    /// game's own maps, not the player's), what it takes and how long, and the total; a part
    /// unticked is left out; IMPORT makes the rest one after another, the factions first and the
    /// maps last, each tab's choice set before its import starts; what each came to, in its
    /// import's own words (MENU THEME set), turned on; CLOSE, and the dialog is put away.
    #[test]
    fn with_nothing_imported_the_dialog_opens_at_the_wizard_and_walks_its_steps() {
        let (root, ctx, mut app) = launcher("walk");
        fake_ta(&mut app, &root);
        with_the_game(&mut app, maps_found([State::New; 6]), factions_found([State::New; 4]), music_found(State::New), menus_found(State::New));
        app.supcom.pretend_start = Some(pretend_at_once);
        let size = vec2(1120.0, 720.0);
        app.apply(Action::SupcomOpen(Tab::Factions), &eframe::Frame::_new_kittest());
        assert!(app.supcom.open && app.supcom.wizard.shown && app.supcom.wizard.step == Step::Game && app.supcom.wizard.kind == Kind::First);
        assert_eq!(app.supcom.tab, Tab::Factions, "the tab CHOOSE IN DETAIL… shows");
        // The game found, its step is past by itself; where it was found is said with what to make.
        let texts = settled(&ctx, &mut app, size);
        assert_eq!(app.supcom.wizard.step, Step::Choose);
        for words in ["1  FORGED ALLIANCE", "2  WHAT TO MAKE", "3  IMPORTING", "4  DONE", "CLOSE"] {
            assert!(has(&texts, words), "{words}: {:?}", self::words(&texts));
        }
        // (Which copy it is, and another to choose, behind the folder at the steps' end: pressed, there it is, and
        // pressed again it is not.)
        let source = |texts: &Texts| ["FORGED ALLIANCE", "GOG", "CHANGE FOLDER…"].map(|words| has(texts, words));
        assert_eq!(source(&texts), [false; 3], "{:?}", self::words(&texts));
        let link = texts.iter().find(|(text, _, _)| text == "CHOOSE IN DETAIL…").expect("the way to the tabs").1;
        let folder = egui::pos2(link.right() + 25.0, link.center().y);
        let texts = click_at(&ctx, &mut app, size, folder);
        assert_eq!(source(&texts), [true; 3], "{:?}", self::words(&texts));
        let texts = click_at(&ctx, &mut app, size, folder);
        assert_eq!(source(&texts), [false; 3], "{:?}", self::words(&texts));
        assert!(!has(&texts, "IMPORT FACTIONS"), "not the tabs: {:?}", self::words(&texts));
        // What to make: the four side by side, in the order they are made, each ticked. (The first of them on the stage
        // over them, by its name too.)
        let named = |words: &str| texts.iter().filter(|(text, _, _)| text == words).map(|(_, rect, _)| rect.center()).max_by(|a, b| a.y.total_cmp(&b.y)).expect(words);
        assert!(at(&texts, "FACTIONS").y < named("FACTIONS").y - 40.0, "the factions on the stage: {:?}", self::words(&texts));
        let order: Vec<Pos2> = ["FACTIONS", "MUSIC", "MENUS", "MAPS"].iter().map(|words| named(words)).collect();
        assert!(order.windows(2).all(|w| w[0].x < w[1].x && (w[0].y - w[1].y).abs() < 1.0), "factions, music, menus, maps: {order:?}");
        for words in ["4 factions, 356 units", "7 tracks, 18 minutes", "5 skirmish maps"] {
            assert!(has(&texts, words), "{words}: {:?}", self::words(&texts));
        }
        // (All there is to say of each, for a screen reader and under the pointer.)
        for (tab, words) in [
            (Tab::Factions, "UEF, CYBRAN, AEON and SERAPHIM: 356 units, each faction a side to play in skirmish"),
            (Tab::Maps, "The game's 5 skirmish maps (your own maps are on the MAPS tab)"),
            (Tab::Music, "The soundtrack's 7 tracks, 18 minutes, a lossless file each: SOUNDTRACK plays them"),
        ] {
            let tile = app.choice_tile(tab, &app.wizard_choice(tab));
            let pick = tile.pick.expect("its box");
            assert!(pick.ticked && pick.spoken.contains(words) && tile.more.contains(words), "{words}: {} / {}", pick.spoken, tile.more);
        }
        let maps: Vec<supcom::Entry> = maps_found([State::New; 6]).maps.into_iter().filter(|e| !e.players_own).collect();
        let maps: Vec<&supcom::Entry> = maps.iter().collect();
        // (In as few words as there are on its tile, in whole ones under the pointer.)
        let (size_of, time_of) = (supcom::size_text(supcom::size_estimate(&maps)), supcom::time_text(supcom::time_estimate(&maps)));
        assert!(has(&texts, &format!("{size_of} · {time_of}")), "{size_of}, {time_of}: {:?}", self::words(&texts));
        let estimate = tf("About {size} on the disk, {time} to make", &[("size", &size_of), ("time", &time_of)]);
        let tile = app.choice_tile(Tab::Maps, &app.wizard_choice(Tab::Maps));
        assert!(tile.more.contains(&estimate), "{estimate}: {}", tile.more);
        assert!(texts.iter().any(|(text, _, _)| text.starts_with("In all: about ")), "{:?}", self::words(&texts));
        assert!(has(&texts, "CHOOSE IN DETAIL…") && has(&texts, "IMPORT") && !has(&texts, "BACK"), "{:?}", self::words(&texts));
        assert!(ORDER.iter().all(|tab| app.supcom.wizard.is_ticked(*tab)), "all ticked at first");
        // The music unticked: left out of the total and of the import.
        let total = |texts: &Texts| texts.iter().find(|(text, _, _)| text.starts_with("In all: ")).map(|(text, _, _)| text.clone()).unwrap();
        let before = total(&texts);
        click(&ctx, &mut app, size, &texts, "MUSIC");
        assert!(!app.supcom.wizard.is_ticked(Tab::Music));
        let texts = settled(&ctx, &mut app, size);
        assert_ne!(total(&texts), before, "the total without the music");
        click(&ctx, &mut app, size, &texts, "IMPORT");
        assert_eq!(app.supcom.wizard.step, Step::Import);
        assert_eq!(app.supcom.wizard.parts.iter().map(|p| p.tab).collect::<Vec<_>>(), [Tab::Factions, Tab::Menus, Tab::Maps]);
        until_done(&ctx, &mut app, size);
        // Made one after another, each with its tab's choice: every faction, the game's own maps.
        let factions: Vec<String> = ["AEON", "CYBRAN", "SERAPHIM", "UEF"].map(String::from).to_vec();
        let maps: Vec<String> = (0..5).map(|i| format!("SCMP_{i:03}")).collect();
        assert_eq!(started(), [(Tab::Factions, factions), (Tab::Menus, Vec::new()), (Tab::Maps, maps)]);
        // What each came to: the first of them on the stage in its import's own words, each in few under it, and all of
        // them under the pointer; the settings and mods it turned on.
        assert_eq!(app.supcom.wizard.step, Step::Done);
        let texts = settled(&ctx, &mut app, size);
        let whole = [
            (Tab::Factions, "Imported the UEF and AEON factions: 178 units in all. Their mod is on: choose one as a player's side when you set up a skirmish."),
            (Tab::Menus, "Imported Forged Alliance's look for the menus. Its mod is on, and MENU THEME is now FORGED ALLIANCE: change that in Settings, Interface."),
            (Tab::Maps, "Imported 1 map: it is in the map library, and in skirmish."),
        ];
        for words in [whole[0].1, "2 factions, 178 units", "Each a side to play in skirmish", "MENU THEME is now FORGED ALLIANCE", "1 map", "In the map library and in skirmish", "PLAY A SKIRMISH"] {
            assert!(has(&texts, words), "{words}: {:?}", self::words(&texts));
        }
        for (tab, words) in whole {
            let part = app.supcom.wizard.parts.iter().find(|part| part.tab == tab).cloned().expect("its part");
            assert_eq!(app.fate_tile(&ctx, &part, false, true).more, words);
        }
        assert!(texts.iter().any(|(text, _, _)| text.starts_with("SUPREME COMMANDER… on the Mods and Maps pages makes or removes each part on its own")), "{:?}", self::words(&texts));
        assert!(!has(&texts, "MUSIC"), "the music left out: {:?}", self::words(&texts));
        assert_eq!(app.config.gameplay.menu_theme, ta_config::MenuTheme::ForgedAlliance);
        for id in [factions::MOD_ID, menus::MOD_ID, supcom::PACK_ID] {
            assert!(app.config.mods.enabled.iter().any(|on| on == id), "{id} on");
        }
        assert_eq!(app.config.audio.soundtrack, ta_config::Soundtrack::TotalAnnihilation, "the music not made, SOUNDTRACK as it was");
        assert!(!app.supcom.factions.unseen && !app.supcom.menus.unseen && !app.supcom.unseen, "the wizard told them, not the tabs' news");
        click(&ctx, &mut app, size, &texts, "CLOSE");
        assert!(!app.supcom.open && !app.supcom.wizard.shown, "put away once seen");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// Without the game the wizard's first step says what is needed (the stores, CHOOSE FOLDER…,
    /// LOOK AGAIN, which looks again for every part), and stays until it is found.
    #[test]
    fn without_the_game_the_wizard_says_what_is_needed() {
        let (root, ctx, mut app) = launcher("needed");
        let size = vec2(1120.0, 720.0);
        app.apply(Action::SupcomOpen(Tab::Maps), &eframe::Frame::_new_kittest());
        let texts = settled(&ctx, &mut app, size);
        for words in ["SUPREME COMMANDER: FORGED ALLIANCE NEEDED", "GET IT ON GOG", "GET IT ON STEAM", "CHOOSE FOLDER…", "LOOK AGAIN", "CLOSE", "Waiting for Supreme Commander: Forged Alliance to be found."] {
            assert!(has(&texts, words), "{words}: {:?}", self::words(&texts));
        }
        assert_eq!(app.supcom.wizard.step, Step::Game, "it waits for the game");
        // (At what to make, every box held: why, not "tick a part".)
        app.wizard_go(Step::Choose);
        let texts = settled(&ctx, &mut app, size);
        assert!(!has(&texts, "Tick a part to make."), "{:?}", self::words(&texts));
        assert!(texts.iter().filter(|(text, _, _)| text == "Waiting for Supreme Commander: Forged Alliance to be found.").count() >= 2, "said by the cards and by IMPORT: {:?}", self::words(&texts));
        app.wizard_go(Step::Game);
        assert!(Tab::ALL.iter().all(|tab| !app.supcom.scanning_at(*tab)));
        app.apply(Action::SupcomLookAgain, &eframe::Frame::_new_kittest());
        assert!(Tab::ALL.iter().all(|tab| app.supcom.scanning_at(*tab)), "every part's look made again");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A part whose look for the game failed says so on its card, as its import does, and not that it
    /// is still looking: nothing looks any more.
    #[test]
    fn a_part_whose_look_failed_says_so() {
        let (root, ctx, mut app) = launcher("look_failed");
        fake_ta(&mut app, &root);
        with_the_game(&mut app, maps_found([State::New; 6]), factions_found([State::New; 4]), music_found(State::New), menus_found(State::New));
        let size = vec2(1120.0, 720.0);
        app.apply(Action::SupcomOpen(Tab::Maps), &eframe::Frame::_new_kittest());
        app.wizard_go(Step::Choose);
        let texts = settled(&ctx, &mut app, size);
        assert!(!has(&texts, "Looking for the game failed."), "{:?}", words(&texts));
        // (As its worker leaves it, ended without a word.)
        (app.supcom.music.look.found, app.supcom.music.look.failed) = (None, true);
        let texts = settled(&ctx, &mut app, size);
        assert!(has(&texts, "Looking for the game failed."), "{:?}", words(&texts));
        assert!(!texts.iter().any(|(text, _, _)| text.starts_with("Looking for Supreme Commander")), "{:?}", words(&texts));
        assert!(has(&texts, "5 skirmish maps"), "the others as they were: {:?}", words(&texts));
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// STOP ends the import once the part in hand is made: the factions' import goes on to its end
    /// (it is not stopped), the parts after it are left, said so. With the maps in hand (the last
    /// part, the longest), the maps' import ends once the map in hand is made, those made kept.
    #[test]
    fn stop_ends_the_import_after_the_part_in_hand() {
        let (root, ctx, mut app) = launcher("stop");
        fake_ta(&mut app, &root);
        with_the_game(&mut app, maps_found([State::New; 6]), factions_found([State::New; 4]), music_found(State::New), menus_found(State::New));
        let done = Arc::new(AtomicBool::new(false));
        HELD.with(|held| *held.borrow_mut() = Some(done.clone()));
        app.supcom.pretend_start = Some(pretend_held);
        let size = vec2(1120.0, 720.0);
        app.apply(Action::SupcomOpen(Tab::Factions), &eframe::Frame::_new_kittest());
        settled(&ctx, &mut app, size);
        app.wizard_go(Step::Choose);
        app.apply(Action::SupcomWizardImport, &eframe::Frame::_new_kittest());
        let texts = settled(&ctx, &mut app, size);
        assert_eq!(app.supcom.wizard.in_hand(), Some(Tab::Factions));
        assert!(has(&texts, "STOP") && has(&texts, "The import goes on with this closed: the launcher's footer shows how far it has got."), "{:?}", self::words(&texts));
        click(&ctx, &mut app, size, &texts, "STOP");
        assert!(app.supcom.wizard.stopping && !app.supcom.factions.stopping(), "the factions are not stopped: they are finished first");
        let texts = settled(&ctx, &mut app, size);
        assert!(has(&texts, "STOPPING…"), "{:?}", self::words(&texts));
        assert!(app.supcom.factions.importing(), "still being made");
        done.store(true, Ordering::Relaxed);
        until_done(&ctx, &mut app, size);
        assert_eq!(started().iter().map(|(tab, _)| *tab).collect::<Vec<_>>(), [Tab::Factions], "nothing started after the part in hand");
        assert!(matches!(app.supcom.wizard.fate(Tab::Factions), Some(Fate::Ended { went: Went::Well, .. })));
        for tab in [Tab::Music, Tab::Menus, Tab::Maps] {
            assert_eq!(app.supcom.wizard.fate(tab), Some(&Fate::Left), "{tab:?}");
        }
        let texts = settled(&ctx, &mut app, size);
        assert_eq!(texts.iter().filter(|(text, _, _)| text == "Not made: the import was stopped before it.").count(), 3, "{:?}", self::words(&texts));
        click(&ctx, &mut app, size, &texts, "CLOSE");
        // The maps alone, in hand: STOP AFTER THIS MAP asks their import to stop after it.
        STARTED.with(|started| started.borrow_mut().clear());
        app.apply(Action::SupcomOpen(Tab::Maps), &eframe::Frame::_new_kittest());
        settled(&ctx, &mut app, size);
        app.wizard_go(Step::Choose);
        for tab in [Tab::Factions, Tab::Music, Tab::Menus] {
            app.supcom.wizard.tick(tab, false);
        }
        app.apply(Action::SupcomWizardImport, &eframe::Frame::_new_kittest());
        let texts = settled(&ctx, &mut app, size);
        assert_eq!(app.supcom.wizard.in_hand(), Some(Tab::Maps));
        click(&ctx, &mut app, size, &texts, "STOP AFTER THIS MAP");
        assert!(app.supcom.stopping(), "the maps' import stops after the map in hand");
        until_done(&ctx, &mut app, size);
        let texts = settled(&ctx, &mut app, size);
        assert!(has(&texts, "Stopped after 1 map: it is in the map library, and in skirmish. The maps not made yet stay chosen."), "{:?}", self::words(&texts));
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// UPDATE ALL makes again only what an older converter made, and as it was: the maps an older
    /// converter made (the player's own among them; not those made by this one, nor those never
    /// made), the factions the mod holds (not the others), the menus' look; not the music made by
    /// this TA Reborn. The Mods page says so in one bar; the dialog too, at the top of its tabs.
    #[test]
    fn update_all_makes_again_only_what_an_older_converter_made() {
        let (root, ctx, mut app) = launcher("update");
        fake_ta(&mut app, &root);
        installed(&root, Tab::Factions, "1");
        installed(&root, Tab::Music, &music::VERSION.to_string());
        installed(&root, Tab::Menus, "0");
        installed(&root, Tab::Maps, "0");
        app.refresh_mods();
        assert_eq!(app.supcom_outdated(), [Tab::Factions, Tab::Menus, Tab::Maps]);
        assert!(app.supcom_missing().is_empty());
        let maps = maps_found([State::Outdated, State::Imported, State::New, State::Outdated, State::Imported, State::Outdated]);
        with_the_game(&mut app, maps, factions_found([State::Outdated, State::New, State::Outdated, State::New]), music_found(State::Imported), menus_found(State::Outdated));
        app.supcom.pretend_start = Some(pretend_at_once);
        // The Mods page's line.
        app.page = crate::app::Page::Mods;
        let mut texts = Vec::new();
        for _ in 0..4 {
            texts = whole(&ctx, &mut app, Vec::new());
        }
        assert!(has(&texts, "Made by an older TA Reborn: the factions, the menus' look and the maps."), "{:?}", self::words(&texts));
        let update = at(&texts, "UPDATE ALL");
        let press = |pressed: bool| egui::Event::PointerButton { pos: update, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        whole(&ctx, &mut app, vec![egui::Event::PointerMoved(update), press(true)]);
        whole(&ctx, &mut app, vec![press(false)]);
        assert!(app.supcom.open && app.supcom.wizard.shown && app.supcom.wizard.kind == Kind::Update, "UPDATE ALL opens the wizard's import");
        let size = vec2(1120.0, 720.0);
        let texts = settled(&ctx, &mut app, size);
        assert_eq!(app.supcom.wizard.parts.iter().map(|p| p.tab).collect::<Vec<_>>(), [Tab::Factions, Tab::Menus, Tab::Maps], "begun once the game is found");
        assert!(has(&texts, "1  IMPORTING") && has(&texts, "2  DONE"), "{:?}", self::words(&texts));
        until_done(&ctx, &mut app, size);
        assert_eq!(started(), [
            (Tab::Factions, vec!["AEON".to_string(), "UEF".to_string()]),
            (Tab::Menus, Vec::new()),
            (Tab::Maps, vec!["SCMP_000".to_string(), "SCMP_003".to_string(), "mine.v0001".to_string()]),
        ]);
        assert_eq!(app.config.gameplay.menu_theme, ta_config::MenuTheme::ForgedAlliance, "the menus' setting follows as their import makes it");
        // The tabs say it too, with the way to it.
        app.supcom.close();
        app.supcom.open = true;
        app.supcom.tab = Tab::Music;
        let texts = settled(&ctx, &mut app, size);
        assert!(has(&texts, "Made by an older TA Reborn: the factions, the menus' look and the maps."), "{:?}", self::words(&texts));
        click(&ctx, &mut app, size, &texts, "UPDATE ALL");
        assert!(app.supcom.wizard.shown && app.supcom.wizard.kind == Kind::Update);
        until_done(&ctx, &mut app, size);
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// After a first import SUPREME COMMANDER… opens the tabs, as before, which offer what is not
    /// imported yet in one go: the wizard at what to make, with only those parts; BACK to the
    /// tabs.
    #[test]
    fn after_a_first_import_the_tabs_open_and_offer_the_rest_in_one_go() {
        let (root, ctx, mut app) = launcher("rest");
        fake_ta(&mut app, &root);
        installed(&root, Tab::Music, &music::VERSION.to_string());
        app.refresh_mods();
        with_the_game(&mut app, maps_found([State::New; 6]), factions_found([State::New; 4]), music_found(State::Imported), menus_found(State::New));
        let size = vec2(1120.0, 720.0);
        app.apply(Action::SupcomOpen(Tab::Maps), &eframe::Frame::_new_kittest());
        assert!(app.supcom.open && !app.supcom.wizard.shown && app.supcom.tab == Tab::Maps, "the tabs");
        let texts = settled(&ctx, &mut app, size);
        assert!(has(&texts, "IMPORT MAPS"), "{:?}", self::words(&texts));
        assert!(has(&texts, "Not imported yet: the factions, the menus' look and the maps."), "{:?}", self::words(&texts));
        click(&ctx, &mut app, size, &texts, "IMPORT IN ONE GO…");
        assert!(app.supcom.wizard.shown && app.supcom.wizard.kind == Kind::Rest && app.supcom.wizard.step == Step::Choose);
        assert_eq!(app.supcom.wizard.offered, [Tab::Factions, Tab::Menus, Tab::Maps]);
        let texts = settled(&ctx, &mut app, size);
        assert!(has(&texts, "1  WHAT TO MAKE") && !has(&texts, "MUSIC"), "{:?}", self::words(&texts));
        click(&ctx, &mut app, size, &texts, "BACK");
        assert!(app.supcom.open && !app.supcom.wizard.shown, "back at the tabs");
        let texts = settled(&ctx, &mut app, size);
        assert!(has(&texts, "IMPORT MAPS"), "{:?}", self::words(&texts));
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The Mods page offers the wizard once the game is found with nothing of it imported: IMPORT…
    /// opens it; its cross (NOT NOW) puts the offer away, never made again (kept in the settings).
    /// Nothing is offered without the game, nor over the load order or the hidden mods.
    #[test]
    fn the_mods_page_offers_the_wizard_once_where_the_game_is_found() {
        const OFFER: &str = "Bring in its maps, factions, music and menus from the copy on this computer.";
        let (root, ctx, mut app) = launcher("offer");
        app.page = crate::app::Page::Mods;
        let painted = |app: &mut LauncherApp| {
            let mut texts = Vec::new();
            for _ in 0..4 {
                texts = whole(&ctx, app, Vec::new());
            }
            texts
        };
        assert!(!has(&painted(&mut app), OFFER), "not without the game");
        app.supcom.offer.pretend(true);
        app.mods_tab = crate::app::ModsTab::LoadOrder;
        assert!(!has(&painted(&mut app), OFFER), "not where mods are put in order");
        app.mods_tab = crate::app::ModsTab::Library;
        let texts = painted(&mut app);
        assert!(has(&texts, OFFER) && has(&texts, "IMPORT…"), "{:?}", self::words(&texts));
        assert!(spoken(&ctx, &mut app, "NOT NOW").is_some(), "and its cross");
        let press = |at: Pos2, pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let import = at(&texts, "IMPORT…");
        whole(&ctx, &mut app, vec![egui::Event::PointerMoved(import), press(import, true)]);
        whole(&ctx, &mut app, vec![press(import, false)]);
        assert!(app.supcom.open && app.supcom.wizard.shown && app.supcom.wizard.step == Step::Game, "IMPORT… opens the wizard");
        assert!(app.supcom.offer.done && supcom::load_offered(&root), "taken up: not offered again");
        app.supcom.close();
        assert!(!has(&painted(&mut app), OFFER));
        drop(app);
        // NOT NOW, in a launcher where it was not taken up yet.
        let _ = std::fs::remove_file(root.join("supcom.toml"));
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", root.join("config.toml").to_str().unwrap()]);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        app.page = crate::app::Page::Mods;
        app.supcom.offer.pretend(true);
        assert!(has(&painted(&mut app), OFFER));
        let later = spoken(&ctx, &mut app, "NOT NOW").expect("its cross");
        whole(&ctx, &mut app, vec![egui::Event::PointerMoved(later), press(later, true)]);
        whole(&ctx, &mut app, vec![press(later, false)]);
        assert!(!app.supcom.open && app.supcom.offer.done && supcom::load_offered(&root));
        assert!(!has(&painted(&mut app), OFFER));
        drop(app);
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", root.join("config.toml").to_str().unwrap()]);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        assert!(app.supcom.offer.done, "the next launch remembers");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The wizard's parts left waiting as the launcher closed are kept in the settings and
    /// offered again on the Mods page at the next start, while still not made: IMPORT IN ONE GO…
    /// opens the wizard with those parts alone ticked, NOT NOW forgets them, and one made
    /// meanwhile is forgotten without a word.
    #[test]
    fn the_parts_left_waiting_as_the_launcher_closed_are_offered_again() {
        const WORDS: &str = "The import stopped as the launcher closed, before the music and the menus' look were made.";
        let (root, ctx, mut app) = launcher("pending");
        installed(&root, Tab::Factions, &factions::VERSION.to_string());
        app.refresh_mods();
        app.supcom.wizard.open(Kind::Rest, &[Tab::Music, Tab::Menus, Tab::Maps]);
        app.supcom.wizard.begin(vec![Tab::Music, Tab::Menus]);
        app.keep_wizard_pending();
        assert_eq!(supcom::load_pending(&root), [Tab::Music, Tab::Menus]);
        drop(app);
        let start = || {
            let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", root.join("config.toml").to_str().unwrap()]);
            let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
            app.skins.shutdown();
            app.supcom.look.canned = Some(Arc::new(|| (supcom::Found::default(), Default::default())));
            app.supcom.factions.look.canned = Some(Arc::new(|| (factions::Found::default(), Default::default())));
            app.supcom.music.look.canned = Some(Arc::new(|| (music::Found::default(), Default::default())));
            app.supcom.menus.look.canned = Some(Arc::new(|| (menus::Found::default(), Default::default())));
            app.page = crate::app::Page::Mods;
            app
        };
        let painted = |app: &mut LauncherApp| {
            let mut texts = Vec::new();
            for _ in 0..4 {
                texts = whole(&ctx, app, Vec::new());
            }
            texts
        };
        let press = |at: Pos2, pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let click = |app: &mut LauncherApp, at: Pos2| {
            whole(&ctx, app, vec![egui::Event::PointerMoved(at), press(at, true)]);
            whole(&ctx, app, vec![press(at, false)]);
        };
        // The next start: said on the Mods page; IMPORT IN ONE GO… opens the wizard at what to
        // make (the factions made), those two ticked and not the maps.
        let mut app = start();
        assert_eq!(app.supcom.pending, [Tab::Music, Tab::Menus]);
        let texts = painted(&mut app);
        assert!(has(&texts, WORDS) && has(&texts, "IMPORT IN ONE GO…"), "{:?}", self::words(&texts));
        click(&mut app, at(&texts, "IMPORT IN ONE GO…"));
        assert!(app.supcom.open && app.supcom.wizard.shown && app.supcom.wizard.step == Step::Choose);
        assert!(app.supcom.wizard.is_ticked(Tab::Music) && app.supcom.wizard.is_ticked(Tab::Menus) && !app.supcom.wizard.is_ticked(Tab::Maps));
        assert!(app.supcom.pending.is_empty() && supcom::load_pending(&root).is_empty(), "forgotten once taken up");
        drop(app);
        // Its cross (NOT NOW) forgets them.
        supcom::save_pending(&root, &[Tab::Music]).unwrap();
        let mut app = start();
        painted(&mut app);
        let later = spoken(&ctx, &mut app, "NOT NOW").expect("its cross");
        click(&mut app, later);
        assert!(!app.supcom.open && app.supcom.pending.is_empty() && supcom::load_pending(&root).is_empty());
        assert!(!words(&painted(&mut app)).iter().any(|w| w.contains("stopped as the launcher closed")));
        drop(app);
        // A part made meanwhile: forgotten without a word.
        supcom::save_pending(&root, &[Tab::Factions]).unwrap();
        let mut app = start();
        assert!(!words(&painted(&mut app)).iter().any(|w| w.contains("stopped as the launcher closed")));
        assert!(supcom::load_pending(&root).is_empty());
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A part whose mod's id another mod has is asked about before it is made; KEEP leaves it
    /// out, said so, and the next part goes on (the question not asked again).
    #[test]
    fn a_part_kept_over_another_mod_of_its_id_is_left_out_and_the_rest_go_on() {
        let (root, ctx, mut app) = launcher("keep");
        let theirs = root.join("mods").join(factions::MOD_ID);
        std::fs::create_dir_all(&theirs).unwrap();
        std::fs::write(theirs.join("mod.toml"), format!("id = \"{}\"\nname = \"Bob's factions\"\nversion = \"2\"\n", factions::MOD_ID)).unwrap();
        app.refresh_mods();
        with_the_game(&mut app, maps_found([State::New; 6]), factions_found([State::New; 4]), music_found(State::New), menus_found(State::New));
        app.supcom.pretend_start = Some(pretend_at_once);
        let size = vec2(1120.0, 720.0);
        app.apply(Action::SupcomOpen(Tab::Factions), &eframe::Frame::_new_kittest());
        assert!(app.supcom.wizard.shown, "another's mod of the id is not an import");
        settled(&ctx, &mut app, size);
        app.wizard_go(Step::Choose);
        app.supcom.wizard.tick(Tab::Maps, false);
        app.apply(Action::SupcomWizardImport, &eframe::Frame::_new_kittest());
        let texts = settled(&ctx, &mut app, size);
        assert_eq!(app.supcom.wizard.fate(Tab::Factions), Some(&Fate::Asking));
        assert!(has(&texts, "REPLACE AND IMPORT") && has(&texts, "Waiting for your answer: another mod of its id is installed."), "{:?}", self::words(&texts));
        click(&ctx, &mut app, size, &texts, "KEEP");
        until_done(&ctx, &mut app, size);
        assert_eq!(app.supcom.wizard.fate(Tab::Factions), Some(&Fate::Failed("Not made: the other mod of its id was kept.".into())));
        assert!(app.supcom.confirm_replace.is_none(), "not asked again");
        assert_eq!(started().iter().map(|(tab, _)| *tab).collect::<Vec<_>>(), [Tab::Music, Tab::Menus]);
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// REPLACE AND IMPORT over another mod of its id: the part is under way as it is pressed, and
    /// made, told in its import's own words, even where its import ends before the wizard looks
    /// again (a window hidden, the menus' moment): never taken for KEEP.
    #[test]
    fn a_part_replacing_another_mod_of_its_id_is_made_even_when_it_ends_at_once() {
        let (root, ctx, mut app) = launcher("replace");
        let theirs = root.join("mods").join(factions::MOD_ID);
        std::fs::create_dir_all(&theirs).unwrap();
        std::fs::write(theirs.join("mod.toml"), format!("id = \"{}\"
name = \"Bob's factions\"
version = \"2\"
", factions::MOD_ID)).unwrap();
        app.refresh_mods();
        with_the_game(&mut app, maps_found([State::New; 6]), factions_found([State::New; 4]), music_found(State::New), menus_found(State::New));
        app.supcom.pretend_start = Some(pretend_at_once);
        let size = vec2(1120.0, 720.0);
        app.apply(Action::SupcomOpen(Tab::Factions), &eframe::Frame::_new_kittest());
        settled(&ctx, &mut app, size);
        app.wizard_go(Step::Choose);
        app.supcom.wizard.tick(Tab::Maps, false);
        app.apply(Action::SupcomWizardImport, &eframe::Frame::_new_kittest());
        settled(&ctx, &mut app, size);
        assert_eq!(app.supcom.wizard.fate(Tab::Factions), Some(&Fate::Asking));
        app.apply(Action::SupcomReplace, &eframe::Frame::_new_kittest());
        assert_eq!(app.supcom.wizard.fate(Tab::Factions), Some(&Fate::Making), "under way as it is pressed");
        // (Its import ended before the next frame, whose poll takes it in before the wizard looks.)
        std::thread::sleep(std::time::Duration::from_millis(100));
        until_done(&ctx, &mut app, size);
        assert!(matches!(app.supcom.wizard.fate(Tab::Factions), Some(Fate::Ended { went: Went::Well, .. })), "{:?}", app.supcom.wizard.fate(Tab::Factions));
        assert_eq!(started().iter().map(|(tab, _)| *tab).collect::<Vec<_>>(), [Tab::Factions, Tab::Music, Tab::Menus]);
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// UPDATE ALL without the game looks for it first and makes nothing meanwhile: what is needed
    /// is said, nothing holds PLAY or the benchmark up, there is nothing to stop, and CLOSE puts it
    /// away. With the game found it begins by itself. The Mods page's line says when the game is
    /// not found, and its cross (NOT NOW) puts it away until the next version of TA Reborn.
    #[test]
    fn update_all_without_the_game_looks_for_it_first_and_holds_nothing_up() {
        let (root, ctx, mut app) = launcher("update_missing");
        fake_ta(&mut app, &root);
        installed(&root, Tab::Music, "0");
        app.refresh_mods();
        assert_eq!(app.supcom_outdated(), [Tab::Music]);
        app.supcom.pretend_start = Some(pretend_at_once);
        let size = vec2(1120.0, 720.0);
        app.apply(Action::SupcomWizard(Kind::Update), &eframe::Frame::_new_kittest());
        let texts = settled(&ctx, &mut app, size);
        assert!(app.supcom.wizard.shown && app.supcom.wizard.awaiting_game && !app.supcom.wizard.running(), "nothing under way");
        assert!(app.start_waits_for().is_none(), "PLAY and the benchmark are not held up");
        for words in ["SUPREME COMMANDER: FORGED ALLIANCE NEEDED", "Waiting for Supreme Commander: Forged Alliance to be found.", "CLOSE", "MUSIC"] {
            assert!(has(&texts, words), "{words}: {:?}", self::words(&texts));
        }
        assert_eq!(app.supcom.wizard.step, Step::Import, "it waits: not done");
        assert!(!has(&texts, "STOP"), "nothing to stop");
        assert!(started().is_empty(), "nothing made");
        click(&ctx, &mut app, size, &texts, "CLOSE");
        assert!(!app.supcom.open && !app.supcom.wizard.shown, "put away");
        // The game found: it begins by itself once the looks are in.
        with_the_game(&mut app, maps_found([State::New; 6]), factions_found([State::New; 4]), music_found(State::Outdated), menus_found(State::New));
        app.apply(Action::SupcomWizard(Kind::Update), &eframe::Frame::_new_kittest());
        settled(&ctx, &mut app, size);
        until_done(&ctx, &mut app, size);
        assert_eq!(started().iter().map(|(tab, _)| *tab).collect::<Vec<_>>(), [Tab::Music]);
        app.supcom.close();
        // The Mods page's line: the game not found, said; its cross, kept until the next version.
        app.supcom.offer.pretend(false);
        app.page = crate::app::Page::Mods;
        let painted = |app: &mut LauncherApp| {
            let mut texts = Vec::new();
            for _ in 0..4 {
                texts = whole(&ctx, app, Vec::new());
            }
            texts
        };
        let texts = painted(&mut app);
        assert!(has(&texts, "Made by an older TA Reborn: the music. Updating needs the game, which was not found on this computer."), "{:?}", self::words(&texts));
        let later = spoken(&ctx, &mut app, "NOT NOW").expect("its cross");
        let press = |pressed: bool| egui::Event::PointerButton { pos: later, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        whole(&ctx, &mut app, vec![egui::Event::PointerMoved(later), press(true)]);
        whole(&ctx, &mut app, vec![press(false)]);
        // (The mod's own card goes on saying what it needs: the offer's line is what goes.)
        assert!(!words(&painted(&mut app)).iter().any(|w| w.starts_with("Made by an older TA Reborn: the music")));
        assert!(supcom::load_update_later(&root), "kept until the next version");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The maps the wizard had still to make as the launcher closed are kept with its maps' part,
    /// and offered again at the next start though the pack is made (in part): IMPORT IN ONE GO…
    /// offers the maps' part again, those maps alone, less those made; the MAPS tab has them
    /// chosen still.
    #[test]
    fn the_maps_left_waiting_are_offered_again_once_the_pack_is_made() {
        let (root, ctx, mut app) = launcher("maps_left");
        fake_ta(&mut app, &root);
        with_the_game(&mut app, maps_found([State::New; 6]), factions_found([State::New; 4]), music_found(State::New), menus_found(State::New));
        let size = vec2(1120.0, 720.0);
        app.apply(Action::SupcomOpen(Tab::Maps), &eframe::Frame::_new_kittest());
        settled(&ctx, &mut app, size);
        // (The launcher closing with the maps' part to come: it and its maps kept.)
        app.supcom.wizard.begin(vec![Tab::Factions, Tab::Maps]);
        app.keep_wizard_pending();
        assert_eq!(supcom::load_pending(&root), [Tab::Maps, Tab::Factions]);
        let game: Vec<String> = (0..5).map(|i| format!("scmp_{i:03}")).collect();
        assert_eq!(supcom::load_pending_maps(&root), game, "the game's own, not the player's");
        drop(app);
        // The next start: the pack made (its first map), the factions too.
        installed(&root, Tab::Maps, &ta_supcom::convert::VERSION.to_string());
        installed(&root, Tab::Factions, &factions::VERSION.to_string());
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", root.join("config.toml").to_str().unwrap()]);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        fake_ta(&mut app, &root);
        let mut maps = maps_found([State::New; 6]);
        maps.maps[0].state = State::Imported;
        with_the_game(&mut app, maps, factions_found([State::Imported; 4]), music_found(State::New), menus_found(State::New));
        app.page = crate::app::Page::Mods;
        let mut texts = Vec::new();
        for _ in 0..4 {
            texts = whole(&ctx, &mut app, Vec::new());
        }
        assert!(has(&texts, "The import stopped as the launcher closed, before the maps were made."), "{:?}", self::words(&texts));
        let import = at(&texts, "IMPORT IN ONE GO…");
        let press = |pressed: bool| egui::Event::PointerButton { pos: import, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        whole(&ctx, &mut app, vec![egui::Event::PointerMoved(import), press(true)]);
        whole(&ctx, &mut app, vec![press(false)]);
        assert!(app.supcom.open && app.supcom.wizard.shown && app.supcom.wizard.offered.contains(&Tab::Maps), "the maps' part offered again: {:?}", app.supcom.wizard.offered);
        assert!(app.supcom.wizard.is_ticked(Tab::Maps) && !app.supcom.wizard.is_ticked(Tab::Music));
        let texts = settled(&ctx, &mut app, size);
        assert!(has(&texts, "4 skirmish maps"), "those left, less the one made: {:?}", self::words(&texts));
        let tile = app.choice_tile(Tab::Maps, &app.wizard_choice(Tab::Maps)).pick.expect("its box");
        assert!(tile.spoken.contains("4 of the game's 5 skirmish maps, those still to be made (your own maps are on the MAPS tab)"), "{}", tile.spoken);
        assert!(app.supcom.pending.is_empty() && supcom::load_pending_maps(&root).is_empty(), "taken up: forgotten");
        drop(app);
        // The MAPS tab after a start with maps left waiting: those not made, chosen.
        supcom::save_pending_maps(&root, &game).unwrap();
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", root.join("config.toml").to_str().unwrap()]);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        app.skins.shutdown();
        fake_ta(&mut app, &root);
        let mut maps = maps_found([State::New; 6]);
        maps.maps[0].state = State::Imported;
        with_the_game(&mut app, maps, factions_found([State::Imported; 4]), music_found(State::New), menus_found(State::New));
        app.supcom.wizard = Default::default();
        app.supcom.show(Tab::Maps, app.supcom_roots());
        settled(&ctx, &mut app, size);
        let chosen: Vec<String> = app.supcom.chosen.iter().flatten().map(|f| f.file_name().unwrap().to_string_lossy().to_ascii_lowercase()).collect();
        assert_eq!(chosen, game[1..], "the maps left waiting, not made yet, chosen still");
        assert_eq!(supcom::load_pending_maps(&root), game[1..], "the one made since let go of");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// Before it is made, a part says what it switches in the settings (SOUNDTRACK, MENU THEME);
    /// under way, the wizard says which part of how many is in hand and about how long is left;
    /// done, PLAY A SKIRMISH opens a skirmish on a map it made.
    #[test]
    fn the_wizard_says_what_it_switches_how_far_it_has_got_and_plays_a_map_it_made() {
        fn factions_held(import: &mut Import, tab: Tab) {
            match tab {
                Tab::Factions => {
                    record(import, tab);
                    import.factions.pretend_installing(HELD.with(|held| held.borrow().clone().expect("held")));
                }
                _ => pretend_at_once(import, tab),
            }
        }
        let (root, ctx, mut app) = launcher("say");
        fake_ta(&mut app, &root);
        with_the_game(&mut app, maps_found([State::New; 6]), factions_found([State::New; 4]), music_found(State::New), menus_found(State::New));
        let done = Arc::new(AtomicBool::new(false));
        HELD.with(|held| *held.borrow_mut() = Some(done.clone()));
        app.supcom.pretend_start = Some(factions_held);
        let size = vec2(1120.0, 720.0);
        app.apply(Action::SupcomOpen(Tab::Factions), &eframe::Frame::_new_kittest());
        settled(&ctx, &mut app, size);
        app.wizard_go(Step::Choose);
        let texts = settled(&ctx, &mut app, size);
        for (tab, short, long) in [
            (Tab::Music, "Switches SOUNDTRACK to it", "Once made, SOUNDTRACK is FORGED ALLIANCE: change that in Settings, Sound."),
            (Tab::Menus, "Switches MENU THEME to it", "Once made, MENU THEME is FORGED ALLIANCE: change that in Settings, Interface."),
        ] {
            assert!(has(&texts, short), "{short}: {:?}", self::words(&texts));
            let tile = app.choice_tile(tab, &app.wizard_choice(tab));
            let spoken = tile.pick.expect("its box").spoken;
            assert!(spoken.contains(long) && tile.more.contains(long), "{long}: {spoken} / {}", tile.more);
        }
        app.apply(Action::SupcomWizardImport, &eframe::Frame::_new_kittest());
        let texts = settled(&ctx, &mut app, size);
        assert!(has(&texts, "Making part 1 of 4: the factions.") && has(&texts, "TIME LEFT"), "{:?}", self::words(&texts));
        done.store(true, Ordering::Relaxed);
        until_done(&ctx, &mut app, size);
        let footer = app.wizard_footer_state();
        assert!(footer.skirmish && footer.map.as_deref() == Some("Map 001 (SC)"), "{:?}", footer.map);
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// Where nothing is to move, the stage stands still whichever part is on it, and asks for nothing more.
    #[test]
    fn the_stage_comes_to_rest() {
        let (root, ctx, mut app) = launcher("rest");
        fake_ta(&mut app, &root);
        with_the_game(&mut app, maps_found([State::New; 6]), factions_found([State::New; 4]), music_found(State::New), menus_found(State::New));
        app.apply(Action::SupcomOpen(Tab::Factions), &eframe::Frame::_new_kittest());
        let size = vec2(1120.0, 720.0);
        let mut window = eframe::Frame::_new_kittest();
        for (reduced, flashes) in [(true, false), (false, true)] {
            ta_ui::motion::set_reduced(&ctx, reduced);
            ta_ui::motion::set_reduced_flashes(&ctx, flashes);
            for name in ["FACTIONS", "MUSIC", "MENUS", "MAPS"] {
                // (By its plate, under the stage: its name is the lower there, once it is on the stage too.)
                let texts = settled(&ctx, &mut app, size);
                let plate = texts.iter().filter(|(text, ..)| text == name).map(|(_, rect, _)| rect.center()).max_by(|a, b| a.y.total_cmp(&b.y)).expect(name);
                let mut events = vec![egui::Event::PointerMoved(plate)];
                let began = std::time::Instant::now();
                loop {
                    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), events: std::mem::take(&mut events), ..Default::default() };
                    let mut output = ctx.run_ui(input, |ui| {
                        app.logic(ui.ctx(), &mut window);
                        app.supcom_dialog(ui.ctx());
                    });
                    output.textures_delta.clear();
                    let next = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
                    let named = texts_of(&output.shapes).iter().filter(|(text, ..)| text == name).count();
                    if named == 2 && app.supcom.reels.ready() && next >= std::time::Duration::from_secs(1) {
                        break;
                    }
                    assert!(began.elapsed() < std::time::Duration::from_secs(20), "{name}, there {named} times: the next frame after {next:?}, asked for by {:?}", ctx.repaint_causes());
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
            }
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// With a large interface in a small window (1120×720 at 1.6 is about 700×450) too, the parts are wholly in
    /// sight under the folder, each named (their pictures were drawn under the view's foot and held out of sight,
    /// a blank under the folder).
    #[test]
    fn the_parts_are_in_sight_in_a_small_window() {
        let (root, ctx, mut app) = launcher("tiles_small");
        fake_ta(&mut app, &root);
        with_the_game(&mut app, maps_found([State::New; 6]), factions_found([State::New; 4]), music_found(State::New), menus_found(State::New));
        app.apply(Action::SupcomOpen(Tab::Factions), &eframe::Frame::_new_kittest());
        for size in [vec2(700.0, 450.0), vec2(1120.0, 720.0)] {
            let texts = settled(&ctx, &mut app, size);
            for words in ["FACTIONS", "MUSIC", "MENUS", "MAPS"] {
                let (_, rect, clip) = texts.iter().find(|(text, _, _)| text == words).unwrap_or_else(|| panic!("{words} at {size:?}: {:?}", self::words(&texts)));
                assert!(clip.contains_rect(*rect), "{words} in sight at {size:?}: {rect:?}, clipped to {clip:?}");
            }
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// In a small window (723 × 461 points, as 940 × 600 at 1.3 times) the wizard's buttons stay
    /// in sight on every step, and its steps above.
    #[test]
    fn the_wizards_buttons_stay_in_sight_in_a_small_window() {
        let (root, ctx, mut app) = launcher("small");
        fake_ta(&mut app, &root);
        with_the_game(&mut app, maps_found([State::New; 6]), factions_found([State::New; 4]), music_found(State::New), menus_found(State::New));
        let done = Arc::new(AtomicBool::new(false));
        HELD.with(|held| *held.borrow_mut() = Some(done.clone()));
        app.supcom.pretend_start = Some(pretend_held);
        let size = vec2(723.0, 461.0);
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        app.apply(Action::SupcomOpen(Tab::Maps), &eframe::Frame::_new_kittest());
        let seen = |texts: &Texts, words: &str| {
            let (_, rect, clip) = texts.iter().find(|(text, _, _)| text == words).unwrap_or_else(|| panic!("{words}: {:?}", self::words(texts)));
            assert!(screen.contains_rect(*rect) && clip.contains_rect(*rect), "{words} in sight: {rect:?}, clipped to {clip:?}");
        };
        let texts = settled(&ctx, &mut app, size);
        for words in ["IMPORT", "CLOSE", "2  WHAT TO MAKE"] {
            seen(&texts, words);
        }
        app.apply(Action::SupcomWizardImport, &eframe::Frame::_new_kittest());
        let texts = settled(&ctx, &mut app, size);
        for words in ["STOP", "CLOSE", "3  IMPORTING"] {
            seen(&texts, words);
        }
        app.apply(Action::SupcomWizardStop, &eframe::Frame::_new_kittest());
        done.store(true, Ordering::Relaxed);
        until_done(&ctx, &mut app, size);
        let texts = settled(&ctx, &mut app, size);
        for words in ["PLAY A SKIRMISH", "CLOSE", "4  DONE"] {
            seen(&texts, words);
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }
}
