//! The chosen unit's screen at the foot of the battle's column (`column.rs`): who is selected, on lit glass in a steel frame.
//!
//! * One kind of unit: its portrait, with no ground of its own, and at the foot its name, how many, and what it is doing; its
//!   rank's stars in one corner, the information page's key in the other.
//! * Several kinds: a picture of each with its count (a click keeps only that kind, Shift+click drops it), and how many
//!   units they are together.
//!
//! What builds has its queue in a strip over the screen, and what carries its cargo ([`Hud::queue_strip`]). The selection's
//! figures stand in the bar along the battlefield's foot (`foot.rs`).

use std::sync::Arc;

use egui::{Align2, Color32, Galley, Pos2, Rect, pos2, vec2};
use ta_sim::{UnitId, UnitType};
use ta_ui::i18n::{n, t, tf, upper};
use ta_ui::metal;
use ta_ui::steel::{self, Works};
use ta_vfs::Vfs;

use super::card::on_duty;
use super::column::framed_glass;
use super::deck::{SelectionSummary, activity, key_button, star};
use super::{Hud, frame, pic_frame, unit_facts};
use crate::game::Game;
use crate::hud_icons::{family_size_of, lettering};
use crate::hud_skin;
use crate::theme::*;

/// What stands on the glass keeps so far from its edges.
const PAD: f32 = 7.0;
/// The name's letters at the most and the least, and those of what the unit is doing.
const NAME: (f32, f32) = (14.0, 9.5);
const DOING: (f32, f32) = (11.0, 9.0);

impl Hud {
    /// The chosen unit's screen over `rect`, its frame with it.
    pub(super) fn chosen_screen(&mut self, ui: &mut egui::Ui, rect: Rect, vfs: &Vfs, game: &mut Game) {
        let ctx = ui.ctx().clone();
        let of = self.selection_now(&ctx, game);
        let glass = framed_glass(rect);
        let mut works = Works::new(&ctx, frame::FRAMES);
        if !works.of(rect).own_pane(steel::frame_path(rect, frame::FRAMES)) {
            works.lit_glass(glass, pal().panel_hi, pal().panel);
        }
        ui.painter().add(works.done());
        let mut inside = ui.new_child(egui::UiBuilder::new().id_salt("chosen unit").max_rect(glass));
        inside.set_clip_rect(glass.intersect(ui.clip_rect()));
        match of.kinds.len() {
            0 => {}
            1 => self.one_kind(&mut inside, glass, &ctx, vfs, game, &of),
            _ => self.many_kinds(&mut inside, glass, &ctx, vfs, game, &of),
        }
        let mut works = Works::new(&ctx, frame::FRAMES);
        works.of(rect).shade_inside(glass, 5.0, 0.5);
        works.frame(rect);
        ui.painter().add(works.done());
    }

