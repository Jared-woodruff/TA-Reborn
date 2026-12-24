//! The About page. At its head the emblem stands before the sun as it comes over the world (`dawn.rs`), with the
//! game's name, the version and the build stamped under it, and the ways on: the credits' film, the website, the
//! source; on the strip along its foot, where this version stands, with the way to a new one. Under it a tab
//! each: the credits as a roll of plaques, roles over names; the project in three facts; the licences as three
//! certificates; and the updates' settings beside this computer (copied for a report in one click) and the
//! launcher's files and folders.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use egui::{Align, Color32, Layout, Rect, RichText, Sense, Shape, Stroke, Ui, UiBuilder, WidgetInfo, WidgetType, vec2};
use ta_ui::i18n::{n, t, tf};
use ta_ui::metal;
use ta_ui::panel::{setting, switch_row};
use ta_ui::tooltip::TooltipExt as _;
use ta_vfs::install;

use super::about_art::{self, Mark, Plaque};
use super::dawn::{self, Dawn, Places};
use super::wrapped;
use crate::app::{Action, LauncherApp};
use crate::launch;
use crate::theme::*;
use crate::update::UpdateState;
use crate::widgets::{self, ActionButton};

/// Between the page's parts, and between the tiles of one.
const APART: f32 = 12.0;
const TILE_GAP: f32 = space::M;
/// How tall a plaque of the credits is.
const PLAQUE_HEIGHT: f32 = 84.0;

/// What is told under the head, a tab each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Part {
    #[default]
    Credits,
    Project,
    Legal,
    Computer,
}

/// What the page keeps from one frame to the next.
#[derive(Default)]
pub(crate) struct About {
    dawn: Dawn,
    part: Part,
}

impl LauncherApp {
    pub(crate) fn about_page(&mut self, ui: &mut Ui) {
        let since = self.page_since;
        // (What there is of the page in sight at first, down to where it fades at its foot.)
        let view = ui.clip_rect().height() - crate::app::page_margin(crate::app::compact_layout(ui.ctx().content_rect().size())) - super::play::PAGE_FADES;
        self.about_head(ui, view);
        ui.add_space(APART - ui.spacing().item_spacing.y);
        let tabs = [(Part::Credits, n("CREDITS")), (Part::Project, n("THE PROJECT")), (Part::Legal, n("LEGAL")), (Part::Computer, n("THIS COMPUTER"))];
        widgets::segmented_fill(ui, &mut self.about.part, &tabs);
        ui.add_space(APART - ui.spacing().item_spacing.y);
        let part = self.about.part;
        ui.push_id(part as usize, |ui| match part {
            Part::Credits => self.credits_roll(ui, since),
            Part::Project => project_facts(ui),
            Part::Legal => self.licences(ui),
            Part::Computer => self.service(ui),
        });
    }

    // ---- The head --------------------------------------------------------------------------

    /// The head, on a page `view` tall: the emblem before the sun, the words beside it, and the strip.
    fn about_head(&mut self, ui: &mut Ui, view: f32) {
        let ctx = ui.ctx().clone();
        let world = self.posters.world(&ctx);
        let mut dawn = std::mem::take(&mut self.about.dawn);
        let places = dawn.show(ui, &mut self.foundry, world.as_ref(), view, self.capture.is_some());
        let mut words = ui.new_child(UiBuilder::new().id_salt("about_words").max_rect(places.words.translate(vec2(-10.0 * (1.0 - places.come), 0.0))).layout(Layout::top_down(Align::Min)));
        words.multiply_opacity(places.come);
        self.head_words(&mut words, &places, view < 380.0);
        let mut strip = ui.new_child(UiBuilder::new().id_salt("about_strip").max_rect(places.strip).layout(Layout::top_down(Align::Min)));
        self.head_updates(&mut strip);
        dawn.took(&ctx, words.min_rect().height(), strip.min_rect().height());
        self.about.dawn = dawn;
    }

