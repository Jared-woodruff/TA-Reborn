//! The Play page's banner as a land in relief: the map of the player's last battle, or of the day, seen
//! from low over it at dusk, a column of light standing at each start (`crate::relief` draws it, on the
//! graphics card), turning slowly to either side. It is shown as the player has the game show its battles
//! (`relief::Way`): with TA's camera the view climbs until it looks straight down, with TA's worlds the land
//! sinks flat under it, as it was painted, with TA's light day comes over it; and all of it back again. PLAY
//! brings the night down on it, and the armies' light goes out over it from their columns while the game starts.
//!
//! The first of its pictures takes a moment, so the last start's is kept on disk and shown at once; the
//! live one takes over where that left off. A map not seen here before rises out of its flat picture.
//! On a graphics card too slow for it the land stands still (`relief::Pace`); where there can be no reliefs
//! (`Reliefs::refused`) the banner has a flat picture, as it always had.

use std::time::Duration;

use egui::{Color32, Context, Mesh, Rect, Shape, TextureHandle, Vec2, pos2, vec2};
use ta_ui::motion;

use crate::app::LauncherApp;
use crate::relief::{Look, Place, Source, View, War, Way};

/// The hour the banner's land lies in: the columns glow, and the land still has its colours.
const DUSK: f32 = Look::STANDING.war.night;
/// How long a new land takes to rise, and a live picture to take over from the one kept (seconds).
const RISE: f32 = 1.3;
const HAND_OVER: f32 = 0.35;
/// How long the view takes to climb from low over the land to straight above it, or back, and the land to sink flat or rise
/// again (seconds).
const CLIMBS: f32 = 1.5;
/// How long a banner stands as it is before its picture is kept for the next start (seconds).
const SETTLED: f64 = 2.5;
/// The water's clock as the land first shows (seconds).
const WATER: f32 = Look::STANDING.time;
/// How long the armies' light takes to go out over the land as the game starts, when the wave that crosses
/// it then sets out, and how long that takes (seconds): all of it over with the launch.
const GOES_OUT: f32 = 1.2;
const CRESTS: f32 = 1.1;
const CROSSES: f32 = 0.65;
/// How dark the shade is that the banner's words stand on: white behind it is dark enough for them.
const SHADE: f32 = 0.72;

/// How the banner's land stands.
#[derive(Default)]
pub(crate) struct Land {
    /// Its map, and the ambient clock's time when it first showed.
    map: String,
    from: Option<f64>,
    /// How far it has drifted since (seconds), as it was last drawn.
    drift: f64,
    /// It took over from a picture kept: it does not rise.
    stood: bool,
    /// Its light, and how it is seen: as the launch and what comes after have brought it, and the player's choices.
    light: Option<Light>,
    /// The size it is kept at and the way it is shown, since when (egui's time), and whether that has been done.
    size: (([usize; 2], Way), f64, bool),
    /// Not seen before then (egui's time): the page with no game found came down on it.
    not_before: f64,
    /// The banner, most of it, is in sight: it tells of a launch itself.
    pub(super) in_sight: bool,
    /// The battles a press away on it: YOUR BATTLES, below, has the others.
    pub(super) ways: Vec<super::play::BattleWay>,
}

/// The light on the land, how far the camera has gone in to it, how far it has climbed to straight above it, and how far
/// the land has sunk flat under it (each 0..1).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Light {
    night: f32,
    lit: f32,
    wave: f32,
    near: f32,
    above: f32,
    sunk: f32,
}

impl Light {
    /// As the armies stand by, on a land shown this `way`.
    fn standing(way: Way) -> Light {
        let whole = |on: bool| if on { 1.0 } else { 0.0 };
        Light { night: if way.day { 0.0 } else { DUSK }, lit: 0.0, wave: 0.0, near: 0.0, above: whole(way.above), sunk: whole(way.flat()) }
    }

    /// Once they are away.
    fn away(way: Way) -> Light {
        Light { night: 1.0, lit: 1.0, ..Light::standing(way) }
    }