    /// One kind of unit: its portrait in the middle, its name and how many at the foot, with what it is doing under them.
    fn one_kind(&mut self, ui: &mut egui::Ui, glass: Rect, ctx: &egui::Context, vfs: &Vfs, game: &mut Game, of: &SelectionSummary) {
        let Some(u) = game.selection.iter().find_map(|&id| game.sim.unit(id)) else { return };
        let types = game.sim.types.clone();
        let (first, owner, ty) = (u.id, u.owner, types.get(u.type_id));
        let alone = of.many == 1;
        let name = crate::chat::unit_label(&game.sim, ty.id);
        let title = if alone { upper(&name) } else { tf("{name} × {n}", &[("name", &upper(&name)), ("n", &of.many)]) };
        let doing = if alone {
            // (That a building with nothing to give it but a stop stands idle is no news.)
            Some(activity(game, u)).filter(|(text, _)| ty.locomotion != ta_sim::Locomotion::Static || ty.is_builder || ty.is_factory || text != t("Idle"))
        } else {
            on_duty(of).map(|text| (text, pal().live))
        };
        let (words, whole) = foot_words(ui, glass, &title, doing);
        // The portrait, as large as the glass lets it be over the words: a model fills the middle of its picture, so that
        // may reach behind them. (A picture with a ground of its own stands clear of them, framed.)
        let over = glass.with_max_y(words.top());
        let clear = (glass.height() - 0.62 * words.height()).min(glass.width() - 2.0 * PAD).floor();
        let pic = self.unit_pic_of(ctx, vfs, game, ty.id, clear, owner);
        let place = match &pic {
            Some(pic) if pic.portrait => Rect::from_min_size(pos2((glass.center().x - clear / 2.0).round(), glass.top()), vec2(clear, clear)),
            _ => {
                let side = (over.height() - PAD).floor();
                Rect::from_min_size(pos2((glass.center().x - side / 2.0).round(), glass.top() + PAD - 1.0), vec2(side, side))
            }
        };
        if let Some(pic) = &pic {
            ui.painter().image(pic.id, place, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
            if !pic.portrait {
                ui.painter().add(pic_frame(place, false));
            }
        }
        // What the kind is good for, on the pointer.
        let facts = unit_facts(&game.sim, ty);
        if !facts.is_empty() {
            ui.interact(place.intersect(over), ui.id().with("portrait"), egui::Sense::hover()).on_hover_text(facts.join("\n"));
        }
        draw_words(ui, words, whole);
        // Its rank in the corner, and the information page's key in the other.
        if let Some(u) = game.sim.unit(first).filter(|u| alone && u.kills > 0) {
            let rank = u.rank().min(3);
            for i in 0..3u8 {
                let lit = i < rank;
                star(ui.painter(), glass.min + vec2(12.0 + 12.0 * f32::from(i), 12.0), 5.0, if lit { pal().accent_bright } else { Color32::from_black_alpha(110) }, if lit { pal().accent_dim } else { pal().steel_dim });
            }
            let title = t([n("Recruit"), n("Veteran"), n("Hardened"), n("Elite")][usize::from(rank)]);
            let line = if u.kills == 1 { tf("{rank}  ·  1 kill", &[("rank", &title)]) } else { tf("{rank}  ·  {n} kills", &[("rank", &title), ("n", &u.kills)]) };
            ui.interact(Rect::from_min_size(glass.min + vec2(4.0, 4.0), vec2(40.0, 16.0)), ui.id().with("rank"), egui::Sense::hover()).on_hover_text(line);
        }
        info_key(ui, glass.right_top() + vec2(-6.0, 4.0), game, ty, alone.then_some(first));
    }

    /// Several kinds of unit: a picture of each, and how many they are together at the foot.
    fn many_kinds(&mut self, ui: &mut egui::Ui, glass: Rect, ctx: &egui::Context, vfs: &Vfs, game: &mut Game, of: &SelectionSummary) {
        let Some(owner) = game.selection.iter().find_map(|&id| game.sim.unit(id)).map(|u| u.owner) else { return };
        let (words, whole) = foot_words(ui, glass, &upper(&tf("{n} units", &[("n", &of.many)])), None);
        let room = Rect::from_min_max(glass.min + vec2(PAD, PAD - 1.0), pos2(glass.right() - PAD, words.top() - 2.0));
        self.kinds(ui, ctx, vfs, game, of, room, false, owner);
        draw_words(ui, words, whole);
    }

    /// Whether the selection has a strip for its queue over the screen: one kind that builds, or a transport, that the
    /// player may look into (whether or not there is anything in it: nothing moves as that comes and goes).
    pub(super) fn has_queue(&self, game: &Game, of: &SelectionSummary) -> bool {
        let &[(kind, many)] = &of.kinds[..] else { return false };
        let ty = game.sim.types.get(kind);
        let owner = game.selection.iter().find_map(|&id| game.sim.unit(id)).map(|u| u.owner);
        owner.is_some_and(|owner| game.may_inspect(owner)) && (ty.is_factory || many == 1 && (ty.is_builder || ty.transport_capacity > 0))
    }

    /// What a factory or a constructor has still to build, or a transport carries, in a dark slot over `rect`; with nothing
    /// in it, what it is for.
    pub(super) fn queue_strip(&mut self, ui: &mut egui::Ui, rect: Rect, vfs: &Vfs, game: &mut Game) {
        let ctx = ui.ctx().clone();
        let of = self.selection_now(&ctx, game);
        let Some(u) = game.selection.iter().find_map(|&id| game.sim.unit(id)) else { return };
        let types = game.sim.types.clone();
        let (first, owner, ty) = (u.id, u.owner, types.get(u.type_id));
        let cargo: Vec<usize> = u.cargo.iter().filter_map(|&id| game.sim.unit(id)).map(|c| c.type_id).collect();
        ui.painter().add(metal::well(rect, pal().inset));
        let room = rect.shrink(2.0);
        let builds = ty.is_factory || ty.is_builder;
        if let Some(queue) = self.queue_of(game, ty, first, of.many, 1) {
            self.queued(ui, &ctx, vfs, game, &queue, room, room.height(), first, owner);
        } else if !builds && !cargo.is_empty() {
            self.cargo(ui, &ctx, vfs, game, &cargo, room, owner);
        } else {
            let words = match (ty.is_factory, builds) {
                (true, _) => t("QUEUE").to_string(),
                (_, true) => t("BUILD QUEUE").to_string(),
                _ => upper(&tf("Cargo: {n} of {room}", &[("n", &cargo.len()), ("room", &ty.transport_capacity)])),
            };
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, words, strong(10.5), pal().steel_dim.gamma_multiply(0.7));
        }
    }
}