    /// The head's words: the game's name in the steel of its title screen, what it is, the version, the build and
    /// the licence stamped under them, and the ways on. `short`: on a page with little height.
    fn head_words(&mut self, ui: &mut Ui, places: &Places, short: bool) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let room = ui.available_width();
        let title = widgets::fitted_galley(ui, |s| RichText::new(t("TOTAL ANNIHILATION")).font(display(s)).extra_letter_spacing(ta_ui::i18n::tracking(1.4)), places.title, room, 0.5);
        let (at, name) = ui.allocate_exact_size(title.size(), Sense::hover());
        name.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, "Total Annihilation Reborn"));
        dawn::lettering(ui.painter(), at.min, title, places);
        ui.add_space(-0.10 * places.title);
        let reborn = widgets::fitted_galley(ui, |s| RichText::new(t("REBORN")).font(display(s)).extra_letter_spacing(ta_ui::i18n::tracking(0.22 * s)), places.title * 0.62, room, 0.6);
        let (at, _) = ui.allocate_exact_size(reborn.size(), Sense::hover());
        metal::outlined(ui.painter(), at.min, reborn, AMBER);
        if !short {
            ui.add_space(space::XS);
            widgets::pretty_label(ui, RichText::new(t("An unofficial reimplementation of Total Annihilation")).font(body(15.0)).color(TEXT_BRIGHT));
        }
        ui.add_space(space::S + 2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            // (The version as it is written everywhere: "v1.0.9".)
            stamp(ui, &crate::update::display_version(env!("CARGO_PKG_VERSION")), CREAM);
            let commit = env!("TA_BUILD_COMMIT");
            if !commit.is_empty() {
                stamp(ui, &tf("BUILD {commit}", &[("commit", &commit)]), STEEL);
            }
            if !short {
                stamp(ui, "GPL-3.0-or-later", STEEL);
            }
        });
        ui.add_space(space::M + 2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            self.watch_the_credits(ui);
            for (label, url) in [(n("WEBSITE"), crate::app::WEBSITE_URL), (n("SOURCE CODE"), crate::app::PROJECT_URL)] {
                self.way_out(ui, label, url);
            }
        });
    }

    /// The game's own credits, a film: the thing to do here, unless a new version waits.
    fn watch_the_credits(&mut self, ui: &mut Ui) {
        if self.detection.install().is_none() {
            return;
        }
        let waits = matches!(self.update, UpdateState::Available(_));
        let button = if waits { ActionButton::secondary("WATCH THE CREDITS") } else { ActionButton::primary("WATCH THE CREDITS") };
        let running = self.game_running();
        let button = ui.add_enabled(!running, button.height(34.0));
        let button = if running {
            button.disabled_tip(t("The game is running. Close it to launch again."))
        } else {
            button.hover_tip(t("Opens the game on its credits: every team, TA's and TA Reborn's, filmed in battle to their song"))
        };
        if button.clicked() {
            self.push(Action::PlayWith(vec!["--open".into(), "credits".into()]));
        }
    }

    /// A way out to the web, its address in its hint.
    fn way_out(&mut self, ui: &mut Ui, label: &str, url: &str) {
        if ui.add(ActionButton::secondary(label).height(34.0).about(&address(url))).hover_tip(url).clicked() {
            self.push(Action::OpenUrl(url.into()));
        }
    }

    /// Where this version stands: a lamp and its words, and the way on: WHAT'S NEW and CHECK NOW, or the way to a
    /// new version (the Play page's controls).
    fn head_updates(&mut self, ui: &mut Ui) {
        let available = match &self.update {
            UpdateState::Available(r) => Some(r.clone()),
            _ => None,
        };
        let offline = self.offline && !self.config.updates.url.trim_start().starts_with("file:");
        let colour = match &self.update {
            UpdateState::Available(_) => SKY,
            _ if offline => STEEL,
            UpdateState::Failed(_) => RED,
            UpdateState::UpToDate => GREEN,
            UpdateState::Checking(_) => AMBER,
            _ => STEEL,
        };
        let says = if offline && available.is_none() { t("Offline mode: online update checks are paused for this session.").to_string() } else { self.update.describe() };
        let (news, check) = (ActionButton::secondary("WHAT'S NEW"), ActionButton::secondary("CHECK NOW"));
        let buttons = news.width_in(ui) + check.width_in(ui) + 2.0 * space::S;
        let beside = available.is_none() && ui.available_width() - buttons >= 240.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::S;
            let (lamp, _) = ui.allocate_exact_size(vec2(16.0, 32.0), Sense::hover());
            ui.painter().add(metal::lamp(lamp.center(), 4.5, colour, if colour == STEEL { 0.35 } else { 1.0 }));
            let room = ui.available_width() - if beside { buttons } else { 0.0 };
            ui.allocate_ui_with_layout(vec2(room, 32.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(room);
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new(t("UPDATES")).font(strong(11.5)).color(if colour == STEEL { STEEL } else { colour }).extra_letter_spacing(ta_ui::i18n::tracking(2.0)));
                wrapped(ui, &says, if colour == STEEL { STEEL } else { TEXT });
                if let Some(r) = available.as_ref().filter(|r| r.title_says_more()) {
                    wrapped(ui, &r.title, TEXT_BRIGHT);
                }
            });
            if beside {
                self.news_and_check(ui, news, check, offline);
            }
        });
        if let Some(r) = &available {
            ui.add_space(space::S);
            self.update_controls(ui, r);
        } else if !beside {
            ui.add_space(space::S);
            let (news, check) = (ActionButton::secondary("WHAT'S NEW"), ActionButton::secondary("CHECK NOW"));
            ui.horizontal_wrapped(|ui| self.news_and_check(ui, news, check, offline));
        }
    }

    fn news_and_check(&mut self, ui: &mut Ui, news: ActionButton, check: ActionButton, offline: bool) {
        if ui.add(news).hover_tip(t("Everything this version brings")).clicked() {
            self.open_whats_new();
        }
        let checking = matches!(self.update, UpdateState::Checking(_));
        let source = !self.config.updates.url.trim().is_empty() || !crate::update::DEFAULT_SOURCE.is_empty();
        if ui.add_enabled(!offline && source && !checking && self.download.is_none(), check).clicked() {
            self.push(Action::CheckUpdates);
        }
    }

    // ---- The credits ------------------------------------------------------------------------

    /// The credits as a roll of plaques, roles over names: TA Reborn's team (a role's names on
    /// one plaque; the project lead's page a click away), its music, and the game it plays; each
    /// built in by a nano-lathe as it first comes into sight. Under them what it is built with,
    /// and thanks.
    fn credits_roll(&mut self, ui: &mut Ui, since: f64) {
        use ta_ui::credits::{BAND, PROJECT_LEAD_URL, SONG, TEAM};
        let page = PROJECT_LEAD_URL.trim_start_matches("https://");
        let song = format!("\u{201c}{SONG}\u{201d}");
        let original = t("Total Annihilation — Cavedog Entertainment, 1997. The game's credits (main menu) roll its teams, read from your install");
        let mut plaques: Vec<Plaque> = Vec::new();
        for (i, credit) in TEAM.iter().enumerate() {
            if i > 0 && TEAM[i - 1].role == credit.role
                && let Some(last) = plaques.last_mut()
            {
                last.names.push(credit.name);
                last.spoken = format!("{}; {}", last.spoken, credit.text());
                continue;
            }
            let lead = credit.name == ta_ui::credits::PROJECT_LEAD;
            plaques.push(Plaque {
                mark: match credit.role {
                    "PROJECT LEAD" => Mark::Lead,
                    "DEVELOPMENT" => Mark::Dev,
                    "QUALITY ASSURANCE" => Mark::Qa,
                    _ => Mark::Voice,
                },
                role: t(credit.role),
                names: vec![credit.name],
                detail: lead.then_some(page),
                link: lead.then_some(PROJECT_LEAD_URL),
                spoken: if lead { format!("{}, {page}", credit.text()) } else { credit.text() },
                tip: lead.then_some(PROJECT_LEAD_URL),
            });
        }
        plaques.push(Plaque { mark: Mark::Music, role: t("MUSIC"), names: vec![BAND], detail: Some(&song), link: None, spoken: format!("{}: {BAND}, {song}", t("MUSIC")), tip: None });
        plaques.push(Plaque {
            mark: Mark::Disc,
            role: t("ORIGINAL GAME"),
            names: vec!["Total Annihilation"],
            detail: Some("Cavedog Entertainment · 1997"),
            link: None,
            spoken: format!("{}: {original}", t("ORIGINAL GAME")),
            tip: Some(original),
        });
        // (Three across where each is wide enough for its names, else two, else one.)
        let width = ui.available_width();
        let across = (1..=3).rev().find(|&k| (width - TILE_GAP * (k - 1) as f32) / k as f32 >= if k == 1 { 0.0 } else { 268.0 }).unwrap_or(1);
        let size = vec2(((width - TILE_GAP * (across - 1) as f32) / across as f32).floor(), PLAQUE_HEIGHT);
        // (Every plaque's names one size: the largest at which the longest fits.)
        let widest = plaques.iter().flat_map(|p| &p.names).map(|name| widgets::galley(ui, RichText::new(*name).font(strong(17.0))).size().x).fold(1.0, f32::max);
        let name_size = (17.0 * (about_art::plaque_room(size.x) / widest)).clamp(13.5, 17.0);
        let mut open_page = false;
        for (r, row) in plaques.chunks(across).enumerate() {
            if r > 0 {
                ui.add_space(TILE_GAP - ui.spacing().item_spacing.y);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = TILE_GAP;
                for (c, plaque) in row.iter().enumerate() {
                    let k = r * across + c;
                    // (Built in turn as they come into sight: along a row, then the next.)
                    let built = about_art::built(ui, ui.id().with(("about_plaque", k)), Rect::from_min_size(ui.cursor().min, size), since, 0.07 * k as f32);
                    let response = about_art::plaque(ui, plaque, size, name_size, built);
                    let response = match plaque.tip {
                        Some(tip) => response.hover_tip(tip),
                        None => response,
                    };
                    if plaque.link.is_some() && response.clicked() {
                        open_page = true;
                    }
                }
            });
        }
        if open_page {
            self.push(Action::OpenUrl(PROJECT_LEAD_URL.into()));
        }
        ui.add_space(space::L);
        let labels = [n("BUILT WITH"), n("THANKS")];
        let width = super::caption_width(ui, &labels);
        super::field_with(ui, labels[0], width, |ui| {
            wrapped(ui, "Rust · wgpu · winit · egui / eframe · symphonia · cpal", TEXT);
        });
        super::field_with(ui, labels[1], width, |ui| {
            wrapped(ui, t("The Total Annihilation community, whose decades of file-format research made this possible"), TEXT);
        });
    }

    // ---- The licences ------------------------------------------------------------------------

    /// The licences as three certificates side by side (one over another in a narrow window): TA
    /// Reborn's own (GPL-3.0-or-later; the licence and the third-party notices the package ships,
    /// when they are there), Total Annihilation's owners', and that no asset of the game is in it
    /// (with where the game is sold).
    fn licences(&mut self, ui: &mut Ui) {
        let [licence, notices] = shipped_documents();
        let statements = [
            (Mark::Licence, n("FREE SOFTWARE"), n("TA Reborn is free software under the GNU General Public License, version 3 or any later version: you may share and change it on its terms. It comes with no warranty. The open-source libraries it is built with keep their own licences, listed in THIRD-PARTY-NOTICES.txt.")),
            (Mark::Seal, n("TOTAL ANNIHILATION"), n("Total Annihilation is © its respective owners. TA Reborn is an unofficial, non-commercial fan project; it is not affiliated with or endorsed by the owners of Total Annihilation.")),
            (Mark::Disc, n("NO ORIGINAL ASSETS"), n("This project contains no original game assets — no units, maps, artwork, sound, music or video. It requires a legitimately owned copy of the game, such as \"Total Annihilation: Commander Pack\" from GOG.com or Steam.")),
        ];
        let across = if ui.available_width() >= 720.0 { 3 } else { 1 };
        let (mut open, mut go) = (None, None);
        even_rows(ui, "about_certificates", statements.len(), across, |i, ui, least| {
            let (mark, title, text) = statements[i];
            certificate(ui, mark, title, text, least, |ui| {
                if i == 0 && (licence.is_some() || notices.is_some()) {
                    ui.add_space(space::S);
                    ui.horizontal_wrapped(|ui| {
                        for (label, file) in [(n("LICENCE"), licence), (n("THIRD-PARTY NOTICES"), notices)] {
                            if let Some(file) = file && ui.add(ActionButton::secondary(label)).hover_tip(file.display().to_string()).clicked() {
                                open = Some(file.clone());
                            }
                        }
                    });
                }
                if i == 2 {
                    ui.add_space(space::S);
                    ui.horizontal_wrapped(|ui| {
                        for (label, url) in [("GOG", install::GOG_STORE_URL), ("STEAM", install::STEAM_STORE_URL)] {
                            if ui.add(ActionButton::secondary(label).about(&address(url))).hover_tip(url).clicked() {
                                go = Some(url);
                            }
                        }
                    });
                }
            })
        });
        if let Some(url) = go {
            self.push(Action::OpenUrl(url.into()));
        }
        if let Some(path) = open {
            self.push(Action::OpenPath(path));
        }
    }

    // ---- The service panel ---------------------------------------------------------------------

    /// The updates' settings beside the launcher's files and folders and this computer (two
    /// cards side by side, one over the other in a narrow window).
    fn service(&mut self, ui: &mut Ui) {
        let across = if ui.available_width() >= 720.0 { 2 } else { 1 };
        even_rows(ui, "about_service", 2, across, |i, ui, least| {
            let margin = 2.0 * widgets::card_margin();
            widgets::card(ui, |ui| {
                let top = ui.cursor().min.y;
                if i == 0 {
                    self.updates_settings(ui);
                    ui.add_space(space::L);
                    self.this_computer(ui);
                    stretch(ui, top, least - margin) + margin
                } else {
                    // (Beside a taller card its rows spread down to its foot, a seam between
                    // each two, rather than leaving the card's lower part empty.)
                    let own = self.files_and_folders(ui, top + least - margin);
                    stretch(ui, top, least - margin);
                    own + margin
                }
            })
            .inner
        });
    }

    /// Whether the launcher looks for updates, and where (for testers and builds of one's own).
    fn updates_settings(&mut self, ui: &mut Ui) {
        widgets::card_title(ui, "UPDATES");
        if switch_row(ui, "CHECK FOR UPDATES", "When the launcher starts: asks the update source for the newest version", &mut self.config.updates.check) {
            self.push(Action::RefreshUpdates);
        }
        egui::CollapsingHeader::new(widgets::caption("ADVANCED")).id_salt("updates_advanced").default_open(!self.config.updates.url.is_empty()).show(ui, |ui| {
            setting(ui, "UPDATE SOURCE", Some("A TOML file with version and url, or a GitHub latest-release API address; empty: the build's own"), |ui| {
                let hint = if crate::update::DEFAULT_SOURCE.is_empty() { t("None set") } else { crate::update::DEFAULT_SOURCE };
                let field = ui.add(egui::TextEdit::singleline(&mut self.config.updates.url).hint_text(hint).desired_width(ui.available_width().min(460.0)));
                // (Asked again once the address is typed.)
                if field.lost_focus() {
                    self.push(Action::RefreshUpdates);
                }
            });
        });
    }

    /// The launcher's files and folders, each with its way to the folder (the path kept to one
    /// line, its end in sight): a row each, spread down to `foot` where the card stands beside a
    /// taller one. How tall its contents are without the spreading.
    fn files_and_folders(&mut self, ui: &mut Ui, foot: f32) -> f32 {
        // (label, shown path, folder opened by the button)
        let rows = [
            (n("SETTINGS"), self.store.path.clone(), self.store.path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf()),
            (n("USER MODS"), self.store.dir().join("mods"), self.store.dir().join("mods")),
            (n("GAME LOG"), self.log_dir().join("game.log"), self.log_dir()),
            (n("PROGRAM"), launch::app_dir().unwrap_or_default(), launch::app_dir().unwrap_or_default()),
        ];
        let top = ui.cursor().min.y;
        widgets::card_title(ui, "FILES & FOLDERS");
        let rows_top = ui.cursor().min.y;
        // A row: its caption over its path, OPEN beside them, space above and below.
        const OPEN_HEIGHT: f32 = 26.0;
        const GAP: f32 = 3.0;
        let lines = ui.fonts_mut(|f| f.row_height(&strong(11.5)) + f.row_height(&mono(12.5))) + GAP;
        let block = lines.max(OPEN_HEIGHT);
        let least = block + 2.0 * space::S;
        let count = rows.len() as f32;
        let slot = ((foot - rows_top) / count).max(least);
        let width = ui.available_width();
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (k, (label, path, folder)) in rows.into_iter().enumerate() {
                let (rect, _) = ui.allocate_exact_size(vec2(width, slot), Sense::hover());
                if k > 0 {
                    ui.painter().add(metal::seam(rect.x_range(), rect.top()));
                }
                let mut row = ui.new_child(UiBuilder::new().max_rect(Rect::from_center_size(rect.center(), vec2(width, block)))
                    .layout(Layout::right_to_left(Align::Center)));
                if row.add(ActionButton::secondary("OPEN").height(OPEN_HEIGHT).about(t(label))).hover_tip(folder.display().to_string()).clicked() {
                    self.push(Action::OpenFolder(folder.clone()));
                }
                row.add_space(space::M);
                row.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = GAP;
                    ui.add(egui::Label::new(widgets::caption(label)).truncate());
                    let full = path.display().to_string();
                    let shown = path_tail(ui, &full, ui.available_width());
                    ui.add(egui::Label::new(RichText::new(shown).font(mono(12.5)).color(TEXT)).truncate()).hover_tip(&full);
                });
            }
        });
        rows_top - top + least * count
    }

    /// This computer as the launcher found it, and what a bug report wants to know copied in a
    /// click.
    fn this_computer(&mut self, ui: &mut Ui) {
        widgets::card_title(ui, "THIS COMPUTER");
        let computer = computer(ui.ctx());
        // (As the benchmark's report has them; "…" until the computer is looked at.)
        let gb = |mb: u64| tf("{gb} GB", &[("gb", &format!("{:.0}", mb as f32 / 1024.0))]);
        let (card, processor, memory) = computer.map_or_else(Default::default, |h| {
            (
                if h.vram_mb > 0 { format!("{} · {}", h.gpu, gb(h.vram_mb)) } else { h.gpu.clone() },
                if h.threads > 0 { tf("{cpu} · {threads} threads", &[("cpu", &h.cpu), ("threads", &h.threads)]) } else { h.cpu.clone() },
                if h.ram_mb > 0 { gb(h.ram_mb) } else { String::new() },
            )
        });
        let labels = [n("GRAPHICS CARD"), n("PROCESSOR"), n("MEMORY")];
        let width = super::caption_width(ui, &labels);
        for (label, value) in labels.into_iter().zip([card, processor, memory]) {
            super::field_with(ui, label, width, |ui| {
                wrapped(ui, if value.trim_start_matches(" · ").is_empty() { "…" } else { &value }, TEXT);
            });
        }
        ui.add_space(space::XS);
        if ui.add(ActionButton::secondary("COPY SYSTEM INFO")).hover_tip(t("The version, this computer, the game's folder and the mods in use, for a bug report")).clicked() {
            let report = self.system_report(computer);
            self.push(Action::Copy(report));
        }
    }

    /// What a bug report wants to know, in English (it is for the project): the version, this
    /// computer, the game's data, the settings that matter and the mods in use.
    pub(super) fn system_report(&self, computer: Option<&ta_config::hardware::Hardware>) -> String {
        let gb = |mb: u64| format!("{:.0} GB", mb as f64 / 1024.0);
        let mut lines = vec![format!("TA Reborn {}", crate::version_label()), format!("System: {} {}", std::env::consts::OS, std::env::consts::ARCH)];
        if let Some(hw) = computer {
            if !hw.gpu.is_empty() {
                lines.push(format!("Graphics card: {}{}", hw.gpu, if hw.vram_mb >= 1024 { format!(" ({})", gb(hw.vram_mb)) } else { String::new() }));
            }
            if !hw.cpu.is_empty() || hw.threads > 0 {
                lines.push(format!("Processor: {} ({} threads)", if hw.cpu.is_empty() { "?" } else { hw.cpu.as_str() }, hw.threads));
            }
            if hw.ram_mb > 0 {
                lines.push(format!("Memory: {}", gb(hw.ram_mb)));
            }
            if let Some((w, h)) = hw.screen {
                lines.push(format!("Screen: {w}x{h}{}", if hw.refresh_hz > 0 { format!(" at {} Hz", hw.refresh_hz) } else { String::new() }));
            }
            if let Some(handheld) = hw.handheld {
                lines.push(format!("Handheld: {}", handheld.name()));
            }
        }
        lines.push(match self.detection.install() {
            Some(i) => format!(
                "Game data: {} ({}{}{})",
                i.root.display(),
                i.source,
                i.store.name().map(|s| format!(", {s}")).unwrap_or_default(),
                i.build.as_ref().map(|b| format!(" build {b}")).unwrap_or_default()
            ),
            None => "Game data: not found".into(),
        });
        let g = &self.config.graphics;
        lines.push(format!("Graphics: {} at {}x{}, {:?}", g.preset.label(), g.width, g.height, g.window_mode));
        let language = &self.config.gameplay.language;
        lines.push(format!("Language: {}, interface scale {:.0}%", if language.is_empty() { "English" } else { language }, self.config.gameplay.ui_scale * 100.0));
        let mods = &self.config.mods.enabled;
        lines.push(if mods.is_empty() { "Mods: none".into() } else { format!("Mods: {}", mods.join(", ")) });
        lines.join("\n") + "\n"
    }
}

