//! The companion screen's events: the battle's notices newest first, a line each (cut short, the
//! whole of it on the pointer), in their tone's colour, the interface's routine word dimmed;
//! LOOK on those that happened somewhere. Switches over them keep the fighting, the economy or the
//! allies alone; the list scrolls.

use egui::{Color32, Rect, RichText, Sense, pos2, vec2};
use ta_ui::i18n::{n, t};

use super::layout::{Plate, Want};
use crate::battle_history::{Entry, Topic, ink};
use crate::game::{Game, Tone};
use crate::theme::*;

/// An event's line, and the switches' row.
const ROW: f32 = 22.0;
const SWITCHES: f32 = 24.0;
/// The seconds an event is fresh for (its time lit).
const FRESH: u64 = 10;

/// Which events the list keeps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Filter {
    #[default]
    All,
    Combat,
    Economy,
    Allies,
}

impl Filter {
    const ALL: [(Filter, &'static str, &'static str); 4] = [
        (Filter::All, n("ALL"), n("Every event")),
        (Filter::Combat, n("COMBAT"), n("Attacks, alarms, waves and missiles")),
        (Filter::Economy, n("ECONOMY"), n("Stores run dry, resources sent and received")),
        (Filter::Allies, n("ALLIES"), n("Your allies' signals, gifts and fate")),
    ];

    /// Whether an event about `topic` is kept.
    pub(super) fn keeps(self, topic: Topic) -> bool {
        match self {
            Filter::All => true,
            Filter::Combat => matches!(topic, Topic::Combat | Topic::Alarm),
            Filter::Economy => topic == Topic::Economy,
            Filter::Allies => topic == Topic::Allies,
        }
    }
}

/// What the events' plate would hold: a few lines at the least, more where there is room.
pub(super) fn want() -> Want {
    Want::new(Plate::Events, 26.0 + SWITCHES + 4.0 * (ROW + 2.0), 26.0 + SWITCHES + 9.0 * (ROW + 2.0), true)
}

/// The switches' room in the heading's row of a wide and low plate (under a wide map), and how wide
/// and how low a plate is that has them there.
const BESIDE: f32 = 300.0;
const WIDE: (f32, f32) = (460.0, 160.0);

/// The events' plate (see the module's notes); `filter` its switches' (a click changes it).
pub(super) fn events(ui: &mut egui::Ui, game: &mut Game, filter: &mut Filter) {
    let seam = if ui.available_width() >= WIDE.0 && ui.available_height() < WIDE.1 {
        // (The heading and its switches in one row: every line under them counts.)
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), SWITCHES - 4.0), Sense::hover());
        switches(ui, row.with_min_x(row.right() - BESIDE), filter);
        crate::hud::deck::section_seam(ui, row.with_max_x(row.right() - BESIDE - 8.0), "EVENTS")
    } else {
        let seam = crate::hud::deck::section(ui, "EVENTS");
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), SWITCHES - 4.0), Sense::hover());
        switches(ui, row, filter);
        ui.add_space(4.0);
        seam
    };
    let kept: Vec<&Entry> = game.event_history.entries().rev().filter(|e| filter.keeps(e.topic)).collect();
    if kept.is_empty() {
        let none = if *filter == Filter::All { t("Nothing yet.") } else { t("Nothing of this kind yet.") };
        ui.label(RichText::new(none).font(body(12.5)).color(pal().steel_dim));
        return;
    }
    let now = game.sim.tick;
    let mut look = None;
    ui.spacing_mut().item_spacing.y = 2.0;
    let tall = super::whole_rows(ui.available_height(), kept.len(), ROW, 2.0);
    let shown = egui::ScrollArea::vertical().id_salt(("companion_events", *filter as u8)).max_height(tall).auto_shrink([false, false]).show_rows(ui, ROW, kept.len(), |ui, range| {
        let width = ui.available_width();
        for entry in &kept[range] {
            if line(ui, entry, now, width) {
                look = entry.link;
            }
        }
    });
    super::more_below(ui, seam, &shown, ROW + 2.0);
    if let Some(link) = look {
        game.follow(link);
    }
}

