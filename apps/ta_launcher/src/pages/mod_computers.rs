//! The Mods page's computer players (`[[computer_player]]` in a mod's `mod.toml`: docs/MODDING.md,
//! "Computer players of a mod's own"): the details' COMPUTER PLAYERS, a card each (what it plays
//! like, its options with the choice a seat starts with, what it does as an ally, whether the game
//! offers it), how to play with them and what they may reach; PLAY AGAINST IT, which opens the
//! game's skirmish page with one in the seats against the player (`--skirmish-ai`); and what
//! decides whether the game offers one, as the game's `mod_ai::offered` does.

use egui::{CornerRadius, RichText, Stroke, Ui, vec2};
use ta_ui::i18n::{n, t, tf};
use ta_ui::tooltip::TooltipExt as _;
use ta_vfs::mods::{ComputerPlayer, ModManifest};

use super::getmods;
use crate::app::{Action, LauncherApp};
use crate::theme::*;
use crate::widgets::{self, ActionButton};

/// How the game takes a mod's computer player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Standing {
    /// Offered for the computers' seats (once its mod is on).
    Offered,
    /// Offered, but its module is not one the game can start (the mod's check found it): TA
    /// Reborn's own computer player plays its seats.
    CannotStart,
    /// Not offered, and why (marked for translation).
    NotOffered(&'static str),
}

/// How the game takes the computer player `at` of the installed mod `entry`: offered when it is
/// complete ([`ComputerPlayer::complete`]), the first of its id and its module among the mod's
/// files when they were scanned, as the game decides; then, by `report` (the mod's last check),
/// whether its module is one the game can start.
pub(crate) fn standing(entry: &crate::modlist::ModEntry, at: usize, report: Option<&ta_data::validation::Report>) -> Standing {
    let manifest = &entry.info.manifest;
    let player = &manifest.computer_players[at];
    let Some(path) = player.module_path().filter(|_| player.complete()) else {
        return Standing::NotOffered(n("Its id, module or options are not as the game needs them, so the game does not offer it: MOD INFO says what."));
    };
    if manifest.computer_players[..at].iter().any(|other| other.id == player.id) {
        return Standing::NotOffered(n("Another of this mod's computer players has its id, so the game offers only the first."));
    }
    if !entry.modules_found.get(at).copied().unwrap_or(false) {
        return Standing::NotOffered(n("Its module is not among the mod's files, so the game does not offer it: MOD INFO says what."));
    }
    // (No component of the contract, or larger than the game runs: its seats played by TA Reborn's
    // own, `ta_ai_host::Engine::load`.)
    let broken = report.is_some_and(|report| report.issues.iter().any(|issue| {
        issue.severity == ta_data::validation::Severity::Error && matches!(issue.code.as_str(), "computer_player.module" | "computer_player.module_too_large") && issue.path == path
    }));
    if broken { Standing::CannotStart } else { Standing::Offered }
}

/// A computer player's name as the library shows it: the mod's words for it in this language (its
/// id where it has no name).
pub(crate) fn player_name<'a>(manifest: &ModManifest, player: &'a ComputerPlayer) -> &'a str {
    crate::mod_words::own(&manifest.id, if player.name.trim().is_empty() { &player.id } else { &player.name })
}

