//! Campaign page: campaigns and missions (each won opens the next, `ta_config::CampaignProgress`); the
//! chosen one's ground on the sand table over its briefing, TA's picture of it, its objectives, the
//! difficulty and the way in.

use std::collections::HashMap;

use egui::{Color32, Rect, RichText, Sense, Shape, Stroke, pos2, vec2};
use ta_data::mission::{BriefColor, Goal, Mission};
use ta_ui::panel::{self, Exit, Panel};
use ta_ui::scroll::{self, Behind};
use ta_ui::widgets::{self as w, ListLook};

use crate::page_fit::PageFit;
use crate::setup::{Assets, GameSetup};
use crate::theme::*;

const DIFFICULTIES: [&str; 3] = ["Easy", "Medium", "Hard"];

// (One action a frame at most: the size difference between its variants costs nothing.)
#[allow(clippy::large_enum_variant)]
pub enum CampaignAction {
    None,
    Back,
    Start(GameSetup),
    /// Play (or with `None`, stop) a briefing narration by VFS path.
    Narrate(Option<String>),
}

#[derive(Default)]
pub struct CampaignPage {
    pub campaign: usize,
    pub mission: usize,
    difficulty: usize,
    missions: HashMap<String, Option<Mission>>,
    briefings: Briefings,
    glamour: HashMap<String, Option<egui::TextureHandle>>,
    /// The mission's briefing, as it plays before the mission starts.
    briefing: Option<crate::briefing::Briefing>,
    /// Captures: the chosen mission's briefing opens at once (`--open briefing`).
    pub auto_brief: bool,
    /// The page has just come into view: the list scrolls to the mission chosen (once).
    pub reveal: bool,
    /// Why each mission can't be played at each difficulty with the mods that are on (`None`: it
    /// can be), as asked once ([`not_playable`]).
    not_playable: HashMap<(String, usize), Option<String>>,
}

impl CampaignPage {
    /// Selects a campaign (by id) and mission, e.g. the next one after a victory.
    pub fn select(&mut self, assets: &Assets, campaign: &str, mission: usize) {
        if let Some(i) = assets.campaigns.iter().position(|c| c.id == campaign) {
            self.campaign = i;
            self.mission = mission.min(assets.campaigns[i].missions.len().saturating_sub(1));
        }
    }

    pub fn set_difficulty(&mut self, name: &str) {
        self.difficulty = DIFFICULTIES.iter().position(|d| d.eq_ignore_ascii_case(name)).unwrap_or(1);
    }

