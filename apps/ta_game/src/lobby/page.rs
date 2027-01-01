//! The lobby page: at the left the battlefield, everyone's start on it, its rules, and for the host
//! the battle's name and its address to share (`field.rs`); at the right the players, a plate each
//! (`seats.rs`), and under them the chat and the way into battle: READY, or the host's START BATTLE
//! and its countdown, always in the bottom right corner. The page takes the screen's height whatever
//! the seats, and the plates grow and shrink with the room there is. The host chooses the map in a
//! dialog (`maps.rs`).

use egui::{Align, Color32, Id, Layout, Rect, RichText, Sense, Ui, UiBuilder, pos2, vec2};
use ta_net::{MapStatus, Msg, SlotKind};
use ta_ui::i18n::{n, t, td, tf, upper};
use ta_ui::panel::{self, Exit, Panel};
use ta_ui::widgets::{self as w, ActionButton};

use super::{LobbyAction, NetLobby, Role, max_slots, move_start, set_seat_kind, set_spectator, take_seat};
use crate::hud::UnitPic;
use crate::page_fit::PageFit;
use crate::palette::team_color;
use crate::setup::Assets;
use crate::theme::*;

/// The gap between the page's two columns, and over the chat.
const GAP: f32 = 22.0;
const OVER: f32 = 10.0;
/// The least the chat is tall over the way into battle; with less room the two stand side by side.
const TALK: f32 = 112.0;
/// READY's and START BATTLE's height.
const START: f32 = 54.0;

/// What is said under a person's name of their copy of the battle's map, in its colour (none:
/// they have it).
pub(super) fn map_words(status: MapStatus) -> Option<(&'static str, Color32)> {
    match status {
        MapStatus::Ready => None,
        MapStatus::Checking => Some((n("CHECKING THE MAP…"), STEEL)),
        MapStatus::Missing => Some((n("MAP NOT INSTALLED"), RED)),
        MapStatus::Other => Some((n("OTHER MAP VERSION"), RED)),
    }
}

/// What is said under a person's name of their copy of the mod a seated computer player comes
/// with (`name`, the first they lack or have another version of), in its colour (none: they have
/// them all).
pub(super) fn computer_mod_words(status: MapStatus, name: &str) -> Option<(String, Color32)> {
    let name = upper(td(name));
    match status {
        MapStatus::Ready => None,
        MapStatus::Checking => Some((t("CHECKING THE COMPUTER PLAYERS…").to_string(), STEEL)),
        MapStatus::Missing => Some((tf("NO {name}", &[("name", &name)]), RED)),
        MapStatus::Other => Some((tf("OTHER VERSION OF {name}", &[("name", &name)]), RED)),
    }
}

/// The same, told in full (a pointer over it, a list of names).
pub(super) fn computer_mod_tip(person: &str, status: MapStatus, name: &str) -> String {
    let name = td(name);
    match status {
        MapStatus::Ready => tf("{person} has the mods the computer players come with", &[("person", &person)]),
        MapStatus::Checking => tf("{person} has not yet told the host which computer players they have", &[("person", &person)]),
        MapStatus::Missing => tf("{person} does not have {name}, the mod a computer player here comes with", &[("person", &person), ("name", &name)]),
        MapStatus::Other => tf("{person} has another version of {name}, the mod a computer player here comes with", &[("person", &person), ("name", &name)]),
    }
}

/// What is said under a computer player's name: its difficulty, with its bonus where it has
/// one, and its persona ("HARD · RUSH", "HARD +50% · RUSH").
pub(super) fn computer_words(difficulty: u8, persona: u8, bonus: ta_sim::AiBonus) -> String {
    let level = crate::setup::level_words(super::ai_difficulty(difficulty), bonus);
    let persona = t(crate::setup::persona_name(ta_ai::Persona::from_code(persona).unwrap_or_default()));
    format!("{} · {}", upper(&level), upper(persona))
}

/// A mod's computer player's seat (`SlotKind::ModAi`): `offered`'s, its options at their defaults,
/// with `bonus`.
pub(super) fn mod_seat(offered: &crate::mod_ai::Offered, bonus: ta_sim::AiBonus) -> SlotKind {
    let m = offered.seat();
    SlotKind::ModAi { mod_id: m.mod_id, id: m.id, name: m.name, options: m.options, bonus }
}

/// A computer's seat's bonus (none: a person's, an empty seat).
pub(super) fn seat_bonus(kind: &SlotKind) -> ta_sim::AiBonus {
    match kind {
        SlotKind::Ai { bonus, .. } | SlotKind::ModAi { bonus, .. } => *bonus,
        _ => Default::default(),
    }
}

/// A mod's computer player's seat as the setup has it.
pub(super) fn mod_computer(mod_id: &str, id: &str, name: &str, options: &[(String, String)], bonus: ta_sim::AiBonus) -> crate::setup::ModComputer {
    crate::setup::ModComputer { mod_id: mod_id.to_string(), id: id.to_string(), name: name.to_string(), options: options.to_vec(), bonus }
}

/// The same, told in full (a pointer over it, a list of names).
pub(super) fn map_tip(name: &str, status: MapStatus) -> String {
    match status {
        MapStatus::Ready => tf("{name} has this map", &[("name", &name)]),
        MapStatus::Checking => tf("{name} has not yet told the host which maps they have", &[("name", &name)]),
        MapStatus::Missing => tf("{name} does not have this map", &[("name", &name)]),
        MapStatus::Other => tf("{name} has another version of this map (other terrain or start positions)", &[("name", &name)]),
    }
}

/// The people in the lobby but the host (players, then spectators), by peer, with their names.
pub(super) fn guests(state: &ta_net::Lobby) -> Vec<(u8, String)> {
    state.slots.iter().filter_map(|s| match &s.kind {
        SlotKind::Human { peer, name } if *peer != 0 => Some((*peer, name.clone())),
        _ => None,
    }).chain(state.spectators.iter().filter(|(peer, _)| *peer != 0).cloned()).collect()
}

