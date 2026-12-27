//! The achievements of a service record: how many are earned, of each tier, the latest earned,
//! and the whole list, filtered and sorted, each with its badge in its metal or greyed; and a
//! chosen one's page, with the picture taken the moment it was earned.

use std::collections::BTreeSet;
use std::path::Path;

use egui::{Color32, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use ta_config::achievements::{self, Achievement, Category, Tier};
use ta_config::profiles::{Career, MatchMode};

use super::pictures::Picture;
use crate::badges::{self, Look};
use crate::i18n::{grouped, n, t, tf};
use crate::steel::{Lamp, Works};
use crate::theme::*;
use crate::widgets::{self, ListLook as _};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status { #[default] All, Earned, InProgress, NotEarned }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort { #[default] Catalogue, Recent, Nearest, Tier }

/// The list's choices, and the achievement whose page is open.
#[derive(Default)]
pub struct AchievementsView {
    pub category: Option<Category>,
    pub status: Status,
    pub sort: Sort,
    pub query: String,
    pub selected: Option<&'static str>,
    /// Laid out at its own height, in a page that scrolls whole (a short window, a large
    /// interface): the list and a page have no scroll of their own then.
    pub(super) natural: bool,
    /// The screen's backdrop its scrolls lie on, if not a card's plate (the launcher's: cards cut
    /// at their edges there, as a page's are, not short ones left out).
    pub(super) backdrop: Option<Color32>,
}

/// What the list is drawn from: a career, and where its pictures are.
pub struct Record<'a> {
    pub career: &'a Career,
    /// The achievements the profile shows (its showcase).
    pub showcase: &'a [String],
    /// The achievements with a picture of their moment, and the folder they are in.
    pub pictures: &'a BTreeSet<String>,
    pub folder: Option<&'a Path>,
}

const CARD_H: f32 = 78.0;

impl AchievementsView {
    pub fn show(&mut self, ui: &mut Ui, record: &Record) -> Option<super::CareerAction> {
        if let Some(id) = self.selected {
            match achievements::find(id) {
                Some(a) => return self.page(ui, a, record),
                None => self.selected = None,
            }
        }
        let career = record.career;
        // On a short page the choices take one row of drop-down lists, and the list keeps the
        // rest; otherwise they stay in sight above it, and the summary scrolls with it. (A page
        // that scrolls whole has room for them all.)
        let compact = !self.natural && ui.available_height() < 320.0;
        let categories = [(None, n("ALL")), (Some(Category::Campaign), badges::category_label(Category::Campaign)),
            (Some(Category::Skirmish), badges::category_label(Category::Skirmish)), (Some(Category::Multiplayer), badges::category_label(Category::Multiplayer)),
            (Some(Category::Battle), badges::category_label(Category::Battle)), (Some(Category::Industry), badges::category_label(Category::Industry)),
            (Some(Category::Service), badges::category_label(Category::Service))];
        let statuses = [(Status::All, n("ALL")), (Status::Earned, n("EARNED")), (Status::InProgress, n("IN PROGRESS")), (Status::NotEarned, n("NOT EARNED"))];
        let sorts = [(Sort::Catalogue, n("In list order")), (Sort::Recent, n("Recently earned")), (Sort::Nearest, n("Nearest to earning")), (Sort::Tier, n("Rarest tier first"))];
        let sort_width = widgets::combo_width(ui, sorts.iter().map(|(_, l)| t(l)), 120.0);
        if compact {
            // (Side by side as drop-down lists, the categories' "all" told from the statuses'.)
            let mut kinds = categories;
            kinds[0].1 = n("ALL KINDS");
            ui.horizontal(|ui| {
                drop_down(ui, "achievement_category", &mut self.category, &kinds);
                drop_down(ui, "achievement_status", &mut self.status, &statuses);
                widgets::search_field(ui, &mut self.query, t("Search achievements…"), ui.available_width().max(80.0), None);
            });
        } else {
            widgets::segmented_fill(ui, &mut self.category, &categories);
            // The statuses, the search and the order on one line where there is room for the three
            // (the statuses as wide as `segmented` makes them: each as the widest).
            let widest = statuses.iter().map(|(_, l)| widgets::galley(ui, RichText::new(t(l)).font(strong(12.5))).size().x).fold(30.0, f32::max);
            let gaps = 2.0 * ui.spacing().item_spacing.x;
            let one_line = ui.available_width() - sort_width - 4.0 * (widest + 28.0) - gaps;
            if one_line < 170.0 {
                widgets::segmented(ui, &mut self.status, &statuses);
            }
            let search_width = ui.available_width() - sort_width - ui.spacing().item_spacing.x;
            if one_line >= 170.0 {
                ui.horizontal(|ui| {
                    widgets::segmented(ui, &mut self.status, &statuses);
                    let search = ui.available_width() - sort_width - ui.spacing().item_spacing.x;
                    widgets::search_field(ui, &mut self.query, t("Search achievements…"), search, None);
                    drop_down(ui, "achievement_sort", &mut self.sort, &sorts);
                });
            } else if search_width >= 220.0 {
                ui.horizontal(|ui| {
                    widgets::search_field(ui, &mut self.query, t("Search achievements…"), search_width, None);
                    drop_down(ui, "achievement_sort", &mut self.sort, &sorts);
                });
            } else {
                drop_down(ui, "achievement_sort", &mut self.sort, &sorts);
                widgets::search_field(ui, &mut self.query, t("Search achievements…"), ui.available_width(), None);
            }
        }
        let list = self.list(career);
        if self.natural {
            self.results(ui, career, &list, compact);
        } else {
            let area = egui::ScrollArea::vertical().id_salt("achievement_results").max_height(ui.available_height().max(96.0))
                .min_scrolled_height(96.0).auto_shrink([false, false]);
            crate::scroll::show(ui, area, self.behind(), |ui| self.results(ui, career, &list, compact));
        }
        None
    }

    fn behind(&self) -> crate::scroll::Behind {
        self.backdrop.map_or(crate::scroll::Behind::Plate, crate::scroll::Behind::Backdrop)
    }

    /// The summary and the latest earned (unless `compact`), and the cards of `list`.
    fn results(&mut self, ui: &mut Ui, career: &Career, list: &[&'static Achievement], compact: bool) {
        if !compact {
            summary(ui, career);
            self.recent(ui, career);
        }
        if list.is_empty() {
            widgets::card(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(t("No achievements match your filters.")).font(strong(17.0)).color(TEXT_BRIGHT)).wrap());
                ui.add(egui::Label::new(RichText::new(t("Try another search or show locked achievements too.")).color(STEEL)).wrap());
            });
        }
        let columns = if ui.available_width() >= 600.0 { 2 } else { 1 };
        let gap = 8.0;
        let width = (ui.available_width() - gap * (columns - 1) as f32) / columns as f32;
        for row in list.chunks(columns) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for a in row {
                    if card(ui, a, career, width).clicked() { self.selected = Some(a.id); }
                }
            });
        }
    }

    /// The achievements shown: filtered, searched and sorted.
    fn list(&self, career: &Career) -> Vec<&'static Achievement> {
        let query = self.query.trim().to_lowercase();
        let mut list: Vec<&'static Achievement> = achievements::ALL.iter()
            .filter(|a| self.category.is_none_or(|c| a.category == c))
            .filter(|a| {
                let earned = a.is_unlocked(career);
                match self.status {
                    Status::All => true,
                    Status::Earned => earned,
                    Status::InProgress => !earned && a.progress(career) > 0,
                    Status::NotEarned => !earned,
                }
            })
            .filter(|a| query.is_empty() || {
                let (name, description) = shown_text(a, a.is_unlocked(career));
                name.to_lowercase().contains(&query) || description.to_lowercase().contains(&query)
            })
            .collect();
        let earned_at = |a: &Achievement| career.achievements.get(a.id).copied();
        let fraction = |a: &Achievement| if a.is_unlocked(career) || a.hidden { -1.0 } else { a.progress(career) as f64 / a.target.max(1) as f64 };
        match self.sort {
            Sort::Catalogue => {}
            Sort::Recent => list.sort_by_key(|a| std::cmp::Reverse(earned_at(a).map_or(0, |at| at + 1))),
            Sort::Nearest => list.sort_by(|a, b| fraction(b).total_cmp(&fraction(a))),
            Sort::Tier => list.sort_by_key(|a| std::cmp::Reverse(a.tier)),
        }
        list
    }

    /// The latest earned, as a strip of their badges and names.
    fn recent(&mut self, ui: &mut Ui, career: &Career) {
        // (Those earned in battle; those earned from the service record, all at one moment,
        // only when there are no others: the rarest first.)
        let all: Vec<(&'static Achievement, u64)> = achievements::ALL.iter()
            .filter_map(|a| career.achievements.get(a.id).map(|at| (a, *at))).collect();
        let earlier = |a: &Achievement| career.unlocks.get(a.id).is_some_and(|u| u.earlier);
        let mut earned: Vec<_> = all.iter().copied().filter(|(a, _)| !earlier(a)).collect();
        if earned.is_empty() { earned = all; }
        if earned.is_empty() { return; }
        earned.sort_by_key(|(a, at)| (std::cmp::Reverse(*at), std::cmp::Reverse(a.tier), a.index()));
        ui.label(widgets::caption("RECENTLY EARNED"));
        let count = ((ui.available_width() + 8.0) / 180.0).floor().clamp(1.0, 4.0) as usize;
        let width = (ui.available_width() - 8.0 * (count - 1) as f32) / count as f32;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (a, at) in earned.iter().take(count) {
                let (rect, response) = ui.allocate_exact_size(vec2(width, 52.0), Sense::click());
                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, t(a.name)));
                widgets::reveal_focus(ui, &response);
                let painter = ui.painter();
                painter.add(tile(rect, response.hovered(), true));
                badges::paint(ui.ctx(), painter, Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(44.0, 44.0)), a.index(), Look::Earned);
                let text = Rect::from_min_max(rect.min + vec2(54.0, 7.0), rect.max - vec2(6.0, 6.0));
                let name = painter.layout_job(elided(t(a.name), strong(13.0), TEXT_BRIGHT, text.width(), 1));
                painter.galley(text.min, name, TEXT_BRIGHT);
                let date = painter.layout_job(elided(super::career::utc_date(*at), body(11.5), STEEL, text.width(), 1));
                painter.galley(pos2(text.min.x, text.max.y - 15.0), date, STEEL);
                widgets::focus_ring(ui, &response, rect);
                if response.clicked() { self.selected = Some(a.id); }
            }
        });
        ui.add_space(2.0);
    }

    /// One achievement's page: its badge large, what it asks, and its moment.
    fn page(&mut self, ui: &mut Ui, a: &'static Achievement, record: &Record) -> Option<super::CareerAction> {
        let career = record.career;
        let earned = a.is_unlocked(career);
        let secret = a.hidden && !earned;
        let mut action = None;
        // (Backspace goes back too: not one typed, in a field or in a dialog over the page.)
        let back = ui.is_enabled() && ui.memory(|m| m.is_above_modal_layer(ui.layer_id())) && !ui.ctx().text_edit_focused() && ui.input(|i| i.key_pressed(egui::Key::Backspace));
        ui.horizontal(|ui| {
            if ui.add(widgets::ActionButton::secondary("BACK").height(28.0)).clicked() || back {
                self.selected = None;
            }
            ui.label(RichText::new(t(badges::category_label(a.category))).font(strong(11.5)).color(STEEL));
            // (An earned achievement can be shown on the profile, up to five.)
            if earned {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let on_show = achievements::on_show(record.showcase, career);
                    let shown = on_show.iter().any(|other| other.id == a.id);
                    let full = on_show.len() >= ta_config::profiles::MAX_SHOWCASE;
                    let label = if shown { n("REMOVE FROM YOUR PROFILE") } else { n("SHOW ON YOUR PROFILE") };
                    let button = ui.add_enabled(shown || !full, widgets::ActionButton::secondary(label).height(28.0))
                        .on_disabled_hover_text(t("Your profile shows up to five achievements: remove one first."));
                    if button.clicked() {
                        let mut list: Vec<String> = on_show.iter().filter(|other| other.id != a.id).map(|other| other.id.to_string()).collect();
                        if !shown { list.push(a.id.to_string()); }
                        action = Some(super::CareerAction::Showcase(list));
                    }
                });
            }
        });
        if self.selected.is_none() { return action; }
        let behind = self.behind();
        // (How tall the view is, when the page scrolls in it: the moment's picture is fitted to
        // what is left of it, never cut by its foot.)
        let view = (!self.natural).then(|| ui.available_height().max(96.0));
        let body = |ui: &mut Ui| {
            let top = ui.cursor().min.y;
            let fit = view.map(|height| top + height - space::S);
            let width = ui.available_width();
            let wide = width >= 420.0;
            let size = if wide { 128.0 } else { 96.0 };
            let (name, description) = shown_text(a, earned);
            let head = |ui: &mut Ui| {
                ui.add(egui::Label::new(RichText::new(name.clone()).font(strong(24.0)).color(TEXT_BRIGHT)).wrap());
                ui.horizontal_wrapped(|ui| {
                    widgets::tag(ui, badges::tier_label(a.tier), badges::tier_color(a.tier));
                    if a.hidden { widgets::tag(ui, n("SECRET"), CREAM_DIM); }
                });
                ui.add(egui::Label::new(RichText::new(description.clone()).font(body(14.0)).color(TEXT)).wrap());
                ui.add_space(4.0);
                status(ui, a, career);
            };
            // The citation: the badge large, its name, its tier, what it asks and when it was earned.
            let citation = |ui: &mut Ui| {
                if wide {
                    ui.horizontal_top(|ui| {
                        badges::badge(ui, a, size, Look::of(a, career));
                        ui.add_space(space::M);
                        ui.vertical(|ui| { ui.set_width((ui.available_width()).max(120.0)); head(ui); });
                    });
                } else {
                    badges::badge(ui, a, size, Look::of(a, career));
                    head(ui);
                }
            };
            let below = |ui: &mut Ui, fit: Option<f32>| {
                if earned {
                    moment(ui, a, record, fit);
                } else if secret {
                    quiet(ui, t("This achievement is a secret until you earn it."));
                }
            };
            // Where there is room, the moment beside the citation, as a photograph beside the
            // medal, both in sight at once; else under it.
            if width >= 760.0 && (earned || secret) {
                let gap = space::XL;
                let left = ((width - gap) * 0.42).clamp(320.0, 460.0);
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(vec2(left, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(left);
                        citation(ui);
                    });
                    ui.add_space(gap);
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        below(ui, fit);
                    });
                });
            } else {
                citation(ui);
                ui.add_space(space::M);
                below(ui, fit);
            }
        };
        if self.natural {
            body(ui);
        } else {
            let area = egui::ScrollArea::vertical().id_salt(("achievement_page", a.id)).max_height(view.unwrap_or(96.0))
                .auto_shrink([false, false]);
            crate::scroll::show(ui, area, behind, body);
        }
        action
    }
}

