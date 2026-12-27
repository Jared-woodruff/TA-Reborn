//! A battle's rules and mutators, as the skirmish's page and the lobby set them: what each can be, in words that say what
//! it comes to; the plates they stand on in plain sight, each opening the list of its choices; and the dialog that has
//! them all, the mutators with them.

use std::sync::Arc;

use egui::text::LayoutJob;
use egui::{Align, Color32, Galley, Id, Layout, Rect, Response, RichText, Sense, TextFormat, Ui, WidgetInfo, WidgetType, pos2, vec2};
use ta_data::mutators::{BUILD_SPEEDS, NO_RUSH, RESOURCES, TOUGHNESS};
use ta_sim::GameRules;
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::metal::{self, Slab};
use ta_ui::panel::{self, Exit, Panel};
use ta_ui::screen::{self, WASH};
use ta_ui::steel::{self, Lamp, Works};
use ta_ui::widgets::{self as w, ActionButton, ListLook};

use crate::setup::Assets;
use crate::theme::*;

// ---- The rules, in words --------------------------------------------------------------------------------------------

/// A battle's rules, in the order their plates stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rule {
    Commander,
    Starts,
    Map,
    Sight,
    Stores,
    Movement,
    Units,
}

/// What a rule is set to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Setting {
    /// Whether a player who loses their Commander is beaten.
    Commander(bool),
    /// Whether the starting places are drawn by lot.
    Starts(bool),
    /// Whether the ground is known from the start.
    Map(bool),
    /// Whether what no unit sees is hidden, and whether hills hide what is behind them.
    Sight(bool, bool),
    /// The metal and the energy everyone begins with.
    Stores(u64, u64),
    /// Whether groups go in formation and units give way to each other.
    Movement(bool),
    Units(u32),
}

impl Rule {
    pub(crate) const ALL: [Rule; 7] = [Rule::Commander, Rule::Starts, Rule::Map, Rule::Sight, Rule::Stores, Rule::Movement, Rule::Units];

    /// Its name (through `t`).
    fn name(self) -> &'static str {
        match self {
            Rule::Commander => n("LOSING THE COMMANDER"),
            Rule::Starts => n("STARTING PLACES"),
            Rule::Map => n("THE MAP"),
            Rule::Sight => n("SIGHT"),
            Rule::Stores => n("STARTING STORES"),
            Rule::Movement => n("HOW UNITS MOVE"),
            Rule::Units => n("UNITS A PLAYER"),
        }
    }

    /// What it is set to in `rules`.
    fn now(self, rules: &GameRules) -> Setting {
        match self {
            Rule::Commander => Setting::Commander(rules.commander_ends_game),
            Rule::Starts => Setting::Starts(rules.random_starts),
            Rule::Map => Setting::Map(rules.mapped || !rules.fog_of_war),
            Rule::Sight => Setting::Sight(rules.fog_of_war, rules.fog_of_war && rules.true_sight),
            Rule::Stores => Setting::Stores(rules.start_metal, rules.start_energy),
            Rule::Movement => Setting::Movement(rules.give_way),
            Rule::Units => Setting::Units(rules.unit_limit),
        }
    }

    /// What it can be, in the order its list has them.
    fn settings(self) -> Vec<Setting> {
        match self {
            Rule::Commander => [true, false].map(Setting::Commander).to_vec(),
            Rule::Starts => [false, true].map(Setting::Starts).to_vec(),
            Rule::Map => [true, false].map(Setting::Map).to_vec(),
            Rule::Sight => [(true, false), (true, true), (false, false)].map(|(hidden, hills)| Setting::Sight(hidden, hills)).to_vec(),
            Rule::Stores => [(1000, 1000), (2500, 2500), (5000, 5000), (10_000, 10_000), (1000, 5000)].map(|(metal, energy)| Setting::Stores(metal, energy)).to_vec(),
            Rule::Movement => [true, false].map(Setting::Movement).to_vec(),
            Rule::Units => [250, 500, 1000, 1500, 2500, 5000, 10_000, 20_000].map(Setting::Units).to_vec(),
        }
    }

    /// Why it makes no difference as `rules` are, where it does not (through `t`).
    fn idle(self, rules: &GameRules) -> Option<&'static str> {
        (self == Rule::Map && !rules.fog_of_war).then_some(n("Nothing is hidden, so there is nothing to explore."))
    }

    /// Whether it is as a new battle has it, `usual` (the unit limit always: it is the player's own, out of the settings).
    fn is_standard(self, rules: &GameRules, usual: &GameRules) -> bool {
        self.now(rules) == self.now(&standard(rules, usual))
    }
}

