//! The box for everything: Ctrl+K on any page, or the plate in the header. A line to type in, and under it what
//! answers, each with its picture: maps, mods, skins, battles, the ways into the game, pages, settings, and what
//! the launcher does. The one chosen stands beside the list, large, with what can be done with it; the first of
//! that is an Enter away, so that a battle on a map is a few letters of its name and Enter, from anywhere. A verb may
//! be typed with the name ("edit coast", "turn off naval"): it is then the first ([`found`]).
//!
//! With nothing typed it has the battles a press away and the ways into the game. What is switched in it (a mod, a
//! favourite, the music) is seen to change there, and it stays; everything else closes it.

mod found;

use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::time::Duration;

use egui::emath::GuiRounding as _;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Align, Color32, Context, CornerRadius, Event, EventFilter, Id, Key, Layout, Mesh, Modifiers, Painter, Pos2, Rect, Response, RichText, ScrollArea, Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2};
use ta_ui::i18n::{t, tf};
use ta_ui::metal::{self, Slab};
use ta_ui::motion;
use ta_ui::panel::{self, Panel};
use ta_ui::scroll::Behind;
use ta_ui::settings::Setting;
use ta_ui::sound::{self, UiSound};
use ta_ui::steel::{self, Lamp, Works};
use ta_ui::tooltip::TooltipExt as _;

use super::deck::{self, Mode};
use super::land::Stage;
use super::mod_wall::Seen;
use super::play::{BattleWay, MODES};
use super::posters;
use crate::app::{LauncherApp, Page, page_icon};
use crate::mod_library::Item;
use crate::theme::*;
use crate::widgets::{self, ActionButton, NavIcon};
use found::{Command, Group, Hit, Said, Verb, What};

/// How long a thing is chosen before its battlefield is drawn: not each one the arrows pass.
const REST: f64 = 0.15;
/// How long its picture takes to come up.
const COME: f32 = 0.16;
/// How many battlefields drawn for it are kept in memory.
const DRAWN: usize = 12;
/// The frame round what is in it: the dialog's plate, its pipes and their margins; and the least of the page
/// that is seen past it.
const FRAME: Vec2 = vec2(60.0, 56.0);
const PAST: Vec2 = vec2(20.0, 16.0);
/// The height of a kind's name over its things, and of the buttons; over the first of the names.
const TITLE: f32 = 24.0;
const FIRST_VERB: f32 = 38.0;
const OTHER_VERB: f32 = 30.0;
const OVER: f32 = 4.0;
/// How far from the steel round its bay what is in it stands; and how tall the bay under the list is in a small window,
/// with what can be done in it.
const IN: f32 = 14.0;
const FOOT: f32 = OTHER_VERB + 24.0;

fn field_id() -> Id {
    Id::new("launcher_finder_field")
}

/// The box: what is typed in it, what that finds, and which of it is chosen.
#[derive(Default)]
pub(crate) struct Finder {
    pub(crate) open: bool,
    text: String,
    found: Rc<Vec<Group>>,
    /// What they were found by, and in ([`LauncherApp::finder_stamp`]); the words alone.
    stamp: Option<(u64, String)>,
    /// The one chosen, counted through the groups, and since when (egui's time); and whether the player chose it:
    /// until they do, it is the first, whatever comes in before it.
    chosen: usize,
    since: f64,
    moved: bool,
    /// What can be done with it, and as of when ([`LauncherApp::chosen_verbs`]).
    verbs: Rc<Vec<Verb>>,
    verbs_at: Option<u64>,
    /// The pass it was opened in: the key that opened it is not for what is in it.
    opened: u64,
    /// The settings by name, listed once something is typed, and in which language.
    settings: Rc<Vec<Setting>>,
    listed: Option<u32>,
    /// The maps whose battlefields were drawn for it, the last one last.
    drawn: VecDeque<String>,
    /// The list was laid out anew, and starts from its top; the choice was moved by the keys, and is brought into view.
    anew: bool,
    reveal: bool,
    /// The first button of what can be done, for a gamepad to go to.
    button: Option<Id>,
    /// The maps were read for it, away from their page (`LauncherApp::maps_tick`); and a map in sight has no
    /// picture yet, which takes reading them again.
    pub(crate) maps_read: bool,
    pub(crate) pictures_wait: bool,
}

/// How it is laid out in a window: nothing in it moves as what is found changes. One frame, its glass parted into bays
/// by bars: the line to type in from side to side, the list under it, and beside that the one chosen.
struct Plan {
    size: Vec2,
    /// How tall the bay to type in is.
    field: f32,
    row: f32,
    picture: Vec2,
    /// The one chosen stands beside the list; else only what can be done with it does, under it.
    beside: bool,
}

impl Plan {
    fn of(window: Vec2) -> Plan {
        let room = window - FRAME - PAST;
        let size = vec2((400.0 + 0.48 * window.x).min(1100.0).min(room.x), (220.0 + 0.43 * window.y).min(680.0).min(room.y)).floor();
        let low = size.y < 340.0;
        Plan {
            size,
            field: if size.y < 300.0 { 44.0 } else if window.y < 560.0 { 48.0 } else { 58.0 },
            row: if low { 40.0 } else { 44.0 },
            picture: if low { vec2(52.0, 32.0) } else { vec2(60.0, 36.0) },
            beside: size.x >= 700.0,
        }
    }

    /// Its bays, each from the middle of one conduit or bar to the next (`path`: the frame's): the field, the list, and
    /// what is beside that or under it.
    fn bays(&self, path: Rect) -> [Rect; 3] {
        let (field, rest) = path.split_top_bottom_at_y((path.min.y + self.field).round());
        let (list, chosen) = if self.beside {
            rest.split_left_right_at_x((rest.min.x + rest.width() * 0.54).round())
        } else {
            rest.split_top_bottom_at_y((rest.max.y - FOOT).round())
        };
        [field, list, chosen]
    }
}

/// A line of the list: a kind's name, or a thing (counted through the groups).
struct Line {
    y: f32,
    height: f32,
    what: LineOf,
}

enum LineOf {
    Title(&'static str),
    Hit(usize),
}

/// The lines of `found`, and how tall they are together.
fn lines(found: &[Group], row: f32) -> (Vec<Line>, f32) {
    let (mut lines, mut y, mut at) = (Vec::new(), OVER, 0);
    for group in found {
        lines.push(Line { y, height: TITLE, what: LineOf::Title(group.title) });
        y += TITLE;
        for _ in &group.hits {
            lines.push(Line { y, height: row, what: LineOf::Hit(at) });
            y += row;
            at += 1;
        }
        y += space::XS;
    }
    (lines, y)
}

fn count(found: &[Group]) -> usize {
    found.iter().map(|group| group.hits.len()).sum()
}

fn hit(found: &[Group], at: usize) -> Option<&Hit> {
    found.iter().flat_map(|group| &group.hits).nth(at)
}

/// What the keys ask of the list, taken before the field sees them.
#[derive(Default)]
struct Keys {
    /// Down (or up) so many, round the ends or not (a key held down stops at them).
    step: isize,
    round: bool,
    page: isize,
    /// To the first, or to the last.
    end: Option<bool>,
    /// The first of what can be done, or (with Ctrl) the second.
    act: Option<usize>,
}

/// What stands for a thing in its frame.
enum Shown {
    Picture(TextureHandle),
    /// A mod's banner, as its card has it.
    Banner(Item),
    /// A skin with no picture to be made: its colours.
    Colours(Vec<Color32>),
    /// No picture of its own: a mark.
    Mark(NavIcon),
    Way(Mode),
    /// Its picture is on its way.
    Coming,
}

impl LauncherApp {
    /// Opens the box, with nothing typed in it yet.
    pub(crate) fn open_finder(&mut self, ctx: &Context) {
        if !self.finder.open {
            self.finder = Finder { open: true, opened: ctx.cumulative_pass_nr(), since: ctx.input(|i| i.time), anew: true, maps_read: self.finder.maps_read, ..Finder::default() };
        }
    }

    /// The box with `text` typed in it (captures).
    pub(crate) fn find_for(&mut self, text: &str) {
        self.finder = Finder { open: true, text: text.to_string(), anew: true, ..Finder::default() };
    }

    fn close_finder(&mut self) {
        let drawn = std::mem::take(&mut self.finder.drawn);
        // (What the maps were read for goes on until their archives are let go of.)
        self.finder = Finder { maps_read: self.finder.maps_read, ..Finder::default() };
        self.let_go_of_battlefields(drawn);
    }

    /// Lets go of battlefields drawn for the box, but for those the wall has as well: they are on the disk.
    fn let_go_of_battlefields(&mut self, maps: impl IntoIterator<Item = String>) {
        let wall = self.wall_maps();
        for map in maps {
            if !wall.iter().any(|field| field.map == map) {
                self.stills.let_go(&map);
            }
        }
    }

    /// The box, over whatever page there is.
    pub(crate) fn finder_dialog(&mut self, ctx: &Context) {
        if !self.finder.open {
            return;
        }
        // (Something asks, of itself or for what was done here: it has the window.)
        if self.asking() {
            self.close_finder();
            return;
        }
        let window = ctx.content_rect();
        let plan = Plan::of(window.size());
        let shown = panel::modal_within(ctx, "launcher_finder", Panel::new("").width(plan.size.x), true, window, |ui| self.finder_box(ui, &plan));
        self.finder_pictures(ctx);
        let (act, closed) = shown.inner;
        match act.and_then(|act| self.finder.verbs.get(act).cloned()) {
            Some(Verb { why_not: Some(why), .. }) => self.notify(why, WARN),
            Some(verb) => {
                if !verb.stays {
                    self.close_finder();
                }
                self.finder.verbs_at = None;
                self.do_it(ctx, verb.does);
            }
            None if shown.exit || closed => {
                sound::play(ctx, UiSound::Back);
                self.close_finder();
            }
            None => {}
        }
    }

