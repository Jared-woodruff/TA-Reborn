//! The seasons: Christmas, New Year and Halloween, by the player's calendar or as they choose, in the launcher, the loading
//! screens and the menus. The crew has dressed the hall with what it found: real things, modelled and lit as the steelwork
//! itself is ([`parts`]), hung where the wall and the steel are bare ([`hang`]), and the season's own air before the wall
//! ([`air`]). Christmas: snow on the conduits and the buttons, ice under them, lamps of every colour on a cable, a wreath of
//! fir and cogwheels round the Arm's sign, a hat on the logo. New Year: tinsel, foil and cloth pennants, and a board that
//! counts the old year out ([`board`]). Halloween: pumpkins and candles, webs with their spider, leaves, fog and bats. Each
//! has its own funny field notes on the loading screens ([`notes`]).
//!
//! Nothing of it takes a click, lies over a word or follows the pointer; reduced motion stills it, reduced flashes leaves
//! its lamps burning steadily and has no fireworks, and a window without the player's attention rests.

mod air;
mod board;
mod hang;
mod parts;

use egui::{Color32, Context, Id};
use ta_config::{Launcher, SeasonalTheme};

use crate::i18n::n;

pub use air::{background, sky};
pub(crate) use hang::{Ledge, Sides, conduits, plate, sides, signs};
pub use hang::{Hall, Room, frame_on, hall, ledge, logo, logo_flat, logo_great, navigation, rail, sign, way_on};
pub use parts::{borrow, lend};
#[cfg(test)]
pub(crate) use parts::{Cut, dressed, of_a_season};

/// A season the game dresses up for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Celebration {
    Christmas,
    NewYear,
    Halloween,
}

/// The season today, as the launcher's settings have it (its own choice, or the calendar's when
/// automatic; none with the seasonal effects off): the game's menus dress up for it too.
pub fn today(settings: &Launcher) -> Option<Celebration> {
    let (month, day) = calendar();
    on(settings, month, day)
}

/// The season on `month` and `day` (1-based), as the launcher's settings have it (what [`today`]
/// gives on that day).
pub fn on(settings: &Launcher, month: u16, day: u16) -> Option<Celebration> {
    let (month, day) = if settings.seasonal_effects && settings.seasonal_theme == SeasonalTheme::Automatic { (month, day) } else { (0, 0) };
    celebration(settings, month, day)
}

#[derive(Clone, Default)]
struct Frame {
    celebration: Option<Celebration>,
    elapsed: f64,
    previous: Option<f64>,
    firework_elapsed: f64,
    /// Reduced flashes: no bursts, and lights that glow steadily.
    quiet: bool,
}

fn frame_id() -> Id {
    Id::new("ta_ui::seasonal_frame")
}

/// Resolve the calendar once per UI frame. Advancing our own clock avoids a snowfall
/// jump after focus returns; reduced motion freezes the existing arrangement.
pub fn begin(ctx: &Context, settings: &Launcher, reduced_flashes: bool) {
    let celebration = today(settings);
    let now = ctx.input(|i| i.time);
    let moving = !crate::motion::still(ctx);
    ctx.data_mut(|d| {
        let frame = d.get_temp_mut_or_default::<Frame>(frame_id());
        if celebration.is_some() && frame.celebration == celebration && moving {
            let delta = frame.previous.map_or(0.0, |previous| (now - previous).clamp(0.0, 0.1));
            frame.elapsed += delta;
            if !reduced_flashes {
                frame.firework_elapsed += delta;
            }
        }
        frame.previous = Some(now);
        frame.celebration = celebration;
        frame.quiet = reduced_flashes;
    });
}

fn celebration(settings: &Launcher, month: u16, day: u16) -> Option<Celebration> {
    if !settings.seasonal_effects {
        return None;
    }
    match settings.seasonal_theme {
        SeasonalTheme::Christmas => Some(Celebration::Christmas),
        SeasonalTheme::NewYear => Some(Celebration::NewYear),
        SeasonalTheme::Halloween => Some(Celebration::Halloween),
        SeasonalTheme::Automatic => match (month, day) {
            // New Year takes precedence while the two holiday windows overlap.
            (12, 31) | (1, 1) => Some(Celebration::NewYear),
            (12, 1..=30) | (1, 2..=6) => Some(Celebration::Christmas),
            (10, 24..=31) | (11, 1) => Some(Celebration::Halloween),
            _ => None,
        },
    }
}

/// The season's funny field notes for the loading screens, their plate's heading and its colour;
/// none out of season. They take turns with the usual notes, the season's first.
pub fn notes(ctx: &Context) -> Option<(&'static str, Color32, &'static [&'static str])> {
    match frame(ctx).celebration? {
        Celebration::Christmas => Some((n("FESTIVE FIELD NOTES"), Color32::from_rgb(232, 96, 84), CHRISTMAS_NOTES)),
        Celebration::NewYear => Some((n("NEW YEAR FIELD NOTES"), GOLD, NEW_YEAR_NOTES)),
        Celebration::Halloween => Some((n("SPOOKY FIELD NOTES"), PUMPKIN, HALLOWEEN_NOTES)),
    }
}

const CHRISTMAS_NOTES: &[&str] = &[
    n("Santa's sleigh is not a transport. Load your presents into an Atlas instead."),
    n("The D-gun does not gift-wrap. Take it up with your Commander."),
    n("A Fusion Reactor keeps the fairy lights on all winter. Just never build one next to the tree."),
    n("Snow falls on the Arm and the Core alike. So do Big Bertha shells."),
    n("Coal in your stocking? Reclaim it. Metal is metal."),
    n("Peewees sing terrible carols, but they never miss a patrol."),
    n("Stockings full of metal, storage full of energy: a Commander's perfect Christmas morning."),
    n("Silent night, holy night: keep a radar tower running, just in case."),
    n("Snowball fights are fun until somebody brings a Krogoth."),
];

const NEW_YEAR_NOTES: &[&str] = &[
    n("New Year's resolution: build more metal extractors. This year, keep it."),
    n("Fireworks are pretty, but a nuclear silo's are louder. Celebrate responsibly."),
    n("Count down from ten, then count your units. The second count matters more."),
    n("Out with the old Commander? You only get one. Look after it all year."),
    n("Start the year with a bang: the Core recommends the Doomsday Machine, the Arm recommends anything else."),
    n("Fireworks at midnight, artillery at dawn: a Commander's New Year."),
    n("Raise a glass of coolant to the units lost last year, then build more of them."),
    n("Midnight is the perfect time for a sneak attack. So is every other time."),
];

const HALLOWEEN_NOTES: &[&str] = &[
    n("Trick or treat? The Core always picks the D-gun."),
    n("A self-destructing Krogoth is a better jump scare than any ghost."),
    n("Wrecks rise from the dead with a Necro. Spooky, and very economical."),
    n("Blips vanishing off your radar? Not ghosts, just jammers. Probably."),
    n("Carve your pumpkins before the Big Bertha does."),
    n("Never split the party. Especially when the party is twelve Peewees."),
    n("Fog of war too tame? Set the line of sight to True and let the hills hide what lurks behind them. If you dare."),
    n("No Commander has ever come back from the dead. Keep yours alive."),
    n("Bats do not show up on radar. Neither do Vamps."),
    n("The scariest sound in the dark is your energy running out."),
];

fn frame(ctx: &Context) -> Frame {
    ctx.data(|d| d.get_temp(frame_id())).unwrap_or_default()
}

fn calendar() -> (u16, u16) {
    let (_, month, day) = local_date();
    (month, day)
}

/// A moment where the player is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Time {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub milli: u16,
}