impl Setting {
    fn give(self, rules: &mut GameRules) {
        match self {
            Setting::Commander(ends) => rules.commander_ends_game = ends,
            Setting::Starts(drawn) => rules.random_starts = drawn,
            Setting::Map(known) => rules.mapped = known,
            Setting::Sight(hidden, hills) => (rules.fog_of_war, rules.true_sight) = (hidden, hills),
            Setting::Stores(metal, energy) => (rules.start_metal, rules.start_energy) = (metal, energy),
            Setting::Movement(gives_way) => rules.give_way = gives_way,
            Setting::Units(limit) => rules.unit_limit = limit,
        }
    }

    /// What it is, in a few words.
    fn name(self) -> String {
        let words = match self {
            Setting::Commander(true) => n("Ends the battle"),
            Setting::Commander(false) => n("The battle goes on"),
            Setting::Starts(false) => n("As shown on the map"),
            Setting::Starts(true) => n("Drawn by lot"),
            Setting::Map(true) => n("Known from the start"),
            Setting::Map(false) => n("Explored as you go"),
            Setting::Sight(false, _) => n("Nothing is hidden"),
            Setting::Sight(true, false) => n("A circle round each unit"),
            Setting::Sight(true, true) => n("Hills hide what is behind them"),
            Setting::Movement(true) => n("In formation, giving way"),
            Setting::Movement(false) => n("As in Total Annihilation"),
            Setting::Stores(metal, energy) => return tf("{metal} metal / {energy} energy", &[("metal", &grouped(metal)), ("energy", &grouped(energy))]),
            Setting::Units(limit) => return grouped(u64::from(limit)),
        };
        t(words).to_owned()
    }

    /// What it comes to, in a sentence (through `t`); nothing where its name says it all.
    fn about(self) -> &'static str {
        match self {
            Setting::Commander(true) => n("Whoever loses their Commander is beaten, whatever else they have left."),
            Setting::Commander(false) => n("Everyone fights on until nothing of theirs is left."),
            Setting::Starts(false) => n("Everyone begins where the map shows them. Click a start to begin there."),
            Setting::Starts(true) => n("Nobody knows who begins where until the battle does."),
            Setting::Map(true) => n("The ground is known to everyone. What moves on it is not."),
            Setting::Map(false) => n("Dark until you have seen it."),
            Setting::Sight(false, _) => n("The whole battle is in view, for everyone."),
            Setting::Sight(true, false) => n("Each unit sees as far as its sight reaches, over every hill."),
            Setting::Sight(true, true) => n("High ground sees further, and what stands behind a hill is not seen."),
            Setting::Movement(true) => n("Groups march in formation, and units make way for each other."),
            Setting::Movement(false) => n("Each unit finds its own way, and they queue where it is narrow."),
            Setting::Stores(..) | Setting::Units(_) => "",
        }
    }
}

/// `rules` as a new battle has them, `usual`, and no mutators (the unit limit is left as it is: the player's own, out of the
/// settings).
fn standard(rules: &GameRules, usual: &GameRules) -> GameRules {
    GameRules { unit_limit: rules.unit_limit, ..usual.clone() }
}

/// Whether `rules` are other than a new battle's, `usual`, the mutators with them.
pub(crate) fn changed(rules: &GameRules, usual: &GameRules) -> bool {
    *rules != standard(rules, usual)
}

/// Back to a new battle's rules, `usual`, without mutators.
pub(crate) fn put_back(rules: &mut GameRules, usual: &GameRules) {
    *rules = standard(rules, usual);
}

/// The choices of `rule`, each with what it comes to, one under the other, a new battle's (`usual`'s) marked: the one clicked,
/// if it is another than it is now.
fn choices(ui: &mut Ui, rule: Rule, rules: &GameRules, usual: &GameRules) -> Option<Setting> {
    let (now, usual) = (rule.now(rules), rule.now(usual));
    ui.spacing_mut().item_spacing.y = 2.0;
    let mut chosen = None;
    let mut settings = rule.settings();
    // (One that is none of these, the player's own unit limit say, where it belongs among them.)
    for own in [now, usual] {
        if !settings.contains(&own) {
            let at = settings.iter().position(|other| matches!((other, own), (Setting::Units(other), Setting::Units(own)) if *other > own));
            settings.insert(at.unwrap_or(settings.len()), own);
        }
    }
    for setting in settings {
        let about = setting.about();
        if panel::choice(ui, &setting.name(), if about.is_empty() { "" } else { t(about) }, (setting == usual).then(|| t("STANDARD")), setting == now).clicked() {
            chosen = Some(setting);
        }
    }
    chosen.filter(|chosen| *chosen != now)
}

