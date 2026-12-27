//! The mod sets as loadouts, at the head of the load order: a card each, its mods' pictures side by side,
//! each over the edge of the one before it as their plates lie in the order, over its name and how many
//! mods it is. The one the order is now is lit, its lamps on. A click makes it the order on; as the
//! pointer or the keys come to it, PLAY (the game started with it), and what else can be done with it.
//! Last, the place to keep the order on as one.

use egui::{Color32, CornerRadius, Id, Rect, RichText, Sense, Shape, Stroke, Ui, UiBuilder, Vec2, pos2, vec2};
use egui::emath::GuiRounding as _;
use ta_ui::i18n::{n, t, tf};
use ta_ui::tooltip::TooltipExt as _;
use ta_ui::{metal, motion};

use super::mod_wall::Seen;
use super::posters::{self, Framed};
use crate::app::{Action, LauncherApp};
use crate::library::head;
use crate::library::menu::{self, Icon, Menu};
use crate::mod_library::Item;
use crate::theme::*;
use crate::widgets;

/// A card: no narrower, so high (in a low window, and in one with more room), so far apart; and the place
/// after them to keep the order on.
const WIDE: f32 = 190.0;
const HIGH: [f32; 2] = [64.0, 84.0];
/// The line along a card's foot, its name on it.
const FOOT: f32 = 24.0;
const APART: f32 = 8.0;
const KEEP: f32 = 150.0;
/// The most of a set's mods pictured on its card; and how far they are lit while it is not the order on, nor
/// pointed at.
const PICTURED: usize = 4;
const WAITS: f32 = 0.55;

fn menu_id() -> Id { Id::new("mod_set_menu") }
fn card_id(name: &str) -> Id { Id::new(("mod_set_card", name)) }

/// How many of `count` cards stand side by side in `width`, and how wide each: the place to keep the order
/// on is after them, or the chooser of those there is no room for. (Whatever the order on is, for them to
/// stay under the pointer as one is chosen.)
fn across(width: f32, count: usize) -> (usize, f32) {
    let room = width - KEEP - APART;
    let shown = ((room + APART) / (WIDE + APART)).floor().max(1.0).min(count as f32);
    // (Few of them are no wider than a mod's own card.)
    (shown as usize, ((room - (shown - 1.0) * APART) / shown).min(WIDE * 1.35).floor())
}