/// The switches across `rect`, as wide as they share it; the one shown lit.
fn switches(ui: &mut egui::Ui, rect: Rect, filter: &mut Filter) {
    let width = rect.width();
    let words: Vec<f32> = Filter::ALL.iter().map(|&(_, label, _)| ui.painter().layout_no_wrap(t(label).to_string(), strong(10.0), Color32::WHITE).size().x).collect();
    let widths = switch_widths(&words, width, 3.0);
    let mut x = rect.left();
    for (k, (choice, label, tip)) in Filter::ALL.into_iter().enumerate() {
        // (The last as far as the row's end.)
        let w = if k + 1 == widths.len() { rect.right() - x } else { widths[k] };
        let r = Rect::from_min_size(pos2(x, rect.top()), vec2(w, rect.height()));
        x += w + 3.0;
        let on = *filter == choice;
        let response = ui.interact(r, ui.id().with(("event_filter", k)), Sense::click());
        let hot = if response.hovered() { 1.0 } else { 0.0 };
        ui.painter().add(ta_ui::metal::slab(ui.ctx(), r, ta_ui::metal::Slab::Steel, hot, on || response.is_pointer_button_down_on()));
        let colour = if on { pal().accent_bright } else { ta_ui::metal::Slab::Steel.text(hot) };
        let galley = switch_word(ui.painter(), t(label), r.width() - 6.0, colour);
        ta_ui::metal::slab_text(&ui.painter().with_clip_rect(r.shrink(1.0)), r.center(), galley, true, colour, on);
        if response.on_hover_text(t(tip)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !on {
            *filter = choice;
            ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
        }
    }
}

/// The switches' widths across `width` points, `gap` between them (`words`: each one's word's
/// width at 10 points): equal where every word fits its share, else each as wide as its word
/// (a long translation's taking room from a short one's), all made narrower alike to fit.
fn switch_widths(words: &[f32], width: f32, gap: f32) -> Vec<f32> {
    let n = words.len().max(1) as f32;
    let room = width - gap * (n - 1.0);
    let equal = (room / n).floor();
    if words.iter().all(|&w| w + 6.0 <= equal) {
        return vec![equal; words.len()];
    }
    let wanted: f32 = words.iter().map(|w| w + 10.0).sum();
    words.iter().map(|w| ((w + 10.0) * room / wanted.max(1.0)).floor()).collect()
}

/// The lettering's size for a switch's word `wide` points wide at 10 points in `room` points: 10,
/// or smaller as far as 8 where a long translation needs it.
fn switch_size(wide: f32, room: f32) -> f32 {
    if wide <= room { 10.0 } else { (10.0 * room / wide.max(1.0)).max(8.0) }
}

/// A switch's word in `room` points ([`switch_size`]), cut short only past the smallest; never
/// broken over two lines (in a narrow column, German's ÖKONOMIE read "ÖKONOMI" over "E").
fn switch_word(painter: &egui::Painter, text: &str, room: f32, colour: Color32) -> std::sync::Arc<egui::Galley> {
    let wide = painter.layout_no_wrap(text.to_string(), strong(10.0), colour).size().x;
    super::one_line(painter, text.to_string(), strong(switch_size(wide, room)), colour, room)
}

/// An event's line, `width` wide: its time (lit while fresh), its tone's mark, what it said on one
/// line in its tone's colour (the whole of it on the pointer), how often it came, and LOOK where it
/// happened somewhere; true when LOOK was clicked.
fn line(ui: &mut egui::Ui, entry: &Entry, now: u64, width: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
    let fresh = now.saturating_sub(entry.tick) < FRESH * 30;
    let routine = entry.topic == Topic::General && entry.tone != Tone::Trouble;
    let p = ui.painter();
    if entry.topic == Topic::Alarm {
        p.rect_filled(rect, 2.0, Color32::from_rgba_unmultiplied(120, 24, 16, 60));
    }
    let time = p.layout_no_wrap(super::clock(entry.tick), strong(11.0), if fresh { pal().accent_bright } else { pal().steel });
    let time_w = time.size().x;
    p.galley(pos2(rect.left(), rect.center().y - time.size().y / 2.0), time, pal().steel);
    // Its tone's mark: red trouble, green done, amber news; none for the routine.
    let mark = match entry.tone {
        _ if routine => None,
        Tone::Trouble => Some(pal().bad),
        Tone::Done => Some(pal().good),
        Tone::Note => Some(pal().accent),
    };
    let x = rect.left() + time_w.max(34.0) + 6.0;
    if let Some(colour) = mark {
        p.rect_filled(Rect::from_min_size(pos2(x, rect.center().y - 6.0), vec2(3.0, 12.0)), 1.0, colour);
    }
    let look = 44.0;
    let mut right = rect.right() - if entry.link.is_some() { look + 6.0 } else { 0.0 };
    if entry.repeats > 1 {
        let times = p.layout_no_wrap(format!("×{}", entry.repeats), strong(11.0), pal().accent_bright);
        right -= times.size().x;
        p.galley(pos2(right, rect.center().y - times.size().y / 2.0), times, pal().accent_bright);
        right -= 6.0;
    }
    let colour = if routine { pal().steel_dim } else { ink(entry) };
    let colour = if fresh || routine { colour } else { colour.gamma_multiply(0.9) };
    let text_x = x + 9.0;
    let galley = super::one_line(p, entry.text.clone(), body(12.0), colour, right - text_x);
    let cut = galley.elided;
    p.galley(pos2(text_x, rect.center().y - galley.size().y / 2.0), galley, colour);
    let mut clicked = false;
    if entry.link.is_some() {
        let button = Rect::from_min_size(pos2(rect.right() - look, rect.top() + 2.0), vec2(look, ROW - 4.0));
        clicked = super::look_button(ui, button, ui.id().with(("look", entry.serial)));
    }
    // (The whole of it on the pointer, where it was cut short.)
    if cut || entry.repeats > 1 {
        response.on_hover_text(entry.text.clone());
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The filters share their row equally where every word fits, and by their words' widths
    /// where one does not (German's VERBÜNDETE beside ALLE), never wider than the row.
    #[test]
    fn a_long_filter_word_takes_room_from_a_short_one() {
        assert_eq!(switch_widths(&[20.0, 30.0, 30.0, 30.0], 209.0, 3.0), vec![50.0; 4], "all fit: equal");
        let widths = switch_widths(&[30.0, 38.0, 62.0, 72.0], 209.0, 3.0);
        assert!(widths[3] > widths[0] + 20.0, "{widths:?}");
        assert!(widths.iter().sum::<f32>() + 9.0 <= 209.0, "{widths:?}");
    }

    /// A filter's word fits its switch: smaller where a translation is long, never under 8 points
    /// (cut short past that, never broken over two lines).
    #[test]
    fn a_long_filter_word_is_made_smaller_to_fit() {
        assert_eq!(switch_size(40.0, 50.0), 10.0, "fits as it is");
        assert!((switch_size(60.0, 54.0) - 9.0).abs() < 1e-4, "a little smaller");
        assert_eq!(switch_size(90.0, 40.0), 8.0, "no smaller than 8");
    }

    /// The switches keep what they say: the fighting (alarms with it), the economy, the allies;
    /// every event with none.
    #[test]
    fn each_switch_keeps_its_own() {
        let topics = [Topic::General, Topic::Combat, Topic::Alarm, Topic::Economy, Topic::Allies];
        let kept = |f: Filter| topics.iter().filter(|&&t| f.keeps(t)).copied().collect::<Vec<_>>();
        assert_eq!(kept(Filter::All), topics.to_vec());
        assert_eq!(kept(Filter::Combat), vec![Topic::Combat, Topic::Alarm]);
        assert_eq!(kept(Filter::Economy), vec![Topic::Economy]);
        assert_eq!(kept(Filter::Allies), vec![Topic::Allies]);
    }
}
