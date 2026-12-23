//! Settings page: the settings screen the game's options share (`ta_ui::settings`), editing
//! `config.toml`. Changes are saved automatically (see [`crate::persist`]).

use ta_ui::tooltip::TooltipExt as _;
use egui::{Align, Layout, RichText, Ui};
use crate::app::{Action, LauncherApp, PAGES, Page};
use crate::theme::*;
use crate::widgets::{self, ActionButton, caption};
use ta_ui::i18n::{n, t, tf};
use ta_ui::settings::Found;

/// Where a place the Settings search found leads ([`LauncherApp::search_elsewhere`]).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Place {
    Page(Page),
    /// A mod's details in the Mods library (by id).
    Mod(String),
    /// A map's in the Maps library (by its key).
    Map(String),
    /// A skin's in the Skins library (by id).
    Skin(String),
    /// A library, searching for what was searched for.
    Library(Page),
}

/// How many of a library's that match are listed by name (all of them a click away, in its
/// own search).
const LISTED: usize = 3;

/// What is on a page, in words it may be looked for by (its name aside).
pub(super) fn page_words(page: Page) -> &'static str {
    match page {
        Page::Play => n("play start launch battle continue saved games replays watch quick start skirmish campaign scenarios tutorial"),
        Page::Mods => n("mods mod install load order total conversion download updates"),
        Page::Maps => n("maps map skirmish import editor worlds favourites"),
        Page::Skins => n("skins skin colours colors paint livery camouflage editor"),
        Page::Profile => n("profile commander career rank achievements match history"),
        Page::Settings => "",
        Page::Benchmark => n("benchmark performance test score speed frame rate fps"),
        Page::About => n("about version credits licence license updates website source code system"),
    }
}


