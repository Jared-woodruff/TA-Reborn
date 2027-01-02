//! What a feature's painting shows of it: its size, its shape and its colours, and which kind of tree,
//! rock or machine it is. TA paints them; the game stands models of its own in their places
//! (`ta_render::foliage`), and the sand table small ones ([`crate::growth`]).

use ta_data::feature::FeatureDef;
use ta_formats::gaf::GafFrame;
use ta_formats::image::Palette;

/// What kind of 3D model stands in for a feature's painting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Broadleaf,
    Conifer,
    /// A lush world's wide jungle giant, and its tall narrow trees.
    JungleCanopy,
    JungleTall,
    /// A swollen root mass with stems and pads of leaves (TA's Oolok trees).
    Tuber,
    /// An archipelago's branching trees with rosettes of big leaves.
    Tropical,
    DeadBroadleaf,
    DeadConifer,
    DeadJungle,
    DeadTall,
    DeadTuber,
    DeadTropical,
    Bush,
    /// Ground plants: a rosette of big leaves.
    Fern,
    Boulder,
    /// Tall standing rocks: lava worlds' spires, and narrower pillars.
    Spire,
    Pillar,
    /// Wet deserts' clusters of banded spires, rounded at their tops.
    Hoodoos,
    /// Slate worlds' fog strata: clusters of tall blades of rock.
    Shards,
    /// Crystal worlds' spires: crystals over a plate of crystal.
    Crystal,
    /// Ice worlds' chunks lying about.
    Ice,
    /// Acid worlds' gasbags, lava worlds' energy nodes, Mars plants.
    Gasbag,
    Node,
    Tendrils,
    /// Urban worlds' cars and trucks (painted from above, lying until their models take over).
    Car,
    Truck,
    /// Metal worlds' pipework and urban worlds' road barriers (painted from above, lying until
    /// the pieces laid along their lines take over).
    Pipe,
    Barrier,
    /// Urban worlds' transit nodes: a squat dome (painted from above, lying until it takes over).
    Dome,
    /// Their microwave relays: cabinets and a dish on a pad, turned as painted.
    Relay,
    /// Their climatic optimizers: stacked drums under a round head, a lamp in its face.
    Optimizer,
    /// What lies scattered (painted from above, lying until its pieces take over): desert ruins'
    /// masonry, urban ruins' broken pillars, rubble.
    Ruin,
    Stumps,
    Rubble,
}

