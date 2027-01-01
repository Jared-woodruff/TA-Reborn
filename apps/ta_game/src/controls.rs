//! The in-game controls reference (F1, or Controls in the pause menu). Rebindable keys
//! appear as `{action}` and show whatever they are bound to; `{order_click}`,
//! `{order_drag}`, `{deselect}` and `{look_click}` follow the button that gives orders
//! (`keys::fill`). What has no key is left out.
//!
//! It is one sheet, as a reference card is: the sections side by side in as many columns as the
//! screen is wide enough for, each section whole, the sheet as tall as they are, up to the
//! screen (where all of them together do not fit, they scroll; one at a time, by its tab, fits).

use std::sync::Arc;

use egui::{Rect, RichText, Vec2, pos2, vec2};
use ta_config::keys::Chord;
use ta_ui::i18n::n;
use ta_ui::panel::{self, Exit, Panel};
use ta_ui::widgets as w;

use crate::theme::*;

/// The radial menu's rows (see [`shown_rows`]): a right-click on one of our units, the menu's own
/// key (a middle click), and holding the button in the right-click's place when the menu is kept
/// to a hold.
const RADIAL_CLICK: &str = n("Right-click on your unit");
const RADIAL_KEY: &str = n("{radial_menu} on your unit");
const RADIAL_HOLD: (&str, &str) = (n("Hold the right button on your unit"), n("Its menu: orders, stance, build, self-destruct (flick towards a choice and let go)"));

/// The row of what turns and tilts the view at once: Ctrl with the scroll keys does where no other
/// action has that (see [`shown_rows`]: scrolled with W, A, S and D, Ctrl with them selects units).
const TURNS: &str = n("{turn_view} / Ctrl+scroll keys");

const SECTIONS: &[(&str, &[(&str, &str)])] = &[
    (
        n("SELECTING"),
        &[
            (n("Click / drag"), n("Select a unit / box-select (Shift adds or removes)")),
            (n("Double-click"), n("Every unit of that type on screen")),
            ("{select_type}", n("Every unit of the selected types, map-wide")),
            ("{select_on_screen}", n("Every unit on the screen")),
            ("{select_all} / {select_commander}", n("Select everything / the Commander (and look at it)")),
            ("{select_builders} / {select_factories} / {select_armed} / {select_aircraft}", n("Constructors (not the Commander) / factories / armed units that move / aircraft")),
            ("{select_armed_aircraft} / {select_radar} / {select_mines}", n("Armed aircraft / radar, jammers and sonar / mines")),
            ("{make_groups}", n("Assign a control group")),
            ("{groups}", n("Recall a group (Shift adds; tap twice to look at it)")),
            ("{idle_builder} / {idle_factory}", n("Next idle constructor / idle factory")),
            ("{deselect}", n("Cancel / clear the selection")),
        ],
    ),
    (
        n("ORDERS"),
        &[
            ("{order_click}", n("Move, attack, repair, guard, load, reclaim (by context)")),
            (RADIAL_CLICK, n("Its menu: orders, stance, build, self-destruct (hold the button and flick towards a choice)")),
            (RADIAL_KEY, n("Its menu, however the right button is set to open it")),
            ("Ctrl+{order_click}", n("Force fire: attack whatever is there, yours too, or the ground")),
            ("Ctrl+{order_drag}", n("Formation: spread along the line")),
            (n("Shift+order"), n("Queue it after the current orders")),
            ("{move} / {attack} / {patrol} / {guard}", n("Move, attack, patrol, guard")),
            ("{repair} / {load} / {unload} / {capture} / {reclaim}", n("Repair, load, unload, capture, reclaim")),
            ("{fight} / {resurrect}", n("Fight (attack-move), resurrect")),
            ("{fire_orders} / {move_orders} / {on_off}", n("Fire orders, move orders, on and off")),
            ("{duty}", n("Constructors on duty: they work by themselves (economy, repair, reclaim, defence; any order takes them off duty)")),
            (n("Drag (those four)"), n("Attack, capture, resurrect, reclaim over an area")),
            ("{dgun}", n("D-gun / launch (manual fire)")),
            ("{area_mex}", n("Extractors on every metal spot in the circle you drag (a click: around the cursor)")),
            ("{stop}", n("Stop")),
            ("{cloak}", n("Cloak or decloak")),
            ("{self_destruct}", n("Self-destruct (again to cancel)")),
        ],
    ),
    (
        n("BUILDING"),
        &[
            (n("Build menu"), n("Click to place; drag to lay out a row")),
            ("Shift", n("Keep placing / queue in factories x5")),
            (n("Alt+drag"), n("Fill a rectangle with the building")),
            (n("Click a queued unit or building"), n("Build it next (right-click: remove it)")),
            (n("Ctrl (extractors)"), n("Place exactly (no snapping onto the metal)")),
            (n("Right-click (menu)"), n("Remove from a factory queue")),
            (n("Factory + orders"), n("Move, patrol, fight and guard orders set where its units go (Shift: waypoints)")),
        ],
    ),
    (
        n("CAMERA"),
        &[
            (n("{scroll_up}/{scroll_left}/{scroll_down}/{scroll_right}, screen edges"), n("Scroll (Shift: faster)")),
            (n("Mouse wheel"), n("Zoom towards the cursor")),
            ("{zoom_out} / {zoom_in}", n("Zoom out / in")),
            ("{drag_view}", n("Pan")),
            (n("Minimap: {look_click}"), n("Look there (hold the button and drag to scroll the view)")),
            (n("Minimap: {order_click}"), n("Order the selection there, as on the battlefield")),
            (TURNS, n("Orbit and tilt (modern camera)")),
            ("{turn_left} / {turn_right}", n("Turn the view to the left / right")),
            ("{tilt_up} / {tilt_down}", n("Tilt the camera")),
            ("{reset_view}", n("Reset the view")),
            ("{camera_style}", n("Modern / classic camera")),
            ("{store_views} / {views}", n("Store / recall a camera position")),
            ("{last_alert} / Backspace", n("Look at the last attack")),
            ("{next_unit}", n("Look at the next of your units off the screen (of the selection, if any)")),
            ("{overlay_path} / {overlay_height} / {overlay_metal} / {overlay_sight}", n("Map: movement, heights, metal, sight and radar")),
            ("{follow}", n("Follow the selected unit (scroll to let go)")),
        ],
    ),
    (
        n("GAME"),
        &[
            ("{pause} / Pause", n("Pause (for everyone, in multiplayer)")),
            ("{faster} / {slower}", n("Game speed (likewise)")),
            (n("{chat} (Shift: allies)"), n("Chat to everyone / to your allies; a line starting with + is a command, such as +sharemetal, or a cheat code (+help)")),
            ("{cheats}", n("Cheats (single player)")),
            (n("{players} (hold)"), n("Players: teams, and your side's units and income")),
            ("{share}", n("Share resources and units with an ally")),
            ("{jukebox}", n("Jukebox: TA's music and your own")),
            ("{health_bars}", n("Health bars: our damaged units, every damaged unit, or the selection")),
            ("{range_overlays}", n("Ranges: all, radar, sonar and jammers only, none")),
            (n("Shift over a unit"), n("A constructor: everyone's planned buildings; one that cloaks: how near an enemy may come")),
            (n("Shift (after +showranges)"), n("Every range of the selected units and of the unit under the pointer: weapons, construction, sight, radar, sonar, jamming; round the pointer, the blast of their weapons")),
            ("{quick_save}", n("Quick save (Continue in the main menu loads it)")),
            (n("Alt+click"), n("Ping the map for your team")),
            (n("Alt+drag"), n("Signal your team: attack, defend, on my way, metal or energy needed (computer allies act on it)")),
            ("{help}", n("Information on the selected unit, or the one under the pointer; with none, this reference")),
            ("{clear_messages}", n("Clear the messages and the chat")),
            ("{event_history}", n("Battle event history: review and filter earlier notices")),
            ("{quit}", n("Quit")),
            ("{screenshot}", n("Screenshot (saved in your Pictures folder)")),
            ("{photo_mode}", n("Photo mode: free camera, time of day, focus; {screenshot} takes a photo")),
            ("{perspective}", n("Perspective: see through the eyes of the selected unit, or the one under the pointer, as it goes on with its orders; in your own ground units, hovercraft and ships, {ride_control} takes the controls (Escape leaves)")),
            (n("{game_menu} / Esc (nothing selected)"), n("Menu: save, options, statistics")),
        ],
    ),
];