impl Time {
    /// So many seconds after 1970 began, by the calendar without zones.
    fn at(seconds: u64, milli: u16) -> Time {
        let (year, month, day) = utc_date(seconds / 86_400);
        Time { year, month, day, hour: (seconds / 3600 % 24) as u16, minute: (seconds / 60 % 60) as u16, second: (seconds % 60) as u16, milli }
    }
}

/// Now, where the player is; or the moment that `TA_DATE` takes it for (captures and tests: `2026-12-31`, or
/// `2026-12-31T23:59:50`), going on from there.
pub(crate) fn now() -> Time {
    #[cfg(test)]
    if let Some(now) = tests::NOW.get() { return now; }
    static FROM: std::sync::OnceLock<Option<(u64, std::time::Instant)>> = std::sync::OnceLock::new();
    let from = FROM.get_or_init(|| {
        let said = std::env::var("TA_DATE").ok()?;
        let from = moment(&said);
        if from.is_none() { log::warn!("TA_DATE is no date: {said}"); }
        Some((from?, std::time::Instant::now()))
    });
    let Some((from, since)) = from else { return clock() };
    let since = since.elapsed();
    Time::at(from + since.as_secs(), since.subsec_millis() as u16)
}

/// The moment `said` names, a date or a date and a time with a T between them, in seconds after 1970 began.
fn moment(said: &str) -> Option<u64> {
    let (date, time) = said.trim().split_once('T').unwrap_or((said.trim(), "0:0:0"));
    let numbers = |of: &str, between: char| -> Option<[u64; 3]> { of.split(between).map(|number| number.parse().ok()).collect::<Option<Vec<u64>>>()?.try_into().ok() };
    let ([year, month, day], [hour, minute, second]) = (numbers(date, '-')?, numbers(time, ':')?);
    if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 59 { return None; }
    // (By years that begin in March, as [`utc_date`] has them.)
    let (y, m) = if month <= 2 { (year - 1, month + 9) } else { (year, month - 3) };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + day - 1 - 719_468;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

/// Now by the computer's clock, where the player is.
#[cfg(windows)]
fn clock() -> Time {
    // (The system writes a SYSTEMTIME; the wrapper owns and initializes that.)
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    Time { year: now.wYear, month: now.wMonth, day: now.wDay, hour: now.wHour, minute: now.wMinute, second: now.wSecond, milli: now.wMilliseconds }
}

/// Now by the computer's clock, where the player is (by the calendar without zones where the system cannot tell).
#[cfg(not(windows))]
fn clock() -> Time {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let (seconds, milli) = (since.as_secs(), since.subsec_millis() as u16);
    let mut there = std::mem::MaybeUninit::<libc::tm>::zeroed();
    let when = seconds as libc::time_t;
    // SAFETY: both live through the call, which keeps neither; all of a `tm` may be zero, and it is written when what comes
    // back is not null.
    let there = unsafe { if libc::localtime_r(&when, there.as_mut_ptr()).is_null() { None } else { Some(there.assume_init()) } };
    let Some(there) = there else { return Time::at(seconds, milli) };
    Time {
        year: (there.tm_year + 1900) as u16, month: (there.tm_mon + 1) as u16, day: there.tm_mday as u16,
        hour: there.tm_hour as u16, minute: there.tm_min as u16, second: there.tm_sec as u16, milli,
    }
}

/// Today's date where the player is: year, month and day.
pub fn local_date() -> (u16, u16, u16) {
    let now = now();
    (now.year, now.month, now.day)
}

/// The time of day where the player is: hour and minute (a chat line's time).
pub fn local_clock() -> (u16, u16) {
    let now = now();
    (now.hour, now.minute)
}

/// The date so many days after 1970 began.
fn utc_date(days: u64) -> (u16, u16, u16) {
    // Gregorian eras, with March at the start so leap days fall at the end of a year.
    let z = days as i64 + 719468;
    let era = z / 146097;
    let day_of_era = z - era * 146097;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month + 2) / 5 + 1;
    let month = month + if month < 10 { 3 } else { -9 };
    ((year_of_era + era * 400 + i64::from(month <= 2)) as u16, month as u16, day as u16)
}

/// The colours of the notes' headings.
const GOLD: Color32 = Color32::from_rgb(228, 197, 128);
const PUMPKIN: Color32 = Color32::from_rgb(240, 134, 40);

fn hash(mut value: u32) -> f32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846ca68b);
    value ^= value >> 16;
    (value >> 8) as f32 / 16777216.0
}

/// Whether nothing of a season is being made for `ctx` (for captures and tests).
pub fn idle(ctx: &Context) -> bool { parts::idle(ctx) }

