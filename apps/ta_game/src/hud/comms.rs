//! The enemy Commanders' transmissions. A computer player's line comes in on a card at the top
//! left of the battlefield: the speaker's Commander on a little screen (scan lines, the static
//! of a link being made, a glitch now and then), their name and title, the words typed out as
//! they speak, their voice's trace under them. While they "type" the card shows the link being
//! established; one card at a time, the next waiting its turn. The lines stay on the chat (its
//! history); the card is how they arrive. The ENEMY TRANSMISSIONS setting turned off takes the
//! computer players' cards off the screen at once ([`Hud::hush_transmissions`]); a scenario's
//! story comes in all the same. A mod's side may have a card of its own: another picture, light,
//! frame and heading (`[TRANSMISSION]` in its side data, `ta_data::transmission`).

use std::collections::{HashMap, VecDeque};

use egui::{Color32, Pos2, Rect, Shape, Stroke, StrokeKind, TextureHandle, TextureId, Vec2 as EVec2, pos2, vec2};
use ta_data::{TransmissionDef, transmission};
use ta_ui::i18n::{t, td};
use ta_vfs::Vfs;

use super::{Hud};
use crate::chat::ChatLine;
use crate::game::Game;
use crate::theme::*;

/// Characters a second the words come up at.
const TYPING: f64 = 42.0;
/// Seconds a card stays once its words are up: at the least, and a little more for each
/// character (to read them); less when another waits.
const HOLD: f64 = 2.8;
const PER_CHAR: f64 = 0.045;
const HOLD_BUSY: f64 = 1.4;
/// Seconds of static as a link comes up, to slide in and out, and the longest a link waits
/// for its words.
const LINK: f64 = 0.45;
const SLIDE: f64 = 0.28;
const WAIT: f64 = 6.0;
/// The card's widest, its padding, and its screen.
const WIDTH: f32 = 400.0;
/// Between the battlefield's left edge and the card.
const BESIDE: f32 = 14.0;
const PAD: f32 = 10.0;
const SCREEN: f32 = 88.0;
/// How far a side's own frame reaches out round its screen.
const ROUND: f32 = 8.0;

/// The transmissions: those waiting, the card shown, and the mods' pictures shown on them so far, by
/// their paths (none for one that does not read).
#[derive(Default)]
pub(super) struct Comms {
    queue: VecDeque<ChatLine>,
    shown: Option<Shown>,
    pictures: HashMap<String, Option<TextureHandle>>,
}

/// How a card looks: what its screen shows, and the part of it; the light it is lit in; a frame of a
/// side's own over the screen; its heading.
struct Look<'a> {
    picture: Option<(TextureId, Rect)>,
    colour: Color32,
    frame: Option<TextureId>,
    heading: &'a str,
}

/// The card shown: whose (player, name, title), its words (none while the link is made), when
/// it came up and when its words begin (the interface's clock), and whether it is a computer
/// player's (`ChatLine::persona`; a link being made always is).
struct Shown {
    player: u8,
    name: String,
    title: &'static str,
    words: Option<String>,
    began: f64,
    speaks: f64,
    persona: bool,
    /// What its screen shows, where the line says (`ChatLine::picture`).
    picture: String,
}

impl Shown {
    /// When its words are all up, and when it goes (its hold, `busy` when another waits).
    fn typed(&self) -> f64 {
        self.speaks + self.words.as_ref().map_or(0.0, |w| w.chars().count() as f64 / TYPING)
    }

    fn leaves(&self, busy: bool) -> f64 {
        let chars = self.words.as_ref().map_or(0, |w| w.chars().count()) as f64;
        self.typed() + if busy { HOLD_BUSY } else { HOLD + chars * PER_CHAR }
    }
}

impl Comms {
    /// The computer players' transmissions go, waiting or shown (a scenario's stay).
    fn hush(&mut self) {
        self.queue.retain(|line| !line.persona);
        if self.shown.as_ref().is_some_and(|s| s.persona) {
            self.shown = None;
        }
    }

