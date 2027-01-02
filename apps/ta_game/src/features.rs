//! Map feature visuals: GAF sprites (trees, rocks, metal deposits), 3DO features (wrecks), and
//! up close TA Reborn's own 3D trees and rocks in place of the paintings (`ta_render::foliage`).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use glam::{Mat4, Vec2, Vec3};
use rayon::prelude::*;
use rustc_hash::FxHashMap;
use ta_data::feature::FeatureDef;
use ta_formats::gaf::{Gaf, GafFrame};
use ta_formats::image::Palette;
use ta_relief::looks::{Kind, building, kind_of};
pub(crate) use ta_relief::looks::{Painting, painted_lying};
use ta_render::foliage::{FoliageInstance, FoliageLibrary, FoliageModelId};
use ta_render::kept::{Features, HandOver, Kept, Painted, Stands};
pub(crate) use ta_render::kept::{FoliageView, clip_planes};

use crate::feature_strokes::{Junction, Stroke, Strokes, dist};
use ta_render::ore::{Deposit, Lode};
use ta_render::sprites::ReadyFrame;
use ta_render::{DrawInstance, ModelId, Renderer, SpriteId, SpriteInstance};
use ta_sim::{Feature, Sim};
use ta_vfs::Vfs;

use crate::scene::Ground;

/// How one feature type is drawn.
#[derive(Clone, Default)]
struct FeatureVisual {
    frames: Vec<SpriteId>,
    /// While on fire (TA's `seqnameburn`: the tree in flames).
    burn_frames: Vec<SpriteId>,
    shadow: Option<SpriteId>,
    /// Upright billboard (trees, spires) vs flat decal (metal deposits, craters).
    upright: bool,
    /// Upright to TA, but painted lying (cars, pipes, barriers, ruins; see
    /// `ta_render::sprites::painted_lying`): laid on the ground under the perspective camera.
    lies: bool,
    /// Sways in the wind (trees and bushes: upright and burnable).
    sways: bool,
    /// A metal deposit: which of the kinds the renderer was given its is (see ore.rs).
    lode: Option<u32>,
    translucent: bool,
    model: Option<ModelId>,
    /// A wreck drawn from its unit's own model with a surface of its own (a mod's: the Supreme
    /// Commander units'): drawn burnt out, its player's colour gone to soot, its lights dead (TA's
    /// wrecks are painted so already).
    burnt_out: bool,
    /// Positive gap under the rest mesh (some wrecks' root offsets leave them above zero).
    /// Removed only for a feature anchored on the ground; buried or elevated art stays so.
    ground_sink: f32,
    /// The 3D tree or rock standing in for the painting up close.
    stand_in: Option<StandIn>,
    /// The light it casts by night (TA Reborn's own lanterns, lit windows: `rebornlight`).
    light: Option<([f32; 3], f32, f32)>,
    /// It sends up fireworks by night (`rebornfireworks`).
    fireworks: bool,
    /// As it goes to pieces when it is shot, where TA paints its death.
    goes: Option<crate::effects::Goes>,
}

impl FeatureVisual {
    /// Whether there is anything to draw of it.
    fn is_drawn(&self) -> bool {
        self.model.is_some() || self.shadow.is_some() || self.stand_in.is_some() || !self.frames.is_empty()
    }

    /// Whether it shines or sends up fireworks by night.
    fn is_lit(&self) -> bool {
        self.light.is_some() || self.fireworks
    }
}

/// Whether a feature stands up from the ground (a tree, a rock: drawn upright), rather than lying
/// on it (a metal deposit, a crater, a ground plant).
fn upright(def: &FeatureDef) -> bool {
    def.height > 4.0 && !def.is_metal_deposit()
}

/// Whether an upright feature is rock (or what else stands there for good) painted with the ground
/// round it: units stand beside it, on what is painted lying (see `SpriteInstance::rock`).
pub(crate) fn is_rock(def: &FeatureDef) -> bool {
    upright(def) && def.blocking && !def.flamable
}

/// What stands on the map as a battle begins and marks the ground round it (`ta_render::Standing`): its trees,
/// a wood having a floor of its own, and its rocks, with stones of theirs lying about. `look` tells a feature
/// type's kind and how wide it is painted, if it is known. (A tree felled since leaves its floor.)
fn standing(sim: &Sim, look: impl Fn(usize) -> Option<(Kind, f32)>) -> ta_render::Standing {
    let mut out = ta_render::Standing::default();
    let mut known: HashMap<usize, Option<(Kind, f32)>> = HashMap::new();
    for f in &sim.features {
        let Some((kind, width)) = *known.entry(f.def).or_insert_with(|| look(f.def)) else { continue };
        let at = [f.pos.x.to_f32(), f.pos.z.to_f32(), 0.5 * width];
        match kind {
            Kind::Broadleaf | Kind::Conifer | Kind::JungleCanopy | Kind::JungleTall | Kind::Tuber | Kind::Tropical => out.trees.push(at),
            Kind::DeadBroadleaf | Kind::DeadConifer | Kind::DeadJungle | Kind::DeadTall | Kind::DeadTuber | Kind::DeadTropical => out.trees.push(at),
            Kind::Boulder | Kind::Spire | Kind::Pillar | Kind::Hoodoos | Kind::Shards => out.rocks.push(at),
            _ => {}
        }
    }
    out
}

/// A painted feature's frames made ready for the sprite atlas: its own, its burning's and its
/// shadow, placed in that order.
struct ReadySprites {
    frames: Vec<ReadyFrame>,
    burn: Vec<ReadyFrame>,
    shadow: Option<ReadyFrame>,
}

impl ReadySprites {
    fn of(def: &FeatureDef, gaf: &Gaf, palette: &Palette, calm: bool) -> ReadySprites {
        // Upright ones are alpha tested: outlined for smooth edges up close (and so are those
        // laid down). Flat ones fade at their edges into the ground, but for the plants (those
        // that burn: fronds, Mars plants), painted leaf by leaf. (Calmed as the atlas is told:
        // the paintings, not their flames, which burn for a moment.)
        let outlined = upright(def) && !def.anim_trans;
        let ready = |f: &GafFrame, calmed: bool| match (outlined, def.anim_trans) {
            (true, _) => ReadyFrame::outlined(f, palette, calmed),
            (false, false) => ReadyFrame::decal(f, palette, def.flamable),
            (false, true) => ReadyFrame::gaf(f, palette, false),
        };
        // (A frame at a time on every core: a tree's burning is dozens of them.)
        let frames = |name: &str, calmed: bool| -> Vec<ReadyFrame> { gaf.entry(name).map(|e| e.frames.par_iter().map(|f| ready(f, calmed)).collect()).unwrap_or_default() };
        ReadySprites {
            frames: frames(&def.seq_name, calm),
            burn: if def.seq_name_burn.is_empty() { Vec::new() } else { frames(&def.seq_name_burn, false) },
            shadow: if def.seq_name_shadow.is_empty() {
                None
            } else {
                gaf.entry(&def.seq_name_shadow).and_then(|e| e.frames.first()).map(|f| ReadyFrame::gaf(f, palette, true))
            },
        }
    }
}

/// A feature's model (`objects3d/<name>.3do`) as it is drawn: the ground plate its file left
/// unflagged left out, as TA's camera never saw it (from above, a black square at the wreck's
/// base), its pads (an air plant's runway) clear of the ground, and a wreck that stands drooped.
fn read_feature_model(vfs: &Vfs, name: &str) -> Option<ta_formats::model3do::Model3do> {
    let mut m = vfs.read_opt(&format!("objects3d/{name}.3do")).and_then(|b| ta_formats::model3do::Model3do::parse(&b).ok())?;
    ta_render::model::flag_ground_plates(&mut m);
    ta_render::model::lift_ground_pads(&mut m);
    crate::wreck_pose::droop(name, &mut m);
    Some(m)
}

/// How far a model whose geometry sits wholly above its origin must come down to meet the
/// ground. Follow the complete rest hierarchy and ignore selection plates: the Reaper wreck
/// has a low selection plate but its visible hull starts nine units above the origin.
fn model_ground_sink(rest: &[Mat4], surfaces: &[Option<std::sync::Arc<crate::scene::PieceSurface>>]) -> f32 {
    let mut bottom = f32::INFINITY;
    for (matrix, surface) in rest.iter().zip(surfaces) {
        if let Some(surface) = surface {
            for &point in &surface.points {
                bottom = bottom.min(matrix.transform_point3(point).y);
            }
        }
    }
    if bottom.is_finite() { bottom.max(0.0) } else { 0.0 }
}

fn grounded_model_y(y: f32, simulated: f32, drawn: f32, sink: f32) -> f32 {
    // A deliberately elevated feature (including anything afloat) keeps its anchor.
    if (y - simulated).abs() <= 1.0 { y + drawn - simulated - sink } else { y }
}

/// Where a feature's model stands (`p`) and how it is turned: by the feature's heading (TA's angle
/// units), as the scene turns a unit by its own (heading 0 facing +z, south; 16384 +x, east). A
/// wreck lies as its unit faced when it died; the map's own features, placed at 0, as they were
/// made. (Its footprint in the game stays square to the map, as TA's corpses' do.)
fn model_root(p: Vec3, heading: i32) -> Mat4 {
    Mat4::from_translation(p) * Mat4::from_rotation_y(heading as f32 * std::f32::consts::TAU / 65536.0)
}

/// A feature's 3D stand-in: the models it may be (one per instance, by its place), each
/// stretched to the painting's size, and the painting's colours (linear).
#[derive(Clone, Debug)]
struct StandIn {
    models: Vec<(FoliageModelId, [f32; 3])>,
    leaf: [f32; 3],
    bark: [f32; 3],
    /// Each model's height in the world (for the wind), and its greater size, height or width
    /// (for its size on the screen).
    heights: Vec<f32>,
    sizes: Vec<f32>,
    /// What it stands in for, which says how close it takes over: a plant on the ground (a bush, a
    /// fern) only as close as with medium effects (from further its few leaves would be flat green
    /// squares), a city's building from anywhere.
    stands: Stands,
    /// Lying on the ground, following its slope (a Mars plant's tendrils).
    lies: bool,
    /// Rock of some kind: set on the slope it stands on (each model's reach round its foot, see
    /// `rock_seat`).
    seated: bool,
    reaches: Vec<f32>,
    /// A building: how much ground it covers from its middle, east and south (see `building_seat`).
    plan: Option<[f32; 2]>,
    /// A plant: each one a little different (see `Variety`).
    varied: bool,
    /// A crystal's light within (linear), see `FoliageInstance::light`.
    light: [f32; 3],
    /// Its rock as dark as painted, not lifted towards the ground's light as dark rock otherwise
    /// is (an energy node's mound: TA painted it darker than the ground round it).
    dark: bool,
    /// A vehicle's: turned as painted (its front, the end its glass is at), and its foot this far
    /// (east, south) from the feature's place.
    yaw: Option<f32>,
    offset: [f32; 2],
    /// Laid along its painting's lines (pipework, a row of barriers): its models, in place of
    /// `models`' one.
    parts: Vec<Part>,
    /// How much snow lies on its leaves (TA Reborn's own snowy firs, see `own_stand_in`).
    snow: f32,
}

/// One model of a stand-in laid along its painting's lines (a length of pipe, a joint, a
/// barrier): where its middle lies from the feature's place (east, south), the way it runs (a
/// unit vector: its model's x is turned to it), how far it reaches either way of its middle along
/// that way (it is set on the ground at both ends: on a slope it follows it), and how it is
/// stretched.
#[derive(Clone, Debug)]
struct Part {
    model: FoliageModelId,
    at: [f32; 2],
    way: [f32; 2],
    reach: f32,
    scale: [f32; 3],
}

/// How much lower the trees stand than their paintings imply. Seen from TA's height a crown
/// hides most of its trunk, so a painted tree is some 110 units tall (three Commanders) with a
/// long bare trunk; from a unit's eyes that dwarfs the battle. At this they stand about twice a
/// Commander's height.
const TREE_HEIGHT: f32 = 0.72;

/// How far a model must be stretched (across, up, across) to stand where a painting `p` is drawn:
/// as wide as it, and, as TA's view would show it, as tall above its anchor.
fn fit(library: &FoliageLibrary, model: FoliageModelId, p: &Painting) -> [f32; 3] {
    let m = library.get(model);
    let across = (p.width / m.width.max(1.0)).clamp(0.3, 4.0);
    [across, fit_up(library, model, p, across), across]
}

