//! The connect page: the battles hosted on this network, found by a radar that listens for them
//! (their maps' pictures, names, hosts, players and seats, how quick the way to them is, whether
//! they take a password), and those joined lately; beside them our name, hosting a battle (its
//! name and password, and the address to give to friends) and joining one by its address.
//! Connecting goes on away from the interface (an address that does not answer takes seconds),
//! with a way to give up.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use egui::{Align, Color32, CornerRadius, Layout, Margin, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use ta_net::Client;
use ta_net::lan::{Announcement, LanBrowser};
use ta_ui::i18n::{t, tf};
use ta_ui::panel::{self, Exit, Panel};
use ta_ui::widgets::{self as w, ActionButton};
use ta_ui::{metal, motion};

use super::radar::{self, Blip, Mark};
use super::{NetLobby, bind_host, reconnect, refusal_text, signal};
use crate::page_fit::PageFit;
use crate::setup::Assets;
use crate::theme::*;

/// How many games joined lately the page keeps.
pub const RECENT: usize = 6;

/// The connect page's fields (kept between visits, and some in the settings).
pub struct ConnectForm {
    pub name: String,
    pub address: String,
    pub port: String,
    /// The password typed to join by address, or a locked game on the network.
    password: String,
    /// The battle's name and password when we host.
    pub host_title: String,
    host_password: String,
    /// The rules it begins with ([`crate::setup::hosted_rules`]).
    pub rules: ta_sim::GameRules,
    /// Why the last try failed, shown beside what it was about.
    error: Option<(Place, String)>,
    /// Games heard on the local network (`None` when the LAN port is taken on this PC).
    lan: Option<LanBrowser>,
    lan_tried: bool,
    /// Games joined lately (address, the battle's name as last seen), the latest first.
    pub recent: Vec<(String, String)>,
    /// A network game that takes a password, being asked for it.
    unlocking: Option<String>,
    /// The password to be typed next (the host asked for it): on that game's card, or under
    /// JOIN BY ADDRESS.
    ask_password: bool,
    connecting: Option<Connecting>,
    /// A change for the settings to keep: what the last lobby made here was made with, or a
    /// game forgotten (the app takes it).
    pub keep: Option<Keep>,
    /// Turned away for other mods, every one of the host's installed here: the game's address,
    /// its password, and the load order that makes ours the host's (USE THE HOST'S MODS AND
    /// RESTART, beside the refusal); pressed (`restart`).
    switch: Option<(String, String, Vec<String>)>,
    restart: bool,
    /// How quick the way to each game heard is, and since when it is on the list (it comes in).
    pings: Pings,
    heard: HashMap<SocketAddr, f64>,
    /// Our address on this network (none: no network), and when it was looked up.
    own: Option<(Instant, Option<std::net::IpAddr>)>,
}

/// See [`ConnectForm::keep`].
pub enum Keep {
    /// We hosted on this port, the battle with this name.
    Hosted { port: u16, title: String },
    /// We joined this address (`typed`, now or before: the form begins with it the next time; else
    /// one from the network's list).
    Joined { address: String, typed: bool },
    /// This game is no longer among those joined lately.
    Forget(String),
}

/// A connection being made, away from the interface.
struct Connecting {
    address: String,
    /// Where it was asked for.
    from: Place,
    result: Receiver<std::io::Result<(Client, reconnect::Key)>>,
}

/// The page's parts: where a connection is asked for, and where its fate is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    /// At the top (the lobby left behind, the command line).
    Top,
    Network,
    Recent,
    Hosting,
    Address,
}

impl Default for ConnectForm {
    fn default() -> Self {
        ConnectForm {
            name: "Commander".into(),
            // (No address until one is typed: the hint says what goes there.)
            address: String::new(),
            port: ta_net::DEFAULT_PORT.to_string(),
            password: String::new(),
            host_title: String::new(),
            host_password: String::new(),
            rules: Default::default(),
            error: None,
            lan: None,
            lan_tried: false,
            recent: Vec::new(),
            unlocking: None,
            ask_password: false,
            connecting: None,
            keep: None,
            switch: None,
            restart: false,
            pings: Pings::default(),
            heard: HashMap::new(),
            own: None,
        }
    }
}

// (One action a frame at most: the size difference between its variants costs nothing.)
#[allow(clippy::large_enum_variant)]
pub enum ConnectAction {
    None,
    Back,
    Lobby(NetLobby),
    /// Turn these mods on (and only these, in this order) and start again, joining the game at
    /// `address` (with its `password`): the host's mods, all installed here, as a refusal found.
    RestartWithMods { address: String, password: String, order: Vec<String> },
}

/// A game heard on the network: where it is, and what its lobby says of itself.
type Heard = (SocketAddr, Announcement);

/// The page's columns: the one beside the games (our name, hosting, joining by address), the gap
/// between the two, and how tall they stand at the least and at the most.
const SIDE: f32 = 410.0;
const GAP: f32 = 24.0;
const BODY: (f32, f32) = (500.0, 720.0);
/// The height of a game's row in the network's list, of the strip over them the radar is in once
/// there are any, and of a game joined lately.
const GAME_ROW: f32 = 72.0;
const STRIP: f32 = 64.0;
const RECENT_ROW: f32 = 44.0;

/// How quick the way to each game heard on the network is: how long its host's computer takes to
/// take a connection up, hung up again at once (the host's game sees a caller who says nothing,
/// and forgets them). Asked when a game is first heard and every [`PING_EVERY`] seconds after, on
/// a thread of its own.
#[derive(Default)]
struct Pings {
    heard: HashMap<SocketAddr, Ping>,
}

struct Ping {
    ms: Option<u16>,
    asked: Instant,
    coming: Option<Receiver<Option<u16>>>,
}

const PING_EVERY: Duration = Duration::from_secs(5);
/// A host that takes longer than this to answer is not told of.
const PING_WAIT: Duration = Duration::from_millis(1500);
/// How many games are asked at the most (a network with more is not one of friends).
const PING_GAMES: usize = 16;

impl Pings {
    fn step(&mut self, ctx: &egui::Context, games: &[Heard]) {
        self.heard.retain(|address, _| games.iter().any(|(at, _)| at == address));
        for (address, _) in games.iter().take(PING_GAMES) {
            let known = self.heard.get_mut(address);
            if let Some(ping) = known {
                if let Some(coming) = &ping.coming {
                    match coming.try_recv() {
                        // (One answer missed leaves the last known.)
                        Ok(ms) => (ping.ms, ping.coming) = (ms.or(ping.ms), None),
                        Err(TryRecvError::Empty) => {}
                        Err(TryRecvError::Disconnected) => ping.coming = None,
                    }
                }
                if ping.coming.is_some() || ping.asked.elapsed() < PING_EVERY {
                    continue;
                }
            }
            let ms = self.heard.get(address).and_then(|p| p.ms);
            self.heard.insert(*address, Ping { ms, asked: Instant::now(), coming: ask(ctx, *address) });
        }
    }