    /// The picture `path` of the game's files, as a texture: read the once.
    fn picture(&mut self, ctx: &egui::Context, vfs: &Vfs, path: &str) -> Option<TextureHandle> {
        self.pictures
            .entry(path.to_string())
            .or_insert_with(|| {
                let image = vfs.read(path).map_err(|e| e.to_string()).and_then(|bytes| transmission::decode(path, bytes));
                let image = image.map_err(|e| log::warn!("a transmission's picture, {path}: {e}")).ok()?;
                let pixels = egui::ColorImage::from_rgba_premultiplied([image.width() as usize, image.height() as usize], image.as_raw());
                Some(ctx.load_texture(format!("transmission-{path}"), pixels, egui::TextureOptions::LINEAR))
            })
            .clone()
    }
}

impl Hud {
    /// The ENEMY TRANSMISSIONS setting turned off: the computer players' cards leave the screen
    /// now, the one shown and those waiting (their lines stay in the chat's history).
    pub fn hush_transmissions(&mut self) {
        self.comms.hush();
    }

    /// The card of the transmission of the moment (see the module's notes), and the next one
    /// when its time is up.
    pub(super) fn comms(&mut self, ctx: &egui::Context, vfs: &Vfs, game: &mut Game) {
        let now = ctx.input(|i| i.time);
        self.comms.queue.extend(std::mem::take(&mut game.transmissions));
        let typing = game.chatter.as_ref().map(|c| c.typing(game.game_secs())).unwrap_or_default();
        let busy = !self.comms.queue.is_empty();
        let still = ta_ui::motion::still(ctx);
        // The card shown goes when its time is up (a link that never brought words, after a
        // while).
        if let Some(s) = &self.comms.shown {
            let over = match &s.words {
                Some(_) => now >= s.leaves(busy) + SLIDE,
                None => now - s.began >= WAIT && !typing.iter().any(|t| t.player == s.player),
            };
            if over {
                self.comms.shown = None;
            }
        }
        // Words that have come: on the link made for them, else on a card of their own.
        let linking = self.comms.shown.as_ref().is_some_and(|s| s.words.is_none());
        if (self.comms.shown.is_none() || linking) && let Some(line) = self.comms.queue.pop_front() {
            let player = line.player.unwrap_or(0);
            match self.comms.shown.as_mut().filter(|s| s.player == player) {
                Some(s) => {
                    s.words = Some(line.text);
                    s.speaks = now.max(s.began + LINK);
                    s.persona = line.persona;
                    s.picture = line.picture;
                }
                None => {
                    self.comms.shown = Some(Shown { player, name: line.from, title: line.title.unwrap_or(""), words: Some(line.text), began: now, speaks: now + LINK, persona: line.persona, picture: line.picture });
                }
            }
        }
        // Someone "typing": the link comes up.
        if self.comms.shown.is_none() && let Some(t) = typing.first() {
            self.comms.shown = Some(Shown { player: t.player, name: t.name.clone(), title: t.title, words: None, began: now, speaks: now + LINK, persona: true, picture: String::new() });
        }
        let Some((player, picture)) = self.comms.shown.as_ref().map(|s| (s.player, s.picture.clone())) else { return };
        let side = game.sim.players.get(player as usize).map(|p| p.side.clone()).unwrap_or_default();
        let own = crate::setup::resolve_side(&game.sim.data, &side).1.and_then(|s| s.transmission.clone()).unwrap_or_default();
        let look = self.card_look(ctx, vfs, game, player, &picture, &own);
        let Some(shown) = &self.comms.shown else { return };
        ctx.request_repaint();
        // Where: the top left of the battlefield, under a goals or lesson panel up in that
        // corner (as laid out last frame).
        let free = self.free_view(ctx);
        let width = width_in(free.width());
        let top = ["scenario_goals", "conquest_goals", "tutorial", "ceasefire"]
            .iter()
            .filter_map(|id| ctx.memory(|m| m.area_rect(egui::Id::new(*id))))
            .filter(|r| r.min.x < free.left() + width && r.max.y > free.top())
            .map(|r| r.max.y + 10.0)
            .fold(free.top() + 12.0, f32::max);
        let enter = ((now - shown.began) / SLIDE).clamp(0.0, 1.0) as f32;
        let leave = match &shown.words {
            Some(_) => ((shown.leaves(busy) + SLIDE - now) / SLIDE).clamp(0.0, 1.0) as f32,
            None => 1.0,
        };
        let ease = 1.0 - (1.0 - enter).powi(3);
        let slide = if still { 0.0 } else { (1.0 - ease) * (width + 30.0) + (1.0 - leave) * 24.0 };
        let opacity = if still { enter.min(leave) } else { leave.min(0.35 + 0.65 * ease) };
        let at = pos2(free.left() + BESIDE - slide, top);
        let side = side.to_uppercase();
        egui::Area::new(egui::Id::new("transmission")).order(egui::Order::Middle).fixed_pos(at).interactable(false).show(ctx, |ui| {
            ui.set_width(width);
            ui.multiply_opacity(opacity);
            card(ui, shown, width, now, still, &look, &side);
        });
    }