/// How far a model `across` as wide must be stretched up to stand as tall above its anchor as
/// the painting `p`, as TA's view would show it.
fn fit_up(library: &FoliageLibrary, model: FoliageModelId, p: &Painting, across: f32) -> f32 {
    let m = library.get(model);
    let (mut lo, mut hi) = (across * 0.55, across * 1.9);
    for _ in 0..24 {
        let mid = (lo + hi) * 0.5;
        if m.ta_height(across, mid) < p.above {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) * 0.5
}

/// What keeps the features that stay as they are: the graphics card (in tests, a list of them).
pub(crate) trait Keeper {
    /// Whose it holds, and whether they lie on the ground as the perspective camera shows them; none: nobody's.
    fn holds(&self) -> Option<(u64, bool)>;
    fn take(&mut self, owner: u64, features: &Features, draped: bool);
    /// Something happened to a feature: it is shown no more, if it was.
    fn strike(&mut self, index: u32);
    /// They stand at another height.
    fn place(&mut self, features: &Features);
}

impl Keeper for Renderer {
    fn holds(&self) -> Option<(u64, bool)> {
        self.kept_features()
    }

    fn take(&mut self, owner: u64, features: &Features, draped: bool) {
        self.keep_features(owner, features, draped);
    }

    fn strike(&mut self, index: u32) {
        self.strike_feature(index);
    }

    fn place(&mut self, features: &Features) {
        self.place_features(features);
    }
}

pub struct FeatureView {
    visuals: FxHashMap<usize, FeatureVisual>,
    matrices: Vec<Vec<Mat4>>,
    decals: Vec<SpriteInstance>,
    billboards: Vec<SpriteInstance>,
    /// The features painted lying, laid on the ground (perspective camera).
    lying: Vec<SpriteInstance>,
    /// This frame's metal deposits as Reborn draws them (see ore.rs).
    deposits: Vec<Deposit>,
    /// The modern camera is on.
    pub modern: bool,
    /// The world is drawn as Reborn draws it (else as TA painted it).
    pub reborn: bool,
    /// Features made during the battle (wrecks, heaps, burnt trees) and when (game seconds):
    /// they come down glowing and cool to soot.
    born: rustc_hash::FxHashMap<usize, f32>,
    /// This frame's 3D trees and rocks: model, level of detail, instance.
    foliage: Vec<(FoliageModelId, f32, FoliageInstance)>,
    /// This frame's burning trees drawn in 3D: feature index and the middle of the crown.
    flames: Vec<(usize, Vec3)>,
    /// Each model's crown (centre and radius, in its own units).
    crowns: Vec<[f32; 4]>,
    /// The features it draws itself, frame by frame, in index order (see `keep`): wrecks (their
    /// models are the scene's), what burns, the metal deposits as Reborn draws them, what was made
    /// during the battle. The others lie on the graphics card.
    loose: Vec<u32>,
    /// How many of them the card could keep as well, had it them all handed over again.
    settled: usize,
    /// Those that shine or send up fireworks by night, in index order.
    lit: Vec<u32>,
    /// What tells its features on the card from another battle's.
    owner: u64,
    /// How the card was given them (`modern` and `reborn`), how many features there were and how
    /// many changes to them it has taken in since; none before the first time.
    kept: Option<((bool, bool), usize, u64)>,
    /// Highest loaded feature/model above the maximum 255-unit terrain, including plant
    /// variety. Used for reflection and shadow source selection, not just visible ground.
    source_height: f32,
}

/// Seconds a fresh wreck takes to cool from glowing embers to soot.
const COOLING: f32 = 24.0;

/// See `FeatureView::owner`.
static NEXT_OWNER: AtomicU64 = AtomicU64::new(1);

impl FeatureView {
    /// Loads sprites/models for every feature type present on the map.
    pub fn new(vfs: &Vfs, renderer: &mut Renderer, sim: &Sim) -> FeatureView {
        let started = std::time::Instant::now();
        let palette = &sim.data.palette;
        let mut visuals: FxHashMap<usize, FeatureVisual> = FxHashMap::default();
        let mut used: Vec<usize> = sim.features.iter().map(|f| f.def).collect();
        // Wrecks and heaps of every unit type, so deaths never need to load assets.
        for t in &sim.types.types {
            if let Some(c) = sim.data.feature_id(&t.def.corpse) {
                used.push(c);
                if let Some(h) = sim.data.feature_id(&sim.data.features[c].feature_dead) {
                    used.push(h);
                }
            }
        }
        // Everything those can turn into when destroyed or reclaimed (burnt trees, heaps,
        // reclaim smudges), so runtime-created features always have visuals.
        used.sort_unstable();
        used.dedup();
        let mut i = 0;
        while i < used.len() {
            let def = &sim.data.features[used[i]];
            for next in [&def.feature_dead, &def.feature_reclamate, &def.feature_burnt] {
                if let Some(n) = sim.data.feature_id(next) && !used.contains(&n) {
                    used.push(n);
                }
            }
            i += 1;
        }
        used.sort_unstable();
        used.dedup();
        let off = std::env::var("TA_FOLIAGE").is_ok_and(|v| v == "0");
        let mut paintings: HashMap<usize, Painting> = HashMap::new();
        let mut strokes: HashMap<usize, crate::feature_strokes::Strokes> = HashMap::new();
        let mut patches: HashMap<usize, Vec<crate::feature_strokes::Blob>> = HashMap::new();
        // (With HD surfaces the standing paintings' palette static is calmed, as the ground's.)
        renderer.sprites.atlas.calm_paintings = renderer.lighting.hd_surfaces > 0.0;
        // The wrecks and heaps the units leave (their `Corpse`, and its `featuredead`).
        let mut corpses: std::collections::HashSet<String> = sim.types.types.iter().map(|t| t.def.corpse.to_ascii_lowercase()).filter(|c| !c.is_empty()).collect();
        let heaps: Vec<String> = sim.data.features.iter().filter(|d| corpses.contains(&d.name.to_ascii_lowercase())).map(|d| d.feature_dead.to_ascii_lowercase()).filter(|h| !h.is_empty()).collect();
        corpses.extend(heaps);
        // The models of those drawn in 3D (the wrecks, mostly) and the paintings of the others,
        // made side by side, each on every core. (Neither waits on the other: the models' slowest
        // took as long as all the paintings.)
        let calm = renderer.sprites.atlas.calm_paintings;
        let models = renderer.models.as_mut();
        let used = &used;
        let (mut read, (gafs, mut ready, mut lodes)) = rayon::join(
            || {
                // The models not in the library yet read and built, then added in the loop below
                // one at a time in its order: the same models, under the same ids. (One with a
                // surface of its own goes its own way: `scene::add_model`.)
                let mut read: HashMap<String, ta_formats::model3do::Model3do> = HashMap::new();
                if let Some(models) = models {
                    let mut names: Vec<String> = used
                        .iter()
                        .map(|&def_id| sim.data.features[def_id].object.to_ascii_lowercase())
                        .filter(|name| !name.is_empty() && models.library.id(name).is_none())
                        .collect();
                    names.sort_unstable();
                    names.dedup();
                    read = names
                        .into_par_iter()
                        .filter(|name| !vfs.exists(&format!("objects3d/{name}.surface")))
                        .filter_map(|name| read_feature_model(vfs, &name).map(|m| (name, m)))
                        .collect();
                    let mut wanted: Vec<(&str, &ta_formats::model3do::Model3do)> = read.iter().map(|(name, m)| (name.as_str(), m)).collect();
                    wanted.sort_unstable_by_key(|&(name, _)| name);
                    models.library.prebuild(&wanted, &models.textures, palette);
                }
                read
            },
            || {
                // The animations of those painted read, and their frames made ready for the
                // sprite atlas, to be placed in the loop below one at a time in its order.
                let gafs: HashMap<String, Option<Gaf>> = {
                    let mut files: Vec<String> = used
                        .iter()
                        .map(|&def_id| &sim.data.features[def_id])
                        .filter(|def| def.object.is_empty() && !def.filename.is_empty())
                        .map(|def| def.filename.to_ascii_lowercase())
                        .collect();
                    files.sort_unstable();
                    files.dedup();
                    files
                        .into_par_iter()
                        .map(|file| {
                            let gaf = vfs.read_opt(&format!("anims/{file}.gaf")).and_then(|b| Gaf::parse(&b).ok());
                            (file, gaf)
                        })
                        .collect()
                };
                let ready: HashMap<usize, ReadySprites> = used
                    .par_iter()
                    .filter_map(|&def_id| {
                        let def = &sim.data.features[def_id];
                        let gaf = gafs.get(&def.filename.to_ascii_lowercase())?.as_ref()?;
                        def.object.is_empty().then(|| (def_id, ReadySprites::of(def, gaf, palette, calm)))
                    })
                    .collect();
                // The metal deposits grown from their paintings.
                let lodes: HashMap<usize, Lode> = used
                    .par_iter()
                    .filter(|&&def_id| sim.data.features[def_id].is_metal_deposit())
                    .filter_map(|&def_id| {
                        let def = &sim.data.features[def_id];
                        let frame = gafs.get(&def.filename.to_ascii_lowercase())?.as_ref()?.entry(&def.seq_name)?.frames.first()?;
                        Some((def_id, crate::ore::grown(frame, palette, &def.name)?))
                    })
                    .collect();
                (gafs, ready, lodes)
            },
        );
        let mut grown: Vec<Lode> = Vec::new();
        for &def_id in used {
            let def = &sim.data.features[def_id];
            let lode = lodes.remove(&def_id).map(|lode| {
                grown.push(lode);
                grown.len() as u32 - 1
            });
            let mut v = FeatureVisual {
                upright: upright(def),
                sways: upright(def) && def.flamable,
                lode,
                translucent: def.anim_trans,
                light: def.reborn_light,
                fireworks: def.reborn_fireworks,
                ..Default::default()
            };
            if !def.object.is_empty() {
                if let Some(models) = renderer.models.as_mut() {
                    let name = def.object.to_ascii_lowercase();
                    // (A model registered already, a unit's own as its wreck, is not read again.)
                    v.model = models.library.id(&name).or_else(|| {
                        read.remove(&name).or_else(|| read_feature_model(vfs, &name)).map(|m| crate::scene::add_model(models, &|p| vfs.read_opt(p), &name, &m, palette))
                    });
                    if let Some(id) = v.model {
                        let surfaces = crate::scene::PieceSurface::of_render(&models.library, id);
                        v.ground_sink = model_ground_sink(&models.library.info(id).rest_pose(), &surfaces);
                    }
                    // (Burnt out where its surface is drawn: one that does not fit its model leaves
                    // it in TA's colours, which are no paint of a unit's own to burn.)
                    v.burnt_out = v.model.is_some_and(|id| models.library.is_surfaced(id)) && corpses.contains(&def.name.to_ascii_lowercase());
                }
            } else if !def.filename.is_empty() {
                if let Some(gaf) = gafs.get(&def.filename.to_ascii_lowercase()).and_then(Option::as_ref) {
                    if let Some(sprites) = ready.remove(&def_id) {
                        let atlas = &mut renderer.sprites.atlas;
                        v.frames = sprites.frames.iter().filter_map(|f| atlas.add_ready(f)).collect();
                        v.burn_frames = sprites.burn.iter().filter_map(|f| atlas.add_ready(f)).collect();
                        v.shadow = sprites.shadow.as_ref().and_then(|f| atlas.add_ready(f));
                    }
                    if let Some(p) = gaf.entry(&def.seq_name).and_then(|e| e.frames.first()).and_then(|f| Painting::of(f, palette)) {
                        // (Painted lying, if no 3D stand-in takes its place up close.)
                        v.lies = v.upright && painted_lying(def, &p);
                        v.goes = crate::effects::Goes::of(def, &p);
                        if !off {
                            // (The lines of what is laid along them.)
                            if kind_of(def, &p, None).is_some_and(Kind::laid)
                                && let Some(f) = gaf.entry(&def.seq_name).and_then(|e| e.frames.first())
                            {
                                let (w, h, origin) = (f.image.width as usize, f.image.height as usize, [f.origin_x as f32, f.origin_y as f32]);
                                strokes.insert(def_id, crate::feature_strokes::trace(&f.image.opaque, w, h, origin));
                                // (A ruin's blocks and rubble's stones touch each other in the
                                // painting, their shaded sides between them: their lit tops,
                                // lighter than the painting's middling pixel, are each one.)
                                let lit = if kind_of(def, &p, None).is_some_and(|k| matches!(k, Kind::Ruin | Kind::Rubble)) {
                                    let light = |i: usize| {
                                        let c = palette.rgba(f.image.pixels[i]);
                                        c[0] as u32 * 54 + c[1] as u32 * 183 + c[2] as u32 * 19
                                    };
                                    let mut lights: Vec<u32> = (0..w * h).filter(|&i| f.image.opaque[i]).map(light).collect();
                                    lights.sort_unstable();
                                    let middle = lights.get(lights.len() / 2).copied().unwrap_or(0);
                                    (0..w * h).map(|i| f.image.opaque[i] && light(i) > middle).collect()
                                } else {
                                    f.image.opaque.clone()
                                };
                                patches.insert(def_id, crate::feature_strokes::blobs(&lit, w, h, origin, 5));
                            }
                            paintings.insert(def_id, p);
                        }
                    }
                }
            }
            visuals.insert(def_id, v);
        }
        if let Some(models) = renderer.models.as_mut() {
            models.library.forget_prebuilt();
        }
        // The 3D stand-ins: each kind by its painting, a burnt tree's by the tree that burns into
        // it.
        let mut stand_ins = 0;
        let mut burns_from: HashMap<usize, Kind> = HashMap::new();
        for (&id, p) in &paintings {
            let def = &sim.data.features[id];
            if let (Some(k), Some(burnt)) = (kind_of(def, p, None), sim.data.feature_id(&def.feature_burnt)) {
                burns_from.insert(burnt, k);
            }
        }
        // (A city's buildings are in the library on the maps that have any.)
        renderer.raise_city(paintings.keys().any(|&id| building(&sim.data.features[id]).is_some()));
        if let Some(library) = renderer.foliage.as_ref().map(|f| &f.library) {
            for (&id, p) in &paintings {
                // TA Reborn's own: its own model, as it was made.
                let def = &sim.data.features[id];
                if !def.reborn_model.is_empty() {
                    if let Some(v) = visuals.get_mut(&id) {
                        v.stand_in = own_stand_in(library, &def.reborn_model);
                        stand_ins += v.stand_in.is_some() as usize;
                    }
                    continue;
                }
                if let (Some(city), Some(v)) = (city_stand_in(library, def, p), visuals.get_mut(&id)) {
                    v.stand_in = Some(city);
                    stand_ins += 1;
                    continue;
                }
                let kind = kind_of(&sim.data.features[id], p, burns_from.get(&id).copied());
                if let (Some(kind), Some(v)) = (kind, visuals.get_mut(&id)) {
                    v.stand_in = match kind {
                        Kind::Relay => relay(library, p),
                        Kind::Ruin | Kind::Stumps | Kind::Rubble => patches.get(&id).and_then(|b| scattered(library, kind, p, b)),
                        Kind::Pipe => strokes.get(&id).and_then(|s| pipework(library, p, s)),
                        Kind::Barrier => strokes.get(&id).and_then(|s| barriers(library, p, s)),
                        k if k.vehicle() => vehicle(library, kind, p),
                        _ => stand_in(library, kind, p, v.upright, &def.world),
                    };
                    stand_ins += v.stand_in.is_some() as usize;
                }
            }
        }
        // (As tall as its model stands, a house in the colour of its walls.)
        for v in visuals.values_mut() {
            if let (Some(goes), Some(s)) = (v.goes.as_mut(), &v.stand_in) {
                goes.tall = s.heights.iter().copied().fold(0.0, f32::max).max(0.5 * goes.tall);
                if s.stands == Stands::Building {
                    goes.colour = s.bark;
                }
            }
        }
        log::info!("features: {} instances of {} types ({stand_ins} types with 3D stand-ins) in {:.0} ms", sim.features.len(), visuals.len(), started.elapsed().as_secs_f64() * 1000.0);
        renderer.set_lodes(&grown);
        renderer.set_standing(&standing(sim, |id| {
            let p = paintings.get(&id)?;
            Some((kind_of(&sim.data.features[id], p, burns_from.get(&id).copied())?, p.width))
        }));
        let crowns = renderer.foliage.as_ref().map_or_else(Vec::new, |f| f.library.models.iter().map(|m| m.crown).collect());
        let foliage_height = visuals.values().filter_map(|v| v.stand_in.as_ref()).flat_map(|s| s.heights.iter()).copied().fold(0.0f32, f32::max) * 1.2;
        let model_height = renderer.models.as_ref().map_or(0.0, |models| models.library.models.iter().map(|m| m.height).fold(0.0f32, f32::max));
        let source_height = 260.0 + foliage_height.max(model_height);
        // (The rock that stands out of the map's hills: see crags.rs.)
        let face = renderer.rock_face();
        let painted = if face.is_some() { renderer.painted_rock() } else { Vec::new() };
        let crags = crate::crags::crags(sim, renderer.crags.as_ref().map_or(&[], |kit| &kit.models), face, &painted);
        renderer.set_crags(&crags);
        FeatureView::of(visuals, crowns, source_height)
    }

    /// One that draws its features as `visuals` has them.
    fn of(visuals: FxHashMap<usize, FeatureVisual>, crowns: Vec<[f32; 4]>, source_height: f32) -> FeatureView {
        FeatureView { visuals, matrices: Vec::new(), decals: Vec::new(), billboards: Vec::new(), lying: Vec::new(), deposits: Vec::new(), modern: false, reborn: false, born: Default::default(), foliage: Vec::new(), flames: Vec::new(), crowns, loose: Vec::new(), settled: 0, lit: Vec::new(), owner: NEXT_OWNER.fetch_add(1, Ordering::Relaxed), kept: None, source_height }
    }

    pub fn source_height(&self) -> f32 {
        self.source_height
    }

    /// A feature was made during the battle (`now` in game seconds).
    pub fn created(&mut self, index: usize, now: f32) {
        self.born.insert(index, now);
        if self.born.len() > 4096 {
            self.born.retain(|_, t| now - *t < COOLING);
        }
    }

    /// How a feature made during the battle looks now: embers and soot as the model shader's
    /// battle damage draws them (above 0.6 the embers glow), cooling to soot over [`COOLING`].
    fn heat(&self, index: usize, now: f32) -> f32 {
        self.born.get(&index).map_or(0.0, |&t| heat_after(now - t))
    }

    /// How a feature of type `def` goes to pieces when it is shot, where TA paints its death.
    pub(crate) fn goes(&self, def: usize) -> Option<crate::effects::Goes> {
        self.visuals.get(&def).and_then(|v| v.goes)
    }

    /// Whether the wrecks of feature type `def` are drawn burnt out (`FeatureVisual::burnt_out`).
    pub fn burnt_out(&self, def: usize) -> bool {
        self.visuals.get(&def).is_some_and(|v| v.burnt_out)
    }

    /// Keeps up with the battle. Its features lie on the graphics card (see `ta_render::kept`) for as
    /// long as nothing happens to them; what has happened to since the last frame is taken off it,
    /// and drawn frame by frame from then on (`loose`), as is what was made meanwhile. `levelled`:
    /// where the drawn ground is another height than in the last frame (world x and z, from and to):
    /// what stands there stands on it anew.
    pub(crate) fn keep(&mut self, sim: &Sim, card: &mut impl Keeper, levelled: Option<[f32; 4]>) {
        let changes = sim.feature_changes();
        let looks = (self.modern, self.reborn);
        // (None the first time, once it is drawn another way, after a jump in the battle, or when
        // more has happened than is told.)
        let news: Option<Vec<u32>> = self
            .kept
            .filter(|&(how, known, _)| how == looks && known <= sim.features.len() && card.holds() == keeps_features().then_some((self.owner, self.modern)))
            .and_then(|(_, known, seen)| Some(changes.since(seen)?.chain(known as u32..sim.features.len() as u32).collect()));
        self.kept = Some((looks, sim.features.len(), changes.count()));
        let Some(news) = news else { return self.keep_all(sim, card) };
        for index in news {
            card.strike(index);
            let f = &sim.features[index as usize];
            let visual = self.visuals.get(&f.def).filter(|v| f.alive && v.is_drawn());
            self.settled += visual.is_some_and(|v| self.stays(sim, f, v)) as usize;
            let (drawn, lit) = (visual.is_some(), visual.is_some_and(|v| v.is_lit()));
            list(&mut self.loose, index, drawn);
            list(&mut self.lit, index, lit);
        }
        // (A forest burnt down: its charred trees stand there for good.)
        if self.settled > MOST_SETTLED && keeps_features() {
            return self.keep_all(sim, card);
        }
        if let Some([x0, z0, x1, z1]) = levelled {
            // (A rock or a pipe is set by the ground some way round it.)
            let reach = Vec2::splat(200.0);
            let ground = Ground::of(&sim.world);
            let mut features = Features::default();
            for index in features_in(sim, Vec2::new(x0, z0) - reach, Vec2::new(x1, z1) + reach) {
                let f = &sim.features[index as usize];
                if let Some(v) = self.visuals.get(&f.def).filter(|v| f.alive && v.is_drawn() && self.loose.binary_search(&index).is_err()) {
                    self.hand_over(sim, &ground, index, v, &mut features);
                }
            }
            card.place(&features);
        }
    }

    /// The battle has gone back, or to another copy of itself: nothing is known of its features.
    pub fn forget(&mut self) {
        self.kept = None;
        self.loose.clear();
        self.lit.clear();
    }

    /// Hands every feature that stays as it is over to the card, the rest `loose`.
    fn keep_all(&mut self, sim: &Sim, card: &mut impl Keeper) {
        let started = std::time::Instant::now();
        let ground = Ground::of(&sim.world);
        let this = &*self;
        let batches: Vec<(Features, Vec<u32>, Vec<u32>)> = sim
            .features
            .par_chunks(FEATURE_BATCH)
            .enumerate()
            .map(|(batch, chunk)| {
                let (mut features, mut loose, mut lit) = <(Features, Vec<u32>, Vec<u32>)>::default();
                for (i, f) in chunk.iter().enumerate() {
                    let index = (batch * FEATURE_BATCH + i) as u32;
                    let Some(v) = this.visuals.get(&f.def).filter(|v| f.alive && v.is_drawn()) else { continue };
                    if keeps_features() && this.stays(sim, f, v) {
                        this.hand_over(sim, &ground, index, v, &mut features);
                    } else {
                        loose.push(index);
                    }
                    if v.is_lit() {
                        lit.push(index);
                    }
                }
                (features, loose, lit)
            })
            .collect();
        (self.loose, self.lit, self.settled) = Default::default();
        let mut parts = Vec::with_capacity(batches.len());
        for (some, loose, lit) in batches {
            parts.push(some);
            self.loose.extend(loose);
            self.lit.extend(lit);
        }
        let features = Features::joined(parts);
        if keeps_features() {
            card.take(self.owner, &features, self.modern);
        }
        log::debug!("features: {} handed over to the graphics card, {} drawn frame by frame, in {:.1} ms", features.list.len(), self.loose.len(), started.elapsed().as_secs_f64() * 1000.0);
    }

    /// Whether the feature `f` is drawn the same from frame to frame until something happens to it.
    fn stays(&self, sim: &Sim, f: &Feature, v: &FeatureVisual) -> bool {
        // (Pictures shown in turn the card shows by itself where they stand, one after another as
        // they lie in the atlas.)
        let in_turn = || v.upright && !(v.lies && self.modern) && v.frames.len() < 1 << 16 && v.frames.windows(2).all(|w| w[1].0 == w[0].0 + 1);
        v.model.is_none() && f.burn_until == 0 && (v.frames.len() < 2 || in_turn()) && self.ore(sim, f, v).is_none()
    }

    /// The kind of deposit the feature `f` is drawn as (Reborn's world under the perspective camera:
    /// a deposit richer than the plain ground is metal in the ground, see ore.rs. Its painting is
    /// the classic camera's, and the world's as TA painted it).
    fn ore(&self, sim: &Sim, f: &Feature, v: &FeatureVisual) -> Option<u32> {
        let def = &sim.data.features[f.def];
        v.lode.filter(|_| self.modern && self.reborn && sim.world.ore_under(f.origin, (def.footprint_x, def.footprint_z)))
    }

    /// Adds the feature `index` to `features` as the card keeps it: all there is of it to see from
    /// anywhere, on the `ground` as it is drawn.
    fn hand_over(&self, sim: &Sim, ground: &Ground, index: u32, v: &FeatureVisual, features: &mut Features) {
        let f = &sim.features[index as usize];
        let p = on_ground(ground, f);
        let grown = Grown::of(v, f, p);
        let (shadow, mut painting) = self.painted(sim, f, v, p, grown.as_ref(), 0.0);
        let mut frames = (0, 0);
        if let (Some((picture, _)), count @ 2..) = (&mut painting, v.frames.len()) {
            picture.frame = v.frames[0].0;
            frames = (count as u16, (f.origin.0 as usize % count) as u16);
        }
        let first = features.models.len() as u32;
        if let Some(grown) = &grown {
            grown.models(p, ground, |model, instance| features.models.push((model, instance)));
        }
        features.list.push(Kept {
            index,
            at: [p[0], p[2]],
            shadow,
            painting,
            frames,
            over: grown.as_ref().map(|g| g.over),
            models: first..features.models.len() as u32,
            radius: grown.as_ref().map_or(0.0, |g| g.radius),
            height: grown.as_ref().map_or(0.0, |g| g.height),
        });
    }

    /// The painted shadow and the painting of the feature `f` as they are drawn at `p`, whole,
    /// `time` game seconds into the battle.
    fn painted(&self, sim: &Sim, f: &Feature, v: &FeatureVisual, p: [f32; 3], grown: Option<&Grown>, time: f32) -> (Option<SpriteInstance>, Option<(SpriteInstance, Painted)>) {
        let shadow = v.shadow.map(|shadow| SpriteInstance::new([p[0], p[1] + 0.3, p[2]], shadow).alpha(0.5));
        // (A model's instances are `model_instances`'.)
        if v.frames.is_empty() {
            return (shadow, None);
        }
        let (frames, pace) = if f.burn_until != 0 && !v.burn_frames.is_empty() { (&v.burn_frames, 12.0) } else { (&v.frames, 10.0) };
        let frame = frames[((time * pace) as usize + f.origin.0 as usize) % frames.len()];
        let mut inst = SpriteInstance::new([p[0], p[1] + 0.2, p[2]], frame).alpha(if v.translucent { 0.6 } else { 1.0 });
        if let Some(variety) = grown.and_then(|g| g.variety).filter(|_| self.modern) {
            inst = inst.tint(variety.tint);
        }
        let def = &sim.data.features[f.def];
        let painting = if v.lies && self.modern {
            // (TA's camera showed it from high above: stood on end before a low camera, its
            // painting would be a card twice its height. A vehicle's model takes over from it.)
            (inst, Painted::Lying)
        } else if v.upright {
            (if v.sways { inst.sway(1.0) } else if is_rock(def) && !self.modern { inst.rock((def.footprint_x, def.footprint_z)) } else { inst }, Painted::Standing)
        } else {
            (inst, Painted::Flat)
        };
        (shadow, Some(painting))
    }

    /// Builds the sprites of the features it draws itself (`loose`) inside the visible ground
    /// rectangle, and the 3D stand-ins of those near enough to `view` (handing over from the
    /// paintings as they grow). The wrecks in `waiting` are left out: what is left of their units is
    /// still coming to rest over them (a hull sinking, an aircraft falling; see
    /// `Effects::unsettled_wrecks`). What buildings stand on the deposits is what the viewer knows
    /// of (`known`).
    pub fn update(&mut self, sim: &Sim, known: &crate::fog::Memory, time: f32, view_min: Vec2, view_max: Vec2, view: &FoliageView, waiting: &[usize]) {
        self.decals.clear();
        self.billboards.clear();
        self.lying.clear();
        self.deposits.clear();
        self.matrices.clear();
        self.foliage.clear();
        self.flames.clear();
        let ground = Ground::of(&sim.world);
        let look = Look { sim, known, ground: &ground, time, view_min, view_max, view, waiting };
        // (Many weighed a batch to a thread, the batches put back together in their order: what
        // each feature gives is its own.)
        let this = &*self;
        let found: Vec<Found> = if this.loose.len() > FEATURE_BATCH {
            ta_crew::crew().parts(&this.loose, FEATURE_BATCH / 4, |chunk| this.look_over(chunk, &look))
        } else {
            vec![this.look_over(&this.loose, &look)]
        };
        for found in found {
            self.decals.extend_from_slice(&found.decals);
            self.billboards.extend_from_slice(&found.billboards);
            self.lying.extend_from_slice(&found.lying);
            self.deposits.extend_from_slice(&found.deposits);
            self.foliage.extend_from_slice(&found.foliage);
            self.flames.extend_from_slice(&found.flames);
        }
    }

    /// What `update` makes of the features `chunk` (indices, in order) seen as `look` says.
    fn look_over(&self, chunk: &[u32], look: &Look) -> Found {
        let sim = look.sim;
        let mut found = Found::default();
        for &index in chunk {
            let index = index as usize;
            let f = &sim.features[index];
            let [x, _, z] = f.pos.to_f32();
            if !f.alive || x < look.view_min.x - MARGIN || x > look.view_max.x + MARGIN || z < look.view_min.y - MARGIN || z > look.view_max.y + MARGIN || look.waiting.contains(&index) {
                continue;
            }
            // (A wreck's model is `model_instances`'.)
            let Some(v) = self.visuals.get(&f.def).filter(|v| v.shadow.is_some() || v.stand_in.is_some() || !v.frames.is_empty()) else { continue };
            let p = on_ground(look.ground, f);
            // The 3D stand-in, as far as the camera is close and it is big enough on the screen.
            let grown = Grown::of(v, f, p);
            let mut shown3d = 0.0;
            if let Some(grown) = &grown {
                let pixels = grown.over.pixels(look.view);
                shown3d = grown.over.shown(look.view, pixels);
                if shown3d > 0.0 && look.view.shows(Vec3::from(grown.over.middle), grown.radius, grown.height) {
                    // On fire: charring as it burns, embers glowing.
                    let (char, glow) = if f.burn_until > sim.tick {
                        let def = &sim.data.features[f.def];
                        let total = (((def.burn_min + def.burn_max) * 0.5).max(1.0) * 30.0) as f32;
                        let gone = (1.0 - (f.burn_until - sim.tick) as f32 / total).clamp(0.0, 1.0);
                        if let Some(crown) = self.crowns.get(grown.model() as usize) {
                            found.flames.push((index, Vec3::from_array(p) + grown.crown(crown)));
                        }
                        (gone * 0.85, 0.5 + 0.5 * gone)
                    } else {
                        (0.0, 0.0)
                    };
                    let detail = grown.over.detail(pixels);
                    grown.models(p, look.ground, |model, mut instance| {
                        instance.fade = shown3d;
                        instance.leaf[3] = char;
                        instance.bark[3] = glow;
                        found.foliage.push((model, detail, instance));
                    });
                }
            }
            let left = 1.0 - shown3d;
            let (shadow, painting) = self.painted(sim, f, v, p, grown.as_ref(), look.time);
            if let Some(shadow) = shadow.filter(|_| left > 0.0) {
                found.decals.push(shadow.alpha(shadow.params[0] * left));
            }
            match painting {
                // (Still there when the model has taken over: it shades the ground at its foot.)
                Some((picture, Painted::Standing)) => found.billboards.push(picture.shown(left)),
                Some((picture, how)) if left > 0.0 => {
                    if let Some(kind) = self.ore(sim, f, v).filter(|_| how == Painted::Flat) {
                        found.deposits.push(crate::ore::seen(sim, look.known, f, kind, p, look.view));
                        continue;
                    }
                    let picture = picture.alpha(picture.params[0] * left);
                    if how == Painted::Lying { found.lying.push(picture) } else { found.decals.push(picture) }
                }
                _ => {}
            }
        }
        found
    }

    /// The lights of the features in view by night (`lamps`, 0..1, how far they are on; `time`
    /// game seconds): TA Reborn's own lanterns, lit windows and decorated firs (`rebornlight`),
    /// each flickering a little in its own rhythm.
    pub fn night_lights(&self, sim: &Sim, lamps: f32, time: f32, view: (Vec2, Vec2), out: &mut Vec<ta_render::PointLight>) {
        /// How far round the view a lantern may stand whose light falls into it.
        const LIT: f32 = 120.0;
        if lamps <= 0.0 {
            return;
        }
        for f in self.lit.iter().filter_map(|&index| sim.features.get(index as usize)) {
            let Some((colour, reach, up)) = self.visuals.get(&f.def).and_then(|v| v.light).filter(|_| f.alive) else { continue };
            let mut p = f.pos.to_f32();
            if p[0] < view.0.x - LIT || p[0] > view.1.x + LIT || p[2] < view.0.y - LIT || p[2] > view.1.y + LIT {
                continue;
            }
            p[1] += crate::scene::ground_offset(&sim.world, Vec3::from_array(p)) + up;
            let phase = (f.origin.0 as f32 * 0.37 + f.origin.1 as f32 * 0.61).fract() * std::f32::consts::TAU;
            let flicker = 0.92 + 0.08 * (time * 6.3 + phase).sin() * (time * 2.9 + phase * 1.7).sin();
            let k = lamps * flicker;
            out.push(ta_render::PointLight::new(p, colour.map(|c| c * k), reach).without_shadows());
        }
    }

    /// The racks of fireworks (`rebornfireworks`) in the square round the middle of the view that its longer side
    /// makes, and a little beyond (their shells burst high over its edges): each one's feature index and where its
    /// shells go up from.
    pub fn fireworks_in_view(&self, sim: &Sim, view: (Vec2, Vec2)) -> Vec<(usize, Vec3)> {
        let (centre, reach) = ((view.0 + view.1) * 0.5, (view.1 - view.0).max_element() * 0.5 + 200.0);
        self.lit
            .iter()
            .filter_map(|&index| {
                let f = sim.features.get(index as usize)?;
                self.visuals.get(&f.def).filter(|v| v.fireworks && f.alive)?;
                let p = Vec3::from_array(f.pos.to_f32());
                if (Vec2::new(p.x, p.z) - centre).abs().max_element() > reach {
                    return None;
                }
                Some((index as usize, p + Vec3::Y * (crate::scene::ground_offset(&sim.world, p) + 10.0)))
            })
            .collect()
    }

    /// This frame's 3D trees and rocks.
    pub fn foliage(&self) -> &[(FoliageModelId, f32, FoliageInstance)] {
        &self.foliage
    }

    /// This frame's metal deposits as Reborn draws them (none where their paintings are drawn).
    pub fn deposits(&self) -> &[Deposit] {
        &self.deposits
    }

    /// This frame's burning trees drawn in 3D: feature index and the middle of its crown, where
    /// its flames are.
    pub fn flames(&self) -> &Vec<(usize, Vec3)> {
        &self.flames
    }

    /// This frame's sprites: decals, billboards, and the features painted lying, laid on the
    /// ground (perspective camera).
    pub fn sprites(&self) -> (&[SpriteInstance], &[SpriteInstance], &[SpriteInstance]) {
        (&self.decals, &self.billboards, &self.lying)
    }

    /// The features' models in view as instances, in their rest pose (`waiting`: wrecks not shown
    /// yet, as in `update`; `posed`: wrecks lying as their unit's death left them, by feature: their
    /// pieces from where they stand, facing their heading).
    pub fn model_instances<'a>(&'a mut self, sim: &Sim, renderer: &Renderer, view_min: Vec2, view_max: Vec2, waiting: &[usize], posed: &rustc_hash::FxHashMap<usize, Vec<Mat4>>) -> Vec<DrawInstance<'a>> {
        let Some(models) = renderer.models.as_ref() else { return Vec::new() };
        let margin = MARGIN;
        let now = sim.tick as f32 / 30.0;
        let mut ids = Vec::new();
        let mut heats = Vec::new();
        let mut burnt = Vec::new();
        let mut keys = Vec::new();
        self.matrices.clear();
        let loose = std::mem::take(&mut self.loose);
        let ground = Ground::of(&sim.world);
        for &i in &loose {
            let (i, f) = (i as usize, &sim.features[i as usize]);
            if !f.alive || waiting.contains(&i) {
                continue;
            }
            let Some(visual) = self.visuals.get(&f.def) else { continue };
            let Some(model) = visual.model else { continue };
            let mut p = Vec3::from_array(f.pos.to_f32());
            if p.x < view_min.x - margin || p.x > view_max.x + margin || p.z < view_min.y - margin || p.z > view_max.y + margin {
                continue;
            }
            let below = sim.world.height_at(f.pos.x, f.pos.z).to_f32();
            let rest = models.library.info(model).rest_pose();
            let pose = posed.get(&i).filter(|pose| pose.len() == rest.len());
            // (A wreck in its death's pose lies where the clip left it, from where its unit stood:
            // the gap under its model's rest pose is none of its.)
            let sink = if pose.is_some() { 0.0 } else { visual.ground_sink };
            p.y = grounded_model_y(p.y, below, ground.climbed(p.x, p.z), sink);
            let root = model_root(p, f.heading);
            match pose {
                // (The pose is from where the wreck stands, facing its heading: `root` turns it so.)
                Some(pose) => self.matrices.push(pose.iter().map(|&m| if m == Mat4::ZERO { m } else { root * m }).collect()),
                None => self.matrices.push(rest.into_iter().map(|m| root * m).collect()),
            }
            ids.push(model);
            heats.push(self.heat(i, now));
            burnt.push(visual.burnt_out);
            keys.push(DrawInstance::feature_key(i));
        }
        self.loose = loose;
        ids.into_iter()
            .zip(heats)
            .zip(burnt)
            .zip(keys)
            .zip(self.matrices.iter())
            .map(|((((model, damage), burnt), key), m)| {
                // (A unit's own model as its wreck: sooted all over, but no embers once cool; its
                // player's colour the dark grey slot's; its lights out.)
                let (team, flags, damage) = if burnt { (BURNT_TEAM, BURNT_LIGHTS, damage.max(BURNT_SOOT)) } else { (0, 0, damage) };
                DrawInstance { model, pieces: m, team, flags, build: 1.0, damage, travel: [0.0; 2], piece: None, playing: ta_render::model::PLAYING_ALL, key }
            })
            .collect()
    }
}

