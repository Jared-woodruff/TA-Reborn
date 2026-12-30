//! The battle's result. Its word is struck over the battlefield (VICTORY, DEFEAT, a mission's, a siege's); then a wall
//! comes down before that, and the word goes to its place over the page that hangs in it (`show`): the victor's sign, a
//! great screen with everyone's figures (`table`), the battle's key moments (`moments`) and its graphs, one with what the
//! battle did for the career (`career`), and the ways on (`ways`). With reduced motion all of it is there at once. Where
//! everything stands is `plan`'s.

mod career;
mod moments;
pub(crate) mod plan;
pub(crate) mod show;
mod table;
mod ways;

use egui::emath::TSTransform;
use egui::{Color32, Event, Id, Rect, RichText, Sense, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2};
use ta_config::profiles::Allegiance;
use ta_ui::i18n::{n, t, td, tf};
use ta_ui::mint::armour::Plate;
use ta_ui::screen;
use ta_ui::steel::{Piece, Works};
use ta_ui::widgets::{self as w, ActionButton};
use ta_ui::{faction, panel, sound};

use crate::chronicle::Best;
use crate::game::{Game, Outcome};
use crate::hud::UnitPic;
use crate::stats::{Mark, OnGlass, Series, clock};
use crate::theme::*;
use moments::Moment;
use plan::Plan;
use show::{Great, Show};
use table::{Fate, Row, Said};
use ways::{Way, Ways};

pub(crate) use table::HAIR;

/// The pages of the great screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Players,
    Moments,
    Graphs,
}

/// What the player chose to do next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    /// The main menu (or the editor that waited for this battle).
    Menu,
    /// The same battle again: a skirmish's rematch, a scenario's or a lost mission's retry.
    Again,
    /// The campaign's page: at the mission it goes on with after a victory (`None`), at this one's
    /// briefing after a defeat.
    Campaign { campaign: String, mission: Option<usize> },
    Scenarios,
    Conquest,
    Highlights,
    /// A defeat in a battle that goes on: watched through everyone's eyes.
    KeepWatching,
    /// Multiplayer: back to the lobby with the same people (the host takes everyone; a player
    /// follows the host).
    Lobby,
}

/// Whether a result's MAIN MENU takes the menu to its title page, as it says. The menu keeps the
/// page a battle came from, so MAIN MENU went back there: to the campaign page after a mission,
/// the galaxy map after a Conquest battle, the scenarios after one, where the result's own ways
/// on already go (CONTINUE CAMPAIGN or BACK TO BRIEFING, CONTINUE CONQUEST, SCENARIOS). So for a
/// battle with a way back to its page (`own_way_back`) played live (not a replay, multiplayer or
/// the editor's test: `live`), it goes to the title menu. A skirmish's names its page instead
/// (`ways::way_home`).
pub fn main_menu_to_title(own_way_back: bool, live: bool) -> bool {
    own_way_back && live
}

/// [`main_menu_to_title`] for a battle.
pub fn main_menu_to_title_after(game: &Game) -> bool {
    let own_way_back = game.setup.mission.is_some() || game.setup.conquest.is_some() || game.scenario.is_some();
    main_menu_to_title(own_way_back, game.playback.is_none() && game.net.is_none() && !game.from_editor)
}

/// The menu page a result's way home leads to, `back_to` the page the battle came from: the title
/// menu for a battle whose MAIN MENU says so (`to_title`, [`main_menu_to_title`]: a mission's,
/// Conquest's, a scenario's, beside their own ways back to their pages), else where the battle
/// came from, as its way home says (see `ways::way_home`).
pub fn home_page(to_title: bool, back_to: crate::menu::Page) -> crate::menu::Page {
    if to_title { crate::menu::Page::Title } else { back_to }
}

/// The result screen's state: since when it is up, the page shown, and what there is to tell, worked out
/// once (the battle is over).
#[derive(Default)]
pub struct Debrief {
    since: Option<f64>,
    /// How far in the last frame was (seconds).
    told: f32,
    /// The battle's tick when it was decided (the battle goes on behind its result).
    tick: u64,
    tab: Tab,
    summary: Option<Summary>,
    great: Great,
    /// The wall hid the battlefield, all of it, in the frame drawn last.
    walled: bool,
}