impl LauncherApp {
    pub(crate) fn settings_page(&mut self, ui: &mut Ui) {
        // (RESET ALL SETTINGS asks anew on a page come back to.)
        if ta_ui::fresh::anew(ui.ctx(), egui::Id::new("launcher_settings")) {
            self.confirm_reset = false;
        }
        let compact = ta_ui::settings::compact(ui.available_width() - 32.0);
        // The page's name, the search over all of the settings, and RESET ALL SETTINGS, in one row: the rest of
        // the window is the settings'. (In a narrow page RESET ALL stands after them, not over the first.)
        let about = n("Changes save by themselves and apply the next time the game starts. The game's Options show the same settings.");
        // (Its question takes its room from the search, by how wide it was last.)
        let asked = egui::Id::new("launcher_reset_settings_width");
        let controls = ui.data(|d| d.get_temp::<f32>(asked)).unwrap_or(190.0);
        let mut reset = egui::Rect::NOTHING;
        super::page_head_about(ui, "SETTINGS", Some(about), 440.0, |ui| {
            let room = ui.available_width();
            self.settings_view.search_box(ui, if compact { room } else { (room - controls - space::L).clamp(120.0, 480.0) });
            if !compact {
                reset = ui.allocate_space(egui::vec2(ui.available_width(), 32.0)).1;
            }
        });
        widgets::passing(ui, |ui| if let Some(error) = self.store.load_error.clone() {
            self.config_error_card(ui, &error);
        });
        // The settings fill what the window leaves: their card ends above the window's foot by the
        // column's margin there (the frame's, after a gap), from where it starts in this frame (under the
        // page's head, and a notice if there is one), its margins as laid out last frame. A point to
        // spare: a page a sixteenth of a point too tall brought the window's scroll bar, narrowing the page.
        let card_top = ui.cursor().min.y;
        let chrome_id = egui::Id::new("launcher_settings_chrome");
        let chrome = ui.ctx().data(|d| d.get_temp::<f32>(chrome_id)).unwrap_or(40.0);
        let foot = crate::app::page_margin(crate::app::compact_layout(ui.ctx().content_rect().size()));
        let height = (ui.clip_rect().bottom() - foot - ui.spacing().item_spacing.y - card_top - chrome - 1.0).max(250.0);
        // (GRAPHICS' OPTIMISE FOR THIS PC: the benchmark's settings for this computer.)
        let optimise = self.optimise_state();
        // (SOUNDTRACK's choices: the soundtracks the mods on bring, Forged Alliance's among them.)
        self.soundtracks.refresh(&self.mods, &self.config.mods.enabled);
        let host = ta_ui::settings::Host {
            in_game: false,
            msaa_running: 0,
            ray_tracing_running: false,
            native: native_resolution(ui),
            gpu_kind: super::about::computer(ui.ctx()).and_then(|hw| hw.gpu_kind),
            languages: &self.languages,
            language_dirs: &self.language_dirs,
            height: (!compact).then_some(height),
            experimental: !crate::experimental::Feature::ALL.is_empty(),
            soundtracks: self.soundtracks.names(),
            fa_menus: self.mods.get(ta_supcom::menus::MOD_ID).is_some() && self.config.mods.enabled.iter().any(|id| id == ta_supcom::menus::MOD_ID),
            optimise: Some(optimise.card()),
            // (Which displays there are is the game's to know: COMPANION DISPLAY offers AUTOMATIC
            // and the one chosen here.)
            displays: &[],
        };
        let enabled = !self.dialog_open();
        // (A name another commander has is said at once by the name's setting: the profile would
        // not take it.)
        self.settings_view.set_taken_names(self.profile_names_taken());
        // The search finds the launcher's pages, mods, maps and skins too, over the settings.
        let text = self.settings_view.search_text().to_string();
        let found = self.search_elsewhere(&text);
        self.settings_view.set_found(found.iter().map(|(found, _)| found.clone()).collect());
        let changes = widgets::card(ui, |ui| {
            ui.add_enabled_ui(enabled, |ui| self.settings_view.show(ui, &mut self.config, &host)).inner
        }).inner;
        self.take_optimised(changes.optimise, &optimise);
        if let Some(volume) = changes.heard {
            self.sounds.hear(ui.ctx(), &self.config.audio, volume);
        }
        if let Some((_, place)) = self.settings_view.take_found().and_then(|i| found.into_iter().nth(i)) {
            self.go_to(place, &text);
        }
        // (RESET ALL SETTINGS last, wherever it stands: the keys go from the search to the settings.)
        if compact {
            ui.add_space(space::L);
            ui.horizontal_wrapped(|ui| self.reset_settings_controls(ui));
        } else {
            let mut head = ui.new_child(egui::UiBuilder::new().id_salt("launcher_reset_settings").max_rect(reset).layout(Layout::right_to_left(Align::Center)));
            self.reset_settings_controls(&mut head);
            let wide = reset.right() - head.min_rect().left();
            if (wide - controls).abs() > 0.5 {
                ui.data_mut(|d| d.insert_temp(asked, wide));
                ui.ctx().request_discard("the search makes room for the question");
            }
        }
        let measured = ui.min_rect().bottom() - card_top - height;
        if !compact && (measured - chrome).abs() > 0.5 {
            ui.ctx().data_mut(|d| d.insert_temp(chrome_id, measured));
            ui.ctx().request_repaint();
        }
    }