    /// What is in the dialog: the field, the list, and the one chosen. Which of what can be done with that is to be, and
    /// whether the box is to be closed.
    fn finder_box(&mut self, ui: &mut Ui, plan: &Plan) -> (Option<usize>, bool) {
        let ctx = ui.ctx().clone();
        let (whole, _) = ui.allocate_exact_size(plan.size, Sense::hover());
        let (mut bays, path) = panel::bays(ui, whole);
        let ui = &mut bays;
        let [field, list, chosen] = plan.bays(path);
        let (keys, closed) = self.finder_keys(&ctx);
        let closed = self.finder_field(ui, panel::seen_of(field), plan) || closed;
        self.look_up(ui);
        self.go_by_keys(&ctx, &keys, ((list.height() / plan.row) as usize).saturating_sub(1).max(1));
        // (The steel lies over the edges of what is between it, and throws its shade on it.)
        let shade = |works: &mut Works, bay: Rect| works.shade_inside(bay, 16.0 * panel::weight(), 0.8);
        let found = self.finder.found.clone();
        let Some(hit) = hit(&found, self.finder.chosen) else {
            let rest = list.union(chosen);
            self.nothing_found(ui, panel::seen_of(rest));
            panel::bolted(ui, path, |works| {
                for bay in [field, rest] { shade(works, bay); }
                works.divider_across(field.max.y, path.min.x, path.max.x);
            });
            return (None, closed);
        };
        let verbs = self.chosen_verbs(&ctx, hit);
        let said = self.told(hit);
        let act = self.finder_list(ui, panel::seen_of(list), plan, &found, &verbs);
        let pressed = if plan.beside {
            self.finder_chosen(ui, panel::seen_of(chosen).round_ui(), hit, &said, &verbs)
        } else {
            self.finder_foot(ui, Rect::from_center_size(chosen.center(), vec2(chosen.width() - 2.0 * IN, OTHER_VERB)).round_ui(), &verbs)
        };
        panel::bolted(ui, path, |works| {
            shade(works, field);
            if plan.beside {
                shade(works, chosen);
                works.divider(list.max.x, list.min.y, path.max.y);
            } else {
                works.divider_across(list.max.y, path.min.x, path.max.x);
            }
            works.divider_across(field.max.y, path.min.x, path.max.x);
        });
        // (Read out as it is chosen, by its name, what it is and what Enter does.)
        let told = [said.name.as_str(), said.detail.as_str(), verbs.first().map_or("", |verb| verb.label.as_str())].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(", ");
        ctx.accesskit_node_builder(Id::new("launcher_finder_chosen"), |node| {
            node.set_role(egui::accesskit::Role::Status);
            node.set_label(told);
            node.set_live(egui::accesskit::Live::Polite);
            node.set_live_atomic();
            node.set_bounds(egui::accesskit::Rect { x0: list.min.x as f64, y0: list.min.y as f64, x1: list.max.x as f64, y1: list.max.y as f64 });
        });
        let act = act.or(pressed).or_else(|| keys.act.filter(|act| *act < verbs.len()).inspect(|_| sound::play(&ctx, UiSound::Button)));
        (act, closed)
    }