// ---- The parts' pieces ----------------------------------------------------------------------

/// A word stamped on the head: engraved letters in a recessed slot.
fn stamp(ui: &mut Ui, text: &str, colour: Color32) {
    let galley = widgets::galley(ui, RichText::new(text).font(strong(11.0)).extra_letter_spacing(ta_ui::i18n::tracking(1.2)));
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 16.0, 22.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text));
    let painter = ui.painter();
    painter.add(metal::well(rect, Color32::from_black_alpha(150)));
    painter.rect_stroke(rect, 2.0, Stroke::new(1.0, colour.gamma_multiply(0.35)), egui::StrokeKind::Inside);
    metal::embossed(painter, (rect.center() - galley.size() / 2.0).round(), galley, colour);
}

/// The project in three facts, side by side (one over another in a narrow window): written anew,
/// what modern hardware allows, and the player's own copy, as it was.
fn project_facts(ui: &mut Ui) {
    let facts = [
        (Mark::Nib, n("WRITTEN ANEW"), n("A clean-room reimplementation of the Total Annihilation engine, written from scratch in Rust, that keeps the 1997 classic's rules and content.")),
        (Mark::Chip, n("BUILT FOR TODAY"), n("High resolutions, a free perspective camera, dynamic lighting, larger armies and first-class mod support.")),
        (Mark::Lock, n("YOUR COPY, UNTOUCHED"), n("It reads the archives of your own installation directly — nothing is copied, converted or modified, and the original game keeps working as before.")),
    ];
    let across = if ui.available_width() >= 720.0 { 3 } else { 1 };
    even_rows(ui, "about_facts", facts.len(), across, |i, ui, least| {
        let (mark, title, text) = facts[i];
        certificate(ui, mark, title, text, least, |_| {})
    });
}