    pub fn difficulty(&self) -> &'static str {
        DIFFICULTIES[self.difficulty.min(2)]
    }

    fn mission<'a>(&'a mut self, assets: &Assets, file: &str) -> Option<&'a Mission> {
        self.missions.entry(file.to_string()).or_insert_with(|| Mission::load(&assets.vfs, file)).as_ref()
    }

    /// The map mission `file` is fought on.
    pub fn ground(&mut self, assets: &Assets, file: &str) -> String {
        self.mission(assets, file).map_or_else(|| file.rsplit_once('.').map_or(file, |(stem, _)| stem).to_string(), map_name)
    }

    fn glamour(&mut self, ctx: &egui::Context, assets: &Assets, name: &str) -> Option<egui::TextureHandle> {
        if name.is_empty() {
            return None;
        }
        self.glamour
            .entry(name.to_string())
            .or_insert_with(|| {
                // (Cleaned of its palette's dither.)
                let color = crate::picture::read(&assets.vfs, &format!("bitmaps/glamour/{}.pcx", name.to_ascii_lowercase()))?;
                Some(ctx.load_texture(format!("glamour-{name}"), color, egui::TextureOptions::LINEAR))
            })
            .clone()
    }

    pub fn draw(&mut self, ui: &mut egui::Ui, assets: &Assets, progress: &ta_config::CampaignProgress) -> CampaignAction {
        // The briefing, once the mission is chosen: the transmission, then the mission.
        if let Some(b) = self.briefing.as_mut() {
            return match b.draw(ui, assets) {
                crate::briefing::BriefingAction::None => CampaignAction::None,
                crate::briefing::BriefingAction::Narrate(n) => CampaignAction::Narrate(n),
                crate::briefing::BriefingAction::Back => {
                    self.briefing = None;
                    CampaignAction::Narrate(None)
                }
                crate::briefing::BriefingAction::Begin => {
                    let setup = b.setup.clone();
                    self.briefing = None;
                    CampaignAction::Start(setup)
                }
            };
        }
        let mut action = CampaignAction::None;
        let ctx = ui.ctx().clone();
        if assets.campaigns.is_empty() {
            return CampaignAction::Back;
        }
        self.campaign = self.campaign.min(assets.campaigns.len() - 1);
        let campaign = assets.campaigns[self.campaign].clone();
        let done_count = progress.won(&campaign.id).min(campaign.missions.len());
        let subtitle = ta_ui::i18n::tf("{campaign} · {done} OF {total} MISSIONS COMPLETE", &[("campaign", &ta_ui::i18n::upper(&campaign_title(&campaign.title))), ("done", &done_count), ("total", &campaign.missions.len())]);
        // As tall as the screen leaves it: the ground is given what the words under it leave.
        let fit = PageFit::new(&ctx, "campaign", BODY);
        let page = Panel::new("CAMPAIGN").subtitle(&subtitle).width(fit.width).exit(Exit::Back);
        let response = panel::page(&ctx, "campaign", page, |ui| {
            let top = ui.cursor().top();
            let foot = top + fit.body;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                ui.vertical(|ui| {
                    ui.set_width(LIST);
                    ui.spacing_mut().item_spacing.x = 8.0;
                    self.mission_list(ui, assets, &campaign, progress, foot);
                });
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let open = progress.is_open(&campaign.id, self.mission);
                    if let Some(start) = self.mission_pane(ui, assets, &campaign, open, &fit, foot) {
                        action = start;
                    }
                });
            });
            ui.min_rect().bottom().max(foot) - top
        });
        fit.drawn(&ctx, response.rect.height(), response.inner);
        if response.exit {
            action = CampaignAction::Back;
        }
        action
    }

    /// The campaigns, and the missions of the one chosen, down to `foot`.
    fn mission_list(&mut self, ui: &mut egui::Ui, assets: &Assets, campaign: &ta_data::mission::Campaign, progress: &ta_config::CampaignProgress, foot: f32) {
        panel::section(ui, "OPERATIONS");
        egui::ComboBox::from_id_salt("campaign").width(LIST).selected_text(RichText::new(campaign_title(&campaign.title)).font(strong(14.0))).show_list(ui, |ui| {
            for (i, c) in assets.campaigns.iter().enumerate() {
                let label = format!("{}   ·   {}/{}", campaign_title(&c.title), progress.won(&c.id).min(c.missions.len()), c.missions.len());
                if ui.selectable_label(i == self.campaign, label).clicked() && i != self.campaign {
                    self.campaign = i;
                    self.mission = next_mission(progress, c);
                }
            }
        });
        ui.add_space(6.0);
        // Up and down the missions open to play, the arrow keys (brought into view).
        let open: Vec<usize> = (0..campaign.missions.len()).filter(|&i| progress.is_open(&campaign.id, i)).collect();
        let next = progress.next(&campaign.id, campaign.missions.len());
        if let Some(to) = panel::step_through(&open, self.mission, panel::list_arrows(ui)) {
            self.mission = to;
            self.reveal = true;
        }
        let reveal = std::mem::take(&mut self.reveal);
        panel::well(ui, |ui| {
            // Down to the foot (the well's margin under it), in whole rows.
            let room = (foot - 6.0 - ui.cursor().top()).max(200.0);
            ui.set_min_height(room);
            let height = scroll::whole_rows(room, panel::LIST_ROW + 1.0, 1.0);
            let area = egui::ScrollArea::vertical().max_height(height).min_scrolled_height(height).auto_shrink([false, false]);
            scroll::show(ui, area, Behind::Well, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                for (i, m) in campaign.missions.iter().enumerate() {
                    let locked = !open.contains(&i);
                    let name = if m.name.is_empty() { m.file.trim_end_matches(".ota").to_string() } else { mission_title(&m.name) };
                    // (One open to play that is neither won nor next has nothing to it.)
                    let status = if progress.is_won(&campaign.id, i) {
                        Some(RichText::new(ta_ui::i18n::t("DONE")).font(strong(11.0)).color(GREEN))
                    } else if locked {
                        Some(RichText::new(ta_ui::i18n::t("LOCKED")).font(strong(11.0)))
                    } else {
                        (next == Some(i)).then(|| RichText::new(ta_ui::i18n::t("NEXT")).font(strong(11.0)).color(CREAM))
                    };
                    let row = panel::numbered_row(ui, i == self.mission, !locked, i + 1, campaign.missions.len(), RichText::new(name), status);
                    if reveal && i == self.mission {
                        scroll::centre_row(ui, &row);
                    }
                    if row.clicked() {
                        self.mission = i;
                    }
                }
            });
        });
    }

    /// The mission chosen, down to `foot`: its title over the ground it is fought on and its
    /// briefing, TA's picture of it, what it asks, and the way in (once it is `open` to play).
    fn mission_pane(&mut self, ui: &mut egui::Ui, assets: &Assets, campaign: &ta_data::mission::Campaign, open: bool, fit: &PageFit, foot: f32) -> Option<CampaignAction> {
        let ctx = ui.ctx().clone();
        let entry = campaign.missions.get(self.mission).cloned()?;
        let Some(mission) = self.mission(assets, &entry.file).cloned() else {
            ui.label(RichText::new(ta_ui::i18n::tf("Mission file {file} is missing.", &[("file", &entry.file)])).color(RED));
            return None;
        };
        let mut place = ta_ui::i18n::tf("MISSION {n} OF {total}", &[("n", &(self.mission + 1)), ("total", &campaign.missions.len())]);
        if !mission.planet.is_empty() {
            place = format!("{place} · {}", ta_ui::i18n::upper(ta_ui::i18n::td(&mission.planet)));
        }
        ui.label(w::caption(&place).color(CREAM));
        let title = mission_title(if entry.name.is_empty() { &mission.name } else { &entry.name });
        w::fitted_title(ui, &title, 32.0, TEXT_BRIGHT);
        ui.add_space(4.0);
        let mut action = None;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            let middle = ui.available_width() - GAP - CARD;
            ui.vertical(|ui| {
                ui.set_width(middle);
                ui.spacing_mut().item_spacing.x = 8.0;
                self.mission_ground(ui, assets, &mission, foot);
            });
            ui.vertical(|ui| {
                ui.set_width(CARD);
                ui.spacing_mut().item_spacing.x = 8.0;
                let why_not = self.not_playable.entry((entry.file.clone(), self.difficulty)).or_insert_with(|| not_playable(assets, &mission, DIFFICULTIES[self.difficulty.min(2)])).clone();
                if self.mission_card(ui, assets, &mission, open, why_not.as_deref(), fit, foot)
                    && let Some(setup) = GameSetup::mission(assets, campaign, self.mission, self.difficulty())
                {
                    let glamour = self.glamour(&ctx, assets, &mission.glamour);
                    let b = crate::briefing::Briefing::new(assets, setup, &campaign.side, self.mission + 1, campaign.missions.len(), &title, &mission, self.difficulty(), glamour);
                    action = Some(CampaignAction::Narrate(b.narration()));
                    self.briefing = Some(b);
                }
            });
        });
        action
    }

    /// The mission's ground on the sand table, the player's forces and the ground its goals mark on
    /// it, and its briefing under it, as tall as its words.
    fn mission_ground(&mut self, ui: &mut egui::Ui, assets: &Assets, mission: &Mission, foot: f32) {
        let brief = self.briefings.get(&assets.vfs, &mission.brief);
        // (Between the two: a gap, the briefing's heading and its well's margins.)
        let heading = 24.0 + 2.0 * ui.spacing().item_spacing.y + 16.0;
        let free = foot - ui.cursor().top() - heading - 12.0;
        let words = if brief.is_empty() { BRIEF_LINE } else { ui.painter().layout_job(briefing_job(&brief, ui.available_width() - 12.0 - 16.0)).size().y };
        let room = (free - GROUND).max(5.0 * BRIEF_LINE + 8.0);
        let tall = if words + 8.0 <= room { words + 8.0 } else { scroll::whole_lines(room, BRIEF_LINE, 4.0) };
        let (frame, _) = ui.allocate_exact_size(vec2(ui.available_width(), (free - tall).max(180.0).floor()), Sense::hover());
        self.mission_map(ui, assets, mission, frame);
        let from = ui.cursor().top();
        panel::section(ui, "BRIEFING");
        // (The heading as tall as it came out this time: the well still ends on the page's foot.)
        let tall = tall + (heading - ui.spacing().item_spacing.y - (ui.cursor().top() - from)).min(0.0);
        let area = egui::ScrollArea::vertical().id_salt(("brief", &mission.file)).max_height(tall).min_scrolled_height(tall).auto_shrink([false, false]);
        scroll::text_well(ui, area, egui::Margin::symmetric(8, 4), |ui| {
            if brief.is_empty() {
                ui.label(RichText::new(ta_ui::i18n::t("No briefing for this mission.")).color(STEEL));
            } else {
                briefing_text(ui, &brief);
            }
        });
    }

    fn mission_map(&mut self, ui: &mut egui::Ui, assets: &Assets, mission: &Mission, frame: Rect) {
        let Some(placed) = crate::sand_table::show(ui, assets, "campaign", &map_name(mission), frame) else {
            ui.painter().add(ta_ui::metal::well(frame.shrink(5.0), INSET));
            return;
        };
        mark_mission(ui, assets, &placed, &mission.victory, &mission.defeat, &crate::briefing::forces(mission, self.difficulty()));
    }

    /// TA's picture of the mission, what it asks, its difficulty and the way in; true when it is to
    /// start. (`open`: the campaign has got to it, or every mission is unlocked. `why_not`: why the
    /// mods that are on can't play it.)
    #[allow(clippy::too_many_arguments)]
    fn mission_card(&mut self, ui: &mut egui::Ui, assets: &Assets, mission: &Mission, open: bool, why_not: Option<&str>, fit: &PageFit, foot: f32) -> bool {
        let ctx = ui.ctx().clone();
        let (below, asks) = (fit.part(&ctx, "the card's foot", 126.0), fit.part(&ctx, "the goals", 130.0));
        let top = ui.cursor().top();
        // The picture whole where there is room for it over the goals, else a band across it.
        if let Some(tex) = self.glamour(&ctx, assets, &mission.glamour) {
            let across = ui.available_width() - 10.0;
            let whole = across * tex.size_vec2().y / tex.size_vec2().x.max(1.0);
            let tall = (foot - below - asks - top - 24.0).clamp(96.0_f32.min(whole), whole).floor();
            let (cell, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall + 10.0), Sense::hover());
            let share = (1.0 - tall / whole) * 0.5;
            ui.painter().image(tex.id(), cell.shrink(5.0), Rect::from_min_max(pos2(0.0, share), pos2(1.0, 1.0 - share)), Color32::WHITE);
            ui.painter().add(ta_ui::metal::bezel(ui.ctx(), cell.shrink(5.0), 4.0, true));
        }
        let from = ui.cursor().top();
        panel::section(ui, "OBJECTIVES");
        let room = (foot - below - ui.cursor().top() - 6.0).max(90.0);
        let goals = scroll::show(ui, egui::ScrollArea::vertical().id_salt(("mission_goals", &mission.file)).max_height(room).auto_shrink([false, true]), Behind::Plate, |ui| {
            objectives(ui, &mission.victory, &mission.defeat, assets);
        });
        fit.measured(&ctx, "the goals", 130.0, ui.min_rect().bottom() - from + (goals.content_size.y - goals.inner_rect.height()).max(0.0));
        let at = ui.cursor().top();
        ui.add_space((foot - below - at).max(0.0));
        let from = ui.cursor().top();
        // A mission the mods that are on can't play: said so, and not offered.
        if let Some(why) = why_not {
            ui.label(RichText::new(ta_ui::i18n::t(NOT_PLAYABLE)).font(strong(13.0)).color(RED));
            ui.add(egui::Label::new(RichText::new(why).color(Color32::from_rgb(236, 150, 136))).wrap());
            ui.add_space(6.0);
        }
        ui.add_space(8.0);
        ui.label(w::caption("DIFFICULTY"));
        w::segmented_fill(ui, &mut self.difficulty, &[(0, "EASY"), (1, "NORMAL"), (2, "HARD")]);
        ui.add_space(8.0);
        // The briefing first, as TA gave it; the mission when the player is ready, once it is open.
        // (Captures' `--open briefing` opens any mission's.)
        let startable = open && why_not.is_none();
        let start = panel::hero_button(ui, "START MISSION", vec2(ui.available_width(), 58.0), startable);
        ta_ui::seasonal::way_on(ui.painter(), start.rect);
        let start = match why_not {
            Some(why) => start.on_hover_text(why),
            None if startable => start.on_hover_text(ta_ui::i18n::t("The briefing, then the mission")),
            None => start.on_hover_text(ta_ui::i18n::t(LOCKED)),
        };
        fit.measured(&ctx, "the card's foot", 126.0, ui.min_rect().bottom() - from);
        start.clicked() || std::mem::take(&mut self.auto_brief) && why_not.is_none()
    }
}