    fn of(&self, address: &SocketAddr) -> Option<u16> {
        self.heard.get(address).and_then(|p| p.ms)
    }
}

/// Times one connection to `address` (see [`Pings`]).
fn ask(ctx: &egui::Context, address: SocketAddr) -> Option<Receiver<Option<u16>>> {
    let (send, coming) = mpsc::channel();
    let repaint = ctx.clone();
    std::thread::Builder::new().name("mp-ping".into()).spawn(move || {
        let from = Instant::now();
        let answered = std::net::TcpStream::connect_timeout(&address, PING_WAIT).is_ok();
        let _ = send.send(answered.then(|| from.elapsed().as_millis().clamp(1, u128::from(u16::MAX)) as u16));
        repaint.request_repaint();
    }).ok()?;
    Some(coming)
}

/// What is typed in one of the page's fields ([`w::field`] frames it), as tall as its other controls, the
/// text in the middle.
fn typed(text: &mut String, width: f32) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text).desired_width(width).margin(Margin::symmetric(10, 6)).min_size(vec2(0.0, w::CONTROL_HEIGHT)).vertical_align(egui::Align::Center)
}

/// The field `width` wide with a `hint` of what goes in it: a little smaller where it is long for the
/// field, and left to the pointer where it would be cut short even so (the caption beside the field
/// says what it is for).
fn hinted(ui: &mut Ui, edit: egui::TextEdit<'_>, width: f32, hint: &str) -> egui::Response {
    let full = egui::TextStyle::Body.resolve(ui.style()).size;
    let fits = [full, full - 1.0, full - 2.0].into_iter().find(|&size| w::galley(ui, RichText::new(hint).size(size)).size().x <= width - 24.0);
    match fits {
        Some(size) => w::field(ui, edit.hint_text(RichText::new(hint).size(size).color(STEEL_DIM))),
        None => w::field(ui, edit).on_hover_text(hint),
    }
}

/// The width of the captions' column, for hosting and joining alike: the two forms stand one
/// over the other, so their fields start at one place.
fn caption_column(ui: &egui::Ui) -> f32 {
    [ta_ui::i18n::n("BATTLE NAME"), ta_ui::i18n::n("YOUR ADDRESS"), ta_ui::i18n::n("PASSWORD"), ta_ui::i18n::n("ADDRESS")].iter().map(|c| w::galley(ui, w::caption(c)).size().x).fold(0.0, f32::max) + 10.0
}

/// A field's caption in a slot `width` wide (a row's fields then start at one place).
fn captioned(ui: &mut egui::Ui, width: f32, caption: &str) {
    ui.allocate_ui_with_layout(vec2(width, w::CONTROL_HEIGHT), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_size(vec2(width, w::CONTROL_HEIGHT));
        ui.label(w::caption(caption));
    });
}

/// Enter pressed in a field just left: what was typed is sent.
fn entered(ui: &egui::Ui, response: &egui::Response) -> bool {
    response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

/// The heading of one of the page's two cards: its mark, what it does, and a line about it.
fn card_heading(ui: &mut Ui, mark: Mark, title: &str, line: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    let side = Rect::from_min_size(rect.min, vec2(40.0, 40.0));
    ui.painter().add(metal::slab(ui.ctx(), side.shrink(1.0), metal::Slab::Field, 0.0, false));
    radar::mark(ui.painter(), mark, side.center() + vec2(0.0, if mark == Mark::Mast { -0.5 } else { 0.0 }), 1.05, CREAM);
    let left = side.max.x + 12.0;
    let title = w::fitted_galley(ui, |size| RichText::new(t(title)).font(display(size)), 21.0, rect.max.x - left, 0.7);
    let line = w::fitted_galley(ui, |size| RichText::new(t(line)).font(body(size)).color(STEEL), 12.5, rect.max.x - left, 0.85);
    // (Two points closer than their rows, where the letters leave that room: Chinese ones stand as high as their row.)
    let free = title.size().y - title.mesh_bounds.max.y + line.mesh_bounds.min.y;
    let closer = (free - 2.0).min(2.0);
    let top = rect.center().y - (title.size().y + line.size().y - closer) / 2.0;
    ui.painter().galley(pos2(left, top + title.size().y - closer), line, STEEL);
    metal::embossed(ui.painter(), pos2(left, top), title, CREAM);
    ui.add_space(space::S);
}

/// Copies the address to give to friends, with a tick for a moment once it is copied. (A mark: COPY
/// is the map editor's tool, a noun in most languages.)
pub(super) fn copy_button(ui: &mut Ui, address: Option<&str>, height: f32) {
    let id = ui.id().with("mp_copied");
    let now = ui.input(|i| i.time);
    let copied = ui.data(|d| d.get_temp::<f64>(id)).is_some_and(|at| now - at < 1.6);
    let (glyph, tip) = if copied { (w::Glyph::Tick, ta_ui::i18n::n("COPIED")) } else { (w::Glyph::Copy, ta_ui::i18n::n("Copy the address to give to players")) };
    if w::glyph_button(ui, glyph, vec2((height * 1.3).round(), height), w::Tone::Secondary, address.is_some()).on_hover_text(t(tip)).clicked()
        && let Some(address) = address
    {
        ui.ctx().copy_text(address.to_string());
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Done);
        ui.data_mut(|d| d.insert_temp(id, now));
        ui.ctx().request_repaint_after(Duration::from_millis(1650));
    }
}

/// Why a connection could not be made, in words a player can act on.
pub(super) fn connect_error(error: &std::io::Error, address: &str) -> String {
    use std::io::ErrorKind as K;
    match error.kind() {
        K::ConnectionRefused => tf("Nobody is hosting at {address}: check the address and port, and that the host is still in its lobby.", &[("address", &address)]),
        K::TimedOut | K::WouldBlock => tf("{address} did not answer: check the address, and that the host's router and firewall let its port through.", &[("address", &address)]),
        K::NotFound | K::InvalidInput => tf("{address} is not an address this computer can find.", &[("address", &address)]),
        K::ConnectionAborted | K::ConnectionReset => t("The host closed the connection before answering.").to_string(),
        _ => tf("Could not connect: {error}", &[("error", &error)]),
    }
}

