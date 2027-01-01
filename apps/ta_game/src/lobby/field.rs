//! The lobby's battlefield: the map on its sand table, every player's start a pin with their picture
//! on it, framed in their colour, allies' joined; the map's name and what it is; the battle's rules
//! in brief; and, the host's, the battle's name and the address others reach it at. The map takes
//! what all that leaves of the column. The countdown stands over the table.

use std::sync::Arc;

use egui::{Align, Align2, Color32, CornerRadius, Id, Layout, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, UiBuilder, Vec2, pos2, vec2};
use ta_net::{MapStatus, SlotKind};
use ta_ui::i18n::{n, of_map, t, td, tf, upper};
use ta_ui::widgets::{self as w, ActionButton};
use ta_ui::{metal, motion, panel};

use super::page::View;
use super::{NetLobby, Role};
use crate::hud::UnitPic;
use crate::palette::team_color;
use crate::setup::{Controller, SlotSetup};
use crate::theme::*;

/// A player's head on their pin: half its width.
const HEAD: f32 = 13.0;
/// The least the map is tall.
const LOW: f32 = 150.0;
/// How tall the plates of the rules and the mutators are.
const RULES: f32 = 50.0;
/// The lobby to its dialog of the rules.
const LOBBY: &str = "lobby";

impl NetLobby {
    /// The battlefield's column, from its heading down to `foot`.
    pub(super) fn field(&mut self, ui: &mut Ui, v: &mut View, foot: f32) {
        ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
        let ctx = ui.ctx().clone();
        let heading = ui.cursor().top();
        panel::section(ui, "BATTLEFIELD");
        if v.host && !v.counting {
            self.map_tools(ui, v, heading);
        }
        // The map as large as the column, less what goes under it (measured last frame), and no
        // taller than its shape has a use for.
        let across = ui.available_width();
        let entry = v.assets.maps.iter().find(|m| m.name == self.state.map);
        let aspect = entry.and_then(|m| crate::map_preview::picture(&ctx, v.assets, &m.name, across - 10.0)).map_or(1.45, |p| p.aspect());
        let below = v.fit.part(&ctx, "below the map", 170.0);
        let free = foot - ui.cursor().top() - below;
        let tall = free.clamp(LOW, crate::sand_table::height_for(across, aspect).max(LOW)).floor();
        let (frame, _) = ui.allocate_exact_size(vec2(across, tall), Sense::hover());
        self.table(ui, v, frame);
        let under = ui.cursor().top();
        ui.add_space(2.0);
        w::fitted_title(ui, &self.map_title(v.assets), 24.0, TEXT_BRIGHT);
        // A guest without the host's map is told so, and what it takes: their own copy of it
        // (the same as the host's) or another map.
        let own = if v.host { MapStatus::Ready } else { self.state.map_status_of(self.me) };
        let missing = match own {
            MapStatus::Missing => Some(t("You do not have this map: the battle cannot start until you have it (its map pack, on in the launcher) or the host chooses another.")),
            MapStatus::Other => Some(t("Your copy of this map is not the host's version: the battle cannot start until you have the host's, or the host chooses another map.")),
            MapStatus::Ready | MapStatus::Checking => None,
        };
        if let Some(m) = entry {
            let facts = tf("{planet} · {size} · UP TO {n} PLAYERS", &[("planet", &upper(td(&m.planet))), ("size", &m.size), ("n", &m.start_positions)]);
            let facts = w::fitted_galley(ui, |size| RichText::new(&facts).font(strong(size)).color(CREAM), 11.0, across, 0.8);
            ui.add(egui::Label::new(facts));
        }
        if let Some(why) = missing {
            ui.add(egui::Label::new(RichText::new(why).font(body(12.5)).color(RED)).wrap());
        }
        // The room the map could not take, for what is only told where there is some: how others
        // reach the battle from the internet, and what is said of the map; the rest over the rules,
        // which stand at the foot.
        let mut spare = (free - tall).max(0.0);
        let kept = spare;
        let gap = ui.spacing().item_spacing.y;
        let internet = self.internet(v).map(|words| ui.painter().layout(words, body(12.0), STEEL_DIM, across));
        let internet = internet.filter(|words| words.size().y + gap <= spare);
        if let Some(words) = &internet {
            spare -= words.size().y + gap;
        }
        if let Some(m) = entry.filter(|m| !m.description.is_empty()) {
            const LINE: f32 = 16.0;
            let rows = ((spare - gap - 6.0) / LINE).floor().min(5.0);
            if rows >= 1.0 {
                let told = of_map(&m.description);
                let mut words = egui::text::LayoutJob::simple(told.clone(), body(12.5), TEXT, across);
                (words.wrap.max_rows, words.wrap.overflow_character) = (rows as usize, Some('…'));
                let words = ui.painter().layout_job(words);
                if words.size().y + gap <= spare {
                    spare -= words.size().y + gap;
                    ui.add(egui::Label::new(words)).on_hover_text(told);
                }
            }
        }
        ui.add_space(spare + 6.0);
        self.rule_plates(ui, v, across);
        ui.add_space(2.0);
        if v.host {
            self.sharing(ui, v, internet);
        }
        v.fit.measured(&ctx, "below the map", 170.0, ui.cursor().top() - under - kept);
    }