    /// `dt` seconds on, on a land shown this `way`: a launch `launched` seconds under way, or with none going back to
    /// [`Light::standing`].
    fn step(self, dt: f32, launched: Option<f32>, way: Way) -> Light {
        let to = |from: f32, target: f32, a_second: f32| from + (target - from).clamp(-a_second * dt, a_second * dt);
        let rest = Light::standing(way);
        let (above, sunk) = (to(self.above, rest.above, 1.0 / CLIMBS), to(self.sunk, rest.sunk, 1.0 / CLIMBS));
        match launched {
            // (From wherever the last one left it.)
            Some(t) => Light {
                night: to(self.night, 1.0, (1.0 - rest.night) / 0.45),
                lit: self.lit.max(motion::smooth(t / GOES_OUT)),
                wave: motion::clamp01((t - CRESTS) / CROSSES),
                near: self.near.max(motion::in_out_cubic(motion::clamp01(t / (CRESTS + CROSSES)))),
                above,
                sunk,
            },
            None => Light {
                night: to(self.night, rest.night, (1.0 - DUSK) / 0.9),
                lit: to(self.lit, 0.0, 1.0 / 0.9),
                wave: 0.0,
                near: to(self.near, 0.0, 1.0 / 1.6),
                above,
                sunk,
            },
        }
    }

    /// The war on the land in it. (By day no column of light stands at a start: they come with the dusk.)
    fn war(self) -> War {
        War { night: self.night, columns: motion::clamp01(self.night / DUSK), lit: self.lit, wave: self.wave }
    }

    /// How far the land stands out of its flat picture: it sinks once the view is on its way up.
    fn rise(self) -> f32 {
        1.0 - motion::smooth(motion::clamp01((self.sunk - 0.15) / 0.75))
    }
}

/// The banner's land as it is now.
pub(super) struct Scene {
    /// The picture kept, under the live one while that comes in.
    under: Option<TextureHandle>,
    /// The live one, and how far it has come in.
    live: Option<(TextureHandle, f32)>,
}

impl Scene {
    /// Whether what is behind it still shows: the map's flat picture.
    pub(super) fn thin(&self) -> bool {
        self.under.is_none() && self.live.as_ref().is_none_or(|(_, come)| *come < 1.0)
    }

    pub(super) fn paint(&self, painter: &egui::Painter, rect: Rect) {
        if let Some(under) = &self.under {
            // (Of another window's shape, it is cut to this one's.)
            painter.image(under.id(), rect, super::deck::window(under.size_vec2(), rect, 1.0, Vec2::ZERO), Color32::WHITE);
        }
        if let Some((live, come)) = &self.live {
            // (While the game runs the last one stays, whatever the window's shape since.)
            painter.image(live.id(), rect, super::deck::window(live.size_vec2(), rect, 1.0, Vec2::ZERO), Color32::WHITE.gamma_multiply(*come));
        }
    }
}

/// What the battle on the banner's land is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stage {
    /// The armies stand by.
    Standing,
    /// The game is starting.
    Deploying,
    /// It is running.
    Away,
}

impl LauncherApp {
    /// Whether the banner is a land in relief (or is about to be), not a flat picture.
    pub(super) fn has_land(&self) -> bool {
        self.hero.shown.is_some() && !self.reliefs.failed(Place::Banner)
    }

    /// Whether the banner's land is there, or there will be none: for captures, as it was asked for, and
    /// films, where it goes on drifting.
    pub(crate) fn land_ready(&self) -> bool {
        !self.has_land() || self.reliefs.last(Place::Banner).is_some() && (self.capture.is_none() || self.reliefs.idle())
    }

    /// Whether the banner tells of the game starting itself: most of it is in sight, on its land.
    pub(crate) fn land_tells(&self) -> bool {
        self.land.in_sight && self.has_land()
    }

    pub(super) fn stage(&self) -> Stage {
        if self.launching.is_some() { Stage::Deploying } else if self.game_running() { Stage::Away } else { Stage::Standing }
    }