/// A row's keys, the alternatives: " / " between them, or ", " in a list ("Up/Left/Down/Right,
/// screen edges": the scroll keys, or the screen's edges), each on a cap of its own.
fn keys_of(keys: &str) -> Vec<&str> {
    keys.split(" / ").flat_map(|alternative| alternative.split(", ")).collect()
}

/// How high a key's cap is, and its lettering's room each side.
const CAP: f32 = 22.0;
const CAP_PAD: f32 = 7.0;
/// The gap between two caps, and between a row's lines of them.
const CAP_GAP: f32 = 4.0;
/// Between a row and the next, between its keys and its words, and the words' size.
const ROW_GAP: f32 = 4.0;
const KEYS_GAP: f32 = 10.0;
const WORDS: f32 = 13.5;

/// How wide the keys have it in a column `width` wide.
fn keys_width(width: f32) -> f32 {
    (width * 0.38).clamp(128.0, 180.0)
}

/// One of a row's keys: its cap, down and right from the row's top left, its lettering, and whether
/// another follows (a stroke between them).
struct Cap {
    at: Rect,
    lettering: Arc<egui::Galley>,
    more: bool,
}

/// What a cap says: a mouse action in the player's language, a key's own letter as it is (among the
/// words translated, E is the compass's east and M a metre: RECLAIM's key read O in German, and L,
/// LOAD's own, in Portuguese).
fn cap_words(key: &str) -> &str {
    if key.chars().count() == 1 { key } else { ta_ui::i18n::t(key) }
}

/// A row's keys (" / " between alternatives) as caps in `width`, and how tall they stand. The stroke
/// goes with the key before it, so that a long list wraps after it, as text does, rather than leaving
/// it at the head of a line; a cap too long for its room (a mouse action in words, a translation) is
/// lettered over more lines, as tall as a key and a line more for each.
fn caps(ui: &egui::Ui, keys: &str, width: f32) -> (Vec<Cap>, f32) {
    let lettering = |words: &str| RichText::new(words).font(crate::theme::strong(12.0));
    let stroke = w::galley(ui, lettering("/")).size().x + CAP_GAP;
    let parts = keys_of(keys);
    let (mut x, mut y, mut tall) = (0.0f32, 0.0f32, 0.0f32);
    let mut out = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let part = cap_words(part);
        let more = i + 1 < parts.len();
        let after = if more { stroke } else { 0.0 };
        let line = w::galley(ui, lettering(part));
        let (galley, size) = if line.size().x + 2.0 * CAP_PAD + after <= width {
            let size = vec2(line.size().x + 2.0 * CAP_PAD, CAP);
            (line, size)
        } else {
            let galley = egui::WidgetText::from(lettering(part)).into_galley(ui, Some(egui::TextWrapMode::Wrap), (width - after - 2.0 * CAP_PAD).max(24.0), egui::TextStyle::Body);
            let size = galley.size() + vec2(2.0 * CAP_PAD, CAP - line.size().y);
            (galley, size)
        };
        if x > 0.0 && x + size.x + after > width + 0.5 {
            (x, y, tall) = (0.0, y + tall + CAP_GAP, 0.0);
        }
        out.push(Cap { at: Rect::from_min_size(pos2(x, y), size), lettering: galley, more });
        x += size.x + after + CAP_GAP;
        tall = tall.max(size.y);
    }
    (out, y + tall)
}

/// What a row's keys do, in the room its keys leave in a column `width` wide.
fn words(ui: &egui::Ui, what: &str, width: f32) -> Arc<egui::Galley> {
    let text = RichText::new(what).font(crate::theme::body(WORDS)).color(TEXT);
    egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Wrap), (width - keys_width(width) - KEYS_GAP).max(60.0), egui::TextStyle::Body)
}