/// What hangs of a season in a frame `ctx` has painted, each part by its name and where there is something solid of it; for
/// tests: the words of a page ([`over`]) and its controls are clear of all of it.
pub fn hangs(ctx: &Context, shapes: &[egui::epaint::ClippedShape]) -> Vec<(&'static str, egui::Rect)> {
    fn each(ctx: &Context, shape: &egui::Shape, clip: egui::Rect, found: &mut Vec<(&'static str, egui::Rect)>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| each(ctx, shape, clip, found)),
            egui::Shape::Mesh(mesh) => found.extend(parts::hangs(ctx, mesh).into_iter().map(|(name, at)| (name, at.intersect(clip))).filter(|(_, at)| at.is_positive())),
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in shapes { each(ctx, &clipped.shape, clipped.clip_rect, &mut found); }
    found
}

/// The words of a frame that `ctx` has painted, with what hangs over any of their letters or behind them: none on a page
/// that is laid out for a season (for tests). A part that something solid lies between and the letters is not told of: the
/// page behind a dialog's glass.
pub fn over(ctx: &Context, shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
    use egui::{Rect, Shape};
    enum Laid { Letter(std::sync::Arc<egui::Galley>), Part(&'static str), Solid }
    fn each(ctx: &Context, shape: &Shape, clip: Rect, at: &mut usize, laid: &mut Vec<(usize, Rect, Laid)>) {
        *at += 1;
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| each(ctx, shape, clip, at, laid)),
            // (Not the black under metal letters, their rim and their shadow.)
            Shape::Text(text) if text.opacity_factor > 0.02 && !text.override_text_color.is_some_and(|colour| [colour.r(), colour.g(), colour.b()] == [0; 3]) => {
                for row in &text.galley.rows {
                    let inks = row.row.glyphs.iter().filter(|glyph| !glyph.uv_rect.is_nothing()).map(|glyph| Rect::from_min_size(glyph.pos + glyph.uv_rect.offset, glyph.uv_rect.size).translate(row.pos.to_vec2() + text.pos.to_vec2()).intersect(clip));
                    laid.extend(inks.filter(Rect::is_positive).map(|ink| (*at, ink, Laid::Letter(text.galley.clone()))));
                }
            }
            Shape::Rect(rect) if rect.fill.a() == 255 && rect.brush.is_none() && rect.angle == 0.0 => laid.push((*at, rect.rect.intersect(clip), Laid::Solid)),
            Shape::Mesh(mesh) => {
                laid.extend(parts::hangs(ctx, mesh).into_iter().map(|(name, place)| (*at, place.intersect(clip), Laid::Part(name))).filter(|(_, place, _)| place.is_positive()));
                // (A plain area of a mesh: two triangles, one after the other, of one colour and one place in the picture.)
                for area in mesh.indices.chunks_exact(6) {
                    let corners: Vec<_> = area.iter().filter_map(|&k| mesh.vertices.get(k as usize)).collect();
                    let Some(first) = corners.first() else { continue };
                    let place = Rect::from_points(&corners.iter().map(|corner| corner.pos).collect::<Vec<_>>());
                    let plain = corners.iter().all(|corner| corner.color == first.color && corner.uv == first.uv && corner.color.a() == 255);
                    let square = corners.iter().all(|corner| (corner.pos.x == place.min.x || corner.pos.x == place.max.x) && (corner.pos.y == place.min.y || corner.pos.y == place.max.y));
                    if plain && square { laid.push((*at, place.intersect(clip), Laid::Solid)); }
                }
            }
            _ => {}
        }
    }
    let (mut at, mut laid) = (0, Vec::new());
    for clipped in shapes { each(ctx, &clipped.shape, clipped.clip_rect, &mut at, &mut laid); }
    let mut wrong: Vec<(String, Rect)> = Vec::new();
    for (hung, place, part) in &laid {
        let Laid::Part(part) = part else { continue };
        for (written, ink, letter) in &laid {
            let Laid::Letter(words) = letter else { continue };
            let both = ink.intersect(*place);
            if both.width() <= 0.5 || both.height() <= 0.5 { continue; }
            if laid.iter().any(|(at, solid, what)| matches!(what, Laid::Solid) && at > hung.min(written) && at < hung.max(written) && solid.contains_rect(both)) { continue; }
            let what = format!("{part} at {place:?} over {:?}", words.text());
            match wrong.last_mut() {
                Some((told, inks)) if *told == what => *inks = inks.union(*ink),
                _ => wrong.push((what, *ink)),
            }
        }
    }
    let mut wrong: Vec<String> = wrong.into_iter().map(|(what, ink)| format!("{what} at {ink:?}")).collect();
    wrong.sort();
    wrong.dedup();
    wrong
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use egui::epaint::ClippedShape;
    use crate::{steel, theme};
    use egui::{Painter, Pos2, Rect, Shape, Vec2, pos2, vec2};
    use std::time::{Duration, Instant};

    pub(crate) const THEMES: [SeasonalTheme; 3] = [SeasonalTheme::Christmas, SeasonalTheme::NewYear, SeasonalTheme::Halloween];

    std::thread_local! {
        /// What this thread's tests take for now.
        pub(super) static NOW: std::cell::Cell<Option<Time>> = const { std::cell::Cell::new(None) };
    }

    /// What `add` paints in a `window` at this moment of a season, once all its parts are made and up.
    fn painted(ctx: &Context, at: &Frame, window: Vec2, add: &dyn Fn(&Painter)) -> Vec<ClippedShape> {
        let (until, mut up) = (Instant::now() + Duration::from_secs(60), 0);
        loop {
            ctx.data_mut(|d| d.insert_temp(frame_id(), at.clone()));
            let time = ctx.input(|i| i.time) + 0.5;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, window)), time: Some(time), max_texture_side: Some(8192), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| add(ui.painter()));
            output.textures_delta.clear();
            up = if idle(ctx) { up + 1 } else { 0 };
            if up > 2 { return output.shapes; }
            assert!(Instant::now() < until, "the season's parts never come");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// A moment of `celebration`, `elapsed` seconds on its clocks.
    fn moment_of(celebration: Celebration, elapsed: f64) -> Frame {
        Frame { celebration: Some(celebration), elapsed, firework_elapsed: elapsed, ..Default::default() }
    }

    /// Whether none of these comes closer to `clear` than a hair.
    fn keeps_clear(hung: &[(&'static str, Rect)], clear: Rect) -> Result<(), String> {
        hung.iter().find(|(_, at)| { let both = at.intersect(clear); both.width() > 0.6 && both.height() > 0.6 }).map_or(Ok(()), |(part, at)| Err(format!("{part} at {at:?} over {clear:?}")))
    }

    #[test]
    fn seasonal_calendar_gives_new_year_precedence_and_respects_opt_out() {
        let mut settings = Launcher::default();
        for (month, day, expected) in [
            (11, 30, None), (12, 1, Some(Celebration::Christmas)),
            (12, 30, Some(Celebration::Christmas)), (12, 31, Some(Celebration::NewYear)),
            (1, 1, Some(Celebration::NewYear)), (1, 2, Some(Celebration::Christmas)),
            (1, 6, Some(Celebration::Christmas)), (1, 7, None), (7, 14, None),
            (12, 0, None), (12, 32, None),
            (10, 23, None), (10, 24, Some(Celebration::Halloween)), (10, 31, Some(Celebration::Halloween)),
            (11, 1, Some(Celebration::Halloween)), (11, 2, None),
        ] {
            assert_eq!(celebration(&settings, month, day), expected, "{month}/{day}");
        }
        for (theme, expected) in [(SeasonalTheme::Christmas, Celebration::Christmas), (SeasonalTheme::NewYear, Celebration::NewYear), (SeasonalTheme::Halloween, Celebration::Halloween)] {
            settings.seasonal_theme = theme;
            assert_eq!(celebration(&settings, 7, 14), Some(expected));
            settings.seasonal_effects = false;
            assert_eq!(celebration(&settings, 7, 14), None);
            assert_eq!(celebration(&settings, 12, 31), None);
            settings.seasonal_effects = true;
        }
        settings.seasonal_effects = false;
        settings.seasonal_theme = SeasonalTheme::Automatic;
        assert_eq!(celebration(&settings, 12, 25), None);
        assert_eq!(celebration(&settings, 1, 1), None);
        assert_eq!(utc_date(0), (1970, 1, 1));
        assert_eq!(utc_date(19782), (2024, 2, 29)); // a leap day
        assert_eq!(utc_date(20800), (2026, 12, 13));
        assert_eq!(utc_date(20819), (2027, 1, 1));
    }

    /// A date that is taken for today is that one, whatever the year; what is no date is none.
    #[test]
    fn a_moment_is_told_by_its_date() {
        for (year, long) in [(1970, 365), (2000, 366), (2026, 365), (2028, 366), (2100, 365)] {
            let first = moment(&format!("{year}-1-1")).unwrap() / 86_400;
            for day in 0..long {
                let (y, m, d) = utc_date(first + day);
                assert_eq!((y, moment(&format!("{y}-{m:02}-{d:02}"))), (year, Some((first + day) * 86_400)));
            }
            assert_eq!(utc_date(first + long), (year + 1, 1, 1));
        }
        let at = Time::at(moment(" 2026-12-31T23:59:50 ").unwrap() + 9, 250);
        assert_eq!(at, Time { year: 2026, month: 12, day: 31, hour: 23, minute: 59, second: 59, milli: 250 });
        assert_eq!(Time::at(moment("2026-12-31T23:59:50").unwrap() + 10, 0), Time { year: 2027, month: 1, day: 1, hour: 0, minute: 0, second: 0, milli: 0 });
        for none in ["", "today", "2026-12", "2026-13-1", "2026-0-1", "2026-12-32", "1969-12-31", "2026-12-31T24:00:00", "2026-12-31T12:00", "2026-12-31 12:00:00"] { assert_eq!(moment(none), None, "{none:?}"); }
    }

    /// New Year's board goes on counting in a window that is otherwise at rest: a frame each time the second is over; and
    /// once the year has begun it asks for none.
    #[test]
    fn the_board_counts_on_at_rest() {
        for (now, wait) in [(Time { year: 2026, month: 12, day: 31, hour: 23, minute: 59, second: 58, milli: 400 }, Some(600u64)), (Time { year: 2027, month: 1, day: 1, hour: 0, minute: 0, second: 0, milli: 0 }, None)] {
            NOW.set(Some(now));
            let ctx = Context::default();
            crate::motion::set_still(&ctx, true);
            let window = Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0));
            let wall = Rect::from_min_max(pos2(4.0, 520.0), pos2(250.0, 900.0));
            let add = |painter: &Painter| hall(painter, &Hall { window, top: window.x_range(), room: 60.0, stands: &[], wall: Some(wall), floor: true, foot: 12.0 });
            assert!(hangs(&ctx, &painted(&ctx, &moment_of(Celebration::NewYear, 1.0), window.size(), &add)).iter().any(|(part, _)| *part == "board"));
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(window), time: Some(1000.0), ..Default::default() }, |ui| add(ui.painter()));
            output.textures_delta.clear();
            let next = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            // (egui takes off what a frame takes.)
            match wait { Some(wait) => assert!((Duration::from_millis(wait - 40)..=Duration::from_millis(wait)).contains(&next), "{now:?}: {next:?}"), None => assert_eq!(next, Duration::MAX, "{now:?}") }
        }
        NOW.set(None);
    }

    #[test]
    fn seasonal_motion_freezes_when_reduced_or_unfocused() {
        for seasonal_theme in THEMES {
            let ctx = Context::default();
            let settings = Launcher { seasonal_theme, ..Default::default() };
            let draw = |time: f64, still: bool, reduced: bool| {
                crate::motion::set_still(&ctx, still);
                crate::motion::set_reduced(&ctx, reduced);
                let mut output = ctx.run_ui(egui::RawInput { time: Some(time), ..Default::default() }, |ui| begin(ui.ctx(), &settings, false));
                output.textures_delta.clear();
                frame(&ctx).elapsed
            };
            draw(0.0, false, false);
            let moving = draw(0.1, false, false);
            assert!(moving > 0.0);
            assert_eq!(draw(0.2, false, true), moving);
            assert_eq!(draw(4.0, true, false), moving);
            assert!((draw(100.0, false, false) - moving) <= 0.100001, "focus returns without a clock jump");
        }
    }

    /// A part is told of where it hangs: by its name, as large as what is to be seen of it, turned about as it is; not its
    /// shadow, nor its light, nor what is in the air; and nothing where the page shows none of it.
    #[test]
    fn what_hangs_is_told_by_its_place() {
        let ctx = Context::default();
        let hung = |angle: f32, clip: Rect| {
            let shapes = painted(&ctx, &moment_of(Celebration::Christmas, 1.0), vec2(800.0, 600.0), &|painter| {
                let Some(mut hung) = parts::Hung::new(painter.ctx(), Celebration::Christmas, 1.0) else { return };
                hung.placed("lamp_red", pos2(400.0, 300.0), angle, 1.0, 1.0, 1.0);
                hung.spot(pos2(100.0, 100.0), 12.0, Color32::WHITE);
                hung.done(&painter.with_clip_rect(clip));
            });
            hangs(&ctx, &shapes)
        };
        let whole = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let [(name, lamp)] = hung(0.0, whole)[..] else { panic!("one lamp") };
        assert_eq!(name, "lamp_red");
        // (It hangs from its socket: some 13 points down and 8 across.)
        assert!((6.0..=10.0).contains(&lamp.width()) && (12.0..=20.0).contains(&lamp.height()), "{lamp:?}");
        assert!((lamp.center().x - 400.0).abs() < 1.5 && (293.0..=299.5).contains(&lamp.min.y), "{lamp:?}");
        let [(_, turned)] = hung(std::f32::consts::FRAC_PI_2, whole)[..] else { panic!("one lamp") };
        assert!((turned.size() - vec2(lamp.height(), lamp.width())).length() < 1.0 && turned.max.x < 403.0, "{turned:?}");
        assert!(hung(0.0, whole.with_max_y(200.0)).is_empty());
    }

    /// The words of a page are told with what hangs over them, and those beside it are not.
    #[test]
    fn a_word_under_something_is_told() {
        let ctx = Context::default();
        let shapes = painted(&ctx, &moment_of(Celebration::Halloween, 1.0), vec2(800.0, 600.0), &|painter| {
            for (at, words) in [(pos2(380.0, 284.0), "UNDER"), (pos2(380.0, 340.0), "BESIDE")] {
                painter.text(at, egui::Align2::LEFT_TOP, words, egui::FontId::proportional(16.0), Color32::WHITE);
            }
            let Some(mut hung) = parts::Hung::new(painter.ctx(), Celebration::Halloween, 1.0) else { return };
            hung.put("pumpkin_c", pos2(400.0, 306.0), 1.0);
            hung.done(painter);
        });
        let over = over(&ctx, &shapes);
        assert!(over.len() == 1 && over[0].contains("pumpkin_c") && over[0].contains("\"UNDER\""), "{over:?}");
    }

    /// Out of season, and with the seasonal effects off, nothing of any of it is painted.
    #[test]
    fn out_of_season_nothing_hangs() {
        let ctx = Context::default();
        let window = Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0));
        let shapes = painted(&ctx, &Frame::default(), window.size(), &|painter| everything(painter, window));
        assert!(shapes.iter().all(|clipped| clipped.shape == Shape::Noop), "{} shapes", shapes.len());
        assert_eq!(sign(&ctx, window, true), None);
        let there = [Rect::from_min_size(pos2(10.0, 200.0), Vec2::splat(240.0)), Rect::from_min_size(pos2(1300.0, 200.0), Vec2::splat(240.0))];
        assert_eq!(signs(&ctx, there, Rect::from_min_max(pos2(240.0, 60.0), pos2(1310.0, 600.0))), there);
    }

    /// All that the launcher, the menus and the loading screens ask for, in a window.
    fn everything(painter: &Painter, window: Rect) {
        let row = |y: f32| Rect::from_min_size(window.min + vec2(260.0, y), vec2(300.0, 46.0));
        hall(painter, &Hall { window, top: window.x_range(), room: 40.0, stands: &[row(60.0)], wall: Some(Rect::from_min_max(pos2(4.0, 520.0), pos2(250.0, window.max.y))), floor: true, foot: 12.0 });
        background(painter, window);
        sky(painter, window, Rect::NOTHING);
        sides(painter, &Sides { window, size: 1.0, signs: Some([Rect::from_min_size(pos2(40.0, 200.0), Vec2::splat(230.0)), Rect::from_min_size(pos2(1330.0, 200.0), Vec2::splat(230.0))]), plate: Rect::from_min_max(pos2(280.0, 60.0), pos2(1320.0, 560.0)), stands: &[], foot: 16.0 });
        conduits(painter, 1.0, &[Ledge { across: egui::Rangef::new(0.0, 240.0), y: 420.0, below: 60.0 }, Ledge { across: egui::Rangef::new(570.0, 640.0), y: 720.0, below: 20.0 }], &[(pos2(240.0, 420.0), true)]);
        plate(painter, row(700.0));
        navigation(painter, row(120.0), 0);
        ledge(painter, row(800.0));
        frame_on(painter, Rect::from_min_max(pos2(600.0, 200.0), pos2(1200.0, 600.0)), 1.0, Room { below: 90.0, ..Default::default() });
        logo_flat(painter, Rect::from_min_size(pos2(20.0, 20.0), vec2(246.0, 98.0)));
        logo_great(painter, Rect::from_min_size(pos2(300.0, 60.0), vec2(990.0, 527.0)), 990.0, 1.0);
        logo(painter, Rect::from_min_size(pos2(700.0, 300.0), Vec2::splat(48.0)));
        rail(painter, row(850.0), None, 14.0, 20.0);
    }

    /// Whatever the season and the moment all of it is drawn anywhere on a screen, and is never more than so much; and what
    /// is in the air stays over the area it was asked for.
    #[test]
    fn a_seasons_work_is_bounded() {
        for celebration in parts::SEASONS {
            let ctx = Context::default();
            for elapsed in [0.0, 1.7, 13.0, 7200.0] {
                for quiet in [false, true] {
                    let at = Frame { quiet, ..moment_of(celebration, elapsed) };
                    let window = Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0));
                    let shapes = painted(&ctx, &at, window.size(), &|painter| everything(painter, window));
                    let corners: usize = shapes.iter().map(|clipped| if let Shape::Mesh(mesh) = &clipped.shape { mesh.vertices.len() } else { 0 }).sum();
                    assert!(shapes.len() > 8 && shapes.len() < 60 && corners < 24_000, "{celebration:?} at {elapsed}: {} shapes, {corners} corners", shapes.len());
                    for area in [window, Rect::from_min_size(pos2(1517.3, 33.1), vec2(60.0, 600.0)), Rect::from_min_size(pos2(-40.0, 890.0), vec2(30.0, 12.0)), Rect::from_min_size(pos2(0.0, 0.0), vec2(7680.0, 4320.0))] {
                        for shapes in [painted(&ctx, &at, window.size(), &|painter| background(painter, area)), painted(&ctx, &at, window.size(), &|painter| sky(painter, area, Rect::NOTHING))] {
                            let air = shapes.iter().filter(|clipped| clipped.shape != Shape::Noop).collect::<Vec<_>>();
                            assert!(air.len() <= 1 && air.iter().all(|clipped| area.contains_rect(clipped.clip_rect) || !clipped.clip_rect.is_positive()), "{celebration:?}, {area:?}");
                        }
                    }
                }
            }
            for nowhere in [Rect::NOTHING, Rect::EVERYTHING, Rect::from_min_size(pos2(f32::NAN, 0.0), vec2(10.0, 10.0))] {
                assert!(painted(&ctx, &moment_of(celebration, 1.0), vec2(800.0, 600.0), &|painter| background(painter, nowhere)).iter().all(|clipped| clipped.shape == Shape::Noop), "{nowhere:?}");
            }
        }
    }

    /// New Year's shells open beside the words down the sky's left side, in windows of all shapes; where there is not the
    /// room for them, and with reduced flashes, none goes up.
    #[test]
    fn nothing_goes_off_behind_the_words() {
        for (window, words, any) in [(vec2(1600.0, 900.0), vec2(500.0, 300.0), true), (vec2(1280.0, 720.0), vec2(435.0, 500.0), true), (vec2(1067.0, 600.0), vec2(362.0, 200.0), true), (vec2(3440.0, 1440.0), vec2(1100.0, 900.0), true), (vec2(600.0, 900.0), vec2(520.0, 300.0), false)] {
            let ctx = Context::default();
            let (whole, words) = (Rect::from_min_size(Pos2::ZERO, window), Rect::from_min_size(pos2(24.0, 24.0), words));
            let lights = |elapsed: f64, quiet: bool| {
                let shapes = painted(&ctx, &Frame { quiet, ..moment_of(Celebration::NewYear, elapsed) }, window, &|painter| sky(painter, whole, words));
                // (Light covers nothing: the foil in the air does.)
                shapes.into_iter().flat_map(|clipped| if let Shape::Mesh(mesh) = clipped.shape { std::sync::Arc::unwrap_or_clone(mesh).vertices } else { Vec::new() }).filter(|v| v.color.a() == 0 && v.color != Color32::TRANSPARENT).map(|v| v.pos).collect::<Vec<_>>()
            };
            let mut seen = 0;
            for step in 0..60 {
                let lights = lights(step as f64 * 0.37, false);
                seen += lights.len();
                assert!(lights.iter().all(|at| !words.contains(*at)), "{window:?}: light over the words");
            }
            assert_eq!(seen > 0, any, "{window:?}");
            assert!((0..20).all(|step| lights(step as f64 * 0.53, true).is_empty()), "a flash with reduced flashes");
        }
    }

    /// The launcher's wall in season: the lamps hang from the window's edge in the room there is for them, clear of every
    /// control that stands under it; what hangs on the wall and stands at its foot keeps to it; what lies along the window's
    /// foot is no higher than it may be but where the wall comes down to it.
    #[test]
    fn a_halls_dress_keeps_to_its_places() {
        for celebration in parts::SEASONS {
            let ctx = Context::default();
            for (window, wall, head, foot) in [(vec2(1010.0, 640.0), vec2(218.0, 120.0), 60.0, 9.0), (vec2(1120.0, 720.0), vec2(232.0, 210.0), 66.0, 11.0), (vec2(1600.0, 900.0), vec2(382.0, 330.0), 78.0, 15.0), (vec2(2560.0, 1440.0), vec2(382.0, 860.0), 78.0, 15.0)] {
                for floor in [false, true] {
                    let window = Rect::from_min_size(Pos2::ZERO, window);
                    let wall = Rect::from_min_size(pos2(4.0, window.max.y - wall.y - if floor { 0.0 } else { 90.0 }), wall);
                    let top = egui::Rangef::new(wall.max.x + 10.0, window.max.x);
                    let controls = [Rect::from_min_size(pos2(window.max.x - 700.0, 22.0), vec2(300.0, 38.0)), Rect::from_min_size(pos2(window.max.x - 380.0, 22.0), vec2(92.0, 38.0)), Rect::from_min_size(pos2(window.max.x - 270.0, 12.0), vec2(240.0, 54.0))];
                    let shapes = painted(&ctx, &moment_of(celebration, 3.0), window.size(), &|painter| hall(painter, &Hall { window, top, room: head, stands: &controls, wall: Some(wall), floor, foot }));
                    let hung = hangs(&ctx, &shapes);
                    let what = format!("{celebration:?} in {:?}, floor {floor}", window.size());
                    assert!(hung.iter().filter(|(part, _)| part.starts_with("lamp_")).count() > 4, "{what}: {hung:?}");
                    for control in controls { keeps_clear(&hung, control.expand(1.0)).unwrap_or_else(|wrong| panic!("{what}: {wrong}")); }
                    for (part, at) in &hung {
                        let along_the_top = part.starts_with("lamp_") || part.starts_with("pennant_") || part.starts_with("rags_");
                        // (What lies along the foot goes on under it; the snow is blown up against the wall.)
                        let along_the_foot = ["bank", "foil_", "leaves_"].iter().any(|lies| part.starts_with(lies)) && at.max.y >= window.max.y - 2.0;
                        let keeps = if along_the_top { at.max.y <= head + 0.5 && at.max.x >= top.min } else if along_the_foot { at.min.y >= window.max.y - foot - 1.5 || floor && celebration == Celebration::Christmas && at.min.x < wall.max.x && at.min.y >= window.max.y - 30.0 } else { wall.expand(1.0).contains_rect(*at) || part.starts_with("web_") && wall.expand(4.0).contains(at.left_top()) };
                        assert!(keeps, "{what}: {part} at {at:?}, the wall {wall:?}");
                    }
                    // The sign is in the wreath's middle, clear of its sprigs; or its place is the board's.
                    match (celebration, sign(&ctx, wall, floor)) {
                        (Celebration::Halloween, sign) => assert_eq!(sign, None),
                        (Celebration::NewYear, sign) => assert_eq!(sign.is_some(), hung.iter().any(|(part, _)| *part == "board"), "{what}: {sign:?}"),
                        (Celebration::Christmas, None) => assert!(!hung.iter().any(|(part, _)| *part == "wreath"), "{what}"),
                        (Celebration::Christmas, Some(sign)) => {
                            let wreath = hung.iter().find(|(part, _)| *part == "wreath").unwrap_or_else(|| panic!("{what}: no wreath")).1;
                            let sign = sign.expect("a sign in it");
                            assert!(wreath.shrink(0.1 * wreath.width()).contains_rect(sign) && (wreath.center().x - sign.center().x).abs() < 0.12 * wreath.width(), "{what}: {sign:?} in {wreath:?}");
                        }
                    }
                }
            }
        }
    }

    /// What lies on a button is on its upper rail, clear of its words: the pages' buttons, PLAY, the title's plates; and what
    /// lies on a frame is on its conduit, clear of what is in it.
    #[test]
    fn what_lies_on_steel_leaves_the_words_alone() {
        for celebration in parts::SEASONS {
            let ctx = Context::default();
            for (wide, high) in [(160.0, 30.0), (210.0, 34.0), (330.0, 42.0), (300.0, 58.0), (190.0, 46.0)] {
                for place in 0..12u32 {
                    let button = Rect::from_min_size(pos2(100.0, 200.0), vec2(wide, high));
                    // (Its words are in the middle half of it, the lower part of its rails' height.)
                    let words = Rect::from_center_size(button.center(), vec2(wide - 30.0, 0.52 * high));
                    for (what, add) in [("a page's button", &(|painter: &Painter| navigation(painter, button, place)) as &dyn Fn(&Painter)), ("PLAY", &|painter: &Painter| ledge(painter, button)), ("a plate", &|painter: &Painter| plate(painter, button.translate(vec2(97.0 * place as f32, 0.0))))] {
                        let words = if what == "a plate" { words.translate(vec2(97.0 * place as f32, 0.0)) } else { words };
                        let hung = hangs(&ctx, &painted(&ctx, &moment_of(celebration, 2.0), vec2(1600.0, 900.0), add));
                        // (The pumpkins on PLAY stand over its edge.)
                        keeps_clear(&hung, words).unwrap_or_else(|wrong| panic!("{celebration:?}, {what} {wide} by {high}, {place}: {wrong}"));
                    }
                }
            }
            for (weight, below) in [(0.62, 0.0), (0.74, 0.0), (1.0, 0.0), (1.0, 60.0), (0.86, 120.0)] {
                let path = Rect::from_min_size(pos2(120.0, 160.0), vec2(620.0, 330.0));
                let hung = hangs(&ctx, &painted(&ctx, &moment_of(celebration, 2.0), vec2(1600.0, 900.0), &|painter| frame_on(painter, path, weight, Room { below, ..Default::default() })));
                assert!(!hung.is_empty(), "{celebration:?} at {weight}");
                // (The caps on its corners' fittings are outside its glass.)
                let within = Rect::from_min_max(path.min + vec2(18.0, below + 7.0 * weight), path.max - Vec2::splat(18.0));
                let hung: Vec<_> = hung.into_iter().filter(|(part, _)| !part.starts_with("web_")).collect();
                keeps_clear(&hung, within).unwrap_or_else(|wrong| panic!("{celebration:?} at {weight}, {below} below: {wrong}"));
            }
        }
    }

    /// Where words stand over a frame's upper conduit nothing lies behind them, nor touches them; beside them it does as
    /// anywhere.
    #[test]
    fn nothing_lies_behind_words_over_a_frame() {
        let path = Rect::from_min_size(pos2(120.0, 160.0), vec2(900.0, 330.0));
        for celebration in parts::SEASONS {
            let ctx = Context::default();
            let dressed = |words: Rect| hangs(&ctx, &painted(&ctx, &moment_of(celebration, 2.0), vec2(1600.0, 900.0), &|painter| {
                frame_on(painter, path, 1.0, Room { words, below: 0.0 });
            }));
            let mut beside = 0;
            for at in [180.0, 330.0, 470.0, 640.0, 800.0] {
                let words = Rect::from_min_size(pos2(at, 146.0), vec2(140.0, 20.0));
                let hung = dressed(words);
                keeps_clear(&hung, words.expand2(vec2(3.0, 0.0))).unwrap_or_else(|wrong| panic!("{celebration:?}: {wrong}"));
                beside += usize::from(!hung.is_empty());
            }
            assert!(beside >= 3, "{celebration:?}: beside words in {beside} places of 5");
            // (There is something to keep clear of them: without words some of it lies in those places.)
            let row = Rect::from_min_max(pos2(180.0, 146.0), pos2(940.0, 166.0));
            assert!(keeps_clear(&dressed(Rect::NOTHING), row).is_err(), "{celebration:?}: nothing where words may stand");
        }
    }

    /// What [`over`] tells of: a part behind a word's letters, whatever thin shade lies between. Not one that something solid
    /// hides, as a dialog's glass the page behind it, nor one beside a letter that reaches lower than the others.
    #[test]
    fn what_is_told_to_lie_over_words() {
        let ctx = Context::default();
        let path = Rect::from_min_size(pos2(120.0, 160.0), vec2(900.0, 330.0));
        let font = || egui::FontId::proportional(20.0);
        let shapes = |between: &dyn Fn(&Painter), words: &str, at: Pos2| painted(&ctx, &moment_of(Celebration::Christmas, 2.0), vec2(1600.0, 900.0), &|painter| {
            frame_on(painter, path, 1.0, Room::default());
            between(painter);
            painter.text(at, egui::Align2::LEFT_CENTER, words, font(), egui::Color32::WHITE);
        });
        let hung = hangs(&ctx, &shapes(&|_| {}, "", Pos2::ZERO));
        let snow: Vec<_> = hung.iter().filter(|(part, _)| part.starts_with("snow_")).collect();
        assert!(!snow.is_empty(), "{hung:?}");
        for (part, place) in snow {
            let this = format!("{part} at {place:?} over ");
            let told = |between: &dyn Fn(&Painter), words: &str, at: Pos2| over(&ctx, &shapes(between, words, at)).iter().any(|told| told.starts_with(&this));
            let glass = place.expand2(vec2(400.0, 40.0));
            assert!(told(&|_| {}, "WORDS", place.left_center()), "{this}");
            assert!(told(&|painter| { painter.rect_filled(glass, 0.0, egui::Color32::from_black_alpha(200)); }, "WORDS", place.left_center()), "{this} a shade");
            assert!(told(&|painter| { painter.rect_filled(glass.translate(vec2(0.0, 45.0)), 0.0, theme::PANEL); }, "WORDS", place.left_center()), "{this} what is hidden below it");
            assert!(!told(&|painter| { painter.rect_filled(glass, 0.0, theme::PANEL); }, "WORDS", place.left_center()), "{this} behind a plain area");
            assert!(!told(&|painter| {
                let mut works = steel::Works::new(painter.ctx(), 1.0);
                works.glass(glass, theme::PANEL);
                painter.add(works.done());
            }, "WORDS", place.left_center()), "{this} behind a dialog's glass");
            // (Its row reaches down behind the snow, its letters over it do not.)
            let galley = ctx.fonts_mut(|fonts| fonts.layout_no_wrap("g    HHH".into(), font(), egui::Color32::WHITE));
            let row = &galley.rows[0].row;
            let ink = |k: usize| { let glyph = &row.glyphs[k]; Rect::from_min_size(glyph.pos + glyph.uv_rect.offset, glyph.uv_rect.size) };
            let at = pos2(place.min.x - ink(5).min.x, place.min.y - ink(5).max.y + 0.5 * galley.size().y);
            assert!(row.visuals.mesh_bounds.translate(vec2(at.x, at.y - 0.5 * galley.size().y)).intersect(*place).height() > 1.0);
            assert!(!told(&|_| {}, "g    HHH", at), "{this} beside a letter that hangs lower");
        }
    }

    /// The steel of a menu theme is of another make: nothing of ours lies on it nor hangs from it; the logo is dressed, and it
    /// snows before its wall, all the same.
    #[test]
    fn nothing_lies_on_a_themes_steel() {
        let ctx = Context::default();
        let window = Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0));
        let shapes = |themed: bool| painted(&ctx, &moment_of(Celebration::Christmas, 1.0), window.size(), &|painter| {
            let _up = themed.then(|| steel::tests::Up::new(&steel::tests::made_up("")));
            everything(painter, window);
        });
        assert!(hangs(&ctx, &shapes(false)).len() > 20);
        let themed = shapes(true);
        assert!(hangs(&ctx, &themed).iter().all(|(part, _)| *part == "hat"), "{:?}", hangs(&ctx, &themed));
        assert!(themed.iter().filter(|clipped| matches!(clipped.shape, Shape::Mesh(_))).count() >= 4);
    }

    /// What hangs where nothing did comes up within a moment: its parts are made a little after the wall is seen. Held still
    /// it is there at once, and another size of it takes its place without fading.
    #[test]
    fn what_hangs_comes_up_in_a_moment() {
        for still in [false, true] {
            let ctx = Context::default();
            crate::motion::set_reduced(&ctx, still);
            ctx.data_mut(|d| d.insert_temp(frame_id(), moment_of(Celebration::Christmas, 1.0)));
            let much = |time: f64, size: f32| {
                let mut output = ctx.run_ui(egui::RawInput { time: Some(time), ..Default::default() }, |ui| {
                    let Some(mut hung) = parts::Hung::new(ui.ctx(), Celebration::Christmas, size) else { return };
                    hung.put("hat", pos2(200.0, 200.0), 0.0);
                    hung.done(ui.painter());
                });
                output.textures_delta.clear();
                output.shapes.iter().find_map(|clipped| if let Shape::Mesh(mesh) = &clipped.shape { Some(mesh.vertices[0].color.a()) } else { None })
            };
            let until = Instant::now() + Duration::from_secs(60);
            assert_eq!(much(10.0, 1.0), None);
            while !idle(&ctx) {
                assert!(Instant::now() < until, "it never comes");
                std::thread::sleep(Duration::from_millis(2));
                much(10.0, 1.0);
            }
            let (first, half, all) = (much(10.0, 1.0).unwrap_or(0), much(10.15, 1.0).unwrap_or(0), much(10.4, 1.0).unwrap_or(0));
            if still { assert_eq!((first, half, all), (255, 255, 255)); } else { assert!(first < 20 && (60..200).contains(&half) && all == 255, "{first} {half} {all}"); }
            // (Another size: as it was until that has come, then that.)
            loop {
                assert_eq!(much(10.5, 1.3), Some(255));
                if idle(&ctx) { break; }
                std::thread::sleep(Duration::from_millis(2));
            }
            assert_eq!(much(10.5, 1.3), Some(255));
            // (And there it stays, though the clock begins anew and comes by that moment again.)
            for time in [0.0, 9.9, 10.0, 10.1] { assert_eq!((much(time, 1.0), much(time, 1.3)), (Some(255), Some(255)), "at {time}"); }
        }
    }

    #[test]
    fn each_season_has_its_own_notes() {
        let ctx = Context::default();
        let mut seen = Vec::new();
        for theme in THEMES {
            let settings = Launcher { seasonal_theme: theme, ..Default::default() };
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| begin(ui.ctx(), &settings, false));
            output.textures_delta.clear();
            let (label, _, notes) = notes(&ctx).expect("a season's notes");
            assert!(notes.len() >= 8 && !seen.contains(&label));
            seen.push(label);
        }
        let off = Launcher { seasonal_effects: false, ..Default::default() };
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| begin(ui.ctx(), &off, false));
        output.textures_delta.clear();
        assert!(notes(&ctx).is_none(), "out of season, or with the effects off, none");
    }

    /// With reduced flashes nothing goes off in New Year's sky, and the lamps burn steadily, in every season; without, there
    /// are shells, and the lamps flicker.
    #[test]
    fn with_reduced_flashes_nothing_flashes() {
        for seasonal_theme in THEMES {
            for reduced_flashes in [false, true] {
                let ctx = Context::default();
                let settings = Launcher { seasonal_theme, ..Default::default() };
                let window = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
                let mut time = 0.0;
                // (Light alone, which covers nothing: that of the sky, and that of the lamps on the cable.)
                let mut lights = |add: &dyn Fn(&Painter)| -> Vec<Color32> {
                    time += 0.09;
                    let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(window), time: Some(time), max_texture_side: Some(8192), ..Default::default() }, |ui| {
                        begin(ui.ctx(), &settings, reduced_flashes);
                        add(ui.painter());
                    });
                    output.textures_delta.clear();
                    output.shapes.into_iter().flat_map(|clipped| if let Shape::Mesh(mesh) = clipped.shape { std::sync::Arc::unwrap_or_clone(mesh).vertices } else { Vec::new() }).map(|v| v.color).collect()
                };
                let dressed = |painter: &Painter| hall(painter, &Hall { window, top: window.x_range(), room: 50.0, stands: &[], wall: None, floor: false, foot: 0.0 });
                let until = Instant::now() + Duration::from_secs(60);
                while { lights(&dressed); !idle(&ctx) } {
                    assert!(Instant::now() < until, "the lamps never come");
                    std::thread::sleep(Duration::from_millis(2));
                }
                for _ in 0..6 { lights(&dressed); }
                let burn: Vec<_> = (0..12).map(|_| lights(&dressed)).collect();
                assert_eq!(burn.windows(2).all(|two| two[0] == two[1]), reduced_flashes, "{seasonal_theme:?}: the lamps");
                let shells = (0..80).any(|_| lights(&|painter| sky(painter, window, Rect::NOTHING)).iter().any(|colour| colour.a() == 0 && *colour != Color32::TRANSPARENT));
                assert_eq!(shells, seasonal_theme == SeasonalTheme::NewYear && !reduced_flashes, "{seasonal_theme:?}: the sky");
            }
        }
    }

    #[test]
    fn new_year_reduced_flashes_keeps_firework_outlines_fixed() {
        let ctx = Context::default();
        let settings = Launcher { seasonal_theme: SeasonalTheme::NewYear, ..Default::default() };
        let draw = |time: f64, reduced_flashes: bool| {
            let mut output = ctx.run_ui(egui::RawInput { time: Some(time), ..Default::default() }, |ui| begin(ui.ctx(), &settings, reduced_flashes));
            output.textures_delta.clear();
            frame(&ctx)
        };
        draw(0.0, false);
        let moving = draw(0.1, false);
        assert!(moving.firework_elapsed > 0.0);
        let held = draw(0.2, true);
        assert_eq!(held.firework_elapsed, moving.firework_elapsed);
        assert!(held.elapsed > moving.elapsed, "the foil goes on falling while nothing goes off");
        assert_eq!(draw(2.0, true).firework_elapsed, moving.firework_elapsed);
        let resumed = draw(2.1, false);
        assert!(resumed.firework_elapsed > moving.firework_elapsed);
        assert!((resumed.firework_elapsed - moving.firework_elapsed) <= 0.100001);
    }
}