impl Debrief {
    /// The type of the player's best unit, once the summary is worked out (its picture is the
    /// interface's to draw).
    pub fn best_type(&self) -> Option<usize> {
        self.summary.as_ref()?.best.map(|b| b.type_id)
    }

    /// The battle as it stood when it was decided, once its result has been drawn (the battle goes
    /// on behind it). A result shown elsewhere (the companion screen's) reports this, as the
    /// result screen does.
    pub fn decided(&self) -> Option<Decided<'_>> {
        let s = self.summary.as_ref()?;
        Some(Decided { tick: self.tick, players: &s.players, finals: &s.finals, marks: s.marks() })
    }

    /// Whether the frame just drawn has the wall before the whole battlefield, so that there is none of it to draw.
    /// Asked once a frame: a frame that draws no result (the options over it) leaves it open.
    pub fn take_walled(&mut self) -> bool {
        std::mem::take(&mut self.walled)
    }

    /// Whether every picture of it is made (captures wait for them).
    pub fn ready(&self) -> bool {
        self.great.ready()
    }
}

/// The battle as it stood when it was decided ([`Debrief::decided`]): that tick, and every player
/// (by seat) with their last readings then.
pub struct Decided<'a> {
    pub tick: u64,
    pub players: &'a [ta_sim::Player],
    pub finals: &'a [Option<ta_sim::StatSample>],
    /// What happened when, along a graph's foot.
    pub marks: Vec<Mark>,
}

/// Every player as they were when the battle was decided, their last readings then and what became of them; the
/// player's best unit, the key moments, and the victor's side where it is one with a sign.
struct Summary {
    players: Vec<ta_sim::Player>,
    finals: Vec<Option<ta_sim::StatSample>>,
    fates: Vec<Fate>,
    best: Option<Best>,
    moments: Vec<Moment>,
    /// The largest battle: when it began, and how many units it cost.
    largest: Option<(u64, usize)>,
    /// What decided the battle.
    verdict: Option<String>,
    victor: Option<Allegiance>,
}

impl Summary {
    /// The key moments, as a graph has them along its foot.
    fn marks(&self) -> Vec<Mark> {
        self.moments.iter().map(|m| Mark { tick: m.tick, text: m.text.clone(), colour: m.colour, weight: 1 }).collect()
    }

    fn teams(&self) -> Vec<u8> {
        self.players.iter().map(|p| p.team).collect()
    }
}

/// An endless siege's: it always ends in defeat, and how long it was held out is the thing.
fn endless(game: &Game) -> bool {
    game.scenario.as_ref().is_some_and(|s| s.kind == crate::scenario::Kind::Endless)
}

/// The result's word, and whether it is good news.
pub fn word(game: &Game, outcome: Outcome) -> (&'static str, bool) {
    match (outcome, game.setup.mission.is_some()) {
        _ if endless(game) => (n("OVERRUN"), false),
        (Outcome::Victory, false) => (n("VICTORY"), true),
        (Outcome::Defeat, false) => (n("DEFEAT"), false),
        (Outcome::Victory, true) => (n("MISSION ACCOMPLISHED"), true),
        (Outcome::Defeat, true) => (n("MISSION FAILED"), false),
    }
}

/// `TA_RESULT_AT=<seconds>`: the result as it is that far in, held there (captures).
pub(crate) fn held_at() -> Option<f32> {
    static AT: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *AT.get_or_init(|| std::env::var("TA_RESULT_AT").ok().and_then(|v| v.parse().ok()))
}

/// How far in the result is (seconds): a key, a click or a gamepad's button before the page is there goes straight on
/// to that (once its word has been seen: the battle's last clicks are no wish to skip it).
fn time(ctx: &egui::Context, debrief: &mut Debrief) -> f32 {
    const SEEN: f32 = 1.2;
    let now = ctx.input(|i| i.time);
    let since = *debrief.since.get_or_insert(now);
    if let Some(at) = held_at() {
        return at;
    }
    if ta_ui::motion::still(ctx) {
        return show::WHOLE;
    }
    let mut t = (now - since) as f32;
    let pressed = || ctx.input(|i| i.pointer.any_pressed() || i.events.iter().any(|e| matches!(e, Event::Key { pressed: true, repeat: false, .. })));
    if (SEEN..Show::onward()).contains(&t) && pressed() {
        t = Show::onward();
        debrief.since = Some(now - f64::from(t));
    }
    if t < show::WHOLE {
        ctx.request_repaint();
    }
    t
}

