//! In-game UI theme: the shared look of `ta_ui`, the same as the launcher's (near-black steel
//! plates, cold conduits, green-black glass, cream lettering, green for what is on).

pub use ta_ui::theme::*;

/// [`ta_ui::theme::install_compact`], with labels that only describe what they are beside, as
/// in the launcher: only actual text fields take a selection (a label showed the text cursor
/// under the pointer, the title's commander card among them).
pub fn install_compact(ctx: &egui::Context) {
    ta_ui::theme::install_compact(ctx);
    ctx.all_styles_mut(|style| {
        style.interaction.selectable_labels = false;
        style.interaction.multi_widget_text_select = false;
    });
}

/// METAL's figures and ENERGY's off the battlefield's own bars (a page's, a chart's, a cockpit's):
/// the blue and the yellow of the bars.
pub const METAL_INK: egui::Color32 = Palette::REBORN.metal_bar;
pub const ENERGY_INK: egui::Color32 = Palette::REBORN.energy_bar;

/// The colour of a caution on the battlefield's interface: the shared amber, moved as far as it
/// must to be read on the panels in force (a mod's theme gives its own colours, but no caution's).
pub fn caution() -> egui::Color32 {
    legible(WARN, pal().panel, 4.5)
}

/// A check box and its words (translated) beside it, a click on them as good as one on it.
pub fn check_words(ui: &mut egui::Ui, on: &mut bool, words: &str) -> egui::Response {
    let mut square = ta_ui::widgets::check_box_named(ui, on, words);
    let words = egui::Label::new(egui::RichText::new(words).font(body(13.5)).color(pal().text)).sense(egui::Sense::click());
    let words = ui.add(words).on_hover_cursor(egui::CursorIcon::PointingHand);
    if words.clicked() {
        *on = !*on;
        square.mark_changed();
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Toggle);
    }
    square.union(words)
}

/// [`ta_ui::widgets::segmented`] for choices worded as sentences are: in capitals (as their language
/// writes them), like every other page's plates.
pub fn choices<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, options: &[(T, &str)]) -> egui::Response {
    use ta_ui::i18n::{t, upper};
    let labels: Vec<(T, String)> = options.iter().map(|&(option, label)| (option, upper(t(label)))).collect();
    let labels: Vec<(T, &str)> = labels.iter().map(|(option, label)| (*option, &**label)).collect();
    ta_ui::widgets::segmented_raw(ui, value, &labels)
}

/// What stands in `column` (one of `egui::Ui::columns`'), its sentences kept to its left: egui justifies them,
/// each row's letters spread over the whole width.
pub fn left_in<R>(column: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    column.with_layout(egui::Layout::top_down(egui::Align::Min), add).inner
}

/// Sets a context's zoom. `set_zoom_factor` waits for the next pass and then lays that pass out
/// on the size of the pass before, scaled, whatever size the pass is given: right for a context
/// that has drawn (a zoom changed in a window), wrong for one that has not, whose "size before"
/// is egui's placeholder of 10,000 points square (its first pass was laid out for that: the
/// classic interface made its art and letters nineteen times too large for it). A context that
/// has run no pass yet is given its zoom at once.
pub fn set_zoom(ctx: &egui::Context, zoom: f32) {
    if ctx.cumulative_pass_nr() == 0 {
        ctx.options_mut(|options| options.zoom_factor = zoom);
    } else if (ctx.zoom_factor() - zoom).abs() > 0.001 {
        ctx.set_zoom_factor(zoom);
    }
}

