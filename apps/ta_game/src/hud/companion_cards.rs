//! The companion screen's cards: what its page shows in place of the battle's map and intel.
//! Outside a battle (the menus), a card saying what will be there. While a saved game catches up
//! with its battle, how far along it is: the battle being played through then is the record's,
//! every player's figures in it, none of which the page may show.

use egui::{Align2, Color32, Rect, Stroke, pos2, vec2};
use ta_ui::i18n::{t, tf};

use crate::game::Game;
use crate::theme::*;

/// What the companion screen's page shows.
#[derive(Clone, Copy, Debug)]
pub enum CompanionView<'a> {
    /// The battle: its map and intel (or a card while it cannot be shown).
    Battle,
    /// Outside a battle; `key` opens and closes the screen.
    Menu { key: &'a str },
}

/// The card `view` calls for, drawn over `screen`; true when there was one (the page shows
/// nothing else then).
pub(super) fn card(ui: &mut egui::Ui, screen: Rect, view: CompanionView, game: &Game) -> bool {
    match view {
        CompanionView::Menu { key } => {
            menu_card(ui, screen, key);
            true
        }
        CompanionView::Battle => match catching_up(game) {
            Some(done) => {
                catching_up_card(ui, screen, done);
                true
            }
            None => false,
        },
    }
}

/// A saved game catching up with its battle (`Playback::resume`): how far along, 0 to 1.
fn catching_up(game: &Game) -> Option<f32> {
    game.playback.as_ref().filter(|p| p.resume).map(|p| progress(game.sim.tick, p.end_tick))
}

/// How far a battle played through to `end` is at `tick`, 0 to 1.
fn progress(tick: u64, end: u64) -> f32 {
    (tick as f32 / end.max(1) as f32).clamp(0.0, 1.0)
}

/// The emblem over a band across the middle of `screen`, as tall as `height`, its edges lit;
/// the band's rectangle.
fn band(ui: &egui::Ui, screen: Rect, height: f32) -> Rect {
    let ctx = ui.ctx().clone();
    let id = egui::Id::new("companion_emblem");
    let emblem = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
        let image = egui::ColorImage::from_rgba_unmultiplied([128, 128], &ta_ui::icon::emblem_rgba(128));
        let texture = ctx.load_texture("companion_emblem", image, egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
        texture
    });
    let p = ui.painter();
    let mid = screen.center();
    let band = Rect::from_center_size(mid, vec2(screen.width(), height));
    p.image(emblem.id(), Rect::from_center_size(pos2(mid.x, band.top() - 62.0), vec2(96.0, 96.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    p.rect_filled(band, 0.0, Color32::from_rgb(18, 19, 20));
    for y in [band.top(), band.bottom()] {
        p.hline((mid.x - 260.0)..=(mid.x + 260.0), y, Stroke::new(1.0, pal().accent.gamma_multiply(0.5)));
    }
    band
}

/// Outside a battle: the emblem, the screen's name, and what will be there.
fn menu_card(ui: &mut egui::Ui, screen: Rect, key: &str) {
    band(ui, screen, 150.0);
    let p = ui.painter();
    let mid = screen.center();
    p.text(pos2(mid.x, mid.y - 34.0), Align2::CENTER_CENTER, t("COMPANION SCREEN"), display(30.0), pal().accent);
    p.text(pos2(mid.x, mid.y + 10.0), Align2::CENTER_CENTER, t("The battle's map and intel appear here when a battle begins"), body(15.0), pal().text);
    p.text(pos2(mid.x, mid.y + 40.0), Align2::CENTER_CENTER, tf("{key} opens and closes this screen", &[("key", &key)]), body(13.0), pal().steel);
}

/// A saved game catching up with its battle, `done` (0 to 1) of the way.
fn catching_up_card(ui: &mut egui::Ui, screen: Rect, done: f32) {
    band(ui, screen, 150.0);
    let p = ui.painter();
    let mid = screen.center();
    p.text(pos2(mid.x, mid.y - 34.0), Align2::CENTER_CENTER, t("CATCHING UP"), display(30.0), pal().accent);
    p.text(pos2(mid.x, mid.y + 8.0), Align2::CENTER_CENTER, t("The saved battle is played through to where it was saved"), body(15.0), pal().text);
    let bar = Rect::from_center_size(pos2(mid.x, mid.y + 40.0), vec2(320.0, 6.0));
    p.add(ta_ui::metal::well(bar.expand(1.0), pal().inset));
    p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * done, bar.height())), 1.0, pal().good);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catching_up_goes_from_none_to_all_of_the_battle() {
        assert_eq!(progress(0, 9000), 0.0);
        assert_eq!(progress(4500, 9000), 0.5);
        assert_eq!(progress(9000, 9000), 1.0);
        assert_eq!(progress(9100, 9000), 1.0, "never past the end");
        assert_eq!(progress(10, 0), 1.0, "a record with no ticks is caught up");
    }
}