    /// How a card of `player`'s looks: the line's own picture (`picture`) before their side's, and that
    /// before their Commander's; their side's light, frame and heading (`own`), else their colour and the
    /// interface's.
    fn card_look<'a>(&mut self, ctx: &egui::Context, vfs: &Vfs, game: &Game, player: u8, picture: &str, own: &'a TransmissionDef) -> Look<'a> {
        let mut shown = None;
        for wanted in [picture, own.picture.as_str()].into_iter().filter(|p| !p.is_empty()) {
            if shown.is_some() {
                break;
            }
            shown = if transmission::is_file(wanted) {
                self.comms.picture(ctx, vfs, wanted).map(|t| (t.id(), square_of(t.size_vec2())))
            } else {
                game.sim.types.id(&wanted.to_ascii_uppercase()).and_then(|id| self.unit_pic_of(ctx, vfs, game, id, SCREEN, player)).map(shoulders)
            };
        }
        let picture = shown.or_else(|| self.portrait(ctx, vfs, game, player, SCREEN).map(shoulders));
        let frame = (!own.frame.is_empty()).then(|| self.comms.picture(ctx, vfs, &own.frame)).flatten().map(|t| t.id());
        let colour = match own.color {
            Some(rgb) => {
                let [r, g, b] = rgb.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
                Color32::from_rgb(r, g, b)
            }
            None => game.sim.players.get(player as usize).map_or(pal().accent, |p| crate::palette::team_color(p.color)),
        };
        Look { picture, colour, frame, heading: if own.heading.is_empty() { t("INCOMING TRANSMISSION") } else { td(&own.heading) } }
    }
}

/// A unit's picture on a card's screen: a portrait from the shoulders up; TA's own picture whole.
fn shoulders(pic: super::UnitPic) -> (TextureId, Rect) {
    (pic.id, if pic.portrait { Rect::from_min_max(pos2(0.12, 0.02), pos2(0.88, 0.78)) } else { Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)) })
}

/// The middle of a picture of `size` that fills the screen, which is square.
fn square_of(size: EVec2) -> Rect {
    let short = size.x.min(size.y).max(1.0);
    Rect::from_center_size(pos2(0.5, 0.5), vec2(short / size.x.max(1.0), short / size.y.max(1.0)))
}

/// How wide a transmission's card is in a battlefield `free` points wide, and how far into it that reaches.
fn width_in(free: f32) -> f32 {
    WIDTH.min(free - 2.0 * BESIDE).max(260.0)
}

pub(super) fn reach(free: f32) -> f32 {
    BESIDE + width_in(free)
}

