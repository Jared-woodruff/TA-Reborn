//! A new version: the Play page's card that says so, and the controls it shares with the About
//! page's updates card (UPDATE NOW, the download's progress, WHAT'S NEW).

use ta_ui::tooltip::TooltipExt as _;
use egui::{Align, Context, Id, Rect, RichText, Sense, Ui, UiBuilder, pos2, vec2};
use ta_ui::i18n::{t, tf};
use ta_ui::metal;
use ta_ui::steel::{Lamp, Works};

use super::getmods::{megabytes, progress, progress_with_cross, rail_width};
use super::play::{gap, measured};
use super::{paragraph, wrapped};
use crate::app::{Action, LauncherApp, UpdateWait};
use crate::library::screen::level_with;
use crate::theme::*;
use crate::update::{Release, Step, UpdateState};
use crate::widgets::{self, ActionButton, Glyph};

/// Where the height of the card on the Play page is kept from frame to frame.
const UNDER: &str = "launcher_update_room";
/// How tall its buttons are.
const TALL: f32 = 34.0;

/// What a button of the update does ([`LauncherApp::update_buttons`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    /// Downloads the version and installs it.
    Update,
    /// Opens its page: a copy Setup did not install cannot update itself.
    Get,
    /// Installs what is downloaded already.
    Install,
    /// Shows what it brings.
    News,
}

impl Press {
    fn button(self, label: &str) -> ActionButton<'_> {
        match self {
            Press::Update | Press::Install => ActionButton::primary(label).min_width(170.0),
            Press::Get => ActionButton::primary(label),
            Press::News => ActionButton::secondary(label),
        }
        .height(TALL)
    }
}

/// Where what can be done about a new version stands on its card, `room` wide with `buttons` that wide on it, `between`
/// them: at the words' right in a column that wide, its buttons side by side or (`true`) one over the other, all at
/// the widest's width, which leaves more to words that are long (`warns`). `None`: under the words, too narrow otherwise.
/// Without buttons it is a rail that runs there, the update on its way.
fn aside(room: f32, buttons: &[f32], between: f32, warns: bool) -> Option<(f32, bool)> {
    const LEAST: f32 = 340.0;
    let leaves = |column: f32| room - space::XL - column;
    if buttons.is_empty() {
        return (room >= 660.0).then(|| ((room * 0.38).clamp(300.0, 400.0).round(), false));
    }
    let row = buttons.iter().sum::<f32>() + between * (buttons.len() - 1) as f32;
    let widest = buttons.iter().copied().fold(0.0, f32::max);
    if leaves(row) >= if warns { 560.0 } else { LEAST } {
        Some((row, false))
    } else {
        (leaves(widest) >= LEAST).then_some((widest, buttons.len() > 1))
    }
}