    /// The keys for the list, whatever has the focus: the field gets the rest. Whether they close the box.
    fn finder_keys(&mut self, ctx: &Context) -> (Keys, bool) {
        let field = field_id();
        let focused = ctx.memory(|m| m.focused());
        match focused {
            Some(id) if id != field => {
                // A button has it: up and down are the list's still, and what is typed is the field's.
                ctx.memory_mut(|m| m.set_focus_lock_filter(id, EventFilter { vertical_arrows: true, ..EventFilter::default() }));
                let typed = ctx.input(|i| i.events.iter().any(|event| match event {
                    Event::Text(text) | Event::Paste(text) => !text.trim().is_empty(),
                    Event::Key { key: Key::Backspace, pressed: true, .. } => true,
                    _ => false,
                }));
                if typed {
                    ctx.memory_mut(|m| m.request_focus(field));
                }
            }
            Some(_) => {}
            None => ctx.memory_mut(|m| m.request_focus(field)),
        }
        // (The key that opened it is not for it: Enter on its plate.)
        if self.finder.opened == ctx.cumulative_pass_nr() {
            return (Keys::default(), false);
        }
        let (own, empty) = (focused.is_none_or(|id| id == field), self.finder.text.is_empty());
        // (A gamepad goes on to the buttons with its right, as the keyboard does with Tab.)
        if own && ta_ui::pad::in_use(ctx) && let Some(button) = self.finder.button && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight)) {
            ctx.memory_mut(|m| m.request_focus(button));
        }
        ctx.input_mut(|i| {
            let mut keys = Keys::default();
            i.events.retain(|event| {
                let Event::Key { key, pressed: true, repeat, modifiers, .. } = event else { return true };
                match key {
                    Key::ArrowDown | Key::ArrowUp if !modifiers.alt => {
                        keys.step += if *key == Key::ArrowDown { 1 } else { -1 };
                        keys.round = !repeat;
                    }
                    Key::PageDown => keys.page += 1,
                    Key::PageUp => keys.page -= 1,
                    Key::Home | Key::End if empty || modifiers.command => keys.end = Some(*key == Key::End),
                    // (Held down it does nothing more than it did.)
                    Key::Enter if own => {
                        if !repeat {
                            keys.act = Some(usize::from(modifiers.command));
                        }
                    }
                    _ => return true,
                }
                false
            });
            let closed = i.consume_key(Modifiers::COMMAND, Key::K) || i.consume_key(Modifiers::COMMAND, Key::F);
            (keys, closed)
        })
    }

    /// The choice moved as the keys have it; `page`: how many are in sight at once.
    fn go_by_keys(&mut self, ctx: &Context, keys: &Keys, page: usize) {
        let last = count(&self.finder.found) as isize - 1;
        let now = self.finder.chosen as isize;
        let next = match keys.end {
            _ if last < 0 => return,
            Some(end) => if end { last } else { 0 },
            None if keys.page != 0 => (now + keys.page * page as isize).clamp(0, last),
            None if keys.step != 0 && keys.round => (now + keys.step).rem_euclid(last + 1),
            None if keys.step != 0 => (now + keys.step).clamp(0, last),
            None => return,
        };
        self.choose(ctx, next as usize);
        self.finder.reveal = true;
    }

    fn choose(&mut self, ctx: &Context, at: usize) {
        self.finder.moved = true;
        if at != self.finder.chosen {
            (self.finder.chosen, self.finder.since, self.finder.verbs_at) = (at, ctx.input(|i| i.time), None);
            ctx.request_repaint();
        }
    }

    // ---- What is found ------------------------------------------------------------------------

    /// What the box finds is found by: the words, and all there is to be found. What it switches itself is not
    /// among it, so that nothing jumps about under the player's hand.
    fn finder_stamp(&self) -> u64 {
        let mut stamp = DefaultHasher::new();
        self.finder.text.trim().hash(&mut stamp);
        (self.maps.looks(), self.maps.catalogue.entries.len(), self.mods.look, self.mods.mods.len(), ta_ui::i18n::generation()).hash(&mut stamp);
        (self.skins.catalog.entries.len(), self.skins.preview_revision, self.config.mods.sets.len(), self.finder.settings.len()).hash(&mut stamp);
        (self.battles.save.as_ref().map(|save| &save.path), self.battles.replay.as_ref().map(|replay| &replay.path), self.battles.loading()).hash(&mut stamp);
        (self.battles.rematch.as_ref().map(|rematch| &rematch.map), self.battles.next_mission.as_ref().map(|next| &next.title), &self.day.map, self.detection.install().is_some()).hash(&mut stamp);
        stamp.finish()
    }

    /// Finds what answers the words, where they or what there is have changed.
    fn look_up(&mut self, ui: &mut Ui) {
        let text = self.finder.text.trim().to_string();
        if !text.is_empty() && self.finder.listed != Some(ta_ui::i18n::generation()) {
            self.finder.listed = Some(ta_ui::i18n::generation());
            self.finder.settings = Rc::new(self.every_setting(ui));
        }
        let stamp = self.finder_stamp();
        if self.finder.stamp.as_ref().is_some_and(|(known, _)| *known == stamp) {
            return;
        }
        let began = std::time::Instant::now();
        let settings = self.finder.settings.clone();
        let found = self.find(&text, &settings);
        log::debug!("found {} for “{text}” in {:.2} ms", count(&found), began.elapsed().as_secs_f64() * 1000.0);
        let was = hit(&self.finder.found, self.finder.chosen).map(|hit| (hit.what.clone(), hit.wish));
        let same = self.finder.stamp.replace((stamp, text.clone())).is_some_and(|(_, known)| known == text);
        self.finder.moved &= same;
        // (The words as they were, what the player chose stays so; else the nearest is.)
        let place = was.as_ref().filter(|_| self.finder.moved).and_then(|(was, _)| found.iter().flat_map(|group| &group.hits).position(|hit| hit.what.is(was)));
        let chosen = place.unwrap_or(if self.finder.moved { self.finder.chosen.min(count(&found).saturating_sub(1)) } else { 0 });
        // (The same thing still, as more of its name is typed: its picture does not come up again.)
        if !hit(&found, chosen).zip(was.as_ref()).is_some_and(|(hit, (was, _))| hit.what.is(was)) {
            self.finder.since = ui.input(|i| i.time);
        }
        (self.finder.found, self.finder.chosen, self.finder.verbs_at) = (Rc::new(found), chosen, None);
        self.finder.anew |= !same;
    }

    /// Every setting the Settings page has, by name.
    fn every_setting(&mut self, ui: &mut Ui) -> Vec<Setting> {
        self.soundtracks.refresh(&self.mods, &self.config.mods.enabled);
        let host = ta_ui::settings::Host {
            in_game: false,
            msaa_running: 0,
            ray_tracing_running: false,
            native: super::settings::native_resolution(ui.ctx()),
            gpu_kind: super::about::computer(ui.ctx()).and_then(|hw| hw.gpu_kind),
            languages: &self.languages,
            language_dirs: &self.language_dirs,
            height: None,
            experimental: !crate::experimental::Feature::ALL.is_empty(),
            soundtracks: self.soundtracks.names(),
            fa_menus: self.mods.get(ta_supcom::menus::MOD_ID).is_some() && self.config.mods.enabled.iter().any(|id| id == ta_supcom::menus::MOD_ID),
            optimise: None,
            displays: &[],
        };
        ta_ui::settings::SettingsView::every(ui, &self.config, &host)
    }

    /// What can be done with the one chosen, looked at again twice a second (a map's looks at the disk).
    fn chosen_verbs(&mut self, ctx: &Context, hit: &Hit) -> Rc<Vec<Verb>> {
        let slot = (ctx.input(|i| i.time) * 2.0) as u64;
        if self.finder.verbs_at != Some(slot) {
            self.finder.verbs_at = Some(slot);
            self.finder.verbs = Rc::new(self.verbs(hit));
        }
        self.finder.verbs.clone()
    }

    // ---- Its pictures -------------------------------------------------------------------------

    /// Whether what is on show in it has its pictures (captures).
    pub(crate) fn finder_ready(&self) -> bool {
        if !self.finder.open {
            return true;
        }
        let land = hit(&self.finder.found, self.finder.chosen).and_then(|hit| self.land_of(&hit.what)).is_none_or(|field| {
            self.stills.picture(&field.map).is_some() || self.stills.missing(&field.map) || self.reliefs.refused()
        });
        let maps = self.maps.loaded_for.is_some() && !self.maps.busy() && self.maps.thumbs.idle() && !self.finder.pictures_wait;
        self.finder.stamp.is_some() && land && maps && !self.posters.loading() && self.mod_media.borrow().idle() && self.mod_faces.borrow().idle() && !self.hangar.loading()
            && self.skins.browser.preview.thumbnails_idle()
    }

    /// Has the pictures made that the box wants, on whatever page it is: those the page under it has made for itself
    /// come to it as well.
    fn finder_pictures(&mut self, ctx: &Context) {
        if !self.finder.open {
            return;
        }
        if self.page != Page::Play {
            self.posters.poll(ctx);
        }
        if self.page != Page::Mods {
            self.media.start(self.store.dir().join("cache").join("moddb"), self.offline);
            self.mod_media.get_mut().poll(ctx);
            self.hangar.poll(ctx);
        }
        if self.page != Page::Skins {
            self.skins.browser.preview.poll_thumbnails(ctx, self.skins.preview_revision);
        }
        // The land of the one chosen, in relief, once it has been chosen for a moment.
        if self.reliefs.refused() || self.stage() == Stage::Away {
            return;
        }
        let land = hit(&self.finder.found, self.finder.chosen).and_then(|hit| self.land_of(&hit.what));
        if let Some(field) = land {
            let left = REST - (ctx.input(|i| i.time) - self.finder.since);
            if left > 0.0 && !self.stills.known(&field.map) {
                ctx.request_repaint_after(Duration::from_secs_f64(left + 0.01));
            } else {
                if !self.stills.known(&field.map) {
                    self.finder.drawn.push_back(field.map.clone());
                    let old: Vec<String> = self.finder.drawn.drain(..self.finder.drawn.len().saturating_sub(DRAWN)).collect();
                    self.let_go_of_battlefields(old);
                }
                let root = self.detection.install().map(|install| install.root.clone());
                let cache = crate::library::cache_dir(&self.store.dir(), "battles");
                self.stills.want(ctx, root.as_deref(), [field], &self.mods, cache);
            }
        }
        self.stills.poll(ctx, &mut self.reliefs);
    }

    /// What stands for `what`, but for its land in relief.
    fn shown_of(&mut self, ui: &Ui, what: &What) -> Shown {
        match what {
            What::Map { at, .. } => self.map_from_above(*at),
            What::Way(way) => {
                let map = match way {
                    BattleWay::Rematch(rematch) => Some(rematch.map.clone()),
                    BattleWay::Day(map) | BattleWay::First(map) => Some(map.clone()),
                    BattleWay::Continue(record) | BattleWay::Watch(record) => self.debriefs.map_of(record),
                    BattleWay::Mission(_) | BattleWay::Lessons => None,
                };
                let mode = self.told_of(way).map_or(Mode::Skirmish, |told| told.mode);
                self.map_or_way(ui, map.as_deref(), mode)
            }
            What::Battle(reel) => {
                let map = self.debriefs.map_of(reel.record());
                self.map_or_way(ui, map.as_deref(), reel.mode())
            }
            What::Mode(place) => self.map_or_way(ui, None, MODES[*place].mode),
            What::Mod(id) => Item::of(&self.mods, id).map_or(Shown::Mark(NavIcon::Mods), Shown::Banner),
            What::Skin(id) => self.skin_thumbnail(ui.ctx(), id),
            What::Page(page) | What::All { page, .. } => Shown::Mark(page_icon(*page)),
            What::Setting(category, _) => Shown::Mark(category.icon()),
            What::Do(Command::Music) => Shown::Mark(NavIcon::Sound),
            What::Do(Command::Shortcuts) => Shown::Mark(NavIcon::Controls),
            What::Do(Command::SafeGraphics) => Shown::Mark(NavIcon::Graphics),
            What::Do(command) => Shown::Mark(page_icon(command.page())),
            What::Commander(_) => Shown::Mark(NavIcon::Profile),
            What::ModSet(_) => Shown::Mark(NavIcon::Mods),
        }
    }

    /// The catalogue's map `at` from above.
    fn map_from_above(&mut self, at: usize) -> Shown {
        self.finder.pictures_wait |= self.maps.thumb_waits(at);
        match self.maps.thumb(at) {
            (Some(picture), _) => Shown::Picture(picture),
            (None, true) => Shown::Mark(NavIcon::Maps),
            (None, false) => Shown::Coming,
        }
    }

    /// The map a battle is on, where it is here; else the way into the game it is of.
    fn map_or_way(&mut self, ui: &Ui, map: Option<&str>, mode: Mode) -> Shown {
        let at = map.and_then(|map| self.maps.catalogue.entries.iter().position(|entry| entry.active && !entry.shadowed && entry.stem.eq_ignore_ascii_case(map)));
        match (at, self.way_picture(ui.ctx(), mode)) {
            (Some(at), _) => self.map_from_above(at),
            (None, Some((picture, _))) => Shown::Picture(picture.clone()),
            (None, None) => Shown::Way(mode),
        }
    }

    fn skin_thumbnail(&mut self, ctx: &Context, id: &str) -> Shown {
        let reference = self.skin_reference();
        let (root, cache, revision) = (self.store.dir().join("skins"), crate::library::cache_dir(&self.store.dir(), "skins"), self.skins.preview_revision);
        let Some(entry) = self.skins.catalog.entries.iter().find(|entry| entry.id == id) else { return Shown::Mark(NavIcon::Mods) };
        match self.skins.browser.preview.thumbnail(ctx, &entry.id, entry.version, revision, root, &reference, cache) {
            (Some(picture), _) => Shown::Picture(picture),
            (None, true) => match &entry.livery {
                Some(livery) if !livery.colours.is_empty() => Shown::Colours(livery.colours.iter().map(|colour| Color32::from_rgb(colour.0[0], colour.0[1], colour.0[2])).collect()),
                _ => Shown::Mark(page_icon(Page::Skins)),
            },
            (None, false) => Shown::Coming,
        }
    }

    // ---- As it is drawn -----------------------------------------------------------------------

    /// The field: the darkest of the glass, from side to side; the sign of a search over the list's pictures, what is
    /// typed over its names, and the key that closes the box at its end. Whether that was pressed.
    fn finder_field(&mut self, ui: &mut Ui, rect: Rect, plan: &Plan) -> bool {
        let ctx = ui.ctx().clone();
        let painter = ui.painter().clone();
        painter.rect_filled(rect, 0.0, BG_DEEP);
        let typed = !self.finder.text.is_empty();
        let large = plan.field >= 56.0;
        widgets::paint_glyph(&painter, widgets::Glyph::Search, pos2(rect.min.x + IN + plan.picture.x / 2.0, rect.center().y), if large { 1.55 } else { 1.2 }, if typed { CREAM_BRIGHT } else { CREAM });
        // The key that closes it, which a click presses.
        let word = t("Esc");
        let width = widgets::galley(ui, RichText::new(word).font(strong(12.0))).size().x + 14.0;
        let cap = Rect::from_center_size(pos2(rect.max.x - IN - width / 2.0, rect.center().y), vec2(width, 22.0)).round_ui();
        let mut slot = ui.new_child(UiBuilder::new().id_salt("finder_close").max_rect(cap));
        panel::keycap(&mut slot, word);
        let close = ui.interact(cap.expand(5.0), Id::new("launcher_finder_close"), Sense::CLICK).on_hover_cursor(egui::CursorIcon::PointingHand);
        close.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, t("CLOSE")));
        // What is typed.
        let line = Rect::from_min_max(pos2(rect.min.x + IN + plan.picture.x + space::M - 2.0, rect.min.y), pos2(cap.min.x - space::M, rect.max.y));
        let mut slot = ui.new_child(UiBuilder::new().id_salt("finder_field").max_rect(line).layout(Layout::left_to_right(Align::Center)));
        let hint = t("A map, a mod, a setting, or what to do");
        let hint_text = widgets::fitted_galley(&slot, |size| RichText::new(hint).font(body(size)), if large { 18.0 } else { 15.0 }, line.width() - 4.0, 0.7);
        if !typed {
            painter.with_clip_rect(line).galley_with_override_text_color(pos2(line.min.x + 2.0, line.center().y - hint_text.size().y / 2.0), hint_text, STEEL_DIM);
        }
        let mut text = std::mem::take(&mut self.finder.text);
        let edit = egui::TextEdit::singleline(&mut text).id(field_id()).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).background_color(Color32::TRANSPARENT)
            .font(strong(if large { 21.0 } else { 17.0 })).text_color(TEXT_BRIGHT).desired_width(line.width()).min_size(vec2(0.0, line.height())).vertical_align(Align::Center)
            .return_key(None).show(&mut slot);
        self.finder.text = text;
        widgets::name_field(&edit.response, hint);
        // (While the maps are being read, more may come.)
        if self.maps.busy() && self.maps.loaded_for.is_some() && self.maps.catalogue.entries.is_empty() {
            ta_ui::progress::paint(ui, Rect::from_min_max(pos2(rect.min.x + IN, rect.max.y - 5.0), pos2(rect.max.x - IN, rect.max.y - 2.0)), None, true);
        }
        if close.clicked() {
            sound::play(&ctx, UiSound::Button);
        }
        close.clicked()
    }

    /// What answers, kind by kind. A click chooses, and on the one chosen it does the first of what can be done.
    fn finder_list(&mut self, ui: &mut Ui, rect: Rect, plan: &Plan, found: &[Group], verbs: &[Verb]) -> Option<usize> {
        let ctx = ui.ctx().clone();
        let (lines, height) = lines(found, plan.row);
        let mut slot = ui.new_child(UiBuilder::new().id_salt("finder_list").max_rect(rect).layout(Layout::top_down(Align::Min)));
        let mut area = ScrollArea::vertical().id_salt("finder_list").max_height(rect.height()).min_scrolled_height(0.0).auto_shrink([false, false]);
        let glide = Id::new("launcher_finder_glide");
        let chosen = lines.iter().position(|line| matches!(line.what, LineOf::Hit(at) if at == self.finder.chosen)).unwrap_or(0);
        if std::mem::take(&mut self.finder.anew) {
            area = area.vertical_scroll_offset(0.0);
            motion::glide_at(&ctx, glide, lines[chosen].y);
        }
        let mut act = None;
        ta_ui::scroll::show_list(&mut slot, area, Behind::Sheet, 1.0, |ui| {
            let (all, _) = ui.allocate_exact_size(vec2(crate::library::grid_width(ui.available_width()), height), Sense::hover());
            let at = |line: &Line| Rect::from_min_size(pos2(all.min.x, all.min.y + line.y), vec2(all.width(), line.height));
            if std::mem::take(&mut self.finder.reveal) {
                // (With its kind's name over the first of them, and nothing of a row cut.)
                let row = at(&lines[chosen]);
                let title = chosen.checked_sub(1).map(|over| &lines[over]).filter(|over| matches!(over.what, LineOf::Title(_)));
                let wanted = title.map_or(row, |over| row.union(at(over))).expand2(vec2(0.0, 4.0));
                let animation = if motion::reduced(&ctx) { egui::style::ScrollAnimation::none() } else { egui::style::ScrollAnimation::duration(0.1) };
                ui.scroll_to_rect_animation(wanted, None, animation);
            }
            // The one chosen is lit, the light gliding from the one before.
            let lit = Rect::from_min_size(pos2(all.min.x, (all.min.y + motion::glide(&ctx, glide, lines[chosen].y, 0.09)).round_ui()), vec2(all.width(), plan.row));
            panel::row_state(ui.painter(), lit, true, false);
            let mut rows = ui.new_child(UiBuilder::new().id_salt("rows").max_rect(all));
            let mut entry = 0;
            for (index, line) in lines.iter().enumerate() {
                let place = at(line).round_ui();
                if !ui.is_rect_visible(place) {
                    continue;
                }
                // (A kind's name goes with the first of its things: never the last line in sight.)
                if let (LineOf::Title(_), Some(first)) = (&line.what, lines.get(index + 1)) {
                    ta_ui::scroll::keep_together(ui, place.union(at(first)));
                }
                entry += 1;
                panel::list_entry(&mut rows, entry, |ui| match line.what {
                    LineOf::Title(title) => paint_title(ui, place, title),
                    LineOf::Hit(at) => {
                        let Some(hit) = hit(found, at) else { return };
                        let on = at == self.finder.chosen;
                        let response = self.finder_row(ui, place, plan, hit, on, verbs.first().filter(|_| on));
                        if response.clicked() {
                            if on || response.double_clicked() {
                                act = (!verbs.is_empty()).then_some(0);
                            } else {
                                sound::play(ui.ctx(), UiSound::Tab);
                                self.choose(ui.ctx(), at);
                            }
                        }
                    }
                });
            }
        });
        // (Of a double click, the first chose it: its verbs are not these yet.)
        act.filter(|_| self.finder.verbs_at.is_some()).inspect(|_| sound::play(&ctx, UiSound::Button))
    }

    /// A thing on its row: its picture, its name with the letters that answered lit, and a line on it; on the one
    /// chosen, what Enter does.
    fn finder_row(&mut self, ui: &mut Ui, rect: Rect, plan: &Plan, hit: &Hit, on: bool, verb: Option<&Verb>) -> Response {
        let said = self.told(hit);
        let id = Id::new("launcher_finder_row").with(rect.min.y.to_bits());
        let response = ui.interact(rect, id, Sense::CLICK).on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, on, format!("{}, {}", said.name, said.detail)));
        let painter = ui.painter().clone();
        if !on && response.hovered() {
            panel::row_state(&painter, rect, false, true);
        }
        let frame = Rect::from_min_size(pos2(rect.min.x + IN, rect.center().y - plan.picture.y / 2.0), plan.picture).round_ui();
        let still = self.land_of(&hit.what).and_then(|field| self.stills.picture(&field.map).map(|(picture, _)| picture.clone()));
        let shown = still.map_or_else(|| self.shown_of(ui, &hit.what), Shown::Picture);
        self.paint_shown(ui, frame, &shown, if on { CREAM_BRIGHT } else { STEEL });
        painter.rect_stroke(frame.expand(0.5), CornerRadius::ZERO, Stroke::new(1.0, if on { LIVE_DIM } else { Color32::from_black_alpha(170) }), StrokeKind::Middle);
        // What Enter does, where that is not its name already, and the key's sign.
        let x = frame.max.x + space::M;
        let mut right = rect.max.x - space::M;
        if let Some(verb) = verb {
            let ink = if verb.why_not.is_some() { STEEL_DIM } else { CREAM_BRIGHT };
            paint_return(&painter, pos2(right - 7.0, rect.center().y), 1.0, ink);
            right -= 14.0 + space::S;
            let label = widgets::galley(ui, RichText::new(&verb.label).font(strong(11.5)));
            if verb.label != ta_ui::i18n::upper(&said.name) && label.size().x < (right - x) * 0.5 {
                right -= label.size().x;
                painter.galley_with_override_text_color(pos2(right, rect.center().y - label.size().y / 2.0), label, ink);
                right -= space::M;
            }
        }
        let width = (right - x).max(20.0);
        let ink = if !said.there { STEEL } else if on { TEXT_BRIGHT } else { TEXT };
        let name = painter.layout_job(name_job(&said.name, &hit.by.marks(&said.name), ink, width));
        let detail = widgets::fitted_galley(ui, |size| RichText::new(&said.detail).font(body(size)).color(if on { TEXT } else { STEEL }), 11.5, width - if said.lamp.is_some() { 12.0 } else { 0.0 }, 0.9);
        let top = rect.center().y - (name.size().y + detail.size().y + 1.0) / 2.0;
        let under = top + name.size().y + 1.0;
        painter.galley(pos2(x, top), name, ink);
        if let Some((colour, lit)) = said.lamp {
            steel::lamp(&painter, pos2(x + 3.5, under + detail.size().y / 2.0), 10.0, Lamp::told(colour), if lit { 1.0 } else { 0.0 });
        }
        painter.galley(pos2(x + if said.lamp.is_some() { 12.0 } else { 0.0 }, under), detail, STEEL);
        response
    }

    /// What stands for a thing, filling `frame`: a mark of `ink` where it has no picture.
    fn paint_shown(&self, ui: &Ui, frame: Rect, shown: &Shown, ink: Color32) {
        let painter = ui.painter();
        painter.rect_filled(frame, 0.0, BG_DEEP);
        match shown {
            Shown::Picture(picture) => {
                painter.image(picture.id(), frame, crate::library::fill_uv(picture.aspect_ratio(), frame.aspect_ratio()), Color32::WHITE);
            }
            Shown::Banner(item) => {
                self.mod_picture(ui, frame, item, &Seen::small(frame, 0));
            }
            Shown::Colours(colours) => crate::library::colour_chips(ui, frame, colours),
            Shown::Mark(icon) => {
                painter.add(metal::vgrad(frame, PANEL_HI, PANEL));
                widgets::paint_nav_icon(painter, *icon, frame, ink);
            }
            Shown::Way(mode) => {
                painter.add(metal::vgrad(frame, PANEL_HI, PANEL));
                deck::paint_mode_glyph(painter, *mode, frame.center(), 0.62, ink);
            }
            Shown::Coming => {}
        }
    }

    /// The one chosen, large: its picture fills the head of its bay, falling into the dark its words stand on, and at the
    /// foot is what can be done with it. Which of that was pressed.
    fn finder_chosen(&mut self, ui: &mut Ui, inside: Rect, hit: &Hit, said: &Said, verbs: &[Verb]) -> Option<usize> {
        let ctx = ui.ctx().clone();
        let age = if motion::reduced(&ctx) { f64::MAX } else { ctx.input(|i| i.time) - self.finder.since };
        let light = motion::smooth(motion::progress(age, 0.0, COME));
        if light < 1.0 {
            ctx.request_repaint();
        }
        ui.painter().rect_filled(inside, 0.0, PANEL);
        const MARGIN: f32 = 16.0;
        let words = inside.shrink2(vec2(MARGIN, MARGIN));
        let foot = verbs_height(ui, words.width(), verbs);
        let painter = ui.painter().clone();

        // Its words: over the picture's foot what it is and its name; under it its figures, why the first thing
        // cannot be done now, and what there is to tell of it, as much as leaves the picture half its width.
        let kind = (said.kind != said.title && !said.kind.is_empty())
            .then(|| widgets::fitted_galley(ui, |size| RichText::new(&said.kind).font(strong(size)), 11.5, words.width(), 0.7));
        let title = title_galley(ui, &said.title, words.width());
        let mut room = words.height() + MARGIN - foot - 8.0 - inside.width() * 0.5;
        let mut told = Vec::new();
        let why = verbs.first().and_then(|verb| verb.why_not.as_deref()).unwrap_or_default();
        let indent = if said.lamp.is_some() { 14.0 } else { 0.0 };
        for (text, size, ink, left, most) in [(said.facts.as_str(), 12.5, CREAM, indent, 2), (why, 13.0, WARN, 0.0, 2), (said.text.as_str(), 13.0, TEXT, 0.0, 5)] {
            let rows = ((room / 17.0).max(0.0) as usize).min(most);
            if text.is_empty() || rows == 0 {
                continue;
            }
            let width = words.width() - left;
            let mut job = LayoutJob::simple(text.to_string(), body(size), ink, width);
            job.wrap = TextWrapping { max_width: width, max_rows: rows, break_anywhere: false, overflow_character: Some('…') };
            let galley = painter.layout_job(job);
            room -= galley.size().y + 6.0;
            told.push((galley, left, ink));
        }
        let under: f32 = told.iter().map(|(galley, ..)| galley.size().y + 6.0).sum();

        // The picture has the rest of the height.
        let tall = (words.max.y - foot - 8.0 - under - 2.0 - inside.min.y).clamp(48.0, inside.width() * 0.92).round();
        let picture = Rect::from_min_size(inside.min, vec2(inside.width(), tall));
        self.paint_large(ui, picture, hit, light);
        fade_out(&painter, Rect::from_min_max(pos2(picture.min.x, picture.max.y - (tall * 0.6).min(150.0)), picture.max), PANEL);
        // (They come up with it.)
        let show = |pos: Pos2, galley: std::sync::Arc<egui::Galley>, ink: Color32| {
            painter.galley_with_override_text_color(pos + vec2(0.0, 6.0 * (1.0 - light)), galley, ink.gamma_multiply(0.25 + 0.75 * light));
        };
        let at = pos2(words.min.x, picture.max.y - title.size().y + 2.0);
        if let Some(kind) = kind {
            show(pos2(at.x, at.y - kind.size().y), kind, CREAM);
        }
        show(at + vec2(1.0, 1.5), title.clone(), Color32::from_black_alpha(200));
        show(at, title.clone(), TEXT_BRIGHT);
        let mut y = at.y + title.size().y + 2.0;
        for (galley, left, ink) in told {
            if let Some((colour, lit)) = said.lamp.filter(|_| left > 0.0) {
                steel::lamp(&painter, pos2(at.x + 4.5, y + 8.0), 12.0, Lamp::told(colour), if lit { 1.0 } else { 0.0 });
            }
            let height = galley.size().y;
            show(pos2(at.x + left, y), galley, ink);
            y += height + 6.0;
        }
        self.finder_verbs(ui, Rect::from_min_max(pos2(words.min.x, words.max.y - foot), words.max).round_ui(), verbs)
    }

    /// The picture of the one chosen: its land in relief once that is drawn, and from above until then; a poster; a
    /// mod's banner; its mark on a boss of steel over the world by night.
    fn paint_large(&mut self, ui: &mut Ui, rect: Rect, hit: &Hit, light: f32) {
        let ctx = ui.ctx().clone();
        let tint = |light: f32| Color32::from_gray((255.0 * light) as u8);
        let fill = |painter: &Painter, picture: &TextureHandle, tint: Color32| {
            painter.image(picture.id(), rect, deck::window(picture.size_vec2(), rect, 1.0, Vec2::ZERO), tint);
        };
        let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
        let land = self.land_of(&hit.what).and_then(|field| self.stills.picture(&field.map).map(|(picture, since)| (picture.clone(), posters::come(&ctx, since))));
        let come = land.as_ref().map_or(0.0, |(_, come)| *come);
        if come < 1.0 {
            match self.shown_of(ui, &hit.what) {
                Shown::Picture(picture) => fill(&painter, &picture, tint(0.3 + 0.55 * light)),
                Shown::Banner(item) => {
                    // (Kept a little lit, whether it is on or not: it is looked at.)
                    self.mod_picture(ui, rect, &item, &Seen { hot: 1.0, ..Seen::small(rect, 0) });
                    painter.rect_filled(rect, 0.0, Color32::from_black_alpha((170.0 * (1.0 - light)) as u8));
                }
                Shown::Colours(colours) => crate::library::colour_chips(ui, rect, &colours),
                Shown::Mark(icon) => {
                    // (Pages by the light of day, what is done and set by night.)
                    let world = if matches!(hit.what, What::Page(_)) { self.posters.world(&ctx) } else { self.posters.night(&ctx) };
                    if let Some((world, up)) = &world {
                        fill(&painter, world, tint(up * (0.35 + 0.5 * light)));
                    }
                    paint_boss(ui, rect, icon, light);
                }
                Shown::Way(mode) => deck::paint_mode_glyph(&painter, mode, rect.center(), 1.6, CREAM),
                Shown::Coming => {
                    let rail = Rect::from_center_size(rect.center(), vec2(rect.width() * 0.4, 6.0)).round_ui();
                    ta_ui::progress::paint(ui, rail, None, true);
                }
            }
        }
        if let Some((picture, come)) = land {
            fill(&painter, &picture, tint(0.35 + 0.65 * light).gamma_multiply(come));
        }
    }

    /// What can be done, in `rect`: the first lit, across it, with Enter's sign on it, the others under it.
    fn finder_verbs(&mut self, ui: &mut Ui, rect: Rect, verbs: &[Verb]) -> Option<usize> {
        let mut pressed = None;
        for (at, (place, verb)) in verb_places(ui, rect, verbs).into_iter().zip(verbs).enumerate() {
            pressed = pressed.or(self.finder_verb(ui, place, verb, at));
        }
        pressed
    }

    fn finder_verb(&mut self, ui: &mut Ui, place: Rect, verb: &Verb, at: usize) -> Option<usize> {
        // (Its own whatever comes before it: the keys stay on it.)
        let mut slot = ui.new_child(UiBuilder::new().id(Id::new(("launcher_finder_verb", at))).max_rect(place));
        let button = if at == 0 { ActionButton::primary(&verb.label) } else { ActionButton::secondary(&verb.label) };
        let response = slot.add_enabled(verb.why_not.is_none(), button.size(place.width(), place.height()));
        if at == 0 {
            self.finder.button = verb.why_not.is_none().then_some(response.id);
            // (Clear of the fitting at the button's end.)
            let ink = if verb.why_not.is_some() { STEEL_DIM } else { Slab::Main.text(0.0) };
            paint_return(slot.painter(), pos2(response.rect.max.x - metal::slab_inset(response.rect.size()) - 11.0, response.rect.center().y), 1.0, ink);
        }
        let key = match at {
            0 => Some(t("Enter").to_string()),
            1 => Some(crate::app::keys(ui.ctx(), Modifiers::COMMAND, t("Enter"))),
            _ => None,
        };
        let tip = [verb.tip.as_str(), key.as_deref().unwrap_or_default()].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ");
        let response = if tip.is_empty() { response } else { response.hover_tip(tip) };
        response.disabled_tip(verb.why_not.as_deref().unwrap_or_default()).clicked().then_some(at)
    }

    /// In a small window, what can be done with the one chosen, in a row under the list: as much of it as there is
    /// room for.
    fn finder_foot(&mut self, ui: &mut Ui, rect: Rect, verbs: &[Verb]) -> Option<usize> {
        let mut pressed = None;
        let mut x = rect.min.x;
        for (at, verb) in verbs.iter().enumerate() {
            // (Room for the sign of Enter at the end of the first, and as much before its words,
            // which stand in the middle.)
            let sign = if at == 0 { 44.0 } else { 0.0 };
            let width = ActionButton::secondary(&verb.label).height(OTHER_VERB).width_in(ui) + sign;
            if x + width > rect.max.x + 0.5 && at > 0 {
                break;
            }
            let place = Rect::from_min_size(pos2(x, rect.min.y), vec2(width.min(rect.width()), OTHER_VERB)).round_ui();
            pressed = pressed.or(self.finder_verb(ui, place, verb, at));
            x += width + space::S;
        }
        pressed
    }

    /// Nothing answers (or the maps are being read still): said over the world by night.
    fn nothing_found(&mut self, ui: &mut Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let painter = ui.painter().clone();
        painter.rect_filled(rect, 0.0, BG_DEEP);
        if let Some((world, come)) = self.posters.night(&ctx) {
            let uv = deck::window(world.size_vec2(), rect, 0.94, Vec2::ZERO);
            painter.image(world.id(), rect, uv, Color32::from_gray((190.0 * come) as u8));
        }
        let words = if self.maps.busy() && self.maps.catalogue.entries.is_empty() { t("Looking for installed maps…").to_string() } else { tf("Nothing matches “{search}”.", &[("search", &self.finder.text.trim())]) };
        let mut job = LayoutJob::simple(words.clone(), strong(18.0), CREAM, rect.width() - 48.0);
        job.halign = Align::Center;
        job.wrap.max_rows = 3;
        let galley = painter.layout_job(job);
        let at = pos2(rect.center().x, rect.center().y - galley.size().y / 2.0);
        painter.galley_with_override_text_color(at + vec2(1.0, 1.5), galley.clone(), Color32::from_black_alpha(220));
        painter.galley(at, galley, CREAM);
        ctx.accesskit_node_builder(Id::new("launcher_finder_chosen"), |node| {
            node.set_role(egui::accesskit::Role::Status);
            node.set_label(words);
            node.set_live(egui::accesskit::Live::Polite);
        });
    }

    // ---- Its door ------------------------------------------------------------------------------

    /// How wide the header's plate for the box is where there is `room` for it: a line to type in, as it seems,
    /// or the glass alone.
    pub(crate) fn finder_plate_width(room: f32, height: f32) -> f32 {
        if room >= 190.0 { room.min(236.0) } else { height }
    }

    /// The box's door in the header: a button with a glass on it, which opens it, and the key that does.
    pub(crate) fn finder_plate(&mut self, ui: &mut Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let response = ui.interact(rect, ui.id().with("finder_plate"), Sense::click());
        let hot = ctx.animate_bool_with_time(response.id.with("hot"), response.hovered() || response.has_focus(), 0.12);
        let down = response.is_pointer_button_down_on();
        let painter = ui.painter().clone();
        painter.add(metal::slab(&ctx, rect, Slab::Plain, hot, down));
        let key = crate::app::keys(&ctx, Modifiers::COMMAND, "K");
        let wide = rect.width() > rect.height() * 2.0;
        let ink = |rest: Color32, lit: Color32| if down { ON_LIVE } else { rest.lerp_to_gamma(lit, hot) };
        let inset = metal::slab_inset(rect.size());
        let glass = if wide { pos2(rect.min.x + inset + 9.0, rect.center().y) } else { rect.center() };
        widgets::paint_glyph(&painter, widgets::Glyph::Search, glass, 1.15, ink(STEEL, CREAM_BRIGHT));
        if wide {
            let word = widgets::galley(ui, RichText::new(t("Search")).font(body(14.0)));
            let x = glass.x + 15.0;
            painter.galley_with_override_text_color(pos2(x, rect.center().y - word.size().y / 2.0).round_ui(), word.clone(), ink(STEEL, TEXT_BRIGHT));
            // (The key at its end, where the word leaves the room.)
            let key = widgets::galley(ui, RichText::new(ta_ui::i18n::upper(&key)).font(strong(12.0)));
            let at = pos2(rect.max.x - inset - 4.0 - key.size().x, rect.center().y - key.size().y / 2.0).round_ui();
            if x + word.size().x + space::M < at.x { painter.galley_with_override_text_color(at, key, ink(STEEL_DIM, STEEL)); }
        }
        widgets::focus_ring(ui, &response, rect.shrink(2.0));
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, t("Search")));
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand).hover_tip(format!("{} · {key}", t("Find anything: a map, a mod, a setting, what to do")));
        if response.clicked() {
            self.open_finder(&ctx);
        }
    }
}