// ---- The plates -----------------------------------------------------------------------------------------------------

/// The word on a plate's glass.
enum Told {
    /// The first of these there is room for at its full size; the last of them, smaller, where there is for none.
    Words(Vec<String>),
    /// The metal and the energy everyone begins with, each in its own colour.
    Stores(u64, u64),
}

/// The starting stores in a line, the metal in its colour and the energy in its.
fn stores_line(metal: u64, energy: u64, size: f32) -> LayoutJob {
    let words = Setting::Stores(metal, energy).name();
    let format = |color: Color32| TextFormat { font_id: value(size), color, ..Default::default() };
    let mut job = LayoutJob::default();
    match words.split_once('/') {
        Some((first, second)) => {
            job.append(first, 0.0, format(pal().metal_bar));
            job.append("/", 0.0, format(STEEL_DIM));
            job.append(second, 0.0, format(pal().energy_bar));
        }
        None => job.append(&words, 0.0, format(ON_GLASS)),
    }
    job
}

/// A plate on the wall at `rect`: what it is for (`caption`, translated) on its worn upper half, and how that stands on
/// the glass of its lower one. `lit`: a lamp by its caption, for what is not as a new skirmish has it. `off`: it makes no
/// difference now.
fn plate(ui: &Ui, rect: Rect, response: &Response, caption: &str, told: &Told, lit: bool, off: bool) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let (hot, down) = (if off { 0.0 } else { screen::heat(ui, response) }, !off && response.is_pointer_button_down_on());
    // (A low plate's steel is lighter: its words need the room.)
    let mut works = Works::new(ui.ctx(), steel::button_weight(rect.height()).min((rect.height() / 70.0).clamp(0.62, 1.0)));
    let weight = works.weight();
    let glass = works.glass_of(rect);
    let (rib, split) = (steel::rib_half(weight), (glass.min.y + glass.height() * 0.46).round());
    let (upper, lower) = (glass.with_max_y(split), glass.with_min_y(split));
    let light = if down { 0.75 } else { 0.34 * hot };
    works.of(rect).lit_glass(lower, PANEL.lerp_to_gamma(WASH, light), PANEL.lerp_to_gamma(WASH, light * 0.4));
    works.shade_inside(lower, 10.0 * weight, 0.7);
    if off {
        works.tint(Color32::from_gray(140));
    }
    works.plate(upper);
    if hot > 0.0 {
        works.fill(upper.shrink(1.0), Color32::from_rgba_premultiplied(26, 28, 18, 0).gamma_multiply(hot));
    }
    works.rib(pos2(glass.min.x, split), pos2(glass.max.x, split));
    works.button(rect);
    let (upper, lower) = (upper.with_max_y(split - rib), lower.with_min_y(split + rib));
    if lit {
        let tall = (upper.height() * 0.5).clamp(6.0, 14.0);
        works.one_lamp(Rect::from_center_size(pos2(upper.max.x - 7.0 - 5.0 * weight, upper.center().y), vec2(4.0, tall)), 1.0, Lamp::Green);
    }
    ui.painter().add(works.done());

    // Its words: the caption clear of the lamp on both sides, so that it stays in the middle.
    let side = 6.0 + if lit { 5.0 * weight + 8.0 } else { 0.0 };
    let size = (upper.height() * 0.84).clamp(10.5, 20.0);
    let words = w::fitted_letters(ui, |size| RichText::new(caption).font(strong(size)), size, size * 0.06, upper.width() - 2.0 * side, 0.7);
    metal::slab_text(ui.painter(), upper.center(), words, if off { STEEL_DIM } else { Slab::Plate.text(hot) }, false);
    let (size, room) = ((lower.height() * 0.74).clamp(12.0, 17.5), lower.width() - 14.0);
    let told: Arc<Galley> = match told {
        Told::Words(options) => {
            let set = |words: &str, least: f32| w::fitted_galley(ui, |size| RichText::new(words).font(value(size)), size, room, least);
            let whole = |words: &String| w::galley(ui, RichText::new(words).font(value(size))).size().x <= room;
            options.iter().find(|words| whole(words)).or(options.last()).map_or_else(|| set("", 1.0), |words| set(words, 0.72))
        }
        Told::Stores(metal, energy) => {
            let lay = |size: f32| ui.fonts_mut(|fonts| fonts.layout_job(stores_line(*metal, *energy, size)));
            let full = lay(size);
            if full.size().x <= room { full } else { lay(size * (room / full.size().x).max(0.6)) }
        }
    };
    let at = (lower.center() - told.size() / 2.0).round();
    ui.painter().galley_with_override_text_color(at + vec2(1.0, 1.0), told.clone(), Color32::from_black_alpha(200));
    ui.painter().add(egui::epaint::TextShape::new(at, told, ON_GLASS).with_opacity_factor(if off { 0.45 } else { 1.0 }));
    w::focus_ring(ui, response, rect);
}

