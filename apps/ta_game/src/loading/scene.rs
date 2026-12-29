//! A battle's loading screen: its map on the war room's table (`ta_render::sand_table`), filling the
//! window. Started from a page that showed the table, the map lifts off that page and the page fades
//! away round it; the lamp goes down, a column of light stands where each player starts, and the
//! ground is lit from there as far as the loading has come (`steps.rs`). The battle loaded, the camera
//! falls to where the player begins and the battle comes up under the picture (`arrival.rs`): one shot,
//! whose time and camera are `flight.rs`'s, and whose words `ta_ui::loading::battle`'s.
//!
//! The picture is drawn once a frame into a texture of its own that the loading screen's interface
//! shows under the words. Without a table (the graphics card refuses one) a battle has the screen the
//! game's own start has.

use std::sync::Arc;

use anyhow::Result;
use egui::{Color32, Id, LayerId, Order, Rect, TextureId, pos2, vec2};
use ta_render::Camera;
use ta_render::sand_table::{self as table, COLUMN, Drawn, Fog, Gathering, Ground, Laid, Shot, Sight, Start};
use ta_render::util::{Target, srgb_to_linear};
use ta_ui::loading::battle::{BattleCard, Tag};
use ta_ui::motion::{clamp01, lerp, smooth};

use super::flight::{self, Flight, Moment};
use super::told::{Place, Told};
use crate::sand_table::TakenUp;

/// The room before the lamp is on the table: what the window has while there is no picture yet.
const DARK: Color32 = Color32::from_rgb(10, 9, 8);
/// How long the page takes to fade from round the map, what it had on the map to go, and a map with no
/// page to come from to come up out of the dark (seconds).
const PAGE: f32 = 0.34;
const MARKS: f32 = 0.16;
const DAWN: f32 = 0.30;
/// How long the battle's name waits for the page to go before it comes up (seconds).
const NAMED: f32 = 0.16;
/// The picture is drawn no wider than this (a 4K window's a little softer than its words: it moves,
/// and fades into the battle), nor than this on a graphics card in the processor.
const WIDEST: u32 = 2560;
const WIDEST_SHARED: u32 = 1280;
/// How high over its place a player's name stands (of the column's height).
const NAME: f32 = 0.52;

pub struct Scene {
    told: Told,
    table: TakenUp,
    flight: Flight,
    /// The scene's own clock, from its first frame, and when the map came on the table.
    clock: f32,
    came: Option<f32>,
    there: Option<There>,
    /// The picture, as the interface knows it.
    picture: Option<(TextureId, Target)>,
    page: Option<Page>,
    /// Where the page's table stood: its part of the window (0..1), and how it was seen.
    stood: Option<(Rect, crate::sand_table::Stood)>,
    /// The battle's own camera, once there is a battle.
    battle: Option<Camera>,
    plain: bool,
}

/// The map on the table, and what gathers on it.
struct There {
    ground: Arc<Ground>,
    laid: Laid,
    gathering: Gathering,
    places: Vec<Place>,
}

/// The last picture of the page a battle was started from, or of what the player leaves for the menus.
pub(super) struct Page {
    texture: wgpu::Texture,
    id: Option<TextureId>,
}

impl Page {
    /// The one [`copy`] took.
    pub(super) fn of(texture: wgpu::Texture) -> Page {
        Page { texture, id: None }
    }

    /// Has the interface know it.
    pub(super) fn known(&mut self, device: &wgpu::Device, interface: &mut egui_wgpu::Renderer) {
        let texture = &self.texture;
        self.id.get_or_insert_with(|| interface.register_native_texture(device, &texture.create_view(&Default::default()), wgpu::FilterMode::Linear));
    }

    pub(super) fn id(&self) -> Option<TextureId> {
        self.id
    }

    pub(super) fn forget(self, interface: &mut egui_wgpu::Renderer) {
        if let Some(id) = self.id {
            interface.free_texture(&id);
        }
    }
}

/// How large the picture of a window of `size` pixels is drawn.
pub(super) fn pixels(size: (u32, u32), shared: bool) -> (u32, u32) {
    let widest = if shared { WIDEST_SHARED } else { WIDEST };
    let share = (widest as f32 / size.0.max(1) as f32).min(1.0);
    ((size.0 as f32 * share).round().max(1.0) as u32, (size.1 as f32 * share).round().max(1.0) as u32)
}