impl LauncherApp {
    /// The computer players of the installed mod `id` the game offers, by their ids and names, and
    /// why none of them can be played against now: the game cannot start (no install, running,
    /// work under way) or the mod cannot come on.
    pub(super) fn opponents(&self, id: &str) -> (Vec<(String, String, Option<&'static str>)>, Option<String>) {
        let Some(entry) = self.mods.get(id) else { return (Vec::new(), None) };
        let manifest = &entry.info.manifest;
        let report = self.mod_validation.report(id).map(|saved| &saved.report);
        let players = (0..manifest.computer_players.len()).filter_map(|at| {
            let player = &manifest.computer_players[at];
            let why = match standing(entry, at, report) {
                Standing::Offered => None,
                Standing::CannotStart => Some(n("The game cannot start its module: MOD INFO says why.")),
                // (One the game does not offer is no opponent: left out.)
                Standing::NotOffered(_) => return None,
            };
            Some((player.id.clone(), player_name(manifest, player).to_string(), why))
        }).collect();
        (players, self.play_held(id))
    }

    /// Why the game cannot start with the mod `id` on, where it cannot: said on the buttons that would.
    pub(super) fn play_held(&self, id: &str) -> Option<String> {
        if self.detection.install().is_none() { Some(t("Find your Total Annihilation install on the Play page first.").to_string()) }
        else if self.game_running() { Some(t("The game is running.").to_string()) }
        else if let Some(why) = self.start_waits_for() { Some(t(why).to_string()) }
        else { self.switch_blocked(id) }
    }

    /// PLAY AGAINST IT on the details' heading, for a mod that brings computer players the game
    /// offers: the one, or a menu of them (PLAY AGAINST…). Held back, with the reason under the
    /// pointer, while the game cannot start or the mod cannot come on.
    pub(super) fn play_against_button(&self, ui: &mut Ui, id: &str, actions: &mut Vec<Action>) {
        let (players, held) = self.opponents(id);
        let on = self.config.mods.enabled.iter().any(|enabled| enabled == id);
        let tip = |name: &str| if on {
            tf("Open the game's skirmish page with {name} in the seats against you: choose the map and its options there, then start the battle.", &[("name", &name)])
        } else {
            tf("Turn this mod on and open the game's skirmish page with {name} in the seats against you: choose the map and its options there, then start the battle.", &[("name", &name)])
        };
        match players.as_slice() {
            [] => {}
            [(player, name, why)] => {
                let why = held.as_deref().or(why.map(|why| t(why)));
                let button = ui.add_enabled(why.is_none(), ActionButton::primary("PLAY AGAINST IT").height(getmods::BUTTON_HEIGHT));
                let button = match why { Some(why) => button.disabled_tip(why), None => button.hover_tip(tip(name)) };
                if button.clicked() { actions.push(Action::PlayAgainst(id.to_string(), player.clone())); }
            }
            several => {
                let button = ui.add_enabled(held.is_none(), ActionButton::primary("PLAY AGAINST…").height(getmods::BUTTON_HEIGHT));
                let button = match &held { Some(why) => button.disabled_tip(why.as_str()), None => button.hover_tip(t("Choose which of its computer players to play against")) };
                egui::Popup::menu(&button).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).align(egui::emath::RectAlign::BOTTOM_START).show(|ui| {
                    ui.set_min_width(button.rect.width());
                    for (player, name, why) in several {
                        let choice = ui.add_enabled(why.is_none(), egui::Button::new(name.as_str()));
                        let choice = match why { Some(why) => choice.disabled_tip(t(why)), None => choice.hover_tip(tip(name)) };
                        if choice.clicked() {
                            actions.push(Action::PlayAgainst(id.to_string(), player.clone()));
                            ui.close();
                        }
                    }
                });
            }
        }
    }