/// The plate of `rule` at `rect`, lit where it is other than a new battle has it (`usual`): pressed, it opens the list of what
/// the rule can be. Whether it was changed.
pub(crate) fn rule_plate(ui: &mut Ui, rect: Rect, rule: Rule, rules: &mut GameRules, usual: &GameRules) -> bool {
    let (now, idle) = (rule.now(rules), rule.idle(rules));
    let response = ui.interact(rect, Id::new(("rule_plate", rule.name())), if idle.is_none() { Sense::click() } else { Sense::hover() });
    response.widget_info(|| WidgetInfo::labeled(WidgetType::ComboBox, idle.is_none(), format!("{}: {}", t(rule.name()), now.name())));
    let told = match now {
        Setting::Stores(metal, energy) => Told::Stores(metal, energy),
        now => Told::Words(vec![now.name()]),
    };
    plate(ui, rect, &response, t(rule.name()), &told, idle.is_none() && !rule.is_standard(rules, usual), idle.is_some());
    if let Some(why) = idle {
        response.on_hover_text(t(why));
        return false;
    }
    if response.clicked() {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Button);
    }
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let across = rect.width() - 14.0;
    let chosen = egui::Popup::menu(&response).width(across).show(|ui| {
        ui.set_width(across);
        choices(ui, rule, rules, usual)
    });
    let Some(setting) = chosen.and_then(|list| list.inner) else { return false };
    setting.give(rules);
    true
}

/// The mutators' plate at `rect`, which says what is on: pressed, for the dialog in which they are set (`editable`), or
/// only read.
pub(crate) fn mutators_plate(ui: &mut Ui, rect: Rect, mutators: &ta_sim::Mutators, presets: &[ModPreset], editable: bool) -> bool {
    let set = mutators_set(mutators);
    let tags = mutator_tags(mutators);
    let words = if set == 0 {
        vec![t("None in play").to_owned()]
    } else if let Some(name) = preset_name(mutators, presets) {
        vec![name]
    } else {
        vec![tags.join(" · "), format!("{} · {set}", t("Custom"))]
    };
    let hint = if editable { n("Change how this battle differs from Total Annihilation: twice the resources, a ceasefire to begin with, no aircraft and more") } else { n("How this battle differs from Total Annihilation: the host's to change") };
    pressed(ui, rect, "mutators_plate", t("MUTATORS"), words, set > 0, &tags, t(hint))
}

/// One plate for all the rules, where there is no room for one each (the lobby's): "All standard", or what is not (`usual`:
/// as a new battle has them). Pressed, for their dialog.
pub(crate) fn rules_plate(ui: &mut Ui, rect: Rect, rules: &GameRules, usual: &GameRules, editable: bool) -> bool {
    let other: Vec<Rule> = Rule::ALL.into_iter().filter(|rule| !rule.is_standard(rules, usual) && rule.idle(rules).is_none()).collect();
    let words = if other.is_empty() {
        vec![t("All standard").to_owned()]
    } else {
        vec![other.iter().map(|rule| rule.now(rules).name()).collect::<Vec<_>>().join(" · "), tf("Changed: {n}", &[("n", &other.len())])]
    };
    let all: Vec<String> = Rule::ALL.iter().map(|rule| format!("{}: {}", t(rule.name()), rule.now(rules).name())).collect();
    let hint = if editable { n("Change the rules of the battle") } else { n("The rules of the battle: the host's to change") };
    pressed(ui, rect, "rules_plate", t("RULES"), words, !other.is_empty(), &all, t(hint))
}