/// The result over the battle, `best_pic` the picture of the player's best unit (see
/// [`Debrief::best_type`]), `back` the battle menu's way out (see `ways::way_home`): what the player
/// chose to do next, if anything (watching on is seen to here).
pub fn draw(ctx: &egui::Context, game: &mut Game, best_pic: Option<UnitPic>, back: &'static str) -> Option<Choice> {
    let outcome = game.outcome?;
    if game.debrief.since.is_none() {
        game.debrief.tick = game.sim.tick;
    }
    let t = time(ctx, &mut game.debrief);
    if let Some(heard) = show::sounds(game.debrief.told, t).filter(|_| t < show::WHOLE) {
        sound::play(ctx, heard);
    }
    game.debrief.told = t;
    let summary = game.debrief.summary.take().unwrap_or_else(|| summarise(game, outcome));
    let (title, won) = word(game, outcome);
    let show = Show::at(t, !won);
    let ways = Ways::of(game).list(outcome, back);
    let (mut great, mut tab, mut series) = (std::mem::take(&mut game.debrief.great), game.debrief.tab, game.stats_series);
    let choice = panel::standing_page(ctx, "result", plan::LEAST, |ui, window| {
        let mut page = Page { game, s: &summary, title, won, show, ways: &ways, best_pic, tab: &mut tab, series: &mut series };
        page.draw(ui, window, &mut great)
    });
    (game.debrief.great, game.debrief.tab, game.stats_series) = (great, tab, series);
    game.debrief.summary = Some(summary);
    game.debrief.walled = show.walled();
    if choice == Some(Choice::KeepWatching) {
        // (Our team fighting on: its victory will be ours.)
        let me = game.local_player;
        game.watching_team = game.sim.players.iter().any(|p| p.index != me && game.sim.allied(p.index, me) && !p.defeated);
        game.spectator = true;
        game.view_as = None;
        game.outcome = None;
        game.debrief = Debrief::default();
        return None;
    }
    choice
}

/// All there is to a result's page as it is drawn.
struct Page<'a> {
    game: &'a Game,
    s: &'a Summary,
    title: &'static str,
    won: bool,
    show: Show,
    ways: &'a [Way],
    best_pic: Option<UnitPic>,
    tab: &'a mut Tab,
    series: &'a mut Series,
}

