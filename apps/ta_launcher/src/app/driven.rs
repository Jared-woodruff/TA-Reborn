//! The launcher in a player's hands, for tests: whole frames on a clock of their own, the mouse and the
//! keys, and every control by the name a screen reader says.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use clap::Parser as _;
use eframe::App as _;
use egui::accesskit::{Action, ActionRequest, NodeId, Role, TreeId};
use egui::{Event, Key, LayerId, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, Vec2};
use ta_config::profiles::{Allegiance, Profile, ProfileStore};

use super::LauncherApp;

impl LauncherApp {
    /// Its commander (one is there from now on) has a battle behind them: no newcomer.
    pub(crate) fn has_fought(&mut self) {
        self.profiles.active.get_or_insert_with(|| Profile { id: "veteran".into(), name: "Veteran".into(), ..Default::default() });
        (self.profiles.career_file, self.profiles.career.matches_finished) = (super::profiles::CareerFile::Read, 1);
    }
}

/// A control, or a line of words, as a screen reader has it.
#[derive(Clone, Debug)]
pub(crate) struct Spoken {
    pub id: NodeId,
    pub role: Role,
    pub name: String,
    pub rect: Rect,
    /// What of it can be reached: the part of it the list it is in shows.
    pub seen: Rect,
    pub focused: bool,
    /// Whether it does nothing now.
    pub off: bool,
    /// What it is in: the page, or something over it (a control's alone).
    pub layer: Option<LayerId>,
}

/// Words painted: where, how much of that can be seen, and on how many lines.
#[derive(Clone, Debug)]
pub(crate) struct Painted {
    pub text: String,
    pub rect: Rect,
    pub seen: Rect,
    /// Where their letters themselves are, of what can be seen: without the room a line keeps over them, and
    /// that before them in a row of labels.
    pub ink: Rect,
    /// The part of the window they are painted in: the view of the list they are in.
    pub view: Rect,
    /// Letters of theirs are cut off at a side of it.
    pub cut: bool,
    /// They end in dots: there was no room for the rest.
    pub short: bool,
    pub lines: usize,
    /// What they are in: the page, or something over it (none: no control is in it).
    pub layer: Option<LayerId>,
}

/// Words as they lie in egui's lists: the same ones, at the same place.
type Lying = (usize, [u32; 2]);

fn lying(text: &egui::epaint::TextShape) -> Lying {
    (Arc::as_ptr(&text.galley) as usize, [text.pos.x.to_bits(), text.pos.y.to_bits()])
}

/// The words of `shape`, one after another.
pub(crate) fn each_word<'a>(shape: &'a Shape, found: &mut impl FnMut(&'a egui::epaint::TextShape)) {
    match shape {
        Shape::Text(text) => found(text),
        Shape::Vec(shapes) => shapes.iter().for_each(|shape| each_word(shape, found)),
        _ => {}
    }
}

/// The layer that each of the words painted so far in this frame is in.
fn layers_of_words(ctx: &egui::Context) -> HashMap<Lying, LayerId> {
    let mut known: Vec<LayerId> = ctx.memory(|memory| memory.layer_ids().collect());
    known.extend(ctx.viewport(|viewport| viewport.this_pass.widgets.layer_ids().collect::<Vec<_>>()));
    let mut words = HashMap::new();
    ctx.graphics(|graphics| {
        for (layer, list) in known.iter().filter_map(|layer| Some((*layer, graphics.get(*layer)?))) {
            list.all_entries().for_each(|entry| each_word(&entry.shape, &mut |text| {
                words.insert(lying(text), layer);
            }));
        }
    });
    words
}

pub(crate) struct Driven {
    pub root: PathBuf,
    pub ctx: egui::Context,
    pub app: LauncherApp,
    /// The window's size in pixels: its points are these at the interface's scale.
    pub pixels: Vec2,
    pub time: f64,
    /// The last frame's controls and labels.
    pub spoken: Vec<Spoken>,
    /// The words it painted.
    pub words: Vec<Painted>,
    /// Files held over the window, dragged from elsewhere.
    pub over: Vec<PathBuf>,
    /// What every frame so far has asked of the system: words and pictures to be copied, pages to be opened.
    pub commands: Vec<egui::OutputCommand>,
    /// The page, the window and the interface's scale, and for how many frames they have been so.
    stood: (crate::app::Page, Vec2, f32, u32),
}