/// What the player asked for on the page, carried out once it is drawn.
pub(super) enum Request {
    /// Host: take this person out of the lobby.
    Remove(u8),
    /// Watch (true) or play; the host can send another person to watch.
    Watch(u8, bool),
    /// Take this open seat.
    Sit(usize),
    /// Start this seat (a guest's: their own) at that start of the map's.
    Start(usize, usize),
    /// Host: start the countdown, or call it off.
    Countdown(bool),
    /// Host: what sits at this seat nobody holds (open, closed, a computer).
    Kind(usize, SlotKind),
}

/// What the page's parts share for a frame: what whoever looks at it may do, and what they did.
pub(super) struct View<'a> {
    pub assets: &'a Assets,
    pub fit: PageFit,
    pub host: bool,
    /// The countdown is under way: nothing but it is the host's to change.
    pub counting: bool,
    /// How many seats the map has starts for.
    pub max: usize,
    pub sides: Vec<crate::setup::SideChoice>,
    /// The computer players the mods in play bring.
    pub offered: &'a [crate::mod_ai::Offered],
    /// Each seat's picture (none: nobody plays there, or it is not drawn yet).
    pub faces: Vec<Option<UnitPic>>,
    /// The seat pointed at last frame, on its plate or on the map (the other shows it too), and the
    /// one pointed at in this.
    pub hot: Option<usize>,
    pub hot_now: Option<usize>,
    /// The host changed the battle; we changed our own seat.
    pub changed: bool,
    pub mine: bool,
    pub requests: Vec<Request>,
}

fn hot_id() -> Id {
    Id::new("lobby_hot_seat")
}

/// The width of the battlefield's column on a page `wide` points across.
fn field_width(wide: f32) -> f32 {
    (wide * 0.34).clamp(296.0, 500.0).floor()
}

/// What stands between the lobby and its battle, as it is told at this computer.
struct Launch {
    /// The people who play, each with their colour and whether they are ready.
    people: Vec<(String, u8, bool)>,
    /// Why the battle cannot start, in its colour.
    why: Option<(String, Color32)>,
    /// Those holding it up whom the host can take out (without the map, or a mod), and what that
    /// does, in full.
    without: Vec<u8>,
    remove: &'static str,
    ok: bool,
}