/// An achievement's name and description as shown: a secret not yet earned keeps them.
pub fn shown_text(a: &Achievement, earned: bool) -> (String, String) {
    if a.hidden && !earned {
        (t("Secret achievement").to_string(), t("Keep playing to discover it.").to_string())
    } else {
        (t(a.name).to_string(), t(a.description).to_string())
    }
}

fn elided(text: impl Into<String>, font: egui::FontId, color: Color32, width: f32, rows: usize) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::simple(text.into(), font, color, width.max(1.0));
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = false;
    job.wrap.overflow_character = Some('…');
    job
}

/// A drop-down list of `options` (labels translated).
fn drop_down<T: PartialEq + Copy>(ui: &mut Ui, id: &str, value: &mut T, options: &[(T, &str)]) {
    let width = widgets::combo_width(ui, options.iter().map(|(_, l)| t(l)), 90.0).min(ui.available_width());
    let shown = options.iter().find(|(o, _)| o == value).map_or("", |(_, l)| *l);
    let mut changed = false;
    let list = egui::ComboBox::from_id_salt(id).width(width).selected_text(t(shown)).show_list(ui, |ui| {
        for (option, label) in options {
            if ui.selectable_label(*value == *option, t(label)).clicked() && *value != *option {
                *value = *option;
                changed = true;
            }
        }
    });
    // (For a screen reader: by the choices it holds, there being no caption by it.)
    widgets::name_field(&list.response, &options.iter().map(|(_, label)| t(label)).collect::<Vec<_>>().join(", "));
    if changed { crate::sound::play(ui.ctx(), crate::sound::UiSound::Toggle); }
}