impl ConnectForm {
    /// The form as the settings left it: our name, the address last joined, the games joined
    /// lately, the port last hosted on and the battle's name then.
    pub fn remembered(gameplay: &ta_config::Gameplay) -> ConnectForm {
        let mut form = ConnectForm { name: gameplay.player_name.clone(), address: gameplay.join_address.clone(), host_title: gameplay.host_title.clone(), ..Default::default() };
        if gameplay.host_port != 0 {
            form.port = gameplay.host_port.to_string();
        }
        form.recent = gameplay.recent_games.iter().take(RECENT).map(|g| (g.address.clone(), g.title.clone())).collect();
        form.rules = crate::setup::hosted_rules(gameplay);
        form
    }

    /// Starts connecting to `address`, away from the interface.
    fn connect(&mut self, address: String, password: String, from: Place, assets: &Assets) {
        let (tx, result) = mpsc::channel();
        let (name, data_hash, to) = (self.name.clone(), assets.network_hash(), address.clone());
        let started = std::thread::Builder::new().name("mp-connect".into()).spawn(move || {
            // (Connected, and the host's answer heard: welcomed, or why not.)
            let made = ta_net::resolve(&to).and_then(|a| reconnect::connect(a, &name, data_hash, &password)).and_then(|(mut client, key)| {
                client.wait_for_answer(super::ANSWER)?;
                Ok((client, key))
            });
            let _ = tx.send(made);
        });
        match started {
            Ok(_) => {
                self.error = None;
                self.switch = None;
                self.connecting = Some(Connecting { address, from, result });
            }
            Err(e) => self.error = Some((from, tf("Could not connect: {error}", &[("error", &e)]))),
        }
    }