impl Driven {
    /// A launcher in a folder of its own, in a window `pixels` large, with these commanders on the device:
    /// the first of them its player. No copy of the game is found.
    pub fn new(name: &str, commanders: &[&str], pixels: Vec2) -> (Driven, ProfileStore, Vec<Profile>) {
        let root = std::env::temp_dir().join(format!("ta_launcher_driven_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = ProfileStore::open(&root).unwrap();
        // (Whatever day it is: a season is put on by the tests that want one.)
        let mut settings = ta_config::Config::default();
        settings.launcher.seasonal_effects = false;
        let made: Vec<Profile> = commanders.iter().map(|name| store.create(name, Allegiance::Arm, None, &settings).unwrap()).collect();
        store.select(&made[0].id).unwrap();
        (Self::on(root, pixels), store, made)
    }

    /// A launcher on the folder `root`, as it is.
    pub fn on(root: PathBuf, pixels: Vec2) -> Driven {
        Self::started(root, pixels, &["--pretend-missing"])
    }

    /// [`on`](Self::on), with these words after its command.
    pub fn started(root: PathBuf, pixels: Vec2, more: &[&str]) -> Driven {
        let config = root.join("config.toml");
        let ctx = egui::Context::default();
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--config", config.to_str().unwrap()].into_iter().chain(more.iter().copied()));
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), args);
        // (It takes up the language of its settings as it starts: a test in another has to have it still.)
        if let Ok(code) = std::env::var(LANGUAGE) {
            assert_eq!(ta_ui::i18n::language(), if code == "en" { "" } else { &code }, "the launcher speaks another language than the test");
        }
        app.skins.shutdown();
        app.config.gameplay.reduced_motion = true;
        app.config.launcher.seasonal_effects = false;
        ctx.enable_accesskit();
        let stood = (app.page, pixels, 1.0, 0);
        let mut driven = Driven { root, ctx, app, pixels, time: 1.0, spoken: Vec::new(), words: Vec::new(), over: Vec::new(), commands: Vec::new(), stood };
        driven.settle();
        driven
    }