    /// The rules and the mutators, a plate each side by side, which say what is not as it usually is: pressed, for their
    /// dialog, the host's to change and everyone's to read.
    fn rule_plates(&mut self, ui: &mut Ui, v: &View, across: f32) {
        use crate::menu::rules::{self, Tab};
        let (row, _) = ui.allocate_exact_size(vec2(across, RULES), Sense::hover());
        let half = ((across - 8.0) / 2.0).floor();
        let (left, right) = (Rect::from_min_size(row.min, vec2(half, RULES)), Rect::from_min_max(pos2(row.max.x - half, row.min.y), row.max));
        let editable = v.host && !v.counting;
        let rules = rules::rules_plate(ui, left, &self.state.rules, &self.usual, editable);
        let mutators = rules::mutators_plate(ui, right, &self.state.rules.mutators, v.assets.mods.presets(&v.assets.vfs), editable);
        for (pressed, tab) in [(rules, Tab::Rules), (mutators, Tab::Mutators)] {
            if pressed {
                rules::turn_to(ui.ctx(), LOBBY, tab);
                self.rules_open = true;
            }
        }
    }

    /// On the heading's line, at the right: the host's way to another map, and one at random.
    fn map_tools(&mut self, ui: &mut Ui, v: &mut View, top: f32) {
        let row = Rect::from_min_max(pos2(ui.max_rect().left(), top - 3.0), pos2(ui.max_rect().right(), top + 21.0));
        let mut tools = ui.new_child(UiBuilder::new().id_salt("mp_map_tools").max_rect(row).layout(Layout::right_to_left(Align::Center)));
        (tools.spacing_mut().item_spacing.x, tools.spacing_mut().interact_size.y) = (6.0, 24.0);
        let change = tools.add(ActionButton::secondary("CHANGE").height(24.0)).on_hover_text(t("Choose another battlefield"));
        // (For a gamepad a lobby opens here while it can't be started, not on its way out.)
        if !self.can_start(v) {
            ta_ui::pad::main_control(&change);
        }
        if change.clicked() {
            self.choosing = Some(crate::map_dialog::Choosing::of(&self.state.map));
        }
        let more = v.assets.selectable_maps.len() > 1;
        if w::glyph_button(&mut tools, w::Glyph::Shuffle, vec2(28.0, 24.0), w::Tone::Secondary, more).on_hover_text(t("A map at random, with room for these players")).clicked()
            && let Some(map) = self.random_map(v.assets, &self.state.map.clone())
        {
            self.state.map = map;
            v.changed = true;
        }
    }