/// A plate at `rect` that opens a dialog: whether it was pressed. Under the pointer it says all there is to say (`lines`)
/// and what it is for.
#[allow(clippy::too_many_arguments)]
fn pressed(ui: &mut Ui, rect: Rect, id: &str, caption: &str, words: Vec<String>, lit: bool, lines: &[String], hint: &str) -> bool {
    let response = ui.interact(rect, Id::new(id), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("{caption}: {}", words[0])));
    w::reveal_focus(ui, &response);
    plate(ui, rect, &response, caption, &Told::Words(words), lit, false);
    if response.clicked() {
        ta_ui::sound::play(ui.ctx(), ta_ui::sound::UiSound::Panel);
    }
    let hint = lines.iter().map(String::as_str).chain([hint]).collect::<Vec<_>>().join("\n");
    response.on_hover_text(hint).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

// ---- The dialog -----------------------------------------------------------------------------------------------------

/// Every rule in a drop-down list of its own, each choice with what it comes to, a new battle's (`usual`'s) marked. Returns
/// whether anything changed; read-only unless `editable`.
fn rules_editor(ui: &mut Ui, rules: &mut GameRules, usual: &GameRules, editable: bool) -> bool {
    let before = rules.clone();
    // (Every list one width, the widest choice's, so that the column ends at one edge.)
    let width = w::combo_width(ui, Rule::ALL.iter().flat_map(|rule| rule.settings()).map(Setting::name), 260.0);
    ui.add_enabled_ui(editable, |ui| {
        egui::Grid::new("rules").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
            for rule in Rule::ALL {
                ui.label(w::caption(rule.name()));
                let (now, idle) = (rule.now(rules), rule.idle(rules));
                ui.add_enabled_ui(idle.is_none(), |ui| {
                    let list = egui::ComboBox::from_id_salt(("rule", rule.name())).selected_text(now.name()).width(width).height(420.0).show_list(ui, |ui| choices(ui, rule, rules, usual));
                    if let Some(setting) = list.inner.flatten() {
                        setting.give(rules);
                    }
                    if let Some(why) = idle {
                        list.response.on_disabled_hover_text(t(why));
                    } else if !now.about().is_empty() {
                        list.response.on_hover_text(t(now.about()));
                    }
                });
                ui.end_row();
            }
        });
    });
    *rules != before
}

/// Which of a battle's options show: its rules, or its mutators.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Tab {
    #[default]
    Rules,
    Mutators,
}

fn tab_kept(id: &str) -> Id {
    Id::new(("battle_options", id))
}

/// The dialog of battle `id`'s rules ([`rules_dialog`]) opens on `tab`.
pub(crate) fn turn_to(ctx: &egui::Context, id: &str, tab: Tab) {
    ctx.data_mut(|d| d.insert_temp(tab_kept(id), tab));
}

/// A battle's rules and mutators, a tab each (`id` keeps which shows, and the room the taller
/// takes, so that what follows stays where it is), the mods' mutator presets `presets` after TA
/// Reborn's own. Returns whether anything changed; read-only unless `editable` (the tabs still
/// turn).
fn battle_options(ui: &mut egui::Ui, id: &str, rules: &mut ta_sim::GameRules, usual: &GameRules, editable: bool, presets: &[ModPreset]) -> bool {
    let key = tab_kept(id);
    let mut tab = ui.data(|d| d.get_temp::<Tab>(key)).unwrap_or_default();
    let set = mutators_set(&rules.mutators);
    let mutators = if set == 0 { t("MUTATORS").to_owned() } else { tf("MUTATORS · {n}", &[("n", &set)]) };
    if w::segmented_raw_fill(ui, &mut tab, &[(Tab::Rules, t("RULES")), (Tab::Mutators, &mutators)]).changed() {
        ui.data_mut(|d| d.insert_temp(key, tab));
    }
    ui.add_space(10.0);
    let room = ui.data(|d| d.get_temp::<f32>(key.with("room"))).unwrap_or(0.0);
    let top = ui.cursor().top();
    let changed = match tab {
        Tab::Rules => rules_editor(ui, rules, usual, editable),
        Tab::Mutators => mutators_editor(ui, &mut rules.mutators, editable, presets),
    };
    let used = ui.cursor().top() - top;
    if used > room + 0.5 {
        ui.data_mut(|d| d.insert_temp(key.with("room"), used));
    } else if room > used {
        ui.add_space(room - used);
    }
    changed
}