    /// What the Settings search for `text` finds elsewhere in the launcher, and where each leads:
    /// its pages, by their names and what is on them; by name its mods (installed, and the
    /// catalogue's), maps and skins, a few of each, then all of them in their library's own search.
    /// The libraries as loaded: before the Maps page has read the maps, a look for it among them
    /// when nothing else is found.
    pub(crate) fn search_elsewhere(&self, text: &str) -> Vec<(Found, Place)> {
        let words: Vec<String> = text.to_lowercase().split_whitespace().map(str::to_owned).collect();
        if words.is_empty() {
            return Vec::new();
        }
        let matches = |texts: &[&str]| {
            let hay = texts.iter().map(|text| text.to_lowercase()).collect::<Vec<_>>().join(" ");
            words.iter().all(|word| hay.contains(word.as_str()))
        };
        let mut found = Vec::new();
        for page in PAGES.into_iter().filter(|&page| page != Page::Settings) {
            let (label, about) = (crate::app::page_label(page), page_words(page));
            if matches(&[label, t(label), about, t(about)]) {
                found.push((Found { kind: n("PAGE"), name: t(label).to_string(), detail: String::new() }, Place::Page(page)));
            }
        }
        // (A library's: a few by name, then all of them in its own search.)
        let library = |found: &mut Vec<(Found, Place)>, kind: &'static str, page: Page, hits: Vec<(String, String, Place)>| {
            let count = hits.len();
            for (name, detail, place) in hits.into_iter().take(LISTED) {
                found.push((Found { kind, name, detail }, place));
            }
            if count > LISTED {
                let name = tf("All {count} with “{text}”", &[("count", &count), ("text", &text.trim())]);
                found.push((Found { kind: crate::app::page_label(page), name, detail: String::new() }, Place::Library(page)));
            }
        };
        let mut mods: Vec<(String, String, Place)> = self.mods.mods.iter().filter(|m| matches(&[&m.info.manifest.name, crate::supcom::mod_name(&m.info.manifest), m.id()]))
            .map(|m| (crate::supcom::mod_name(&m.info.manifest).to_string(), String::new(), Place::Mod(m.id().to_string()))).collect();
        mods.extend(crate::catalogue::MODS.iter().filter(|entry| self.mods.get(entry.id).is_none() && matches(&[entry.name, entry.id]))
            .map(|entry| (entry.name.to_string(), String::new(), Place::Mod(entry.id.to_string()))));
        library(&mut found, n("MOD"), Page::Mods, mods);
        if self.maps.loaded_for.is_some() {
            // (The battle maps before the campaigns' missions.)
            let mut maps: Vec<&crate::maps::Entry> = self.maps.catalogue.entries.iter().filter(|entry| matches(&[&entry.title])).collect();
            maps.sort_by_key(|entry| entry.campaign);
            library(&mut found, n("MAP"), Page::Maps, maps.into_iter().map(|entry| (entry.title.clone(), entry.source.clone(), Place::Map(entry.key.clone()))).collect());
        }
        let skins = self.skins.catalog.entries.iter().filter_map(|entry| {
            let name = super::builtin_skin_name(&entry.id).unwrap_or_else(|| entry.name.clone());
            matches(&[&name, &entry.name]).then(|| (name, String::new(), Place::Skin(entry.id.clone())))
        }).collect();
        library(&mut found, n("SKIN"), Page::Skins, skins);
        // The maps not read yet (the Maps page reads them), and nothing else found: a look for it
        // among them, a map's name being what such a word most likely is.
        if self.maps.loaded_for.is_none() && found.is_empty() && text.trim().chars().count() >= 3 {
            found.push((Found { kind: n("MAPS"), name: tf("Look for “{text}” among the maps", &[("text", &text.trim())]), detail: String::new() }, Place::Library(Page::Maps)));
        }
        found
    }

    /// Goes where a place the Settings search found leads: its page, a mod's, map's or skin's
    /// details in its library, or a library searching for `text`. (The skins' library lies under the
    /// editor: one with changes is asked about first.)
    pub(crate) fn go_to(&mut self, place: Place, text: &str) {
        if matches!(place, Place::Skin(_) | Place::Library(Page::Skins)) {
            if self.skin_at_risk(Action::GoTo(place.clone(), text.to_string())) { return; }
            self.skins.editor = None;
        }
        match place {
            Place::Page(page) => self.open_page(page),
            Place::Mod(id) => {
                self.open_page(Page::Mods);
                self.show_mod_details(&id);
            }
            Place::Map(key) => {
                self.open_page(Page::Maps);
                self.maps.details_open = true;
                // (The filters that would hide it cleared: else the page chose another in its place.)
                self.maps.choose(key, &self.config.maps);
            }
            Place::Skin(id) => {
                self.open_page(Page::Skins);
                self.skins.browser.inspecting = id.clone();
                self.skins.browser.details_open = true;
                self.skins.browser.reveal = Some(id);
            }
            Place::Library(page) => {
                self.open_page(page);
                let text = text.trim().to_string();
                match page {
                    Page::Mods => {
                        self.mods_tab = crate::app::ModsTab::Library;
                        self.mod_library.query = text;
                    }
                    Page::Maps => self.maps.query = text,
                    Page::Skins => self.skins.browser.query = text,
                    _ => {}
                }
            }
        }
    }

    fn reset_settings_controls(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.x = 10.0;
        // (Its question comes up where the button is, and the button where the question was: with the
        // keys, the focus goes to CANCEL, and back.)
        let place = egui::Id::new("launcher_reset_settings");
        if self.confirm_reset {
            let fresh = ta_ui::fresh::just_up(ui.ctx(), place);
            // RESET ALL SETTINGS before CANCEL, as in every question of the launcher's (what cannot
            // be undone first, the way out last): in the heading's row, laid out from the right,
            // as in the narrow page's, from the left.
            let order = if ui.layout().prefer_right_to_left() { [false, true] } else { [true, false] };
            for reset in order {
                let answer = ui.add(if reset { ActionButton::danger("RESET ALL SETTINGS") } else { ActionButton::secondary("CANCEL").answers(fresh) });
                if !reset {
                    ta_ui::pad::takes_over(&answer, place);
                }
                if answer.clicked() {
                    self.confirm_reset = false;
                    ta_ui::pad::gives_way(&answer, place);
                    if reset {
                        let undo = Action::UndoReset(self.commander(), Box::new(self.config.clone()));
                        ta_ui::settings::restore_all(&mut self.config, native_resolution(ui));
                        self.notify_with(t("Every setting is back to how it came"), AMBER, n("UNDO"), undo);
                    }
                }
            }
            ui.label(RichText::new(ta_ui::i18n::t("Game folder and mods are kept.")).color(STEEL));
        } else {
            let ask = ui.add(ActionButton::secondary("RESET ALL SETTINGS")).hover_tip(ta_ui::i18n::t("Every category back to how it came"));
            ta_ui::pad::takes_over(&ask, place);
            if ask.clicked() {
                self.confirm_reset = true;
                ta_ui::pad::gives_way(&ask, place);
            }
        }
    }

    fn config_error_card(&mut self, ui: &mut Ui, error: &str) {
        let backup = self.store.backup.clone();
        widgets::card_accent(ui, Some(AMBER), |ui| {
            widgets::card_title(ui, "SETTINGS FILE COULD NOT BE READ");
            ui.label(
                RichText::new(match backup {
                    Some(backup) => ta_ui::i18n::tf("Defaults are in use. The unreadable file was backed up to {path}.", &[("path", &backup.display())]),
                    None => ta_ui::i18n::t(
                        "Defaults are in use. The file will be backed up to config.toml.bak before your next change \
                             is saved.",
                    )
                    .to_owned(),
                })
                .color(TEXT),
            );
            egui::CollapsingHeader::new(caption("DETAILS")).id_salt("config_error").show(ui, |ui| {
                ui.label(RichText::new(error).font(mono(11.5)).color(STEEL));
            });
        });
    }
}