    /// The map in `frame` with everyone's start on it, or the well it would lie in, saying it is not
    /// here; the countdown over it.
    fn table(&mut self, ui: &mut Ui, v: &mut View, frame: Rect) {
        let name = self.state.map.clone();
        match crate::sand_table::show(ui, v.assets, "lobby", &name, frame) {
            Some(placed) => self.pins(ui, v, &placed),
            None => {
                let painter = ui.painter_at(frame);
                empty_table(&painter, frame);
                // (A map we have no copy of: said on the table it would stand on.)
                if !name.is_empty() && !v.assets.maps.iter().any(|m| m.name == name) {
                    let title = w::fitted_galley(ui, |size| RichText::new(self.map_title(v.assets)).font(display(size)), 26.0, frame.width() - 40.0, 0.5);
                    let c = frame.center();
                    let at = pos2(c.x - title.size().x / 2.0, c.y - title.size().y);
                    metal::embossed(&painter, at, title, STEEL);
                    painter.text(c + vec2(0.0, 5.0), Align2::CENTER_TOP, t("MAP NOT INSTALLED"), strong(13.0), RED);
                }
            }
        }
        if let Some(n) = self.state.countdown {
            let gone = motion::clamp01((ui.input(|i| i.time) - self.spoken_at) as f32);
            count_over(ui, frame.shrink(5.0), n, gone);
            motion::next_frame(ui.ctx(), std::time::Duration::ZERO);
        }
    }

    /// Everyone's start pinned on the map as the battle will deal them, allies' joined; the free ones
    /// marked. (Random starts are dealt as it begins: each a question.)
    fn pins(&mut self, ui: &mut Ui, v: &mut View, placed: &crate::map_preview::Placed) {
        let Some(m) = v.assets.maps.iter().find(|m| m.name == self.state.map) else { return };
        let random = self.state.rules.random_starts;
        // Only the starts the map offers players (some define spares), and only the seats that play,
        // in their order.
        let spots: Vec<(f32, f32)> = crate::setup::start_spots(v.assets, &m.name).into_iter().take(m.start_positions).collect();
        let playing: Vec<usize> = (0..self.state.slots.len().min(v.max)).filter(|&i| self.state.slots[i].kind.plays()).collect();
        let mut seats: Vec<SlotSetup> = playing
            .iter()
            .enumerate()
            .map(|(k, &i)| SlotSetup { side: String::new(), color: self.state.slots[i].color, controller: Controller::Human, start: k, team: self.state.slots[i].team, name: String::new() })
            .collect();
        if !random && !seats.is_empty() {
            crate::setup::assign_starts(&mut seats, v.max, 0, false, &crate::setup::start_spots(v.assets, &m.name));
        }
        let holder = |start: usize| (!random).then(|| seats.iter().position(|s| s.start == start).map(|k| playing[k])).flatten();
        let at: Vec<Pos2> = spots.iter().map(|&(x, z)| placed.marker_at(x, z, HEAD + 3.0)).collect();
        let painter = ui.painter().clone();
        if !random {
            let mut teams: Vec<u8> = seats.iter().map(|s| s.team).collect();
            teams.sort_unstable();
            teams.dedup();
            for team in teams {
                let points: Vec<Pos2> = seats.iter().filter(|s| s.team == team).filter_map(|s| at.get(s.start).copied()).collect();
                for (a, b) in crate::menu::spanning_tree(&points) {
                    painter.extend(Shape::dashed_line(&[points[a], points[b]], Stroke::new(1.5, Color32::from_rgba_unmultiplied(226, 222, 182, 120)), 5.0, 4.0));
                }
            }
        }
        // (Those further off first, each over the pins behind it.)
        let mut order: Vec<usize> = (0..at.len()).collect();
        order.sort_by(|&a, &b| at[a].y.total_cmp(&at[b].y));
        let (mut pointed, mut mine) = (false, None);
        for start in order {
            let (p, (x, z)) = (at[start], spots[start]);
            let seat = holder(start);
            let response = ui.interact(Rect::from_center_size(p, Vec2::splat(2.0 * HEAD + 6.0)), Id::new(("mp_start", start)), Sense::hover());
            pointed |= response.hovered();
            match seat {
                Some(i) => {
                    let slot = &self.state.slots[i];
                    let colour = team_color(slot.color);
                    let lit = response.hovered() || v.hot == Some(i);
                    if response.hovered() {
                        v.hot_now = Some(i);
                    }
                    placed.pin(&painter, x, z, HEAD + 3.0, colour);
                    head(&painter, p, colour, v.faces.get(i).copied().flatten(), i + 1, lit);
                    if matches!(&slot.kind, SlotKind::Human { peer, .. } if *peer == self.me) {
                        mine = Some(start);
                    }
                    let who = match &slot.kind {
                        SlotKind::Human { name, .. } => name.clone(),
                        SlotKind::ModAi { name, .. } => ta_ui::i18n::td(name).to_string(),
                        _ => t(crate::setup::REBORN_AI).to_string(),
                    };
                    let side = v.sides.iter().find(|s| s.key == slot.side).map_or(slot.side.clone(), |s| s.label.clone());
                    let words = [tf("Player {n}: {who}", &[("n", &(i + 1)), ("who", &who)]), tf("{side} · {level}", &[("side", &side), ("level", &tf("Team {n}", &[("n", &(slot.team + 1))]))])];
                    response.on_hover_text(words.join("\n"));
                }
                None if random => {
                    placed.pin(&painter, x, z, HEAD + 3.0, Color32::from_gray(120));
                    crate::menu::marker(&painter, p, Color32::from_gray(58), "?", response.hovered(), false);
                    response.on_hover_text(t("Random starts: each player is dealt one as the battle begins."));
                }
                None => {
                    placed.pin(&painter, x, z, HEAD + 3.0, STEEL);
                    crate::menu::free_marker(&painter, p, response.hovered());
                    response.on_hover_text(t("A free start"));
                }
            }
        }
        if let Some(mine) = mine {
            crate::menu::you_label(&painter, &at, mine, HEAD + 1.0, painter.clip_rect());
        }
        if !pointed {
            placed.hint(ui, "lobby_picture", "");
        }
    }