    /// The details' COMPUTER PLAYERS: a card for each of the installed mod `id`'s, then how to play
    /// with them and what they may reach.
    pub(super) fn computer_players_section(&self, ui: &mut Ui, id: &str) {
        let Some(entry) = self.mods.get(id) else { return };
        let manifest = &entry.info.manifest;
        if manifest.computer_players.is_empty() { return; }
        let on = self.config.mods.enabled.iter().any(|enabled| enabled == id);
        let report = self.mod_validation.report(id).map(|saved| &saved.report);
        ui.add_space(space::S);
        ui.label(widgets::caption(crate::mod_library::computer_players_word(manifest.computer_players.len())));
        for (at, player) in manifest.computer_players.iter().enumerate() {
            let standing = standing(entry, at, report);
            egui::Frame::new().fill(INSET).stroke(Stroke::new(1.0, LINE)).corner_radius(CornerRadius::same(3)).inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.add(egui::Label::new(RichText::new(player_name(manifest, player)).font(strong(15.0)).color(TEXT_BRIGHT)).wrap());
                    let description = crate::mod_words::own(&manifest.id, &player.description);
                    if !description.trim().is_empty() {
                        ui.add(egui::Label::new(RichText::new(description.trim()).font(body(13.0)).color(TEXT)).wrap());
                    }
                    for option in &player.options {
                        options_row(ui, &manifest.id, option);
                    }
                    if player.follows_signals || !player.lines.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                            if player.follows_signals {
                                widgets::tag(ui, "FOLLOWS YOUR SIGNALS", GREEN)
                                    .hover_tip(t("As your ally, it acts on the signals you give your team (Alt+drag on the map: attack, defend, metal, energy), as TA Reborn's own computer players do."));
                            }
                            if !player.lines.is_empty() {
                                widgets::tag(ui, "TALKS IN THE CHAT", SKY).hover_tip(t("It says things of its own in the battle's chat, in your language where its mod translates them."));
                            }
                        });
                    }
                    let (words, colour, mark) = match standing {
                        Standing::Offered if on => (t("Offered for every computer's seat.").to_string(), GREEN, '✓'),
                        Standing::Offered => (t("Offered for every computer's seat once this mod is on.").to_string(), STEEL, '·'),
                        Standing::CannotStart => (t("The game cannot start its module: TA Reborn's own computer player plays its seats instead. MOD INFO says why.").to_string(), AMBER, '!'),
                        Standing::NotOffered(why) => (t(why).to_string(), RED, '×'),
                    };
                    widgets::status_label(ui, &words, colour, mark);
                });
            ui.add_space(space::XS);
        }
        let how = match (on, manifest.computer_players.len()) {
            (true, 1) => t("Choose it for any computer's seat, enemy or ally, on the skirmish page or in a multiplayer lobby: its options show under it there. In a multiplayer battle, every player needs this mod on."),
            (true, _) => t("Choose them for any computer's seat, enemy or ally, on the skirmish page or in a multiplayer lobby: their options show under them there. In a multiplayer battle, every player needs this mod on."),
            (false, 1) => t("Turn this mod on, then choose its computer player for any computer's seat, enemy or ally, on the skirmish page or in a multiplayer lobby: its options show under it there. In a multiplayer battle, every player needs this mod on."),
            (false, _) => t("Turn this mod on, then choose its computer players for any computer's seat, enemy or ally, on the skirmish page or in a multiplayer lobby: their options show under them there. In a multiplayer battle, every player needs this mod on."),
        };
        ui.add(egui::Label::new(RichText::new(how).font(body(12.5)).color(STEEL)).wrap());
        ui.add(egui::Label::new(RichText::new(t("A mod's computer players run in a sandbox: they see only what their side sees, and cannot reach your files or the internet.")).font(body(12.5)).color(STEEL)).wrap());
    }
}

/// An option of a computer player: its name (what it means under the pointer), then its choices,
/// the one a seat starts with lit. The mod's words, as the game's skirmish page shows them (its
/// `lang/`'s, else as written: never the interface's translations).
fn options_row(ui: &mut Ui, mod_id: &str, option: &ta_vfs::mods::ComputerOption) {
    let first = option.default_choice().map(|choice| choice.id.as_str());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let name = crate::mod_words::own(mod_id, if option.name.trim().is_empty() { &option.id } else { &option.name });
        let label = ui.label(RichText::new(ta_ui::i18n::upper(name.trim())).font(strong(11.0)).color(STEEL).extra_letter_spacing(ta_ui::i18n::tracking(1.0)));
        let description = crate::mod_words::own(mod_id, &option.description);
        if !description.trim().is_empty() { label.hover_tip(description.trim()); }
        for choice in &option.choices {
            let words = crate::mod_words::own(mod_id, if choice.name.trim().is_empty() { &choice.id } else { &choice.name });
            if first == Some(choice.id.as_str()) {
                widgets::tag_words(ui, words.trim(), SKY).hover_tip(t("A seat starts with this choice: change it on the skirmish page."));
            } else {
                widgets::tag_words(ui, words.trim(), STEEL_DIM);
            }
        }
    });
}