/// How many are earned, and of each tier.
fn summary(ui: &mut Ui, career: &Career) {
    let total = achievements::ALL.len();
    let earned = achievements::ALL.iter().filter(|a| a.is_unlocked(career)).count();
    let tally = |tier: Tier| {
        let of = achievements::ALL.iter().filter(|a| a.tier == tier);
        (of.clone().filter(|a| a.is_unlocked(career)).count(), of.count())
    };
    let room = ui.available_width();
    // The tiers, each its count and its name (its name left out where the page is narrow), in one
    // line beside the count of all, or two by two; under it where there is no room beside.
    let named = room >= 560.0;
    let cells: Vec<(Tier, std::sync::Arc<egui::Galley>, String)> = Tier::ALL.iter().rev().map(|tier| {
        let (done, of) = tally(*tier);
        let mut job = egui::text::LayoutJob::default();
        job.append(&format!("{done}/{of}"), 0.0, egui::TextFormat { font_id: strong(13.0), color: TEXT_BRIGHT, ..Default::default() });
        if named {
            job.append(t(badges::tier_label(*tier)), 5.0, egui::TextFormat { font_id: strong(10.0), color: STEEL,
                extra_letter_spacing: crate::i18n::tracking(0.8), valign: egui::Align::Center, ..Default::default() });
        }
        (*tier, ui.painter().layout_job(job), tf("{tier}: {done} of {total}", &[("tier", &t(badges::tier_label(*tier))), ("done", &done), ("total", &of)]))
    }).collect();
    const DOT: f32 = 16.0;
    const APART: f32 = 14.0;
    let wide = |k: usize| DOT + cells[k].1.size().x;
    let line = (0..cells.len()).map(wide).sum::<f32>() + APART * (cells.len() - 1) as f32;
    let paired = wide(0).max(wide(2)) + APART + wide(1).max(wide(3));
    let columns = if !named || line + 300.0 <= room { cells.len() } else { 2 };
    let across = if columns == cells.len() { line } else { paired };
    let left = |ui: &mut Ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{earned} / {total}")).font(strong(26.0)).color(CREAM));
            ui.label(RichText::new(t("ACHIEVEMENTS EARNED")).font(strong(11.0)).color(STEEL));
        });
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().min(420.0), 10.0), Sense::hover());
        super::paint_xp_track(ui, rect, earned as f32 / total.max(1) as f32);
    };
    let rows = cells.len().div_ceil(columns);
    let tiers = |ui: &mut Ui| {
        const ROW: f32 = 20.0;
        let (rect, _) = ui.allocate_exact_size(vec2(across.min(ui.available_width()), ROW * rows as f32), Sense::hover());
        let mut x = rect.min.x;
        for (k, (tier, text, label)) in cells.iter().enumerate() {
            let column = k % columns;
            if column == 0 { x = rect.min.x; }
            let at = Rect::from_min_size(pos2(x, rect.min.y + ROW * (k / columns) as f32), vec2(wide(k), ROW));
            x += APART + if columns == 2 { wide(column).max(wide(column + 2)) } else { wide(k) };
            let dot = pos2(at.min.x + 6.0, at.center().y);
            ui.painter().circle_filled(dot, 5.5, badges::tier_color(*tier));
            ui.painter().circle_stroke(dot, 5.5, Stroke::new(1.0, Color32::from_black_alpha(160)));
            ui.painter().galley(pos2(at.min.x + DOT, at.center().y - text.size().y / 2.0), text.clone(), TEXT_BRIGHT);
            let response = ui.interact(at, ui.id().with(("tier", k)), Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, label.clone()));
        }
    };
    if named && across + 220.0 <= room {
        ui.horizontal(|ui| {
            ui.vertical(|ui| { ui.set_width(room - across - 24.0); left(ui); });
            tiers(ui);
        });
    } else {
        left(ui);
        tiers(ui);
    }
}