    /// The host's: the battle's name to give, and where others reach it (`internet`: from outside
    /// this network, in full).
    fn sharing(&mut self, ui: &mut Ui, v: &View, internet: Option<Arc<egui::Galley>>) {
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = 26.0;
            ui.label(w::caption("BATTLE NAME"));
            let edit = egui::TextEdit::singleline(&mut self.state.title).char_limit(48).desired_width(ui.available_width()).margin(egui::Margin::symmetric(9, 4));
            let field = ui.add_enabled_ui(!v.counting, |ui| w::field(ui, edit)).inner;
            w::name_field(&field, "BATTLE NAME");
            // (It goes out once typed: when the field is left.)
            if field.lost_focus() {
                self.name_battle();
            }
        });
        let Some(address) = self.address.clone() else { return };
        let told = self.internet(v).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = 26.0;
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                super::connect::copy_button(ui, Some(&address), 26.0);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let words = RichText::new(tf("On your network: {address}", &[("address", &address)])).font(strong(12.5)).color(TEXT);
                    ui.add(egui::Label::new(words).truncate()).on_hover_text(told);
                });
            });
        });
        if let Some(words) = internet {
            ui.add(egui::Label::new(words));
        }
        if matches!(&self.role, Some(Role::Host(h)) if h.locked()) {
            ui.add(egui::Label::new(RichText::new(t("Players need the battle's password to join.")).font(body(12.0)).color(WARN)).wrap());
        }
    }

    /// How players reach the battle from outside this network (the host's, once it knows its
    /// address on its own).
    fn internet(&self, v: &View) -> Option<String> {
        let Some(Role::Host(h)) = self.role.as_ref().filter(|_| v.host && self.address.is_some()) else { return None };
        Some(tf("From the internet: your public address, with port {port} let through your router and firewall", &[("port", &h.port)]))
    }

    /// The battle's rules in full, while their dialog is open: the host's to change until the
    /// countdown, everyone's to read. (The host's mutators reach everyone as they are, whichever
    /// preset set them.)
    pub(super) fn rules_shown(&mut self, ctx: &egui::Context, v: &mut View) {
        if !self.rules_open {
            return;
        }
        let editable = v.host && !v.counting;
        let subtitle = if editable { n("HOW THIS BATTLE IS FOUGHT") } else { n("SET BY THE HOST") };
        let (changed, closed) = crate::menu::rules::rules_dialog(ctx, LOBBY, subtitle, &mut self.state.rules, &self.usual, editable, v.assets);
        v.changed |= changed;
        self.rules_open = !closed;
    }
}