/// The words at the screen's foot: the lines, and what of them is on the pointer whole.
struct Words {
    title: Arc<Galley>,
    doing: Option<(Arc<Galley>, Color32)>,
    whole: String,
}

/// `title` and what the unit is `doing` (in which colour) laid out for the foot of `glass`, each on one line in letters as
/// large as it has the room for; and the place they take there.
fn foot_words(ui: &egui::Ui, glass: Rect, title: &str, doing: Option<(String, Color32)>) -> (Rect, Words) {
    let room = glass.width() - 2.0 * PAD;
    let line = |text: &str, (most, least): (f32, f32), colour: Color32| -> Arc<Galley> {
        let size = family_size_of(ui.painter(), [(text, room)], most, least);
        let whole = lettering(ui.painter(), text, size, room, colour);
        if whole.rows.len() == 1 {
            return whole;
        }
        // (Too long even so: as much of it as fits.)
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), strong(size), colour);
        (job.wrap.max_width, job.wrap.max_rows, job.wrap.break_anywhere) = (room, 1, true);
        ui.painter().layout_job(job)
    };
    let mut whole = title.to_string();
    let title = line(title, NAME, hud_skin::name_ink());
    let doing = doing.map(|(text, colour)| {
        whole = format!("{whole}\n{text}");
        (line(&text, DOING, colour), colour)
    });
    let tall = title.size().y + doing.as_ref().map_or(0.0, |(galley, _)| galley.size().y);
    let rect = Rect::from_min_max(pos2(glass.left() + PAD, (glass.bottom() - 4.0 - tall).round()), pos2(glass.right() - PAD, glass.bottom() - 4.0));
    (rect, Words { title, doing, whole })
}

/// The words over the screen's foot, on a shade that keeps them apart from the picture behind.
fn draw_words(ui: &mut egui::Ui, rect: Rect, words: Words) {
    let shade = Rect::from_min_max(pos2(rect.left() - PAD, rect.top() - 6.0), pos2(rect.right() + PAD, rect.bottom() + 4.0));
    ui.painter().add(metal::vgrad(shade, Color32::TRANSPARENT, Color32::from_black_alpha(170)));
    let under = rect.top() + words.title.size().y;
    metal::embossed(ui.painter(), rect.min, words.title, hud_skin::name_ink());
    if let Some((doing, colour)) = words.doing {
        metal::outlined(ui.painter(), pos2(rect.left(), under), doing, colour);
    }
    ui.interact(rect, ui.id().with("chosen words"), egui::Sense::hover()).on_hover_text(words.whole);
}

/// The information page's key at the screen's corner (`at`, its top right): a click opens the page
/// on what is selected.
fn info_key(ui: &mut egui::Ui, at: Pos2, game: &mut Game, ty: &UnitType, unit: Option<UnitId>) {
    let key = game.keys.text_or("help", "?");
    let corner = Rect::from_min_max(pos2(at.x - 90.0, at.y), pos2(at.x, at.y + 17.0));
    let resp = ui
        .scope_builder(egui::UiBuilder::new().max_rect(corner).id_salt("information").layout(egui::Layout::right_to_left(egui::Align::Min)), |ui| key_button(ui, &key))
        .inner
        .on_hover_text(t("Information on the selected unit (with none, the controls reference)"));
    if resp.clicked() {
        game.unit_info = Some(crate::game::UnitInfo { type_id: ty.id, unit });
    }
}