/// What an achievement stands on: glass a little lighter than the panel's, with green light in it where it is pointed at.
fn tile(rect: Rect, hot: bool, earned: bool) -> egui::Shape {
    let (top, foot) = if hot { (LIVE_DEEP, LIVE_DEEP.gamma_multiply(0.35)) } else if earned { (PANEL_HI.gamma_multiply(0.75), PANEL_HI.gamma_multiply(0.30)) } else { (Color32::from_black_alpha(70), Color32::from_black_alpha(70)) };
    egui::Shape::Vec(vec![crate::metal::vgrad(rect, top, foot), egui::Shape::rect_stroke(rect, 0.0, Stroke::new(1.0, if hot { LIVE_DIM } else { LINE }), StrokeKind::Inside)])
}

/// A card of the list: its badge, name, what it asks and how far it is.
fn card(ui: &mut Ui, a: &'static Achievement, career: &Career, width: f32) -> egui::Response {
    let earned = a.is_unlocked(career);
    let (rect, response) = ui.allocate_exact_size(vec2(width, CARD_H), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let (name, description) = shown_text(a, earned);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{name}: {description}")));
    widgets::reveal_focus(ui, &response);
    if !ui.is_rect_visible(rect) { return response; }
    let painter = ui.painter();
    let accent = badges::tier_color(a.tier);
    painter.add(tile(rect, response.hovered() || response.has_focus(), earned));
    let badge = Rect::from_min_size(rect.min + vec2(8.0, (CARD_H - 60.0) / 2.0), vec2(60.0, 60.0));
    badges::paint(ui.ctx(), painter, badge, a.index(), Look::of(a, career));
    let text = Rect::from_min_max(pos2(badge.max.x + 10.0, rect.min.y + 8.0), rect.max - vec2(10.0, 8.0));
    let title = painter.layout_job(elided(name, strong(14.5), if earned { CREAM_BRIGHT } else { CREAM_DIM.lerp_to_gamma(CREAM, 0.4) }, text.width(), 1));
    painter.galley(text.min, title.clone(), CREAM_BRIGHT);
    let detail = painter.layout_job(elided(description, body(12.0), STEEL, text.width(), 2));
    painter.galley(pos2(text.min.x, text.min.y + title.size().y + 2.0), detail, STEEL);
    let bottom = Rect::from_min_max(pos2(text.min.x, text.max.y - 8.0), text.max);
    if earned {
        let at = career.achievements.get(a.id).copied().unwrap_or(0);
        let line = painter.layout_job(elided(tf("Earned {date}", &[("date", &super::career::utc_date(at))]), body(11.5), accent, text.width(), 1));
        painter.galley(pos2(text.min.x, text.max.y - line.size().y + 1.0), line, accent);
    } else if !a.hidden {
        let value = a.progress(career);
        let label = painter.layout_no_wrap(progress_text(a, value), body(11.0), STEEL);
        let bar = Rect::from_min_max(bottom.min + vec2(0.0, 2.0), pos2(bottom.max.x - label.size().x - 8.0, bottom.max.y));
        let mut works = Works::new(ui.ctx(), 0.62);
        works.lights(bar.shrink2(vec2(0.0, 0.5)), value as f32 / a.target.max(1) as f32, Lamp::Green, 0.0);
        painter.add(works.done());
        painter.galley(pos2(bottom.max.x - label.size().x, bar.center().y - label.size().y / 2.0), label, STEEL);
    }
    widgets::focus_ring(ui, &response, rect);
    response
}

/// "37 / 100", with hours for the achievements of time.
pub fn progress_text(a: &Achievement, value: u64) -> String {
    if a.counts_seconds() {
        tf("{done} / {total} h", &[("done", &grouped(value / 3600)), ("total", &grouped(a.target / 3600))])
    } else {
        format!("{} / {}", grouped(value), grouped(a.target))
    }
}

/// The battle an achievement was earned in, and how far into it, where that is known.
pub fn moment_text(a: &Achievement, career: &Career) -> Option<String> {
    let u = career.unlocks.get(a.id).filter(|u| !u.map.is_empty() && !u.earlier)?;
    let clock = format!("{}:{:02}", u.battle_seconds / 60, u.battle_seconds % 60);
    let mode = t(super::career::mode_label(u.mode));
    Some(if u.mode == MatchMode::Unknown { tf("On {map}, {clock} into the battle", &[("map", &u.map), ("clock", &clock)]) }
        else { tf("{mode} on {map}, {clock} into the battle", &[("mode", &mode), ("map", &u.map), ("clock", &clock)]) })
}

/// Earned, and when; or how far along.
fn status(ui: &mut Ui, a: &Achievement, career: &Career) {
    if let Some(at) = career.achievements.get(a.id) {
        ui.label(RichText::new(tf("Earned {date}", &[("date", &super::career::utc_date(*at))])).font(strong(14.0)).color(badges::tier_color(a.tier)));
    } else if !a.hidden {
        let value = a.progress(career);
        ui.label(RichText::new(progress_text(a, value)).font(strong(14.0)).color(TEXT_BRIGHT));
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().min(360.0), 12.0), Sense::hover());
        super::paint_xp_track(ui, rect, value as f32 / a.target.max(1) as f32);
    }
}