    /// The banner's land in `inside`, `time` into the ambient clock; none while there is no map to show, or
    /// it can only be shown flat. `held`: a capture's, the same each time. `rests`: nothing of it is seen now
    /// (it is drawn once as it stands, so that it is there when it is).
    pub(super) fn land_scene(&mut self, ui: &egui::Ui, inside: Rect, time: f64, held: bool, rests: bool) -> Option<Scene> {
        if !self.has_land() {
            return None;
        }
        let (ctx, stage) = (ui.ctx().clone(), self.stage());
        let now = ctx.input(|i| i.time);
        let still = motion::reduced(&ctx);
        // (Too much for the card, it stands as it is, and in the light of a launch at once.)
        let pace = self.reliefs.pace(Place::Banner);
        let stands = rests || pace.stands();
        let moving = !still && !held && !stands;
        let source = self.land_source()?;
        let shown = self.hero.shown.as_ref()?;
        let way = Way::of(&self.config);
        // (One kept as it was shown another way is none of it now.)
        let under = shown.kept.as_ref().filter(|(_, of)| *of == way).map(|(kept, _)| kept.clone());
        if self.land.map != shown.map {
            self.land = Land { map: shown.map.clone(), stood: under.is_some(), ..Land::default() };
        }
        self.land.in_sight = ui.clip_rect().intersect(inside).height() > inside.height() * 0.6;
        let file = shown.keep.file(way);
        let size = crate::relief::pixels(inside.size(), ctx.pixels_per_point());
        if self.land.size.0 != (size, way) {
            self.land.size = ((size, way), now, under.as_ref().is_some_and(|kept| kept.size() == size));
        }

        // The light, until the armies are sent for the hour's of a land shown so; and how it is seen.
        let target = if stage == Stage::Standing { Light::standing(way) } else { Light::away(way) };
        let launched = self.launching.map(|since| (now - since) as f32);
        let light = match self.land.light {
            Some(light) if moving && stage != Stage::Away => light.step(ctx.input(|i| i.stable_dt).min(0.05), launched, way),
            _ => target,
        };
        // (A launch's light has all gone out while the game still loads: the land only drifts then, and
        // leaves the card to it.)
        let climbs = light.above != target.above || light.sunk != target.sunk;
        let brightens = moving && if stage == Stage::Deploying { climbs || launched.is_some_and(|t| t < CRESTS + CROSSES + 0.1) } else { light != target };
        self.land.light = Some(light);

        // (While the game runs the card is its own: the last picture stays.)
        let last = self.reliefs.last(Place::Banner).filter(|shown| shown.key == source.key);
        if stage == Stage::Away && !held {
            let live = last.map(|shown| (shown.texture, 1.0));
            return Some(Scene { under: under.filter(|_| live.is_none()), live });
        }
        let since = |length: f32| last.as_ref().map_or(0.0, |shown| if still || held { 1.0 } else { motion::progress(now, shown.since.max(self.land.not_before), length) });
        let risen = if self.land.stood || still || held || rests { 1.0 } else { motion::out_cubic(since(RISE)) };
        let come = if rests { 1.0 } else { motion::smooth(since(HAND_OVER)) };
        let moves = risen < 1.0 || come < 1.0 || brightens;
        // It drifts from where it was first seen, so that the live picture is at first the one kept; by
        // itself, a picture at a time as far apart as the card can well do. Standing still it stays where it
        // has come to, and would go on from there.
        if stands && !held {
            self.land.from = self.land.from.map(|_| time - self.land.drift);
        }
        self.land.drift = match (held, self.land.from) {
            (true, _) => time,
            (_, Some(from)) if !still => if moves || stands { time - from } else { ((time - from) * pace.rate()).floor() / pace.rate() },
            _ => 0.0,
        };
        let drift = self.land.drift as f32;
        let view = View::Low { drift, near: light.near, above: motion::in_out_cubic(light.above) };
        let look = Look { view, rise: risen * light.rise(), time: WATER + drift, war: light.war() };
        let drawn = self.reliefs.pixels(Place::Banner, inside.size(), ctx.pixels_per_point());
        let live = self.reliefs.show(&ctx, Place::Banner, &source, look, drawn, !moves && moving);
        if live.is_some() && self.land.from.is_none() {
            self.land.from = Some(time);
        }
        if live.is_some() && moves {
            ctx.request_repaint();
        }
        // It has stood as it is for a while: kept for the next start.
        if live.is_some() && !moves && !held && !self.land.size.2 {
            let left = SETTLED - (now - self.land.size.1);
            if left > 0.0 {
                ctx.request_repaint_after(Duration::from_secs_f64(left + 0.05));
            } else {
                self.land.size.2 = true;
                self.reliefs.keep(&source, way.standing(), size, file);
            }
        }
        Some(Scene { under: under.filter(|_| live.is_none() || come < 1.0), live: live.map(|shown| (shown.texture, come)) })
    }