    pub fn draw(&mut self, ui: &mut egui::Ui, assets: &Assets) -> ConnectAction {
        let mut action = ConnectAction::None;
        let ctx = ui.ctx().clone();
        // A connection being made: done, failed, or still going.
        if let Some(c) = &self.connecting {
            match c.result.try_recv() {
                Ok(Ok((client, key))) => {
                    let c = self.connecting.take().unwrap();
                    match &client.rejected {
                        // The password asked for again: on the game's card, or under JOIN BY
                        // ADDRESS with the address filled in.
                        Some(ta_net::Refusal::Password) => {
                            self.password.clear();
                            self.ask_password = true;
                            if c.from == Place::Network {
                                self.unlocking = Some(c.address);
                                self.error = Some((Place::Network, refusal_text(&ta_net::Refusal::Password, assets)));
                            } else {
                                self.address = c.address;
                                self.error = Some((Place::Address, refusal_text(&ta_net::Refusal::Password, assets)));
                            }
                        }
                        Some(reason) => {
                            log::info!("{} turned us away: {reason:?}", c.address);
                            self.error = Some((c.from, refusal_text(reason, assets)));
                            // (Other mods, all of the host's installed here: a restart with them
                            // can join.)
                            self.switch = match reason {
                                ta_net::Refusal::Data { mods } => {
                                    let installed = crate::record_mods::installed(&ta_config::Config::load());
                                    super::data::switch_order(mods, &super::data::our_mods(assets), &installed).map(|order| (c.address.clone(), self.password.clone(), order))
                                }
                                _ => None,
                            };
                        }
                        None => {
                            self.keep = Some(Keep::Joined { address: c.address.clone(), typed: c.from != Place::Network });
                            return ConnectAction::Lobby(NetLobby::joined(client, &self.name, key, Some(c.address)));
                        }
                    }
                }
                Ok(Err(e)) => {
                    let c = self.connecting.take().unwrap();
                    self.error = Some((c.from, connect_error(&e, &c.address)));
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(50)),
                Err(TryRecvError::Disconnected) => {
                    self.connecting = None;
                }
            }
        }
        // Games on the local network, announced by their lobbies.
        if !self.lan_tried {
            self.lan_tried = true;
            self.lan = LanBrowser::new().map_err(|e| log::info!("not listening for LAN games: {e}")).ok();
        }
        let busy = self.connecting.is_some();
        let mut join: Option<(String, String, Place)> = None;
        let mut host = false;
        // As tall as the screen leaves it: the radar and its games take what is left over the rest.
        let fit = PageFit::new(&ctx, "multiplayer", BODY);
        // (What is being tried, or went wrong, takes a line or two more: from the header, sooner than
        // all of the page shown smaller.)
        let low = crate::page_fit::low(&ctx) || (crate::page_fit::short(&ctx) && (busy || self.error.is_some()));
        let page = Panel::new("MULTIPLAYER").subtitle("PLAY ON YOUR NETWORK OR OVER THE INTERNET").width(fit.width).exit(Exit::Back).low(low);
        let response = panel::page(&ctx, "mp_connect", page, |ui| {
            let from = ui.cursor().top();
            self.status(ui, Place::Top);
            let foot = (from + fit.body).max(ui.cursor().top() + fit.part(ui.ctx(), "beside", 0.0));
            let spacing = ui.spacing().item_spacing.x;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                // (Each part's connecting, or why it could not, under it: the way to give up stays
                // to hand while the rest waits.)
                ui.vertical(|ui| {
                    ui.set_width(fit.width - SIDE - GAP);
                    ui.spacing_mut().item_spacing.x = spacing;
                    self.network_games(ui, assets, foot - fit.part(ui.ctx(), "under the games", 0.0), busy, &mut join);
                    let under = ui.min_rect().bottom();
                    self.status(ui, Place::Network);
                    ui.add_enabled_ui(!busy, |ui| self.recent_games(ui, &mut join));
                    self.status(ui, Place::Recent);
                    fit.measured(ui.ctx(), "under the games", 0.0, ui.min_rect().bottom() - under);
                });
                ui.vertical(|ui| {
                    ui.set_width(SIDE);
                    ui.spacing_mut().item_spacing.x = spacing;
                    // (On a low screen its rows stand closer: the page fits it as it is, not shown smaller.)
                    if ctx.content_rect().height() < 760.0 {
                        ui.spacing_mut().item_spacing.y = 4.0;
                    }
                    let top = ui.cursor().top();
                    ui.add_enabled_ui(!busy, |ui| self.who(ui));
                    ui.add_space(space::M);
                    w::card(ui, |ui| {
                        ui.add_enabled_ui(!busy, |ui| self.hosting(ui, &mut host));
                        self.status(ui, Place::Hosting);
                    });
                    ui.add_space(space::M);
                    w::card(ui, |ui| {
                        ui.add_enabled_ui(!busy, |ui| self.by_address(ui, &mut join));
                        self.status(ui, Place::Address);
                    });
                    fit.measured(ui.ctx(), "beside", 0.0, ui.min_rect().bottom() - top);
                });
            });
            ui.min_rect().bottom() - from
        });
        fit.drawn(&ctx, response.rect.height(), response.inner);
        if response.exit {
            self.connecting = None;
            action = ConnectAction::Back;
        }
        // Leaving the page stops listening (what is heard meanwhile is stale on return).
        if !matches!(action, ConnectAction::None) {
            self.lan = None;
            self.lan_tried = false;
            self.heard.clear();
            self.own = None;
        }
        // (Everyone in a lobby needs a name.)
        if (host || join.is_some()) && self.name.trim().is_empty() {
            self.error = Some((if host { Place::Hosting } else { join.as_ref().map_or(Place::Top, |j| j.2) }, t("Choose your name first.").to_string()));
            return action;
        }
        let port = self.port.trim().parse::<u16>().ok().filter(|&p| p != 0);
        if host && port.is_none() {
            self.error = Some((Place::Hosting, tf("The port is a number from 1 to 65535 ({port} is the game's own).", &[("port", &ta_net::DEFAULT_PORT)])));
        } else if host && let Some(port) = port {
            match bind_host(port, assets) {
                Ok(mut h) => {
                    self.error = None;
                    h.set_password(Some(&self.host_password));
                    let title = if self.host_title.trim().is_empty() { tf("{name}'s battle", &[("name", &self.name)]) } else { self.host_title.trim().to_string() };
                    self.keep = Some(Keep::Hosted { port, title: self.host_title.trim().to_string() });
                    action = ConnectAction::Lobby(NetLobby::hosting(h, &self.name, assets, &title, &self.rules));
                }
                Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => self.error = Some((Place::Hosting, tf("Port {port} is already in use on this computer (another game hosting?): choose another.", &[("port", &port)]))),
                Err(e) => self.error = Some((Place::Hosting, tf("Could not host on port {port}: {error}", &[("port", &port), ("error", &e)]))),
            }
        }
        if let Some((address, password, from)) = join {
            self.unlocking = None;
            self.connect(address, password, from, assets);
        }
        if std::mem::take(&mut self.restart)
            && let Some((address, password, order)) = self.switch.take()
        {
            return ConnectAction::RestartWithMods { address, password, order };
        }
        action
    }

    /// Coming back to a battle whose connection failed: connecting again (the credential kept
    /// for it lets us in).
    pub fn rejoin(&mut self, address: String, assets: &Assets) {
        let password = self.password.clone();
        self.connect(address, password, Place::Top, assets);
    }

    /// Why the multiplayer page was come back to (the lobby left behind, the command line):
    /// told at its top.
    pub fn tell(&mut self, why: String) {
        self.error = Some((Place::Top, why));
    }

    /// What became of the last try from `place`: connecting (with a way to give up), or why it
    /// could not.
    fn status(&mut self, ui: &mut egui::Ui, place: Place) {
        if let Some(c) = self.connecting.as_ref().filter(|c| c.from == place) {
            ui.add_space(space::S);
            let mut cancel = false;
            ui.horizontal(|ui| {
                let time = ui.input(|i| i.time) as f32;
                let (lamp, _) = ui.allocate_exact_size(vec2(16.0, 24.0), egui::Sense::hover());
                ui.painter().add(ta_ui::metal::lamp(lamp.center(), 4.0, LIVE, 0.4 + 0.6 * (0.5 + 0.5 * (time * 5.0).sin())));
                let room = (ui.available_width() - 130.0).max(80.0);
                let text = RichText::new(tf("CONNECTING TO {address}…", &[("address", &c.address)])).font(strong(13.0)).color(CREAM);
                ui.allocate_ui(vec2(room, 24.0), |ui| ui.add(egui::Label::new(text).truncate()));
                cancel = ui.add(ActionButton::secondary("CANCEL")).clicked();
            });
            if cancel {
                // (The connection, if it comes, is dropped with its thread's message.)
                self.connecting = None;
            }
        } else if let Some((at, why)) = &self.error
            && *at == place
        {
            ui.add_space(if place == Place::Top { 0.0 } else { space::S });
            ui.add(egui::Label::new(RichText::new(why).font(body(13.0)).color(RED)).wrap());
            // (Turned away for other mods, every one of the host's installed here: one click
            // turns them on and comes back.)
            if self.switch.is_some() {
                ui.add_space(space::XS);
                if ui.add(ActionButton::primary("USE THE HOST'S MODS AND RESTART"))
                    .on_hover_text(t("TA Reborn starts again with the host's mods on, in the host's order, and the others off (map packs stay on), and joins this game again"))
                    .clicked()
                {
                    self.restart = true;
                }
            }
            if place == Place::Top {
                ui.add_space(space::S);
            }
        }
    }

    /// The battles hosted on this network, in a well down to `foot`: the radar listening for them,
    /// large while there is none, then small over a row for each.
    fn network_games(&mut self, ui: &mut Ui, assets: &Assets, foot: f32, busy: bool, join: &mut Option<(String, String, Place)>) {
        panel::section(ui, "GAMES ON YOUR NETWORK");
        let games: Option<Vec<Heard>> = self.lan.as_mut().map(|browser| browser.poll().iter().map(|g| (g.address, g.info.clone())).collect());
        self.games(ui, assets, games.as_deref(), foot, busy, join);
    }

    /// The well of [`Self::network_games`], with the `games` heard (none: it cannot listen).
    fn games(&mut self, ui: &mut Ui, assets: &Assets, games: Option<&[Heard]>, foot: f32, busy: bool, join: &mut Option<(String, String, Place)>) {
        let now = ui.input(|i| i.time);
        let found = games.unwrap_or_default();
        self.pings.step(ui.ctx(), found);
        self.heard.retain(|address, _| found.iter().any(|(at, _)| at == address));
        for (address, _) in found {
            self.heard.entry(*address).or_insert(now);
        }
        let (well, _) = ui.allocate_exact_size(vec2(ui.available_width(), (foot - ui.cursor().top()).max(220.0)), Sense::hover());
        ui.painter().add(metal::well(well, INSET));
        let small = motion::glide(ui.ctx(), ui.id().with("mp_found"), if found.is_empty() { 0.0 } else { 1.0 }, 0.55);
        self.listening(ui, well, games.map(|games| (games, small)));
        if found.is_empty() {
            return;
        }
        let rows = Rect::from_min_max(well.min + vec2(6.0, STRIP), well.max - vec2(6.0, 6.0));
        let mut ui = ui.new_child(UiBuilder::new().max_rect(rows));
        ui.set_clip_rect(ui.clip_rect().intersect(well));
        ui.add_enabled_ui(!busy, |ui| {
            let area = egui::ScrollArea::vertical().id_salt("mp_games").max_height(rows.height()).auto_shrink([false, false]);
            ta_ui::scroll::show(ui, area, ta_ui::scroll::Behind::Well, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 6.0;
                for (address, info) in found {
                    let since = self.heard.get(address).copied().unwrap_or(now);
                    let come = if motion::reduced(ui.ctx()) { 1.0 } else { motion::progress(now, since + 0.12, 0.4) };
                    if come < 1.0 {
                        ui.ctx().request_repaint();
                    }
                    let come = motion::out_cubic(come);
                    ui.push_id(address, |ui| {
                        ui.multiply_opacity(come);
                        ui.with_visual_transform(egui::emath::TSTransform::from_translation(vec2(-26.0 * (1.0 - come), 0.0)), |ui| self.game_row(ui, assets, *address, info, join));
                    });
                }
            });
        });
    }

    /// The radar in the games' `well` and its words: in the middle while it finds nothing (dark
    /// when it cannot listen: another program holds the port), gliding (`small`, 0 to 1) to the
    /// strip over the games once it has.
    fn listening(&self, ui: &Ui, well: Rect, games: Option<(&[Heard], f32)>) {
        let ctx = ui.ctx();
        let (found, small) = games.unwrap_or_default();
        let on = motion::glide(ctx, ui.id().with("mp_listening"), if games.is_some() { 1.0 } else { 0.0 }, 0.5);
        let (title, line) = match (games.is_some(), found.len()) {
            (false, _) => (t("NOT LISTENING ON YOUR NETWORK").to_string(), t("Another program holds the network port: join by address.")),
            (true, 0) => (t("SEARCHING YOUR NETWORK…").to_string(), t("A lobby hosted on your network shows up here.")),
            (true, 1) => (t("1 GAME FOUND").to_string(), t("Still listening: another shows up as it is hosted.")),
            (true, n) => (tf("{n} GAMES FOUND", &[("n", &n)]), t("Still listening: another shows up as it is hosted.")),
        };
        let title = w::galley(ui, RichText::new(title).font(strong(14.0)).color(if games.is_some() { TEXT_BRIGHT } else { STEEL }));
        let line = w::galley(ui, RichText::new(line).font(body(13.0)).color(STEEL));
        let words = title.size().y + line.size().y;
        // The scope and its words in the middle of the well; or in the strip at its top.
        let glass = ((well.height() - words - 70.0) / 2.0).clamp(34.0, 124.0);
        let top = well.center().y - (2.0 * glass + 26.0 + words) / 2.0;
        let (r, r_small) = (glass, 19.0);
        let c = motion::lerp(top + glass, well.min.y + STRIP / 2.0, small);
        let c = pos2(motion::lerp(well.center().x, well.min.x + 34.0, small), c);
        let blips: Vec<Blip> = found.iter().map(|(address, _)| Blip::of(address, self.pings.of(address))).collect();
        let sweep = (games.is_some() && !motion::still(ctx)).then(|| radar::sweep_at(ui.input(|i| i.time)));
        radar::scope(ui.painter(), c, motion::lerp(r, r_small, small), on, sweep, &blips);
        let at = |galley: &egui::Galley, y: f32, y_small: f32| {
            let x = motion::lerp(well.center().x - galley.size().x / 2.0, well.min.x + 68.0, small);
            pos2(x, motion::lerp(top + 2.0 * glass + 26.0 + y, well.min.y + STRIP / 2.0 - words / 2.0 + y_small, small))
        };
        let below = title.size().y;
        ui.painter().galley(at(&line, below, below), line.clone(), STEEL);
        ui.painter().galley(at(&title, 0.0, 0.0), title.clone(), STEEL);
        if sweep.is_some() {
            motion::next_frame(ctx, Duration::from_millis(16));
        }
    }

    /// A battle heard on the network: its map's picture; its name, its host and map, its seats (a
    /// lamp for each player in them) and how quick the way there is; what stands in the way of
    /// joining it, and JOIN (a password first, for those that take one).
    fn game_row(&mut self, ui: &mut Ui, assets: &Assets, at: SocketAddr, i: &Announcement, join: &mut Option<(String, String, Place)>) {
        let address = at.to_string();
        // (Another version cannot join; other data can try, to be told which of its mods differ.
        // Maps are not the data: a map pack keeps nobody out.)
        let same_version = i.protocol == ta_net::PROTOCOL;
        let same_data = same_version && i.data_hash == assets.network_hash();
        let entry = assets.maps.iter().find(|m| m.name.eq_ignore_ascii_case(&i.map));
        let map = entry.map_or(i.map.clone(), |m| m.title.clone());
        let (rect, row) = ui.allocate_exact_size(vec2(ui.available_width(), GAME_ROW), Sense::hover());
        let hot = ui.ctx().animate_bool_with_time(row.id.with("hot"), ui.rect_contains_pointer(rect), 0.15);
        ui.painter().add(metal::plate(ui.ctx(), rect, PANEL_HI.lerp_to_gamma(LINE, 0.45 * hot)));
        ui.painter().rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0, LINE.lerp_to_gamma(LIVE_DIM, hot)), StrokeKind::Inside);
        row.on_hover_text(tf("At {address}", &[("address", &address)]));

        // The ground it is fought on (as much of the map's picture as fills its frame), or that we
        // have no copy of it.
        let frame = Rect::from_min_size(rect.min + vec2(7.0, 7.0), vec2(98.0, GAME_ROW - 14.0));
        ui.painter().add(metal::well(frame, INSET));
        match entry.and_then(|m| crate::map_preview::picture_soon(ui.ctx(), assets, &m.name, 120.0)) {
            Some(picture) => {
                ui.painter().image(picture.texture.id(), frame.shrink(1.0), picture.filling(frame.width() / frame.height()), Color32::WHITE);
            }
            None if entry.is_none() => {
                ui.painter().text(frame.center(), egui::Align2::CENTER_CENTER, "?", display(26.0), STEEL_DIM);
                ui.interact(frame, ui.id().with("no map"), Sense::hover()).on_hover_text(t("MAP NOT INSTALLED"));
            }
            None => {}
        }

        // Its buttons at the right, its name and lines in what room is left.
        let left = frame.max.x + 14.0;
        let mut right = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(left, rect.min.y), rect.max - vec2(14.0, 0.0))).layout(Layout::right_to_left(Align::Center)));
        right.spacing_mut().item_spacing.x = 8.0;
        let unlocking = self.unlocking.as_deref() == Some(address.as_str());
        if unlocking {
            // Its password, then in.
            let clicked = right.add(ActionButton::primary("JOIN").min_width(96.0).height(34.0)).clicked();
            let edit = w::field(&mut right, typed(&mut self.password, 130.0).char_limit(64).password(true).hint_text(RichText::new(t("Password")).color(STEEL_DIM)));
            w::name_field(&edit, "Password");
            if std::mem::take(&mut self.ask_password) {
                edit.request_focus();
            }
            if clicked || entered(&right, &edit) {
                *join = Some((address.clone(), self.password.clone(), Place::Network));
            }
        } else if right.add_enabled(same_version, ActionButton::primary("JOIN").min_width(96.0).height(34.0)).clicked() {
            if i.locked {
                self.unlocking = Some(address.clone());
                self.ask_password = true;
            } else {
                *join = Some((address.clone(), String::new(), Place::Network));
            }
        }
        if !same_version {
            w::tag(&mut right, "OTHER VERSION", RED).on_hover_text(t("The host runs another version of TA Reborn: you both need the same one."));
        } else if !same_data {
            w::tag(&mut right, "OTHER MODS OR DATA", RED).on_hover_text(t("The host plays with other mods or game data: JOIN to see which of yours differ."));
        } else if i.open == 0 {
            w::tag(&mut right, "FULL · YOU CAN WATCH", STEEL);
        }
        // (Asked for, the password needs no tag.)
        if i.locked && !unlocking {
            w::tag(&mut right, "PASSWORD", CREAM);
        }

        let room = right.min_rect().left() - 12.0 - left;
        let title = if i.title.trim().is_empty() { tf("{name}'s battle", &[("name", &i.host)]) } else { i.title.clone() };
        let title = w::fitted_galley(ui, |size| RichText::new(&title).font(strong(size)).color(TEXT_BRIGHT), 17.0, room, 0.7);
        let line = w::fitted_galley(ui, |size| RichText::new(tf("{host} · {map}", &[("host", &i.host), ("map", &map)])).font(body(size)).color(STEEL), 13.0, room, 0.85);
        let top = rect.center().y - (title.size().y + line.size().y + 17.0) / 2.0;
        let foot = top + title.size().y + line.size().y;
        let painter = ui.painter().clone();
        painter.galley(pos2(left, top), title, TEXT_BRIGHT);
        painter.galley(pos2(left, foot - line.size().y), line, STEEL);
        // Its seats, a lamp each, lit for those taken; and the way there.
        let seats = i.seats.max(i.players.saturating_add(i.open));
        let y = foot + 9.0;
        let mut x = left + 4.0;
        for k in 0..seats.min(10) {
            painter.add(metal::lamp(pos2(x, y), 3.0, GREEN, if k < i.players { 1.0 } else { 0.0 }));
            x += 11.0;
        }
        let small = |text: String, colour: Color32| painter.layout_no_wrap(text, body(12.0), colour);
        let players = small(tf("{players} of {seats} players", &[("players", &i.players), ("seats", &seats)]), TEXT);
        painter.galley(pos2(x + 2.0, y - players.size().y / 2.0), players.clone(), TEXT);
        x += players.size().x + 18.0;
        if let Some(ms) = self.pings.of(&at)
            && x + 60.0 < left + room.max(170.0)
        {
            let way = Rect::from_min_size(pos2(x, y - 9.0), vec2(64.0, 18.0));
            signal::bars(&painter, way.translate(vec2(0.0, -1.0)), Some(ms));
            let text = small(tf("{ms} ms", &[("ms", &ms)]), STEEL);
            painter.galley(pos2(way.min.x + 20.0, y - text.size().y / 2.0), text, STEEL);
            ui.interact(way, ui.id().with("ping"), Sense::hover()).on_hover_text(tf("{ms} ms to the host and back", &[("ms", &ms)]));
        }
    }

    /// The games joined lately, two to a row: JOIN again, or forget one.
    fn recent_games(&mut self, ui: &mut Ui, join: &mut Option<(String, String, Place)>) {
        if self.recent.is_empty() {
            return;
        }
        panel::section(ui, "RECENT GAMES");
        let mut forget = None;
        let wide = ((ui.available_width() - 8.0) / 2.0).floor();
        for pair in self.recent.chunks(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (address, title) in pair {
                    let (rect, _) = ui.allocate_exact_size(vec2(wide, RECENT_ROW), Sense::hover());
                    ui.painter().add(metal::plate(ui.ctx(), rect, PANEL_HI));
                    ui.painter().rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0, LINE), StrokeKind::Inside);
                    let mut right = ui.new_child(UiBuilder::new().id_salt(address).max_rect(Rect::from_min_max(rect.min, rect.max - vec2(8.0, 0.0))).layout(Layout::right_to_left(Align::Center)));
                    right.spacing_mut().item_spacing.x = 6.0;
                    if w::icon_button(&mut right, w::Glyph::Close, true).on_hover_text(t("Forget this game")).clicked() {
                        forget = Some(address.clone());
                    }
                    if right.add(ActionButton::secondary("JOIN")).on_hover_text(t("Join again (the password under JOIN BY ADDRESS, if it has one)")).clicked() {
                        *join = Some((address.clone(), self.password.clone(), Place::Recent));
                    }
                    // (Its name once its lobby has told it, and where it is.)
                    let left = rect.min.x + 12.0;
                    let room = right.min_rect().left() - 10.0 - left;
                    let named = !title.trim().is_empty();
                    let name = w::fitted_galley(ui, |size| RichText::new(if named { title } else { address }).font(strong(size)).color(TEXT_BRIGHT), 14.0, room, 0.75);
                    let at = w::fitted_galley(ui, |size| RichText::new(address).font(body(size)).color(STEEL_DIM), 12.0, room, 0.75);
                    let tall = name.size().y + if named { at.size().y } else { 0.0 };
                    let top = rect.center().y - tall / 2.0;
                    let below = top + name.size().y;
                    ui.painter().galley(pos2(left, top), name, TEXT_BRIGHT);
                    if named {
                        ui.painter().galley(pos2(left, below), at, STEEL_DIM);
                    }
                }
            });
            ui.add_space(space::XS);
        }
        if let Some(address) = forget {
            self.recent.retain(|(a, _)| *a != address);
            self.keep = Some(Keep::Forget(address));
        }
    }

    /// Who we are to the others: our picture and our name.
    fn who(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            if let Some(profile) = ta_ui::profiles::current(ui.ctx()) {
                ta_ui::profiles::avatar(ui, &profile, 50.0);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(w::caption("YOUR NAME"));
                let width = ui.available_width();
                let name = w::field(ui, typed(&mut self.name, width).char_limit(24)).on_hover_text(t("Your name in the lobby and the battle"));
                w::name_field(&name, "Your name in the lobby and the battle");
            });
        });
    }

    /// Hosting: the battle's name, a password (none: anybody may join), and the address and port
    /// to give to friends.
    fn hosting(&mut self, ui: &mut Ui, host: &mut bool) {
        card_heading(ui, Mark::Mast, ta_ui::i18n::n("HOST A GAME"), ta_ui::i18n::n("Players on your network see your game listed."));
        let caption = caption_column(ui);
        let rest = (ui.available_width() - caption - 8.0).max(120.0);
        let mut enter = false;
        ui.horizontal(|ui| {
            captioned(ui, caption, ta_ui::i18n::n("BATTLE NAME"));
            let hint = tf("{name}'s battle", &[("name", &self.name)]);
            let edit = w::field(ui, typed(&mut self.host_title, rest).char_limit(48).hint_text(RichText::new(hint).color(STEEL_DIM)));
            w::name_field(&edit, "BATTLE NAME");
            enter |= entered(ui, &edit);
        });
        ui.add_space(space::XS);
        ui.horizontal(|ui| {
            captioned(ui, caption, ta_ui::i18n::n("PASSWORD"));
            let edit = hinted(ui, typed(&mut self.host_password, rest).char_limit(64).password(true), rest, t("None: anybody may join"));
            w::name_field(&edit, "PASSWORD");
            enter |= entered(ui, &edit);
        });
        ui.add_space(space::XS);
        // Where we are on this network, the port in its place in the address; and COPY.
        if self.own.as_ref().is_none_or(|(at, _)| at.elapsed() > Duration::from_secs(4)) {
            self.own = Some((Instant::now(), super::local_ip()));
        }
        let ip = self.own.as_ref().and_then(|(_, ip)| *ip);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            captioned(ui, caption + 8.0, ta_ui::i18n::n("YOUR ADDRESS"));
            let (text, colour) = ip.map_or_else(|| (t("No network").to_string(), STEEL_DIM), |ip| (format!("{ip}:"), TEXT_BRIGHT));
            ui.label(RichText::new(text).font(strong(15.0)).color(colour)).on_hover_text(t("This computer's address on your network: the one to give to friends there"));
            ui.add_space(if ip.is_some() { 4.0 } else { 10.0 });
            let edit = w::field(ui, typed(&mut self.port, 62.0).char_limit(5)).on_hover_text(tf("The port the battle is hosted on ({port} is the game's own)", &[("port", &ta_net::DEFAULT_PORT)]));
            w::name_field(&edit, &tf("The port the battle is hosted on ({port} is the game's own)", &[("port", &ta_net::DEFAULT_PORT)]));
            enter |= entered(ui, &edit);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let address = ip.map(|ip| format!("{ip}:{}", self.port.trim()));
                copy_button(ui, address.as_deref(), w::CONTROL_HEIGHT);
            });
        });
        ui.add_space(6.0);
        let port = if self.port.trim().is_empty() { ta_net::DEFAULT_PORT.to_string() } else { self.port.trim().to_string() };
        let hint = tf("Over the internet, friends need your public address: your router's own page shows it, as its WAN address. Let port {port} through router and firewall.", &[("port", &port)]);
        ui.add(egui::Label::new(RichText::new(hint).font(body(12.5)).color(STEEL_DIM)).wrap());
        ui.add_space(space::S);
        *host |= enter | panel::hero_button(ui, "HOST", vec2(ui.available_width(), 40.0), true).clicked();
    }

    /// Joining by address (and the password, if the host set one).
    fn by_address(&mut self, ui: &mut Ui, join: &mut Option<(String, String, Place)>) {
        card_heading(ui, Mark::Link, ta_ui::i18n::n("JOIN BY ADDRESS"), ta_ui::i18n::n("A game over the internet: its host tells you where."));
        let caption = caption_column(ui);
        let rest = (ui.available_width() - caption - 8.0).max(120.0);
        let mut enter = false;
        ui.horizontal(|ui| {
            captioned(ui, caption, ta_ui::i18n::n("ADDRESS"));
            let edit = hinted(ui, typed(&mut self.address, rest), rest, t("host or host:port"));
            w::name_field(&edit, "ADDRESS");
            enter |= entered(ui, &edit);
        });
        ui.add_space(space::XS);
        let ready = !self.address.trim().is_empty();
        ui.horizontal(|ui| {
            captioned(ui, caption, ta_ui::i18n::n("PASSWORD"));
            let button = ActionButton::primary("JOIN").height(w::CONTROL_HEIGHT).min_width(96.0);
            let wide = ActionButton::primary("JOIN").width_in(ui).max(96.0);
            let room = rest - wide - ui.spacing().item_spacing.x;
            let edit = hinted(ui, typed(&mut self.password, room).char_limit(64).password(true), room, t("If the host set one"));
            w::name_field(&edit, "PASSWORD");
            if self.unlocking.is_none() && std::mem::take(&mut self.ask_password) {
                edit.request_focus();
            }
            enter |= entered(ui, &edit);
            if ui.add_enabled(ready, button).clicked() || (enter && ready) {
                *join = Some((self.address.trim().to_string(), self.password.clone(), Place::Address));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(port: u16, host: &str, locked: bool) -> Heard {
        let info = Announcement { protocol: ta_net::PROTOCOL, data_hash: 0, port, host: host.into(), map: "First map".into(), players: 1, open: 1, title: String::new(), seats: 2, locked };
        (SocketAddr::from(([192, 0, 2, 7], port)), info)
    }

    /// The page's games as `form` shows them, with these events; what was asked for, and where text
    /// was drawn.
    fn frame(ctx: &egui::Context, form: &mut ConnectForm, assets: &Assets, games: Option<&[Heard]>, events: Vec<egui::Event>) -> (Option<(String, String, Place)>, Vec<(String, Rect)>) {
        let mut join = None;
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 720.0))), events, focused: true, ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| {
            ui.set_width(720.0);
            form.games(ui, assets, games, 560.0, false, &mut join);
            form.recent_games(ui, &mut join);
        });
        let mut said = Vec::new();
        fn walk(shape: &egui::Shape, said: &mut Vec<(String, Rect)>) {
            match shape {
                egui::Shape::Text(text) => said.push((text.galley.text().to_string(), text.visual_bounding_rect())),
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, said)),
                _ => {}
            }
        }
        for clipped in &out.shapes {
            walk(&clipped.shape, &mut said);
        }
        out.textures_delta.clear();
        (join, said)
    }

    /// The JOIN buttons drawn, from the top and the left (their lettering is struck in layers: one
    /// place each).
    fn joins(said: &[(String, Rect)]) -> Vec<Rect> {
        let mut at: Vec<Rect> = Vec::new();
        for (_, rect) in said.iter().filter(|(text, _)| text == "JOIN") {
            if at.iter().all(|r| r.center().distance(rect.center()) > 8.0) {
                at.push(*rect);
            }
        }
        at.sort_by(|a, b| (a.min.y.round(), a.min.x).partial_cmp(&(b.min.y.round(), b.min.x)).unwrap());
        at
    }

    fn click(at: egui::Pos2) -> [Vec<egui::Event>; 2] {
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        [vec![egui::Event::PointerMoved(at), button(true)], vec![button(false)]]
    }

    /// The games heard are listed, each with its host, map and seats, and joined at a click: one
    /// that takes a password asks for it first. None heard: the radar says that it searches; the
    /// port taken: that it cannot.
    #[test]
    fn the_games_found_are_listed_and_joined() {
        let assets = crate::menu::test_assets();
        let ctx = egui::Context::default();
        ta_ui::theme::install(&ctx);
        motion::set_reduced(&ctx, true);
        let mut form = ConnectForm::default();
        let says = |said: &[(String, Rect)], words: &str| said.iter().any(|(text, _)| text.contains(words));
        let (_, said) = frame(&ctx, &mut form, &assets, Some(&[]), Vec::new());
        assert!(says(&said, "SEARCHING YOUR NETWORK"));
        let (_, said) = frame(&ctx, &mut form, &assets, None, Vec::new());
        assert!(says(&said, "NOT LISTENING"));
        // (Nobody is asked how far they are: these addresses are nobody's.)
        let games = [heard(7890, "Ann", false), heard(7891, "Bo", true)];
        for (address, _) in &games {
            form.pings.heard.insert(*address, Ping { ms: Some(23), asked: Instant::now(), coming: None });
        }
        frame(&ctx, &mut form, &assets, Some(&games), Vec::new());
        let (join, said) = frame(&ctx, &mut form, &assets, Some(&games), Vec::new());
        assert!(join.is_none() && says(&said, "2 GAMES FOUND") && says(&said, "Ann's battle") && says(&said, "Bo · First map") && says(&said, "1 of 2 players") && says(&said, "23 ms"), "{said:?}");
        let &[first, second] = joins(&said).as_slice() else { panic!("a JOIN for each: {said:?}") };
        let (first, second) = (first.center(), second.center());
        assert!(second.y > first.y + GAME_ROW * 0.9);
        let [down, up] = click(first);
        frame(&ctx, &mut form, &assets, Some(&games), down);
        assert_eq!(frame(&ctx, &mut form, &assets, Some(&games), up).0, Some((games[0].0.to_string(), String::new(), Place::Network)));
        // The locked one: its password first, then in.
        let [down, up] = click(second);
        frame(&ctx, &mut form, &assets, Some(&games), down);
        assert!(frame(&ctx, &mut form, &assets, Some(&games), up).0.is_none());
        assert_eq!(form.unlocking, Some(games[1].0.to_string()));
        frame(&ctx, &mut form, &assets, Some(&games), Vec::new());
        frame(&ctx, &mut form, &assets, Some(&games), vec![egui::Event::Text("open".into())]);
        let [down, up] = click(second);
        frame(&ctx, &mut form, &assets, Some(&games), down);
        assert_eq!(frame(&ctx, &mut form, &assets, Some(&games), up).0, Some((games[1].0.to_string(), "open".into(), Place::Network)));
    }

    /// The games joined lately are two to a row, by name where their lobby told it; joined again or
    /// forgotten at a click.
    #[test]
    fn a_game_joined_lately_is_joined_again_or_forgotten() {
        let assets = crate::menu::test_assets();
        let ctx = egui::Context::default();
        ta_ui::theme::install(&ctx);
        motion::set_reduced(&ctx, true);
        let mut form = ConnectForm { recent: vec![("198.51.100.4:7890".into(), "Friday night".into()), ("198.51.100.9".into(), String::new())], ..Default::default() };
        frame(&ctx, &mut form, &assets, Some(&[]), Vec::new());
        let (_, said) = frame(&ctx, &mut form, &assets, Some(&[]), Vec::new());
        let named = |words: &str| said.iter().find(|(text, _)| text == words).map(|(_, rect)| *rect).unwrap_or_else(|| panic!("{words} is not on the page"));
        assert!((named("Friday night").min.y - named("198.51.100.9").min.y).abs() < 14.0 && named("Friday night").max.x < named("198.51.100.9").min.x, "side by side");
        let &[first, second] = joins(&said).as_slice() else { panic!("a JOIN for each: {said:?}") };
        let [down, up] = click(second.center());
        frame(&ctx, &mut form, &assets, Some(&[]), down);
        assert_eq!(frame(&ctx, &mut form, &assets, Some(&[]), up).0, Some(("198.51.100.9".into(), String::new(), Place::Recent)));
        let [down, up] = click(pos2(first.max.x + 34.0, first.center().y));
        frame(&ctx, &mut form, &assets, Some(&[]), down);
        frame(&ctx, &mut form, &assets, Some(&[]), up);
        assert_eq!(form.recent, [("198.51.100.9".to_string(), String::new())]);
        assert!(matches!(&form.keep, Some(Keep::Forget(address)) if address == "198.51.100.4:7890"));
    }

    /// A game is kept to come back to wherever it was joined from. (One from the network's list was not:
    /// its battle begun, the network hears of it no more, and a player whose game had stopped in it had
    /// neither its address nor the name they had been in it under.)
    #[test]
    fn a_game_joined_from_the_networks_list_is_kept_to_come_back_to() {
        let assets = crate::menu::test_assets();
        for (from, typed) in [(Place::Address, true), (Place::Recent, true), (Place::Network, false)] {
            let host = ta_net::Host::bind(0, 7).unwrap();
            let at = SocketAddr::from(([127, 0, 0, 1], host.port));
            let (done, result) = mpsc::channel();
            assert!(done.send(Ok((Client::connect(at, "Guest", 7).unwrap(), reconnect::Key::new(at, 7, "Guest")))).is_ok());
            // (Not listening: the network's port may be another's.)
            let mut form = ConnectForm { lan_tried: true, connecting: Some(Connecting { address: at.to_string(), from, result }), ..Default::default() };
            let mut joined = false;
            egui::Context::default().run_ui(Default::default(), |ui| joined |= matches!(form.draw(ui, &assets), ConnectAction::Lobby(_))).drop_without_applying_deltas();
            assert!(joined, "joined from {from:?}");
            assert!(matches!(&form.keep, Some(Keep::Joined { address, typed: t }) if *address == at.to_string() && *t == typed), "joined from {from:?}, it is not kept");
        }
    }

    /// The time an answer takes is measured from the connection alone: the one listening hears a
    /// caller who hangs up at once, saying nothing.
    #[test]
    fn a_ping_is_a_call_hung_up_at_once() {
        let host = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let ctx = egui::Context::default();
        let ms = ask(&ctx, host.local_addr().unwrap()).unwrap().recv_timeout(crate::PATIENCE).unwrap();
        assert!(ms.is_some_and(|ms| ms >= 1));
        let (mut caller, _) = host.accept().unwrap();
        caller.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        assert_eq!(std::io::Read::read(&mut caller, &mut [0u8; 8]).unwrap_or(0), 0, "nothing said, hung up");
    }
}