/// A player's head on the map: their picture (`picture`) in a frame of their colour, the number of
/// their seat on its corner; without a picture, the number on a plate of their colour, as on SKIRMISH's
/// map. `lit`: pointed at, here or on their plate.
fn head(painter: &egui::Painter, p: Pos2, colour: Color32, picture: Option<UnitPic>, number: usize, lit: bool) {
    let Some(picture) = picture else { return crate::menu::marker(painter, p, colour, &number.to_string(), lit, false) };
    let face = Rect::from_center_size(p, Vec2::splat(2.0 * HEAD - 2.0));
    painter.rect_filled(face.expand(3.5).translate(vec2(0.0, 1.5)), 0.0, Color32::from_black_alpha(110));
    if lit {
        painter.rect_filled(face.expand(5.0), 0.0, CREAM);
    }
    painter.rect_filled(face.expand(3.0), 0.0, Color32::from_rgb(12, 12, 11));
    painter.rect_filled(face.expand(2.0), 0.0, colour);
    // (A Commander's portrait has a clear ground.)
    painter.rect_filled(face, 0.0, Color32::from_rgb(46, 50, 54));
    painter.image(picture.id, face, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    let at = face.right_top() + vec2(-0.5, 0.5);
    crate::map_preview::plate(painter, at, 6.0, colour);
    painter.text(at, Align2::CENTER_CENTER, number.to_string(), strong(9.5), crate::map_preview::numeral_on(colour));
}

/// The table without a map on it: a dark well, the survey's lines faint in it.
fn empty_table(painter: &egui::Painter, frame: Rect) {
    let rect = frame.shrink(5.0);
    painter.add(metal::well(rect, INSET));
    let step = 28.0;
    let line = Stroke::new(1.0, Color32::from_white_alpha(9));
    let across = (rect.width() / step / 2.0) as i32;
    let down = (rect.height() / step / 2.0) as i32;
    for k in -across..=across {
        painter.vline(rect.center().x + k as f32 * step, rect.y_range().shrink(2.0), line);
    }
    for k in -down..=down {
        painter.hline(rect.x_range().shrink(2.0), rect.center().y + k as f32 * step, line);
    }
    painter.add(metal::bezel(painter.ctx(), rect, 4.0, true));
}

/// The countdown over the map in `rect`: its light down, the seconds left (`left`) in a ring that
/// runs out with each (`gone`, 0 to 1, of this one). With reduced motion the ring stands whole.
fn count_over(ui: &Ui, rect: Rect, left: u8, gone: f32) {
    let still = motion::reduced(ui.ctx());
    let painter = ui.painter_at(rect);
    let (c, r) = (rect.center(), (rect.height() * 0.32).clamp(38.0, 74.0));
    painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(105));
    w::soft_glow(&painter, c, r * 0.5, r * 2.0, Color32::from_black_alpha(150));
    painter.circle(c, r, Color32::from_rgba_unmultiplied(14, 12, 8, 150), Stroke::new(5.0, Color32::from_black_alpha(170)));
    painter.circle_stroke(c, r, Stroke::new(3.0, LIVE_DIM.gamma_multiply(0.55)));
    let from = if still { 0.0 } else { gone };
    let arc: Vec<Pos2> = (0..=72)
        .map(|k| {
            let a = (from + (1.0 - from) * k as f32 / 72.0) * std::f32::consts::TAU;
            c + vec2(a.sin(), -a.cos()) * r
        })
        .collect();
    painter.add(Shape::line(arc, Stroke::new(3.5, LIVE_BRIGHT)));
    // (The number by the middle of its figures, not of its line.)
    let words = painter.layout_no_wrap(left.to_string(), display((r * 1.25).round()), CREAM_BRIGHT);
    let (top, foot) = metal::cap_band(&words);
    metal::embossed(&painter, pos2(c.x - words.size().x / 2.0, c.y - (top + foot) / 2.0), words, CREAM_BRIGHT);
}