/// The dialog of battle `id`'s rules (the skirmish's, the lobby's; `subtitle` its own words): the
/// rules and the mutators, a tab each, to change (`editable`; DEFAULTS puts them back to `usual`) or only to read.
/// Whether they were changed, and whether it is to close.
pub(crate) fn rules_dialog(ctx: &egui::Context, id: &str, subtitle: &str, rules: &mut ta_sim::GameRules, usual: &GameRules, editable: bool, assets: &Assets) -> (bool, bool) {
    let presets = assets.mods.presets(&assets.vfs);
    let dialog = Panel::new("BATTLE RULES").subtitle(subtitle).width(520.0).exit(Exit::Close);
    let response = panel::modal(ctx, (id, "rules"), dialog, true, |ui| {
        let mut changed = battle_options(ui, id, rules, usual, editable, presets);
        ui.add_space(16.0);
        let done = ui
            .horizontal(|ui| {
                if editable {
                    if ui.add_enabled(self::changed(rules, usual), ActionButton::secondary("DEFAULTS")).on_hover_text(t("The rules new battles begin with, and no mutators")).clicked() {
                        put_back(rules, usual);
                        changed = true;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.add(ActionButton::primary("DONE")).clicked()).inner
            })
            .inner;
        (changed, done)
    });
    let (changed, done) = response.inner;
    (changed, done || response.exit)
}

// ---- The mutators ---------------------------------------------------------------------------------------------------

/// Quarters of TA's as a multiple: "Half", "As in TA", "×1.5", "×2".
fn quarters(q: u8) -> String {
    match q {
        2 => t("Half").to_owned(),
        4 => t("As in TA").to_owned(),
        q if q.is_multiple_of(4) => format!("×{}", q / 4),
        q => format!("×{}", f32::from(q) / 4.0),
    }
}

/// The mutators' presets: a name, what it makes of a battle, and the mutators.
pub(super) fn mutator_presets() -> [(&'static str, &'static str, ta_sim::Mutators); 8] {
    let ta = ta_sim::Mutators::default();
    [
        (n("As in TA"), n("No mutators: Total Annihilation's own rules."), ta),
        (n("Blitz"), n("Double the resources and double the build speed: a fast and furious battle."), ta_sim::Mutators { resources: 8, build_speed: 2, ..ta }),
        (n("Peacetime"), n("Ten minutes of ceasefire to build up before the war."), ta_sim::Mutators { no_rush_minutes: 10, ..ta }),
        (n("Arms race"), n("Five minutes of ceasefire, then triple the resources and build speed: a race to the biggest guns."), ta_sim::Mutators { resources: 12, build_speed: 3, no_rush_minutes: 5, ..ta }),
        (n("Ground war"), n("No aircraft and no ships: the war is fought on land."), ta_sim::Mutators { no_air: true, no_naval: true, ..ta }),
        (n("No superweapons"), n("No missile silos, long-range cannons or experimentals."), ta_sim::Mutators { no_nukes: true, no_artillery: true, no_experimentals: true, ..ta }),
        (n("Ironclad"), n("Units twice as tough: long, grinding battles."), ta_sim::Mutators { toughness: 8, ..ta }),
        (n("Glass cannons"), n("Units half as tough: every shot counts."), ta_sim::Mutators { toughness: 2, ..ta }),
    ]
}

/// A mod's mutator preset (`mutators/*.toml`, read as `ta_data::mutators` reads it), listed after
/// TA Reborn's own under the mod's name: the mod, the preset's name and words as the mod gives
/// them, and its mutators as the game reads them (`ta_sim::Mutators::parse`).
#[derive(Clone, Debug, PartialEq)]
pub struct ModPreset {
    pub mod_id: String,
    pub mod_name: String,
    pub name: String,
    pub description: String,
    pub mutators: ta_sim::Mutators,
}

impl ModPreset {
    /// Its words (its name, what it makes of a battle) as the player reads them: in the player's
    /// language where the mods in play translate them (`ta_ui::i18n::td`), else as the mod gives
    /// them.
    pub fn words<'a>(&self, text: &'a str) -> &'a str {
        ta_ui::i18n::td(text)
    }
}