    /// The banner's land read and drawn before it is seen, flat, for a banner `width` across: it rises as
    /// soon as the banner is there.
    pub(super) fn ready_the_land(&mut self, ctx: &Context, width: f32) {
        if !self.has_land() {
            return;
        }
        let (Some(source), Some(shown)) = (self.land_source(), self.hero.shown.as_ref()) else { return };
        let way = Way::of(&self.config);
        if self.land.map != shown.map {
            self.land = Land { map: shown.map.clone(), stood: shown.kept.as_ref().is_some_and(|(_, of)| *of == way), ..Land::default() };
        }
        let size = self.reliefs.pixels(Place::Banner, vec2(width, (ctx.content_rect().height() * 0.4).max(210.0)), ctx.pixels_per_point());
        let standing = way.standing();
        let look = Look { rise: if self.land.stood { standing.rise } else { 0.0 }, ..standing };
        self.reliefs.show(ctx, Place::Banner, &source, look, size, true);
    }

    /// The banner's land is seen from `now` on.
    pub(super) fn land_from(&mut self, now: f64) {
        self.land.not_before = now;
    }

    /// The land of the banner's map.
    fn land_source(&self) -> Option<Source> {
        self.detection.install()?;
        self.hero.shown.as_ref().map(|shown| shown.land.clone())
    }

    /// Lets the graphics card go while a game has it (each frame).
    pub(crate) fn rest_the_land(&mut self, ctx: &Context) {
        let (asked, away) = (egui::Id::new("launcher_land_rests"), self.stage() == Stage::Away);
        if away != ctx.data(|d| d.get_temp(asked).unwrap_or(false)) {
            ctx.data_mut(|d| d.insert_temp(asked, away));
            if away {
                self.reliefs.rest();
                self.stills.rest();
                self.mod_faces.borrow_mut().rest();
            }
        }
    }
}

/// The shade words stand on, over the picture in `rect`: whole behind `words` and from there
/// to the picture's left edge and its foot, easing to nothing above them and to their right.
pub(super) fn shade(rect: Rect, words: Rect) -> Shape {
    const STEPS: usize = 10;
    let whole = Rect::from_min_max(pos2(rect.min.x, (words.min.y - 8.0).max(rect.min.y)), pos2((words.max.x + 8.0).min(rect.max.x), rect.max.y));
    let feather = vec2((rect.width() * 0.17).clamp(90.0, 280.0), (rect.height() * 0.34).clamp(50.0, 150.0));
    let steps = |k: usize| k as f32 / STEPS as f32;
    let mut across: Vec<f32> = std::iter::once(rect.min.x).chain((0..=STEPS).map(|k| whole.max.x + feather.x * steps(k))).filter(|&x| x < rect.max.x).collect();
    across.push(rect.max.x);
    let mut down: Vec<f32> = (0..=STEPS).map(|k| whole.min.y - feather.y * (1.0 - steps(k))).filter(|&y| y > rect.min.y).collect();
    down.insert(0, rect.min.y);
    down.push(rect.max.y);
    let mut mesh = Mesh::default();
    for &y in &down {
        for &x in &across {
            let off = vec2((x - whole.max.x).max(0.0) / feather.x, (whole.min.y - y).max(0.0) / feather.y).length().min(1.0);
            mesh.colored_vertex(pos2(x, y), shaded(motion::smooth(1.0 - off)));
        }
    }
    let row = across.len() as u32;
    for y in 0..down.len() as u32 - 1 {
        for x in 0..row - 1 {
            let a = y * row + x;
            mesh.add_triangle(a, a + 1, a + row);
            mesh.add_triangle(a + 1, a + row + 1, a + row);
        }
    }
    Shape::mesh(mesh)
}

fn shaded(share: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(4, 5, 8, (255.0 * SHADE * share).round() as u8)
}

/// The brightest a place behind the words is, whatever the picture.
#[cfg(test)]
fn brightest_behind_words() -> Color32 {
    let [r, g, b, a] = shaded(1.0).to_array();
    let over = |c: u8| c.saturating_add(255 - a);
    Color32::from_rgb(over(r), over(g), over(b))
}

#[cfg(test)]
mod tests {
    use egui::Pos2;

    use super::*;
    use crate::theme::*;

    /// Whatever the land behind them, snow or a column of light, the banner's words read: over pure
    /// white under the shade.
    #[test]
    fn the_words_read_over_every_land() {
        let behind = brightest_behind_words();
        for (name, ink) in [("text", TEXT), ("bright", TEXT_BRIGHT)] {
            assert!(ta_ui::theme::contrast(ink, behind) >= 4.5, "{name}: {}", ta_ui::theme::contrast(ink, behind));
        }
    }