/// How hot a wreck made `age` seconds ago is drawn ([`FeatureView::heat`]): the shader's battle
/// damage, embers glowing above 0.6, cooling to soot over [`COOLING`].
fn heat_after(age: f32) -> f32 {
    let k = (age / COOLING).clamp(0.0, 1.0);
    0.5 + 0.5 * (1.0 - k).powf(1.5)
}

/// The battle damage a wreck made with its unit's death `age` seconds ago is drawn with
/// (`burnt`: drawn burnt out, sooted at least [`BURNT_SOOT`]): what a death clip's last pose fades
/// to before its wreck takes its place (effects_remains.rs).
pub(crate) fn wreck_damage(age: f32, burnt: bool) -> f32 {
    let heat = heat_after(age);
    if burnt { heat.max(BURNT_SOOT) } else { heat }
}

/// A burnt-out wreck's colour slot (TA's dark grey) for where its unit wore its player's colour
/// (the unit shader's burnt-out grey, `player_colour`, is this slot's).
const BURNT_TEAM: u32 = 7;
/// Its lights, out.
const BURNT_LIGHTS: u32 = 255 << ta_render::model::FLAG_LIGHTS_OUT_SHIFT;
/// How sooted it is, cold (the shader's battle damage: under 0.6, no embers).
const BURNT_SOOT: f32 = 0.58;
/// A burnt-out wreck as drawn cold (its colour slot, its flags, its battle damage): as the map
/// editor shows one placed on a map.
pub(crate) const BURNT_OUT: (u32, u32, f32) = (BURNT_TEAM, BURNT_LIGHTS, BURNT_SOOT);