/// A kind's name over its things, a line drawn out from it.
fn paint_title(ui: &Ui, rect: Rect, title: &str) {
    let painter = ui.painter();
    let galley = widgets::galley(ui, RichText::new(ta_ui::i18n::upper(t(title))).font(strong(11.0)));
    let at = pos2(rect.min.x + IN, rect.max.y - galley.size().y - 3.0);
    let end = at.x + galley.size().x + 10.0;
    painter.add(metal::seam(egui::Rangef::new(end, (rect.max.x - 8.0).max(end)), (at.y + galley.size().y / 2.0).round_ui()));
    painter.galley_with_override_text_color(at, galley, CREAM_DIM.lerp_to_gamma(CREAM, 0.45));
}

/// `name` on one line `width` wide, the bytes `marks` of it lit.
fn name_job(name: &str, marks: &[std::ops::Range<usize>], ink: Color32, width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let format = |ink: Color32| TextFormat::simple(strong(14.5), ink);
    let mut from = 0;
    for mark in marks {
        job.append(&name[from..mark.start], 0.0, format(ink));
        job.append(&name[mark.clone()], 0.0, format(LIVE_BRIGHT));
        from = mark.end;
    }
    job.append(&name[from..], 0.0, format(ink));
    job.wrap = TextWrapping::truncate_at_width(width);
    job
}