/// A place for what is not there yet, a button: dashed, a cross in it over `label` (before it, in a low one).
pub(super) fn empty_place(ui: &Ui, rect: Rect, id: Id, label: &str, may: bool) -> egui::Response {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, may, label));
    widgets::reveal_focus(ui, &response);
    if response.clicked() && may { ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Button); }
    if ui.is_rect_visible(rect) {
        let lit = motion::glide(ui.ctx(), id.with("lit"), if may && (response.hovered() || response.has_focus()) { 1.0 } else { 0.0 }, 0.12);
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::ZERO, INSET.gamma_multiply(0.55 + 0.3 * lit));
        let ink = STEEL_DIM.lerp_to_gamma(LIVE, lit);
        let corners = [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom(), rect.left_top()];
        painter.extend(Shape::dashed_line(&corners, Stroke::new(1.2, ink), 7.0, 5.0));
        let low = rect.height() < 50.0;
        let words = egui::WidgetText::from(RichText::new(label).font(strong(12.0)))
            .into_galley(ui, Some(egui::TextWrapMode::Truncate), rect.width() - if low { 46.0 } else { 12.0 }, egui::TextStyle::Body);
        let (cross, at) = if low {
            let left = rect.center().x - (words.size().x + 26.0) * 0.5;
            (pos2(left + 8.0, rect.center().y), pos2(left + 26.0, rect.center().y - words.size().y * 0.5))
        } else {
            let cross = pos2(rect.center().x, rect.center().y - words.size().y * 0.5 - 3.0);
            (cross, pos2(rect.center().x - words.size().x * 0.5, cross.y + 12.0))
        };
        let size = if low { 6.0 } else { 8.0 };
        for along in [vec2(size, 0.0), vec2(0.0, size)] { painter.line_segment([cross - along, cross + along], Stroke::new(2.4, ink.lerp_to_gamma(LIVE_BRIGHT, lit))); }
        painter.galley_with_override_text_color(at.round_ui(), words, STEEL.lerp_to_gamma(TEXT_BRIGHT, lit));
        widgets::focus_ring(ui, &response, rect);
    }
    if may { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

impl LauncherApp {
    /// The mod sets' cards, once there is a set.
    pub(super) fn loadouts(&mut self, ui: &mut Ui) {
        let sets = self.config.mods.sets.clone();
        if sets.is_empty() { return; }
        let ctx = ui.ctx().clone();
        let on = self.config.mods.set_of(&self.config.mods.enabled).map(|set| set.name.clone());
        let (shown, wide) = across(ui.available_width(), sets.len());
        let high = if ctx.content_rect().height() < 700.0 { HIGH[0] } else { HIGH[1] };
        let (strip, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
        // (The set the order is stays in sight, whichever it is.)
        let mut cards: Vec<usize> = (0..shown).collect();
        if let Some(at) = sets.iter().position(|set| Some(&set.name) == on.as_ref()).filter(|at| *at >= shown) { cards[shown - 1] = at; }
        let mut over = ui.new_child(UiBuilder::new().max_rect(strip));
        let mut drawn: Vec<crate::library::Drawn> = Vec::new();
        for (k, set) in cards.iter().map(|at| &sets[*at]).enumerate() {
            let rect = Rect::from_min_size(pos2(strip.left() + k as f32 * (wide + APART), strip.top()), vec2(wide, high));
            self.loadout(&mut over, rect, set, on.as_ref() == Some(&set.name), k);
            drawn.push((k, card_id(&set.name), rect));
        }
        let rest = Rect::from_min_max(pos2(strip.left() + cards.len() as f32 * (wide + APART), strip.top()), strip.max);
        if cards.len() < sets.len() {
            // (More than there is room for: all of them by name, and the order on kept from here.)
            let mut place = ui.new_child(UiBuilder::new().max_rect(rest.with_max_x(rest.left() + KEEP)));
            place.spacing_mut().item_spacing.y = 6.0;
            place.add_space(((high - 2.0 * widgets::CONTROL_HEIGHT - 6.0) * 0.5).max(0.0));
            self.mod_set_chooser(&mut place);
            self.save_as_set(&mut place, widgets::CONTROL_HEIGHT);
        } else {
            self.keep_order(&mut over, rest.with_max_x(rest.left() + KEEP));
        }
        let count = drawn.len();
        crate::library::arrows(ui, &drawn, || vec![(0, count)]);
        self.loadout_menu(ui);
    }

    /// The card of a set; `on`: the order is this one. `at`: how many are before it.
    fn loadout(&mut self, ui: &mut Ui, rect: Rect, set: &ta_config::ModSet, on: bool, at: usize) {
        let id = card_id(&set.name);
        let response = ui.interact(rect, id, Sense::click());
        let (count, gone) = self.set_counts(set);
        response.widget_info(|| {
            let words: Vec<&str> = [Some(set.name.as_str()), on.then(|| t("ON")), Some(&count), gone.as_deref()].into_iter().flatten().collect();
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, on, words.join(". "))
        });
        widgets::reveal_focus(ui, &response);
        let stands = if ui.is_rect_visible(rect) { self.set_card(ui, rect, &response, set, on, at) } else { rect };
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        if let Some((at, keys)) = menu::asked(ui, &response) { menu::open(ui.ctx(), menu_id(), &set.name, at, keys.then_some(id)); }
        if response.clicked() && !on {
            ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
            self.push(Action::UseModSet(set.name.clone()));
        }
        // (Its PLAY and its menu, over the picture, as the pointer or the keys come: there all along for the
        // keys to find, and for as long as they are on one of them.)
        let play = ui.ctx().data(|data| data.get_temp::<Id>(id.with("play")));
        let within = ui.ctx().memory(|memory| memory.focused()).is_some_and(|focus| focus == id || Some(focus) == play || focus == head::more_id(menu_id(), &set.name));
        let shown = motion::glide(ui.ctx(), id.with("shown"), if ui.rect_contains_pointer(rect) || within { 1.0 } else { 0.0 }, 0.12);
        let held = self.start_waits_for().map(t);
        let mut right = ui.new_child(UiBuilder::new().id(id.with("controls")).max_rect(Rect::from_min_max(stands.min + vec2(8.0, 8.0), pos2(stands.right() - 8.0, stands.top() + 34.0)))
            .layout(egui::Layout::right_to_left(egui::Align::Min)));
        right.spacing_mut().item_spacing.x = 4.0;
        right.set_opacity(shown);
        head::more_menu(&mut right, menu_id(), &set.name, &set.name, vec2(28.0, 26.0), t("What else can be done with it"));
        let button = right.add_enabled(held.is_none(), widgets::ActionButton::secondary("PLAY").height(26.0));
        ui.ctx().data_mut(|data| data.insert_temp(id.with("play"), button.id));
        let button = match held { Some(why) => button.disabled_tip(why), None => button.hover_tip(t("Turn these mods on, in this order, and start the game")) };
        if button.clicked() { self.push(Action::PlayModSet(set.name.clone())); }
        let names = super::listed(&set.mods.iter().map(|id| self.mod_name(id)).collect::<Vec<_>>());
        if !names.is_empty() { response.hover_tip(names); }
    }

    /// How many mods a set is, and how many of them are not there, where any is not.
    fn set_counts(&self, set: &ta_config::ModSet) -> (String, Option<String>) {
        let gone: Vec<&String> = set.mods.iter().filter(|id| self.mods.get(id).is_none()).collect();
        let count = match set.mods.len() { 0 => t("No mods").to_string(), 1 => t("1 mod").to_string(), many => tf("{n} mods", &[("n", &many)]) };
        // (Those of an extra folder that is away are installed all the same.)
        let away = gone.iter().any(|id| self.mods.may_be_away(id));
        (count, (!gone.is_empty()).then(|| if away { tf("{n} out of reach", &[("n", &gone.len())]) } else { tf("{n} not installed", &[("n", &gone.len())]) }))
    }

    /// A set's card as it is drawn: where it stands (it rises under the pointer).
    fn set_card(&self, ui: &Ui, rect: Rect, response: &egui::Response, set: &ta_config::ModSet, on: bool, at: usize) -> Rect {
        let framed = Framed::stand(ui, rect, response, ui.rect_contains_pointer(rect));
        let inside = framed.inside;
        let top = inside.bottom() - FOOT;
        let lean = if motion::reduced(ui.ctx()) { Vec2::ZERO } else { posters::leaning(ui, response, inside, framed.on) };
        let lit = motion::glide(ui.ctx(), response.id.with("lit"), if on || framed.on { 1.0 } else { WAITS }, 0.2);
        let seen = Seen { room: Rect::from_min_max(inside.min + vec2(4.0, 4.0), pos2(inside.right() - 4.0, top + 2.0)), large: false, on: false, near: motion::smooth(framed.hot), lean, turn: at, lit: Some(lit), unmarked: false };
        self.set_picture(ui, inside, set, &seen);
        // (The name's line, dark, its picture going into it from above.)
        let painter = ui.painter();
        let dark = Color32::from_rgba_unmultiplied(6, 7, 10, 236);
        painter.add(metal::vgrad(Rect::from_min_max(pos2(inside.left(), top - 10.0), pos2(inside.right(), top)), Color32::TRANSPARENT, dark));
        painter.rect_filled(Rect::from_min_max(pos2(inside.left(), top), inside.max), CornerRadius::ZERO, dark);
        let bright = framed.frame(ui, response, on);
        // (What is not there says so in the count's place.)
        let (count, gone) = self.set_counts(set);
        let (words, ink) = match gone { Some(gone) => (gone, WARN), None => (count, STEEL) };
        let middle = top + (FOOT - 2.0) * 0.5;
        let count = widgets::galley(ui, RichText::new(words).font(body(11.5)).color(ink));
        let lamp = if on { 18.0 } else { 0.0 };
        let room = inside.width() - 18.0 - lamp - count.size().x - 10.0;
        let name = widgets::fitted_galley(ui, |size| RichText::new(&set.name).font(strong(size)), 14.0, room, 0.86);
        if on {
            let lamps = Rect::from_center_size(pos2(inside.left() + 14.0, middle), vec2(12.0, 11.0)).round_ui();
            let mut works = ta_ui::steel::Works::new(ui.ctx(), 1.0);
            works.of(lamps).lamps(lamps, 2, 2.0, ta_ui::steel::Lamp::Green);
            painter.add(works.done());
        }
        let spot = pos2(inside.left() + 9.0 + lamp, middle - name.size().y * 0.5).round_ui();
        painter.galley_with_override_text_color(spot + vec2(1.0, 1.0), name.clone(), Color32::from_black_alpha(220));
        painter.galley_with_override_text_color(spot, name, if on { CREAM_BRIGHT } else { TEXT.lerp_to_gamma(TEXT_BRIGHT, bright) });
        painter.galley(pos2(inside.right() - 9.0 - count.size().x, middle - count.size().y * 0.5).round_ui(), count, ink);
        widgets::focus_ring(ui, response, framed.at);
        framed.at
    }

    /// The pictures of a set's mods across `frame`, each over the edge of the one before it: those with the
    /// most units of their own, where there are more than there is room for, in the set's order.
    fn set_picture(&self, ui: &Ui, frame: Rect, set: &ta_config::ModSet, seen: &Seen) {
        let painter = ui.painter();
        let mut items: Vec<(usize, u64, Item)> = set.mods.iter().enumerate().filter_map(|(at, id)| {
            let units = self.mod_validation.report(id).and_then(|saved| saved.report.counts.own.as_ref()).map_or(0, |own| own.units);
            Some((at, units, Item::of(&self.mods, id)?))
        }).collect();
        items.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        items.truncate(PICTURED);
        items.sort_by_key(|item| item.0);
        painter.rect_filled(frame, CornerRadius::ZERO, INSET);
        let step = frame.width() / items.len().max(1) as f32;
        for (k, (_, _, item)) in items.iter().enumerate() {
            let slice = Rect::from_min_max(pos2((frame.left() + k as f32 * step).round(), frame.top()), pos2(frame.left() + (k + 1) as f32 * step, frame.bottom()));
            // (Whoever stands in the middle of its picture stands in the middle of its share; the others are
            // cut off by the next.)
            let room = Rect::from_x_y_ranges(slice.x_range().expand(if items.len() > 1 { step * 0.28 } else { -8.0 }), seen.room.y_range());
            self.mod_picture(ui, slice, item, &Seen { room, turn: seen.turn + k, ..*seen });
            if k > 0 {
                painter.add(metal::hgrad(Rect::from_min_max(slice.min - vec2(9.0, 0.0), slice.left_bottom()), Color32::TRANSPARENT, Color32::from_black_alpha(170)));
                painter.vline(slice.left() + 0.5, slice.y_range(), Stroke::new(1.0, Color32::from_white_alpha(60)));
            }
        }
    }

    /// The place after the sets to keep the order on as one.
    fn keep_order(&mut self, ui: &mut Ui, rect: Rect) {
        let may = !self.config.mods.enabled.is_empty();
        let response = empty_place(ui, rect.shrink(2.0).round_ui(), Id::new("mod_set_keep"), t("SAVE AS SET…"), may);
        if response.clicked() && may { self.push(Action::SaveModSetAs(self.config.mods.enabled.clone())); }
        response.hover_tip(t(if may { super::mod_order::SAVE_TIP } else { super::mod_order::NONE_ON }));
    }

    /// What can be done with a set: played, made the order on, the order on saved over it, forgotten.
    fn loadout_menu(&mut self, ui: &Ui) {
        let ctx = ui.ctx().clone();
        let Some(name) = menu::target(&ctx, menu_id()) else { return };
        let Some(set) = self.config.mods.set(&name).cloned() else { menu::close(&ctx, menu_id()); return };
        let enabled = &self.config.mods.enabled;
        let on = self.config.mods.set_of(enabled).is_some_and(|on| on.name == set.name);
        let (count, gone) = self.set_counts(&set);
        let mut entries = Menu::new(set.name.clone(), std::iter::once(count).chain(gone).collect::<Vec<_>>().join(" · "));
        entries.add(n("PLAY"), Icon::Play, Action::PlayModSet(name.clone())).unless(self.start_waits_for().map(t));
        if !on {
            entries.add(n("USE THIS SET"), Icon::Switch(true), Action::UseModSet(name.clone()));
            let none = enabled.is_empty().then(|| t(super::mod_order::NONE_ON));
            entries.add(n("REPLACE WITH THE CURRENT ORDER"), Icon::Edit, Action::SaveOverModSet(name.clone())).unless(none);
        }
        entries.rule();
        entries.add(n("FORGET"), Icon::Remove, Action::ForgetModSet(name)).danger();
        if let Some(action) = menu::show(ui, menu_id(), &entries) { self.push(action); }
    }

    /// The order on saved over the set `name`; said, with UNDO.
    pub(crate) fn save_over_mod_set(&mut self, name: &str) {
        let Some(before) = self.config.mods.set(name).cloned() else { return };
        let on = self.config.mods.enabled.clone();
        if before.mods == on || !self.config.mods.save_set(name, &on) { return; }
        self.notify_with(tf("The mod set {name} holds the current order now.", &[("name", &before.name)]), GREEN, n("UNDO"), Action::PutBackModSet(before));
    }

    /// The set `name` forgotten, its mods as they are; said, with UNDO.
    pub(crate) fn forget_mod_set(&mut self, name: &str) {
        let Some(gone) = self.config.mods.remove_set(name) else { return };
        let said = tf("The mod set {name} is forgotten: its mods stay as they are.", &[("name", &gone.1.name)]);
        self.notify_with(said, WARN, n("UNDO"), Action::RestoreModSets(vec![gone]));
    }
}

#[cfg(test)]
mod tests {
    use egui::{Event, Key, Modifiers, PointerButton, Pos2};

    use super::*;
    use crate::app::ModsTab;
    use crate::pages::mod_order::tests::undo;
    use crate::pages::mods::tests::{at, click, ids, key, launcher, settle, whole_frame};

    /// The load order on show with these mod sets, `a` and `b` on.
    fn with_sets(name: &str, sets: &[(&str, &[&str])]) -> (egui::Context, LauncherApp, std::path::PathBuf) {
        let (ctx, mut app, dir) = launcher(name, &[("a", "", &[]), ("b", "", &[]), ("c", "", &[])]);
        for (name, mods) in sets { app.config.mods.save_set(name, &ids(mods)); }
        app.config.mods.enabled = ids(&["a", "b"]);
        app.mods.refresh(&app.config.mods.enabled);
        app.mods_tab = ModsTab::LoadOrder;
        settle(&ctx, &mut app);
        (ctx, app, dir)
    }

    fn card(ctx: &egui::Context, name: &str) -> Option<Rect> { ctx.read_response(card_id(name)).map(|response| response.rect) }

    fn press(ctx: &egui::Context, app: &mut LauncherApp, at: Pos2, button: PointerButton) {
        whole_frame(ctx, app, vec![Event::PointerMoved(at)]);
        for pressed in [true, false] { whole_frame(ctx, app, vec![Event::PointerButton { pos: at, button, pressed, modifiers: Modifiers::NONE }]); }
        settle(ctx, app);
    }

    /// A click on a set's card makes it the order on; its PLAY, there as the pointer comes to the card,
    /// starts the game with it, and where there is no game to start the order stays as it was.
    #[test]
    fn a_sets_card_makes_it_the_order_on() {
        let (ctx, mut app, dir) = with_sets("set_cards", &[("Naval nights", &["c", "a"]), ("Alone", &["b"])]);
        let naval = card(&ctx, "Naval nights").expect("its card");
        for events in click(naval.center_bottom() - vec2(0.0, 12.0)) { whole_frame(&ctx, &mut app, events); }
        assert_eq!(app.config.mods.enabled, ["c", "a"]);
        assert_eq!(app.last_notice_words(), Some(("The mod set Naval nights is on: its mods, in its order.".into(), Some("UNDO"))));
        // (Its PLAY: with the pointer on the card.)
        let alone = card(&ctx, "Alone").expect("its card");
        whole_frame(&ctx, &mut app, vec![Event::PointerMoved(alone.center())]);
        let shown = settle(&ctx, &mut app);
        let play = shown.iter().find(|(text, rect)| text == "PLAY" && alone.contains(rect.center())).expect("its PLAY").1.center();
        for events in click(play) { whole_frame(&ctx, &mut app, events); }
        assert!(!app.game_running(), "no game is there to start");
        assert_eq!(app.config.mods.enabled, ["c", "a"], "the order as it was");
        assert!(!app.last_notice_words().is_some_and(|(text, _)| text.contains("Alone is on")), "{:?}", app.last_notice_words());
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// With the keys too: its menu's button and its PLAY are there from when they come to the card for as long
    /// as they are on it or on one of the two.
    #[test]
    fn a_sets_buttons_stay_while_the_keys_are_on_them() {
        let (ctx, mut app, dir) = with_sets("set_keys", &[("Alone", &["b"]), ("Other", &["c"])]);
        let alone = card(&ctx, "Alone").expect("its card");
        let there = |app: &mut LauncherApp| {
            for _ in 0..5 { settle(&ctx, app); }
            settle(&ctx, app).iter().any(|(text, rect)| text == "PLAY" && alone.contains(rect.center()))
        };
        assert!(!there(&mut app), "nobody is there");
        ctx.memory_mut(|memory| memory.request_focus(card_id("Alone")));
        assert!(there(&mut app), "the keys on the card");
        whole_frame(&ctx, &mut app, vec![key(Key::Tab, Modifiers::NONE)]);
        assert!(there(&mut app) && ctx.memory(|memory| memory.has_focus(head::more_id(menu_id(), "Alone"))), "on its menu's");
        whole_frame(&ctx, &mut app, vec![key(Key::Tab, Modifiers::NONE)]);
        assert!(there(&mut app) && !ctx.memory(|memory| memory.has_focus(head::more_id(menu_id(), "Alone"))), "on its PLAY");
        whole_frame(&ctx, &mut app, vec![key(Key::Tab, Modifiers::NONE)]);
        assert!(!there(&mut app), "gone on to the next");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The order on is kept from the place after the cards; that stays as it becomes a set, and so does every
    /// card, for the pointer to be on the one it was on. With more sets than there is room for, the one on is
    /// in sight whichever it is, and the rest in their chooser.
    #[test]
    fn the_order_on_is_kept_from_the_cards_and_its_set_is_in_sight() {
        let (ctx, mut app, dir) = with_sets("set_keep", &[("Other", &["c"])]);
        let keep = |ctx: &egui::Context| ctx.read_response(Id::new("mod_set_keep")).map(|response| response.rect);
        let (other, place) = (card(&ctx, "Other"), keep(&ctx));
        app.use_mod_set("Other");
        settle(&ctx, &mut app);
        assert_eq!((card(&ctx, "Other"), keep(&ctx)), (other, place), "nothing moves as a set is chosen");
        app.use_mod_order(ids(&["a", "b"]));
        app.mods.refresh(&app.config.mods.enabled);
        settle(&ctx, &mut app);
        for events in click(keep(&ctx).expect("a place for it").center()) { whole_frame(&ctx, &mut app, events); }
        assert_eq!(app.mod_set_dialog.as_ref().map(|dialog| dialog.mods.clone()), Some(ids(&["a", "b"])));
        whole_frame(&ctx, &mut app, vec![Event::Text("Mine".into())]);
        whole_frame(&ctx, &mut app, vec![key(Key::Enter, Modifiers::NONE)]);
        let shown = settle(&ctx, &mut app);
        assert!(card(&ctx, "Mine").is_some() && !shown.iter().any(|(text, _)| text.contains("ALL SETS")), "{shown:?}");
        for at in 0..20 { app.config.mods.save_set(&format!("Set {at:02}"), &ids(&["c"])); }
        app.config.mods.save_set("Last", &ids(&["b", "a"]));
        app.use_mod_set("Last");
        let shown = settle(&ctx, &mut app);
        assert!(card(&ctx, "Last").is_some(), "the one on");
        assert!(card(&ctx, "Set 19").is_none() && shown.iter().any(|(text, _)| text == "ALL SETS · 23"), "the rest by name: {shown:?}");
        assert!(at(&shown, "SAVE AS SET…").is_some());
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A set's menu saves the order on over it, or forgets it: each said, and undone in one go.
    #[test]
    fn a_set_is_saved_over_or_forgotten_from_its_menu() {
        let (ctx, mut app, dir) = with_sets("set_menu", &[("First", &["c"]), ("Second", &["b"])]);
        let before = app.config.mods.sets.clone();
        let ask = |app: &mut LauncherApp, entry: &str| {
            let at_card = card(&ctx, "First").expect("its card").center();
            press(&ctx, app, at_card, PointerButton::Secondary);
            let shown = settle(&ctx, app);
            let entry = at(&shown, entry).unwrap_or_else(|| panic!("{entry}, in {shown:?}"));
            press(&ctx, app, entry, PointerButton::Primary);
        };
        ask(&mut app, "REPLACE WITH THE CURRENT ORDER");
        assert_eq!(app.config.mods.set("First").map(|set| set.mods.clone()), Some(ids(&["a", "b"])));
        assert_eq!(app.last_notice_words(), Some(("The mod set First holds the current order now.".into(), Some("UNDO"))));
        undo(&ctx, &mut app);
        assert_eq!(app.config.mods.sets, before);
        ask(&mut app, "FORGET");
        assert_eq!(app.config.mods.sets.len(), 1);
        assert_eq!(app.last_notice_words(), Some(("The mod set First is forgotten: its mods stay as they are.".into(), Some("UNDO"))));
        undo(&ctx, &mut app);
        assert_eq!(app.config.mods.sets, before, "where it was");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// However many there are, the cards fit in the width there is, and the place after them.
    #[test]
    fn the_cards_fit_in_the_width_there_is() {
        for width in [420.0, 560.0, 690.0, 848.0, 1350.0, 2200.0] {
            for count in 1..30 {
                let (shown, wide) = across(width, count);
                assert!(shown >= 1 && shown <= count && shown as f32 * (wide + APART) + KEEP <= width + 0.5, "{count} in {width}: {shown} of {wide}");
                assert!(wide >= WIDE - 1.0 || shown == 1, "{count} in {width}: {wide}");
            }
        }
    }
}