#[cfg(test)]
mod tests {
    /// The size a pass was laid out for.
    fn laid_out(ctx: &egui::Context, size: egui::Vec2) -> egui::Vec2 {
        let mut seen = egui::Vec2::ZERO;
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), ..Default::default() };
        ctx.run_ui(raw, |ui| seen = ui.ctx().content_rect().size()).drop_without_applying_deltas();
        seen
    }

    #[test]
    fn a_new_context_is_laid_out_for_its_window_at_any_zoom() {
        let size = egui::vec2(640.0, 360.0);
        // (egui's own way, for the record: a zoom waiting on a context that has not drawn lays
        // its first pass out for the placeholder, scaled.)
        let theirs = egui::Context::default();
        theirs.set_zoom_factor(1.25);
        assert!(laid_out(&theirs, size).x > 5000.0, "egui no longer does this: `set_zoom` may be simpler now");
        for zoom in [0.6, 1.0, 1.25, 2.5] {
            let ctx = egui::Context::default();
            super::set_zoom(&ctx, zoom);
            assert_eq!(laid_out(&ctx, size), size, "the first pass at zoom {zoom}");
            assert_eq!(ctx.zoom_factor(), zoom);
            // A zoom changed later keeps the window's size in pixels: its points scale with it.
            super::set_zoom(&ctx, zoom * 2.0);
            assert_eq!(laid_out(&ctx, size), size / 2.0, "the pass after a change from zoom {zoom}");
            assert_eq!(laid_out(&ctx, size), size, "and the next takes the size it is given");
        }
    }

    /// What the buttons of a set width say stands whole on them in every language, each as narrow as its page has it.
    #[test]
    fn the_buttons_of_a_set_width_say_it_whole() {
        /// The words among `shape`'s: whether they were cut short, and how large their letters are.
        fn words(shape: &egui::Shape, said: &mut Vec<(String, bool, f32)>) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| words(s, said)),
                egui::Shape::Text(text) => said.push((text.galley.text().to_string(), text.galley.elided, text.galley.job.sections.first().map_or(0.0, |s| s.format.font_id.size))),
                _ => {}
            }
        }
        crate::hud::languages::each("theme::tests::the_buttons_of_a_set_width_say_it_whole", &crate::hud::languages::ALL, |code| {
            let ctx = egui::Context::default();
            super::install_compact(&ctx);
            let countdown = ta_ui::i18n::tf("STARTING IN {n}", &[("n", &5)]);
            let (lobby, conquered, across) = (egui::vec2(280.0, 54.0), egui::vec2(200.0, 44.0), egui::vec2(178.0, 30.0));
            let great = [
                ("START BATTLE", lobby), ("READY", lobby), (&*countdown, lobby), ("CHOOSE", egui::vec2(180.0, 48.0)), ("HOST", egui::vec2(370.0, 40.0)),
                ("START BATTLE", egui::vec2(306.0, 58.0)), ("START MISSION", egui::vec2(306.0, 58.0)), ("BEGIN MISSION", egui::vec2(300.0, 56.0)),
                ("START SCENARIO", crate::menu::scenarios::START), ("PLAY THIS MISSION", crate::timeline::PLAY), ("TAKE PHOTO", egui::vec2(320.0, 44.0)),
                ("ATTACK", egui::vec2(249.0, 54.0)), ("DEFEND", egui::vec2(249.0, 54.0)), ("START CONQUEST", egui::vec2(400.0, 58.0)), ("LAUNCH BATTLE", egui::vec2(420.0, 46.0)),
            ];
            let plain = [
                ("NOT READY", lobby), ("REJOIN", egui::vec2(412.0, 40.0)), ("BACK", egui::vec2(110.0, 46.0)), ("VETERANS", egui::vec2(116.0, 54.0)), ("CHOOSE", egui::vec2(180.0, 34.0)),
                ("LATER", egui::vec2(160.0, 36.0)), ("CONTINUE", egui::vec2(220.0, 44.0)), ("START ANEW", conquered), ("KEEP IT", conquered), ("NEW CONQUEST", conquered),
                ("CAMPAIGN RECORD", conquered), ("MAIN MENU", conquered), ("WATCH THE WHOLE BATTLE", egui::vec2(372.0, 38.0)), ("SHOW IN FOLDER", egui::vec2(196.0, 34.0)),
                ("WATCH IT", egui::vec2(196.0, 34.0)), ("BACK TO THE REPLAY", egui::vec2(196.0, 34.0)), ("UNLOCK ALL UNITS", across), ("WIN NOW", across), ("FILL STORAGE", egui::vec2(364.0, 30.0)),
                ("MEND", egui::vec2(116.0, 30.0)), ("ELITE", egui::vec2(116.0, 30.0)), ("DESTROY", egui::vec2(116.0, 30.0)), ("PLACE ON THE MAP", egui::vec2(364.0, 36.0)), ("STOP PLACING", egui::vec2(364.0, 36.0)),
                ("UNDO", egui::vec2(130.0, 32.0)), ("REDO", egui::vec2(130.0, 32.0)), ("CHOOSE TILES…", egui::vec2(260.0, 32.0)), ("FROM A PICTURE…", egui::vec2(260.0, 30.0)),
            ];
            let buttons = great.map(|button| (button, true)).into_iter().chain(plain.map(|button| (button, false)));
            let mut cut = Vec::new();
            for ((label, size), great) in buttons {
                let mut output = ctx.run_ui(Default::default(), |ui| {
                    if great { ta_ui::panel::hero_button(ui, label, size, true); } else { ui.add(ta_ui::widgets::ActionButton::secondary(label).size(size.x, size.y)); }
                });
                output.textures_delta.clear();
                let mut said = Vec::new();
                output.shapes.iter().for_each(|s| words(&s.shape, &mut said));
                let (text, short, letters) = said.first().expect("its words");
                println!("{code} {label} {size}: {text:?} at {letters}{}", if *short { ", cut" } else { "" });
                if *short { cut.push(label.to_string()); }
            }
            assert!(cut.is_empty(), "{code}: cut short: {cut:?}");
        });
    }

    /// The answers of a question stand beside one another in every language: none on a line of its own, or past the
    /// side of its dialog.
    #[test]
    fn the_answers_of_a_question_stand_side_by_side() {
        use ta_ui::widgets::ActionButton;
        crate::hud::languages::each("theme::tests::the_answers_of_a_question_stand_side_by_side", &crate::hud::languages::ALL, |code| {
            let ctx = egui::Context::default();
            super::install_compact(&ctx);
            let plain = |label| ActionButton::secondary(label);
            let least = |label, width| ActionButton::secondary(label).height(36.0).min_width(width);
            // Each dialog's width, and the answers it gives.
            let questions = [
                (480.0, vec![plain("SAVE AND LEAVE"), plain("LEAVE"), plain("STAY")]),
                (480.0, vec![plain("SAVE AND QUIT"), plain("QUIT"), plain("STAY")]),
                (480.0, vec![plain("RESTART"), plain("STAY")]),
                (460.0, vec![plain("CLOSE LOBBY"), plain("STAY IN THE LOBBY")]),
                (480.0, vec![plain("DELETE"), plain("KEEP THEM")]),
                (520.0, vec![least("REPLACE IT", 150.0), least("SAVE AS…", 130.0), least("CANCEL", 110.0)]),
                (460.0, vec![least("SAVE", 120.0), least("CANCEL", 110.0)]),
            ];
            let mut over = Vec::new();
            let mut output = ctx.run_ui(Default::default(), |ui| {
                over.clear();
                for (k, (room, answers)) in questions.iter().enumerate() {
                    let wide = answers.iter().map(|answer| answer.width_in(ui)).sum::<f32>() + 8.0 * (answers.len() - 1) as f32;
                    println!("{code} {k}: {wide} of {room}");
                    if wide > *room { over.push((k, wide)); }
                }
            });
            output.textures_delta.clear();
            assert!(over.is_empty(), "{code}: wider than their dialogs: {over:?}");
        });
    }

    #[test]
    fn labels_are_passive_but_text_fields_remain_editable() {
        let ctx = egui::Context::default();
        super::install_compact(&ctx);
        let mut input = String::from("Commander");
        let mut label = egui::Rect::NOTHING;
        let mut field = egui::Rect::NOTHING;
        let draw = |ui: &mut egui::Ui, input: &mut String, label: &mut egui::Rect, field: &mut egui::Rect| {
            *label = ui.label("Settings save automatically").rect;
            *field = ui.text_edit_singleline(input).rect;
        };
        ctx.run_ui(Default::default(), |ui| draw(ui, &mut input, &mut label, &mut field)).drop_without_applying_deltas();
        for (at, expected) in [(label.center(), egui::CursorIcon::Default), (field.center(), egui::CursorIcon::Text)] {
            let raw = egui::RawInput { events: vec![egui::Event::PointerMoved(at)], ..Default::default() };
            let mut output = ctx.run_ui(raw, |ui| draw(ui, &mut input, &mut label, &mut field));
            output.textures_delta.clear();
            assert_eq!(output.platform_output.cursor_icon, expected);
        }
        for pressed in [true, false] {
            let raw = egui::RawInput { events: vec![egui::Event::PointerMoved(field.center()), egui::Event::PointerButton { pos: field.center(), button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }], ..Default::default() };
            ctx.run_ui(raw, |ui| draw(ui, &mut input, &mut label, &mut field)).drop_without_applying_deltas();
        }
        let raw = egui::RawInput { events: vec![egui::Event::Text("X".into())], ..Default::default() };
        ctx.run_ui(raw, |ui| draw(ui, &mut input, &mut label, &mut field)).drop_without_applying_deltas();
        assert!(input.contains('X'));
    }
}