/// A name in large letters `width` wide: on one line, or, where that would make them small, on two.
fn title_galley(ui: &Ui, title: &str, width: f32) -> std::sync::Arc<egui::Galley> {
    let one = widgets::fitted_galley(ui, |size| RichText::new(title).font(strong(size)), 26.0, width, 0.75);
    if one.size().x <= width {
        return one;
    }
    let mut job = LayoutJob::simple(title.to_string(), strong(20.0), TEXT_BRIGHT, width);
    job.wrap = TextWrapping { max_width: width, max_rows: 2, break_anywhere: false, overflow_character: Some('…') };
    ui.painter().layout_job(job)
}

/// How tall the buttons of `verbs` stand in `width`; and where each does, in `rect`.
fn verbs_height(ui: &Ui, width: f32, verbs: &[Verb]) -> f32 {
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(width, 0.0));
    verb_places(ui, rect, verbs).last().map_or(0.0, |place| place.max.y)
}

/// The first across `rect`; two more under it, side by side where their words leave them, else one under the
/// other.
fn verb_places(ui: &Ui, rect: Rect, verbs: &[Verb]) -> Vec<Rect> {
    let first = Rect::from_min_size(rect.min, vec2(rect.width(), FIRST_VERB));
    let others = verbs.get(1..verbs.len().min(3)).unwrap_or_default();
    let mut places: Vec<Rect> = verbs.first().map(|_| first).into_iter().collect();
    let half = ((rect.width() - space::S) / 2.0).floor();
    let abreast = others.len() == 2 && others.iter().all(|verb| ActionButton::secondary(&verb.label).height(OTHER_VERB).width_in(ui) <= half);
    for k in 0..others.len() {
        places.push(if abreast {
            Rect::from_min_size(pos2(rect.min.x + k as f32 * (rect.width() - half), first.max.y + space::S), vec2(half, OTHER_VERB))
        } else {
            Rect::from_min_size(pos2(rect.min.x, first.max.y + space::S + k as f32 * (OTHER_VERB + 6.0)), vec2(rect.width(), OTHER_VERB))
        });
    }
    places
}