/// How far down a row its words start: their first line level with its first keys.
fn words_drop(galley: &egui::Galley) -> f32 {
    ((CAP - galley.rows.first().map_or(0.0, |row| row.rect().height())) / 2.0).max(0.0)
}

/// How tall a row is in a column `width` wide.
fn row_height(ui: &egui::Ui, keys: &str, what: &str, width: f32) -> f32 {
    let galley = words(ui, what, width);
    caps(ui, keys, keys_width(width)).1.max(words_drop(&galley) + galley.size().y)
}

/// A row: the keys in a column of their own, the description (as it is to be read) wrapping beside
/// them, its first line level with the first row of keys. Returns the room it takes.
fn row(ui: &mut egui::Ui, keys: &str, what: &str) -> Rect {
    let width = ui.available_width();
    let galley = words(ui, what, width);
    let (caps, tall) = caps(ui, keys, keys_width(width));
    let drop = words_drop(&galley);
    let (rect, response) = ui.allocate_exact_size(vec2(width, tall.max(drop + galley.size().y)), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, format!("{keys}: {what}")));
    if !ui.is_rect_visible(rect) {
        return rect;
    }
    let painter = ui.painter();
    for cap in caps {
        let at = cap.at.translate(rect.min.to_vec2());
        painter.add(ta_ui::metal::slab(ui.ctx(), at, ta_ui::metal::Slab::Plate, 0.0, false));
        ta_ui::metal::slab_text(painter, at.center() - vec2(0.0, 0.5), cap.lettering, ta_ui::metal::Slab::Plate.text(0.0), false);
        if cap.more {
            painter.text(pos2(at.right() + CAP_GAP, at.top() + CAP / 2.0 - 0.5), egui::Align2::LEFT_CENTER, "/", crate::theme::strong(12.0), STEEL_DIM);
        }
    }
    painter.galley(rect.min + vec2(keys_width(width) + KEYS_GAP, drop), galley, TEXT);
    rect
}

/// A list's rows as laid out, their tops and feet down from the list's top, so that a view onto
/// it can end between two of them rather than through a line of text. A heading keeps with the
/// row after it.
#[derive(Clone, Default)]
pub(crate) struct Rows {
    origin: f32,
    spans: Vec<(f32, f32)>,
    open: Option<f32>,
}

impl Rows {
    /// Rows laid out in `ui` from where its cursor is now, the list's top.
    pub fn new(ui: &egui::Ui) -> Rows {
        Rows { origin: ui.cursor().top(), ..Default::default() }
    }

    /// A row starts where `ui`'s cursor is (a heading's row, the heading's).
    pub fn start(&mut self, ui: &egui::Ui) {
        self.open.get_or_insert(ui.cursor().top());
    }

    /// The row started ends at `bottom`.
    pub fn end_at(&mut self, bottom: f32) {
        if let Some(top) = self.open.take() {
            self.spans.push((top - self.origin, bottom - self.origin));
        }
    }

    /// The row started ends with what `ui` holds now.
    pub fn end(&mut self, ui: &egui::Ui) {
        self.end_at(ui.min_rect().bottom());
    }

    /// How far down from the list's top the rows reach.
    pub fn height(&self) -> f32 {
        self.spans.iter().fold(0.0, |foot, span| foot.max(span.1))
    }

    /// How far down a view onto the rows `room` deep may reach, at most, for its edge to fall
    /// between two rows (midway across the gap between them): `room` itself when it does already
    /// or the rows end before it, or when the first row is deeper than it.
    pub fn cut(&self, room: f32) -> f32 {
        let mut spans = self.spans.clone();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        // (Rows over one another taken as one; rows meeting, with no gap, still part there.)
        let mut taken: Vec<(f32, f32)> = Vec::new();
        for (top, bottom) in spans {
            match taken.last_mut() {
                Some(last) if top < last.1 - 0.5 => last.1 = last.1.max(bottom),
                _ => taken.push((top, bottom)),
            }
        }
        match taken.iter().position(|&(top, bottom)| top < room && room < bottom) {
            Some(i) if i > 0 => (taken[i - 1].1 + taken[i].0) / 2.0,
            _ => room,
        }
    }
}

/// The keyboard pointer's keys (Accessibility).
const POINTER: &[(&str, &str)] = &[
    ("{keyboard_pointer}", n("Turn keyboard pointer controls on or off (also in Accessibility settings)")),
    (n("Arrow keys"), n("Move the pointer across the battlefield, build menu and minimap (Shift: precise movement)")),
    ("Enter / End", n("Select, place or activate a control / issue a contextual order. Each press is a click; no hold or drag is needed.")),
    ("Tab / Shift+Tab", n("Select and locate the next / previous unit of yours")),
    ("Backspace / Shift+Backspace", n("Aim at the next / previous visible enemy, keeping your selection")),
    ("PageUp / PageDown / Home", n("Zoom in / out / centre the pointer")),
    ("Esc", n("Cancel an order or placement; clear the selection; open the menu")),
    (n("While enabled"), n("These navigation keys replace their usual battle shortcuts. Other order keys still work. Text fields and dialogs use normal keyboard navigation.")),
];

/// A section of the reference: its title, and its rows (the keys as bound, and what they do, the
/// keys named in that still to be filled in).
type Section = (&'static str, Vec<(String, &'static str)>);

/// `rows` as the player's controls have them: holding the right button in the right-click's place
/// when the radial menu is kept to a hold, and none of its rows with it off; Ctrl and the scroll
/// keys only where the view has them.
fn shown_rows(rows: &[(&'static str, &'static str)], keys: &ta_config::Keys, controls: &ta_config::Gameplay) -> Vec<(&'static str, &'static str)> {
    let tilts = ["scroll_up", "scroll_down"].iter().filter_map(|action| keys.chord(action)).any(|key| !key.ctrl && !keys.taken(&Chord { ctrl: true, ..key }));
    rows.iter()
        .filter_map(|&(row, what)| match row {
            RADIAL_CLICK | RADIAL_KEY if !controls.radial_menu => None,
            RADIAL_CLICK if controls.radial_opens == ta_config::RadialOpens::Hold => Some(RADIAL_HOLD),
            TURNS if !tilts => Some(("{turn_view}", what)),
            _ => Some((row, what)),
        })
        .collect()
}