impl Page<'_> {
    fn draw(&mut self, ui: &mut Ui, window: Rect, great: &mut Great) -> Option<Choice> {
        let (plan, rows) = self.laid_out(window);
        let plate = if self.won { Plate::Whole } else { Plate::Burnt };
        great.keep(ui.ctx(), t(self.title), plate, [plan.word.size(), plan.first.size()]);
        show::darken(ui.painter(), window, &self.show);
        let mut choice = None;
        if let Some(moved) = show::up(window, &self.show) {
            ui.with_visual_transform(TSTransform::from_translation(moved), |ui| {
                show::wall(ui, window, &plan, self.s.victor);
                steelwork(ui, window, &plan);
                self.told(ui, &plan, &rows);
                self.career(ui, &plan);
                choice = self.ways_on(ui, &plan);
                if self.show.lit() {
                    self.line(ui, &plan);
                }
            });
        }
        great.draw(ui, &plan, &self.show);
        let place = if self.show.walled() { plan.word } else { plan.first };
        ui.interact(place, Id::new("result_word"), Sense::hover()).widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, t(self.title)));
        choice
    }

    /// Where everything stands in `window`, and the rows of the figures: with each team's together under its players'
    /// where the rows stay high enough for that.
    fn laid_out(&self, window: Rect) -> (Plan, Vec<Row>) {
        let (teams, me, others) = (self.s.teams(), self.game.local_player as usize, self.ways.len() - 1);
        if table::shared(&teams) {
            let rows = table::rows(&teams, &self.s.fates, me, true);
            let plan = Plan::of(window, rows.len(), others);
            if plan.row >= screen::by(plan.weight, 29.0, 38.0) {
                return (plan, rows);
            }
        }
        let rows = table::rows(&teams, &self.s.fates, me, false);
        (Plan::of(window, rows.len(), others), rows)
    }

    /// The great screen: the page chosen of it, and the choice along its foot.
    fn told(&mut self, ui: &mut Ui, plan: &Plan, rows: &[Row]) {
        plan.told.glass(ui);
        if self.show.lit() {
            let shown = self.show.part(0.15, 0.4);
            ui.scope_builder(UiBuilder::new().id_salt("result's page").max_rect(plan.page), |ui| {
                ui.multiply_opacity(shown);
                match self.tab {
                    Tab::Players => {
                        table::draw(ui, self.game, plan, self.s, rows, self.show.part(0.3, 1.2));
                        self.under_the_rows(ui, plan);
                    }
                    Tab::Moments => moments::draw(ui, self.game, plan, self.s, self.best_pic),
                    Tab::Graphs => self.graphs(ui, plan),
                }
                let (inset, high) = (plan.told.inset(), 28.0);
                let strip = Rect::from_center_size(plan.strip.center(), vec2(plan.strip.width() - 2.0 * inset, high));
                screen::placed(ui, Id::new("result_pages"), strip, |ui| {
                    w::segmented(ui, self.tab, &[(Tab::Players, n("PLAYERS")), (Tab::Moments, n("KEY MOMENTS")), (Tab::Graphs, n("GRAPHS"))]);
                });
            });
        }
        let [under_headings, under_rows, over_strip] = plan.dividers;
        let dividers: &[f32] = if *self.tab == Tab::Players { &[under_headings, under_rows, over_strip] } else { &[over_strip] };
        let path = plan.told.path;
        plan.told.steel(ui, |works| {
            if *self.tab == Tab::Moments {
                works.divider(plan.between(), path.min.y, over_strip);
            }
            for y in dividers {
                works.divider_across(*y, path.min.x, path.max.x);
            }
        });
    }

    /// What there is to say of the battle, under everyone's figures; and with room to spare there, how it went, as the
    /// graph chosen last shows it.
    fn under_the_rows(&self, ui: &mut Ui, plan: &Plan) {
        /// A graph is no lower than this, with what it shows over it: its scale would be on top of itself.
        const GRAPH: f32 = 112.0;
        let said = said(self.game, self.s);
        let marks = self.s.marks();
        let graph = OnGlass { players: &self.s.players, finals: &self.s.finals, series: *self.series, marks: &marks, key: false };
        let bay = plan.words.shrink2(vec2(screen::by(plan.weight, 9.0, 20.0), 0.0));
        let clear = screen::by(plan.weight, 6.0, 11.0);
        // (Two of them at the most over a graph; the others are among the key moments.)
        let few = Said::of(ui, bay.size() - vec2(0.0, 6.0), plan.weight, &said, 2);
        let left = bay.with_min_y(bay.min.y + few.high + if few.high > 0.0 { 2.0 * clear } else { clear });
        if left.height() < GRAPH || !graph.any(self.game) {
            let all = Said::of(ui, bay.size() - vec2(0.0, 6.0), plan.weight, &said, said.len());
            let top = bay.center().y - all.high / 2.0;
            all.draw(ui, pos2(bay.min.x, top));
            return;
        }
        few.draw(ui, pos2(bay.min.x, bay.min.y + clear));
        // (Its margins at the sides are the bay's own; what it is of stands at its head, across from the top of its scale.)
        graph.draw(ui, self.game, left.expand2(vec2(12.0, 0.0)));
        let caption = w::fitted_letters(ui, |size| RichText::new(t(self.series.name())).font(strong(size)), screen::by(plan.weight, 10.5, 12.5), 1.2, left.width() * 0.6, 0.7);
        let at = screen::level_with(&caption, left.max.x - caption.size().x, left.min.y + 9.0);
        screen::lettered(ui, at, caption, STEEL);
    }

    /// The graphs: which, and the graph itself with the key moments along its foot.
    fn graphs(&mut self, ui: &mut Ui, plan: &Plan) {
        let room = plan.page.shrink2(vec2(plan.told.inset(), screen::by(plan.weight, 7.0, 14.0)));
        let picker = room.with_max_y(room.min.y + 28.0);
        screen::placed(ui, Id::new("result_series"), picker, |ui| crate::stats::series_picker(ui, self.series));
        let rest = room.with_min_y(picker.max.y + screen::by(plan.weight, 6.0, 12.0));
        OnGlass { players: &self.s.players, finals: &self.s.finals, series: *self.series, marks: &self.s.marks(), key: true }.draw(ui, self.game, rest);
    }

    /// The screen beside it: what the battle did for the career; the player's best unit where it is none of their
    /// career's.
    fn career(&mut self, ui: &mut Ui, plan: &Plan) {
        plan.career.glass(ui);
        let record = self.game.career_record.as_ref();
        if self.show.lit() {
            ui.scope_builder(UiBuilder::new().id_salt("result's career").max_rect(plan.career.view()), |ui| {
                ui.multiply_opacity(self.show.part(0.3, 0.4));
                match record {
                    Some(record) => {
                        career::draw_rank(ui, plan, record, self.show.part(0.7, 1.7));
                        // (One that earned nothing, cheats being used: what there is to tell of it all the same.)
                        if record.achievements.is_empty() && record.sources().is_empty() {
                            let bay = plan.earned.shrink2(vec2(plan.career.inset(), screen::by(plan.weight, 5.0, 9.0)));
                            moments::best_unit(ui, self.game, bay, plan.weight, self.s.best, self.best_pic);
                        } else {
                            career::draw_earned(ui, plan, record, self.show.part(1.3, 1.4));
                        }
                    }
                    None => {
                        let inset = plan.career.inset();
                        moments::best_unit(ui, self.game, plan.career.view().shrink2(vec2(inset, inset * 0.8)), plan.weight, self.s.best, self.best_pic);
                    }
                }
            });
        }
        let path = plan.career.path;
        plan.career.steel(ui, |works| {
            if record.is_some() {
                works.divider_across((plan.rank.max.y + plan.earned.min.y) / 2.0, path.min.x, path.max.x);
            }
        });
    }

    /// Where the battle was, how long it took and against whom, under the word.
    fn line(&self, ui: &mut Ui, plan: &Plan) {
        let words = place(self.game, self.game.debrief.tick);
        let size = screen::by(plan.weight, 13.5, 17.0);
        let galley = w::fitted_letters(ui, |size| RichText::new(&words).font(body(size)), size, size * 0.1, plan.line.width(), 0.75);
        let at = screen::standing_on(&galley, plan.line.min.x, plan.line.max.y - screen::by(plan.weight, 5.0, 9.0));
        ui.interact(Rect::from_min_size(at, galley.size()), Id::new("result_line"), Sense::hover()).widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &words));
        let mut painter = ui.painter().clone();
        painter.multiply_opacity(self.show.part(0.2, 0.5));
        painter.galley_with_override_text_color(at + vec2(1.0, 1.0), galley.clone(), Color32::from_black_alpha(210));
        painter.galley_with_override_text_color(at, galley, TEXT);
    }

    /// The ways on: the main one great, the others in pairs under it. They come down with the wall, dark, and are lit with
    /// the screens.
    fn ways_on(&mut self, ui: &mut Ui, plan: &Plan) -> Option<Choice> {
        let (main, others) = self.ways.split_first()?;
        let lit = self.show.lit();
        let mut choice = None;
        ui.scope_builder(UiBuilder::new().id_salt("result's ways").max_rect(plan.great), |ui| {
            let mut response = screen::placed(ui, Id::new("result_way_on"), plan.great, |ui| panel::hero_button(ui, main.label, plan.great.size(), lit && main.closed.is_none()));
            ta_ui::seasonal::way_on(ui.painter(), plan.great);
            if let Some(why) = main.closed {
                response = response.on_hover_text(t(why));
            }
            // (Not in multiplayer, where Enter is the chat's; and not at once: the battle's keys may still be going down.)
            let ahead = lit && main.closed.is_none() && self.game.net.is_none() && self.show.t >= Show::onward() + 1.5 && panel::enter_goes_ahead(ui.ctx(), ui.layer_id());
            if response.clicked() || ahead {
                choice = Some(main.choice.clone());
            }
            for (k, pair) in others.chunks(2).enumerate() {
                let row = plan.ways[2 * k..2 * k + pair.len()].iter().fold(Rect::NOTHING, |row, way| row.union(*way));
                let buttons: Vec<ActionButton> = pair.iter().map(|way| ActionButton::secondary(way.label)).collect();
                let needs: Vec<f32> = buttons.iter().map(|button| button.width_in(ui)).collect();
                let widths = screen::shared(row.width() - screen::between(plan.weight) * (pair.len() - 1) as f32, &needs);
                let places = screen::joined(ui, plan.weight, row, &widths[1..]);
                for ((way, button), place) in pair.iter().zip(buttons).zip(places) {
                    let button = button.size(place.width(), place.height());
                    let mut response = screen::placed(ui, Id::new(("result_way", way.label)), place, |ui| ui.add_enabled(lit && way.closed.is_none(), button));
                    if let Some(why) = way.closed {
                        response = response.on_disabled_hover_text(t(why));
                    }
                    if response.clicked() {
                        choice = Some(way.choice.clone());
                    }
                }
            }
        });
        choice
    }
}