/// The card: plate, screen, header, name and title, the words typed so far, the voice's trace.
fn card(ui: &mut egui::Ui, shown: &Shown, width: f32, now: f64, still: bool, look: &Look, side: &str) {
    let colour = look.colour;
    let readable = colour.lerp_to_gamma(Color32::WHITE, 0.38);
    let text_x = PAD + 4.0 + SCREEN + 12.0;
    let text_w = width - text_x - PAD;
    let painter = ui.painter().clone();
    // The words in full lay out the card (it does not grow as they come); those up so far.
    let words = shown.words.clone().unwrap_or_default();
    let full = painter.layout(if words.is_empty() { " ".to_string() } else { words.clone() }, body(14.0), pal().button_text, text_w);
    let shown_chars = if still { usize::MAX } else { ((now - shown.speaks).max(0.0) * TYPING) as usize };
    let typing = shown.words.is_some() && !still && now >= shown.speaks && now < shown.typed();
    let linking = shown.words.is_none() || now < shown.speaks;
    let typed: String = words.chars().take(shown_chars).collect();
    // (A side's own heading may be long: it ends short of the lamp.)
    let header = painter.layout(look.heading.to_string(), strong(10.5), pal().accent, text_w - 14.0);
    let name = painter.layout(shown.name.clone(), strong(19.0), readable, text_w);
    let title = [t(shown.title), side].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ");
    let title = painter.layout(title, strong(10.5), pal().steel, text_w);
    const TRACE: f32 = 12.0;
    let text_h = header.size().y + 3.0 + name.size().y + title.size().y + 6.0 + full.size().y + 6.0 + TRACE;
    let height = (SCREEN + 2.0 * PAD).max(text_h + 2.0 * PAD);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
    // The plate: its shadow, metal, the speaker's colour down its edge.
    painter.add(Shape::rect_filled(rect.translate(vec2(0.0, 4.0)).expand(2.0), 0.0, Color32::from_black_alpha(100)));
    painter.add(ta_ui::metal::plate(ui.ctx(), rect, pal().panel));
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, colour.gamma_multiply(0.5)), StrokeKind::Inside);
    painter.rect_filled(Rect::from_min_size(rect.min + vec2(0.0, 6.0), vec2(4.0, rect.height() - 12.0)), 0.0, colour);
    let screen = Rect::from_min_size(rect.min + vec2(PAD + 4.0, PAD), vec2(SCREEN, SCREEN));
    self::screen(&painter, screen, now, still, look, linking, typing);
    // The words' side.
    let x = rect.min.x + text_x;
    let mut y = rect.min.y + PAD;
    painter.galley(pos2(x, y), header.clone(), pal().accent);
    // A lamp at the header's end: red while the link is made, green as they speak.
    let blink = still || (now * 2.0).fract() < 0.6;
    let lamp = pos2(rect.max.x - PAD - 4.0, y + header.size().y / 2.0);
    painter.add(ta_ui::metal::lamp(lamp, 3.0, if linking { pal().bad } else { pal().good }, if blink { 1.0 } else { 0.25 }));
    y += header.size().y + 3.0;
    painter.galley(pos2(x, y), name.clone(), readable);
    y += name.size().y;
    painter.galley(pos2(x, y), title.clone(), pal().steel);
    y += title.size().y + 6.0;
    let typed_galley = painter.layout(typed.clone(), body(14.0), pal().button_text, text_w);
    painter.galley(pos2(x, y), typed_galley.clone(), pal().button_text);
    // A cursor at the words' end while they come (and while the link is made).
    if (typing || linking) && (now * 3.0).fract() < 0.6 {
        let end = typed_galley.rect.max;
        let last_line = typed_galley.rows.last().map_or(Rect::from_min_size(Pos2::ZERO, vec2(0.0, 16.0)), |r| r.rect());
        let cx = x + if typed.is_empty() { 0.0 } else { last_line.max.x + 2.0 };
        let cy = y + if typed.is_empty() { 0.0 } else { end.y - last_line.height() };
        painter.rect_filled(Rect::from_min_size(pos2(cx, cy + 2.0), vec2(7.0, last_line.height().max(14.0) - 4.0)), 0.0, pal().button_text.gamma_multiply(0.8));
    }
    // The voice's trace along the foot: alive while they speak.
    let trace = Rect::from_min_size(pos2(x, rect.max.y - PAD - TRACE), vec2(text_w, TRACE));
    voice_trace(&painter, trace, now, typing, colour);
}