/// A climatic optimizer's lamp (linear): the pale yellow TA paints it.
const OPTIMIZER_LAMP: [f32; 3] = [0.79, 0.66, 0.15];

/// The boulders that stand in for a world's rocks, as TA painted them there: worn round and
/// flat on its deserts, jagged on Mars, worn and broken on its moons, flat beds and blocks on
/// slate, and blocks broken off the hills everywhere else.
fn boulders_of(world: &str) -> [&'static str; 2] {
    let world = world.to_ascii_lowercase();
    let has = |names: &[&str]| names.iter().any(|n| world.contains(n));
    if has(&["mars"]) {
        ["boulder_jag_", "boulder_crag_"]
    } else if has(&["desert"]) {
        ["boulder_round_", "boulder_slab_"]
    } else if has(&["moon", "lunar"]) {
        ["boulder_round_", "boulder_crag_"]
    } else {
        ["boulder_crag_", "boulder_slab_"]
    }
}

/// The 3D stand-in of a kind for a painting `p` on a `world` of that name, if the kind has
/// models. A painting drawn flat on the ground (not `upright`) sizes its model by its width alone.
fn stand_in(library: &FoliageLibrary, kind: Kind, p: &Painting, upright: bool, world: &str) -> Option<StandIn> {
    let variants = if kind == Kind::Boulder { boulders_of(world).iter().flat_map(|b| library.variants(b)).collect() } else { library.variants(kind.prefix()) };
    if variants.is_empty() {
        return None;
    }
    let mut models: Vec<(FoliageModelId, [f32; 3])> = variants
        .iter()
        .map(|&m| {
            // (A dome keeps its shape too: TA painted it as wide as it is from above.)
            if kind.flat() || !upright || kind == Kind::Dome {
                let s = (p.width / library.get(m).width.max(1.0)).clamp(0.2, 3.0);
                return (m, [s, s, s]);
            }
            if kind.round() {
                // As wide as the painting's bag, the height taken from the variant's tether (up
                // to 8% off rather than the bag stretched into an egg).
                let model = library.get(m);
                let across = (p.width / (2.0 * model.crown[3]).max(1.0)).clamp(0.3, 4.0);
                let up = fit_up(library, m, p, across);
                return (m, [across, across * (up / across).clamp(0.92, 1.08), across]);
            }
            let s = fit(library, m, p);
            let tall = if kind.whole() { 1.0 } else { TREE_HEIGHT };
            (m, [s[0], s[1] * tall, s[2]])
        })
        .collect();
    if kind.round() && upright {
        // (The variants that fit best: their height off by little more than the best's.)
        let misfit = |&(m, s): &(FoliageModelId, [f32; 3])| (library.get(m).ta_height(s[0], s[1]) / p.above.max(1.0)).ln().abs();
        let best = models.iter().map(misfit).fold(f32::MAX, f32::min);
        models.retain(|v| misfit(v) <= best + 0.08);
    }
    if matches!(kind, Kind::Hoodoos | Kind::Boulder) {
        // (Those stretched least out of their shape: a wide painting's spires in a row, not a few
        // stretched fat; a low painting's boulder a slab, not a block flattened.)
        let stretch = |&(_, s): &(FoliageModelId, [f32; 3])| (s[1] / s[0]).ln().abs();
        let best = models.iter().map(stretch).fold(f32::MAX, f32::min);
        models.retain(|v| stretch(v) <= best + 0.25);
    }
    let heights = models.iter().map(|&(m, s)| library.get(m).height * s[1]).collect();
    let sizes = models.iter().map(|&(m, s)| (library.get(m).height * s[1]).max(library.get(m).width * s[0])).collect();
    let reaches = models.iter().map(|&(m, s)| library.get(m).width * s[0] * 0.42).collect();
    // A tree's bark takes the colour of its trunk where the painting shows it, lightened towards a
    // brown: painted in the crown's shade, it would be near black in the open. A burnt tree is
    // charred through (but not black), a tuber's root mass the painting's own colour. A rock (and
    // the like) takes all of the painting's, halfway to its lit part (the shade TA painted in
    // is Reborn's light's to give: a dark lava spire would be black), a burnt Mars plant charred
    // but not black.
    const BROWN: [f32; 3] = [0.15, 0.115, 0.085];
    // Charcoal (linear): TA's burnt trees are near black with ash-grey highlights; the floor
    // keeps them wood, lit, rather than black cut-outs.
    const CHAR: [f32; 3] = [0.095, 0.088, 0.080];
    let bark = match kind {
        Kind::Tendrils => [0, 1, 2].map(|i| (0.5 * (p.all[i] + p.all_lit[i])).max(0.05)),
        k if k.whole() => [0, 1, 2].map(|i| 0.5 * (p.all[i] + p.all_lit[i])),
        k if k.dead() => [0, 1, 2].map(|i| p.all[i] * 0.3 + CHAR[i] * 0.7),
        Kind::Tuber if p.foot_pixels >= 6 => p.foot,
        _ if p.foot_pixels >= 6 => [0, 1, 2].map(|i| p.foot[i] * 0.3 + BROWN[i] * 0.7),
        _ => BROWN,
    };
    // The leaves take the colour of the painting's lit side (the renderer shades them), a little
    // less saturated: TA's dither mixes greys and browns into its greens, which the eye averages
    // away.
    let grey = p.crown_lit[0] * 0.2126 + p.crown_lit[1] * 0.7152 + p.crown_lit[2] * 0.0722;
    let mut leaf = if kind.dead() { bark.map(|c| c * 0.9) } else { p.crown_lit.map(|c| c * 0.85 + grey * 0.15) };
    // Crystal: its own colour (`leaf`, the crystals' as painted, dark violet on a crystal world,
    // olive tubes on a lava world's node; a little light for Reborn's light to show their facets),
    // the rock under it (`bark`: a spire's plate; a node's mound as dark as painted, its painting's
    // rock alone, see `StandIn::dark`: lifted, and with its tubes' colour in it, it was a pale
    // patch on the basalt from afar), and the light within it, as painted (the blue of a node's
    // tips, the violet of the crystals, brighter).
    let lum = |c: [f32; 3]| c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
    let lifted = |c: [f32; 3], floor: f32| c.map(|v| v * (floor / lum(c).max(1e-4)).max(1.0));
    let mut bark = bark;
    let mut light = [0.0; 3];
    if kind == Kind::Crystal {
        leaf = lifted(p.top, 0.012);
        bark = p.foot;
        light = p.accent.unwrap_or_else(|| lifted(p.top, 0.18));
    } else if kind == Kind::Node {
        leaf = p.warm.unwrap_or(p.crown_lit);
        bark = p.rock.unwrap_or(bark);
        light = p.accent.unwrap_or([0.19, 0.2, 0.43]);
    } else if kind == Kind::Optimizer {
        // (Its lamp TA's pale yellow.)
        light = OPTIMIZER_LAMP;
    }
    let light = lifted(light, 0.2);
    // (Standing as painted: an optimizer's lamp to the south, where TA's camera saw it; a wet
    // desert's spires in their row east to west.)
    let yaw = matches!(kind, Kind::Optimizer | Kind::Hoodoos).then_some(0.0);
    let seated = kind.rock() || matches!(kind, Kind::Dome | Kind::Optimizer);
    Some(StandIn { models, leaf, bark, heights, sizes, stands: if kind.flat() { Stands::Plant } else { Stands::Scenery }, lies: kind == Kind::Tendrils, seated, reaches, plan: None, varied: !kind.whole(), light, dark: kind == Kind::Node, yaw, offset: [0.0; 2], parts: Vec::new(), snow: 0.0 })
}

/// A vehicle standing in for its painting `p`: as long and as broad as painted, as tall as its
/// kind is for its breadth (TA's paintings are smaller than their features' footprints and
/// heights; TA lifted the top by half its height, north: what of the painting's reach that
/// adds is taken off), turned as painted, its front the end its glass is at, its foot under the
/// painting's middle (half its lift south of it); its paint the painting's (not its glass), its
/// glass dark with the painting's blue in it.
fn vehicle(library: &FoliageLibrary, kind: Kind, p: &Painting) -> Option<StandIn> {
    let variants = library.variants(kind.prefix());
    if variants.is_empty() {
        return None;
    }
    // (Height over breadth: a car is a low pod, a truck a tall tank.)
    let stature = if kind == Kind::Truck { 0.85 } else { 0.55 };
    let breadth = p.breadth / (1.0 + stature * 0.5 * p.axis[0].abs());
    let tall = stature * breadth;
    let lift = tall * 0.5;
    let length = (p.length - lift * p.axis[1].abs()).max(breadth);
    let mut axis = p.axis;
    if let Some(g) = p.glass_at {
        let along = (g[0] - p.centre[0]) * axis[0] + (g[1] - p.centre[1]) * axis[1];
        if along < 0.0 {
            axis = [-axis[0], -axis[1]];
        }
    }
    // (The model's front, +x, turned to (cos, -sin) by its yaw: the painting's y runs south, +z.)
    let yaw = (-axis[1]).atan2(axis[0]);
    let models: Vec<(FoliageModelId, [f32; 3])> = variants
        .iter()
        .map(|&m| {
            let model = library.get(m);
            (m, [length / model.length.max(1.0), tall / model.height.max(1.0), breadth / model.breadth.max(1.0)])
        })
        .collect();
    let heights = models.iter().map(|_| tall).collect();
    let sizes = models.iter().map(|_| length.max(tall)).collect();
    let reaches = models.iter().map(|_| breadth * 0.5).collect();
    let glass = p.accent.unwrap_or([0.2, 0.35, 0.45]);
    let lum = |c: [f32; 3]| c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
    let light = glass.map(|c| c * (0.2 / lum(glass).max(1e-4)).max(1.0));
    Some(StandIn {
        models,
        leaf: glass.map(|c| c * 0.3),
        bark: p.body,
        heights,
        sizes,
        stands: Stands::Scenery,
        lies: false,
        seated: true,
        reaches,
        plan: None,
        varied: false,
        light,
        dark: false,
        yaw: Some(yaw),
        offset: [p.centre[0], p.centre[1] + lift * 0.5],
        parts: Vec::new(),
        snow: 0.0,
    })
}

/// What a painting `p` scatters (its patches, `blobs`), each set where it lies as a piece of its
/// kind: a ruin's masonry blocks, as long and as broad as painted, low (TA's lift of their tops
/// taken off); an urban ruin's broken pillars standing on their painted feet, as wide as painted
/// and twice as tall as their painted lift; rubble's stones as long as painted, squat. In the
/// painting's colour (its shade and light, as a rock's).
fn scattered(library: &FoliageLibrary, kind: Kind, p: &Painting, blobs: &[crate::feature_strokes::Blob]) -> Option<StandIn> {
    let models = library.variants(kind.prefix());
    if models.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    let mut tallest = 0.0f32;
    for (i, b) in blobs.iter().enumerate() {
        let model = models[i % models.len()];
        // (Each turned its own way: a hash of its place in the painting.)
        let spin = ((i as u32).wrapping_mul(2_654_435_761) >> 16) as f32 / 65536.0 * std::f32::consts::TAU;
        let part = match kind {
            Kind::Ruin => {
                // (A lit top, its shaded sides round it: the block a little bigger.)
                let (length, breadth) = (b.length * 1.15 + 0.5, b.breadth * 1.15 + 0.5);
                let tall = (breadth * 0.55).clamp(1.5, 6.0);
                let at = [b.centre[0], b.centre[1] + tall * 0.25];
                Part { model, at, way: b.axis, reach: length * 0.5, scale: [length, tall, breadth] }
            }
            Kind::Stumps => {
                if b.pixels < 12 {
                    continue;
                }
                let wide = (b.across * 0.75).clamp(3.0, 14.0);
                let tall = ((b.down - wide) * 2.0).clamp(wide, 45.0);
                Part { model, at: [b.foot[0], b.foot[1] - wide * 0.5], way: [spin.cos(), spin.sin()], reach: 0.0, scale: [wide, tall, wide] }
            }
            _ => {
                let m = library.get(model);
                let s = ((b.length * 1.15 + 0.5) / m.width.max(1.0)).clamp(0.05, 2.0);
                let tall = m.height * s * 0.7;
                Part { model, at: [b.centre[0], b.centre[1] + tall * 0.25], way: b.axis, reach: 0.0, scale: [s, s * 0.7, s * (b.breadth / b.length.max(1.0)).clamp(0.5, 1.0)] }
            }
        };
        tallest = tallest.max(library.get(part.model).height * part.scale[1]);
        parts.push(part);
    }
    laid(models[0], parts, p, [0, 1, 2].map(|i| 0.5 * (p.all[i] + p.all_lit[i])), tallest)
}