/// The steel the page hangs in: the conduits from the great screen to the one beside it, to the way on, off the window at
/// its left and down to the one the wall stands on, and those that go on from the others to the window's right edge.
pub(crate) fn steelwork(ui: &Ui, window: Rect, plan: &Plan) {
    let beyond = window.expand(panel::PAGE_BEYOND);
    let mut works = Works::new(ui.ctx(), plan.weight);
    works.of(beyond);
    let sleeve = 8.0 * works.weight();
    let (told, career) = (plan.told.path, plan.career.path);
    let level = |share: f32, of: Rect| (of.min.y + of.height() * share).round();
    // To the career's screen, and on from that; to the way on, and on from that.
    let (upper, lower) = (level(0.5, career), plan.great.center().y.round());
    screen::link(&mut works, &[upper], (told.max.x, career.min.x), Some((career.max.x, beyond.max.x)));
    works.conduit(pos2(told.max.x, lower), pos2(plan.great.min.x + 4.0, lower));
    works.put(Piece::SleeveH, pos2(told.max.x + sleeve, lower));
    works.put(Piece::SleeveH, pos2(plan.great.min.x - sleeve * 0.6, lower));
    works.conduit(pos2(plan.great.max.x - 4.0, lower), pos2(beyond.max.x, lower));
    works.put(Piece::SleeveH, pos2(plan.great.max.x + sleeve * 0.6, lower));
    // Off to the left, and down at two places.
    let out = level(0.5, told);
    works.conduit(pos2(beyond.min.x, out), pos2(told.min.x, out));
    works.put(Piece::SleeveH, pos2(told.min.x - sleeve, out));
    for x in [told.min.x + told.width() * 0.09, told.max.x - told.width() * 0.09].map(f32::round) {
        works.conduit(pos2(x, told.max.y), pos2(x, window.max.y + show::FOOT));
        works.put(Piece::SleeveV, pos2(x, told.max.y + sleeve));
    }
    ui.painter().add(works.done());
}