/// The little screen: the Commander, lit in the speaker's colour, under scan lines and the
/// refresh's passing band; static while the link is made; a glitch now and then; the signal's
/// bars; brackets at its corners, or a side's own frame over it all.
fn screen(painter: &egui::Painter, rect: Rect, now: f64, still: bool, look: &Look, linking: bool, typing: bool) {
    let colour = look.colour;
    let p = painter.with_clip_rect(rect);
    p.add(ta_ui::metal::vgrad(rect, colour.lerp_to_gamma(Color32::BLACK, 0.72), Color32::from_rgb(4, 8, 10)));
    let flicker = if still { 1.0 } else { 0.9 + 0.1 * ((now * 23.0).sin() * (now * 7.3).sin()) as f32 };
    let tint = Color32::WHITE.lerp_to_gamma(colour, 0.2).gamma_multiply(flicker);
    if let Some((picture, uv)) = look.picture {
        p.image(picture, rect.shrink(2.0), uv, tint);
        // A glitch: a slice of the picture thrown aside for a moment, now and then.
        let cycle = (now / 3.7).fract();
        if !still && !linking && cycle < 0.03 {
            let k = (now * 50.0) as u64;
            let band = 0.25 + (hash(k) % 50) as f32 / 100.0;
            let slice = Rect::from_min_max(pos2(rect.min.x, rect.min.y + rect.height() * band), pos2(rect.max.x, rect.min.y + rect.height() * (band + 0.08)));
            let suv = Rect::from_min_max(pos2(uv.min.x, uv.min.y + uv.height() * band), pos2(uv.max.x, uv.min.y + uv.height() * (band + 0.08)));
            let dx = if hash(k + 1).is_multiple_of(2) { 4.0 } else { -4.0 };
            p.image(picture, slice.translate(vec2(dx, 0.0)), suv, tint.gamma_multiply(0.9));
        }
    }
    // Scan lines, and the band of the refresh passing down.
    let mut y = rect.min.y + 1.0;
    while y < rect.max.y {
        p.hline(rect.x_range(), y + 0.5, Stroke::new(1.0, Color32::from_black_alpha(55)));
        y += 3.0;
    }
    if !still {
        let band_y = rect.min.y + ((now * 0.55).fract() as f32) * (rect.height() + 20.0) - 10.0;
        p.add(ta_ui::metal::vgrad(Rect::from_min_max(pos2(rect.min.x, band_y), pos2(rect.max.x, band_y + 10.0)), Color32::from_white_alpha(0), Color32::from_white_alpha(16)));
    }
    // Static: the link being made, and as the words begin.
    if !still && linking {
        let k = (now * 30.0) as u64;
        for i in 0..90u64 {
            let h = hash(k * 131 + i);
            let (sx, sy) = ((h % 1000) as f32 / 1000.0, ((h >> 10) % 1000) as f32 / 1000.0);
            let w = 1.0 + ((h >> 20) % 4) as f32;
            let a = 40 + ((h >> 24) % 140) as u8;
            p.rect_filled(Rect::from_min_size(pos2(rect.min.x + sx * rect.width(), rect.min.y + sy * rect.height()), vec2(w, 1.5)), 0.0, Color32::from_white_alpha(a));
        }
    }
    // The edges darkened, as on a tube.
    for (i, a) in [(0.0, 120u8), (1.0, 80), (2.0, 40)] {
        p.rect_stroke(rect.shrink(i), 0.0, Stroke::new(1.0, Color32::from_black_alpha(a)), StrokeKind::Inside);
    }
    // The signal: four bars, climbing while the link is made.
    let lit = if linking && !still { 1 + ((now * 5.0) as usize % 4) } else { 4 };
    for k in 0..4 {
        let h = 3.0 + k as f32 * 2.0;
        let r = Rect::from_min_max(pos2(rect.max.x - 18.0 + k as f32 * 3.5, rect.min.y + 13.0 - h), pos2(rect.max.x - 16.0 + k as f32 * 3.5, rect.min.y + 13.0));
        p.rect_filled(r, 0.0, if k < lit { colour.lerp_to_gamma(Color32::WHITE, 0.3) } else { Color32::from_white_alpha(30) });
    }
    // A pulse at the foot while they speak.
    if typing && !still {
        p.rect_filled(Rect::from_min_size(pos2(rect.min.x + 5.0, rect.max.y - 8.0), vec2(4.0, 4.0)), 0.0, pal().good.gamma_multiply(if (now * 4.0).fract() < 0.5 { 1.0 } else { 0.3 }));
    }
    // A side's own frame, or brackets at the corners and a thin one.
    if let Some(frame) = look.frame {
        painter.image(frame, rect.expand(ROUND), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        return;
    }
    let c = colour.lerp_to_gamma(Color32::WHITE, 0.25);
    let l = 10.0;
    for (corner, dx, dy) in [(rect.left_top(), 1.0, 1.0), (rect.right_top(), -1.0, 1.0), (rect.left_bottom(), 1.0, -1.0), (rect.right_bottom(), -1.0, -1.0)] {
        let o = corner + vec2(dx * 2.0, dy * 2.0);
        painter.line_segment([o, o + vec2(dx * l, 0.0)], Stroke::new(1.5, c));
        painter.line_segment([o, o + vec2(0.0, dy * l)], Stroke::new(1.5, c));
    }
    painter.rect_stroke(rect.expand(1.0), 0.0, Stroke::new(1.0, ta_ui::metal::STEEL_EDGE), StrokeKind::Outside);
}

/// The voice's trace: bars that rise and fall while the words come, a flat line otherwise.
fn voice_trace(painter: &egui::Painter, rect: Rect, now: f64, speaking: bool, colour: Color32) {
    let bars = ((rect.width() + 2.0) / 5.0) as usize;
    let mid = rect.center().y;
    for i in 0..bars {
        let x = rect.min.x + i as f32 * 5.0;
        let h = if speaking {
            let a = (now * 11.0 + i as f64 * 0.7).sin() * (now * 4.3 + i as f64 * 1.9).sin();
            let b = (now * 17.0 + i as f64 * 0.31).sin();
            (1.5 + (a.abs() * 0.75 + b.abs() * 0.25) as f32 * (rect.height() - 2.0)).min(rect.height())
        } else {
            1.5
        };
        painter.rect_filled(Rect::from_center_size(pos2(x + 1.5, mid), EVec2::new(3.0, h)), 0.0, colour.lerp_to_gamma(Color32::WHITE, 0.2).gamma_multiply(if speaking { 0.9 } else { 0.35 }));
    }
}

fn hash(mut x: u64) -> u64 {
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    x ^ (x >> 33)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(words: Option<&str>) -> Shown {
        Shown { player: 1, name: "Cortex Theta".into(), title: "MACHINE INTELLIGENCE", words: words.map(str::to_string), began: 10.0, speaks: 10.0 + LINK, persona: true, picture: String::new() }
    }

    /// A picture wider or higher than it is broad shows its middle, as broad as the screen is high.
    #[test]
    fn a_picture_fills_the_screen_with_its_middle() {
        assert_eq!(square_of(vec2(64.0, 64.0)), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)));
        assert_eq!(square_of(vec2(400.0, 100.0)), Rect::from_min_max(pos2(0.375, 0.0), pos2(0.625, 1.0)));
        assert_eq!(square_of(vec2(50.0, 100.0)), Rect::from_min_max(pos2(0.0, 0.25), pos2(1.0, 0.75)));
    }

    /// The words take their time to come and stay long enough to read, less with another
    /// waiting.
    #[test]
    fn a_card_stays_as_long_as_its_words_need() {
        let short = shown(Some("Target acquired."));
        let long = shown(Some("Contact established. Probability of your survival: declining."));
        assert!(long.typed() > short.typed() && long.leaves(false) > short.leaves(false));
        assert!(short.leaves(true) < short.leaves(false));
        assert!(short.leaves(false) - short.began >= LINK + HOLD);
        assert_eq!(shown(None).typed(), shown(None).speaks);
    }

    /// Turned off, the computer players' transmissions leave the screen at once, shown or
    /// waiting, links being made too; a scenario's story stays.
    #[test]
    fn hushed_the_computer_players_cards_go_and_a_scenarios_stay() {
        let taunt = || ChatLine::persona("Cortex Theta".into(), "MACHINE INTELLIGENCE", "Resistance is futile.".into(), 1);
        let story = || ChatLine::transmission("Arm Command".into(), "", "Hold the ridge.".into(), 0);
        let mut comms = Comms { queue: [taunt(), story(), taunt()].into_iter().collect(), shown: Some(shown(Some("Target acquired."))), pictures: Default::default() };
        comms.hush();
        assert!(comms.shown.is_none(), "the card shown goes");
        assert_eq!(comms.queue.iter().map(|l| l.from.as_str()).collect::<Vec<_>>(), ["Arm Command"], "the story waits its turn");
        // A link being made is a computer player's; a scenario's card shown stays.
        let mut comms = Comms { queue: Default::default(), shown: Some(shown(None)), pictures: Default::default() };
        comms.hush();
        assert!(comms.shown.is_none());
        let mut comms = Comms { queue: Default::default(), shown: Some(Shown { persona: false, ..shown(Some("Hold the ridge.")) }), pictures: Default::default() };
        comms.hush();
        assert!(comms.shown.is_some());
    }
}