impl Scene {
    /// The scene for the battle `told` of, on the table `taken` up from the page it was started from;
    /// `page` that page's last picture ([`copy`]) and `window` its size in points. `plain`: with
    /// reduced motion the map is simply there, and nothing flies.
    pub fn new(told: Told, taken: TakenUp, page: Option<wgpu::Texture>, window: egui::Vec2, plain: bool) -> Scene {
        let part = |r: Rect| Rect::from_min_size(pos2(r.min.x / window.x, r.min.y / window.y), r.size() / window);
        let stood = taken.from.filter(|_| !plain && window.x > 0.0 && window.y > 0.0).map(|s| (part(s.rect), s));
        Scene {
            told,
            table: taken,
            flight: Flight::new(plain),
            clock: 0.0,
            came: None,
            there: None,
            picture: None,
            page: page.filter(|_| !plain).map(Page::of),
            stood,
            battle: None,
            plain,
        }
    }

    pub fn card(&self) -> &BattleCard {
        &self.told.card
    }

    /// Whose side it is dressed in, in a menu theme ([`Told::side`]).
    pub fn side(&self) -> Option<&str> {
        self.told.side.as_deref()
    }

    /// The ground on the table, once it is there, and who starts where on it.
    pub fn land(&self) -> Option<(&Ground, &[Place])> {
        self.there.as_ref().map(|there| (&*there.ground, &there.places[..]))
    }

    /// `dt` seconds on: the work has come so far (0..1); `battle`: its camera, once it is loaded.
    pub fn step(&mut self, dt: f32, come: f32, battle: Option<&Camera>) {
        self.clock += dt.clamp(0.0, 0.1);
        if let Some(camera) = battle {
            self.battle = Some(camera.clone());
            // (Loaded before its map was even on the table: nothing to fall from.)
            if self.there.is_none() {
                self.flight.cut_short();
            }
        }
        if self.there.is_some() || battle.is_some() {
            self.flight.step(dt, come, battle.is_some());
        }
    }

    pub fn moment(&self) -> Moment {
        self.flight.moment()
    }

    /// How long the words over it have been coming up (seconds): they wait for the page to go.
    pub fn told_for(&self) -> f32 {
        (self.clock - if self.page_begins() { NAMED } else { 0.0 }).max(0.0)
    }

    fn page_begins(&self) -> bool {
        self.stood.is_some()
    }

    /// Its map is on the table, and drawn: there is something to see.
    pub fn is_there(&self) -> bool {
        self.there.is_some() && self.picture.is_some()
    }

    /// The player has seen enough of it ([`Flight::cut_short`]).
    pub fn cut_short(&mut self) {
        self.flight.cut_short();
    }

