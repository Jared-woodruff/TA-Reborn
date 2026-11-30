//! The companion screen when watching the battle (a replay, spectating) rather than playing it:
//! the players head to head.

use egui::{Align2, Color32, Rect, RichText, Sense, pos2, vec2};
use ta_ui::i18n::tf;
use ta_vfs::Vfs;

use super::Hud;
use super::deck::section;
use crate::game::Game;
use crate::theme::*;

/// Whether the companion screen watches `game` (a replay, spectating) rather than plays it.
pub(super) fn watching(game: &Game) -> bool {
    watches(game.spectator, game.playback.as_ref().map(|p| p.resume))
}

/// [`watching`] from what decides it: whether the player is a spectator, and the record being
/// played back, if one is (`Some(resume)`). A saved game catching up with its battle is the
/// player's own, not watched (as the HUD has it, its control groups): every player's figures are
/// in its record, and none may be shown.
fn watches(spectator: bool, playback: Option<bool>) -> bool {
    spectator || playback == Some(false)
}

/// 12,345.
fn grouped(v: f32) -> String {
    ta_ui::i18n::grouped(v.max(0.0).round() as u64)
}

impl Hud {
    /// The players (a replay, spectating): a card each, their colour, name and side and their
    /// army's worth (a bar against the largest) over what they make a second, their units and
    /// kills and what their factories build.
    pub(super) fn players_plate(&mut self, ui: &mut egui::Ui, vfs: &Vfs, game: &Game) {
        section(ui, "PLAYERS");
        let ctx = ui.ctx().clone();
        let players = super::cast::standings(game);
        let playing: Vec<&super::cast::Standing> = players.iter().filter(|s| game.setup.players.get(s.player as usize).is_some()).collect();
        let most = playing.iter().map(|s| s.army).fold(1.0f32, f32::max);
        let width = ui.available_width();
        let card = 46.0;
        let fit = ((ui.available_height() + 4.0) / (card + 4.0)).floor().max(1.0) as usize;
        ui.spacing_mut().item_spacing.y = 4.0;
        for s in playing.iter().take(fit) {
            let pics: Vec<(Option<super::UnitPic>, f32)> = s.making.iter().take(3).map(|&(kind, done)| (self.unit_pic_of(&ctx, vfs, game, kind, 18.0, s.player), done)).collect();
            let (rect, _) = ui.allocate_exact_size(vec2(width, card), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, 3.0, Color32::from_black_alpha(70));
            p.rect_filled(Rect::from_min_size(rect.min + vec2(0.0, 4.0), vec2(4.0, card - 8.0)), 1.5, s.colour);
            let top = rect.top() + 13.0;
            let name_colour = if s.defeated { pal().steel_dim } else { super::cast::readable(s.colour) };
            let name = p.layout_no_wrap(s.name.clone(), strong(13.5), name_colour);
            let name_width = name.size().x;
            p.galley(pos2(rect.left() + 12.0, top - name.size().y / 2.0), name, Color32::WHITE);
            p.text(pos2(rect.left() + 18.0 + name_width, top + 1.0), Align2::LEFT_CENTER, &s.side, strong(10.0), pal().steel);
            p.text(pos2(rect.right() - 8.0, top), Align2::RIGHT_CENTER, grouped(s.army), strong(13.0), pal().text_bright);
            // The army's worth against the largest, under the name.
            let bar = Rect::from_min_max(pos2(rect.left() + 12.0, top + 9.0), pos2(rect.right() - 8.0, top + 12.0));
            p.rect_filled(bar, 1.0, pal().inset);
            p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * (s.army / most).clamp(0.0, 1.0), bar.height())), 1.0, s.colour);
            let line = rect.bottom() - 11.0;
            let mut x = rect.left() + 12.0;
            for (text, colour) in [(format!("+{:.1}", s.metal), pal().metal_bar), (format!("+{:.0}", s.energy), pal().energy_bar), (tf("{count} units", &[("count", &s.units)]), pal().text), (tf("{count} kills", &[("count", &s.kills)]), pal().accent)] {
                let g = p.layout_no_wrap(text, strong(11.0), colour);
                let w = g.size().x;
                p.galley(pos2(x, line - g.size().y / 2.0), g, colour);
                x += w + 10.0;
            }
            let mut px = rect.right() - 8.0 - 18.0;
            for (pic, done) in pics.iter().rev() {
                if px < x {
                    break;
                }
                let r = Rect::from_min_size(pos2(px, line - 9.0), vec2(18.0, 18.0));
                match pic {
                    Some(pic) => pic.paint(p, r, Color32::WHITE),
                    None => {
                        p.rect_filled(r, 2.0, pal().inset);
                    }
                }
                p.rect_filled(Rect::from_min_size(pos2(r.left(), r.bottom() - 2.0), vec2(r.width() * done, 2.0)), 0.0, pal().good);
                px -= 21.0;
            }
        }
        if playing.len() > fit {
            ui.label(RichText::new(tf("{count} more", &[("count", &(playing.len() - fit))])).font(body(11.5)).color(pal().steel));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A replay and a spectator watch; a saved game catching up with its battle does not (the
    /// players' figures in its record are not the player's to see), nor a battle played.
    #[test]
    fn a_saved_game_catching_up_is_not_watched() {
        assert!(watches(true, None), "spectating");
        assert!(watches(false, Some(false)), "a replay");
        assert!(watches(true, Some(false)));
        assert!(!watches(false, Some(true)), "a saved game catching up");
        assert!(!watches(false, None), "a battle played");
    }
}