/// What a mission marks on its map: the ground its goals name in cream and the lines its units are
/// to cross (one the enemy's must not, in red), what each asks under the pointer; the player's
/// `forces`, each unit a dot of their colour lying on the ground, and a pin where most of them stand.
pub(crate) fn mark_mission(ui: &egui::Ui, assets: &Assets, placed: &crate::map_preview::Placed, victory: &[Goal], defeat: &[Goal], forces: &[(f32, f32)]) {
    use ta_data::mission::Toward;
    let painter = ui.painter_at(placed.rect);
    let time = (!ta_ui::motion::still(ui.ctx())).then(|| ui.input(|i| i.time));
    let mut pointed = false;
    for (i, goal) in victory.iter().chain(defeat).enumerate() {
        let mark = match goal {
            Goal::MoveUnitToRadius { x, z, radius, .. } => {
                placed.mark_ground(&painter, (*x, *z), *radius, CREAM_BRIGHT, time.map(|t| (t * 0.45).fract() as f32));
                let across = 2.0 * (*radius * placed.scale_at(*x, *z)).max(12.0);
                Rect::from_center_size(placed.at(*x, *z), vec2(across, across))
            }
            Goal::UnitTypePasses { line, .. } | Goal::AnyUnitPasses(line) => {
                let (w, h) = placed.area();
                let on = |v: f32, side: f32| v.clamp(0.0, side);
                // (The line, its middle, and a place well beyond it on the way that counts.)
                let (a, b, middle, beyond) = match line.toward {
                    Toward::East => ((on(line.at, w), 0.0), (on(line.at, w), h), (on(line.at, w), h * 0.5), (w * 4.0, h * 0.5)),
                    Toward::West => ((on(line.at, w), 0.0), (on(line.at, w), h), (on(line.at, w), h * 0.5), (-w * 4.0, h * 0.5)),
                    Toward::South => ((0.0, on(line.at, h)), (w, on(line.at, h)), (w * 0.5, on(line.at, h)), (w * 0.5, h * 4.0)),
                    Toward::North => ((0.0, on(line.at, h)), (w, on(line.at, h)), (w * 0.5, on(line.at, h)), (w * 0.5, -h * 4.0)),
                };
                let colour = if goal.is_victory() { CREAM_BRIGHT } else { RED };
                placed.mark_line(&painter, a, b, colour);
                placed.advance(&painter, middle, beyond, colour, time);
                Rect::from_center_size(placed.at(middle.0, middle.1), vec2(44.0, 44.0))
            }
            _ => continue,
        };
        pointed |= ui.interact(mark.intersect(placed.rect), ui.id().with(("mission_mark", i)), Sense::hover()).on_hover_text(describe(goal, assets)).hovered();
    }
    let ours = crate::palette::team_color(0);
    for &(x, z) in forces {
        painter.circle(placed.at(x, z), 2.6, ours.lerp_to_gamma(Color32::WHITE, 0.25), Stroke::new(1.0, Color32::from_black_alpha(200)));
    }
    if let Some((x, z)) = crate::briefing::most_of(forces) {
        const MARKER: f32 = 11.0;
        let c = placed.marker_at(x, z, MARKER);
        placed.pin(&painter, x, z, MARKER, ours);
        crate::map_preview::plate(&painter, c, MARKER - 1.5, ours);
        let text = w::fitted_galley(ui, |size| RichText::new(ta_ui::i18n::t("YOU")).font(strong(size)), 8.5, 2.0 * MARKER - 6.0, 0.7);
        painter.galley_with_override_text_color((c - text.size() / 2.0).round(), text, Color32::WHITE);
        let mark = Rect::from_center_size(c, vec2(2.0 * MARKER + 4.0, 2.0 * MARKER + 4.0));
        pointed |= ui.interact(mark, ui.id().with("mission_mark_forces"), Sense::hover()).on_hover_text(ta_ui::i18n::t("Your forces")).hovered();
    }
    if !pointed {
        placed.hint(ui, "mission_map_picture", "");
    }
}