    /// Draws the map's picture for a window of `size` pixels, before the interface that shows it. An
    /// error where the table cannot be had (any more): the caller goes on without the scene.
    /// `shared`: the graphics card is part of the processor; `fog`: what the player's side sees of the
    /// battle, once there is one.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, ctx: &egui::Context, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, interface: &mut egui_wgpu::Renderer, size: (u32, u32), shared: bool, fog: Option<Fog<'_>>) -> Result<()> {
        if let Some(page) = &mut self.page {
            page.known(device, interface);
        }
        let moment = self.flight.moment();
        if self.page.is_some() && self.clock > PAGE && let Some(page) = self.page.take() {
            page.forget(interface);
        }
        if moment.over >= 1.0 {
            // (Nothing of it is seen any more: the memory its picture takes is the battle's.)
            if let Some((id, _)) = self.picture.take() {
                interface.free_texture(&id);
            }
            return Ok(());
        }
        let laid = self.table.laid.take();
        let Some((table, ground)) = self.table.there(ctx, device)? else {
            self.table.laid = laid;
            return Ok(());
        };
        if self.there.is_none() {
            let laid = laid.map_or_else(|| table.lay(device, queue, &ground), Ok)?;
            let places = self.told.places(whole_map(&ground));
            let starts: Vec<Start> = places.iter().map(start).collect();
            self.there = Some(There { gathering: Gathering::new(&ground, &starts), ground, laid, places });
            self.came = Some(self.clock);
        }
        let pixels = pixels(size, shared);
        if self.picture.as_ref().is_none_or(|(_, t)| (t.texture.width(), t.texture.height()) != pixels) {
            if let Some((id, _)) = self.picture.take() {
                interface.free_texture(&id);
            }
            let target = table::picture(device, pixels.0, pixels.1)?;
            self.picture = Some((interface.register_native_texture(device, &target.view, wgpu::FilterMode::Linear), target));
        }
        let (Some(there), Some((_, target))) = (&self.there, &self.picture) else { return Ok(()) };
        let sight = self.sight(there, &moment, (pixels.0 as f32, pixels.1 as f32));
        let mut gathering = there.gathering.clone();
        // (The front of the light running out over the ground is a flash to those who asked for fewer.)
        let wave = if ta_ui::motion::reduced_flashes(ctx) { 0.0 } else { moment.wave };
        (gathering.night, gathering.lit, gathering.wave) = (moment.night, moment.lit, wave);
        // (The columns are threads by the time the camera is down among them, and gone as it lands: who
        // stands there stands alone.)
        gathering.columns = moment.columns * (1.0 - moment.alone);
        let far = flight::hold(&there.ground, (pixels.0 as f32, pixels.1 as f32)).tall;
        gathering.thick = (sight.shot().tall / far.max(1e-3)).clamp(0.0, 1.0).powf(0.9);
        let to = self.battle.as_ref().filter(|_| moment.drawn_in > 0.0).map(|camera| there.ground.on_the_slab(camera.focus.x, camera.focus.z).0);
        gathering.fog = to.zip(fog).map(|(to, _)| Drawn { come: moment.drawn_in, to });
        let water = self.stood.map_or(0.0, |s| s.1.clock) + self.clock;
        // (Again for the table alone: what else of the scene it was drawn from is borrowed.)
        let Some((table, _)) = self.table.there(ctx, device)? else { return Ok(()) };
        if let (Some(there), Some(_), Some(fog)) = (&mut self.there, &gathering.fog, fog) {
            table.lay_fog(device, queue, &mut there.laid, fog)?;
        }
        let Some(there) = &self.there else { return Ok(()) };
        table.draw(device, queue, encoder, &there.laid, &sight, Some(&gathering), target, water, None)
    }

    /// What its interface knows its pictures by, for that to forget once the frame they were last in is drawn.
    pub fn known_by(self) -> Vec<TextureId> {
        self.picture.map(|(id, _)| id).into_iter().chain(self.page.and_then(|page| page.id())).collect()
    }

    /// The table as it is seen at `m`, in a picture `size` large.
    fn sight(&self, there: &There, m: &Moment, size: (f32, f32)) -> Sight {
        let hold = flight::hold(&there.ground, size);
        let held = if self.plain { hold } else { flight::drift(hold, self.flight.clock()) };
        let (from, risen) = match &self.stood {
            Some((part, s)) => (s.shot.within((part.min.x, part.min.y), (part.width(), part.height()), (1.0, 1.0)), s.rise),
            None => (flight::above(hold), 0.0),
        };
        let mut shot: Shot = from.toward(held, m.open);
        if m.drop > 0.0 && let Some(camera) = &self.battle {
            shot = flight::fall(shot, flight::battle(camera, &there.ground), m.drop);
        }
        Sight::through(&there.ground, shot, lerp(risen, 1.0, m.open), size)
    }

    /// How much of the map's picture has come up out of the dark (0..1).
    fn shown(&self) -> f32 {
        match (self.came, &self.picture) {
            // (Off a page it is there from the first.)
            (Some(came), Some(_)) if self.stood.is_none() && !self.plain => smooth((self.clock - came) / DAWN),
            (Some(_), Some(_)) => 1.0,
            _ => 0.0,
        }
    }

    /// The map's picture over the whole window, the page it came from fading away over it. (Under the
    /// words; [`Self::draw`] drew it before.)
    pub fn paint(&self, ctx: &egui::Context) {
        let screen = ctx.viewport_rect();
        let painter = ctx.layer_painter(LayerId::new(Order::Background, Id::new("loading_map")));
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let here = 1.0 - self.flight.moment().over;
        let shown = self.shown();
        if shown < 1.0 {
            painter.rect_filled(screen, 0.0, DARK.gamma_multiply(here));
        }
        if let Some((id, _)) = &self.picture {
            painter.image(*id, screen, whole, Color32::WHITE.gamma_multiply(here * shown));
        }
        let Some(id) = self.page.as_ref().and_then(Page::id) else { return };
        let going = |long: f32| Color32::WHITE.gamma_multiply(here * (1.0 - smooth(clamp01(self.clock / long))));
        let table = self.stood.map(|s| s.0.intersect(whole)).filter(|r| r.is_positive() && self.there.is_some());
        let Some(table) = table else {
            painter.image(id, screen, whole, going(PAGE));
            return;
        };
        // (What the page had on the map goes first; the page round it after.)
        painter.image(id, part(screen, table), table, going(MARKS));
        for round in around(table) {
            painter.image(id, part(screen, round), round, going(PAGE));
        }
    }

    /// The players' names over their places, as the picture now has them on a `screen` (points); `parted`:
    /// how much of it is to be seen (0..1).
    pub fn tags(&self, screen: Rect, parted: f32) -> Vec<Tag> {
        let Some(there) = &self.there else { return Vec::new() };
        let m = self.flight.moment();
        let shown = m.columns * (1.0 - m.words) * self.shown() * parted;
        if shown <= 0.0 {
            return Vec::new();
        }
        let sight = self.sight(there, &m, (screen.width(), screen.height()));
        there
            .places
            .iter()
            .filter_map(|p| {
                let (colour, name) = p.whose.as_ref()?;
                let (x, y) = sight.ahead(p.at.0, p.at.1, COLUMN * NAME * m.columns)?;
                Some(Tag { at: screen.min + vec2(x, y), colour: *colour, name: name.clone(), shown })
            })
            .collect()
    }
}