/// A certificate: a riveted plate with its mark in a well beside its title, its words under them,
/// and what `more` adds at its foot (buttons); at least `least` tall. Says how tall it is.
fn certificate(ui: &mut Ui, mark: Mark, title: &str, text: &str, least: f32, more: impl FnOnce(&mut Ui)) -> f32 {
    let background = ui.painter().add(Shape::Noop);
    let pad = space::L + 2.0;
    let inner = egui::Frame::new().inner_margin(egui::Margin::same(pad as i8)).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        let top = ui.cursor().min.y;
        ui.with_layout(Layout::top_down(Align::Min), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = space::M;
                let (well, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
                about_art::mark_well(ui.painter(), mark, well.center(), 15.0, 0.0);
                let label = t(title);
                let galley = widgets::wrapped_galley(ui, RichText::new(label).font(strong(13.5)).extra_letter_spacing(ta_ui::i18n::tracking(1.6)), ui.available_width());
                let (at, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
                response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, label));
                metal::embossed(ui.painter(), at.min, galley, CREAM);
            });
            ui.add_space(space::S);
            widgets::pretty_label(ui, RichText::new(t(text)).color(TEXT));
            more(ui);
        });
        stretch(ui, top, least - 2.0 * pad) + 2.0 * pad
    });
    ui.painter().set(background, metal::riveted_plate(ui.ctx(), inner.response.rect, PANEL, 0.6));
    inner.inner
}