impl LauncherApp {
    /// A new version is out: what it is, and the way to it (put away until the next start with
    /// its cross, unless it is on its way). Red while its last try failed, as the status bar's
    /// word of it is.
    pub(super) fn update_card(&mut self, ui: &mut Ui) {
        let UpdateState::Available(release) = &self.update else { return };
        if !self.update_stands() { return; }
        let coming = self.update_coming();
        let release = release.clone();
        let light = if self.update_failed() { Lamp::Red } else { Lamp::Green };
        let mut hide = false;
        let card = widgets::card(ui, |ui| {
            // What it is; and what can be done about it at its right, where there is the room for both.
            let (at, room) = (ui.cursor().min, ui.available_width());
            let cross = if coming { 0.0 } else { 26.0 + space::S };
            let buttons = self.update_buttons(&release);
            let widths: Vec<f32> = buttons.iter().map(|(press, label)| press.button(label).width_in(ui).ceil()).collect();
            let between = ui.spacing().item_spacing;
            let beside = aside(room - cross, &widths, between.x, self.update_warns());
            let words = room - cross - beside.map_or(0.0, |(does, _)| does + space::XL);
            let told = ui.scope_builder(UiBuilder::new().max_rect(Rect::from_min_size(at, vec2(words, f32::INFINITY))), |ui| {
                let (line, response) = ui.allocate_exact_size(vec2(words, 22.0), Sense::hover());
                let title = tf("TA REBORN v{version} IS OUT", &[("version", &release.number())]);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, title.clone()));
                let lamps = Rect::from_min_size(pos2(line.min.x, line.center().y - 7.0), vec2(19.0, 14.0));
                let mut works = Works::new(ui.ctx(), 1.0);
                works.of(lamps).lamps(lamps, 3, 3.0, light);
                ui.painter().add(works.done());
                let title = widgets::fitted_galley(ui, |size| RichText::new(&title).font(strong(size)), 17.0, words - 28.0, 0.75);
                metal::embossed(ui.painter(), level_with(&title, line.min.x + 28.0, line.center().y), title, CREAM);
                // (A release's notes are in English: their first lines shown in English, a word of the new version in
                // other languages. Where there is something to read before the button is, that alone: it is the news
                // then, and WHAT'S NEW tells the rest.)
                if !self.update_says(ui) {
                    let summary = release.summary();
                    measured(ui, |ui| {
                        if ta_ui::i18n::language().is_empty() && !summary.is_empty() {
                            wrapped(ui, &crate::news::brief(&summary, 2), TEXT);
                        } else {
                            paragraph(ui, "A new version of TA Reborn is out. WHAT'S NEW tells what it brings.");
                        }
                    });
                }
            }).response.rect;
            if !coming {
                // (In a ui of its own: a scope would have what comes next begin at the cross's foot, over the words.)
                let corner = Rect::from_min_size(pos2(at.x + room - 26.0, at.y - 2.0), vec2(26.0, 26.0));
                let mut corner = ui.new_child(UiBuilder::new().id_salt("later").max_rect(corner));
                hide = widgets::icon_button(&mut corner, Glyph::Close, true).hover_tip(t("Later")).clicked();
            }
            if let Some((does, over)) = beside {
                let tall = match buttons.len() {
                    0 => super::getmods::PROGRESS_HEIGHT,
                    n if over => n as f32 * TALL + (n - 1) as f32 * between.y,
                    _ => TALL,
                };
                let place = Rect::from_min_size(pos2(at.x + room - cross - does, (told.center().y - tall / 2.0).max(at.y).round()), vec2(does, tall));
                ui.scope_builder(UiBuilder::new().max_rect(place), |ui| {
                    if over {
                        for (press, label) in &buttons { self.update_button(ui, &release, *press, label, does); }
                    } else {
                        self.update_does(ui, &release);
                    }
                });
            } else {
                ui.add_space(space::XS);
                self.update_does(ui, &release);
            }
        });
        if std::mem::take(&mut self.focus_update) {
            ui.scroll_to_rect(card.response.rect, Some(Align::Min));
        }
        gap(ui, space::XL);
        if hide {
            self.update_hidden = true;
        }
    }

    /// [`Self::update_card`] on the Play page, under its first screen, which leaves the room for it ([`Self::update_room`]).
    pub(super) fn update_under(&mut self, ui: &mut Ui) {
        if !self.update_stands() { return; }
        let (top, planned) = (ui.cursor().top(), self.update_room(ui.ctx()));
        gap(ui, space::L);
        self.update_card(ui);
        let took = ui.cursor().top() - top;
        ui.data_mut(|data| data.insert_temp(Id::new(UNDER), took));
        if (planned - took).abs() > 1.0 {
            ui.ctx().request_discard("the room for the card of a new version");
        }
    }

    /// How tall the card of a new version is with the air round it, as it last was; 0 without one.
    pub(super) fn update_room(&self, ctx: &Context) -> f32 {
        if !self.update_stands() { return 0.0; }
        ctx.data(|data| data.get_temp(Id::new(UNDER))).unwrap_or(148.0)
    }

    /// Whether there is a card of a new version: one is out, and it is not put away (or it is on its way).
    pub(super) fn update_stands(&self) -> bool {
        matches!(self.update, UpdateState::Available(_)) && (!self.update_hidden || self.update_coming())
    }

    /// The last try at the update failed, or it did not start: said in red until the next.
    fn update_failed(&self) -> bool {
        self.update_error.is_some() || self.download.as_ref().is_some_and(|d| matches!(d.step, Step::Failed(_)))
    }

    /// What can be done about it ([`Self::update_does`]); above that what is to be read before ([`Self::update_says`]).
    pub(super) fn update_controls(&mut self, ui: &mut Ui, release: &Release) {
        if self.update_says(ui) {
            ui.add_space(space::XS);
        }
        self.update_does(ui, release);
    }

    /// Whether there is anything to read before the button is ([`Self::update_says`]).
    fn update_warns(&self) -> bool { self.update_failed() || self.update_leaves_saves() }

    /// The update leaves saved games behind, and there is still time to finish them.
    fn update_leaves_saves(&self) -> bool {
        matches!(self.download.as_ref().map(|d| &d.step), None | Some(Step::Failed(_) | Step::Ready(_))) && self.saves_left_behind()
    }

    /// Why the last try failed, and what the update leaves behind, read before the button is. Whether there was
    /// anything to say.
    fn update_says(&self, ui: &mut Ui) -> bool {
        measured(ui, |ui| {
            if let Some(Step::Failed(e)) = self.download.as_ref().map(|d| &d.step) {
                wrapped(ui, &tf("The update failed: {error}", &[("error", e)]), RED);
            }
            if let Some(e) = &self.update_error {
                wrapped(ui, &tf("The update did not start: {error}", &[("error", e)]), RED);
            }
            // (Said before it is too late: what the release cannot say is whether its simulation
            // is another, but every new version so far has had one.)
            if self.update_leaves_saves() {
                wrapped(ui, t("Your saved games will most likely not continue after the update: a saved battle continues only on the version of TA Reborn that made it. Finish the ones you want to first (replays can still be watched)."), WARN);
            }
        });
        self.update_warns()
    }

    /// The buttons there are for it, with their words: UPDATE NOW (the release's page instead, for a copy Setup did not
    /// install) and WHAT'S NEW, INSTALL NOW for one that is downloaded. None while it is on its way.
    fn update_buttons(&self, release: &Release) -> Vec<(Press, String)> {
        match self.download.as_ref().map(|d| &d.step) {
            None if self.update_coming() => Vec::new(),
            None | Some(Step::Failed(_)) => {
                let size = release.setup.as_ref().map_or(0, |a| a.size);
                let first = if self.can_install(release) {
                    let label = if size > 0 { tf("UPDATE NOW · {size}", &[("size", &megabytes(size))]) } else { t("UPDATE NOW").to_string() };
                    Some((Press::Update, label))
                } else {
                    (!release.url.is_empty()).then(|| (Press::Get, t("GET THE UPDATE").to_string()))
                };
                first.into_iter().chain([(Press::News, t("WHAT'S NEW").to_string())]).collect()
            }
            Some(Step::Ready(_)) if !self.update_go => vec![(Press::Install, t("INSTALL NOW").to_string())],
            Some(_) => Vec::new(),
        }
    }

    /// One of them, at least `wide`.
    fn update_button(&mut self, ui: &mut Ui, release: &Release, press: Press, label: &str, wide: f32) {
        // (What holds the update back: `update_blocked`.)
        let wait = self.update_blocked().map(UpdateWait::why).filter(|_| matches!(press, Press::Update | Press::Install));
        let button = press.button(label);
        let wide = button.width_in(ui).max(wide);
        let button = ui.add_enabled(wait.is_none(), button.min_width(wide));
        let button = match wait {
            Some(why) => button.disabled_tip(why),
            None => button.hover_tip(match press {
                Press::Update => t("Downloads it, checks it and installs it: the launcher closes and comes back on the new version"),
                Press::Get => t("Opens its page: this copy was not installed with Setup, so it cannot update itself"),
                Press::Install => t("The new version is downloaded and checked: the launcher closes and comes back on it"),
                Press::News => t("What the new version brings"),
            }),
        };
        if !button.clicked() { return; }
        match press {
            // (A picture of an update, `--show update`, downloads nothing.)
            Press::Update if self.pretend_installed => {}
            Press::Update | Press::Install => self.push(Action::Update),
            Press::Get => self.push(Action::OpenUrl(release.url.clone())),
            Press::News => self.push(Action::ReleaseNotes),
        }
    }

    /// Its buttons in a row ([`Self::update_buttons`]), or how far it is, once it is on its way.
    fn update_does(&mut self, ui: &mut Ui, release: &Release) {
        let buttons = self.update_buttons(release);
        if !buttons.is_empty() {
            ui.horizontal_wrapped(|ui| for (press, label) in &buttons { self.update_button(ui, release, *press, label, 0.0); });
            return;
        }
        let step = self.download.as_ref().map(|d| d.step.clone());
        // (Its rails run across the card, a cross beside them level with the rail, and keep their
        // length whether the cross shows or not.)
        match &step {
            // (Tried again after a failure: the source is asked first.)
            None if self.update_coming() => {
                progress(ui, rail_width(ui), None, t("Checking for updates…"));
            }
            Some(Step::Downloading { got, total, since }) => {
                let secs = since.elapsed().as_secs_f32();
                let mut label = if *total > 0 { format!("{} / {}", megabytes(*got), megabytes(*total)) } else { megabytes(*got) };
                if *total > 0 && *got > 0 && secs > 1.0 {
                    let left = ((*total - (*got).min(*total)) as f32 * secs / *got as f32).round();
                    label.push_str(&format!("  ·  {}", tf("{s} s left", &[("s", &left)])));
                }
                let (_, cancel) = progress_with_cross(ui, None, (*total > 0).then(|| *got as f32 / *total as f32), &label);
                if cancel.hover_tip(t("Cancel")).clicked() {
                    self.push(Action::CancelUpdate);
                }
            }
            Some(Step::Checking) => {
                progress(ui, rail_width(ui), None, t("CHECKING THE DOWNLOAD…"));
            }
            // (Asked for, it starts by itself once nothing holds it back. While something does,
            // it can be put off: the checked download is kept, and INSTALL NOW installs it later.)
            Some(Step::Ready(_)) if self.update_go => {
                let waits_for = self.update_waits_for();
                let label = waits_for.map_or(t("STARTING THE UPDATE…"), UpdateWait::queued);
                if waits_for.is_some() {
                    let later = t("Not now: the download is kept, and INSTALL NOW installs it later");
                    let (_, button) = progress_with_cross(ui, None, Some(1.0), label);
                    ui.ctx().accesskit_node_builder(button.id, |node| node.set_label(later));
                    if button.hover_tip(later).clicked() {
                        self.update_go = false;
                    }
                } else {
                    progress(ui, rail_width(ui), Some(1.0), label);
                }
            }
            // (Those have their buttons.)
            None | Some(Step::Failed(_) | Step::Ready(_)) => {}
        }
    }

    /// Whether the player has saved games this version still continues, among the newest that
    /// YOUR BATTLES lists (those before them were made no later): an update would most likely
    /// leave them behind.
    pub(crate) fn saves_left_behind(&self) -> bool {
        self.battles.save.iter().chain(&self.battles.older_saves).any(|save| save.playable)
    }

    /// Whether this launcher can install `release` itself: Setup installed it, and the release
    /// has a setup. (A picture of an update, `--show update`, is shown as one it could install,
    /// offline as captures are.)
    fn can_install(&self, release: &Release) -> bool {
        release.setup.is_some() && release.sums.is_some() && (!self.offline || release.available_offline() || self.pretend_installed) && (self.pretend_installed || crate::update::installed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::driven::{Driven, in_every_language};
    use crate::update::Asset;

    /// What can be done stands beside the words where it leaves them the room, in a row, or one over the other where they
    /// are long; under them in a narrow card.
    #[test]
    fn the_buttons_leave_the_words_their_room() {
        assert_eq!(aside(1090.0, &[190.0, 130.0], 8.0, false), Some((328.0, false)));
        assert_eq!(aside(1090.0, &[190.0, 130.0], 8.0, true), Some((328.0, false)));
        assert_eq!(aside(742.0, &[190.0, 130.0], 8.0, false), Some((328.0, false)));
        assert_eq!(aside(742.0, &[190.0, 130.0], 8.0, true), Some((190.0, true)), "long words need the width more");
        assert_eq!(aside(742.0, &[190.0], 8.0, true), Some((190.0, false)), "one is never over another");
        assert_eq!(aside(430.0, &[190.0, 130.0], 8.0, false), None);
        assert_eq!(aside(1090.0, &[], 8.0, false), Some((400.0, false)), "a rail");
        assert_eq!(aside(600.0, &[], 8.0, false), None);
    }

    /// Its buttons end level with each other beside the cross at the card's right, and where they stand one over the other
    /// they are as wide as each other; none of it lies over the words. In every language, with a warning to read and without.
    #[test]
    fn a_new_versions_buttons_stand_at_the_cards_right() {
        in_every_language("pages::update::tests::a_new_versions_buttons_stand_at_the_cards_right", || {
            let (mut launcher, _, _) = Driven::new("update_card", &["Commander"], vec2(1120.0, 720.0));
            launcher.with_a_game();
            launcher.app.pretend_installed = true;
            (launcher.app.first_run, launcher.app.news) = (None, None);
            let asset = |name: &str| Some(Asset { name: name.into(), url: "https://example.invalid/setup".into(), size: 48_000_000 });
            launcher.app.update = UpdateState::Available(Release { version: "v9.9.9".into(), url: "https://example.invalid".into(), title: "TA Reborn 9.9.9".into(), notes: "Far more of everything.".into(), setup: asset("setup.exe"), sums: asset("sums.txt"), ..Default::default() });
            let mut stood = [false; 2];
            for warns in [false, true] {
                if warns { launcher.app.update_error = Some("the setup could not be started".into()); }
                assert_eq!(launcher.app.update_warns(), warns);
                for pixels in [vec2(940.0, 600.0), vec2(1120.0, 720.0), vec2(1280.0, 800.0), vec2(1600.0, 900.0), vec2(2560.0, 1440.0)] {
                    launcher.pixels = pixels;
                    launcher.app.focus_update = true;
                    for _ in 0..3 { launcher.settle(); }
                    let rect = |name: &str| launcher.named(name).unwrap_or_else(|| panic!("no {name} at {pixels:?}")).rect;
                    let size = tf("UPDATE NOW · {size}", &[("size", &megabytes(48_000_000))]);
                    let (update, news, later) = (rect(&size), rect(t("WHAT'S NEW")), rect(t("Close")));
                    assert!((news.right() + space::S - later.left()).abs() <= 1.5, "{news:?} beside {later:?} at {pixels:?}, warning {warns}");
                    if update.bottom() <= news.top() + 0.5 {
                        assert!((update.left() - news.left()).abs() <= 1.0 && (update.right() - news.right()).abs() <= 1.0, "{update:?} over {news:?} at {pixels:?}");
                        stood[1] = true;
                    } else {
                        assert!((update.center().y - news.center().y).abs() <= 0.5 && update.right() < news.left(), "{update:?} beside {news:?} at {pixels:?}");
                        stood[0] = true;
                    }
                    let over = launcher.collisions();
                    assert!(over.is_empty(), "at {pixels:?}, warning {warns}: {over:?}");
                }
            }
            assert_eq!(stood, [true; 2], "both ways of standing were seen");
            launcher.done();
        });
    }
}