/// Whether one of a mission's goals names a place on its map ([`mark_mission`] marks it).
pub(crate) fn marks_a_place(goals: &[Goal]) -> bool {
    goals.iter().any(|g| matches!(g, Goal::MoveUnitToRadius { .. } | Goal::UnitTypePasses { .. } | Goal::AnyUnitPasses(_)))
}

/// The page's columns: the list's width, the card's, the gap between two, and how tall they stand
/// at the least and at the most; the least the mission's ground is given, a long briefing scrolling
/// under it.
const LIST: f32 = 316.0;
const CARD: f32 = 306.0;
const GAP: f32 = 24.0;
const BODY: (f32, f32) = (480.0, 760.0);
const GROUND: f32 = 250.0;

/// The mission a campaign goes on with; once all of them are won, its last.
pub(crate) fn next_mission(progress: &ta_config::CampaignProgress, campaign: &ta_data::mission::Campaign) -> usize {
    let missions = campaign.missions.len();
    progress.next(&campaign.id, missions).unwrap_or(missions.saturating_sub(1))
}

/// The title of what the game says of a mission it can't play ([`not_playable`]).
pub const NOT_PLAYABLE: &str = ta_ui::i18n::n("MISSION NOT PLAYABLE");

/// What opens a locked one: here, and where the timeline shows one.
pub const LOCKED: &str = ta_ui::i18n::n("Win the mission before it first, or turn on UNLOCK ALL MISSIONS under CHEATS in a battle");