    /// The end of it, its folder with it.
    pub fn done(self) {
        let Driven { root, app, .. } = self;
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    pub fn frame(&mut self, events: Vec<Event>) -> egui::FullOutput {
        self.time += 1.0 / 60.0;
        // (What had the keys, unless this frame lets go of them: a press of the pointer elsewhere, Escape.)
        let lets_go = events.iter().any(|event| matches!(event, Event::PointerButton { pressed: true, .. } | Event::Key { key: Key::Escape, .. }));
        let had = self.focused().filter(|_| !lets_go);
        let screen = Rect::from_min_size(Pos2::ZERO, self.pixels / self.ctx.zoom_factor());
        let hovered_files = self.over.iter().map(|path| egui::HoveredFile { path: Some(path.clone()), ..Default::default() }).collect();
        let input = RawInput { screen_rect: Some(screen), time: Some(self.time), focused: true, events, hovered_files, ..Default::default() };
        let mut frame = eframe::Frame::_new_kittest();
        let (app, mut words_in) = (&mut self.app, HashMap::new());
        let mut output = self.ctx.run_ui(input, |ui| {
            app.logic(ui.ctx(), &mut frame);
            app.ui(ui, &mut frame);
            words_in = layers_of_words(ui.ctx());
        });
        output.textures_delta.clear();
        self.commands.extend(output.platform_output.commands.iter().cloned());
        let tree = output.platform_output.accesskit_update.take().expect("an accessibility tree");
        let controls_in: HashMap<NodeId, (LayerId, Rect)> = self.ctx.viewport(|viewport| viewport.prev_pass.widgets.layers().flat_map(|(layer, widgets)| widgets.iter().map(|widget| (widget.id.accesskit_id(), (*layer, widget.interact_rect)))).collect());
        let words = |id: &NodeId| tree.nodes.iter().find(|(other, _)| other == id).and_then(|(_, label)| label.value().or(label.label()));
        let before = std::mem::take(&mut self.spoken);
        self.spoken = tree.nodes.iter().filter_map(|(id, node)| {
            let at = node.bounds()?;
            let rect = Rect::from_min_max(egui::pos2(at.x0 as f32, at.y0 as f32), egui::pos2(at.x1 as f32, at.y1 as f32));
            let name = node.label().map(str::to_owned).or_else(|| Some(node.labelled_by().iter().filter_map(words).collect::<Vec<_>>().join(" ")).filter(|name| !name.is_empty()))
                .or_else(|| node.value().map(str::to_owned)).unwrap_or_default();
            let (layer, seen) = controls_in.get(id).copied().unzip();
            Some(Spoken { id: *id, role: node.role(), name, rect, seen: seen.unwrap_or(rect), focused: *id == tree.focus, off: node.is_disabled(), layer })
        }).collect();
        if let Some(file) = std::env::var_os("TA_TEST_SHIFTS") {
            let (page, pixels, zoom, frames) = self.stood;
            let same = (page, pixels, zoom) == (self.app.page, self.pixels, self.ctx.zoom_factor());
            self.stood = (self.app.page, self.pixels, self.ctx.zoom_factor(), if same { frames + 1 } else { 0 });
            self.tell_shifts(&before, had, std::path::Path::new(&file));
        }
        self.words.clear();
        for clipped in &output.shapes {
            let view = clipped.clip_rect;
            each_word(&clipped.shape, &mut |text| {
                // (egui's own mark, in builds to try things out: two controls take the clicks and the keys for each other.)
                let words = text.galley.text();
                assert!(!(words.contains("use of ") && words.contains(" ID ")), "{:?} at {:?} x{}: two controls under one id: {words}", self.app.page, self.pixels, self.ctx.zoom_factor());
                let rect = text.galley.rect.translate(text.pos.to_vec2());
                let letters = text.galley.rows.iter().map(|row| row.row.visuals.mesh_bounds.translate(row.pos.to_vec2())).fold(Rect::NOTHING, Rect::union).translate(text.pos.to_vec2());
                let ink = letters.intersect(view);
                let cut = ink.is_positive() && (letters.min.x < view.min.x - 1.5 || letters.max.x > view.max.x + 1.5);
                self.words.push(Painted { text: text.galley.text().to_owned(), rect, seen: rect.intersect(view), ink, view, cut, short: text.galley.elided, lines: text.galley.rows.len(), layer: words_in.get(&lying(text)).copied() });
            });
        }
        output
    }

    /// Adds to `file` a line for each control that is another than in the frame `before`: one told apart by its place
    /// among those laid out, which came or went before it. It loses the keys then, and a click that was under way. (With
    /// `TA_TEST_SHIFTS=<file>` every test that drives a launcher tells its own. On another page, or in a window made
    /// another size, only what stands round the pages is looked at: the rail, the header and the footer. One that is
    /// off has its stand-in in its place, which hands the keys on.)
    fn tell_shifts(&self, before: &[Spoken], had: Option<String>, file: &std::path::Path) {
        let known = |spoken: &[Spoken]| {
            let mut known: HashMap<(String, String, bool), Vec<(NodeId, Rect, LayerId)>> = HashMap::new();
            for one in spoken.iter().filter(|one| one.role != Role::Label && !one.name.is_empty()) {
                if let Some(layer) = one.layer { known.entry((format!("{:?}", one.role), one.name.clone(), one.off)).or_default().push((one.id, one.rect, layer)); }
            }
            known
        };
        let (was, is) = (known(before), known(&self.spoken));
        let (settled, foot) = (self.stood.3 > 4, self.pixels.y / self.ctx.zoom_factor() - 44.0);
        let round = |at: &Rect| at.max.x < 200.0 || at.max.y < 64.0 || at.min.y > foot;
        let test = std::thread::current().name().unwrap_or_default().to_owned();
        let mut told: String = is.iter().filter_map(|(what, now)| {
            let ([(id, at, layer)], [(old, from, under)]) = (now.as_slice(), was.get(what)?.as_slice()) else { return None };
            (id != old && layer == under && (at.size() - from.size()).length() < 1.0 && (settled || (at == from && round(at)))).then(|| {
                format!("{:?}\t{}\t{}\t{from:?} -> {at:?}\t{test}\n", self.app.page, what.0, what.1)
            })
        }).collect();
        // (And what had the keys, where nothing has them any more: the next arrow begins at the top of the window.)
        if let Some(had) = had.filter(|_| settled && self.focused().is_none()) {
            told += &format!("{:?}\tLOST\t{had}\t\t{test}\n", self.app.page);
        }
        if !told.is_empty() {
            use std::io::Write as _;
            std::fs::OpenOptions::new().create(true).append(true).open(file).unwrap().write_all(told.as_bytes()).unwrap();
        }
    }

    /// In `season` from now on, all of its parts made and up.
    pub fn dress(&mut self, season: ta_config::SeasonalTheme) {
        (self.app.config.launcher.seasonal_effects, self.app.config.launcher.seasonal_theme) = (true, season);
        self.settle();
        self.until(|driven| ta_ui::seasonal::idle(&driven.ctx));
        self.settle();
    }

    /// A few frames: a page lays itself out over its first.
    pub fn settle(&mut self) {
        for _ in 0..5 {
            self.frame(Vec::new());
        }
    }

    pub fn wait(&mut self, seconds: f64) {
        self.time += seconds;
        self.frame(Vec::new());
    }

    /// Frames until `what` is so (a file read behind the interface's back).
    pub fn until(&mut self, what: impl Fn(&Driven) -> bool) {
        let start = std::time::Instant::now();
        while !what(self) {
            assert!(start.elapsed() < crate::PATIENCE, "it never came");
            self.frame(Vec::new());
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// A stand-in for the game in the launcher's folder, in its settings: found as it next looks.
    pub fn install_a_game(&mut self) -> PathBuf {
        let game = self.root.join("game");
        std::fs::create_dir_all(&game).unwrap();
        for file in ta_vfs::install::REQUIRED_FILES {
            std::fs::write(game.join(file), b"").unwrap();
        }
        self.app.config.game_dir = Some(game.clone());
        game
    }

    /// A launcher with a stand-in for the game found all along, and nothing left to say of its first start.
    pub fn with_a_game(&mut self) {
        self.install_a_game();
        self.app.config.gameplay.reduced_motion = true;
        self.app.first_run = None;
        self.app.rescan();
        self.settle();
    }

    /// The Play page's PLAY, which says how things stand after its name.
    pub fn play(&self) -> Option<&Spoken> {
        let named = format!("{} · ", ta_ui::i18n::t("Play"));
        self.spoken.iter().find(|control| control.role == Role::Button && control.name.starts_with(&named))
    }

    /// The part of the page in sight: the view the button called `name` is in, as its words have it.
    pub fn in_sight(&self, name: &str) -> Rect {
        let button = self.there(name).rect;
        self.words.iter().find(|word| button.intersects(word.rect) && word.view.width() >= button.width()).unwrap_or_else(|| panic!("{name}'s words")).view
    }

    /// Words painted over others of the same page or dialog: none where it is laid out well. (What comes over
    /// a page hides some of its words. Embossed, a word is painted several times, a point apart, and a tab's
    /// name again over its name and its number; and a comma may hang into what is under it.)
    pub fn collisions(&self) -> Vec<(Painted, Painted)> {
        let seen: Vec<&Painted> = self.words.iter().filter(|word| word.ink.is_positive()).collect();
        let again = |a: &Painted, b: &Painted| (a.text.starts_with(&b.text) || b.text.starts_with(&a.text)) && (a.rect.min - b.rect.min).length() < 6.0;
        let over = |a: &Painted, b: &Painted| a.layer == b.layer && Self::lie_over(a.ink, b.ink) && !again(a, b);
        seen.iter().enumerate().flat_map(|(i, a)| seen[i + 1..].iter().filter(move |b| over(a, b)).map(move |b| ((*a).clone(), (*b).clone()))).collect()
    }

    /// Whether one of these lies over the other, by more than a hair.
    pub fn lie_over(a: Rect, b: Rect) -> bool {
        let both = a.intersect(b);
        both.width() > 1.5 && both.height() > 2.5
    }

    /// Left alone for more than a minute, it draws nothing more: else what goes on asking for its next frame.
    /// (Its work behind the page goes by the real clock, and other tests' launchers start some for it: a frame
    /// that asks for none after it is looked for.)
    pub fn rests(&mut self) -> Result<(), String> {
        self.settle();
        self.wait(super::SETTLE + 5.0);
        let start = std::time::Instant::now();
        loop {
            let next = self.frame(Vec::new()).viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            if next.as_secs() >= 1 {
                return Ok(());
            }
            if start.elapsed() > crate::PATIENCE {
                return Err(format!("the next frame after {next:?}, asked for by {:?}", self.ctx.repaint_causes()));
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// The control called `name` in the last frame.
    pub fn named(&self, name: &str) -> Option<&Spoken> {
        self.spoken.iter().find(|control| control.role != Role::Label && control.name == name)
    }

    fn there(&self, name: &str) -> &Spoken {
        self.named(name).unwrap_or_else(|| panic!("{name} is there: {:?}", self.spoken.iter().filter(|c| c.role != Role::Label).map(|c| &c.name).collect::<Vec<_>>()))
    }

    /// Whether the last frame says this somewhere it can be seen.
    pub fn says(&self, words: &str) -> bool {
        self.words.iter().any(|word| word.text == words && word.seen.contains_rect(word.rect.shrink(0.5)))
    }

    /// The left button pressed and let go at `at`, a frame each.
    pub fn click_at(&mut self, at: Pos2) {
        let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        self.frame(vec![Event::PointerMoved(at), button(true)]);
        self.frame(vec![button(false)]);
        self.frame(Vec::new());
    }

    pub fn click(&mut self, name: &str) {
        self.click_at(self.there(name).rect.center());
    }

    /// Scrolls to the control called `name`: it is in sight.
    pub fn bring(&mut self, name: &str) {
        let target = self.there(name).id;
        self.frame(vec![Event::AccessKitActionRequest(ActionRequest { action: Action::ScrollIntoView, target_tree: TreeId::ROOT, target_node: target, data: None })]);
        self.settle();
    }

    /// `key` pressed and let go, a frame each.
    pub fn tap(&mut self, key: Key) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers: Modifiers::NONE }]);
        }
        self.settle();
    }

    /// `key` pressed, and then no more frames than the launcher asks for: what a window that is let
    /// rest shows.
    pub fn press(&mut self, key: Key) {
        let mut output = self.frame([false, true].map(|pressed| Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers: Modifiers::NONE }).to_vec());
        for _ in 0..60 {
            if output.viewport_output[&egui::ViewportId::ROOT].repaint_delay > std::time::Duration::from_millis(20) {
                break;
            }
            output = self.frame(Vec::new());
        }
    }