impl NetLobby {
    pub fn draw(&mut self, ui: &mut Ui, assets: &Assets, portraits: &mut crate::encyclopaedia::Portraits) -> LobbyAction {
        if let Some(a) = self.pump(assets) {
            return a;
        }
        // Coming back to a battle: no lobby, the battle so far on its way (then straight in).
        if let Some(Role::Client(c)) = &self.role
            && self.state.slots.is_empty()
            && let Some(tick) = c.history_received()
        {
            return self.rejoining(ui, tick);
        }
        let ctx = ui.ctx().clone();
        self.own_portrait(&ctx);
        // The countdown heard, a tick a second.
        if self.state.countdown != self.spoken {
            if self.state.countdown.is_some() {
                ta_ui::sound::play(&ctx, ta_ui::sound::UiSound::Toggle);
            }
            self.spoken = self.state.countdown;
            self.spoken_at = ctx.input(|i| i.time);
        }
        let mut v = self.view(&ctx, assets, portraits);
        let (host, max, fit) = (v.host, v.max, v.fit);
        // (Our first lobby still to come from the host.)
        let waiting = self.state.slots.is_empty();
        let title = if self.state.title.trim().is_empty() { t("LOBBY").to_string() } else { upper(&self.state.title) };
        let players = self.state.slots.iter().take(max).filter(|s| s.kind.plays()).count();
        let host_name = super::person_name(&self.state, 0).unwrap_or_default();
        let subtitle = if waiting {
            t("CONNECTING…").to_string()
        } else {
            tf("HOSTED BY {host} · {map} · {n} OF {max} PLAYERS", &[("host", &upper(&host_name)), ("map", &upper(&self.map_title(assets))), ("n", &players), ("max", &max)])
        };
        let page = Panel::new(&title).subtitle(&subtitle).width(fit.width).exit(Exit::Leave);
        let response = panel::page(&ctx, "mp_lobby", page, |ui| {
            let top = ui.cursor().top();
            let foot = top + fit.body;
            ui.set_min_height(fit.body);
            if waiting {
                connecting(ui, Rect::from_min_size(ui.cursor().left_top(), vec2(fit.width, fit.body)));
            } else {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = GAP;
                    ui.vertical(|ui| {
                        ui.set_width(field_width(fit.width));
                        self.field(ui, &mut v, foot);
                    });
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        let least = fit.part(ui.ctx(), "launch column", 124.0);
                        self.people(ui, &mut v, foot - least - OVER);
                        self.foot(ui, &mut v, foot);
                    });
                });
            }
            ui.min_rect().bottom().max(foot) - top
        });
        fit.drawn(&ctx, response.rect.height(), response.inner);
        self.rules_shown(&ctx, &mut v);
        self.maps_shown(&ctx, &mut v);
        if v.hot != v.hot_now {
            ctx.data_mut(|d| d.insert_temp(hot_id(), v.hot_now));
            ctx.request_repaint();
        }
        let action = self.way_out(&ctx, host, response.exit);
        let View { changed, mine, requests, .. } = v;
        self.carry_out(&ctx, host, max, changed, mine, requests);
        action
    }

    /// What the page's parts are told this frame.
    fn view<'a>(&mut self, ctx: &egui::Context, assets: &'a Assets, portraits: &mut crate::encyclopaedia::Portraits) -> View<'a> {
        let host = self.is_host();
        // (A guest without the map cannot tell how many it has starts for: every seat, as far as they
        // know.)
        let known = host || assets.maps.iter().any(|m| m.name == self.state.map);
        View {
            assets,
            // (As tall as the screen leaves it, and as wide as its columns have a use for.)
            fit: PageFit::of(ctx, "lobby", (ctx.content_rect().width() - 84.0).clamp(900.0, 1470.0).floor(), (400.0, 820.0)),
            host,
            counting: self.state.countdown.is_some(),
            max: if known { max_slots(&self.state, assets) } else { self.state.slots.len().max(2) },
            sides: crate::setup::side_choices(&assets.data),
            offered: crate::mod_ai::on_offer(assets),
            faces: self.faces(ctx, assets, portraits),
            hot: ctx.data(|d| d.get_temp::<Option<usize>>(hot_id())).flatten(),
            hot_now: None,
            changed: false,
            mine: false,
            requests: Vec::new(),
        }
    }

    /// The way out taken (`exit`: LEAVE was clicked): the host leaving closes the lobby on everyone
    /// in it, asked first while anyone is.
    fn way_out(&mut self, ctx: &egui::Context, host: bool, exit: bool) -> LobbyAction {
        let others = self.state.slots.iter().any(|s| matches!(&s.kind, SlotKind::Human { peer, .. } if *peer != self.me)) || self.state.spectators.iter().any(|(p, _)| *p != self.me);
        let mut leave = false;
        if self.closing {
            let mut stay = false;
            let asked = panel::modal(ctx, "lobby_close", Panel::new("CLOSE THE LOBBY?").width(460.0).exit(Exit::Close).lamps(ta_ui::steel::Lamp::Red), true, |ui| {
                ui.add(egui::Label::new(RichText::new(t("Everyone in it goes back to the Multiplayer page, and the battle is not played.")).color(TEXT)).wrap());
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    leave = ui.add(ActionButton::danger("CLOSE LOBBY")).clicked();
                    stay = ui.add(ActionButton::primary("STAY IN THE LOBBY")).clicked();
                });
            });
            if stay || asked.exit || !others {
                self.closing = false;
            }
        } else if exit {
            if host && others { self.closing = true } else { leave = true }
        }
        if !leave {
            return LobbyAction::None;
        }
        self.closing = false;
        match &mut self.role {
            Some(Role::Host(h)) => h.broadcast(&Msg::Bye),
            Some(Role::Client(c)) => c.send(&Msg::Bye),
            None => {}
        }
        LobbyAction::Leave
    }

    /// What was asked for on the page, done: the host's here, a guest's told to the host.
    fn carry_out(&mut self, ctx: &egui::Context, host: bool, max: usize, mut changed: bool, mine: bool, requests: Vec<Request>) {
        for request in requests {
            match (request, &mut self.role) {
                (Request::Remove(peer), _) => self.remove(peer),
                (Request::Watch(peer, watch), Some(Role::Host(_))) => changed |= set_spectator(&mut self.state, peer, watch, max, &self.sides),
                (Request::Watch(_, watch), Some(Role::Client(c))) => c.send(&Msg::SetSpectator(watch)),
                (Request::Sit(seat), Some(Role::Host(_))) => changed |= take_seat(&mut self.state, 0, seat, max),
                (Request::Sit(seat), Some(Role::Client(c))) => c.send(&Msg::TakeSlot(seat as u8)),
                (Request::Start(seat, at), Some(Role::Host(_))) => changed |= move_start(&mut self.state, seat, at),
                (Request::Start(_, at), Some(Role::Client(c))) => c.send(&Msg::TakeStart(at as u8)),
                (Request::Countdown(on), Some(Role::Host(_))) => {
                    if on {
                        ta_ui::sound::play(ctx, ta_ui::sound::UiSound::BigButton);
                    }
                    self.countdown(on);
                }
                (Request::Kind(seat, kind), Some(Role::Host(_))) => changed |= set_seat_kind(&mut self.state, seat, kind),
                _ => {}
            }
        }
        if changed && host {
            self.changed();
        }
        if mine && !host {
            let me = self.me;
            let slot = self.state.slots.iter().find(|s| matches!(&s.kind, SlotKind::Human { peer, .. } if *peer == me)).cloned();
            if let (Some(s), Some(Role::Client(c))) = (slot, &mut self.role) {
                c.send(&Msg::SetSlot { side: s.side, color: s.color, ready: s.ready });
            }
        }
    }

    /// Each seat's picture: a person's own, else, as for every computer player, the Commander they
    /// bring, in their colour.
    fn faces(&mut self, ctx: &egui::Context, assets: &Assets, portraits: &mut crate::encyclopaedia::Portraits) -> Vec<Option<UnitPic>> {
        let mut faces = Vec::with_capacity(self.state.slots.len());
        for slot in &self.state.slots {
            let own = match &slot.kind {
                SlotKind::Human { peer, .. } => self.textures.get(ctx, &self.portraits, *peer).map(|texture| UnitPic { id: texture.id(), portrait: false, allegiance: None }),
                _ => None,
            };
            let commander = || {
                let side = crate::setup::resolve_side(&assets.data, &slot.side).1.filter(|_| slot.kind.plays())?;
                portraits.get(ctx, assets.types.id(&side.commander)?, u32::from(slot.color), ta_net::PORTRAIT_SIZE as f32)
            };
            faces.push(own.or_else(commander));
        }
        faces
    }

    /// Coming back to a battle: how much of it has come so far (`tick`), until it is all here.
    fn rejoining(&mut self, ui: &mut egui::Ui, tick: u64) -> LobbyAction {
        let ctx = ui.ctx().clone();
        let page = Panel::new("REJOINING THE BATTLE").subtitle("RECEIVING THE BATTLE SO FAR").width(460.0).exit(Exit::Leave);
        let response = panel::page(&ctx, "mp_rejoining", page, |ui| {
            let text = tf("{time} of the battle received. You go back in as soon as it is all here.", &[("time", &crate::highlights::clock(tick))]);
            ui.add(egui::Label::new(RichText::new(text).color(TEXT)).wrap());
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        if response.exit {
            if let Some(Role::Client(c)) = &mut self.role {
                c.send(&Msg::Bye);
            }
            return LobbyAction::Leave;
        }
        LobbyAction::None
    }

    /// The page's foot, under the players: the chat, and the way into battle in the bottom right
    /// corner. The chat over the whole width where there is room for both; else side by side.
    fn foot(&mut self, ui: &mut Ui, v: &mut View, foot: f32) {
        let ctx = ui.ctx().clone();
        let room = Rect::from_min_max(pos2(ui.max_rect().left(), ui.cursor().top() + OVER), pos2(ui.max_rect().right(), foot));
        let launch = self.launch(v);
        let line = v.fit.part(&ctx, "launch line", START);
        if room.height() >= TALK + OVER + line {
            let (talk, strip) = room.split_top_bottom_at_y(room.bottom() - line - OVER);
            self.chat_in(ui, talk);
            let strip = Rect::from_min_max(pos2(strip.left(), strip.bottom() - line), strip.max);
            let wide = (strip.width() * 0.44).clamp(240.0, 320.0).floor();
            let start = Rect::from_min_size(pos2(strip.right() - wide, strip.bottom() - START), vec2(wide, START));
            let words = Rect::from_min_max(strip.min, pos2(start.left() - 16.0, strip.bottom()));
            // (Down the middle of the line where they are lower than it.)
            let tall = v.fit.part(&ctx, "launch words", 40.0);
            let words = Rect::from_min_max(pos2(words.left(), words.top() + ((words.height() - tall) / 2.0).max(0.0)), words.max);
            let tall = self.launch_words(ui, v, &launch, words, true);
            v.fit.measured(&ctx, "launch words", 40.0, tall);
            v.fit.measured(&ctx, "launch line", START, tall.max(START));
            self.launch_button(ui, v, &launch, start);
        } else {
            // (No narrower than START BATTLE is said whole on in every language.)
            let wide = (room.width() * 0.42).clamp(280.0, 300.0).floor();
            let (talk, column) = room.split_left_right_at_x(room.right() - wide - 14.0);
            self.chat_in(ui, talk);
            let start = Rect::from_min_max(pos2(column.left() + 14.0, column.bottom() - START), column.max);
            let kept = v.fit.part(&ctx, "launch column", 124.0) - START - 8.0;
            let words = Rect::from_min_max(pos2(start.left(), (start.top() - 8.0 - kept).max(column.top())), pos2(start.right(), start.top() - 8.0));
            let tall = self.launch_words(ui, v, &launch, words, false);
            // (The chat's own least beside it: a few lines and the one being typed.)
            v.fit.measured(&ctx, "launch column", 124.0, (tall + 8.0 + START).max(118.0));
            self.launch_button(ui, v, &launch, start);
        }
        ui.advance_cursor_after_rect(room);
    }

    /// Whether the host may start the battle as the lobby stands.
    pub(super) fn can_start(&self, v: &View) -> bool {
        self.launch(v).ok
    }

    /// How the lobby stands: who is ready, and what the battle waits for.
    fn launch(&self, v: &View) -> Launch {
        let playing: Vec<&ta_net::LobbySlot> = self.state.slots.iter().take(v.max).filter(|s| s.kind.plays()).collect();
        // (The host is always ready.)
        let people: Vec<(String, u8, bool)> = playing
            .iter()
            .filter_map(|s| match &s.kind {
                SlotKind::Human { peer, name } => Some((name.clone(), s.color, s.ready || *peer == 0)),
                _ => None,
            })
            .collect();
        let ready = people.iter().all(|p| p.2);
        let mut launch = Launch { people, why: None, without: Vec::new(), remove: "", ok: false };
        if !v.host {
            // Without the mod a seated computer player comes with, a guest is told so, and what it
            // takes: their own copy of it (the host's version), or other computer players.
            launch.why = match self.state.computer_mods_of(self.me) {
                (MapStatus::Missing, m) => Some((tf("You do not have {name}, the mod a computer player here comes with: the battle cannot start until you turn it on in the launcher, or the host seats another computer player.", &[("name", &td(m))]), RED)),
                (MapStatus::Other, m) => Some((tf("Your copy of {name}, the mod a computer player here comes with, is not the host's version: the battle cannot start until you have the host's, or the host seats another computer player.", &[("name", &td(m))]), RED)),
                (MapStatus::Ready | MapStatus::Checking, _) => {
                    let own = self.state.slots.iter().find(|s| matches!(&s.kind, SlotKind::Human { peer, .. } if *peer == self.me));
                    own.is_none_or(|s| s.ready).then(|| (t("Waiting for the host to start…").to_string(), STEEL))
                }
            };
            return launch;
        }
        let teams: std::collections::BTreeSet<u8> = playing.iter().map(|s| s.team).collect();
        let map_available = v.assets.selectable_maps.iter().any(|map| map.name == self.state.map);
        // Everyone in the lobby (spectators too) needs the battle's map, the host's copy of it.
        let (without, lacking): (Vec<u8>, Vec<String>) = guests(&self.state).into_iter().filter_map(|(peer, name)| match self.state.map_status_of(peer) {
            MapStatus::Missing => Some((peer, tf("{name}: not installed", &[("name", &name)]))),
            MapStatus::Other => Some((peer, tf("{name}: another version", &[("name", &name)]))),
            MapStatus::Ready | MapStatus::Checking => None,
        }).unzip();
        let has_map = self.state.everyone_has_the_map();
        // And the mods the seated computer players come with (every computer runs them all).
        let (without_mods, lacking_mods): (Vec<u8>, Vec<String>) = guests(&self.state).into_iter().filter_map(|(peer, name)| match self.state.computer_mods_of(peer) {
            (MapStatus::Missing, m) => Some((peer, tf("{name}: no {mod}", &[("name", &name), ("mod", &td(m))]))),
            (MapStatus::Other, m) => Some((peer, tf("{name}: another version of {mod}", &[("name", &name), ("mod", &td(m))]))),
            (MapStatus::Ready | MapStatus::Checking, _) => None,
        }).unzip();
        let has_mods = self.state.everyone_has_the_computer_players();
        launch.ok = playing.len() >= 2 && teams.len() >= 2 && ready && map_available && has_map && has_mods;
        launch.why = if !map_available {
            Some((t("Activate a map in the launcher before starting a new battle.").to_string(), STEEL))
        } else if playing.len() < 2 {
            Some((t("Needs two players: open a seat for a friend, or add a computer.").to_string(), STEEL))
        } else if !lacking.is_empty() {
            Some((tf("Not everyone has this map ({names}): choose another, wait while they get it, or remove them.", &[("names", &lacking.join(", "))]), RED))
        } else if !lacking_mods.is_empty() {
            Some((tf("Not everyone has the mods these computer players come with ({names}): seat other computer players, wait while they turn the mods on, or remove them.", &[("names", &lacking_mods.join(", "))]), RED))
        } else if teams.len() < 2 {
            Some((t("Everyone is on one team: nobody to fight.").to_string(), STEEL))
        } else if !ready {
            Some((t("Waiting for everyone to be ready.").to_string(), STEEL))
        } else if !has_map {
            Some((t("Checking that everyone has this map…").to_string(), STEEL))
        } else if !has_mods {
            Some((t("Checking that everyone has these computer players…").to_string(), STEEL))
        } else {
            None
        };
        // (Those without the map out of the lobby: a spectator has no seat's menu to be removed
        // from, and would hold the battle back for ever.)
        if playing.len() >= 2 && map_available {
            (launch.without, launch.remove) = if !without.is_empty() {
                (without, n("Those without the host's copy of this map are taken out of the lobby"))
            } else {
                (without_mods, n("Those without the host's copies of the mods these computer players come with are taken out of the lobby"))
            };
        }
        launch
    }

    /// Beside READY or START BATTLE (`beside`), or over it, in `at`: a lamp for each person who
    /// plays, lit once they are ready; what the battle waits for, and the host's way past those who
    /// hold it up; or, while it counts down, the host's way to call it off. How tall it came out.
    fn launch_words(&mut self, ui: &mut Ui, v: &mut View, launch: &Launch, at: Rect, beside: bool) -> f32 {
        let layout = if v.counting && beside { Layout::right_to_left(Align::Center) } else { Layout::top_down(Align::Min) };
        let mut child = ui.new_child(UiBuilder::new().id_salt("mp_launch").max_rect(at).layout(layout));
        let ui = &mut child;
        ui.spacing_mut().item_spacing = vec2(8.0, 5.0);
        if v.counting {
            if v.host && ui.add(ActionButton::danger("CANCEL").min_width(if beside { 120.0 } else { at.width() }).height(if beside { 40.0 } else { 34.0 })).clicked() {
                v.requests.push(Request::Countdown(false));
            }
            return ui.min_rect().height();
        }
        let ready = launch.people.iter().filter(|p| p.2).count();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(1.0, 3.0);
            ui.spacing_mut().interact_size.y = 16.0;
            for (name, colour, ready) in &launch.people {
                let (rect, lamp) = ui.allocate_exact_size(vec2(14.0, 16.0), Sense::hover());
                ui.painter().add(ta_ui::metal::lamp(rect.center(), 4.6, if *ready { GREEN } else { WARN }, if *ready { 1.0 } else { 0.25 }));
                ui.painter().hline(rect.center().x - 4.0..=rect.center().x + 4.0, rect.bottom() - 0.5, egui::Stroke::new(1.5, team_color(*colour)));
                lamp.on_hover_text(if *ready { tf("{name} is ready", &[("name", name)]) } else { tf("{name} is not ready", &[("name", name)]) });
            }
            ui.add_space(7.0);
            let words = tf("{ready} of {n} players ready", &[("ready", &ready), ("n", &launch.people.len())]);
            ui.label(RichText::new(words).font(strong(12.0)).color(if ready == launch.people.len() { GREEN } else { STEEL }));
        });
        if let Some((why, colour)) = &launch.why {
            ui.add(egui::Label::new(RichText::new(why).font(body(13.0)).color(*colour)).wrap());
        }
        if !launch.without.is_empty() && ui.add(ActionButton::secondary("REMOVE THEM").height(28.0)).on_hover_text(t(launch.remove)).clicked() {
            v.requests.extend(launch.without.iter().map(|&peer| Request::Remove(peer)));
        }
        ui.min_rect().height()
    }

    /// READY (ours), START BATTLE (the host's), or the countdown, in `at`.
    fn launch_button(&mut self, ui: &mut Ui, v: &mut View, launch: &Launch, at: Rect) {
        let mut child = ui.new_child(UiBuilder::new().id_salt("mp_start").max_rect(at).layout(Layout::top_down(Align::Min)));
        let ui = &mut child;
        if let Some(n) = self.state.countdown {
            panel::hero_button(ui, &tf("STARTING IN {n}", &[("n", &n)]), at.size(), false);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        } else if v.host {
            if panel::hero_button(ui, "START BATTLE", at.size(), launch.ok).on_hover_text(t("Everyone gets five seconds' warning")).clicked() {
                v.requests.push(Request::Countdown(true));
            }
        } else if let Some(slot) = self.state.slots.iter_mut().find(|s| matches!(&s.kind, SlotKind::Human { peer, .. } if *peer == self.me)) {
            let button = if slot.ready { ui.add(ActionButton::secondary("NOT READY").size(at.width(), at.height())) } else { panel::hero_button(ui, "READY", at.size(), true) };
            ta_ui::pad::main_control(&button);
            if button.clicked() {
                slot.ready = !slot.ready;
                v.mine = true;
                ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
            }
        }
        ta_ui::seasonal::way_on(ui.painter(), at);
    }

    /// The chat, in `at`: what has been said and done, and the line being typed.
    fn chat_in(&mut self, ui: &mut Ui, at: Rect) {
        let ctx = ui.ctx().clone();
        let mut child = ui.new_child(UiBuilder::new().id_salt("mp_talk").max_rect(at).layout(Layout::top_down(Align::Min)));
        let ui = &mut child;
        ui.spacing_mut().item_spacing.y = 4.0;
        let field_id = Id::new("lobby_chat_field");
        let field = ctx.data(|d| d.get_temp::<f32>(field_id)).unwrap_or(30.0);
        panel::well(ui, |ui| {
            let height = (at.bottom() - field - 4.0 - 6.0 - ui.cursor().top()).max(40.0);
            let area = egui::ScrollArea::vertical().id_salt("mp_chat").max_height(height).min_scrolled_height(height).auto_shrink([false, false]).stick_to_bottom(true);
            ta_ui::scroll::show(ui, area, ta_ui::scroll::Behind::Well, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                self.chat.show(ui, &self.state);
            });
        });
        let top = ui.cursor().top();
        let said = self.chat.input(ui);
        let tall = ui.min_rect().bottom() - top;
        if (tall - field).abs() > 0.5 {
            ctx.data_mut(|d| d.insert_temp(field_id, tall));
            ctx.request_discard("the chat ends where the page does");
        }
        if let Some(text) = said {
            match &mut self.role {
                Some(Role::Host(h)) => {
                    self.chat.said(&self.name, &text);
                    h.broadcast(&Msg::Chat { from: self.name.clone(), text });
                }
                Some(Role::Client(c)) => c.send(&Msg::Chat { from: self.name.clone(), text }),
                None => {}
            }
        }
    }
}