/// The presets the mods in play bring (`mutators/*.toml`): each mod's, in their load order, its
/// own files by name (a file of the same name in a later mod takes nothing from it). A file that
/// does not read is logged and left out: the launcher's check of the mod names it, and why.
pub fn read_mod_presets(vfs: &ta_vfs::Vfs, mods: &[ta_vfs::mods::ModInfo]) -> Vec<ModPreset> {
    let mut out = Vec::new();
    for m in mods {
        let id = &m.manifest.id;
        for path in vfs.layer_list(id, "mutators", Some("toml")) {
            let read = vfs.read_layer(id, &path).map_err(|e| e.to_string()).and_then(|bytes| ta_data::mutators::Preset::parse(&String::from_utf8_lossy(&bytes)).map_err(|e| e.to_string()));
            match read {
                Ok(preset) => out.push(ModPreset { mod_id: id.clone(), mod_name: m.manifest.name.clone(), mutators: ta_sim::Mutators::parse(&preset.spec()), name: preset.name, description: preset.description }),
                Err(e) => log::warn!("mutator preset {id}: {path}: {e}"),
            }
        }
    }
    out
}

/// The name of the preset that sets just these mutators, where there is one: TA Reborn's own, else a mod's.
fn preset_name(m: &ta_sim::Mutators, mods: &[ModPreset]) -> Option<String> {
    let own = mutator_presets().iter().find(|(_, _, preset)| preset == m).map(|(name, ..)| t(name).to_owned());
    own.or_else(|| mods.iter().find(|p| p.mutators == *m).map(|p| p.words(&p.name).to_owned()))
}

/// The kinds of unit a battle can leave out: the switch's name, what it stands for, and
/// whether they are out.
fn unit_kinds(m: &mut ta_sim::Mutators) -> [(&'static str, &'static str, &mut bool); 5] {
    [
        (n("AIRCRAFT"), n("Aircraft, and the plants that build them"), &mut m.no_air),
        (n("SHIPS"), n("Ships and submarines, and the shipyards that build them"), &mut m.no_naval),
        (n("MISSILES"), n("Nuclear and EMP missile silos, and the defences against them"), &mut m.no_nukes),
        (n("LONG-RANGE GUNS"), n("Long-range plasma cannons: the Big Bertha, the Intimidator, the Vulcan and the Buzzsaw"), &mut m.no_artillery),
        (n("EXPERIMENTALS"), n("The experimental units: the Krogoth, and its gantry"), &mut m.no_experimentals),
    ]
}

/// How many of the mutators are set (counted on their tab).
fn mutators_set(m: &ta_sim::Mutators) -> usize {
    let ta = ta_sim::Mutators::default();
    [m.resources != ta.resources, m.build_speed != ta.build_speed, m.toughness != ta.toughness, m.no_rush_minutes > 0, m.no_air, m.no_naval, m.no_nukes, m.no_artillery, m.no_experimentals]
        .into_iter()
        .filter(|&on| on)
        .count()
}

/// The mutators set, as tags ("RESOURCES ×2", "NO AIRCRAFT").
pub fn mutator_tags(m: &ta_sim::Mutators) -> Vec<String> {
    let ta = ta_sim::Mutators::default();
    let upper = |s: String| ta_ui::i18n::upper(&s);
    let mut tags = Vec::new();
    if m.resources != ta.resources {
        tags.push(tf("RESOURCES {x}", &[("x", &upper(quarters(m.resources)))]));
    }
    if m.build_speed != ta.build_speed {
        tags.push(tf("BUILD SPEED ×{n}", &[("n", &m.build_speed)]));
    }
    if m.toughness != ta.toughness {
        tags.push(tf("TOUGHNESS {x}", &[("x", &upper(quarters(m.toughness)))]));
    }
    if m.no_rush_minutes > 0 {
        tags.push(tf("CEASEFIRE {n} MIN", &[("n", &m.no_rush_minutes)]));
    }
    let mut m = *m;
    for (name, _, out) in unit_kinds(&mut m) {
        if *out {
            tags.push(tf("NO {kind}", &[("kind", &t(name))]));
        }
    }
    tags
}