/// Where the battle was and how long it took (`tick`, when it was decided): a scenario's or a conquest's in its own
/// words, a skirmish's with who it was against.
pub fn place(game: &Game, tick: u64) -> String {
    let time = clock(tick);
    let told = |line: &str, title: &str| tf(line, &[("title", &title), ("clock", &time)]);
    let won = game.outcome == Some(Outcome::Victory);
    if let Some(s) = &game.scenario {
        let title = crate::scenario::words(&s.id, &s.title);
        return if endless(game) { told(t("{title}, held out for {clock}"), title) } else { told(t("{title}, {clock}"), title) };
    }
    if let Some(cs) = &game.setup.conquest {
        return match (cs.defence, won) {
            (true, true) => told(t("{title} held, {clock}"), &game.map_title),
            (true, false) => told(t("{title} lost, {clock}"), &game.map_title),
            (false, true) => told(t("{title} taken, {clock}"), &game.map_title),
            (false, false) => told(t("{title} holds, {clock}"), &game.map_title),
        };
    }
    if let Some(m) = game.mission.as_ref().filter(|m| !m.name.is_empty()) {
        return told(t("{title}, {clock}"), &crate::campaign::mission_title(&m.name));
    }
    let me = game.local_player;
    let enemies: Vec<&ta_sim::Player> = game.sim.players.iter().filter(|p| game.sim.is_enemy(p.index, me)).collect();
    let against = |line: &str| tf(line, &[("title", &game.map_title), ("clock", &time), ("n", &enemies.len())]);
    match enemies.as_slice() {
        _ if game.spectator => told(t("{title}, {clock}"), &game.map_title),
        [] => told(t("{title}, {clock}"), &game.map_title),
        [one] if !one.ai => tf("{title}, {clock}, against {who}", &[("title", &game.map_title), ("clock", &time), ("who", &game.player_label(one.index))]),
        [_] => against(t("{title}, {clock}, against 1 computer player")),
        some if some.iter().all(|p| p.ai) => against(t("{title}, {clock}, against {n} computer players")),
        _ => against(t("{title}, {clock}, against {n} players")),
    }
}