    /// Gives the keyboard's focus to the control called `name`, as Tab would.
    pub fn focus_on(&mut self, name: &str) {
        let request = ActionRequest { action: Action::Focus, target_tree: TreeId::ROOT, target_node: self.there(name).id, data: None };
        self.frame(vec![Event::AccessKitActionRequest(request)]);
        self.settle();
        assert_eq!(self.focused().as_deref(), Some(name));
    }

    /// Whether what the page shows is read: the skins, and on the Maps page the maps. (On another they wait to be
    /// read again for as long as it stands: a mod's folder moved by a test beside this one lets go of them here too.)
    pub fn read(&self) -> bool {
        let maps = &self.app.maps;
        !maps.busy() && !self.app.skins.busy() && (self.app.page != super::Page::Maps || maps.loaded_for.is_some() && !maps.needs_scan)
    }

    /// The name of what has the keyboard's focus in the last frame.
    pub fn focused(&self) -> Option<String> {
        self.spoken.iter().find(|control| control.focused && control.role != Role::Window).map(|control| control.name.clone())
    }
}

/// Runs `check` in a process of its own, for the test called `test` (its whole path). Each launcher that
/// another test starts sets the language, which has every other one in the process look through its maps
/// again: what goes by a launcher left alone has none beside it.
pub(crate) fn on_its_own(test: &str, check: impl FnOnce()) {
    const ALONE: &str = "TA_TEST_ON_ITS_OWN";
    if std::env::var_os(ALONE).is_some() {
        return check();
    }
    let run = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", test, "--nocapture"]).env(ALONE, "1").output().unwrap();
    let said = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
    assert!(run.status.success() && said.contains("1 passed"), "{said}");
}