/// A microwave relay standing in for its painting `p`: as wide as painted (its shape kept),
/// turned so its main cabinet's roof is where the painting's warm roof is, its middle under the
/// painting's (TA lifted its tops north: a quarter of its height south of it); its body the
/// painting's colour (shade and light, as a rock's), its roofs the warm roof's.
fn relay(library: &FoliageLibrary, p: &Painting) -> Option<StandIn> {
    let &m = library.variants(Kind::Relay.prefix()).first()?;
    let model = library.get(m);
    let s = (p.width / model.width.max(1.0)).clamp(0.4, 2.5);
    let tall = model.height * s;
    let centre = [p.centre[0], p.centre[1] + tall * 0.25];
    // (The model's main cabinet is at +x, turned to (cos, -sin) by its yaw.)
    let yaw = p.roof.map(|(at, _)| (-(at[1] - p.centre[1])).atan2(at[0] - p.centre[0]));
    let bark = [0, 1, 2].map(|i| 0.5 * (p.all[i] + p.all_lit[i]));
    let roof = p.roof.map_or([0.16, 0.06, 0.035], |(_, c)| c);
    Some(StandIn {
        models: vec![(m, [s; 3])],
        leaf: roof,
        bark,
        heights: vec![tall],
        sizes: vec![model.width * s],
        stands: Stands::Scenery,
        lies: false,
        seated: true,
        reaches: vec![model.width * s * 0.42],
        plan: None,
        varied: false,
        light: [0.0; 3],
        dark: false,
        yaw,
        offset: centre,
        parts: Vec::new(),
        snow: 0.0,
    })
}

/// Draws a stroke's free ends in along their last stretch by `by(the way out)`, no more than
/// nearly half that stretch.
fn drawn_in(free: [bool; 2], pts: &mut [[f32; 2]], by: impl Fn([f32; 2]) -> f32) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    for (k, &f) in free.iter().enumerate() {
        let (end, next) = if k == 0 { (0, 1) } else { (n - 1, n - 2) };
        let d = dist(pts[end], pts[next]);
        if !f || d < 1e-3 {
            continue;
        }
        let out = [(pts[end][0] - pts[next][0]) / d, (pts[end][1] - pts[next][1]) / d];
        let pull = by(out).min(d * 0.45);
        pts[end] = [pts[end][0] - out[0] * pull, pts[end][1] - out[1] * pull];
    }
}

/// The unit vector from `a` to `b` (east if they meet).
fn way(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    let d = dist(a, b);
    if d < 1e-6 { [1.0, 0.0] } else { [(b[0] - a[0]) / d, (b[1] - a[1]) / d] }
}

/// Pipework standing in for its painting `p`, laid along its lines (`strokes`): lengths of pipe
/// along each stretch of each, as wide as painted, a ball where one bends, a bolted collar every
/// so often, a domed cap at each free end and a ball where lines meet, as wide as the widest
/// pipe there; in the painting's colour (its shade and light, as a rock's). TA drew a pipe's top lifted north by its radius
/// (its centre line by half that): its lines are taken that far south, and its ends drawn in by
/// what of their reach the lift adds.
fn pipework(library: &FoliageLibrary, p: &Painting, strokes: &Strokes) -> Option<StandIn> {
    let [run, joint, collar, cap] = ["pipe_run", "pipe_joint", "pipe_collar", "pipe_cap"].map(|n| library.id(n));
    let (run, joint, collar, cap) = (run?, joint?, collar?, cap?);
    // (Lengths of pipe no longer than this, each set on the ground at its ends; how far the cap
    // reaches past a pipe's end, in radii.)
    const LONGEST: f32 = 32.0;
    const CAP: f32 = 0.42;
    // (TA painted a pipe running east and west a tenth wider than one running north and south:
    // its top lifted over its side.)
    let radius = |s: &Stroke| {
        let w = way(s.points[0], *s.points.last().unwrap_or(&s.points[0]));
        s.radius / (1.0 + 0.118 * w[0].abs())
    };
    // Each junction's widest pipe.
    let mut hubs: Vec<(Junction, f32)> = strokes.junctions.iter().map(|&j| (j, 0.0)).collect();
    let at_hub = |hubs: &[(Junction, f32)], q: [f32; 2]| hubs.iter().position(|(j, _)| dist(j.at, q) < 0.75);
    for s in &strokes.strokes {
        let r = radius(s);
        for k in 0..2 {
            if !s.free[k] && let Some(h) = at_hub(&hubs, if k == 0 { s.points[0] } else { s.points[s.points.len() - 1] }) {
                hubs[h].1 = hubs[h].1.max(r);
            }
        }
    }
    let mut parts = Vec::new();
    for s in &strokes.strokes {
        let r = radius(s);
        let n = s.points.len();
        let pts: Vec<[f32; 2]> = s.points.iter().enumerate().map(|(i, &q)| {
            // (A joined end is its junction's: taken south as far as the junction's widest pipe.)
            let joined = (i == 0 && !s.free[0]) || (i == n - 1 && !s.free[1]);
            let lift = if joined { at_hub(&hubs, q).map_or(r, |h| hubs[h].1) } else { r };
            [q[0], q[1] + lift * 0.5]
        }).collect();
        let mut pts = pts;
        drawn_in(s.free, &mut pts, |out| r * 0.5 * out[1].abs() + r * CAP);
        // Its caps.
        for k in 0..2 {
            if s.free[k] {
                let (end, next) = if k == 0 { (pts[0], pts[1]) } else { (pts[n - 1], pts[n - 2]) };
                parts.push(Part { model: cap, at: end, way: way(next, end), reach: r, scale: [r; 3] });
            }
        }
        // Its lengths, and a ball where it bends.
        for (i, w) in pts.windows(2).enumerate() {
            let d = dist(w[0], w[1]);
            if d < 0.05 {
                continue;
            }
            let along = way(w[0], w[1]);
            let pieces = (d / LONGEST).ceil().max(1.0);
            for k in 0..pieces as usize {
                let t = (k as f32 + 0.5) / pieces;
                parts.push(Part { model: run, at: [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t], way: along, reach: d / pieces * 0.5, scale: [d / pieces, r, r] });
            }
            if i + 2 < n {
                let next = way(w[1], pts[i + 2]);
                if along[0] * next[0] + along[1] * next[1] < 0.998 {
                    parts.push(Part { model: joint, at: w[1], way: along, reach: 0.0, scale: [r; 3] });
                }
            }
        }
        // A collar every so often, clear of its bends and ends.
        let line = Stroke { points: pts.clone(), radius: r, free: s.free };
        let total = line.length();
        let count = (total / (r * 7.5).clamp(18.0, 40.0)).floor();
        let mut bends = vec![0.0];
        let mut run_to = 0.0;
        for w in pts.windows(2) {
            run_to += dist(w[0], w[1]);
            bends.push(run_to);
        }
        for k in 0..count as usize {
            let s_at = (k as f32 + 0.5) * total / count;
            if bends.iter().any(|&b| (b - s_at).abs() < r * 1.6) {
                continue;
            }
            let (a, b) = (line.at(s_at - 0.1), line.at(s_at + 0.1));
            parts.push(Part { model: collar, at: line.at(s_at), way: way(a, b), reach: r, scale: [r; 3] });
        }
    }
    for (j, r) in &hubs {
        if *r > 0.0 {
            parts.push(Part { model: joint, at: [j.at[0], j.at[1] + r * 0.5], way: [1.0, 0.0], reach: 0.0, scale: [*r; 3] });
        }
    }
    let widest = parts.iter().map(|q| q.scale[1]).fold(0.0, f32::max);
    laid(run, parts, p, [0, 1, 2].map(|i| 0.5 * (p.all[i] + p.all_lit[i])), widest * 2.6)
}

/// A row of concrete road barriers standing in for its painting `p`, laid end to end along its
/// lines (`strokes`): as many as fit at about their own length, each as broad as painted; their
/// concrete and stripes their own colours, as light as the painting. TA drew a barrier's top
/// lifted north by half its height: a row's north end is drawn in by what of its reach that adds.
fn barriers(library: &FoliageLibrary, p: &Painting, strokes: &Strokes) -> Option<StandIn> {
    let model = library.id("barrier_a")?;
    let m = library.get(model);
    // (A hair's breadth between barriers.)
    const GAP: f32 = 0.6;
    let mut parts = Vec::new();
    for s in &strokes.strokes {
        // (Its painted half-width: a barrier's foot and its top lifted over it, as TA shows it.)
        let k = (s.radius / 7.3).clamp(0.85, 1.1);
        let tall = m.height * k;
        let mut pts = s.points.clone();
        drawn_in(s.free, &mut pts, |out| tall * 0.5 * (-out[1]).max(0.0));
        let line = Stroke { points: pts, radius: s.radius, free: s.free };
        let total = line.length();
        let count = (total / m.length).round().max(1.0);
        let each = total / count;
        for i in 0..count as usize {
            let (a, b) = (line.at(i as f32 * each + GAP * 0.5), line.at((i + 1) as f32 * each - GAP * 0.5));
            let d = dist(a, b).max(1e-3);
            parts.push(Part { model, at: [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5], way: way(a, b), reach: d * 0.5, scale: [d / m.length, k, k] });
        }
    }
    let layer = ta_render::foliage::LAYERS.iter().position(|&l| l == "barrier")?;
    let mean = library.layer_mean[layer];
    let lum = |c: [f32; 3]| c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
    let paint = mean.map(|c| c * lum(p.all_lit) / lum(mean).max(1e-4));
    laid(model, parts, p, paint, m.height * 1.1)
}

/// A stand-in made of `parts` (see `Part`; `first` its first model), `tall` at most, in the
/// colour `paint` (linear, its bark's: the parts are opaque).
fn laid(first: FoliageModelId, parts: Vec<Part>, p: &Painting, paint: [f32; 3], tall: f32) -> Option<StandIn> {
    if parts.is_empty() {
        return None;
    }
    let size = p.length.max(p.breadth);
    Some(StandIn {
        models: vec![(first, [1.0; 3])],
        leaf: paint,
        bark: paint,
        heights: vec![tall],
        sizes: vec![size],
        stands: Stands::Scenery,
        lies: false,
        seated: false,
        reaches: vec![size * 0.5],
        plan: None,
        varied: false,
        light: [0.0; 3],
        dark: false,
        yaw: None,
        offset: [0.0; 2],
        parts,
        snow: 0.0,
    })
}

/// TA Reborn's own feature's stand-in (its `rebornmodel`, see tools/features/festive.py): the
/// model as it was made, its painting drawn from it (so neither stretched nor lowered), turned as
/// painted (to the south), in its own colours (`FoliageLibrary::own_colours`) and snow.
fn own_stand_in(library: &FoliageLibrary, name: &str) -> Option<StandIn> {
    let m = library.id(name)?;
    let model = library.get(m);
    let own = model.own.unwrap_or_default();
    let (leaf, bark) = library.own_colours(&own);
    Some(StandIn {
        models: vec![(m, [1.0; 3])],
        leaf,
        bark,
        heights: vec![model.height],
        sizes: vec![model.height.max(model.width)],
        stands: Stands::Scenery,
        lies: false,
        // (A boulder set on the slope it stands on.)
        seated: own.bark.is_some(),
        reaches: vec![model.width * 0.42],
        plan: None,
        varied: false,
        light: own.light,
        dark: true,
        yaw: Some(0.0),
        offset: [0.0; 2],
        parts: Vec::new(),
        snow: own.snow,
    })
}

/// A city's building's stand-in (`building`; `p` its painting): the model as it was made, which fills the
/// feature's footprint and has its painting's colours (see `ta_render`'s city.rs), square to the map as
/// painted. None for another building under its name (a mod's): it covers other ground, where its walls stop
/// no shots either (`ta_sim::city_building_cells`), or its painting shows a house of another width.
fn city_stand_in(library: &FoliageLibrary, def: &FeatureDef, p: &Painting) -> Option<StandIn> {
    let name = building(def)?;
    let m = library.id(&name)?;
    let model = library.get(m);
    let built = model.built?;
    let plan = [def.footprint_x, def.footprint_z].map(|cells| cells as f32 * 8.0);
    let whole = name.len() == "city_00".len();
    let its_ground = name.strip_prefix("city_").and_then(ta_sim::city_building_cells) == Some((def.footprint_x, def.footprint_z));
    if !its_ground || (whole && (model.width - p.width).abs() > model.width * 0.06) {
        return None;
    }
    Some(StandIn {
        models: vec![(m, [1.0; 3])],
        leaf: built.paint,
        bark: built.stone,
        heights: vec![model.height],
        sizes: vec![model.height.max(model.width)],
        stands: Stands::Building,
        lies: false,
        seated: false,
        reaches: vec![model.width * 0.5],
        plan: Some(plan),
        varied: false,
        light: [0.0; 3],
        dark: true,
        yaw: Some(0.0),
        offset: [0.0; 2],
        parts: Vec::new(),
        snow: 0.0,
    })
}

/// How high the foot of a building is that covers the ground `plan` (half its width, half its depth) round
/// `at`, where the ground is as high as `drawn` says: as high as at its middle, or so low that nothing of
/// its foot, which goes on for [`CITY_FOOT`] under it, hangs over ground that falls away.
fn building_seat(at: [f32; 3], plan: [f32; 2], drawn: impl Fn(f32, f32) -> f32) -> f32 {
    let along = [-1.0f32, -0.5, 0.0, 0.5, 1.0];
    let places = along.iter().flat_map(|&x| along.iter().map(move |&z| [x, z]));
    let lowest = places.map(|[x, z]| drawn(at[0] + x * plan[0], at[2] + z * plan[1])).fold(f32::INFINITY, f32::min);
    at[1].min(lowest + CITY_FOOT)
}

/// How far the walls of every one of the city's buildings go on under its foot.
const CITY_FOOT: f32 = 4.0;

/// Where a part of a stand-in laid along its painting's lines (see `Part`) lies, at the feature's
/// place `at` (east, south): its foot's height (between the ground's at its ends, or the ground's
/// at its middle if it has no reach) and the slope it follows (its rise for a unit east and
/// south).
fn seat_part(ground: &Ground, at: [f32; 2], part: &Part) -> (f32, [f32; 2]) {
    let (x, z) = (at[0] + part.at[0], at[1] + part.at[1]);
    if part.reach <= 0.0 {
        return (ground.drawn(x, z), [0.0; 2]);
    }
    let (dx, dz) = (part.way[0] * part.reach, part.way[1] * part.reach);
    let (h0, h1) = (ground.drawn(x - dx, z - dz), ground.drawn(x + dx, z + dz));
    let rise = (h1 - h0) / (2.0 * part.reach);
    ((h0 + h1) * 0.5, [part.way[0] * rise, part.way[1] * rise])
}

/// How one plant of a kind grows at its place: TA's forests were the same few paintings over
/// and over, and their models' copies stood in rows of identical balls. Each is a little bigger
/// or smaller, broader or taller (its model), its leaves lighter or darker, more olive or bluer
/// than its painting, a little more often olive (its model's leaves, and its painting in the
/// perspective camera, so the two still hand over as one).
#[derive(Clone, Copy, Debug)]
struct Variety {
    across: f32,
    up: f32,
    tint: [f32; 3],
}

impl Variety {
    /// The plant at a place (`h`, its place's hash).
    fn at(h: u32) -> Variety {
        let g = h.wrapping_mul(0x9e37_79b9) ^ (h >> 13);
        let unit = |k: u32| ((g >> (8 * k)) & 255) as f32 / 255.0;
        let across = 0.9 + 0.2 * unit(0);
        let tone = 0.86 + 0.24 * unit(2);
        let warm = unit(3) - 0.35;
        Variety { across, up: across * (0.93 + 0.14 * unit(1)), tint: [tone * (1.0 + 0.3 * warm), tone, tone * (1.0 - 0.35 * warm)] }
    }
}