/// Room added under what was drawn since `top` to make it `least` tall; how tall it was itself.
/// (Its foot set at `least` exactly: space added after the last widget would come after the gap
/// under it, and a stretched part would end that gap lower than the tallest one beside it.)
fn stretch(ui: &mut Ui, top: f32, least: f32) -> f32 {
    let own = ui.min_rect().max.y - top;
    ui.expand_to_include_y(top + least);
    own
}

/// `count` parts in rows of `across`, each as tall as the tallest of its row's contents (as
/// measured the frame before): `add` draws part `i` at least `least` tall and says how tall its
/// own contents are.
fn even_rows(ui: &mut Ui, id: &str, count: usize, across: usize, mut add: impl FnMut(usize, &mut Ui, f32) -> f32) {
    let across = across.max(1);
    let key = ui.id().with((id, across));
    let natural: Vec<f32> = ui.ctx().data(|d| d.get_temp(key)).unwrap_or_else(|| vec![0.0; count]);
    let mut measured = vec![0.0; count];
    for start in (0..count).step_by(across) {
        let end = (start + across).min(count);
        if across == 1 {
            measured[start] = add(start, ui, 0.0);
        } else {
            let tallest = natural[start..end].iter().copied().fold(0.0, f32::max);
            let heights = widgets::columns(ui, end - start, |columns| (start..end).zip(columns.iter_mut()).map(|(i, column)| add(i, column, tallest)).collect::<Vec<f32>>());
            measured[start..end].copy_from_slice(&heights);
        }
        if end < count {
            ui.add_space(TILE_GAP);
        }
    }
    if measured.iter().zip(&natural).any(|(m, n)| (m - n).abs() > 0.5) {
        ui.ctx().data_mut(|d| d.insert_temp(key, measured));
        ui.ctx().request_repaint();
    }
}