/// A moment's picture is never fitted smaller than this tall.
const PICTURE_LEAST: f32 = 150.0;

/// The moment it was earned: the picture taken then, the battle and how far into it. The picture
/// as wide as the column, or less, so that it ends above `fit` (where the view ends).
fn moment(ui: &mut Ui, a: &Achievement, record: &Record, fit: Option<f32>) {
    let unlock = record.career.unlocks.get(a.id);
    ui.label(widgets::caption("THE MOMENT"));
    if let Some(line) = moment_text(a, record.career) {
        ui.add(egui::Label::new(RichText::new(line).color(TEXT)).wrap());
    }
    let picture = record.folder.filter(|_| record.pictures.contains(a.id)).map(|dir| dir.join(format!("{}.jpg", a.id)));
    match picture.as_deref().map(|path| super::pictures::texture(ui.ctx(), path)) {
        Some(Picture::Ready(texture)) => {
            let [w, h] = texture.size();
            let rect = picture_rect(ui, h as f32 / w.max(1) as f32, fit);
            let response = ui.interact(rect, ui.id().with("moment"), Sense::hover());
            ui.painter().image(texture.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            ui.painter().rect_stroke(rect, 0.0, Stroke::new(1.0, Color32::from_black_alpha(170)), StrokeKind::Inside);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, t("The battle the moment it was earned")));
        }
        Some(Picture::Reading) => {
            let rect = picture_rect(ui, 9.0 / 16.0, fit);
            ui.painter().rect_filled(rect, 0.0, BG_DEEP);
            let bar = Rect::from_center_size(rect.center(), vec2(rect.width() * 0.4, 10.0));
            crate::progress::paint(ui, bar, None, true);
        }
        // (Damaged, or not a picture: said, rather than left loading.)
        Some(Picture::Failed) => quiet(ui, t("The picture of this moment could not be read: it may be damaged.")),
        None if unlock.is_some_and(|u| u.earlier) => quiet(ui, t("Earned from your service record: no picture of this moment.")),
        None => quiet(ui, t("No picture of this moment.")),
    }
}