/// The sign of Enter, about `c`: down and back to the left.
fn paint_return(painter: &Painter, c: Pos2, scale: f32, ink: Color32) {
    let p = |x: f32, y: f32| c + vec2(x, y) * scale;
    let stroke = Stroke::new(1.7 * scale, ink);
    painter.add(Shape::line(vec![p(5.5, -4.5), p(5.5, 1.5), p(-3.5, 1.5)], stroke));
    painter.add(Shape::convex_polygon(vec![p(-7.0, 1.5), p(-2.5, -2.3), p(-2.5, 5.3)], ink, Stroke::NONE));
}

/// A page's icon, large, on a boss of steel in the middle of `rect`, a glow behind it.
fn paint_boss(ui: &mut Ui, rect: Rect, icon: NavIcon, light: f32) {
    let ctx = ui.ctx().clone();
    // (A little up from the middle: the words take the foot.)
    let centre = pos2(rect.center().x, rect.min.y + rect.height() * 0.42);
    let boss = Rect::from_center_size(centre, Vec2::splat((rect.height() * 0.34).clamp(44.0, 84.0))).round_ui();
    widgets::soft_glow(ui.painter(), boss.center(), boss.width() * 0.35, boss.width() * 1.1, LIVE.gamma_multiply(0.20 * light));
    ui.painter().add(metal::slab(&ctx, boss, Slab::Plain, 0.0, false));
    let scale = boss.width() / 34.0;
    let c = boss.center().to_vec2();
    let near = egui::emath::TSTransform::from_translation(c) * egui::emath::TSTransform::from_scaling(scale) * egui::emath::TSTransform::from_translation(-c);
    ui.with_visual_transform(near, |ui| widgets::paint_nav_icon(ui.painter(), icon, boss, CREAM_BRIGHT.gamma_multiply(0.4 + 0.6 * light)));
}