/// A link's address as a tile shows it: no scheme, no "www.", a store's page by its site alone.
fn address(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r).trim_start_matches("www.").trim_end_matches('/');
    match rest.split_once('/') {
        Some((host, _)) if host.contains("gog.com") || host.contains("steampowered") => host.to_string(),
        _ => rest.to_string(),
    }
}

/// `path` cut to fit `room` (in a path's font) from its start, its end kept in sight: "…\TA
/// Reborn\mods".
fn path_tail(ui: &Ui, path: &str, room: f32) -> String {
    let fits = |text: &str| widgets::galley(ui, RichText::new(text).font(mono(12.5))).size().x <= room;
    if fits(path) {
        return path.to_string();
    }
    let separator = if path.contains('\\') { '\\' } else { '/' };
    let parts: Vec<&str> = path.split(separator).collect();
    for k in 1..parts.len() {
        let tail = format!("…{separator}{}", parts[k..].join(&separator.to_string()));
        if fits(&tail) {
            return tail;
        }
    }
    parts.last().map_or_else(String::new, |last| format!("…{separator}{last}"))
}

/// This computer, looked at once (on a thread of its own: it asks Windows) the first time the
/// page wants it; nothing until it is known.
pub(crate) fn computer(ctx: &egui::Context) -> Option<&'static ta_config::hardware::Hardware> {
    static FOUND: OnceLock<ta_config::hardware::Hardware> = OnceLock::new();
    static ASKED: std::sync::Once = std::sync::Once::new();
    if let Some(found) = FOUND.get() {
        return Some(found);
    }
    ASKED.call_once(|| {
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = FOUND.set(ta_config::hardware::Hardware::detect());
            ctx.request_repaint();
        });
    });
    None
}