/// What there is to say of the battle, the most important first: what decided it, a conquest's report, its largest
/// battle, the best unit, the computer players' bonus, and that cheats were used (where the career's screen does not say
/// so).
fn said(game: &Game, s: &Summary) -> Vec<(String, Color32)> {
    let mut said: Vec<(String, Color32)> = s.verdict.iter().map(|verdict| (verdict.clone(), TEXT)).collect();
    if game.cheated() && !game.career_record.as_ref().is_some_and(|record| record.voided) {
        said.push((t("CHEATS USED").to_string(), RED));
    }
    if game.setup.conquest.is_some() {
        // (One that was decided before, played on from an older save: no report comes of it.)
        said.push(match game.conquest_standing.after() {
            Some(past) => (t(past).to_string(), WARN),
            None => (t("Continue the conquest for the battle's report.").to_string(), TEXT),
        });
    }
    if let Some((_, units)) = s.largest {
        said.push((tf("The largest battle: {n} units destroyed", &[("n", &units)]), STEEL));
    }
    // (Where the career's screen has nothing to say, the best unit is there.)
    if let Some(best) = s.best.filter(|_| game.career_record.is_some()) {
        let unit = td(&game.sim.types.get(best.type_id).def.display_name);
        said.push((tf("Best unit: {unit}, {kills}", &[("unit", &unit), ("kills", &moments::kills(best.kills))]), STEEL));
    }
    if let Some(who) = game.setup.bonus_words() {
        said.push((tf("Computer bonus: {who}", &[("who", &who)]), STEEL));
    }
    said
}

/// The battle's summary: every player as they are and what became of them, the player's best unit, its key moments and
/// what decided it.
fn summarise(game: &Game, outcome: Outcome) -> Summary {
    let sim = &game.sim;
    let me = game.local_player;
    let players = &sim.players;
    let chronicle = &game.tally.chronicle;
    let best = chronicle.best(me, sim);
    // (A mission, a scenario or a conquest's battle is over when it is decided, whoever is still there.)
    let over = crate::lobby::battle_over(game) || game.setup.mission.is_some() || game.scenario.is_some() || game.setup.conquest.is_some();
    let mine = players.get(me as usize).map_or(0, |p| p.team);
    // (Whoever has lost fights on no longer, whatever of theirs still stands.)
    let beaten = |p: &ta_sim::Player| p.defeated || p.index == me && outcome == Outcome::Defeat;
    let fates: Vec<Fate> = players.iter().map(|p| table::fate(p.team, beaten(p), mine, outcome, over, chronicle.beaten_at(p.index))).collect();
    let teams: Vec<u8> = players.iter().map(|p| p.team).collect();
    let victor = table::rows(&teams, &fates, me as usize, false).into_iter().find_map(|row| match row {
        Row::Player(p) if !matches!(fates[p], Fate::Lost { .. }) => Some(&players[p].side),
        _ => None,
    });
    // The key moments, in the order they happened.
    let colour_of = |player: u8| players.get(player as usize).map_or(STEEL, |p| crate::palette::team_color(p.color));
    let mut moments = Vec::new();
    if let Some(tick) = chronicle.first_blood {
        moments.push(Moment { tick, text: t("First blood").to_string(), colour: CREAM });
    }
    for m in &chronicle.commanders {
        let text = if m.player == me { t("You lost your Commander").to_string() } else { tf("{player} lost their Commander", &[("player", &game.player_label(m.player))]) };
        moments.push(Moment { tick: m.tick, text, colour: colour_of(m.player) });
    }
    for m in chronicle.launches.iter().take(3) {
        let text = if m.player == me { t("You launched a nuclear missile").to_string() } else { tf("{player} launched a nuclear missile", &[("player", &game.player_label(m.player))]) };
        moments.push(Moment { tick: m.tick, text, colour: colour_of(m.player) });
    }
    // (A unit or two lost is no battle to speak of.)
    let mut largest = None;
    if game.tally.has_moments()
        && let Some(fight) = game.tally.moments().into_iter().filter(|m| m.kind == crate::highlights::MomentKind::Battle && m.units >= 3).max_by(|a, b| a.worth.total_cmp(&b.worth))
    {
        moments.push(Moment { tick: fight.start, text: tf("The largest battle: {n} units destroyed", &[("n", &fight.units)]), colour: STEEL });
        largest = Some((fight.start, fight.units as usize));
    }
    moments.sort_by_key(|m| m.tick);
    // (The end, last.)
    let (end, won) = word(game, outcome);
    moments.push(Moment { tick: sim.tick, text: t(end).to_string(), colour: if won { CREAM_BRIGHT } else { RED } });
    Summary {
        players: players.clone(),
        finals: crate::stats::finals(game),
        fates,
        best,
        moments,
        largest,
        verdict: verdict(game, outcome),
        victor: victor.and_then(|side| faction::of_side(side)),
    }
}