impl Kind {
    /// The library's models of this kind are named `<prefix>...`.
    pub fn prefix(self) -> &'static str {
        match self {
            Kind::Broadleaf => "broadleaf_",
            Kind::Conifer => "conifer_",
            Kind::JungleCanopy => "jungle_canopy_",
            Kind::JungleTall => "jungle_tall_",
            Kind::Tuber => "tuber_",
            Kind::Tropical => "tropical_",
            Kind::DeadBroadleaf => "dead_broadleaf_",
            Kind::DeadConifer => "dead_conifer_",
            Kind::DeadJungle => "dead_jungle_",
            Kind::DeadTall => "dead_tall_",
            Kind::DeadTuber => "dead_tuber_",
            Kind::DeadTropical => "dead_tropical_",
            Kind::Bush => "bush_",
            Kind::Fern => "fern_",
            Kind::Boulder => "boulder_",
            Kind::Spire => "spire_",
            Kind::Pillar => "pillar_",
            Kind::Hoodoos => "hoodoos_",
            Kind::Shards => "shards_",
            Kind::Crystal => "crystal_",
            Kind::Ice => "ice_",
            Kind::Gasbag => "gasbag_",
            Kind::Node => "node_",
            Kind::Tendrils => "tendrils_",
            Kind::Car => "car_",
            Kind::Truck => "truck_",
            Kind::Pipe => "pipe_",
            Kind::Barrier => "barrier_",
            Kind::Dome => "transit_",
            Kind::Relay => "relay_",
            Kind::Optimizer => "optimizer_",
            Kind::Ruin => "block_",
            Kind::Stumps => "stump_",
            Kind::Rubble => "rubble_",
        }
    }

    /// Painted from above, lying in the perspective camera until its 3D stand-in takes over.
    pub fn painted_lying(self) -> bool {
        self.vehicle() || self.laid() || matches!(self, Kind::Dome | Kind::Relay)
    }

    /// Laid along its painting's lines, or set where its patches lie (see `Part`).
    pub fn laid(self) -> bool {
        matches!(self, Kind::Pipe | Kind::Barrier | Kind::Ruin | Kind::Stumps | Kind::Rubble)
    }

    /// A vehicle: stretched to its painting's length and breadth, turned as painted.
    pub fn vehicle(self) -> bool {
        matches!(self, Kind::Car | Kind::Truck)
    }

    /// Rock of some kind (its colour is all of its painting's; it stands as tall as painted).
    pub fn rock(self) -> bool {
        matches!(self, Kind::Boulder | Kind::Spire | Kind::Pillar | Kind::Hoodoos | Kind::Shards | Kind::Crystal | Kind::Ice | Kind::Node)
    }

    /// Stands as tall as painted (not lowered as trees are) and takes its colour from all of its
    /// painting.
    pub fn whole(self) -> bool {
        self.rock() || self.vehicle() || self.laid() || matches!(self, Kind::Gasbag | Kind::Tendrils | Kind::Dome | Kind::Relay | Kind::Optimizer)
    }

    /// What a living tree of this kind is once burnt.
    pub fn burnt(self) -> Option<Kind> {
        Some(match self {
            Kind::Broadleaf => Kind::DeadBroadleaf,
            Kind::Conifer => Kind::DeadConifer,
            Kind::JungleCanopy => Kind::DeadJungle,
            Kind::JungleTall => Kind::DeadTall,
            Kind::Tuber => Kind::DeadTuber,
            Kind::Tropical => Kind::DeadTropical,
            // (A burnt Mars plant keeps its shape, charred: its painting's colours.)
            Kind::Tendrils => Kind::Tendrils,
            _ => return None,
        })
    }

    /// Painted flat on the ground (bushes, ground plants): such a model keeps its own
    /// proportions, as wide as the painting.
    pub fn flat(self) -> bool {
        matches!(self, Kind::Bush | Kind::Fern)
    }

    /// Its shape must stay round (a gasbag's bag): it is scaled the same every way, and of its
    /// variants those whose height fits its painting are taken.
    pub fn round(self) -> bool {
        matches!(self, Kind::Gasbag)
    }

    pub fn dead(self) -> bool {
        matches!(self, Kind::DeadBroadleaf | Kind::DeadConifer | Kind::DeadJungle | Kind::DeadTall | Kind::DeadTuber | Kind::DeadTropical)
    }
}

/// Which of the fifteen buildings of TA's cities the feature `def` is painted as, by the name of the model
/// that stands in for it (`ta_render`'s city.rs): whole (`city_07`), as a wreck (`city_07b`) or the bare
/// frame that is left of that (`city_07c`).
pub fn building(def: &FeatureDef) -> Option<String> {
    let painted = def.seq_name.to_ascii_lowercase();
    let (number, state) = [("ur-building", ""), ("u-buildwreck", "b"), ("u-gird", "c")].into_iter().find_map(|(of, state)| Some((painted.strip_prefix(of)?.parse::<u8>().ok()?, state)))?;
    ((1..=15).contains(&number) && def.filename.to_ascii_lowercase().starts_with("ur-buildings")).then(|| format!("city_{number:02}{state}"))
}