/// A row's keys as the player has them, or `None` where nothing in it can be pressed. Keys that
/// each have words of their own in `what` ("Select everything / the Commander") all stay, those
/// taken away said to be no key; of several for one thing ("{pause} / Pause") only those there are.
fn row_keys(row: &str, what: &str, keys: &ta_config::Keys, order_button: ta_config::OrderButton) -> Option<String> {
    let row = ta_ui::i18n::t(row);
    let mut alternatives = keys_of(row);
    let bound = |alternative: &str| crate::keys::any_bound(alternative, keys);
    if !alternatives.iter().any(|a| bound(a)) {
        return None;
    }
    let own_words = (what.contains(" / ") || what.contains(", ")) && alternatives.iter().all(|a| a.contains('{'));
    if !own_words {
        alternatives.retain(|a| bound(a));
    }
    Some(crate::keys::fill(&alternatives.join(" / "), keys, order_button))
}

/// Every section, the keys filled in as bound, the mouse's words for the button that gives
/// orders and the radial menu's as it opens; the gamepad's buttons and the keyboard pointer's
/// keys last.
fn sections(keys: &ta_config::Keys, controls: &ta_config::Gameplay) -> Vec<Section> {
    let order_button = controls.order_button;
    let fill = |rows: &[(&'static str, &'static str)]| shown_rows(rows, keys, controls).into_iter().filter_map(|(row, what)| Some((row_keys(row, what, keys, order_button)?, what))).collect::<Vec<_>>();
    let mut all: Vec<Section> = SECTIONS.iter().map(|&(title, rows)| (title, fill(rows))).collect();
    let pad = crate::gamepad::LAYOUT.iter().map(|&(button, what)| (button.to_owned(), crate::gamepad::button_description(button, what, order_button)));
    all.push((n("GAMEPAD"), pad.collect()));
    all.push((n("KEYBOARD POINTER"), fill(POINTER)));
    all
}

/// The rows of `sections` in which `words` (lower case) are found, in their keys or in what
/// they do, in English or in the language in use (all of a section's, found in its title); the
/// sections left with none, left out.
fn found(sections: Vec<Section>, words: &str) -> Vec<Section> {
    if words.is_empty() {
        return sections;
    }
    let has = |text: &str| text.to_lowercase().contains(words) || ta_ui::i18n::t(text).to_lowercase().contains(words);
    sections
        .into_iter()
        .filter_map(|(title, rows)| {
            let rows: Vec<_> = if has(title) { rows } else { rows.into_iter().filter(|(keys, what)| has(keys) || has(what)).collect() };
            (!rows.is_empty()).then_some((title, rows))
        })
        .collect()
}

/// A column of the reference: the sections in it, each its title (none where a section alone runs on
/// from the column before, its title over them all) and its rows.
type Column<'a> = Vec<(Option<&'static str>, &'a [(String, &'static str)])>;

/// The least a column is wide, and the most, and how many there are at the most.
const COLUMN: (f32, f32) = (360.0, 470.0);
const COLUMNS: usize = 4;
/// A section's heading, and the gap over one that follows another.
const HEADING: f32 = 27.0;
const SECTION_GAP: f32 = 16.0;
/// A section alone on the sheet is dealt out over the columns from this tall on.
const SHARED: f32 = 190.0;

/// How many columns `width` holds, and how wide each is.
fn columns(width: f32) -> (usize, f32) {
    let count = (((width + w::COLUMN_GAP) / (COLUMN.0 + w::COLUMN_GAP)).floor().max(1.0) as usize).min(COLUMNS);
    (count, (width - w::COLUMN_GAP * (count - 1) as f32) / count as f32)
}

/// How tall a column comes out, `tall` how tall a row is.
fn column_height(column: &Column, tall: &impl Fn(&(String, &'static str)) -> f32) -> f32 {
    let of = |(title, rows): &(Option<&'static str>, &[(String, &'static str)])| {
        title.map_or(0.0, |_| HEADING) + rows.iter().map(tall).sum::<f32>() + ROW_GAP * rows.len().saturating_sub(1) as f32
    };
    column.iter().map(of).sum::<f32>() + SECTION_GAP * column.len().saturating_sub(1) as f32
}