/// A skirmish's mutators (`ta_sim::Mutators`): a preset (TA Reborn's own, then the mods'
/// `mods`, each under its mod's name), the resources, the build speed, how tough units are, a
/// ceasefire to start with, and the kinds of unit in the battle. Returns whether anything
/// changed; read-only unless `editable`.
fn mutators_editor(ui: &mut egui::Ui, m: &mut ta_sim::Mutators, editable: bool, mods: &[ModPreset]) -> bool {
    let before = *m;
    let presets = mutator_presets();
    let minutes = |n: u8| if n == 0 { t("Off").to_owned() } else { tf("{n} minutes", &[("n", &n)]) };
    let times = |n: u8| if n == 1 { t("As in TA").to_owned() } else { format!("×{n}") };
    let choices: Vec<String> = presets.iter().map(|p| t(p.0).to_owned()).chain(mods.iter().map(|p| p.words(&p.name).to_owned())).chain([t("Custom").to_owned()]).chain(RESOURCES.map(quarters)).chain(NO_RUSH.map(minutes)).collect();
    let width = w::combo_width(ui, choices, 200.0);
    ui.add_enabled_ui(editable, |ui| {
        egui::Grid::new("mutators").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
            ui.label(w::caption("PRESET"));
            let chosen = preset_name(m, mods).unwrap_or_else(|| t("Custom").to_owned());
            // (The list as tall as the room above or below it allows: it opens where it fits.)
            let (screen, at) = (ui.ctx().content_rect(), ui.cursor().top());
            let room = (screen.bottom() - at - 60.0).max(at - screen.top() - 30.0);
            let height = room.max(ui.spacing().combo_height);
            egui::ComboBox::from_id_salt("mutators_preset").selected_text(chosen).width(width).height(height).show_list(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let now = *m;
                for (name, about, preset) in &presets {
                    if panel::choice(ui, t(name), t(about), None, now == *preset).clicked() {
                        *m = *preset;
                    }
                }
                // The mods', under each mod's name.
                for (i, preset) in mods.iter().enumerate() {
                    if i == 0 || mods[i - 1].mod_id != preset.mod_id {
                        ui.add_space(4.0);
                        ui.label(RichText::new(ta_ui::i18n::upper(ta_ui::i18n::td(&preset.mod_name))).font(strong(10.5)).color(crate::map_list::color(ta_data::map::Origin::Mod)));
                    }
                    if panel::choice(ui, preset.words(&preset.name), preset.words(&preset.description), None, now == preset.mutators).clicked() {
                        *m = preset.mutators;
                    }
                }
            });
            ui.end_row();
            ui.label(w::caption("RESOURCES"));
            egui::ComboBox::from_id_salt("mutators_resources")
                .selected_text(quarters(m.resources))
                .width(width)
                .show_list(ui, |ui| {
                    for q in RESOURCES {
                        ui.selectable_value(&mut m.resources, q, quarters(q));
                    }
                })
                .response
                .on_hover_text(t("The metal and energy every extractor, generator and maker brings in, against TA's"));
            ui.end_row();
            ui.label(w::caption("BUILD SPEED"));
            egui::ComboBox::from_id_salt("mutators_build").selected_text(times(m.build_speed)).width(width).show_list(ui, |ui| {
                for n in BUILD_SPEEDS {
                    ui.selectable_value(&mut m.build_speed, n, times(n));
                }
            });
            ui.end_row();
            ui.label(w::caption("UNIT TOUGHNESS"));
            egui::ComboBox::from_id_salt("mutators_tough")
                .selected_text(quarters(m.toughness))
                .width(width)
                .show_list(ui, |ui| {
                    for q in TOUGHNESS {
                        ui.selectable_value(&mut m.toughness, q, quarters(q));
                    }
                })
                .response
                .on_hover_text(t("How much punishment every unit takes: twice as tough, battles last twice as long"));
            ui.end_row();
            ui.label(w::caption("NO RUSH"));
            egui::ComboBox::from_id_salt("mutators_rush")
                .selected_text(minutes(m.no_rush_minutes))
                .width(width)
                .show_list(ui, |ui| {
                    for n in NO_RUSH {
                        ui.selectable_value(&mut m.no_rush_minutes, n, minutes(n));
                    }
                })
                .response
                .on_hover_text(t("A ceasefire to start with: until it ends, weapons do enemies no harm and nobody builds near an enemy base"));
            ui.end_row();
        });
        ui.add_space(10.0);
        ui.label(w::caption("UNITS IN THE BATTLE"));
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (name, about, out) in unit_kinds(m) {
                if w::chip(ui, name, !*out).on_hover_text(t(about)).clicked() {
                    *out = !*out;
                }
            }
        });
    });
    *m != before
}