/// Room for a picture `aspect` (height over width) as wide as the column, or narrower to end above
/// `fit`, in a bezel of the panels' metal (left as it was laid out: a picture is not centred).
fn picture_rect(ui: &mut Ui, aspect: f32, fit: Option<f32>) -> Rect {
    const BEZEL: f32 = 4.0;
    ui.add_space(space::XS);
    let mut width = ui.available_width() - 2.0 * BEZEL;
    if let Some(foot) = fit {
        let room = (foot - ui.cursor().min.y - 2.0 * BEZEL).max(PICTURE_LEAST);
        width = width.min(room / aspect.max(0.01));
    }
    let (frame, _) = ui.allocate_exact_size(vec2(width + 2.0 * BEZEL, width * aspect + 2.0 * BEZEL), Sense::hover());
    ui.painter().add(crate::metal::well(frame, BG_DEEP));
    frame.shrink(BEZEL)
}

fn quiet(ui: &mut Ui, text: &str) {
    widgets::card(ui, |ui| { ui.add(egui::Label::new(RichText::new(text).color(STEEL)).wrap()); });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A moment's picture that cannot be read (damaged, not a picture) is said to be so, and
    /// nothing is left loading (nor drawing a frame after frame for it).
    #[test]
    fn a_picture_that_cannot_be_read_is_said_not_left_loading() {
        let dir = std::env::temp_dir().join(format!("ta_ui_broken_picture_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("career_kills_1.jpg"), b"\xff\xd8 not a picture").unwrap();
        let mut career = Career { kills: 1, ..Default::default() };
        career.achievements.insert("career_kills_1".into(), 10);
        let pictures: BTreeSet<String> = ["career_kills_1".to_string()].into();
        let record = Record { career: &career, showcase: &[], pictures: &pictures, folder: Some(&dir) };
        let mut view = AchievementsView { selected: Some("career_kills_1"), ..Default::default() };
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        crate::motion::set_reduced(&ctx, true);
        fn has_text(shape: &egui::Shape, wanted: &str) -> bool {
            match shape {
                egui::Shape::Text(text) => text.galley.text() == wanted,
                egui::Shape::Vec(shapes) => shapes.iter().any(|s| has_text(s, wanted)),
                _ => false,
            }
        }
        let start = std::time::Instant::now();
        let (mut said, mut frames_said, mut delay) = (false, 0, std::time::Duration::ZERO);
        for frame in 0.. {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 600.0))), time: Some(frame as f64 * 0.1), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| { view.show(ui, &record); });
            output.textures_delta.clear();
            said = output.shapes.iter().any(|s| has_text(&s.shape, "The picture of this moment could not be read: it may be damaged."));
            delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            frames_said = if said { frames_said + 1 } else { 0 };
            // (A few frames more, for what eases in as any page opens.)
            if frames_said >= 20 || start.elapsed().as_secs() > 20 { break; }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert!(said, "the failed picture is said");
        assert!(delay > std::time::Duration::from_secs(1), "nothing is left loading: {delay:?}");
    }

    /// Backspace leaves an achievement's page; not one typed into a dialog over it, whose field has the keys
    /// or not (the page had closed behind the profile's editor).
    #[test]
    fn backspace_in_a_dialog_leaves_the_page_under_it() {
        let (career, pictures) = (Career::default(), BTreeSet::new());
        let record = Record { career: &career, showcase: &[], pictures: &pictures, folder: None };
        let mut view = AchievementsView { selected: Some("career_kills_1"), ..Default::default() };
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        crate::motion::set_reduced(&ctx, true);
        let mut name = String::from("Commander");
        let mut frame = |view: &mut AchievementsView, dialog: bool, typing: bool, back: bool| {
            let events = if back { vec![egui::Event::Key { key: egui::Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }] } else { Vec::new() };
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 600.0))), events, ..Default::default() };
            ctx.run_ui(input, |ui| {
                view.show(ui, &record);
                if dialog {
                    egui::Modal::new(egui::Id::new("over")).show(ui.ctx(), |ui| {
                        let field = ui.text_edit_singleline(&mut name);
                        if typing { field.request_focus(); } else { field.surrender_focus(); }
                    });
                }
            }).drop_without_applying_deltas();
            view.selected
        };
        for typing in [true, false] {
            for _ in 0..3 { frame(&mut view, true, typing, false); }
            assert_eq!(frame(&mut view, true, typing, true), Some("career_kills_1"), "typing: {typing}");
        }
        for _ in 0..3 { frame(&mut view, false, false, false); }
        assert_eq!(frame(&mut view, false, false, true), None, "the page's own Backspace");
    }

    #[test]
    fn numbers_are_grouped_and_hours_shown_as_hours() {
        let hours = achievements::find("career_hours_10").unwrap();
        assert_eq!(progress_text(hours, 7200), "2 / 10 h");
        assert_eq!(progress_text(achievements::find("career_kills_1000").unwrap(), 1500), "1,500 / 1,000");
    }

    #[test]
    fn the_list_filters_searches_and_sorts() {
        let mut career = Career { kills: 400, ..Default::default() };
        career.achievements.insert("career_kills_1".into(), 10);
        career.achievements.insert("career_kills_100".into(), 20);
        let mut view = AchievementsView { status: Status::Earned, sort: Sort::Recent, ..Default::default() };
        assert_eq!(view.list(&career).iter().map(|a| a.id).collect::<Vec<_>>(), ["career_kills_100", "career_kills_1"]);
        view.status = Status::InProgress;
        view.category = Some(Category::Battle);
        view.sort = Sort::Nearest;
        assert_eq!(view.list(&career)[0].id, "career_kills_1000", "400 of 1,000 is the nearest");
        view.status = Status::All;
        view.category = None;
        view.query = "duel".into();
        assert!(view.list(&career).is_empty(), "a secret is not found by what it asks");
        view.query = "secret".into();
        assert!(view.list(&career).iter().all(|a| a.hidden));
    }
}