/// The map a mission is fought on (its file's stem).
fn map_name(mission: &Mission) -> String {
    mission.map_path().trim_start_matches("maps/").trim_end_matches(".tnt").to_string()
}

/// Why a mission can't be played with the game's data as it stands, the mods that are on in it
/// (`ta_sim::mission::unplayable`), in the player's words; `None` when it can be. Asked before the
/// campaign page offers a mission and before a mission starts: played, it would be decided at
/// its first look at its goals (lost to `AllUnitsKilled` with nothing placed, the way every
/// mission of TA: Escalation's was until its units were read where it keeps them).
pub fn not_playable(assets: &Assets, mission: &Mission, difficulty: &str) -> Option<String> {
    let schema = mission.schema(difficulty)?;
    let why = ta_sim::mission::unplayable(mission, schema, &assets.types)?;
    Some(not_playable_text(&why, !assets.mods.mods().is_empty()))
}

/// [`not_playable`]'s words for `why`, the mods on or not.
pub(crate) fn not_playable_text(why: &ta_sim::mission::Unplayable, mods_on: bool) -> String {
    use ta_sim::mission::Unplayable;
    // (The first few names: enough to tell what is missing.)
    let names = |names: &[String]| {
        let mut list = names.iter().take(6).cloned().collect::<Vec<_>>().join(", ");
        if names.len() > 6 {
            list.push_str(", …");
        }
        list
    };
    let text = match why {
        Unplayable::NoUnits => return ta_ui::i18n::t("This mission gives you no units to play with, so it can't be played.").to_string(),
        Unplayable::UnitsMissing(units) => {
            ta_ui::i18n::tf("The units this mission gives you are not in the game with the mods that are on ({units}), so it can't be played.", &[("units", &names(units))])
        }
        Unplayable::CommanderMissing(units) => {
            ta_ui::i18n::tf("Your Commander in this mission is not in the game with the mods that are on ({units}), so it can't be played.", &[("units", &names(units))])
        }
        Unplayable::Unwinnable(units) => {
            ta_ui::i18n::tf("The units that win this mission are not in the game with the mods that are on ({units}), so it can't be played.", &[("units", &names(units))])
        }
    };
    if mods_on { format!("{text} {}", ta_ui::i18n::t("Turn the mods off in the launcher to play it.")) } else { text }
}

/// A mission the game's data can't play, and why ([`not_playable`]): what [`crate::game::Game::new`]
/// refuses to start, for the menu to say.
#[derive(Debug)]
pub struct MissionNotPlayable(pub String);

impl std::fmt::Display for MissionNotPlayable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for MissionNotPlayable {}

/// A mission's name as the interface shows it: in the player's language where a mod or the original's
/// own files have it (`ta_ui::i18n::td`, by the name as the data gives it), without its number
/// ([`strip_number`]).
pub(crate) fn mission_title(name: &str) -> String {
    strip_number(ta_ui::i18n::td(name)).into_owned()
}

/// A campaign's title as the interface shows it: in the player's language where a mod translates
/// it, its spaced hyphens dashes ([`dashes`]).
pub(crate) fn campaign_title(title: &str) -> String {
    dashes(ta_ui::i18n::td(title)).into_owned()
}

/// A mission's briefing (`brief`, its file's stem) as the interface shows it: its paragraphs in
/// the player's language where a mod translates them (`ta_ui::i18n::td`) or the original's own files
/// have it, TA's markup and all.
pub fn briefing(vfs: &ta_vfs::Vfs, brief: &str) -> Vec<(BriefColor, String)> {
    ta_data::mission::briefing_in(vfs, brief, &ta_ui::i18n::language(), &|line| ta_ui::i18n::td(line).to_string()).unwrap_or_default()
}

/// Briefings as the interface shows them ([`briefing`]), each read once while the data's
/// translations stay as they are (`ta_ui::i18n::data_generation`): in another language, read
/// again.
#[derive(Default)]
pub struct Briefings {
    read_in: u32,
    kept: HashMap<String, Vec<(BriefColor, String)>>,
}

impl Briefings {
    pub fn get(&mut self, vfs: &ta_vfs::Vfs, brief: &str) -> Vec<(BriefColor, String)> {
        let now = ta_ui::i18n::data_generation();
        if self.read_in != now {
            self.kept.clear();
            self.read_in = now;
        }
        self.kept.entry(brief.to_string()).or_insert_with(|| briefing(vfs, brief)).clone()
    }

    /// A briefing given as it is (tests).
    #[cfg(test)]
    pub fn insert(&mut self, brief: &str, text: Vec<(BriefColor, String)>) {
        self.read_in = ta_ui::i18n::data_generation();
        self.kept.insert(brief.to_string(), text);
    }
}