/// The monitor's size in physical pixels, if known.
pub(super) fn native_resolution(ui: &Ui) -> Option<(u32, u32)> {
    ui.input(|i| {
        let size = i.viewport().monitor_size?;
        // winit reports monitor_size in zoomed egui points. Both display DPI and
        // the player's interface zoom must be undone to recover physical pixels.
        let scale = ui.pixels_per_point();
        Some(((size.x * scale).round() as u32, (size.y * scale).round() as u32))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ta_config::{Audio, Graphics};

    #[test]
    fn native_display_resolution_is_independent_of_interface_zoom() {
        for zoom in [0.75, 1.0, 1.5, 2.0] {
            for dpi in [1.0, 1.5, 2.0] {
                let ctx = egui::Context::default();
                ctx.set_zoom_factor(zoom);
                let mut native = None;
                for _ in 0..3 {
                    let mut input = egui::RawInput::default();
                    let viewport = input.viewports.entry(egui::ViewportId::ROOT).or_default();
                    viewport.native_pixels_per_point = Some(dpi);
                    viewport.monitor_size = Some(egui::vec2(3840.0, 2160.0) / (zoom * dpi));
                    ctx.run_ui(input, |ui| native = native_resolution(ui)).drop_without_applying_deltas();
                }
                assert_eq!(native, Some((3840, 2160)), "zoom {zoom}, display scale {dpi}");
            }
        }
    }

    #[test]
    fn resetting_preferences_preserves_profile_identity_and_installed_content() {
        let mut config = ta_config::Config::default();
        config.gameplay.player_name = "ARM Commander".into();
        config.gameplay.language = "de".into();
        config.gameplay.reduced_motion = true;
        config.audio.music = 0.2;
        config.graphics.bloom = false;
        config.launcher.themed_cursor = false;
        config.game_dir = Some("original-game".into());
        config.mods.enabled = vec!["my-mod".into()];
        // Every category's own (the launcher's included), and the keys.
        config.launcher.on_play = ta_config::OnPlay::Close;
        config.updates.check = false;
        config.gameplay.radial_menu = false;
        config.keys.set("attack", "Z");
        // Not settings: the graphics card found, the games joined lately, the launcher's window.
        config.graphics.gpu = "Some Card".into();
        config.gameplay.recent_games = vec![ta_config::RecentGame { address: "10.0.0.2:7777".into(), title: "Friday".into() }];
        config.launcher.window = Some([1200.0, 800.0]);
        let folder = config.game_dir.clone();
        let mods = config.mods.clone();
        ta_ui::settings::restore_all(&mut config, None);
        assert_eq!(config.gameplay.player_name, "ARM Commander");
        assert_eq!(config.gameplay.language, "de", "reset keeps the language already displayed, as category resets do");
        assert!(!config.gameplay.reduced_motion && config.gameplay.radial_menu);
        assert_eq!(config.graphics, Graphics { gpu: "Some Card".into(), ..Graphics::default() });
        assert_eq!(config.audio, Audio::default());
        assert_eq!(config.keys, ta_config::Keys::default());
        assert_eq!(config.game_dir, folder);
        assert_eq!(config.mods, mods);
        assert_eq!(config.launcher.themed_cursor, ta_config::Launcher::default().themed_cursor);
        assert_eq!(config.launcher.on_play, ta_config::OnPlay::default(), "the launcher's own category comes back too");
        assert!(config.updates.check);
        assert_eq!(config.gameplay.recent_games.len(), 1, "the games joined lately are not a setting");
        assert_eq!(config.launcher.window, Some([1200.0, 800.0]));
    }

    /// The Settings search finds the launcher's pages (by their names and what is on them), and by
    /// name its mods (the catalogue's too), maps and skins, over the settings: "benchmark", which no
    /// setting is about, the Benchmark page; "skin" the Skins page; "mayhem" a catalogue mod;
    /// "coast", the maps not read yet, a look among them. A click on one goes there.
    #[test]
    fn the_settings_search_finds_the_pages_and_the_libraries_by_name() {
        use clap::Parser;
        let root = std::env::temp_dir().join(format!("ta_settings_search_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let config = root.join("config.toml");
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()),
            crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", config.to_str().unwrap()]));
        app.skins.shutdown();
        let found = app.search_elsewhere("benchmark");
        assert_eq!(found.first().map(|(found, place)| (found.name.as_str(), place.clone())), Some(("BENCHMARK", Place::Page(Page::Benchmark))), "{found:?}");
        assert!(app.search_elsewhere("skin").iter().any(|(_, place)| *place == Place::Page(Page::Skins)));
        let found = app.search_elsewhere("mayhem");
        assert!(found.iter().any(|(found, place)| found.name == "Total Mayhem" && *place == Place::Mod("totalmayhem".into())), "{found:?}");
        assert!(!found.iter().any(|(_, place)| *place == Place::Library(Page::Maps)), "a mod found: no look among the maps");
        assert_eq!(app.search_elsewhere("coast").into_iter().map(|(_, place)| place).collect::<Vec<_>>(), [Place::Library(Page::Maps)],
            "the maps not read yet, nothing else found: a look among them");
        assert!(app.search_elsewhere("  ").is_empty());
        // Through the page: the place listed, and a click on it.
        app.open_page(Page::Settings);
        app.settings_view.set_search("benchmark");
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1120.0, 720.0));
        let mut at = None;
        for frame in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), time: Some(10.0 + frame as f64), ..Default::default() }, |ui| app.settings_page(ui));
            output.textures_delta.clear();
            fn find(shape: &egui::Shape, out: &mut Option<egui::Pos2>) {
                match shape {
                    egui::Shape::Text(text) if text.galley.text() == "BENCHMARK  ›" => *out = Some(text.galley.rect.translate(text.pos.to_vec2()).center()),
                    egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| find(s, out)),
                    _ => {}
                }
            }
            output.shapes.iter().for_each(|clipped| find(&clipped.shape, &mut at));
        }
        let at = at.expect("BENCHMARK listed over the settings");
        let events = [vec![egui::Event::PointerMoved(at)], vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }],
            vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }]];
        for (frame, events) in events.into_iter().enumerate() {
            ctx.run_ui(egui::RawInput { screen_rect: Some(screen), time: Some(20.0 + frame as f64 * 0.05), events, ..Default::default() }, |ui| app.settings_page(ui)).drop_without_applying_deltas();
        }
        assert_eq!(app.page, Page::Benchmark, "the click goes to the page");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The page is as wide whichever category is shown, or the search: it fits its window, with no
    /// scroll bar of the window's to come and go and move RESET ALL SETTINGS and the card's edge.
    #[test]
    fn the_settings_page_keeps_its_width_whatever_is_shown() {
        use clap::Parser;
        let root = std::env::temp_dir().join(format!("ta_settings_width_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ta_ui::motion::set_reduced(&ctx, true);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()),
            crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", root.join("config.toml").to_str().unwrap()]));
        app.skins.shutdown();
        app.open_page(Page::Settings);
        let mut frame = eframe::Frame::_new_kittest();
        for (size, sizes) in [(egui::vec2(1120.0, 720.0), "1120x720"), (egui::vec2(1920.0, 1080.0), "1920x1080"), (egui::vec2(1280.0, 800.0), "1280x800")] {
            let mut edges = Vec::new();
            for shown in ["gameplay", "controls", "graphics", "sound", "launcher", "search"] {
                match shown {
                    "search" => app.settings_view.set_search("volume"),
                    category => {
                        app.settings_view.set_search("");
                        app.settings_view.open(ta_ui::settings::Category::ALL.iter().copied().find(|c| c.label().eq_ignore_ascii_case(category)).unwrap());
                    }
                }
                let mut right = None;
                for _ in 0..8 {
                    let output = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), ..Default::default() }, |ui| {
                        eframe::App::logic(&mut app, ui.ctx(), &mut frame);
                        eframe::App::ui(&mut app, ui, &mut frame);
                    });
                    fn find(shape: &egui::Shape, out: &mut Option<f32>) {
                        match shape {
                            egui::Shape::Text(text) if text.galley.text() == "RESET ALL SETTINGS" => *out = Some(text.galley.rect.translate(text.pos.to_vec2()).max.x),
                            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| find(s, out)),
                            _ => {}
                        }
                    }
                    right = None;
                    output.shapes.iter().for_each(|clipped| find(&clipped.shape, &mut right));
                    output.drop_without_applying_deltas();
                }
                edges.push((shown, right.map(|x| x.round())));
            }
            let first = edges[0].1;
            assert!(first.is_some(), "{sizes}: RESET ALL SETTINGS shown: {edges:?}");
            assert!(edges.iter().all(|(_, x)| *x == first), "{sizes}: the same width for every category and the search: {edges:?}");
        }
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// RESET ALL SETTINGS double clicked asks, and resets nothing, in the wide page and in the narrow one
    /// (there the red button lay under the second click); a yes is one once the question has been up for half
    /// a second, and has an UNDO, for the commander whose settings they are. Left and come back to, the page
    /// asks nothing.
    #[test]
    fn a_double_click_on_reset_all_settings_resets_nothing() {
        use crate::app::driven::Driven;
        for (pixels, scale) in [(egui::vec2(1120.0, 720.0), 1.0), (egui::vec2(1120.0, 720.0), 1.5), (egui::vec2(620.0, 600.0), 1.0)] {
            let (mut launcher, _, made) = Driven::new("reset_all", &["First", "Second"], pixels);
            launcher.app.config.gameplay.ui_scale = scale;
            launcher.app.config.gameplay.unit_limit = 700;
            launcher.app.config.keys.set("move", "K");
            launcher.app.open_page(Page::Settings);
            launcher.settle();
            let own = launcher.app.config.clone();
            // (At the foot of the narrow page.)
            let reset = "RESET ALL SETTINGS";
            launcher.bring(reset);
            let at = launcher.named(reset).unwrap().rect.center();
            launcher.click_at(at);
            launcher.wait(0.1);
            launcher.click_at(at);
            launcher.click(reset);
            assert_eq!(launcher.app.config, own, "{pixels:?} at {scale}");
            assert!(launcher.named("CANCEL").is_some(), "{pixels:?} at {scale}: still asked");
            launcher.app.open_page(Page::About);
            launcher.settle();
            launcher.app.open_page(Page::Settings);
            launcher.settle();
            assert!(launcher.named("CANCEL").is_none(), "{pixels:?} at {scale}: asked anew");
            launcher.bring(reset);
            launcher.click(reset);
            launcher.wait(0.6);
            launcher.click(reset);
            launcher.settle();
            let config = &launcher.app.config;
            assert_eq!((config.gameplay.unit_limit, config.gameplay.ui_scale, config.keys.bindings.len()), (ta_config::Gameplay::default().unit_limit, 1.0, 0), "{pixels:?} at {scale}");
            // (Motion is back with the rest: its notice slides in.)
            launcher.wait(1.0);
            launcher.click("UNDO");
            launcher.settle();
            assert_eq!(launcher.app.config, own, "{pixels:?} at {scale}: put back");
            // One commander's settings are not made another's.
            launcher.app.config.gameplay.unit_limit = 900;
            launcher.app.apply(Action::UndoReset(Some(made[1].id.clone()), Box::new(own)), &eframe::Frame::_new_kittest());
            assert_eq!(launcher.app.config.gameplay.unit_limit, 900);
            launcher.done();
        }
    }

    /// RESTORE DEFAULTS' question takes its room from the categories: the page stays as tall as it was, with
    /// no scroll bar of the window's come beside it, and nothing moves under the pointer. In every language.
    #[test]
    fn the_question_of_restore_defaults_moves_nothing_beside_it() {
        use crate::app::driven::{Driven, in_every_language};
        in_every_language("pages::settings::tests::the_question_of_restore_defaults_moves_nothing_beside_it", || {
            let (mut launcher, _, _) = Driven::new("defaults_question", &["First"], egui::vec2(1120.0, 720.0));
            launcher.app.open_page(Page::Settings);
            for category in ta_ui::settings::Category::ALL {
                launcher.app.settings_view.open(category);
                launcher.settle();
                let place = |launcher: &Driven| launcher.named(t("RESET ALL SETTINGS")).unwrap().rect;
                let before = place(&launcher);
                launcher.click(t("RESTORE DEFAULTS"));
                launcher.settle();
                assert!(launcher.says(t("KEEP")) && launcher.says(t("RESTORE")), "{category:?}: the question whole");
                assert_eq!(place(&launcher), before, "{category:?}");
            }
            launcher.done();
        });
    }

    /// Every setting's list is its own where the words of a language leave no room for its choices side by side:
    /// the launcher that is driven fails on egui's mark of two controls under one id.
    #[test]
    fn every_settings_list_is_its_own() {
        use crate::app::driven::{Driven, in_every_language};
        in_every_language("pages::settings::tests::every_settings_list_is_its_own", || {
            let (mut launcher, _, _) = Driven::new("own_lists", &["First"], egui::vec2(1120.0, 720.0));
            launcher.app.open_page(Page::Settings);
            for (pixels, scale) in [(egui::vec2(940.0, 600.0), 1.0), (egui::vec2(1120.0, 720.0), 1.0), (egui::vec2(1120.0, 720.0), 1.25), (egui::vec2(1280.0, 720.0), 1.5)] {
                (launcher.pixels, launcher.app.config.gameplay.ui_scale) = (pixels, scale);
                for category in ta_ui::settings::Category::ALL {
                    launcher.app.settings_view.open(category);
                    launcher.settle();
                }
            }
            launcher.done();
        });
    }

    /// A map the Settings search found opens though the Maps page's own search would hide it: its
    /// filters are cleared (else the page chose another map in its place, or none).
    #[test]
    fn a_map_found_by_the_settings_search_opens_whatever_the_maps_page_filters() {
        use clap::Parser;
        let root = std::env::temp_dir().join(format!("ta_settings_search_map_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()),
            crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", root.join("config.toml").to_str().unwrap()]));
        app.skins.shutdown();
        app.maps.catalogue = crate::maps::tests::sample_catalogue(&root);
        let coast = app.maps.catalogue.entries.iter().find(|entry| entry.title == "Coast").map(|entry| entry.key.clone()).expect("Coast");
        // (The Maps page left searching for another map: the sample's maps are both on the Moon.)
        app.maps.query = "base".into();
        assert!(!app.maps.visible(&app.config.maps).iter().any(|&at| app.maps.catalogue.entries[at].key == coast), "Coast hidden by the search");
        app.go_to(Place::Map(coast.clone()), "coast");
        assert_eq!(app.page, Page::Maps);
        assert_eq!(app.maps.selected, coast, "the map found is the one chosen");
        assert!(!app.maps.filtered(), "the search that hid it is cleared");
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }
}