/// What a feature's painting (its first frame) shows: how wide it is and how far it reaches above
/// its anchor (its foot on the ground), how narrow its top is, and its colours.
#[derive(Clone, Copy, Debug, Default)]
pub struct Painting {
    pub width: f32,
    pub above: f32,
    /// How far it reaches below its anchor.
    pub below: f32,
    /// The painted width a sixth of the way down from its top, over the widest.
    pub top_width: f32,
    /// Mean colours (linear): of the brighter part of its upper three quarters (a tree's crown:
    /// the three fifths of its pixels most lit, its lit side without the shade TA painted in), of
    /// its lowest rows (the trunk at its foot) and of all of it.
    pub crown_lit: [f32; 3],
    pub foot: [f32; 3],
    pub all: [f32; 3],
    /// And of the brighter part of all of it (as `crown_lit`).
    pub all_lit: [f32; 3],
    /// How many pixels its lowest rows have.
    pub foot_pixels: usize,
    /// Of its top third (a crystal spire's crystals over their plate).
    pub top: [f32; 3],
    /// Of its blue pixels, if it has a few (a crystal's light: an energy node's glowing tips).
    pub accent: Option<[f32; 3]>,
    /// Of the warm pixels of its upper three fifths, if it has enough (an energy node's tubes).
    pub warm: Option<[f32; 3]>,
    /// Of its pixels neither warm nor blue, if it has enough (the rock an energy node's tubes
    /// stand out of).
    pub rock: Option<[f32; 3]>,
    /// Of the brighter three fifths of its pixels not blue (a vehicle's paint, not its glass).
    pub body: [f32; 3],
    /// Its shape (painting pixels, x east and y south): the middle of its pixels from its anchor,
    /// the way its longest runs (a unit vector), how far it reaches along that way and across,
    /// and the middle of its blue pixels from its anchor (a vehicle's glass), if it has a few.
    pub centre: [f32; 2],
    pub axis: [f32; 2],
    pub length: f32,
    pub breadth: f32,
    pub glass_at: Option<[f32; 2]>,
    /// Of its warm pixels anywhere, if it has a few: where their middle is from its anchor and
    /// their colour (linear; a relay's roof).
    pub roof: Option<([f32; 2], [f32; 3])>,
}