    /// TA's way of showing a battlefield, TA Reborn's, and two mixtures.
    const WAYS: [Way; 4] = [
        Way { above: false, painted: false, day: false },
        Way { above: true, painted: true, day: true },
        Way { above: true, painted: false, day: false },
        Way { above: false, painted: true, day: true },
    ];

    /// A launch brings the night down, lets the armies' light out from their columns and sends the wave across
    /// at the end of it, none of it ever going back; once the game is over the light goes and the hour the land
    /// is shown in is there again.
    #[test]
    fn a_launch_is_lit_from_dusk_to_the_wave() {
        const DT: f32 = 1.0 / 60.0;
        for way in WAYS {
            let mut light = Light::standing(way);
            for k in 0..=((CRESTS + CROSSES) / DT) as usize + 6 {
                let next = light.step(DT, Some(k as f32 * DT), way);
                assert!(next.night >= light.night && next.lit >= light.lit && next.wave >= light.wave && next.near >= light.near, "{k}: {light:?} {next:?}");
                assert!(next.wave == 0.0 || next.lit > 0.9 && next.war().columns == 1.0, "the wave sets out once the light is there: {next:?}");
                assert_eq!((next.above, next.sunk), (light.above, light.sunk), "seen as it was");
                light = next;
            }
            assert_eq!(light, Light { wave: 1.0, near: 1.0, ..Light::away(way) });
            // (Back from the game: from where the launch left it, or from the light as it stands while one runs.)
            for mut light in [light, Light::away(way)] {
                for _ in 0..240 {
                    light = light.step(DT, None, way);
                }
                assert_eq!(light, Light::standing(way));
            }
        }
    }

    /// Another way of showing it chosen, the land goes over to that without a step, in a second and a half, and stands then
    /// as one that was shown so from the first: what the next start is shown at once.
    #[test]
    fn a_land_goes_over_to_another_way_of_showing_it() {
        const DT: f32 = 1.0 / 60.0;
        for (from, to) in WAYS.iter().flat_map(|from| WAYS.map(|to| (*from, to))) {
            let mut light = Light::standing(from);
            for _ in 0..(CLIMBS / DT) as usize + 2 {
                let next = light.step(DT, None, to);
                assert!((next.rise() - light.rise()).abs() < 0.04 && (next.night - light.night).abs() < 0.02, "{from:?} to {to:?}: {light:?} {next:?}");
                light = next;
            }
            let (stands, look) = (Light::standing(to), to.standing());
            assert_eq!(light, stands, "{from:?} to {to:?}");
            assert_eq!((stands.war(), stands.rise()), (look.war, look.rise), "{to:?}");
            assert_eq!(look.view, View::Low { drift: 0.0, near: 0.0, above: stands.above });
        }
    }

    /// The shade is whole behind the words and to the corner beside them, eases off without a step, and
    /// leaves the far side of the picture as it is.
    #[test]
    fn the_shade_eases_off_round_the_words() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(840.0, 320.0));
        let words = Rect::from_min_size(pos2(36.0, 200.0), vec2(420.0, 110.0));
        let Shape::Mesh(mesh) = shade(rect, words) else { panic!("a mesh") };
        let alpha = |at: Pos2| mesh.vertices.iter().min_by(|a, b| a.pos.distance(at).total_cmp(&b.pos.distance(at))).map(|v| v.color.a()).unwrap();
        let whole = (255.0 * SHADE) as u8;
        assert!(alpha(rect.left_bottom()) >= whole && alpha(words.right_bottom()) >= whole);
        assert_eq!((alpha(rect.right_top()), alpha(rect.right_bottom())), (0, 0));
        // (Each vertex next to one not far from it.)
        let row = mesh.vertices.iter().filter(|v| v.pos.y == rect.min.y).count();
        for (k, v) in mesh.vertices.iter().enumerate() {
            if (k + 1) % row != 0 && mesh.vertices[k + 1].pos.x - v.pos.x < 40.0 {
                assert!(v.color.a().abs_diff(mesh.vertices[k + 1].color.a()) < 32, "{k}");
            }
        }
        assert!(mesh.vertices.iter().all(|v| rect.expand(0.5).contains(v.pos)));
    }
}