/// How a rock at `p` stands on a slope or a plateau's edge: its foot following the slope's plane
/// (most of the way: it stays upright, see `place` in foliage.wgsl), and sunk by what of the
/// ground within `reach` of its foot falls away below that plane, so none of it hangs out over
/// the drop with its underside in view above its shadow. Its foot's height, and the slope (the
/// ground's rise for a unit east and south).
fn rock_seat(ground: &Ground, p: [f32; 3], reach: f32) -> (f32, [f32; 2]) {
    const FOLLOW: f32 = 0.75;
    const STEEPEST: f32 = 0.7;
    let round: [(f32, f32, f32); 8] = std::array::from_fn(|k| {
        let (s, c) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        (c, s, ground.drawn(p[0] + c * reach, p[2] + s * reach) - p[1])
    });
    // (The plane through the eight: over eight even directions the sum of cos² is 4.)
    let mut slope = round.iter().fold([0.0f32; 2], |g, &(c, s, h)| [g[0] + c * h, g[1] + s * h]).map(|g| g / (4.0 * reach.max(1.0)) * FOLLOW);
    let steep = (slope[0] * slope[0] + slope[1] * slope[1]).sqrt();
    if steep > STEEPEST {
        slope = slope.map(|g| g * STEEPEST / steep);
    }
    let below = round.iter().map(|&(c, s, h)| h - (slope[0] * c + slope[1] * s) * reach).fold(0.0f32, f32::min);
    (p[1] + below, slope)
}

/// Where a feature stands, on the ground as it is drawn.
fn on_ground(ground: &Ground, f: &Feature) -> [f32; 3] {
    let mut p = f.pos.to_f32();
    p[1] += ground.offset(Vec3::from_array(p));
    p
}

/// A feature with its 3D stand-in, as it stands and grows at its place.
struct Grown<'a> {
    stand_in: &'a StandIn,
    /// Which of the stand-in's models it is.
    pick: usize,
    /// Its place's hash.
    place: u32,
    /// A plant as it grows there; its painting too.
    variety: Option<Variety>,
    height: f32,
    /// How far it reaches round its middle.
    radius: f32,
    /// How its painting hands over to it.
    over: HandOver,
}

impl<'a> Grown<'a> {
    /// The feature `f` standing at `p`, if there is a stand-in for its painting.
    fn of(v: &'a FeatureVisual, f: &Feature, p: [f32; 3]) -> Option<Grown<'a>> {
        let si = v.stand_in.as_ref()?;
        let place = (f.origin.0 as u32).wrapping_mul(73_856_093) ^ (f.origin.1 as u32).wrapping_mul(19_349_663);
        let variety = si.varied.then(|| Variety::at(place));
        let pick = (place >> 4) as usize % si.models.len();
        let height = si.heights[pick] * variety.map_or(1.0, |v| v.up);
        let middle = Vec3::new(p[0] + si.offset[0], p[1] + height * 0.5, p[2] + si.offset[1]);
        // Include plant variety and wind at the edge of the view as well as the
        // static shape. The model's nominal width omits its few farthest twigs.
        let radius = si.sizes[pick] * variety.map_or(0.9, |v| 0.9 * v.across.max(v.up)) + height * 0.1;
        Some(Grown { stand_in: si, pick, place, variety, height, radius, over: HandOver::new(middle, si.sizes[pick], si.stands, place) })
    }

    fn model(&self) -> FoliageModelId {
        self.stand_in.models[self.pick].0
    }

    fn yaw(&self) -> f32 {
        self.stand_in.yaw.unwrap_or((self.place % 6283) as f32 / 1000.0)
    }

    fn scale(&self) -> [f32; 3] {
        let [x, y, z] = self.stand_in.models[self.pick].1;
        self.variety.map_or([x, y, z], |v| [x * v.across, y * v.up, z * v.across])
    }

    /// Where the middle of its `crown` (its model's) is from its foot.
    fn crown(&self, crown: &[f32; 4]) -> Vec3 {
        let (sin, cos) = self.yaw().sin_cos();
        let l = Vec3::new(crown[0], crown[1], crown[2]) * Vec3::from(self.scale());
        Vec3::new(l.x * cos + l.z * sin, l.y, -l.x * sin + l.z * cos)
    }

    /// Calls `each` with its models, whole, set on the `ground` at `p`: the one, or all those laid
    /// along its painting's lines.
    fn models(&self, p: [f32; 3], ground: &Ground, mut each: impl FnMut(FoliageModelId, FoliageInstance)) {
        let si = self.stand_in;
        let leaf = self.variety.map_or(si.leaf, |v| [0, 1, 2].map(|i| si.leaf[i] * v.tint[i]));
        let (leaf, bark) = ([leaf[0], leaf[1], leaf[2], 0.0], [si.bark[0], si.bark[1], si.bark[2], 0.0]);
        if si.parts.is_empty() {
            let (mut foot, mut slope) = ([p[0] + si.offset[0], p[1], p[2] + si.offset[1]], [0.0; 2]);
            if si.seated {
                (foot[1], slope) = rock_seat(ground, foot, si.reaches[self.pick]);
            } else if let Some(plan) = si.plan {
                foot[1] = building_seat(foot, plan, |x, z| ground.drawn(x, z));
            }
            each(
                self.model(),
                FoliageInstance {
                    pos: foot,
                    yaw: self.yaw(),
                    scale: self.scale(),
                    fade: 1.0,
                    leaf,
                    bark,
                    extra: [self.height, if si.lies { 1.0 } else { 0.0 }, slope[0], slope[1]],
                    light: [si.light[0], si.light[1], si.light[2], if si.dark { 1.0 } else { 0.0 }],
                    snow: si.snow,
                },
            );
            return;
        }
        // Laid along its painting's lines: each part on the ground where it lies.
        for part in &si.parts {
            let (foot, slope) = seat_part(ground, [p[0], p[2]], part);
            each(
                part.model,
                FoliageInstance {
                    pos: [p[0] + part.at[0], foot, p[2] + part.at[1]],
                    yaw: (-part.way[1]).atan2(part.way[0]),
                    scale: part.scale,
                    fade: 1.0,
                    leaf,
                    bark,
                    extra: [self.height, 0.0, slope[0], slope[1]],
                    light: [0.0; 4],
                    snow: 0.0,
                },
            );
        }
    }
}

/// Whether the features that stay as they are lie on the graphics card (`TA_KEEP_FEATURES=0`: every
/// one drawn frame by frame, to compare: the pictures are the same).
fn keeps_features() -> bool {
    static KEEPS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *KEEPS.get_or_init(|| std::env::var("TA_KEEP_FEATURES").map_or(true, |v| v != "0"))
}

/// Has `index` in the list `on` it (in order), or not.
fn list(of: &mut Vec<u32>, index: u32, on: bool) {
    match (of.binary_search(&index), on) {
        (Err(at), true) => of.insert(at, index),
        (Ok(at), false) => {
            of.remove(at);
        }
        _ => {}
    }
}

/// How many features may be drawn frame by frame that the card could keep, before all are handed
/// over again (which takes some milliseconds).
const MOST_SETTLED: usize = 2048;

/// How far round the view (world units) the features are looked over.
const MARGIN: f32 = 96.0;

/// Features `FeatureView::update` weighs on one core at a time.
const FEATURE_BATCH: usize = 1024;

/// What `FeatureView::update` weighs the features in view against.
struct Look<'a> {
    sim: &'a Sim,
    known: &'a crate::fog::Memory,
    ground: &'a Ground<'a>,
    time: f32,
    view_min: Vec2,
    view_max: Vec2,
    view: &'a FoliageView,
    waiting: &'a [usize],
}

/// A batch of features as `FeatureView::update` found them: what each list of the view's gains
/// from them.
#[derive(Default)]
struct Found {
    decals: Vec<SpriteInstance>,
    billboards: Vec<SpriteInstance>,
    lying: Vec<SpriteInstance>,
    deposits: Vec<Deposit>,
    foliage: Vec<(FoliageModelId, f32, FoliageInstance)>,
    flames: Vec<(usize, Vec3)>,
}