/// The foot of a picture going over into `dark`, whole at the foot of `rect`.
fn fade_out(painter: &Painter, rect: Rect, dark: Color32) {
    const STEPS: u32 = 10;
    let mut mesh = Mesh::default();
    for k in 0..=STEPS {
        let x = k as f32 / STEPS as f32;
        let (y, colour) = (rect.min.y + rect.height() * x, dark.gamma_multiply(motion::smooth(x)));
        mesh.colored_vertex(pos2(rect.min.x, y), colour);
        mesh.colored_vertex(pos2(rect.max.x, y), colour);
        if k > 0 {
            let a = 2 * (k - 1);
            mesh.add_triangle(a, a + 1, a + 2);
            mesh.add_triangle(a + 1, a + 3, a + 2);
        }
    }
    painter.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::driven::{Driven, in_every_language};
    use crate::app::{Action, PAGES};
    use crate::launch::GameState;
    use egui::accesskit::{Action::Focus, ActionRequest, Role, TreeId};

    /// A launcher with a stand-in for the game, the maps that come with TA Reborn, two commanders and two
    /// mods, the first of them on.
    fn launcher(name: &str) -> Driven {
        let (mut launcher, _, _) = Driven::new(name, &["Commander", "Kestrel"], vec2(1120.0, 720.0));
        for (id, title) in [("naval-additions", "Naval Additions"), ("dune-war", "Dune War")] {
            let folder = launcher.root.join("mods").join(id);
            std::fs::create_dir_all(folder.join("units")).unwrap();
            std::fs::write(folder.join("units").join(format!("{id}.fbi")), "").unwrap();
            std::fs::write(folder.join("mod.toml"), format!("id = \"{id}\"\nname = \"{title}\"\nversion = \"1.2\"\n")).unwrap();
        }
        launcher.app.config.mods.enabled = vec!["naval-additions".into()];
        launcher.with_a_game();
        launcher.app.refresh_mods();
        launcher.app.has_fought();
        launcher.settle();
        launcher
    }

    fn chord(launcher: &mut Driven, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            launcher.frame(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]);
        }
        launcher.settle();
    }

    /// The box open with `text` typed in it, and the maps read.
    fn find(launcher: &mut Driven, text: &str) {
        if !launcher.app.finder.open {
            chord(launcher, Key::K, Modifiers::COMMAND);
        }
        chord(launcher, Key::A, Modifiers::COMMAND);
        launcher.frame(vec![if text.is_empty() { Event::Key { key: Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE } } else { Event::Text(text.into()) }]);
        launcher.until(|launcher| launcher.app.maps.loaded_for.is_some() && !launcher.app.maps.busy());
        launcher.settle();
        assert_eq!(launcher.app.finder.text, text);
    }

    /// The one chosen, and what can be done with it, the first first.
    fn chosen(launcher: &Driven) -> Option<(What, Vec<String>)> {
        let hit = hit(&launcher.app.finder.found, launcher.app.finder.chosen)?;
        Some((hit.what.clone(), launcher.app.verbs(hit).into_iter().map(|verb| verb.label).collect()))
    }

    fn map(launcher: &Driven, title: &str) -> What {
        let at = launcher.app.maps.catalogue.entries.iter().position(|entry| entry.title == title).unwrap_or_else(|| panic!("{title} is there"));
        What::Map { key: launcher.app.maps.catalogue.entries[at].key.clone(), at }
    }

    /// What is typed comes to what the player means by it: a name to the thing of that name with what it is
    /// most wanted for, a verb with a name to that verb, whichever way round they are; and a slip of the
    /// fingers to what is nearest.
    #[test]
    fn a_verb_typed_with_a_name_is_the_first() {
        let mut launcher = launcher("finder_verbs");
        find(&mut launcher, "sapphire");
        let sapphire = map(&launcher, "Sapphire Reach");
        let naval = What::Mod("naval-additions".into());
        let dune = What::Mod("dune-war".into());
        let desert = What::Skin("builtin:desert".into());
        for (text, what, first) in [
            ("sapphire", &sapphire, "QUICK BATTLE"),
            ("reach sapp", &sapphire, "QUICK BATTLE"),
            ("quick battle on sapphire reach", &sapphire, "QUICK BATTLE"),
            ("play sapphire", &sapphire, "QUICK BATTLE"),
            ("skirmish on sapphire", &sapphire, "SET UP SKIRMISH"),
            ("sapphire details", &sapphire, "VIEW DETAILS"),
            ("favourite sapphire", &sapphire, "ADD TO FAVOURITES"),
            ("saphire", &sapphire, "QUICK BATTLE"),
            ("naval", &naval, "VIEW DETAILS"),
            ("turn off naval", &naval, "TURN OFF"),
            ("naval off", &naval, "TURN OFF"),
            ("disable naval additions", &naval, "TURN OFF"),
            // (It is on: its page, and never what turns it off.)
            ("turn on naval", &naval, "VIEW DETAILS"),
            ("turn on dune war", &dune, "TURN ON"),
            ("enable dune", &dune, "TURN ON"),
            ("desert", &desert, "USE FOR YOUR UNITS"),
            ("wear desert", &desert, "USE FOR YOUR UNITS"),
            ("desert for enemies", &desert, "USE FOR ENEMIES"),
            ("customise desert", &desert, "CUSTOMIZE"),
            ("skirmish", &What::Mode(0), "PLAY"),
            ("multiplayer", &What::Mode(4), "PLAY"),
            ("mods off", &What::Do(Command::ModsOff), "TURN OFF"),
            ("turn off all mods", &What::Do(Command::ModsOff), "TURN OFF"),
            ("credits", &What::Do(Command::Credits), "WATCH"),
            ("update", &What::Do(Command::CheckForUpdates), "CHECK NOW"),
            ("surprise me", &What::Do(Command::Surprise), "QUICK BATTLE"),
            ("master volume", &What::Setting(ta_ui::settings::Category::Sound, "MASTER VOLUME".into()), "OPEN"),
            ("benchmark", &What::Page(Page::Benchmark), "OPEN"),
            ("maps", &What::Page(Page::Maps), "OPEN"),
        ] {
            find(&mut launcher, text);
            let (found, verbs) = chosen(&launcher).unwrap_or_else(|| panic!("“{text}” finds nothing"));
            assert!(found.is(what), "“{text}” finds {found:?} first");
            assert_eq!(verbs[0], first, "“{text}”");
        }
        let kestrel = launcher.app.other_commanders().next().unwrap().id.clone();
        for text in ["kestrel", "switch to kestrel"] {
            find(&mut launcher, text);
            assert_eq!(chosen(&launcher), Some((What::Commander(kestrel.clone()), vec!["SWITCH TO".into()])), "“{text}”");
        }
        find(&mut launcher, "zzzz");
        assert_eq!(chosen(&launcher), None);
        assert!(launcher.says("Nothing matches “zzzz”."));
        // (Nothing typed: the ways into the game, the pages, and more.)
        find(&mut launcher, "");
        assert!((0..MODES.len()).all(|place| launcher.app.finder.found[0].hits.iter().any(|hit| hit.what == What::Mode(place))));
        launcher.done();
    }

    /// Nobody needs the mouse: Ctrl+K anywhere, a few letters, Enter. The arrows go through what is found, round
    /// its ends, whatever has the focus; Tab goes to the buttons, and what is typed then is typed on.
    #[test]
    fn the_keys_do_it_all() {
        let mut launcher = launcher("finder_keys");
        for page in PAGES {
            launcher.app.open_page(page);
            launcher.settle();
            chord(&mut launcher, Key::K, Modifiers::COMMAND);
            assert!(launcher.app.finder.open, "over {page:?}");
            assert_eq!(launcher.focused().as_deref(), Some("A map, a mod, a setting, or what to do"), "over {page:?}: the keys are in it");
            launcher.tap(Key::Escape);
            assert!(!launcher.app.finder.open && launcher.app.page == page);
        }
        launcher.app.open_page(Page::Play);
        find(&mut launcher, "sapphire");
        find(&mut launcher, "reach");
        let all = count(&launcher.app.finder.found);
        assert!(all > 1);
        launcher.tap(Key::ArrowUp);
        assert_eq!(launcher.app.finder.chosen, all - 1, "round to the last");
        launcher.tap(Key::ArrowDown);
        launcher.tap(Key::ArrowDown);
        assert_eq!(launcher.app.finder.chosen, 1);
        launcher.tap(Key::PageUp);
        assert_eq!(launcher.app.finder.chosen, 0);
        // On the buttons: up and down go through the list still, and letters are the field's.
        find(&mut launcher, "sapphire reach");
        launcher.tap(Key::Tab);
        assert_eq!(launcher.focused().as_deref(), Some("QUICK BATTLE"));
        launcher.tap(Key::Tab);
        launcher.tap(Key::Tab);
        assert_eq!(launcher.focused().as_deref(), Some("SET UP SKIRMISH"));
        launcher.frame(vec![Event::Text("x".into())]);
        launcher.settle();
        assert_eq!((launcher.app.finder.text.as_str(), launcher.focused().as_deref()), ("sapphire reachx", Some("A map, a mod, a setting, or what to do")));
        // Enter does the first, Ctrl+Enter the second; neither stands in the way of the other.
        find(&mut launcher, "sapphire reach");
        let key = launcher.app.maps.catalogue.entries.iter().find(|entry| entry.title == "Sapphire Reach").unwrap().key.clone();
        chord(&mut launcher, Key::Enter, Modifiers::COMMAND);
        assert_eq!((launcher.app.finder.open, launcher.app.page, &launcher.app.maps.selected), (false, Page::Maps, &key), "it is chosen on its page");
        find(&mut launcher, "master volume");
        launcher.tap(Key::Enter);
        assert_eq!((launcher.app.finder.open, launcher.app.page, launcher.app.settings_view.search_text()), (false, Page::Settings, "MASTER VOLUME"));
        assert!(launcher.named("MASTER VOLUME").is_some());
        // The same key closes it.
        chord(&mut launcher, Key::K, Modifiers::COMMAND);
        chord(&mut launcher, Key::K, Modifiers::COMMAND);
        assert!(!launcher.app.finder.open);
        launcher.done();
    }

    /// What has the keys in it keeps them as every setting is listed anew (in another language, or once a battle is
    /// over): none of that is laid out in it.
    #[test]
    fn the_keys_stay_where_they_are_as_it_looks_again() {
        crate::app::driven::on_its_own("pages::finder::tests::the_keys_stay_where_they_are_as_it_looks_again", || {
            let mut launcher = launcher("finder_stays");
            find(&mut launcher, "sapphire reach");
            launcher.focus_on("VIEW DETAILS");
            let its = launcher.named("VIEW DETAILS").unwrap().id;
            let files = [std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lang")];
            for code in ["de", ""] {
                let listed = launcher.app.finder.listed;
                ta_ui::i18n::set_language(code, &files).unwrap();
                for _ in 0..6 {
                    launcher.frame(Vec::new());
                    let on = launcher.spoken.iter().find(|control| control.focused).map(|control| (control.id, control.name.clone()));
                    assert_eq!(on.as_ref().map(|(id, _)| *id), Some(its), "in “{code}”: {on:?}");
                }
                assert_ne!(launcher.app.finder.listed, listed, "every setting is listed in it");
            }
            assert_eq!(launcher.focused().as_deref(), Some("VIEW DETAILS"));
            launcher.done();
        });
    }

    /// It is opened by its plate in the header as well, and the Enter that opened it is not for what is in it: nothing
    /// starts. What had the keys has them again once it is closed.
    #[test]
    fn enter_on_its_plate_opens_it_and_no_more() {
        let mut launcher = launcher("finder_plate");
        launcher.focus_on("Search");
        launcher.press(Key::Enter);
        assert!(launcher.app.finder.open && matches!(launcher.app.game, GameState::Idle));
        launcher.frame(vec![Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: true, modifiers: Modifiers::NONE }]);
        launcher.settle();
        assert!(launcher.app.finder.open && matches!(launcher.app.game, GameState::Idle), "held down it does nothing more");
        launcher.tap(Key::Escape);
        assert_eq!((launcher.app.finder.open, launcher.focused().as_deref()), (false, Some("Search")));
        launcher.click("Search");
        assert!(launcher.app.finder.open);
        launcher.click("CLOSE");
        assert!(!launcher.app.finder.open);
        launcher.done();
    }

    /// What is switched in it is seen to change in it, and goes on answering to the words it was found by, though the
    /// maps are read again for it. The next Enter undoes nothing: it opens the mod's page.
    #[test]
    fn what_is_switched_in_it_stays_in_it() {
        let mut launcher = launcher("finder_switch");
        find(&mut launcher, "turn off naval");
        launcher.tap(Key::Enter);
        assert!(launcher.app.finder.open && launcher.app.config.mods.enabled.is_empty());
        launcher.until(|launcher| !launcher.app.maps.busy() && !launcher.app.installer.busy());
        launcher.wait(1.0);
        launcher.settle();
        assert_eq!(chosen(&launcher).map(|(what, verbs)| (what, verbs[0].clone())), Some((What::Mod("naval-additions".into()), "VIEW DETAILS".into())));
        assert!(launcher.says("MOD · OFF"), "{:?}", launcher.words.iter().map(|word| &word.text).collect::<Vec<_>>());
        launcher.tap(Key::Enter);
        assert_eq!((launcher.app.finder.open, launcher.app.page), (false, Page::Mods));
        assert!(launcher.app.config.mods.enabled.is_empty());
        // Every mod at once, and back.
        launcher.app.config.mods.enabled = vec!["naval-additions".into(), "dune-war".into()];
        launcher.settle();
        find(&mut launcher, "mods off");
        launcher.tap(Key::Enter);
        assert!(launcher.app.config.mods.enabled.is_empty());
        assert_eq!(launcher.app.last_notice_words(), Some(("Every mod is off".into(), Some("UNDO"))));
        launcher.app.apply(Action::UseModOrder(vec!["naval-additions".into(), "dune-war".into()]), &eframe::Frame::_new_kittest());
        assert_eq!(launcher.app.config.mods.enabled, ["naval-additions", "dune-war"]);
        launcher.done();
    }

    /// The maps are read for it on any page, and their archives let go of once it is closed: a mod's update
    /// moves its folder. What was read stays known: opened again, it has them at once.
    #[test]
    fn the_maps_are_let_go_of_once_it_is_closed() {
        let mut launcher = launcher("finder_maps");
        assert!(launcher.app.maps.catalogue.entries.is_empty(), "nothing is read for the Play page");
        find(&mut launcher, "sapphire");
        assert!(!launcher.app.maps.released());
        launcher.tap(Key::Escape);
        launcher.until(|launcher| launcher.app.maps.released());
        chord(&mut launcher, Key::K, Modifiers::COMMAND);
        launcher.frame(vec![Event::Text("sapphire".into())]);
        launcher.frame(Vec::new());
        assert!(chosen(&launcher).is_some_and(|(what, _)| what.is(&map(&launcher, "Sapphire Reach"))));
        launcher.done();
    }

    /// Whole in every window and every language, down to half of the smallest at twice the size: nothing over
    /// anything else, nothing past its edges, and what Enter does always in sight.
    #[test]
    fn it_stands_whole_in_every_window() {
        in_every_language("pages::finder::tests::it_stands_whole_in_every_window", || {
            let mut launcher = launcher("finder_windows");
            launcher.app.day.map = Some("Sapphire Reach".into());
            for (pixels, scale) in [(vec2(940.0, 600.0), 1.0), (vec2(940.0, 600.0), 1.5), (vec2(940.0, 600.0), 2.0), (vec2(1120.0, 720.0), 1.0), (vec2(1600.0, 900.0), 1.0), (vec2(2560.0, 1440.0), 1.0)] {
                (launcher.pixels, launcher.app.config.gameplay.ui_scale) = (pixels, scale);
                for text in ["", "sapphire", "e", "naval", "dune", "desert", "volume", "zzzz", "a very long line of words that nothing answers to, longer than the box is wide, and on, and on"] {
                    find(&mut launcher, text);
                    launcher.wait(1.0);
                    launcher.settle();
                    let at = format!("“{text}” at {pixels:?} x{scale}");
                    let window = Rect::from_min_size(Pos2::ZERO, pixels / scale);
                    // (Its own words are those after its first, the key that closes it.)
                    let from = launcher.words.iter().rposition(|word| word.text == t("Esc")).unwrap_or_else(|| panic!("{at}: it is open"));
                    launcher.words.drain(..from);
                    let over = launcher.collisions();
                    assert!(over.is_empty(), "{at}: {over:?}");
                    for word in launcher.words.iter().filter(|word| word.ink.is_positive()) {
                        assert!(window.shrink(8.0).contains_rect(word.ink), "{at}: {word:?}");
                    }
                    let Some((_, verbs)) = chosen(&launcher) else { continue };
                    // (By the line the words are set in: a letter's ink may hang over that by a hair.)
                    let first = launcher.spoken.iter().filter(|control| control.name == verbs[0]).any(|control| {
                        window.contains_rect(control.rect) && launcher.words.iter().any(|word| word.text == verbs[0] && control.rect.contains_rect(word.rect) && word.view.contains_rect(word.rect))
                    });
                    assert!(first, "{at}: {} is in sight", verbs[0]);
                }
                launcher.tap(Key::Escape);
            }
            launcher.done();
        });
    }

    /// The header, where its plate stands in the middle, is come to by going up: left and right stay on the
    /// page and the rail, and in the header. (To egui all within 45 degrees of a way lies that way: from a
    /// page's first line the keys went up to the plate, past what stood beside them.)
    #[test]
    fn the_keys_go_up_to_the_header_not_across() {
        for pixels in [vec2(1120.0, 720.0), vec2(940.0, 600.0)] {
            let (mut launcher, _, _) = Driven::new("across_the_header", &["First"], pixels);
            launcher.with_a_game();
            launcher.app.has_fought();
            for page in PAGES {
                launcher.app.open_page(page);
                launcher.until(Driven::read);
                launcher.settle();
                let foot = launcher.named("Search").expect("the plate").rect.max.y + 8.0;
                let near: Vec<_> = launcher.spoken.iter().filter(|c| c.role != Role::Label && c.role != Role::Window && c.rect.min.y < foot + 230.0).cloned().collect();
                let head: Vec<_> = near.iter().filter(|c| c.rect.min.y < foot).map(|c| c.id).collect();
                assert!(head.len() > 3 && near.len() > head.len() + 3, "{page:?}: {near:?}");
                for control in near {
                    for key in [Key::ArrowRight, Key::ArrowLeft] {
                        let ask = |target| Event::AccessKitActionRequest(ActionRequest { action: Focus, target_tree: TreeId::ROOT, target_node: target, data: None });
                        launcher.frame(vec![ask(control.id)]);
                        // (The music's switch takes no keys where there is no music.)
                        if !launcher.spoken.iter().any(|c| c.focused && c.id == control.id) {
                            continue;
                        }
                        // (A slider has the arrows to itself from the frame after it has the keys.)
                        launcher.frame(Vec::new());
                        launcher.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
                        launcher.frame(Vec::new());
                        let now = launcher.spoken.iter().find(|c| c.focused).unwrap_or_else(|| panic!("{page:?} at {pixels}: {key:?} from {:?} at {} left nothing with the keys", control.name, control.rect));
                        assert!(now.role == Role::Window || head.contains(&now.id) == head.contains(&control.id), "{page:?} at {pixels}: {key:?} from {:?} at {} went across to {:?}", control.name, control.rect, now.name);
                    }
                }
            }
            launcher.done();
        }
    }

    /// Its plate in the header takes no more than the room that is left: nothing else there is under it, in any
    /// window or language, with a long name on the profile card.
    #[test]
    fn its_plate_leaves_the_header_its_room() {
        in_every_language("pages::finder::tests::its_plate_leaves_the_header_its_room", || {
            let mut launcher = launcher("finder_header");
            for name in ["Commander", "The Commander With The Long Name"] {
                launcher.app.config.gameplay.player_name = name.into();
                for (pixels, scale) in [(vec2(940.0, 600.0), 1.0), (vec2(940.0, 600.0), 1.5), (vec2(940.0, 600.0), 2.0), (vec2(960.0, 700.0), 1.0), (vec2(1120.0, 720.0), 1.0), (vec2(1600.0, 900.0), 1.0)] {
                    (launcher.pixels, launcher.app.config.gameplay.ui_scale) = (pixels, scale);
                    launcher.settle();
                    launcher.settle();
                    let plate = launcher.named(t("Search")).unwrap_or_else(|| panic!("at {pixels:?} x{scale}")).rect;
                    assert!(plate.width() >= 30.0 && plate.height() >= 28.0, "{plate:?}");
                    let header = Rect::from_min_max(Pos2::ZERO, pos2(pixels.x / scale, plate.max.y + 12.0));
                    assert!(header.contains_rect(plate));
                    for word in launcher.words.iter().filter(|word| header.contains_rect(word.ink) && word.ink.is_positive()) {
                        let own = plate.contains_rect(word.ink);
                        assert!(own || !plate.intersects(word.ink), "{word:?} and the plate {plate:?} at {pixels:?} x{scale}");
                    }
                    for control in launcher.spoken.iter().filter(|control| control.role == egui::accesskit::Role::Button && control.name != t("Search") && header.contains_rect(control.rect)) {
                        assert!(!plate.shrink(0.5).intersects(control.rect), "{control:?} and the plate {plate:?} at {pixels:?} x{scale}");
                    }
                }
            }
            launcher.done();
        });
    }

    /// The box is the size its window has room for.
    #[test]
    fn its_plan_fits_the_window() {
        for size in [vec2(470.0, 300.0), vec2(627.0, 400.0), vec2(940.0, 600.0), vec2(1120.0, 720.0), vec2(2560.0, 1440.0), vec2(3840.0, 2160.0)] {
            let plan = Plan::of(size);
            assert!(plan.size.x + FRAME.x <= size.x && plan.size.y + FRAME.y <= size.y, "{size:?}: {:?}", plan.size);
            // (The conduits round it run a little outside what it is given.)
            let path = Rect::from_min_size(Pos2::ZERO, plan.size).expand(16.0);
            let bays = plan.bays(path).map(panel::seen_of);
            let [field, list, beside] = bays;
            assert!(bays.iter().all(|bay| bay.is_positive() && path.contains_rect(*bay)), "{size:?}: {bays:?}");
            assert!(!field.intersects(list) && !field.intersects(beside) && !list.intersects(beside), "{size:?}: {bays:?}");
            assert!(list.height() >= 2.0 * plan.row && beside.size().min_elem() >= OTHER_VERB, "{size:?}: {bays:?}");
        }
    }
}