/// In the lobby's place until the host's first word of it: a scope sweeping for it, in `room`.
fn connecting(ui: &Ui, room: Rect) {
    let (c, r) = (room.center() - vec2(0.0, 16.0), 74.0);
    let sweep = (!ta_ui::motion::reduced(ui.ctx())).then(|| super::radar::sweep_at(ui.input(|i| i.time)));
    super::radar::scope(ui.painter(), c, r, 1.0, sweep, &[]);
    let words = w::fitted_galley(ui, |size| RichText::new(t("Connecting…")).font(strong(size)).color(STEEL), 15.0, room.width(), 0.7);
    ui.painter().galley(pos2(c.x - words.size().x / 2.0, c.y + r + 22.0), words, STEEL);
    ta_ui::motion::next_frame(ui.ctx(), std::time::Duration::ZERO);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{LayerId, Order, Pos2};
    use ta_net::{Client, Host, Lobby, LobbySlot};

    /// A map of so many starts, and assets with it alone.
    fn assets(starts: usize) -> Assets {
        let mut assets = super::super::tests::empty_assets();
        let map = crate::setup::MapEntry { name: "field".into(), title: "The Field".into(), description: "A field, wide and level.".into(), planet: "Green planet".into(), size: "16 x 16".into(), start_positions: starts, origin: Default::default(), info: crate::setup::tests::map_with_starts(&crate::setup::tests::circle(starts)), favourite: false };
        (assets.maps, assets.selectable_maps) = (vec![map.clone()], vec![map]);
        assets
    }

    /// A lobby of `people` and `computers`, in `teams`, with someone watching.
    fn state(people: u8, computers: u8, teams: u8) -> Lobby {
        let person = |peer: u8| SlotKind::Human { peer, name: ["Valkyrie of the Northern Reach", "Ironside", "Hex"][peer as usize % 3].into() };
        let kinds = (0..people).map(person).chain((0..computers).map(|k| SlotKind::Ai { difficulty: k % 3, persona: k % 7, bonus: ta_sim::AiBonus::Plus100 }));
        let slots = kinds.enumerate().map(|(i, kind)| LobbySlot { kind, side: ["ARM", "CORE"][i % 2].into(), color: i as u8, ready: i != 1, team: i as u8 % teams, start: None }).collect();
        Lobby { map: "field".into(), slots, spectators: vec![(9, "Someone who watches".into())], title: "Friday night, everyone welcome".into(), ..Default::default() }
    }

    /// The host's lobby, or the one a guest sees (with the host's end of its connection).
    fn lobby(assets: &Assets, host: bool, state: Lobby) -> (NetLobby, Option<Host>) {
        let there = Host::bind(0, assets.network_hash()).unwrap();
        if host {
            return (NetLobby::hosting_with(there, "Valkyrie", assets, state, &Default::default()), None);
        }
        let client = Client::connect(([127, 0, 0, 1], there.port).into(), "Ironside", assets.network_hash()).unwrap();
        (NetLobby { me: 1, seen: state.clone(), state, ..NetLobby::new(Role::Client(client), "Ironside", None) }, Some(there))
    }

    /// The lobby's map alone, eight starts round it, flat in a window of 800 by 800 points, and what is asked for on it
    /// carried out as the page does.
    struct Field {
        ctx: egui::Context,
        assets: Assets,
        lobby: NetLobby,
        time: f64,
        words: Vec<(String, Pos2)>,
    }

    impl Field {
        const SIDE: f32 = 800.0;

        fn frame(&mut self, events: Vec<egui::Event>) {
            self.time += 0.1;
            let rect = Rect::from_min_size(Pos2::ZERO, egui::Vec2::splat(Self::SIDE));
            let input = egui::RawInput { screen_rect: Some(rect), time: Some(self.time), events, ..Default::default() };
            let (lobby, assets) = (&mut self.lobby, &self.assets);
            let mut output = self.ctx.run_ui(input, |ui| {
                let mut v = lobby.view(ui.ctx(), assets, &mut Default::default());
                lobby.pins(ui, &mut v, &crate::map_preview::Placed::flat(rect, (10_000.0, 10_000.0)));
                lobby.dealing(ui, &mut v, rect);
                let View { host, max, changed, mine, requests, .. } = v;
                lobby.carry_out(ui.ctx(), host, max, changed, mine, requests);
            });
            output.textures_delta.clear();
            self.words = output.shapes.iter().filter_map(|s| match &s.shape {
                egui::Shape::Text(text) => Some((text.galley.text().to_owned(), text.galley.rect.translate(text.pos.to_vec2()).center())),
                _ => None,
            }).collect();
        }

        /// The pointer pressed at `from`, moved to `to` and let go there (a click, where they are one), all settled.
        fn drag(&mut self, from: Pos2, to: Pos2) {
            let button = |pos: Pos2, pressed: bool| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            self.frame(vec![egui::Event::PointerMoved(from)]);
            self.frame(vec![button(from, true)]);
            for k in 1..=4 {
                self.frame(vec![egui::Event::PointerMoved(from + (to - from) * (k as f32 / 4.0))]);
            }
            self.frame(vec![button(to, false)]);
            self.frame(vec![egui::Event::PointerGone]);
            self.frame(Vec::new());
        }

        /// Where the map's start `start` is.
        fn at(&self, start: usize) -> Pos2 {
            let (x, z) = crate::setup::tests::circle(8)[start];
            egui::pos2(x, z) * (Self::SIDE / 10_000.0)
        }

        fn click(&mut self, start: usize) {
            let at = self.at(start);
            self.drag(at, at);
        }

        fn starts(&self) -> Vec<Option<u8>> {
            self.lobby.state.slots.iter().map(|s| s.start.map(|start| start.at)).collect()
        }
    }

    /// The host begins at a start with a click and moves anyone's by dragging it, those at both ends swapping; a word in
    /// the corner deals them again. Nothing moves while the countdown runs or where starts are random.
    #[test]
    fn the_host_moves_starts_on_the_map() {
        let assets = assets(8);
        let (lobby, _) = lobby(&assets, true, state(2, 2, 4));
        let mut field = Field { ctx: egui::Context::default(), assets, lobby, time: 0.0, words: Vec::new() };
        ta_ui::theme::install_compact(&field.ctx);
        field.frame(Vec::new());
        field.frame(Vec::new());
        assert_eq!(field.starts(), [Some(0), Some(1), Some(2), Some(3)]);
        let word = |field: &Field, word: &str| field.words.iter().find(|(said, _)| said == t(word)).map(|(_, at)| *at);
        assert_eq!((word(&field, "ALLIES TOGETHER"), word(&field, "DEAL AGAIN")), (None, None), "nothing to deal again");
        field.click(6);
        assert_eq!(field.starts(), [Some(6), Some(1), Some(2), Some(3)], "a free start");
        field.click(2);
        assert_eq!(field.starts(), [Some(2), Some(1), Some(6), Some(3)], "a computer player's: the two swap");
        field.drag(field.at(1), field.at(3));
        assert_eq!(field.starts(), [Some(2), Some(3), Some(6), Some(1)], "a guest's dragged onto a computer player's");
        field.drag(field.at(6), field.at(7));
        assert_eq!(field.starts(), [Some(2), Some(3), Some(7), Some(1)]);
        field.drag(field.at(7), field.at(7) + vec2(150.0, 90.0));
        field.drag(field.at(5), field.at(4));
        assert_eq!(field.starts(), [Some(2), Some(3), Some(7), Some(1)], "onto no start, and from one nobody has: nothing");
        // Teams that leave allies apart: the word for it in the corner, and allies side by side at a click on it.
        for (slot, team) in field.lobby.state.slots.iter_mut().zip([0, 1, 0, 1]) { slot.team = team; }
        field.lobby.changed();
        field.frame(Vec::new());
        assert_eq!(field.starts(), [Some(2), Some(3), Some(7), Some(1)], "teams move nobody");
        let corner = word(&field, "ALLIES TOGETHER").expect("allies lie apart");
        field.drag(corner, corner);
        let seats: Vec<crate::setup::Seated> = field.lobby.state.slots.iter().map(|s| (s.team, s.start)).collect();
        assert!(!crate::setup::allies_apart(&seats, &crate::setup::tests::circle(8)), "{seats:?}");
        assert_eq!((word(&field, "ALLIES TOGETHER"), word(&field, "DEAL AGAIN")), (None, None));
        // Random starts: nothing to move, and a word to choose them.
        let before = field.starts();
        field.lobby.state.rules.random_starts = true;
        field.click(7);
        field.drag(field.at(usize::from(before[1].unwrap())), field.at(7));
        assert_eq!(field.starts(), before);
        let corner = word(&field, "CHOOSE STARTS").expect("starts are random");
        field.drag(corner, corner);
        assert_eq!((field.lobby.state.rules.random_starts, field.starts()), (false, before), "as they were before");
        // The countdown: nothing but it is the host's to change.
        let before = field.starts();
        field.lobby.state.countdown = Some(3);
        let free = (0..8).find(|&at| !before.contains(&Some(at as u8))).unwrap();
        field.click(free);
        assert_eq!(field.starts(), before);
        assert_eq!(field.lobby.state.countdown, Some(3), "nor is it called off");
    }

    /// A guest chooses a start of their own: a free one or a computer player's, by a click on it or their own dragged
    /// there; another person's stays theirs, and nobody else's is a guest's to drag.
    #[test]
    fn a_guest_chooses_their_own_start_on_the_map() {
        let assets = assets(8);
        let mut state = state(3, 1, 4);
        for (k, slot) in state.slots.iter_mut().enumerate() { slot.start = Some(ta_net::Start { at: k as u8, chosen: false }); }
        let (mut lobby, there) = lobby(&assets, false, state);
        let mut there = there.unwrap();
        let until = std::time::Instant::now() + crate::PATIENCE;
        let mut joined = || {
            let Some(Role::Client(client)) = &mut lobby.role else { unreachable!() };
            client.poll();
            client.peer.is_some()
        };
        while !joined() {
            there.poll();
            assert!(std::time::Instant::now() < until);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let mut field = Field { ctx: egui::Context::default(), assets, lobby, time: 0.0, words: Vec::new() };
        ta_ui::theme::install_compact(&field.ctx);
        field.frame(Vec::new());
        assert!(field.words.iter().all(|(said, _)| said != t("ALLIES TOGETHER") && said != t("DEAL AGAIN")), "the host's word");
        // (What the host hears: each start asked for, in turn, and last the one that ends them.)
        field.click(5);
        field.click(0);
        field.click(2);
        field.click(1);
        field.click(3);
        field.drag(field.at(1), field.at(7));
        field.drag(field.at(1), field.at(2));
        field.drag(field.at(3), field.at(6));
        field.click(4);
        let mut asked = Vec::new();
        while asked.last() != Some(&4) {
            asked.extend(there.poll().into_iter().filter_map(|e| match e { ta_net::HostEvent::Message(_, Msg::TakeStart(at)) => Some(at), _ => None }));
            assert!(std::time::Instant::now() < until, "{asked:?}");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(asked, [5, 3, 7, 4], "free, the computer player's, dragged to a free one, free");
    }

    /// The page once it has settled, in a window of `size` points: how large it is shown, its place,
    /// and those of its controls, as far as they are in view.
    fn drawn(lobby: &mut NetLobby, assets: &Assets, size: egui::Vec2) -> (f32, Rect, Vec<Rect>) {
        let ctx = egui::Context::default();
        ta_ui::theme::install_compact(&ctx);
        ta_ui::motion::set_reduced(&ctx, true);
        let mut portraits = crate::encyclopaedia::Portraits::default();
        for _ in 0..4 {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() };
            ctx.run_ui(input, |ui| assert!(matches!(lobby.draw(ui, assets, &mut portraits), LobbyAction::None))).drop_without_applying_deltas();
        }
        let page = LayerId::new(Order::Middle, Id::new("mp_lobby"));
        let to_window = ctx.layer_transform_to_global(page).unwrap_or_default();
        let place = to_window * ctx.memory(|m| m.area_rect(page.id)).unwrap();
        let clicks = ctx.viewport(|v| v.prev_pass.widgets.get_layer(page).filter(|w| w.enabled && w.sense.senses_click() && w.sense.is_focusable() && w.interact_rect.is_positive()).map(|w| to_window * w.interact_rect).collect());
        (to_window.scaling, place, clicks)
    }

    /// From the smallest window (1280 x 720 at Windows' 150%) up, with two players or the most a
    /// battle has, the host's page and a guest's are shown at their full size, whole, nothing on
    /// them over anything else.
    #[test]
    fn the_lobby_has_room_for_everyone_at_every_size() {
        for size in [vec2(853.0, 480.0), vec2(1053.0, 592.0), vec2(1280.0, 720.0), vec2(1920.0, 1080.0), vec2(2560.0, 1440.0)] {
            for (people, computers, teams, starts) in [(1, 0, 10, 2), (2, 0, 10, 2), (2, 1, 2, 8), (5, 3, 10, 8), (5, 3, 2, 8), (6, 4, 2, 10), (6, 4, 5, 10), (4, 4, 10, 4)] {
                for host in [true, false] {
                    let case = format!("{size:?}, {people} people, {computers} computers, {teams} teams on {starts} starts, {}", if host { "host" } else { "guest" });
                    let assets = assets(starts);
                    let (mut lobby, _kept) = lobby(&assets, host, state(people.max(1 + u8::from(!host)), computers, teams));
                    let (scale, page, clicks) = drawn(&mut lobby, &assets, size);
                    // (Smaller than that, windows are shown it smaller, as every page.)
                    assert!(scale > 0.99 || size.x < 1053.0 && scale > 0.8, "{case}: shown at {scale}");
                    assert!(Rect::from_min_size(Pos2::ZERO, size).expand(0.5).contains_rect(page), "{case}: {page:?}");
                    assert!(clicks.len() >= 6, "{case}: {} things to click", clicks.len());
                    for (i, a) in clicks.iter().enumerate() {
                        assert!(page.expand(0.5).contains_rect(*a), "{case}: {a:?} out of {page:?}");
                        for b in &clicks[i + 1..] {
                            let over = a.intersect(*b);
                            assert!(over.width() < 1.0 || over.height() < 1.0, "{case}: {a:?} and {b:?} over each other");
                        }
                    }
                }
            }
        }
    }

    /// In season its frame and START BATTLE (a guest's READY) are dressed; nothing lies over a word, few in it or many.
    #[test]
    fn in_season_the_lobbys_words_are_clear() {
        for seasonal_theme in [ta_config::SeasonalTheme::Christmas, ta_config::SeasonalTheme::NewYear, ta_config::SeasonalTheme::Halloween] {
            let settings = ta_config::Launcher { seasonal_theme, ..Default::default() };
            let ctx = egui::Context::default();
            ta_ui::theme::install_compact(&ctx);
            ta_ui::motion::set_reduced(&ctx, true);
            for size in [vec2(853.0, 480.0), vec2(1053.0, 592.0), vec2(1280.0, 720.0), vec2(1920.0, 1080.0)] {
                for (people, computers, host) in [(1, 0, true), (5, 3, true), (5, 3, false)] {
                    let assets = assets(8);
                    let (mut lobby, _kept) = lobby(&assets, host, state(people, computers, 2));
                    let mut portraits = crate::encyclopaedia::Portraits::default();
                    let mut shown = || {
                        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), max_texture_side: Some(8192), ..Default::default() };
                        let mut output = ctx.run_ui(input, |ui| {
                            ta_ui::seasonal::begin(ui.ctx(), &settings, false);
                            assert!(matches!(lobby.draw(ui, &assets, &mut portraits), LobbyAction::None));
                        });
                        output.textures_delta.clear();
                        output.shapes
                    };
                    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
                    while { shown(); !ta_ui::seasonal::idle(&ctx) } {
                        assert!(std::time::Instant::now() < until, "the season never comes");
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    }
                    for _ in 0..3 { shown(); }
                    let there = shown();
                    let what = format!("{seasonal_theme:?} at {size:?}, {people} people, {computers} computers, {}", if host { "host" } else { "guest" });
                    assert_eq!(ta_ui::seasonal::over(&ctx, &there), Vec::<String>::new(), "{what}");
                    let hung = ta_ui::seasonal::hangs(&ctx, &there);
                    assert!(hung.len() >= 4, "{what}: {hung:?}");
                }
            }
        }
    }

    /// While the battle counts down the page keeps its shape, and the host's way to call it off is
    /// not where START BATTLE was (a double click there would).
    #[test]
    fn the_countdown_is_called_off_elsewhere_than_begun() {
        let assets = assets(8);
        for size in [vec2(1053.0, 592.0), vec2(1280.0, 720.0)] {
            for computers in [1, 6] {
                let mut ready = state(1, computers, 2);
                ready.spectators.clear();
                let (mut lobby, _) = lobby(&assets, true, ready);
                let (_, page, clicks) = drawn(&mut lobby, &assets, size);
                let corner = page.right_bottom();
                let start = *clicks.iter().min_by(|a, b| (a.right_bottom() - corner).length().total_cmp(&(b.right_bottom() - corner).length())).unwrap();
                assert!(start.height() > 50.0, "START BATTLE is in the corner: {start:?}");
                lobby.countdown(true);
                let (scale, then, clicks) = drawn(&mut lobby, &assets, size);
                assert!(scale > 0.99 && (then.min - page.min).length() < 1.0 && (then.max - page.max).length() < 1.0, "{page:?} was {then:?}");
                let there: Vec<&Rect> = clicks.iter().filter(|r| r.intersects(start.shrink(1.0))).collect();
                assert!(there.is_empty(), "nothing to click where START BATTLE was: {there:?}");
            }
        }
    }
}