/// The features (standing or not), in index order, that may lie in the ground rectangle `min`..`max`:
/// every one that does among them.
fn features_in(sim: &Sim, min: Vec2, max: Vec2) -> Vec<u32> {
    let (centre, half) = ((min + max) * 0.5, (max - min) * 0.5);
    let at = ta_sim::FxVec3::new(ta_sim::Fx::from_f32(centre.x), ta_sim::Fx::ZERO, ta_sim::Fx::from_f32(centre.y));
    let mut near = Vec::new();
    sim.features_near(at, ta_sim::Fx::from_f32(half.max_element().max(0.0) + 1.0), &mut near);
    near
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source_ground_sink(model: &ta_formats::model3do::Model3do) -> f32 {
        let mut rest = Vec::<Mat4>::new();
        for piece in &model.pieces {
            let [x, y, z] = piece.offset;
            let local = Mat4::from_translation(Vec3::new(x as f32, y as f32, -(z as f32)) / ta_formats::model3do::FIXED_ONE);
            rest.push(piece.parent.map_or(local, |p| rest[p] * local));
        }
        model_ground_sink(&rest, &crate::scene::PieceSurface::of(model))
    }

    /// A card that writes down what it is told.
    #[derive(Default)]
    struct Told {
        holds: Option<(u64, bool)>,
        /// The features it was given, time after time; those taken off it, and those placed anew with their heights.
        taken: Vec<Vec<u32>>,
        struck: Vec<u32>,
        placed: Vec<(u32, f32)>,
    }

    impl Keeper for Told {
        fn holds(&self) -> Option<(u64, bool)> {
            self.holds
        }

        fn take(&mut self, owner: u64, features: &Features, draped: bool) {
            self.holds = Some((owner, draped));
            self.taken.push(features.list.iter().map(|f| f.index).collect());
        }

        fn strike(&mut self, index: u32) {
            self.struck.push(index);
        }

        fn place(&mut self, features: &Features) {
            self.placed.extend(features.list.iter().map(|f| (f.index, f.painting.as_ref().unwrap().0.pos[1])));
        }
    }

    /// A battle on flat ground with trees that burn to stumps, a rock, a lantern, a wreck, a metal deposit and a
    /// thing nothing is drawn of, and how they are drawn.
    fn grounds() -> (Sim, FeatureView) {
        let dir = std::env::temp_dir().join(format!("ta-features-{}-{:?}", std::process::id(), std::thread::current().id()));
        std::fs::create_dir_all(dir.join("features")).unwrap();
        let kind = |name: &str, keys: &str| format!("[{name}]\n{{\nfootprintx=2;\nfootprintz=2;\n{keys}\n}}\n");
        let kinds = [
            kind("TREE", "flamable=1;burnmin=1;burnmax=1;sparktime=1000;featureburnt=STUMP;"),
            kind("STUMP", ""),
            kind("ROCK", ""),
            kind("LANTERN", ""),
            kind("RACK", ""),
            kind("WRECK", ""),
            kind("DEPOSIT", "metal=20;indestructible=1;"),
            kind("NOTHING", ""),
            kind("FLAG", ""),
            kind("GEYSER", ""),
            kind("WHEEL", ""),
        ];
        std::fs::write(dir.join("features").join("all.tdf"), kinds.concat()).unwrap();
        let mut vfs = Vfs::new();
        vfs.mount_mod_dir(&dir, "test").unwrap();
        let data = std::sync::Arc::new(ta_data::GameData::load(&vfs));
        std::fs::remove_dir_all(&dir).ok();
        let types = std::sync::Arc::new(ta_sim::UnitTypes::compile(&data, &|_| None));
        const SIDE: usize = 256;
        let map = ta_formats::tnt::TntMap {
            width: SIDE as u32, height: SIDE as u32, sea_level: 0, tiles: Vec::new(), tile_map: Vec::new(), heights: vec![60; SIDE * SIDE],
            features: vec![ta_formats::tnt::FEATURE_NONE; SIDE * SIDE], feature_names: Vec::new(), minimap: Default::default(), flags: Vec::new(),
        };
        let player = ta_sim::PlayerSetup { side: "ARM".into(), color: 0, start: ta_sim::FxVec3::ZERO, metal: ta_sim::Fx::ZERO, energy: ta_sim::Fx::ZERO, ai: false };
        let sim = Sim::new(types, data, &map, &ta_data::MapInfo::default(), 0, &[player], 7);
        let painted = |frame: u32, upright: bool| FeatureVisual { frames: vec![SpriteId(frame)], upright, ..Default::default() };
        let visuals = [
            ("TREE", FeatureVisual { sways: true, ..painted(1, true) }),
            ("STUMP", painted(2, true)),
            ("ROCK", painted(3, true)),
            ("LANTERN", FeatureVisual { light: Some(([1.0; 3], 100.0, 30.0)), ..painted(4, true) }),
            ("RACK", FeatureVisual { fireworks: true, ..painted(6, true) }),
            ("WRECK", FeatureVisual { model: Some(0), ..Default::default() }),
            ("DEPOSIT", FeatureVisual { lode: Some(0), ..painted(5, false) }),
            ("NOTHING", FeatureVisual::default()),
            // (Pictures shown in turn: three that stand, as they lie in the atlas and otherwise, and one that lies flat.)
            ("FLAG", FeatureVisual { frames: [7, 8, 9].map(SpriteId).into(), ..painted(7, true) }),
            ("GEYSER", FeatureVisual { frames: [10, 12, 11].map(SpriteId).into(), ..painted(10, true) }),
            ("WHEEL", FeatureVisual { frames: [13, 14, 15].map(SpriteId).into(), ..painted(13, false) }),
        ];
        let visuals = visuals.into_iter().map(|(name, visual)| (sim.data.feature_id(name).expect(name), visual)).collect();
        let mut view = FeatureView::of(visuals, Vec::new(), 260.0);
        (view.modern, view.reborn) = (true, true);
        (sim, view)
    }

    fn put(sim: &mut Sim, name: &str, x: i64, z: i64) -> u32 {
        sim.place_feature(name, ta_sim::FxVec3::from_ints(x, 0, z), 0).expect(name) as u32
    }

    /// The card is given what stays as it is, once; what happens to a feature takes it off the card, and it is drawn
    /// frame by frame from then on, for as long as there is anything of it; so is what is made during the battle.
    #[test]
    fn the_card_keeps_what_stays_as_it_is() {
        let (mut sim, mut view) = grounds();
        let mut card = Told::default();
        let kinds = ["TREE", "ROCK", "WRECK", "TREE", "LANTERN", "NOTHING", "TREE"];
        let made: Vec<u32> = kinds.iter().enumerate().map(|(k, name)| put(&mut sim, name, 200 + 300 * k as i64, 500)).collect();
        assert_eq!(made, [0, 1, 2, 3, 4, 5, 6]);
        view.keep(&sim, &mut card, None);
        assert_eq!((&card.taken[..], &view.loose[..], &view.lit[..]), (&[vec![0, 1, 3, 4, 6]][..], &[2][..], &[4][..]), "a wreck's model is the scene's; of the sixth there is nothing");
        // Nothing happens: nothing is told.
        for _ in 0..3 {
            sim.step(&[]);
            view.keep(&sim, &mut card, None);
        }
        assert_eq!((card.taken.len(), card.struck.len(), card.placed.len()), (1, 0, 0));
        // A tree catches fire; a rock is laid beside it, and a lantern.
        assert_eq!(sim.ignite_around(ta_sim::FxVec3::from_ints(200, 0, 500), ta_sim::Fx::from_int(40)), 1);
        let (rock, lantern) = (put(&mut sim, "ROCK", 900, 900), put(&mut sim, "LANTERN", 1200, 900));
        view.keep(&sim, &mut card, None);
        assert_eq!((card.taken.len(), &card.struck[..], &view.loose[..], &view.lit[..]), (1, &[0, rock, lantern][..], &[0, 2, rock, lantern][..], &[4, lantern][..]));
        // It burns down: its stump stands there in its place.
        for _ in 0..60 {
            sim.step(&[]);
            view.keep(&sim, &mut card, None);
        }
        let stump = sim.features.len() as u32 - 1;
        assert!(!sim.features[0].alive && sim.features[stump as usize].alive && stump == lantern + 1);
        assert_eq!((card.taken.len(), &view.loose[..], view.settled), (1, &[2, rock, lantern, stump][..], 3), "the card could keep three of them now");
        assert_eq!(card.struck.iter().filter(|&&index| index == 0).count(), 2, "afire, then gone");
        // The whole of them given anew: seen another way; after a jump in the battle; when it holds another's.
        view.reborn = false;
        view.keep(&sim, &mut card, None);
        assert_eq!((card.taken.last().unwrap(), &view.loose[..], view.settled), (&vec![1, 3, 4, 6, rock, lantern, stump], &[2][..], 0));
        view.forget();
        assert!(view.loose.is_empty() && view.lit.is_empty());
        view.keep(&sim, &mut card, None);
        card.holds = Some((view.owner + 1, true));
        view.keep(&sim, &mut card, None);
        assert_eq!((card.taken.len(), &view.lit[..]), (4, &[4, lantern][..]));
        assert_eq!(card.holds, Some((view.owner, true)));
        view.modern = false;
        view.keep(&sim, &mut card, None);
        assert_eq!((card.taken.len(), card.holds), (5, Some((view.owner, false))), "from TA's camera");
        view.keep(&sim, &mut card, None);
        assert_eq!(card.taken.len(), 5);
    }

    /// The card shows pictures in turn by itself where they stand and lie one after another in the atlas; a deposit is metal in
    /// the ground, and drawn anew in every picture (its painting where the ground is painted, and off the metal, stays as
    /// it is).
    #[test]
    fn what_changes_from_picture_to_picture_is_not_kept() {
        let (mut sim, mut view) = grounds();
        let kinds = ["FLAG", "GEYSER", "WHEEL", "DEPOSIT", "DEPOSIT"];
        for (k, name) in kinds.iter().enumerate() { put(&mut sim, name, 200 + 300 * k as i64, 500); }
        let [flag, geyser, wheel, deposit, plain] = [0u32, 1, 2, 3, 4];
        let (x, z) = sim.features[deposit as usize].origin;
        sim.world.set_metal(x, z, 90);
        let mut card = Told::default();
        view.keep(&sim, &mut card, None);
        assert_eq!((card.taken.last().unwrap(), &view.loose[..]), (&vec![flag, plain], &[geyser, wheel, deposit][..]));
        view.reborn = false;
        view.keep(&sim, &mut card, None);
        assert_eq!((card.taken.last().unwrap(), &view.loose[..]), (&vec![flag, deposit, plain], &[geyser, wheel][..]), "TA's painted ground has it painted");
        (view.reborn, view.modern) = (true, false);
        view.keep(&sim, &mut card, None);
        assert_eq!((card.taken.last().unwrap(), &view.loose[..]), (&vec![flag, deposit, plain], &[geyser, wheel][..]), "and so has TA's camera");
    }

    /// Another copy of the battle, of a time when there were fewer features: what is known of the later one is not taken for
    /// what is there now.
    #[test]
    fn a_battle_with_fewer_features_is_given_anew() {
        let (mut sim, mut view) = grounds();
        let mut card = Told::default();
        for k in 0..3 { put(&mut sim, "ROCK", 300 + 300 * k, 500); }
        view.keep(&sim, &mut card, None);
        let (mut earlier, _) = grounds();
        put(&mut earlier, "TREE", 300, 500);
        assert_eq!(earlier.feature_changes().count(), sim.feature_changes().count(), "nothing else tells them apart");
        view.keep(&earlier, &mut card, None);
        assert_eq!(card.taken, [vec![0, 1, 2], vec![0]]);
    }

    /// Where the ground is levelled, what the card keeps there is told its new height, and nothing else is.
    #[test]
    fn what_stands_on_levelled_ground_stands_on_it_anew() {
        let (mut sim, mut view) = grounds();
        let mut card = Told::default();
        let (near, wreck, far) = (put(&mut sim, "TREE", 1000, 1000), put(&mut sim, "WRECK", 1040, 1000), put(&mut sim, "ROCK", 3000, 3000));
        view.keep(&sim, &mut card, None);
        assert_eq!((&card.taken[0][..], &view.loose[..]), (&[near, far][..], &[wreck][..]));
        view.keep(&sim, &mut card, Some([1040.0, 1040.0, 1100.0, 1100.0]));
        assert_eq!(card.placed.iter().map(|&(index, _)| index).collect::<Vec<_>>(), [near], "a rock or a pipe is set by the ground some way round it");
        assert!((card.placed[0].1 - 60.2).abs() < 0.01, "on the ground: {:?}", card.placed);
        view.keep(&sim, &mut card, Some([2000.0, 2000.0, 2100.0, 2100.0]));
        assert_eq!((card.placed.len(), card.taken.len(), card.struck.len()), (1, 1, 0));
    }

    /// Shells burst high over the view's edges: racks before and behind a wide view send theirs up too, as far as
    /// the view is wide; those further off, and those that are gone, do not.
    #[test]
    fn racks_round_a_wide_view_send_up_their_shells() {
        let (mut sim, mut view) = grounds();
        let places = [(2000, 2000), (2000, 3150), (2000, 3250), (3150, 2000), (3250, 2000), (2100, 2000)];
        let racks: Vec<u32> = places.iter().map(|&(x, z)| put(&mut sim, "RACK", x, z)).collect();
        put(&mut sim, "LANTERN", 1900, 2000);
        view.keep(&sim, &mut Told::default(), None);
        let wide = (Vec2::new(1000.0, 1800.0), Vec2::new(3000.0, 2200.0));
        let shown = |view: &FeatureView, sim: &Sim| view.fireworks_in_view(sim, wide).iter().map(|&(index, _)| index as u32).collect::<Vec<_>>();
        assert_eq!(shown(&view, &sim), [racks[0], racks[1], racks[3], racks[5]]);
        let at = view.fireworks_in_view(&sim, wide)[0].1;
        assert_eq!(at, Vec3::new(2000.0, 70.0, 2000.0), "ten over the ground, which lies at sixty");
        sim.features[racks[5] as usize].alive = false;
        assert_eq!(shown(&view, &sim), [racks[0], racks[1], racks[3]]);
    }

    /// A forest burnt down stands there as stumps for good: once there are many the card takes them all.
    #[test]
    fn a_forest_of_stumps_goes_back_to_the_card() {
        let (mut sim, mut view) = grounds();
        let mut card = Told::default();
        put(&mut sim, "ROCK", 100, 100);
        view.keep(&sim, &mut card, None);
        for k in 0..MOST_SETTLED as i64 {
            put(&mut sim, "STUMP", 200 + 40 * (k % 80), 200 + 40 * (k / 80));
        }
        view.keep(&sim, &mut card, None);
        assert_eq!((card.taken.len(), view.loose.len(), view.settled), (1, MOST_SETTLED, MOST_SETTLED));
        put(&mut sim, "WRECK", 3500, 3500);
        view.keep(&sim, &mut card, None);
        assert_eq!((card.taken.len(), view.loose.len()), (1, MOST_SETTLED + 1), "a wreck is none the card could keep");
        put(&mut sim, "STUMP", 3600, 3500);
        view.keep(&sim, &mut card, None);
        assert_eq!((card.taken.len(), card.taken[1].len(), view.loose.len(), view.settled), (2, MOST_SETTLED + 2, 1, 0));
    }

    #[test]
    fn every_world_has_boulders_of_its_own() {
        // (The worlds TA's rocks and the maps' name.)
        for world in ["greenworld", "desert", "wetdesert", "lush", "mars", "moon", "lava", "slate", "Archipelago", "", "a mod's"] {
            let kinds = boulders_of(world);
            assert_ne!(kinds[0], kinds[1], "{world}");
        }
        assert_eq!(boulders_of("Mars"), boulders_of("mars"));
        assert_ne!(boulders_of("mars"), boulders_of("moon"));
        assert_ne!(boulders_of("desert"), boulders_of("greenworld"));
    }

    #[test]
    fn wreck_ground_contact_follows_rest_hierarchy_and_ignores_selection_plate() {
        use ta_formats::model3do::{Model3do, Piece, Primitive};
        let fixed = |y: i32| [0, y * 65536, 0];
        let model = Model3do { pieces: vec![
            Piece { name: "root".into(), parent: None, offset: fixed(20), vertices: Vec::new(), primitives: Vec::new(), selection_primitive: None, children: vec![1] },
            Piece {
                name: "hull".into(), parent: Some(0), offset: fixed(3),
                vertices: vec![fixed(-14), fixed(-10), fixed(-8), fixed(-100), fixed(-101), fixed(-102)],
                primitives: vec![
                    Primitive { color_index: 0, indices: vec![3, 4, 5], texture: None },
                    Primitive { color_index: 0, indices: vec![0, 1, 2], texture: None },
                ],
                selection_primitive: Some(0), children: Vec::new(),
            },
        ] };
        assert_eq!(source_ground_sink(&model), 9.0);
        assert_eq!(grounded_model_y(30.0, 30.0, 35.0, 9.0), 26.0, "the hull bottom meets the drawn ground, including raised pads");
        assert_eq!(grounded_model_y(80.0, 30.0, 35.0, 9.0), 80.0, "an elevated or floating feature keeps its altitude");
        let mut buried = model;
        buried.pieces[0].offset = fixed(0);
        assert_eq!(source_ground_sink(&buried), 0.0, "do not expose deliberately buried geometry");
        assert_eq!(source_ground_sink(&Model3do::default()), 0.0);
    }

    /// A wreck lies as its unit faced when it died: its model turned by the feature's heading the
    /// way a unit's is by its own, heading 0 facing south (+z) and 16384 east (+x) (the wrecks
    /// were all drawn facing south, as if every unit had died facing that way).
    #[test]
    fn wrecks_lie_as_their_units_faced() {
        let at = Vec3::new(100.0, 20.0, 300.0);
        for (heading, front) in [(0, Vec3::Z), (16384, Vec3::X), (-32768, -Vec3::Z), (-16384, -Vec3::X)] {
            let root = model_root(at, heading);
            assert!((root.transform_point3(Vec3::ZERO) - at).length() < 1e-4, "stands where it lies");
            assert!((root.transform_vector3(Vec3::Z) - front).length() < 1e-4, "heading {heading}: its front to {front}");
        }
    }

    #[test]
    fn installed_reaper_wreck_has_ground_contact() {
        let Some(vfs) = install() else { return };
        let model = ta_formats::model3do::Model3do::parse(&vfs.read("objects3d/correap_dead.3do").unwrap()).unwrap();
        let sink = source_ground_sink(&model);
        assert!((sink - 9.0207).abs() < 0.01, "the Reaper's visible hull used to float nine units above its anchor: {sink}");
        let seated = grounded_model_y(40.0, 40.0, 40.0, sink);
        assert!((seated + sink - 40.0).abs() < 1e-4);
    }

    fn install() -> Option<Vfs> {
        let install = ta_vfs::install::discover(None).ok()?;
        let mut vfs = Vfs::new();
        vfs.mount_game_dir(&install.root, "base").ok()?;
        Some(vfs)
    }

    /// A feature's definition and its painting (its first frame).
    fn painted(vfs: &Vfs, data: &ta_data::GameData, palette: &Palette, name: &str) -> (FeatureDef, Painting) {
        let def = data.feature(name).unwrap_or_else(|| panic!("no feature {name}")).clone();
        let gaf = Gaf::parse(&vfs.read(&format!("anims/{}.gaf", def.filename.to_ascii_lowercase())).unwrap()).unwrap();
        let frame = gaf.entry(&def.seq_name).and_then(|e| e.frames.first()).unwrap_or_else(|| panic!("{name}: no frame"));
        (def.clone(), Painting::of(frame, palette).unwrap())
    }

    /// TA's own trees and rocks get the 3D stand-ins they look like; flat features, burnt trees
    /// and metal deposits stay painted. (Skipped without a TA install.)
    #[test]
    fn ta_trees_and_rocks_get_their_kinds() {
        let Some(vfs) = install() else {
            eprintln!("TA install not found; skipping");
            return;
        };
        let data = ta_data::GameData::load(&vfs);
        let palette = Palette::parse(&vfs.read("palettes/palette.pal").unwrap()).unwrap();
        use Kind::*;
        let kind = |name: &str| {
            let (def, p) = painted(&vfs, &data, &palette, name);
            // As the game does: a burnt tree by the tree that burns into it.
            let from = data.features.iter().find(|d| d.feature_burnt.eq_ignore_ascii_case(name) && !d.filename.is_empty()).map(|d| {
                let (def, p) = painted(&vfs, &data, &palette, &d.name);
                kind_of(&def, &p, None).unwrap()
            });
            kind_of(&def, &p, from)
        };
        let expect = [
            ("Tree1", Some(Broadleaf)),
            ("Tree2", Some(Broadleaf)),
            ("Tree3", Some(Broadleaf)),
            ("Tree4", Some(Conifer)),
            ("Tree5", Some(Conifer)),
            ("Tree6", Some(Conifer)),
            ("Tree1Dead", Some(DeadBroadleaf)),
            ("Tree4Dead", Some(DeadConifer)),
            ("Tree5Dead", Some(DeadConifer)),
            ("Lush04", Some(JungleCanopy)),
            ("Lush06", Some(JungleCanopy)),
            ("Lush02", Some(JungleTall)),
            ("LushTree01", Some(JungleTall)),
            ("Lush07", Some(Tuber)),
            ("Lush04crisp", Some(DeadJungle)),
            ("Lush02crisp", Some(DeadTall)),
            ("Lush08crisp", Some(DeadTuber)),
            ("Palm01", Some(Tropical)),
            ("ArchiTree04", Some(Tropical)),
            ("Palm04crisp", Some(DeadTropical)),
            ("Shrub3", Some(Bush)),
            ("lushfoliage01", Some(Fern)),
            ("Frond02", Some(Fern)),
            ("lushvine01", None),
            ("Frond02crisp", None),
            ("RockMetal1", None),
            ("Rockgone06", None),
            ("DryRock04", Some(Boulder)),
            ("MarsRock17", Some(Boulder)),
            ("LushRock05", Some(Boulder)),
            ("MoonRock09", Some(Boulder)),
            ("WetRock14", Some(Hoodoos)),
            ("WetRock04", Some(Hoodoos)),
            ("WetRock12", Some(Boulder)),
            ("LavaSpire002", Some(Spire)),
            ("FogStrata02", Some(Shards)),
            ("CrystalSpire11", Some(Crystal)),
            ("IceChunk05", Some(Ice)),
            ("AcidPlant01", Some(Gasbag)),
            ("LavaNode006", Some(Node)),
            ("MarsPlant01", Some(Tendrils)),
            ("MarsPlant02Crisp", Some(Tendrils)),
            ("MarsPlant01Gone", None),
            ("DryRock02Scar", None),
            ("DryRock10Scar", None),
            ("DryRock14Scar", None),
            ("Car06", Some(Car)),
            ("Car13", Some(Car)),
            ("Truck03", Some(Truck)),
            ("CarScar01", None),
            ("Pipe01", Some(Pipe)),
            ("Pipe13", Some(Pipe)),
            ("Pipe01Hole", None),
            ("Barrier09", Some(Barrier)),
            ("Barrier17", Some(Barrier)),
            ("widget01", Some(Dome)),
            ("widget06", Some(Dome)),
            ("widget07", Some(Relay)),
            ("widget10", Some(Relay)),
            ("widget11", Some(Optimizer)),
            ("widget16", Some(Optimizer)),
            ("DryRuin01", Some(Ruin)),
            ("DryRuin18", Some(Ruin)),
            ("Building14c", Some(Stumps)),
            ("Building12c", None),
            ("RockTeeth", Some(Rubble)),
        ];
        for (name, want) in expect {
            assert_eq!(kind(name), want, "{name}");
        }
    }

    /// TA's cars, pipes, barriers, ruins and low machines were painted lying (from TA's camera
    /// high above): the perspective camera lays them on the ground; towers, buildings, statues
    /// and the trees (3D stand-ins up close) stand. (Skipped without a TA install.)
    #[test]
    fn low_features_painted_from_above_lie_down() {
        let Some(mut vfs) = install() else {
            eprintln!("TA install not found; skipping");
            return;
        };
        vfs.mount_builtin();
        let data = ta_data::GameData::load(&vfs);
        let palette = Palette::parse(&vfs.read("palettes/palette.pal").unwrap()).unwrap();
        let lies = |name: &str| {
            let (def, p) = painted(&vfs, &data, &palette, name);
            def.height > 4.0 && painted_lying(&def, &p)
        };
        for name in ["Car08", "Car12", "Car13", "Car15", "Truck03", "Truck07", "Pipe01", "Pipe04", "Barrier09", "Barrier16", "Barrier04", "DryRuin01", "widget01", "widget08", "MoonCrater08", "MetalTower03"] {
            assert!(lies(name), "{name} stands");
        }
        for name in ["Tree1", "Tree4", "Building01", "Building05", "widget11", "MetalTower01", "Rail01", "comstat01", "Kelp-WithShadow"] {
            assert!(!lies(name), "{name} lies down");
        }
        // TA Reborn's own, for whoever plays the winter maps without 3D trees.
        for name in ["Presents1", "Sleigh", "IceLanterns"] {
            assert!(lies(name), "{name} stands");
        }
        for name in ["Cottage1", "Cottage2", "Cottage3", "LanternString", "ClockTower", "Snowman1", "GreatFir", "IceStar"] {
            assert!(!lies(name), "{name} lies down");
        }
    }

    /// A stand-in is as wide as its painting and, seen as TA shows things, as tall above its
    /// anchor (before trees are lowered, see `TREE_HEIGHT`); its colours are the painting's.
    #[test]
    fn stand_ins_fit_their_paintings() {
        let Some(vfs) = install() else {
            eprintln!("TA install not found; skipping");
            return;
        };
        let data = ta_data::GameData::load(&vfs);
        let palette = Palette::parse(&vfs.read("palettes/palette.pal").unwrap()).unwrap();
        let library = FoliageLibrary::load().unwrap();
        for name in ["Tree1", "Tree4", "Lush04", "Palm02", "MarsRock17"] {
            let (def, p) = painted(&vfs, &data, &palette, name);
            let kind = kind_of(&def, &p, None).unwrap();
            for m in library.variants(kind.prefix()) {
                let s = fit(&library, m, &p);
                let model = library.get(m);
                assert!((model.width * s[0] - p.width).abs() < 1.0, "{name} as {}: {} wide, painted {}", model.name, model.width * s[0], p.width);
                let shown = model.ta_height(s[0], s[1]);
                assert!((shown - p.above).abs() < 2.0 || s[1] / s[0] < 0.56 || s[1] / s[0] > 1.89, "{name} as {}: {shown} tall as TA shows it, painted {}", model.name, p.above);
            }
            // The leaves as bright as the painting's lit side (if a little less saturated), which
            // is brighter than the crown's mean.
            let si = stand_in(&library, kind, &p, true, &def.world).unwrap();
            let lum = |c: [f32; 3]| c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
            assert!((lum(si.leaf) - lum(p.crown_lit)).abs() < 1e-4, "{name}: leaves {:?}, painted {:?}", si.leaf, p.crown_lit);
        }
    }

    /// The fifteen buildings of TA's cities, each whole, wrecked and as a bare frame, have their models: as broad as
    /// the ground they cover and, seen as their painters' camera had it (sixty degrees up), as tall as painted. What a
    /// mod paints under one of their names is not taken for one. (Skipped without a TA install.)
    #[test]
    fn a_citys_buildings_are_their_models() {
        let Some(vfs) = install() else {
            eprintln!("TA install not found; skipping");
            return;
        };
        let data = ta_data::GameData::load(&vfs);
        let palette = Palette::parse(&vfs.read("palettes/palette.pal").unwrap()).unwrap();
        let (plain, library) = (FoliageLibrary::load().unwrap(), FoliageLibrary::load_with_city().unwrap());
        let mut models = std::collections::BTreeSet::new();
        for n in 1..=15 {
            for state in ["", "b", "c"] {
                let name = format!("Building{n:02}{state}");
                let (def, p) = painted(&vfs, &data, &palette, &name);
                let si = city_stand_in(&library, &def, &p).unwrap_or_else(|| panic!("{name} has no model: {} cells by {}, painted {} wide", def.footprint_x, def.footprint_z, p.width));
                let model = library.get(si.models[0].0);
                assert_eq!(model.name, format!("city_{n:02}{state}"));
                models.insert(model.name.clone());
                assert_eq!((si.models[0].1, si.yaw, si.offset, si.stands), ([1.0; 3], Some(0.0), [0.0; 2], Stands::Building));
                assert_eq!(si.plan, Some([def.footprint_x as f32 * 8.0, def.footprint_z as f32 * 8.0]));
                // (Its points are every third of its corners: the top of the roof is among them, or close.)
                let plan = si.plan.unwrap();
                assert!(model.points.iter().all(|q| q.x.abs() < plan[0] + 20.0 && q.z.abs() < plan[1] + 24.0), "{name} stands within its footprint");
                if state.is_empty() {
                    let front = model.points.iter().map(|q| q.z * 0.866 - q.y.max(0.0) * 0.5).fold(f32::MIN, f32::max);
                    let tall = model.points.iter().map(|q| q.y * 0.5 - q.z * 0.866).fold(f32::MIN, f32::max) + front;
                    assert!((tall - p.above - p.below).abs() < 0.13 * (p.above + p.below), "{name}: {tall} tall in the picture, painted {}", p.above + p.below);
                }
                assert!(city_stand_in(&plain, &def, &p).is_none(), "on a map without a city there are none");
                // (A house on other ground, by a cell or by as much again, across or down the map.)
                for (wider, deeper) in [(def.footprint_x, 0), (0, def.footprint_z), (1, 0), (0, 1)] {
                    let other = FeatureDef { footprint_x: def.footprint_x + wider, footprint_z: def.footprint_z + deeper, ..def.clone() };
                    assert!(city_stand_in(&library, &other, &p).is_none(), "{name}: {wider} cells wider, {deeper} deeper");
                }
                assert!((model.width - plan[0] * 2.0).abs() <= plan[0] * 0.4, "{name} is as wide as its ground");
                assert!(city_stand_in(&library, &FeatureDef { filename: "mybuildings".into(), ..def.clone() }, &p).is_none());
            }
            // (The scar it leaves is painted on the ground.)
            let (scar, p) = painted(&vfs, &data, &palette, &format!("Buildingscar{n:02}"));
            assert!(city_stand_in(&library, &scar, &p).is_none());
        }
        assert_eq!(models.len(), 45);
    }

    /// A house stands on the ground at its middle; where the ground falls away under a side or a corner of it, so much
    /// lower that its walls still reach it there.
    #[test]
    fn no_house_hangs_over_falling_ground() {
        let (at, plan) = ([500.0, 60.0, 700.0], [88.0, 80.0]);
        assert_eq!(building_seat(at, plan, |_, _| 60.0), 60.0);
        assert_eq!(building_seat(at, plan, |x, _| 60.0 + (x - 500.0) * 0.02), 60.0, "a little: its walls go on under its foot");
        let slope = building_seat(at, plan, |x, _| 60.0 + (x - 500.0) * 0.1);
        assert!((slope - (60.0 - 8.8 + CITY_FOOT)).abs() < 1e-3, "{slope}");
        let corner = building_seat(at, plan, |x, z| if x > 580.0 && z > 770.0 { 48.0 } else { 60.0 });
        assert_eq!(corner, 48.0 + CITY_FOOT, "the lowest corner");
        assert_eq!(building_seat(at, plan, |x, z| if (x - 500.0).hypot(z - 700.0) < 30.0 { 60.0 } else { 75.0 }), 60.0, "nor is it lifted by what rises round it");
    }

    /// Lists the features still painted lying (no 3D stand-in) on the install's maps, the most
    /// often placed first: what a low camera sees lying flat most. (Ignored; skipped without a
    /// TA install.)
    #[test]
    #[ignore]
    fn list_features_painted_lying() {
        let Some(mut vfs) = install() else {
            eprintln!("TA install not found; skipping");
            return;
        };
        vfs.mount_builtin();
        let data = ta_data::GameData::load(&vfs);
        let palette = Palette::parse(&vfs.read("palettes/palette.pal").unwrap()).unwrap();
        // Each feature's placements: (count, maps).
        let mut placed: std::collections::BTreeMap<String, (usize, std::collections::BTreeSet<String>)> = Default::default();
        for path in vfs.list("maps", Some("tnt"), false) {
            let Some(map) = vfs.read_opt(&path).and_then(|b| ta_formats::tnt::TntMap::parse(&b).ok()) else { continue };
            let name = path.trim_start_matches("maps/").trim_end_matches(".tnt").to_string();
            let wanted = std::env::var("TA_LYING_MAP").ok().filter(|m| m.eq_ignore_ascii_case(&name));
            for (cell, &slot) in map.features.iter().enumerate() {
                if let Some(f) = map.feature_names.get(slot as usize) {
                    if wanted.is_some() {
                        eprintln!("at {} {} {f}", (cell as u32 % map.width) * 16, (cell as u32 / map.width) * 16);
                    }
                    let e = placed.entry(f.to_ascii_lowercase()).or_default();
                    e.0 += 1;
                    e.1.insert(name.clone());
                }
            }
        }
        let mut rows = Vec::new();
        for (fname, (count, maps)) in &placed {
            let Some(def) = data.feature(fname) else { continue };
            if def.filename.is_empty() || def.height <= 4.0 || def.is_metal_deposit() {
                continue;
            }
            let Some(gaf) = vfs.read_opt(&format!("anims/{}.gaf", def.filename.to_ascii_lowercase())).and_then(|b| Gaf::parse(&b).ok()) else { continue };
            let Some(p) = gaf.entry(&def.seq_name).and_then(|e| e.frames.first()).and_then(|f| Painting::of(f, &palette)) else { continue };
            let kind = kind_of(def, &p, None);
            let lies = painted_lying(def, &p);
            if lies && kind.is_none() {
                rows.push((*count, def.name.clone(), def.world.clone(), def.category.clone(), def.description.clone(), format!("{}/{}", def.filename, def.seq_name), def.footprint_x, def.footprint_z, def.height, p.width, p.above, p.below, p.length, p.breadth, maps.iter().take(6).cloned().collect::<Vec<_>>().join(", ")));
            }
        }
        rows.sort_by_key(|r| std::cmp::Reverse(r.0));
        for r in &rows {
            eprintln!("{:6} {:18} world={:10} cat={:14} desc={:22} gaf={:24} fp={}x{} h={} w={} above={} below={} len={:.0} br={:.0} [{}]", r.0, r.1, r.2, r.3, r.4, r.5, r.6, r.7, r.8, r.9, r.10, r.11, r.12, r.13, r.14);
        }
        eprintln!("{} lying types, {} placements", rows.len(), rows.iter().map(|r| r.0).sum::<usize>());
    }

    /// TA's pipes and barriers are laid along their paintings' lines: every one of them gets its
    /// pieces, a row of barriers as many as it shows, a straight pipe a length of pipe capped at
    /// both ends. (Skipped without a TA install.)
    #[test]
    fn pipes_and_barriers_are_laid_along_their_paintings() {
        let Some(vfs) = install() else {
            eprintln!("TA install not found; skipping");
            return;
        };
        let data = ta_data::GameData::load(&vfs);
        let palette = Palette::parse(&vfs.read("palettes/palette.pal").unwrap()).unwrap();
        let library = FoliageLibrary::load().unwrap();
        let laid = |name: &str| {
            let (def, p) = painted(&vfs, &data, &palette, name);
            let gaf = Gaf::parse(&vfs.read(&format!("anims/{}.gaf", def.filename.to_ascii_lowercase())).unwrap()).unwrap();
            let f = gaf.entry(&def.seq_name).and_then(|e| e.frames.first()).unwrap();
            let strokes = crate::feature_strokes::trace(&f.image.opaque, f.image.width as usize, f.image.height as usize, [f.origin_x as f32, f.origin_y as f32]);
            match kind_of(&def, &p, None) {
                Some(Kind::Pipe) => pipework(&library, &p, &strokes),
                Some(Kind::Barrier) => barriers(&library, &p, &strokes),
                k => panic!("{name}: {k:?}"),
            }
            .unwrap_or_else(|| panic!("{name}: no stand-in"))
        };
        let count = |si: &StandIn, model: &str| si.parts.iter().filter(|q| q.model == library.id(model).unwrap()).count();
        for name in data.features.iter().filter(|d| d.height > 4.0 && ["pipes", "barriers"].iter().any(|c| d.category.eq_ignore_ascii_case(c))).map(|d| d.name.clone()) {
            let si = laid(&name);
            // Within the painting's reach of its place.
            assert!(si.parts.iter().all(|q| q.at[0].abs() < 90.0 && q.at[1].abs() < 90.0), "{name}: {:?}", si.parts);
        }
        let row = laid("Barrier10");
        assert_eq!(count(&row, "barrier_a"), 3);
        assert!(row.parts.iter().all(|q| (q.scale[0] - 1.0).abs() < 0.12 && q.way[0].abs() > 0.99), "{:?}", row.parts);
        let pipe = laid("Pipe04");
        assert_eq!(count(&pipe, "pipe_cap"), 2);
        assert!(count(&pipe, "pipe_run") >= 4 && count(&pipe, "pipe_collar") >= 2);
    }

    /// Draws the strokes traced through TA's pipes' and barriers' paintings over them, into
    /// `TA_STROKES_OUT` (ignored; skipped without a TA install).
    #[test]
    #[ignore]
    fn dump_painted_strokes() {
        let (Some(vfs), Ok(out)) = (install(), std::env::var("TA_STROKES_OUT")) else {
            eprintln!("TA install or TA_STROKES_OUT not found; skipping");
            return;
        };
        let data = ta_data::GameData::load(&vfs);
        let palette = Palette::parse(&vfs.read("palettes/palette.pal").unwrap()).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        let names: Vec<String> = data.features.iter().filter(|d| d.height > 4.0 && ["pipes", "barriers"].iter().any(|c| d.category.eq_ignore_ascii_case(c))).map(|d| d.name.clone()).collect();
        for name in names {
            let def = data.feature(&name).unwrap();
            let Some(gaf) = vfs.read_opt(&format!("anims/{}.gaf", def.filename.to_ascii_lowercase())).and_then(|b| Gaf::parse(&b).ok()) else { continue };
            let Some(frame) = gaf.entry(&def.seq_name).and_then(|e| e.frames.first()) else { continue };
            let img = &frame.image;
            let (w, h) = (img.width as usize, img.height as usize);
            let s = crate::feature_strokes::trace(&img.opaque, w, h, [frame.origin_x as f32, frame.origin_y as f32]);
            const K: u32 = 6;
            let mut pic = image::RgbaImage::new(w as u32 * K, h as u32 * K);
            for y in 0..h {
                for x in 0..w {
                    let c = if img.opaque[y * w + x] { let c = palette.rgba(img.pixels[y * w + x]); [c[0] / 2, c[1] / 2, c[2] / 2, 255] } else { [40, 0, 40, 255] };
                    for dy in 0..K {
                        for dx in 0..K {
                            pic.put_pixel(x as u32 * K + dx, y as u32 * K + dy, image::Rgba(c));
                        }
                    }
                }
            }
            let to_px = |p: [f32; 2]| [(p[0] + frame.origin_x as f32) * K as f32, (p[1] + frame.origin_y as f32) * K as f32];
            let mut dot = |p: [f32; 2], r: f32, c: [u8; 4]| {
                let q = to_px(p);
                let r = r * K as f32;
                for y in (q[1] - r).floor() as i32..=(q[1] + r).ceil() as i32 {
                    for x in (q[0] - r).floor() as i32..=(q[0] + r).ceil() as i32 {
                        if x >= 0 && y >= 0 && (x as u32) < pic.width() && (y as u32) < pic.height() && ((x as f32 - q[0]).powi(2) + (y as f32 - q[1]).powi(2)) <= r * r {
                            pic.put_pixel(x as u32, y as u32, image::Rgba(c));
                        }
                    }
                }
            };
            for k in &s.strokes {
                for wnd in k.points.windows(2) {
                    let n = (crate::feature_strokes::dist(wnd[0], wnd[1]) * 4.0).ceil().max(1.0) as usize;
                    for i in 0..=n {
                        let t = i as f32 / n as f32;
                        dot([wnd[0][0] + (wnd[1][0] - wnd[0][0]) * t, wnd[0][1] + (wnd[1][1] - wnd[0][1]) * t], 0.18, [0, 255, 0, 255]);
                    }
                }
                for p in &k.points {
                    dot(*p, 0.4, [255, 255, 0, 255]);
                }
                // Its half-width, at its middle.
                let mid = k.at(k.length() * 0.5);
                dot(mid, k.radius, [0, 160, 255, 90]);
            }
            for j in &s.junctions {
                dot(j.at, 0.6, [255, 0, 0, 255]);
            }
            eprintln!("{name}: {} strokes ({}), {} junctions", s.strokes.len(), s.strokes.iter().map(|k| format!("r {:.1} len {:.0} free {:?}", k.radius, k.length(), k.free)).collect::<Vec<_>>().join("; "), s.junctions.len());
            pic.save(format!("{out}/{name}.png")).unwrap();
        }
    }
}