/// The whole map's size in pixels: the ground a table shows is a minimap's window of it.
fn whole_map(ground: &Ground) -> (i64, i64) {
    let cell = ta_formats::tnt::CELL_SIZE as i64;
    let (w, h) = ground.shape.area;
    (w.round() as i64 + 2 * cell, h.round() as i64 + 8 * cell)
}

/// Somebody's start as the table shows it: the player's own brightest, one that may be anybody's a
/// pale light.
fn start(place: &Place) -> Start {
    let linear = |c: Color32| [c.r(), c.g(), c.b()].map(|v| srgb_to_linear(v as f32 / 255.0));
    match &place.whose {
        Some((colour, _)) => Start { at: place.at, colour: linear(*colour), bright: if place.own { 1.35 } else { 1.0 } },
        None => Start { at: place.at, colour: [0.62, 0.70, 0.80], bright: 0.42 },
    }
}

/// The part of `screen` that `part` (0..1 across and down) is.
fn part(screen: Rect, part: Rect) -> Rect {
    Rect::from_min_max(screen.lerp_inside(part.min.to_vec2()), screen.lerp_inside(part.max.to_vec2()))
}

/// The four parts of a page (0..1) round `table`.
fn around(table: Rect) -> [Rect; 4] {
    let (a, b) = (table.min, table.max);
    [
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, a.y)),
        Rect::from_min_max(pos2(0.0, b.y), pos2(1.0, 1.0)),
        Rect::from_min_max(pos2(0.0, a.y), pos2(a.x, b.y)),
        Rect::from_min_max(pos2(b.x, a.y), pos2(1.0, b.y)),
    ]
}

/// A copy of the frame `encoder` has drawn into `view`, for the scene to begin on: the page as it
/// last was. None where its texture cannot be copied, or the card has no room for it.
pub fn copy(device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) -> Option<wgpu::Texture> {
    let from = view.texture();
    if !from.usage().contains(wgpu::TextureUsages::COPY_SRC) {
        return None;
    }
    let copy = table::checked(device, "the page's last picture", || device.create_texture(&wgpu::TextureDescriptor {
        label: Some("the page's last picture"),
        size: from.size(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        // (As its bytes are, encoded for the display: the interface that shows it wants them so.)
        format: from.format().remove_srgb_suffix(),
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    }));
    let copy = copy.inspect_err(|e| log::warn!("{e:#}")).ok()?;
    encoder.copy_texture_to_texture(from.as_image_copy(), copy.as_image_copy(), from.size());
    Some(copy)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The page is covered once and whole: its table's part and the four round it, none over another.
    #[test]
    fn the_page_goes_in_parts_that_cover_it_once() {
        for table in [Rect::from_min_max(pos2(0.3, 0.2), pos2(0.7, 0.9)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 0.5))] {
            let parts: Vec<Rect> = around(table).into_iter().chain([table]).collect();
            for y in 0..50 {
                for x in 0..50 {
                    let p = pos2((x as f32 + 0.5) / 50.0, (y as f32 + 0.5) / 50.0);
                    let over = parts.iter().filter(|r| r.is_positive() && r.contains(p)).count();
                    assert_eq!(over, 1, "{p:?} of {table:?}");
                }
            }
        }
    }

    /// A start that may be anybody's is told apart from a player's: paler and dimmer than any of
    /// theirs, the player's own the brightest.
    #[test]
    fn the_players_own_start_is_the_brightest() {
        let place = |whose: Option<Color32>, own| Place { at: (1.0, 2.0), whose: whose.map(|c| (c, "x".into())), own };
        let (own, other, unknown) = (start(&place(Some(Color32::RED), true)), start(&place(Some(Color32::BLUE), false)), start(&place(None, false)));
        assert!(own.bright > other.bright && other.bright > unknown.bright);
    }
}