/// `sections` in `count` columns, `tall` how tall a row is: each section whole, in the column that is
/// the shortest so far, so that they come out about as long as each other and a section is read down
/// one of them. A section alone (its tab chosen, or all a search finds) is dealt out over them, its
/// rows in reading order down each.
fn in_columns<'a>(sections: &'a [Section], count: usize, tall: &impl Fn(&(String, &'static str)) -> f32) -> Vec<Column<'a>> {
    let mut out: Vec<Column> = vec![Vec::new(); count.max(1)];
    if let [(_, rows)] = sections {
        // (Over no more of them than it fills to a fair height, all about as long as each other: the
        // least height at which it goes into so many, from an even share of it on.)
        let pieces = |limit: f32| -> Vec<std::ops::Range<usize>> {
            let (mut pieces, mut start, mut sum) = (Vec::new(), 0, 0.0);
            for (i, row) in rows.iter().enumerate() {
                let row = tall(row);
                if i > start && sum + ROW_GAP + row > limit {
                    pieces.push(start..i);
                    (start, sum) = (i, row);
                } else {
                    sum += row + if i > start { ROW_GAP } else { 0.0 };
                }
            }
            pieces.push(start..rows.len());
            pieces
        };
        let whole = rows.iter().map(|row| tall(row) + ROW_GAP).sum::<f32>();
        let used = ((whole / SHARED).ceil() as usize).clamp(1, out.len());
        let mut limit = whole / used as f32;
        let mut dealt = pieces(limit);
        while dealt.len() > used {
            limit += 4.0;
            dealt = pieces(limit);
        }
        for (column, piece) in out.iter_mut().zip(dealt) {
            column.push((None, &rows[piece]));
        }
        return out;
    }
    for (title, rows) in sections {
        let shortest = (0..out.len()).min_by(|&a, &b| column_height(&out[a], tall).total_cmp(&column_height(&out[b], tall))).unwrap_or(0);
        out[shortest].push((Some(title), rows));
    }
    out
}

/// What the reference shows: everything, or the section of that title.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Shown {
    #[default]
    All,
    Section(&'static str),
}

/// Draws the reference (with the current key bindings and mouse buttons) in the middle of
/// `room`, and no bigger than it: a search over it, and a tab for each section; `open` turns false
/// once closed. Returns true when the player asks to change the keys.
pub fn window(ctx: &egui::Context, open: &mut bool, keys: &ta_config::Keys, controls: &ta_config::Gameplay, room: Rect) -> bool {
    let sheet = sheet(ctx, keys, controls, room);
    if sheet.exit || sheet.change {
        *open = false;
    }
    sheet.change
}

/// The reference as drawn: the panel, whether it was closed or the keys are to be changed, and
/// whether all it shows is in sight.
struct Sheet {
    #[cfg_attr(not(test), allow(dead_code))]
    rect: Rect,
    exit: bool,
    change: bool,
    #[cfg_attr(not(test), allow(dead_code))]
    whole: bool,
}

/// What it shows, and what is searched for: kept for the next time it opens.
fn view_id() -> egui::Id {
    egui::Id::new("controls_view")
}

fn sheet(ctx: &egui::Context, keys: &ta_config::Keys, controls: &ta_config::Gameplay, room: Rect) -> Sheet {
    // (Its frame, header and tools round the list, as laid out last frame; and 10 clear of the
    // room's edges, where a dialog is kept, or it is shown smaller to fit, its lettering blurred.)
    let chrome_id = egui::Id::new("controls_chrome");
    let chrome = ctx.data(|d| d.get_temp::<Vec2>(chrome_id)).unwrap_or(vec2(56.0, 172.0)) + vec2(20.0, 20.0);
    let widest = COLUMN.1 * COLUMNS as f32 + w::COLUMN_GAP * (COLUMNS - 1) as f32;
    let page = Panel::new("CONTROLS").width((room.width() - chrome.x).clamp(320.0, widest)).exit(Exit::Close);
    let (mut shown, mut search): (Shown, String) = ctx.data(|d| d.get_temp(view_id())).unwrap_or_default();
    // Each column's rows as laid out last frame, for what it showed then: a column shows only
    // the rows wholly above the view's foot (through one, the foot showed the tops of a line of
    // text). The columns' rows seldom part at the same height: cut short to where they did,
    // the list lost a good part of its height.
    let rows_id = egui::Id::new("controls_rows");
    let (rows_for, shown_rows): ((Shown, String), Vec<Rows>) = ctx.data(|d| d.get_temp(rows_id)).unwrap_or_default();
    // (The keys named in what a row does filled in too.)
    let all: Vec<(&'static str, Vec<(String, &'static str)>)> = sections(keys, controls);
    let what = |row: &(String, &'static str)| crate::keys::fill(row.1, keys, controls.order_button);
    let mut change = false;
    let mut list = Rect::NOTHING;
    let mut whole = true;
    let mut laid_out: Vec<Rows> = Vec::new();
    let mut laid_out_for = (shown, search.clone());
    let response = panel::modal_within(ctx, "controls", page, true, room, |ui| {
        // The search, and the sections shown: every one, or one (a drop-down list where their
        // tabs do not fit); at the end, the way to the keys' settings.
        let tools = ui.available_width();
        ui.allocate_ui_with_layout(vec2(tools, 30.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let change_button = ui.add(w::ActionButton::secondary("CHANGE KEYS AND BUTTONS").height(28.0));
            // (Where the page opens for a gamepad: on its X, A put it away again.)
            ta_ui::pad::main_control(&change_button);
            change = change_button.clicked();
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if w::search_field(ui, &mut search, ta_ui::i18n::t("Search the controls…"), (tools * 0.18).clamp(170.0, 260.0), None).changed() && !search.trim().is_empty() {
                    // (Found in every section, as the tabs then say.)
                    shown = Shown::All;
                }
                let mut tabs = vec![(Shown::All, n("ALL"))];
                tabs.extend(all.iter().map(|&(title, _)| (Shown::Section(title), title)));
                w::segmented(ui, &mut shown, &tabs);
            });
        });
        ui.add_space(10.0);
        let picked = all.iter().filter(|(title, _)| shown == Shown::All || shown == Shown::Section(title)).cloned().collect();
        let matching = found(picked, &search.trim().to_lowercase());
        laid_out_for = (shown, search.clone());
        let fresh = rows_for == laid_out_for;
        // As tall as every section together is, up to the room, whatever it shows: the search and
        // the tabs over it stay where they are as words are typed and sections gone through.
        let (count, wide) = columns(ui.available_width());
        let tall = |width: f32| {
            let ui = &*ui;
            move |row: &(String, &'static str)| row_height(ui, &row.0, &crate::keys::fill(row.1, keys, controls.order_button), width)
        };
        let most = (room.height() - chrome.y).max(120.0);
        let takes = in_columns(&all, count, &tall(wide)).iter().map(|column| column_height(column, &tall(wide))).fold(0.0, f32::max) + 8.0;
        let height = takes.min(most);
        let area = egui::ScrollArea::vertical().id_salt(("controls_list", shown)).max_height(height).min_scrolled_height(height).auto_shrink([false, false]);
        let shown_list = ta_ui::scroll::show(ui, area, ta_ui::scroll::Behind::Plate, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if matching.is_empty() {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.add_space(8.0);
                ui.label(RichText::new(ta_ui::i18n::t("No control matches. Try another word, or clear the search.")).color(STEEL));
                if ui.add(w::ActionButton::secondary("CLEAR")).clicked() {
                    search.clear();
                }
                return;
            }
            // (The content's clip is the view.)
            let foot = ui.clip_rect().bottom();
            let (count, wide) = columns(ui.available_width());
            let parts = in_columns(&matching, count, &|row: &(String, &'static str)| row_height(ui, &row.0, &what(row), wide));
            let heading = |ui: &mut egui::Ui, title: &str| {
                let top = ui.cursor().top();
                w::card_title(ui, title);
                ui.add_space((HEADING - (ui.cursor().top() - top)).max(0.0));
            };
            if let [(title, _)] = &matching[..] {
                heading(ui, title);
            }
            w::columns(ui, count, |columns| {
                let mut column_rows: Vec<Rows> = columns.iter().map(Rows::new).collect();
                if fresh {
                    for (ui, (last, rows)) in columns.iter_mut().zip(shown_rows.iter().zip(&column_rows)) {
                        let mut clip = ui.clip_rect();
                        clip.max.y = clip.max.y.min(rows.origin + last.cut(foot - rows.origin));
                        ui.set_clip_rect(clip);
                    }
                }
                for ((ui, sections), rows_here) in columns.iter_mut().zip(&parts).zip(column_rows.iter_mut()) {
                    for (i, (title, rows)) in sections.iter().enumerate() {
                        if i > 0 {
                            ui.add_space(SECTION_GAP);
                        }
                        if let Some(title) = title {
                            rows_here.start(ui);
                            heading(ui, title);
                        }
                        for (k, r) in rows.iter().enumerate() {
                            if k > 0 {
                                ui.add_space(ROW_GAP);
                            }
                            rows_here.start(ui);
                            let taken = row(ui, &r.0, &what(r));
                            rows_here.end_at(taken.bottom());
                        }
                    }
                }
                laid_out = column_rows;
            });
        });
        whole = shown_list.content_size.y <= shown_list.inner_rect.height() + 0.5;
        list = shown_list.inner_rect;
    });
    ctx.data_mut(|d| d.insert_temp(view_id(), (shown, search)));
    if list.is_positive() {
        ctx.data_mut(|d| d.insert_temp(chrome_id, response.rect.size() - list.size()));
        ctx.data_mut(|d| d.insert_temp(rows_id, (laid_out_for, laid_out)));
    }
    Sheet { rect: response.rect, exit: response.exit, change, whole }
}

#[cfg(test)]
mod tests {
    #[test]
    fn rows_show_the_bound_keys() {
        use ta_config::OrderButton::Right;
        let mut keys = ta_config::Keys::default();
        assert_eq!(crate::keys::fill("{attack} / {fight}", &keys, Right), "A / Alt+F");
        keys.set("attack", "Q");
        assert_eq!(crate::keys::fill("{attack} / {fight} (x)", &keys, Right), "Q / Alt+F (x)");
        assert_eq!(crate::keys::fill("Esc", &keys, Right), "Esc");
    }

    /// TA's order keys (its GUI files' quick keys) and selections are the defaults; every
    /// default binding parses, and no two actions share one.
    #[test]
    fn defaults_are_tas_keys() {
        let keys = ta_config::Keys::default();
        for (action, key) in [
            ("move", "M"),
            ("attack", "A"),
            ("repair", "R"),
            ("load", "L"),
            ("fire_orders", "F"),
            ("move_orders", "V"),
            ("on_off", "X"),
            ("select_builders", "Ctrl+B"),
            ("select_factories", "Ctrl+F"),
            ("select_armed", "Ctrl+W"),
            ("select_on_screen", "Ctrl+S"),
        ] {
            assert_eq!(keys.get(action), key, "{action}");
        }
        for &(action, _, default) in ta_config::Keys::actions() {
            assert!(default.is_empty() || crate::keys::Binding::parse(default).is_some(), "{action}: {default}");
        }
        assert!(keys.conflicts().is_empty(), "{:?}", keys.conflicts());
    }

    /// A section's rows as they are shown.
    fn shown(title: &str, keys: &ta_config::Keys) -> Vec<(String, &'static str)> {
        super::sections(keys, &ta_config::Gameplay::default()).into_iter().find(|section| section.0 == title).unwrap().1
    }

    /// Every key and button of the reference follows the player's, and what they took every key
    /// from is not in it.
    #[test]
    fn rows_follow_the_players_keys() {
        let with = |change: &[(&str, &str)]| {
            let mut keys = ta_config::Keys::default();
            for &(action, key) in change {
                keys.set(action, key);
            }
            keys
        };
        let of = |title, keys: &ta_config::Keys, what: &str| shown(title, keys).into_iter().find(|row| row.1.starts_with(what)).map(|row| row.0);
        let own = with(&[]);
        assert_eq!(of("SELECTING", &own, "Assign a control group").as_deref(), Some("Ctrl+0-9"));
        assert_eq!(of("SELECTING", &own, "Recall a group").as_deref(), Some("0-9"));
        assert_eq!(of("CAMERA", &own, "Pan").as_deref(), Some("Middle-drag"));
        assert_eq!(of("CAMERA", &own, "Orbit and tilt").as_deref(), Some("Right-drag / Ctrl+scroll keys"));
        assert_eq!(of("CAMERA", &own, "Turn the view").as_deref(), Some("Ctrl+Left / Ctrl+Right"));
        assert_eq!(of("CAMERA", &own, "Store / recall").as_deref(), Some("Ctrl+F6-F9 / F6-F9"));
        assert_eq!(of("CAMERA", &own, "Zoom out / in"), None, "no keys to begin with");
        // The view turned by a button at the mouse's side, and scrolled with W, A, S and D (Ctrl
        // with those selects units).
        let moved = with(&[("turn_view", "Mouse4"), ("turn_left", "Q"), ("turn_right", ""), ("scroll_up", "W"), ("scroll_left", "A"), ("scroll_down", "S"), ("scroll_right", "D"), ("zoom_in", "Equals")]);
        assert_eq!(of("CAMERA", &moved, "Orbit and tilt").as_deref(), Some("Mouse 4 and move the mouse"));
        assert_eq!(of("CAMERA", &moved, "Turn the view").as_deref(), Some("Q / no key"), "each has words of its own");
        assert_eq!(of("CAMERA", &moved, "Scroll").as_deref(), Some("W/A/S/D / screen edges"));
        assert_eq!(of("CAMERA", &moved, "Zoom out / in").as_deref(), Some("no key / Equals"));
        // Taken away: only what else does it is left.
        let none = with(&[("pause", ""), ("last_alert", ""), ("share", ""), ("turn_view", ""), ("tilt_up", "")]);
        assert_eq!(of("GAME", &none, "Pause").as_deref(), Some("Pause"));
        assert_eq!(of("GAME", &none, "Share resources"), None);
        assert_eq!(of("CAMERA", &none, "Look at the last attack").as_deref(), Some("Backspace"));
        assert_eq!(of("CAMERA", &none, "Orbit and tilt").as_deref(), Some("Ctrl+scroll keys"));
        assert_eq!(of("CAMERA", &none, "Tilt the camera").as_deref(), Some("PageDown"));
    }

    /// What the rows have in braces stands for something.
    #[test]
    fn rows_name_actions_there_are() {
        let rows = super::SECTIONS.iter().flat_map(|(_, rows)| *rows).chain(super::POINTER);
        for (row, what) in rows {
            assert_eq!(crate::keys::unknown(row).chain(crate::keys::unknown(what)).collect::<Vec<_>>(), Vec::<&str>::new(), "{row}: {what}");
        }
    }

    #[test]
    fn lists_end_between_rows() {
        let rows = |spans: &[(f32, f32)]| super::Rows { spans: spans.to_vec(), ..Default::default() };
        // Rows 30 high, 10 apart.
        let one = rows(&[(0.0, 30.0), (40.0, 70.0), (80.0, 110.0)]);
        assert_eq!(one.cut(75.0), 75.0, "already between two rows");
        assert_eq!(one.cut(90.0), 75.0, "midway across the gap over the row it would cut through");
        assert_eq!(one.cut(200.0), 200.0, "past the last row");
        assert_eq!(one.cut(20.0), 20.0, "a first row taller than the room");
        // Rows over one another are one; rows meeting still part.
        let overlapping = rows(&[(0.0, 10.0), (20.0, 40.0), (30.0, 50.0), (60.0, 90.0)]);
        assert_eq!(overlapping.cut(45.0), 15.0);
        assert_eq!(overlapping.cut(70.0), 55.0);
        assert_eq!(rows(&[(0.0, 20.0), (20.0, 40.0)]).cut(30.0), 20.0);
    }

    #[test]
    fn rows_list_their_keys_apart() {
        assert_eq!(super::keys_of("Click / drag"), vec!["Click", "drag"]);
        assert_eq!(super::keys_of("Up/Left/Down/Right, screen edges"), vec!["Up/Left/Down/Right", "screen edges"]);
        assert_eq!(super::keys_of("F3 / Backspace, x"), vec!["F3", "Backspace", "x"]);
        assert_eq!(super::keys_of("Home"), vec!["Home"]);
    }

    /// A key says its own letter in every language, a mouse action is said in it.
    #[test]
    fn a_key_is_never_translated() {
        crate::hud::languages::each("controls::tests::a_key_is_never_translated", &["de", "pt-BR", "tr", "uk", "el", "hu", "ko", "zh-Hans"], |code| {
            for key in ["E", "M", "N", "S", "W"] {
                assert_eq!(super::cap_words(key), key, "{code}");
            }
            assert_ne!(ta_ui::i18n::t("E"), "E", "{code}: its word for east is another letter");
            assert_ne!(super::cap_words("Double-click"), "Double-click", "{code}");
        });
    }

    #[test]
    fn a_search_keeps_the_rows_it_finds() {
        let keys = ta_config::Keys::default();
        let all = super::sections(&keys, &ta_config::Gameplay::default());
        let zoom = super::found(all.clone(), "zoom");
        assert!(zoom.iter().any(|(title, _)| *title == "CAMERA"), "{zoom:?}");
        for (_, rows) in &zoom {
            assert!(rows.iter().all(|(keys, what)| keys.to_lowercase().contains("zoom") || what.to_lowercase().contains("zoom")), "{rows:?}");
        }
        // A key as bound finds its row; a section's title, all its rows.
        assert!(super::found(all.clone(), "ctrl+b").iter().flat_map(|(_, rows)| rows).any(|(keys, _)| keys.contains("Ctrl+B")));
        let pad = super::found(all.clone(), "gamepad");
        assert_eq!(pad.iter().find(|(title, _)| *title == "GAMEPAD").map(|(_, rows)| rows.len()), Some(crate::gamepad::LAYOUT.len()));
        assert!(super::found(all.clone(), "no such words").is_empty());
        assert_eq!(super::found(all.clone(), "").len(), all.len());
    }

    /// The sections stand whole, in columns about as long as each other; one alone is dealt out over
    /// them in reading order, a short one down the first; every row once.
    #[test]
    fn columns_share_the_rows() {
        let part = |title, rows: usize| (title, (0..rows).map(|i| (format!("{title}{i}"), "x")).collect::<Vec<_>>());
        let tall = |_: &(String, &'static str)| 20.0;
        let keys = |columns: &[super::Column]| columns.iter().map(|c| c.iter().flat_map(|(_, rows)| rows.iter().map(|r| r.0.clone())).collect::<Vec<_>>()).collect::<Vec<_>>();
        // Several: each whole under its title, in the shortest column so far.
        let many = [part("A", 6), part("B", 9), part("C", 2), part("D", 5), part("E", 4)];
        for count in 1..=4 {
            let columns = super::in_columns(&many, count, &tall);
            assert_eq!(columns.len(), count);
            let mut stood: Vec<_> = columns.iter().flatten().map(|(title, rows)| (title.unwrap(), rows.len())).collect();
            stood.sort_unstable();
            assert_eq!(stood, [("A", 6), ("B", 9), ("C", 2), ("D", 5), ("E", 4)], "{count}");
            let heights: Vec<f32> = columns.iter().map(|c| super::column_height(c, &tall)).collect();
            let (least, most) = heights.iter().fold((f32::MAX, 0.0f32), |(l, m), &h| (l.min(h), m.max(h)));
            assert!(most - least <= super::HEADING + 9.0 * 25.0, "{count}: {heights:?}");
        }
        let three = super::in_columns(&many, 3, &tall);
        assert_eq!(three.iter().map(|c| c.iter().map(|s| s.0.unwrap()).collect::<Vec<_>>()).collect::<Vec<_>>(), [vec!["A", "E"], vec!["B"], vec!["C", "D"]]);
        // One: dealt out in reading order, its title over them all.
        let one = [part("K", 20)];
        let dealt = super::in_columns(&one, 3, &tall);
        assert!(dealt.iter().flatten().all(|(title, _)| title.is_none()));
        let dealt = keys(&dealt);
        assert_eq!(dealt.concat(), (0..20).map(|i| format!("K{i}")).collect::<Vec<_>>());
        assert_eq!(dealt.iter().map(Vec::len).collect::<Vec<_>>(), [7, 7, 6]);
        // A short one stays in the first column, a little longer one takes the next; nothing at all in none.
        assert_eq!(keys(&super::in_columns(&[part("S", 3)], 3, &tall)).iter().map(Vec::len).collect::<Vec<_>>(), [3, 0, 0]);
        assert_eq!(keys(&super::in_columns(&[part("S", 9)], 3, &tall)).iter().map(Vec::len).collect::<Vec<_>>(), [5, 4, 0]);
        assert!(super::in_columns(&[], 2, &tall).iter().all(Vec::is_empty));
    }

    /// The sheet keeps to its room at every size of screen and in every language, shown at its full
    /// size; and where the screen is 720 points tall or more, every section stands whole by itself,
    /// without a scroll bar.
    #[test]
    fn the_sheet_fits_the_screen() {
        crate::hud::languages::each("controls::tests::the_sheet_fits_the_screen", &crate::hud::languages::ALL, |code| {
            let (keys, play) = (ta_config::Keys::default(), ta_config::Gameplay::default());
            let views: Vec<super::Shown> = std::iter::once(super::Shown::All).chain(super::sections(&keys, &play).iter().map(|&(title, _)| super::Shown::Section(title))).collect();
            for (wide, high) in [(1024.0, 576.0), (1067.0, 600.0), (1280.0, 720.0), (1297.0, 730.0), (1920.0, 1080.0), (2293.0, 960.0), (2560.0, 1440.0)] {
                let ctx = egui::Context::default();
                ta_ui::theme::install(&ctx);
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(wide, high));
                let mut clock = 0.0;
                for &view in &views {
                    ctx.data_mut(|d| d.insert_temp(super::view_id(), (view, String::new())));
                    let mut last = None;
                    for _ in 0..8 {
                        clock += 0.2;
                        let input = egui::RawInput { screen_rect: Some(screen), time: Some(clock), ..Default::default() };
                        ctx.run_ui(input, |ui| last = Some(super::sheet(ui.ctx(), &keys, &play, screen))).drop_without_applying_deltas();
                    }
                    let sheet = last.unwrap();
                    println!("{code} {wide}x{high} {view:?}: {:?} whole {}", sheet.rect, sheet.whole);
                    assert!(screen.shrink(9.0).contains_rect(sheet.rect), "{code}, {wide}x{high}, {view:?}: {:?}", sheet.rect);
                    assert!(high < 720.0 || view == super::Shown::All || sheet.whole, "{code}, {wide}x{high}, {view:?}: it scrolls");
                }
            }
        });
    }

    #[test]
    fn mouse_rows_follow_the_order_button() {
        use ta_config::OrderButton::{Left, Right};
        let keys = ta_config::Keys::default();
        assert_eq!(crate::keys::fill("{order_click}", &keys, Right), "Right-click");
        assert_eq!(crate::keys::fill("Ctrl+{order_drag}", &keys, Left), "Ctrl+Drag");
        assert_eq!(crate::keys::fill("{deselect}", &keys, Left), "Esc / Right-click");
        // The minimap's rows: TA's left-click interface orders with the left button there and
        // looks with the right.
        let minimap = |order_button| {
            let controls = ta_config::Gameplay { order_button, ..Default::default() };
            let all = super::sections(&keys, &controls);
            all.into_iter().find(|(title, _)| *title == "CAMERA").unwrap().1.into_iter().filter(|(keys, _)| keys.starts_with("Minimap")).map(|(keys, _)| keys).collect::<Vec<_>>()
        };
        assert_eq!(minimap(Right), ["Minimap: Click", "Minimap: Right-click"]);
        assert_eq!(minimap(Left), ["Minimap: Right-click", "Minimap: Click"]);
    }

    /// The radial menu's rows say how the player's setting opens it: a right-click (or a hold)
    /// and a middle click; holding the button when it is kept to a hold; nothing with it off.
    #[test]
    fn the_radial_menus_rows_follow_its_setting() {
        use ta_config::RadialOpens::{ClickOrHold, Hold};
        let keys = ta_config::Keys::default();
        let mouse = |radial_menu, radial_opens| {
            let controls = ta_config::Gameplay { radial_menu, radial_opens, ..Default::default() };
            let all = super::sections(&keys, &controls);
            all.into_iter().find(|(title, _)| *title == "ORDERS").unwrap().1.into_iter().map(|(keys, _)| keys).filter(|k| k.ends_with("on your unit")).collect::<Vec<_>>()
        };
        assert_eq!(mouse(true, ClickOrHold), ["Right-click on your unit", "Middle-click on your unit"]);
        assert_eq!(mouse(true, Hold), ["Hold the right button on your unit", "Middle-click on your unit"]);
        assert!(mouse(false, ClickOrHold).is_empty() && mouse(false, Hold).is_empty());
    }
}