/// The licence and the third-party notices this copy came with, where it did: looked for once (they
/// neither come nor go while it runs).
fn shipped_documents() -> &'static [Option<PathBuf>; 2] {
    static FOUND: OnceLock<[Option<PathBuf>; 2]> = OnceLock::new();
    FOUND.get_or_init(|| <[PathBuf; 2]>::from(legal_files(&launch::app_dir().unwrap_or_default())).map(|file| file.is_file().then_some(file)))
}

/// Legal documents are package resources: beside portable binaries, or in a macOS
/// bundle's Resources directory. Resolve from the executable, independent of cwd.
fn legal_files(app_dir: &Path) -> (PathBuf, PathBuf) {
    let resources = ta_vfs::bundle_resource_dir(app_dir).unwrap_or_else(|| app_dir.to_path_buf());
    (resources.join("LICENSE.txt"), resources.join("THIRD-PARTY-NOTICES.txt"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legal_documents_resolve_from_bundle_and_portable_resources() {
        let root = std::env::temp_dir().join(format!("ta_about_resources_{}", std::process::id()));
        let contents = root.join("TA Reborn.app/Contents");
        for resources in [contents.join("Resources"), root.join("portable")] {
            std::fs::create_dir_all(&resources).unwrap();
            for name in ["LICENSE.txt", "THIRD-PARTY-NOTICES.txt"] {
                std::fs::write(resources.join(name), "packaged legal document").unwrap();
            }
        }
        for (programs, resources) in [(contents.join("MacOS"), contents.join("Resources")), (root.join("portable"), root.join("portable"))] {
            let (licence, notices) = legal_files(&programs);
            assert_eq!(licence, resources.join("LICENSE.txt"));
            assert_eq!(notices, resources.join("THIRD-PARTY-NOTICES.txt"));
            assert!(licence.is_file() && notices.is_file(), "both About-page document buttons must be available");
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn addresses_read_as_the_tiles_show_them() {
        assert_eq!(address(crate::app::WEBSITE_URL), "ta-reborn.com");
        assert_eq!(address(crate::app::PROJECT_URL), "github.com/Jared-woodruff/TA-Reborn");
        assert_eq!(address(install::GOG_STORE_URL), "gog.com");
        assert_eq!(address(install::STEAM_STORE_URL), "store.steampowered.com");
    }

    /// A launcher on its About page, its settings in a folder of its own.
    fn about_launcher(name: &str) -> (egui::Context, LauncherApp, PathBuf) {
        use clap::Parser as _;
        let dir = std::env::temp_dir().join(format!("ta_about_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("config.toml");
        let ctx = egui::Context::default();
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--page", "about", "--config", config.to_str().unwrap()]);
        let app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        (ctx, app, dir)
    }

    /// What a screen reader is told of the page after `frames` frames in a window `size` across:
    /// each node's name, where it is, and whether the keys can reach it and press it.
    fn spoken(ctx: &egui::Context, app: &mut LauncherApp, size: egui::Vec2, frames: usize) -> Vec<(String, egui::accesskit::Rect, bool)> {
        use eframe::App as _;
        ctx.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        let mut nodes = Vec::new();
        for _ in 0..frames {
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)), ..Default::default() };
            let mut output = ctx.run_ui(raw, |ui| {
                app.logic(ui.ctx(), &mut frame);
                app.ui(ui, &mut frame);
            });
            output.textures_delta.clear();
            nodes = output.platform_output.accesskit_update.map(|tree| tree.nodes).unwrap_or_default();
        }
        // (A label's words are its value; a control's, its label.)
        let pressable = |node: &egui::accesskit::Node| node.supports_action(egui::accesskit::Action::Focus) && node.supports_action(egui::accesskit::Action::Click);
        nodes.into_iter().filter_map(|(_, node)| Some((node.label().or(node.value())?.to_string(), node.bounds()?, pressable(&node)))).collect()
    }

    /// Everything the page offers is there at each of the launcher's window sizes, by the name a
    /// screen reader gives it, and inside the window: the ways out (the website, the source) and
    /// the updates' buttons at its head whatever tab is under it, and on their tabs the credits as
    /// credited (the team's lines, the project lead's page, the music, the original game), the
    /// facts, the certificates with the stores, the updates' setting, the files' folders and the
    /// report. What can be pressed, the keys reach (Tab) and press.
    #[test]
    fn the_about_page_offers_everything_by_name_at_every_size() {
        let (ctx, mut app, dir) = about_launcher("names");
        app.skins.shutdown();
        app.config.gameplay.reduced_motion = true;
        let team = ta_ui::credits::contributors();
        let mut head = vec!["Total Annihilation Reborn", "WEBSITE", "SOURCE CODE", "WHAT'S NEW", "CHECK NOW", "CREDITS", "THE PROJECT", "LEGAL", "THIS COMPUTER"];
        if app.detection.install().is_some() {
            head.push("WATCH THE CREDITS");
        }
        let lead = format!("{}, github.com/Jared-woodruff", team[0]);
        let voices = format!("{}; {}", team[3], team[4]);
        let on: [(Part, Vec<&str>, Vec<&str>); 4] = [
            (Part::Credits, vec![&lead, &team[1], &team[2], &voices, "MUSIC: Hadal Static, \u{201c}The War Reborn\u{201d}", "ORIGINAL GAME"], vec![&team[0]]),
            (Part::Project, vec!["WRITTEN ANEW", "BUILT FOR TODAY", "YOUR COPY, UNTOUCHED"], vec![]),
            (Part::Legal, vec!["FREE SOFTWARE", "TOTAL ANNIHILATION", "NO ORIGINAL ASSETS", "GOG, gog.com", "STEAM, store.steampowered.com"], vec!["GOG", "STEAM"]),
            (Part::Computer, vec!["CHECK FOR UPDATES", "COPY SYSTEM INFO", "OPEN"], vec!["COPY SYSTEM INFO", "OPEN"]),
        ];
        for size in [vec2(940.0, 600.0), vec2(1120.0, 720.0), vec2(1600.0, 900.0), vec2(480.0, 720.0)] {
            for (part, there, pressed) in &on {
                app.about.part = *part;
                let nodes = spoken(&ctx, &mut app, size, 4);
                let find = |name: &str| nodes.iter().find(|(label, _, _)| label.as_str() == name || label.starts_with(&format!("{name}:")) || label.starts_with(&format!("{name},")));
                for name in head.iter().chain(there) {
                    let (_, at, _) = find(name).unwrap_or_else(|| panic!("{size:?}, {part:?}: nothing named {name:?} in {:?}", nodes.iter().map(|n| &n.0).collect::<Vec<_>>()));
                    assert!(at.x1 <= size.x as f64 + 0.5 && at.x0 >= -0.5, "{size:?}, {part:?}: {name:?} runs out of the window: {at:?}");
                }
                for name in ["WEBSITE", "SOURCE CODE", "WHAT'S NEW"].iter().chain(pressed) {
                    assert!(find(name).is_some_and(|n| n.2), "{size:?}, {part:?}: {name:?} can be reached and pressed with the keys");
                }
            }
        }
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The day breaks once at the page's head; once it has, nothing there asks for frames until the
    /// pointer comes.
    #[test]
    fn the_head_rests_once_the_day_has_broken() {
        let (ctx, mut app, dir) = about_launcher("head");
        app.skins.shutdown();
        let frame = |app: &mut LauncherApp, now: f64| {
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1120.0, 720.0))), time: Some(now), ..Default::default() };
            let mut output = ctx.run_ui(raw, |ui| {
                let mut page = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 720.0))));
                app.about_head(&mut page, 560.0);
            });
            output.textures_delta.clear();
            output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
        };
        assert!(frame(&mut app, 0.0) < std::time::Duration::from_millis(50), "it comes");
        // (Its picture and the emblem are made on threads of their own.)
        let start = std::time::Instant::now();
        while app.posters.loading() || !app.foundry.stands(crate::foundry::Piece::Emblem) {
            assert!(start.elapsed().as_secs() < 30, "they never come");
            std::thread::sleep(std::time::Duration::from_millis(5));
            frame(&mut app, 0.1);
        }
        let late = (1..60).map(|k| frame(&mut app, 0.1 + k as f64 * 0.1)).last();
        assert!(late.is_some_and(|delay| delay > std::time::Duration::from_secs(1)), "{late:?}");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The system report says what a bug report needs: the version, the game's data, the
    /// settings that matter and the mods in use.
    #[test]
    fn the_system_report_holds_what_a_bug_report_needs() {
        let (_ctx, mut app, dir) = about_launcher("report");
        app.skins.shutdown();
        app.config.mods.enabled = vec!["escalation".into()];
        let report = app.system_report(Some(&ta_config::hardware::Hardware { gpu: "Test GPU".into(), vram_mb: 8192, threads: 8, ram_mb: 16384, cpu: "Test CPU".into(), ..Default::default() }));
        for part in [format!("TA Reborn {}", crate::version_label()), "Graphics card: Test GPU (8 GB)".into(), "Processor: Test CPU (8 threads)".into(), "Memory: 16 GB".into(), "Game data: ".into(), "Mods: escalation".into()] {
            assert!(report.contains(&part), "{part:?} in {report}");
        }
        assert!(!report.contains("Handheld"));
        // A Steam Deck says so.
        let deck = ta_config::hardware::Hardware { handheld: Some(ta_config::hardware::Handheld::SteamDeck), threads: 8, ..Default::default() };
        assert!(app.system_report(Some(&deck)).contains("Handheld: Steam Deck"));
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A path cut to fit keeps its end in sight; one that fits is whole.
    #[test]
    fn a_long_path_keeps_its_end() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let path = r"C:\Users\Someone\AppData\Roaming\TA Reborn\profiles\0123456789abcdef\config.toml";
        let mut cut = (String::new(), String::new());
        ctx.run_ui(egui::RawInput::default(), |ui| {
            cut = (path_tail(ui, path, 4000.0), path_tail(ui, path, 220.0));
        })
        .drop_without_applying_deltas();
        assert_eq!(cut.0, path);
        assert!(cut.1.starts_with('…') && cut.1.ends_with(r"\config.toml") && cut.1.len() < path.len(), "{}", cut.1);
    }

    /// Under reduced motion the plaques stand built at once.
    #[test]
    fn plaques_are_built_at_once_under_reduced_motion() {
        let ctx = egui::Context::default();
        ta_ui::motion::set_reduced(&ctx, true);
        let mut built = 0.0;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            built = about_art::built(ui, ui.id(), Rect::from_min_size(egui::Pos2::ZERO, vec2(200.0, 80.0)), 0.0, 0.5);
        })
        .drop_without_applying_deltas();
        assert_eq!(built, 1.0);
    }
}