/// A mission name without the number TA's campaign files put in front ("1: A Hero Returns").
pub(crate) fn strip_number(name: &str) -> std::borrow::Cow<'_, str> {
    let digits = name.len() - name.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    dashes(match name[digits..].strip_prefix(':') {
        Some(rest) if digits > 0 => rest.trim_start(),
        _ => name,
    })
}

/// A title from the game data with an en dash where its writers typed a spaced hyphen
/// ("Hydross – The Search Begins!", "Arm Campaign – Core Contingency").
pub(crate) fn dashes(title: &str) -> std::borrow::Cow<'_, str> {
    if title.contains(" - ") { title.replace(" - ", " \u{2013} ").into() } else { title.into() }
}

/// A goal of a mission's or a scenario's: what wins it after a cream diamond, what loses it after a
/// red cross.
pub fn goal_row(ui: &mut egui::Ui, text: &str, win: bool) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(14.0, 18.0), Sense::hover());
        let c = r.center();
        if win {
            ui.painter().add(Shape::convex_polygon(vec![pos2(c.x, c.y - 5.0), pos2(c.x + 5.0, c.y), pos2(c.x, c.y + 5.0), pos2(c.x - 5.0, c.y)], CREAM, Stroke::NONE));
        } else {
            let s = Stroke::new(1.8, RED);
            ui.painter().line_segment([c + vec2(-4.0, -4.0), c + vec2(4.0, 4.0)], s);
            ui.painter().line_segment([c + vec2(4.0, -4.0), c + vec2(-4.0, 4.0)], s);
        }
        ui.add(egui::Label::new(RichText::new(text).color(if win { TEXT_BRIGHT } else { Color32::from_rgb(236, 150, 136) })).wrap());
    });
}

/// A mission's goals ([`goal_row`]).
pub fn objectives(ui: &mut egui::Ui, victory: &[Goal], defeat: &[Goal], assets: &Assets) {
    for g in victory {
        goal_row(ui, &describe(g, assets), true);
    }
    for g in defeat {
        goal_row(ui, &ta_ui::i18n::tf("Fail if {goal}", &[("goal", &describe(g, assets))]), false);
    }
}

/// The height of a line of [`briefing_text`].
pub const BRIEF_LINE: f32 = 21.0;

/// Renders briefing text with TA's yellow/red highlights.
pub fn briefing_text(ui: &mut egui::Ui, brief: &[(BriefColor, String)]) {
    ui.label(briefing_job(brief, ui.available_width()));
}

/// The words of [`briefing_text`], laid out `width` wide.
fn briefing_job(brief: &[(BriefColor, String)], width: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = width;
    for (color, text) in brief {
        let c = match color {
            BriefColor::Plain => TEXT,
            BriefColor::Yellow => CREAM_BRIGHT,
            BriefColor::Red => RED,
        };
        job.append(text, 0.0, egui::TextFormat { font_id: body(15.0), color: c, line_height: Some(BRIEF_LINE), ..Default::default() });
    }
    job
}

/// A mission goal in plain words.
pub fn describe(goal: &Goal, assets: &Assets) -> String {
    describe_in(goal, &assets.data)
}