/// The language a test's own process runs in ([`in_every_language`]).
pub(crate) const LANGUAGE: &str = "TA_TEST_LANGUAGE";

/// Runs `check` with the interface in each of its languages, in a process of its own: the language is the
/// whole program's, and the other tests want theirs. `test` is the calling test's full name, which that
/// process runs again. (`TA_LANG`: a launcher that is started takes up its settings' language else, English.)
pub(crate) fn in_every_language(test: &str, check: impl FnOnce()) {
    in_languages(test, &ta_data::lang::WITH_ENGLISH, check);
}

/// [`in_every_language`], in those written in letters alone (Chinese, Japanese and Korean words are short).
pub(crate) fn in_every_lettered_language(test: &str, check: impl FnOnce()) {
    let lettered: Vec<&str> = ta_data::lang::WITH_ENGLISH.into_iter().filter(|code| !ta_ui::i18n::is_cjk(code)).collect();
    in_languages(test, &lettered, check);
}

/// [`in_every_language`], in these `languages` alone.
pub(crate) fn in_languages(test: &str, languages: &[&str], check: impl FnOnce()) {
    if let Ok(code) = std::env::var(LANGUAGE) {
        ta_ui::i18n::set_language(&code, &[std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lang")]).unwrap();
        return check();
    }
    // (A few at a time: each is a launcher.)
    for some in languages.chunks(4) {
        let run = |code: &&str| {
            let mut again = std::process::Command::new(std::env::current_exe().unwrap());
            again.args(["--exact", test, "--nocapture"]).env(LANGUAGE, *code).env("TA_LANG", *code).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
            (code.to_string(), again.spawn().unwrap())
        };
        for (code, run) in some.iter().map(run).collect::<Vec<_>>() {
            let result = run.wait_with_output().unwrap();
            let said = format!("{}{}", String::from_utf8_lossy(&result.stdout), String::from_utf8_lossy(&result.stderr));
            assert!(result.status.success() && said.contains("1 passed"), "{code}:\n{said}");
        }
    }
}

mod tests {
    use super::super::{ModsTab, Page, profiles::ProfileTab};
    use super::*;
    use egui::vec2;

    /// The controls in a list are who they are wherever it is scrolled to: one told apart by its place among those laid
    /// out is another as they come and go before it, and loses the keys, a click that was under way, and slides as a
    /// switch that was turned.
    #[test]
    fn a_lists_controls_are_the_same_wherever_it_is_scrolled_to() {
        use ta_config::profiles::{MatchContext, MatchCounters, MatchMode};
        let (mut launcher, store, made) = Driven::new("same_controls", &["First", "Second"], vec2(1120.0, 720.0));
        for at in 0..24 {
            let folder = launcher.root.join("mods").join(format!("mod-{at:02}"));
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("mod.toml"), format!("id = \"mod-{at:02}\"\nname = \"Mod {at:02}\"\n")).unwrap();
            launcher.app.config.mods.enabled.push(format!("mod-{at:02}"));
        }
        for at in 0..60 {
            store.award_match(&made[0].id, &format!("battle-{at}"), &MatchCounters { kills: 5, played_seconds: 900 + at, finished: true, won: at % 2 == 0, ..Default::default() },
                &MatchContext { mode: MatchMode::Skirmish, map: format!("Field {at:02}"), ..Default::default() }).unwrap();
        }
        launcher.with_a_game();
        launcher.app.refresh_mods();
        launcher.app.profiles.refresh();
        let lists: [(&str, fn(&mut LauncherApp)); 8] = [
            ("the mods", |app| app.open_page(Page::Mods)),
            ("the mods' rows", |app| app.mod_library.view = crate::mod_library::View::List),
            ("the load order", |app| app.mods_tab = ModsTab::LoadOrder),
            ("the maps", |app| app.open_page(Page::Maps)),
            ("the skins", |app| app.open_page(Page::Skins)),
            ("the battles", |app| app.profiles.show_page(ProfileTab::History)),
            ("the achievements", |app| app.profiles.show_page(ProfileTab::Achievements)),
            ("the settings", |app| {
                app.open_page(Page::Settings);
                app.settings_view.open(ta_ui::settings::Category::Controls);
            }),
        ];
        let mut wrong = Vec::new();
        for (list, show) in lists {
            show(&mut launcher.app);
            launcher.settle();
            launcher.until(|launcher| launcher.read() && (launcher.app.page != Page::Profile || launcher.app.profile_read()));
            launcher.settle();
            let mut known: HashMap<(String, String), NodeId> = HashMap::new();
            let (mut first, mut last) = (Vec::new(), Vec::new());
            // (The settings' own is right of their categories, over the keyboard.)
            let over = if list == "the settings" { egui::pos2(800.0, 300.0) } else { egui::pos2(480.0, 450.0) };
            for step in 0..9 {
                let controls: Vec<((String, String), NodeId)> = launcher.spoken.iter().filter(|control| control.layer.is_some() && !matches!(control.role, Role::Label | Role::Window | Role::GenericContainer | Role::ScrollView) && !control.name.is_empty())
                    .map(|control| ((format!("{:?}", control.role), control.name.clone()), control.id)).collect();
                for (what, id) in controls.iter().filter(|(what, _)| controls.iter().filter(|(other, _)| other == what).count() == 1) {
                    if known.insert(what.clone(), *id).is_some_and(|was| was != *id) { wrong.push(format!("{list}, {step} on: {what:?}")); }
                }
                // (Where its words stand: some lists lay out all they have, others what is in sight.)
                last = launcher.words.iter().filter(|word| word.view.contains(over)).map(|word| (word.text.clone(), word.rect.min)).collect();
                if step == 0 { first = last.clone(); }
                let wheel = Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -130.0), phase: egui::TouchPhase::Move, modifiers: Modifiers::NONE };
                launcher.frame(vec![Event::PointerMoved(over), wheel]);
                for _ in 0..4 { launcher.wait(0.1); }
                launcher.settle();
            }
            assert!(first != last, "{list}: it scrolls");
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        launcher.done();
    }

    /// With the keys, the player's place is kept: a list opens on what is chosen in it and gives the focus
    /// back as it closes; a dialog gives it back to the button it was opened with. (Each let go of it, and the
    /// way began again at the top of the page: two dozen Tabs from one setting to the next.)
    #[test]
    fn the_keys_keep_their_place_through_a_list_and_a_dialog() {
        let (mut launcher, _, _) = Driven::new("keys_keep_place", &["First", "Second"], vec2(1120.0, 720.0));
        launcher.app.open_page(Page::Settings);
        launcher.app.settings_view.open(ta_ui::settings::Category::Graphics);
        launcher.settle();
        let time = launcher.app.config.graphics.time_of_day;
        let list = "TIME OF DAY";
        assert!(launcher.named(list).is_some_and(|control| control.role == Role::ComboBox), "{:?}", launcher.spoken);
        launcher.focus_on(list);
        launcher.tap(Key::Enter);
        let chosen = launcher.focused().expect("the list opens on what is chosen in it");
        assert_ne!(chosen, list);
        launcher.tap(Key::ArrowDown);
        assert_ne!(launcher.focused().expect("the next choice"), chosen);
        launcher.tap(Key::Enter);
        assert_ne!(launcher.app.config.graphics.time_of_day, time, "it is chosen");
        assert_eq!(launcher.focused().as_deref(), Some(list), "and the list has the focus back");
        // Left with Escape: the same, nothing changed.
        let time = launcher.app.config.graphics.time_of_day;
        launcher.tap(Key::Enter);
        assert_ne!(launcher.focused().as_deref(), Some(list));
        launcher.tap(Key::Escape);
        assert_eq!((launcher.focused().as_deref(), launcher.app.config.graphics.time_of_day), (Some(list), time));

        launcher.app.profiles.show_page(ProfileTab::Overview);
        launcher.until(|launcher| launcher.app.profiles.details.is_some());
        launcher.settle();
        launcher.focus_on("EDIT PROFILE");
        launcher.tap(Key::Enter);
        assert!(launcher.named("SAVE PROFILE").is_some());
        assert_ne!(launcher.focused().as_deref(), Some("EDIT PROFILE"));
        launcher.tap(Key::Escape);
        assert!(launcher.named("SAVE PROFILE").is_none());
        assert_eq!(launcher.focused().as_deref(), Some("EDIT PROFILE"));
        launcher.done();
    }
}