impl Painting {
    pub fn of(frame: &GafFrame, palette: &Palette) -> Option<Painting> {
        let img = &frame.image;
        let (w, h) = (img.width as usize, img.height as usize);
        let opaque = |x: usize, y: usize| img.opaque[y * w + x];
        let rows: Vec<(usize, usize, usize)> = (0..h)
            .filter_map(|y| {
                let xs: Vec<usize> = (0..w).filter(|&x| opaque(x, y)).collect();
                Some((y, *xs.first()?, *xs.last()?))
            })
            .collect();
        let (&(top, _, _), &(bottom, _, _)) = (rows.first()?, rows.last()?);
        let left = rows.iter().map(|r| r.1).min()?;
        let right = rows.iter().map(|r| r.2).max()?;
        let widest = rows.iter().map(|r| r.2 - r.1 + 1).max()? as f32;
        let sixth = top + (bottom - top) / 6;
        let top_width = rows.iter().find(|r| r.0 >= sixth).map_or(widest, |r| (r.2 - r.1 + 1) as f32) / widest;
        let lut = ta_render::util::srgb_to_linear_lut();
        let mut sums = [[0.0f32; 4]; 3];
        // (Of the top third, the blue pixels and the warm ones.)
        let mut more = [[0.0f32; 4]; 3];
        let mut crown_pixels: Vec<[f32; 3]> = Vec::new();
        // (Every pixel's place, and the blue ones' and the rest's colours.)
        let mut places: Vec<[f32; 2]> = Vec::new();
        let mut blue_places: Vec<[f32; 2]> = Vec::new();
        let mut warm_places: Vec<([f32; 2], [f32; 3])> = Vec::new();
        let mut body_pixels: Vec<[f32; 3]> = Vec::new();
        let mut all_pixels: Vec<[f32; 3]> = Vec::new();
        let mut rock_pixels: Vec<[f32; 3]> = Vec::new();
        let span = (bottom - top + 1) as f32;
        for y in top..=bottom {
            let t = (y - top) as f32 / span;
            for x in 0..w {
                if !opaque(x, y) {
                    continue;
                }
                let c = palette.rgba(img.pixels[y * w + x]);
                let lin = [lut[c[0] as usize], lut[c[1] as usize], lut[c[2] as usize], 1.0];
                let [r, g, b] = [c[0] as i32, c[1] as i32, c[2] as i32];
                let blue = b > r + 25 && b > g + 10 && r + g + b > 180;
                let warm = t < 0.6 && r >= b + 15 && g >= b + 15;
                for (k, take) in [t < 0.35, blue, warm].into_iter().enumerate() {
                    if take {
                        for i in 0..4 {
                            more[k][i] += lin[i];
                        }
                    }
                }
                places.push([x as f32 + 0.5, y as f32 + 0.5]);
                if r >= b + 15 && g >= b + 15 {
                    warm_places.push(([x as f32 + 0.5, y as f32 + 0.5], [lin[0], lin[1], lin[2]]));
                } else if !blue {
                    rock_pixels.push([lin[0], lin[1], lin[2]]);
                }
                if blue {
                    blue_places.push([x as f32 + 0.5, y as f32 + 0.5]);
                } else {
                    body_pixels.push([lin[0], lin[1], lin[2]]);
                }
                if t < 0.75 {
                    crown_pixels.push([lin[0], lin[1], lin[2]]);
                }
                all_pixels.push([lin[0], lin[1], lin[2]]);
                for (k, take) in [t < 0.75, t > 0.88, true].into_iter().enumerate() {
                    if take {
                        for i in 0..4 {
                            sums[k][i] += lin[i];
                        }
                    }
                }
            }
        }
        let mean = |s: [f32; 4]| [s[0], s[1], s[2]].map(|v| v / s[3].max(1.0));
        let lum = |c: &[f32; 3]| c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
        crown_pixels.sort_by(|a, b| lum(b).total_cmp(&lum(a)));
        let lit = &crown_pixels[..(crown_pixels.len() * 3 / 5).max(1).min(crown_pixels.len())];
        let crown_lit = if lit.is_empty() { mean(sums[0]) } else { [0, 1, 2].map(|i| lit.iter().map(|p| p[i]).sum::<f32>() / lit.len() as f32) };
        all_pixels.sort_by(|a, b| lum(b).total_cmp(&lum(a)));
        let lit_all = &all_pixels[..(all_pixels.len() * 3 / 5).max(1).min(all_pixels.len())];
        let all_lit = if lit_all.is_empty() { mean(sums[2]) } else { [0, 1, 2].map(|i| lit_all.iter().map(|p| p[i]).sum::<f32>() / lit_all.len() as f32) };
        let oy = frame.origin_y as f32;
        let ox = frame.origin_x as f32;
        // Its shape: the middle, the way its pixels spread most (the covariance's main
        // eigenvector), and how far they reach along it and across (all but the farthest
        // twentieth either way).
        let n = places.len().max(1) as f32;
        let (mx, my) = (places.iter().map(|p| p[0]).sum::<f32>() / n, places.iter().map(|p| p[1]).sum::<f32>() / n);
        let (mut sxx, mut sxy, mut syy) = (0.0f32, 0.0f32, 0.0f32);
        for p in &places {
            let (dx, dy) = (p[0] - mx, p[1] - my);
            sxx += dx * dx;
            sxy += dx * dy;
            syy += dy * dy;
        }
        let theta = 0.5 * (2.0 * sxy).atan2(sxx - syy);
        let axis = [theta.cos(), theta.sin()];
        let reach = |dir: [f32; 2]| {
            let mut d: Vec<f32> = places.iter().map(|p| (p[0] - mx) * dir[0] + (p[1] - my) * dir[1]).collect();
            d.sort_by(f32::total_cmp);
            if d.is_empty() { 0.0 } else { d[d.len() * 19 / 20] - d[d.len() / 20] + 1.0 }
        };
        let glass_at = (blue_places.len() >= 6).then(|| {
            let k = blue_places.len() as f32;
            [blue_places.iter().map(|p| p[0]).sum::<f32>() / k - ox, blue_places.iter().map(|p| p[1]).sum::<f32>() / k - oy]
        });
        body_pixels.sort_by(|a, b| lum(b).total_cmp(&lum(a)));
        let body_lit = &body_pixels[..(body_pixels.len() * 3 / 5).max(1).min(body_pixels.len())];
        let body = if body_lit.is_empty() { all_lit } else { [0, 1, 2].map(|i| body_lit.iter().map(|p| p[i]).sum::<f32>() / body_lit.len() as f32) };
        let rock = (rock_pixels.len() >= 50).then(|| [0, 1, 2].map(|i| rock_pixels.iter().map(|p| p[i]).sum::<f32>() / rock_pixels.len() as f32));
        Some(Painting {
            width: (right - left + 1) as f32,
            above: oy - top as f32,
            below: (bottom as f32 + 1.0 - oy).max(0.0),
            top_width,
            crown_lit,
            foot: mean(sums[1]),
            all: mean(sums[2]),
            all_lit,
            foot_pixels: sums[1][3] as usize,
            top: mean(more[0]),
            accent: (more[1][3] >= 12.0).then(|| mean(more[1])),
            warm: (more[2][3] >= 50.0).then(|| mean(more[2])),
            rock,
            body,
            centre: [mx - ox, my - oy],
            axis,
            length: reach(axis),
            breadth: reach([-axis[1], axis[0]]),
            glass_at,
            roof: (warm_places.len() >= 12).then(|| {
                let k = warm_places.len() as f32;
                let sum = warm_places.iter().fold(([0.0f32; 2], [0.0f32; 3]), |(p, c), (q, d)| ([p[0] + q[0], p[1] + q[1]], [c[0] + d[0], c[1] + d[1], c[2] + d[2]]));
                ([sum.0[0] / k - ox, sum.0[1] / k - oy], sum.1.map(|v| v / k))
            }),
        })
    }
}