/// [`describe`] with the units named from `data` (a battle's own: the companion screen's goals).
pub fn describe_in(goal: &Goal, data: &ta_data::GameData) -> String {
    let name = |u: &str| data.unit(u).map(|d| ta_ui::i18n::td(&d.display_name).to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| u.to_string());
    let time = |s: f32| {
        let s = s.max(0.0) as u32;
        format!("{}:{:02}", s / 60, s % 60)
    };
    use ta_data::mission::Toward;
    use ta_ui::i18n::{n, t, tf};
    match goal {
        Goal::DestroyAllUnits => t("Destroy all enemy units").into(),
        Goal::KillAllMobileUnits => t("Destroy all enemy mobile units").into(),
        Goal::KillEnemyCommander => t("Destroy the enemy Commander").into(),
        Goal::KillUnitType { unit, count } if *count <= 1 => tf("Destroy the {unit}", &[("unit", &name(unit))]),
        Goal::KillUnitType { unit, count } => tf("Destroy {n} × {unit}", &[("n", count), ("unit", &name(unit))]),
        Goal::KillAllOfType(unit) => tf("Destroy every {unit}", &[("unit", &name(unit))]),
        Goal::CaptureUnitType(unit) => tf("Capture the {unit}", &[("unit", &name(unit))]),
        Goal::BuildUnitType(unit) => tf("Build a {unit}", &[("unit", &name(unit))]),
        // A building named: one raised there (Guardian Hill's Punisher).
        Goal::MoveUnitToRadius { unit: Some(unit), .. } if data.unit(unit).is_some_and(|d| !d.can_fly && (!d.can_move || d.max_velocity <= 0.0)) => {
            tf("Build a {unit} in the marked area", &[("unit", &name(unit))])
        }
        Goal::MoveUnitToRadius { unit: Some(unit), .. } => tf("Bring the {unit} to the marked area", &[("unit", &name(unit))]),
        Goal::MoveUnitToRadius { unit: None, .. } => t("Get a unit to the marked area").into(),
        Goal::UnitTypePasses { unit, line } => {
            let text = match line.toward {
                Toward::North => n("Get a {unit} through to the north"),
                Toward::South => n("Get a {unit} through to the south"),
                Toward::East => n("Get a {unit} through to the east"),
                Toward::West => n("Get a {unit} through to the west"),
            };
            tf(text, &[("unit", &name(unit))])
        }
        Goal::VictoryTimer(s) => tf("Hold out for {time}", &[("time", &time(*s))]),
        Goal::AllUnitsKilled => t("all your units are destroyed").into(),
        Goal::CommanderKilled => t("your Commander is destroyed").into(),
        Goal::AllUnitsKilledOfType(unit) => tf("the {unit} is destroyed", &[("unit", &name(unit))]),
        Goal::UnitTypeKilled { unit, count } if *count <= 1 => tf("you lose the {unit}", &[("unit", &name(unit))]),
        Goal::UnitTypeKilled { unit, count } => tf("you lose {n} × {unit}", &[("n", count), ("unit", &name(unit))]),
        Goal::AnyUnitPasses(line) => t(match line.toward {
            Toward::North => n("an enemy unit breaks through to the north"),
            Toward::South => n("an enemy unit breaks through to the south"),
            Toward::East => n("an enemy unit breaks through to the east"),
            Toward::West => n("an enemy unit breaks through to the west"),
        })
        .into(),
        Goal::DeathTimer(s) => tf("time runs out ({time})", &[("time", &time(*s))]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use ta_data::mission::{Campaign, CampaignEntry};

    #[test]
    fn campaign_columns_survive_panel_moves_and_window_resizes() {
        let vfs = Arc::new(ta_vfs::Vfs::new());
        let data = Arc::new(ta_data::GameData::load(&vfs));
        let types = Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let assets = Assets {
            vfs, data, types, maps: Vec::new(), selectable_maps: Vec::new(), data_hash: 0,
            compatibility: Default::default(), mods: Default::default(),
            campaigns: vec![Campaign { id: "test".into(), title: "Test campaign".into(), side: "ARM".into(),
                missions: vec![CampaignEntry { file: "test.ota".into(), name: "First mission".into() }] }],
        };
        let mut page = CampaignPage::default();
        page.missions.insert("test.ota".into(), Some(Mission { name: "First mission".into(), brief: "test".into(),
            victory: vec![Goal::DestroyAllUnits], ..Default::default() }));
        page.briefings.insert("test", vec![(BriefColor::Plain, "Briefing line\n".repeat(40))]);
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        ta_ui::motion::set_reduced(&ctx, true);
        let progress = ta_config::CampaignProgress::default();
        let mut time = 0.0;
        for (y, size) in [(0.0, vec2(1280.0, 900.0)), (2048.0, vec2(940.0, 600.0)), (0.0, vec2(1600.0, 900.0)), (2048.0, vec2(1120.0, 720.0))] {
            for _ in 0..4 {
                time += 1.0 / 60.0;
                let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, y), size)), time: Some(time), ..Default::default() };
                ctx.run_ui(raw, |ui| assert!(matches!(page.draw(ui, &assets, &progress), CampaignAction::None))).drop_without_applying_deltas();
            }
        }
    }

    /// A mission is started once it is open: START MISSION on a locked one does nothing; on the
    /// first, on the one after one won, and with every mission unlocked on any it opens the briefing.
    /// The list says of each how it stands.
    #[test]
    fn a_locked_mission_is_not_started() {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("ta-campaign-lock-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        std::fs::create_dir_all(dir.join("maps")).unwrap();
        std::fs::create_dir_all(dir.join("units")).unwrap();
        // (The unit the missions give the player: a mission the data can't play is not offered.)
        std::fs::write(dir.join("units").join("armcom.fbi"), "[UNITINFO]{UnitName=ARMCOM;Objectname=armcom;Commander=1;}").unwrap();
        for file in ["one.ota", "two.ota", "three.ota", "four.ota"] {
            std::fs::write(dir.join("maps").join(file), "[GlobalHeader]{missionname=Test;DestroyAllUnits=1;[Schema 0]{Type=Easy;[units]{[unit0]{Unitname=ARMCOM;XPos=100;ZPos=100;Player=1;}}}}").unwrap();
        }
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&dir, "campaign-lock").unwrap();
        let vfs = Arc::new(vfs);
        let data = Arc::new(ta_data::GameData::load(&vfs));
        let types = Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let entry = |file: &str| CampaignEntry { file: file.into(), name: file.into() };
        let assets = Assets {
            vfs, data, types, maps: Vec::new(), selectable_maps: Vec::new(), data_hash: 0,
            compatibility: Default::default(), mods: Default::default(),
            campaigns: vec![Campaign { id: "test".into(), title: "Test campaign".into(), side: "ARM".into(), missions: ["one.ota", "two.ota", "three.ota", "four.ota"].map(entry).into() }],
        };
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        ta_ui::motion::set_reduced(&ctx, true);
        let mut time = 0.0;
        let mut frame = |page: &mut CampaignPage, progress: &ta_config::CampaignProgress, events: Vec<egui::Event>| {
            time += 1.0 / 60.0;
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1920.0, 1080.0))), time: Some(time), focused: true, events, ..Default::default() };
            ctx.run_ui(raw, |ui| {
                page.draw(ui, &assets, progress);
            })
        };
        fn texts(shape: &egui::Shape, said: &mut Vec<(String, egui::Pos2)>) {
            match shape {
                egui::Shape::Text(text) => said.push((text.galley.text().to_string(), Rect::from_min_size(text.pos, text.galley.size()).center())),
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| texts(s, said)),
                _ => {}
            }
        }
        // Whether START MISSION opens the briefing of `mission`, and what the list says of the four.
        let mut started = |mission: usize, progress: &ta_config::CampaignProgress| {
            let mut page = CampaignPage { mission, ..Default::default() };
            for _ in 0..3 {
                frame(&mut page, progress, Vec::new()).drop_without_applying_deltas();
            }
            let output = frame(&mut page, progress, Vec::new());
            let mut said = Vec::new();
            output.shapes.iter().for_each(|s| texts(&s.shape, &mut said));
            output.drop_without_applying_deltas();
            let at = said.iter().find(|(words, _)| words == "START MISSION").expect("START MISSION shows").1;
            for pressed in [true, false] {
                let events = vec![egui::Event::PointerMoved(at), egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }];
                frame(&mut page, progress, events).drop_without_applying_deltas();
            }
            // (The list is laid out before the mission's own words.)
            let stands = ["one.ota", "two.ota", "three.ota", "four.ota"].map(|name| {
                let row = said.iter().find(|(words, _)| words == name).expect("its row").1;
                said.iter().find(|(words, at)| ["DONE", "NEXT", "LOCKED"].contains(&words.as_str()) && (at.y - row.y).abs() < 6.0 && at.x > row.x).map_or("", |(words, _)| words.as_str()).to_string()
            });
            (page.briefing.is_some(), stands.join(" "))
        };
        let mut progress = ta_config::CampaignProgress::default();
        assert_eq!(started(1, &progress), (false, "NEXT LOCKED LOCKED LOCKED".into()), "the second mission is locked: no briefing");
        assert!(started(0, &progress).0, "the first mission's briefing opens");
        progress.complete("test", 0);
        assert_eq!(started(1, &progress), (true, "DONE NEXT LOCKED LOCKED".into()));
        assert!(!started(2, &progress).0);
        progress.all_missions = true;
        assert_eq!(started(3, &progress), (true, "DONE NEXT  ".into()), "every mission is unlocked");
        progress.complete("test", 2);
        progress.all_missions = false;
        assert_eq!(started(3, &progress), (true, "DONE  DONE NEXT".into()), "on from the one won last; the one left out stays open");
        assert!(started(1, &progress).0);
        std::fs::remove_dir_all(dir).ok();
    }

    /// A mission the game's data can't play (with the mods that are on) is marked so on the page,
    /// with why, and START MISSION does nothing, unlocked as it is; a mission placing no unit for
    /// the player says that. `--mission` and a restart go through `Game::new`, which refuses it.
    #[test]
    fn a_mission_the_data_cannot_play_is_said_and_not_started() {
        use ta_sim::mission::Unplayable;
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("ta-campaign-unplayable-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        std::fs::create_dir_all(dir.join("maps")).unwrap();
        // (No unit files: the ARMCOM the mission gives the player is no unit of this data's.)
        std::fs::write(dir.join("maps").join("one.ota"), "[GlobalHeader]{missionname=Test;DestroyAllUnits=1;[Schema 0]{Type=Easy;[units]{[unit0]{Unitname=ARMCOM;XPos=100;ZPos=100;Player=1;}}}}").unwrap();
        let mut vfs = ta_vfs::Vfs::new();
        vfs.mount_mod_dir(&dir, "campaign-unplayable").unwrap();
        let vfs = Arc::new(vfs);
        let data = Arc::new(ta_data::GameData::load(&vfs));
        let types = Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        let assets = Assets {
            vfs, data, types, maps: Vec::new(), selectable_maps: Vec::new(), data_hash: 0,
            compatibility: Default::default(), mods: Default::default(),
            campaigns: vec![Campaign { id: "test".into(), title: "Test campaign".into(), side: "ARM".into(), missions: vec![CampaignEntry { file: "one.ota".into(), name: "one".into() }] }],
        };
        let mission = Mission::load(&assets.vfs, "one.ota").unwrap();
        let why = not_playable(&assets, &mission, "Easy").expect("not playable");
        assert_eq!(why, not_playable_text(&Unplayable::UnitsMissing(vec!["ARMCOM".into()]), false));
        assert!(why.contains("ARMCOM"), "{why}");
        // With mods on, it says how to play it.
        assert!(not_playable_text(&Unplayable::UnitsMissing(vec!["ARMCOM".into()]), true).ends_with(ta_ui::i18n::t("Turn the mods off in the launcher to play it.")));
        assert!(!not_playable_text(&Unplayable::NoUnits, true).contains("launcher"), "turning the mods off brings no units to a mod's own mission");
        let ctx = egui::Context::default();
        crate::theme::install_compact(&ctx);
        ta_ui::motion::set_reduced(&ctx, true);
        let progress = ta_config::CampaignProgress::default();
        let mut page = CampaignPage { mission: 0, ..Default::default() };
        let mut shown = false;
        for k in 0..6 {
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1920.0, 1080.0))), time: Some(k as f64 / 60.0), focused: true, ..Default::default() };
            let output = ctx.run_ui(raw, |ui| {
                page.auto_brief = true;
                page.draw(ui, &assets, &progress);
            });
            fn has_text(shape: &egui::Shape, label: &str) -> bool {
                match shape {
                    egui::Shape::Text(text) => text.galley.text() == label,
                    egui::Shape::Vec(shapes) => shapes.iter().any(|s| has_text(s, label)),
                    _ => false,
                }
            }
            shown |= output.shapes.iter().any(|s| has_text(&s.shape, ta_ui::i18n::t(NOT_PLAYABLE)));
            output.drop_without_applying_deltas();
        }
        assert!(shown, "the page says MISSION NOT PLAYABLE");
        assert!(page.briefing.is_none(), "and opens no briefing, asked as it was");
        std::fs::remove_dir_all(dir).ok();
    }
}