/// What decided the battle, in a sentence: a skirmish's fallen Commanders (or forces). None where the line under the
/// word says it (missions, scenarios, Conquest).
fn verdict(game: &Game, outcome: Outcome) -> Option<String> {
    if game.scenario.is_some() || game.setup.conquest.is_some() || game.setup.mission.is_some() {
        return None;
    }
    let sim = &game.sim;
    let me = game.local_player;
    let fallen = |player: u8| game.tally.chronicle.commanders.iter().find(|m| m.player == player);
    match outcome {
        Outcome::Victory if game.team_won => Some(t("Your team won the battle").to_string()),
        Outcome::Victory => {
            let enemies: Vec<u8> = sim.players.iter().filter(|p| sim.is_enemy(p.index, me)).map(|p| p.index).collect();
            let every = !enemies.is_empty() && enemies.iter().all(|&e| fallen(e).is_some());
            Some(match (every, enemies.len()) {
                (true, 1) => t("The enemy Commander has fallen").to_string(),
                (true, _) => t("Every enemy Commander has fallen").to_string(),
                (false, _) => t("The enemy has been defeated").to_string(),
            })
        }
        Outcome::Defeat => Some(match fallen(me) {
            Some(m) => tf("Your Commander fell at {clock}", &[("clock", &clock(m.tick))]),
            None => t("Your forces have been defeated").to_string(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mission's, Conquest's or a scenario's MAIN MENU went back to the campaign page, the
    /// galaxy map or the scenarios (the menu kept the page), where their own buttons go: it goes
    /// to the title menu now. Replays, multiplayer and the editor's tests keep their ways.
    #[test]
    fn main_menu_after_a_mission_is_the_title_menu() {
        assert!(main_menu_to_title(true, true), "a mission, a Conquest battle, a scenario");
        assert!(!main_menu_to_title(true, false), "watched as a replay, or played with others");
        assert!(!main_menu_to_title(false, true), "a skirmish names its page instead");
    }

    /// A scenario's result offered MAIN MENU and went back to the scenarios' page, as SCENARIOS
    /// beside it does: it goes to the title menu now. A skirmish's way home still goes back to
    /// where the battle came from, as it says.
    #[test]
    fn a_scenarios_main_menu_goes_to_the_title_menu() {
        use crate::menu::Page;
        assert_eq!(home_page(true, Page::Scenarios), Page::Title);
        assert_eq!(home_page(true, Page::Records), Page::Title, "a scenario loaded from the saved games");
        assert_eq!(home_page(false, Page::Skirmish), Page::Skirmish);
    }
}