/// The kind of 3D model that stands in for `def`'s painting, if any. Trees by their world and
/// shape (on green worlds the narrow ones are conifers; on lush ones the wide ones are jungle
/// giants); a burnt tree is the burnt form of the tree that burns into it (`burns_from`), or of
/// its own world and shape; shrubs are bushes, a lush or tropical world's foliage ground plants
/// (not its creeping vines); standing rocks are boulders. The rest stays painted.
pub fn kind_of(def: &FeatureDef, p: &Painting, burns_from: Option<Kind>) -> Option<Kind> {
    if def.is_metal_deposit() || !def.object.is_empty()
        || def.category.eq_ignore_ascii_case("scars") || def.description.eq_ignore_ascii_case("Damaged Terrain")
    {
        return None;
    }
    // Urban worlds' cars and trucks (not the scars they leave, nor anything else of theirs).
    if def.height > 4.0 && def.category.eq_ignore_ascii_case("cars") && def.description.eq_ignore_ascii_case("car") {
        return Some(Kind::Car);
    }
    if def.height > 4.0 && def.category.eq_ignore_ascii_case("trucks") && def.description.eq_ignore_ascii_case("truck") {
        return Some(Kind::Truck);
    }
    // Metal worlds' pipes and urban worlds' barriers (not the holes and scars they leave).
    if def.height > 4.0 && def.category.eq_ignore_ascii_case("pipes") && def.description.eq_ignore_ascii_case("pipe") {
        return Some(Kind::Pipe);
    }
    if def.height > 4.0 && def.category.eq_ignore_ascii_case("barriers") && def.description.eq_ignore_ascii_case("barrier") {
        return Some(Kind::Barrier);
    }
    if def.height > 4.0 && def.category.eq_ignore_ascii_case("machines") && def.description.eq_ignore_ascii_case("transit node") {
        return Some(Kind::Dome);
    }
    if def.height > 4.0 && def.category.eq_ignore_ascii_case("machines") && def.description.eq_ignore_ascii_case("microwave relay") {
        return Some(Kind::Relay);
    }
    if def.height > 4.0 && def.category.eq_ignore_ascii_case("machines") && def.description.eq_ignore_ascii_case("climatic optimizer") {
        return Some(Kind::Optimizer);
    }
    // What TA scattered and painted from above (a ruin's masonry, an urban ruin's broken
    // pillars, rubble), lying (not a standing wreck of a building).
    let lying = || ta_render::sprites::painted_lying(def.height as f32, def.footprint_x.max(def.footprint_z), p.above, p.below);
    if def.height > 4.0 && def.category.eq_ignore_ascii_case("ruin") && def.description.eq_ignore_ascii_case("ruin") && lying() {
        return Some(Kind::Ruin);
    }
    if def.height > 4.0 && def.category.eq_ignore_ascii_case("buildings") && def.seq_name.to_ascii_lowercase().starts_with("u-gird") && lying() {
        return Some(Kind::Stumps);
    }
    if def.height > 4.0 && def.category.eq_ignore_ascii_case("rocks") && def.description.eq_ignore_ascii_case("rubble") && lying() {
        return Some(Kind::Rubble);
    }
    if let Some(k) = burns_from {
        return k.burnt();
    }
    let text = format!("{} {} {}", def.description, def.category, def.name).to_ascii_lowercase();
    let world = def.world.to_ascii_lowercase();
    let has = |w: &str| text.contains(w);
    let burnt = ["burnt", "burned", "dead", "crisp", "charred"].iter().any(|w| has(w));
    if has("shrub") {
        return (!burnt).then_some(Kind::Bush);
    }
    if has("tree") || has("palm") {
        if def.height <= 4.0 {
            return None;
        }
        let aspect = p.width / p.above.max(1.0);
        let kind = if has("oolok") || has("tuber") {
            Kind::Tuber
        } else if world.contains("archipelago") || has("palm") {
            Kind::Tropical
        } else if world.contains("lush") {
            if aspect > 0.9 { Kind::JungleCanopy } else { Kind::JungleTall }
        } else if aspect < 0.66 && p.top_width < 0.7 {
            Kind::Conifer
        } else {
            Kind::Broadleaf
        };
        return if burnt { kind.burnt() } else { Some(kind) };
    }
    if has("foliage") && !has("vine") && !burnt && (world.contains("lush") || world.contains("archipelago")) {
        return Some(Kind::Fern);
    }
    if has("spire") || has("strata") {
        return (def.height > 4.0).then_some(if world.contains("crystal") || has("crystal") {
            Kind::Crystal
        } else if world.contains("slate") || has("strata") {
            Kind::Shards
        } else {
            Kind::Spire
        });
    }
    if has("ice") && (has("chunk") || has("rock")) {
        return Some(Kind::Ice);
    }
    if has("gasbag") || has("gasplant") {
        return (def.height > 4.0).then_some(Kind::Gasbag);
    }
    if world.contains("lava") && has("node") {
        return (def.height > 4.0).then_some(Kind::Node);
    }
    // (Not the reclaim smudge a Mars plant leaves: "damaged terrain", its name the plant's.)
    if world.contains("mars") && has("plant") && !has("gone") && !has("smudge") {
        return Some(Kind::Tendrils);
    }
    // Rocks, standing or painted flat; not the rubble left where one was destroyed. A wet
    // desert's standing rocks are clusters of spires (painted side by side, as wide as tall:
    // not boulders), but for its low ones.
    if ["rock", "boulder", "stone"].iter().any(|w| has(w)) && !["dead", "gone", "rubble"].iter().any(|w| has(w)) {
        return Some(if def.height > 4.0 && world.contains("wetdesert") && p.above > p.width * 0.6 {
            Kind::Hoodoos
        } else if def.height > 4.0 && p.above > p.width * 1.3 {
            Kind::Pillar
        } else {
            Kind::Boulder
        });
    }
    None
}

/// Whether a standing feature was painted lying, from TA's camera high above (a car, a pipe, a
/// barrier, a ruin, a low machine): the perspective camera lays its painting on the ground (see
/// `ta_render::sprites::painted_lying`). Whatever a vehicle or pieces laid along its lines stand
/// in for always was (one of TA's barriers is 80 high); trees, rocks and the like never.
pub fn painted_lying(def: &FeatureDef, p: &Painting) -> bool {
    match kind_of(def, p, None) {
        Some(k) => k.painted_lying(),
        // (TA Reborn's own: presents, a sleigh and lanterns set down on the snow lie; a cottage, as
        // broad as it is tall, stands, and so does a string of lanterns on its poles.)
        None if !def.reborn_model.is_empty() => def.height < 20.0,
        None => ta_render::sprites::painted_lying(def.height as f32, def.footprint_x.max(def.footprint_z), p.above, p.below),
    }
}
