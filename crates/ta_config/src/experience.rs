//! The experience: Total Annihilation as it was in 1997, TA Reborn as it comes, or a mixture of the player's own. It is
//! no mode of the game's: each of the two is a set of ordinary settings, chosen together ([`Config::choose_experience`])
//! and told from them again ([`Config::experience`]), so that a setting changed against the one chosen, wherever that
//! is done, makes it CUSTOM, and changed back makes it whole.

use serde::{Deserialize, Serialize};

use crate::{ArtStyle, CameraStyle, Coach, Config, Gameplay, Graphics, Movement, OrderButton, Preset, RangeOverlays, Reflections, limits};

/// What the player chooses between.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum Experience {
    /// Total Annihilation as in 1997: seen from above, in TA's own art and light, with TA's interface and its left
    /// button, its movement and its armies.
    Classic,
    /// TA Reborn with everything it brings.
    #[default]
    Reborn,
    /// The player's own: some of the one, some of the other.
    Custom,
}

impl Experience {
    pub const ALL: [Experience; 3] = [Experience::Classic, Experience::Reborn, Experience::Custom];

    fn as_it_comes(&self) -> bool {
        *self == Self::default()
    }

    /// Whether `config` is this one, whole. (CUSTOM any may be.)
    pub fn holds(self, config: &Config) -> bool {
        match self {
            Experience::Custom => true,
            Experience::Classic => Part::ALL.into_iter().all(|part| part.classic(config)),
            Experience::Reborn => Part::ALL.into_iter().all(|part| part.reborn(config)),
        }
    }

    /// The settings that are against it put as it has them, the others left as they are. (CUSTOM asks for nothing.)
    fn put(self, config: &mut Config) {
        for part in Part::ALL {
            match self {
                Experience::Classic if !part.classic(config) => part.set_classic(config),
                Experience::Reborn if !part.reborn(config) => part.set_reborn(config),
                _ => {}
            }
        }
    }
}

/// What an experience is made of: each a choice between TA's way and TA Reborn's, which CUSTOM leaves to the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// Seen from above, as painted, or the free camera.
    Camera,
    /// The units' paint and shapes; TA's wear no skin.
    Units,
    /// The worlds as TA painted them, or in Reborn's detail.
    Worlds,
    /// TA's flat light, or everything that is lit, reflected and blown about.
    Effects,
    /// TA's panel and bars in battle, or the modern ones.
    Interface,
    /// The button that gives orders: TA's left one, or the right.
    Mouse,
    /// What helps along in battle: icons from far out, what stands over units, ranges, the ring of orders; advice, tips, the
    /// enemy's words.
    Aids,
    /// How units move in new battles.
    Movement,
    /// How many units a player may have in new battles.
    Limit,
}

/// TA's unit limit, and the most its own settings file could raise it to: an army of no more is a classic one.
const TA_LIMIT: u32 = 250;
const TA_LIMIT_MOST: u32 = 500;
/// TA's shadows were dark, and their edges sharp. (How dark is a matter of taste, in either experience: it makes neither
/// another.)
const TA_SHADOWS: f32 = 1.0;

impl Part {
    pub const ALL: [Part; 9] =
        [Part::Camera, Part::Units, Part::Worlds, Part::Effects, Part::Interface, Part::Mouse, Part::Aids, Part::Movement, Part::Limit];

    /// Whether `config` has it as TA did in 1997, with nothing of today's in it.
    pub fn classic(self, config: &Config) -> bool {
        let (g, p) = (&config.graphics, &config.gameplay);
        match self {
            Part::Camera => g.camera == CameraStyle::Classic,
            Part::Units => g.unit_style == ArtStyle::Classic && g.unit_skin == NO_SKIN && g.enemy_skin() == NO_SKIN,
            Part::Worlds => g.world_style == ArtStyle::Classic,
            Part::Effects => Light::of(g) == Light::TA,
            Part::Interface => p.classic_interface,
            Part::Mouse => p.order_button == OrderButton::Left,
            Part::Aids => Aids::of(p) == Aids::NONE,
            Part::Movement => p.movement == Movement::Classic,
            Part::Limit => p.unit_limit <= TA_LIMIT_MOST,
        }
    }

    /// Whether `config` has it as TA Reborn may be played: any graphics level, skin and unit limit (what a computer keeps
    /// up with is no matter of taste), with or without advice, but nothing of 1997's in its place.
    pub fn reborn(self, config: &Config) -> bool {
        let (g, p) = (&config.graphics, &config.gameplay);
        match self {
            Part::Camera => g.camera == CameraStyle::Modern,
            Part::Units => g.unit_style == ArtStyle::Reborn,
            Part::Worlds => g.world_style == ArtStyle::Reborn,
            Part::Effects => Light::of(g) != Light::TA,
            Part::Interface => !p.classic_interface,
            Part::Mouse => p.order_button == OrderButton::Right,
            Part::Aids => p.strategic_icons && p.range_overlays != RangeOverlays::Off && p.radial_menu,
            Part::Movement => p.movement == Movement::Modern,
            Part::Limit => true,
        }
    }

    /// TA's way.
    pub fn set_classic(self, config: &mut Config) {
        let (g, p) = (&mut config.graphics, &mut config.gameplay);
        match self {
            Part::Camera => g.camera = CameraStyle::Classic,
            Part::Units => {
                g.unit_style = ArtStyle::Classic;
                (g.unit_skin, g.enemy_unit_skin) = (NO_SKIN.to_string(), String::new());
            }
            Part::Worlds => g.world_style = ArtStyle::Classic,
            Part::Effects => {
                Light::TA.give(g);
                g.shadow_depth = TA_SHADOWS;
            }
            Part::Interface => p.classic_interface = true,
            Part::Mouse => p.order_button = OrderButton::Left,
            Part::Aids => Aids::NONE.give(p),
            Part::Movement => p.movement = Movement::Classic,
            Part::Limit => p.unit_limit = TA_LIMIT,
        }
    }

    /// TA Reborn's way, as it comes.
    pub fn set_reborn(self, config: &mut Config) {
        let (g, p) = (&mut config.graphics, &mut config.gameplay);
        match self {
            Part::Camera => g.camera = CameraStyle::Modern,
            Part::Units => g.unit_style = ArtStyle::Reborn,
            Part::Worlds => g.world_style = ArtStyle::Reborn,
            Part::Effects => {
                Light::of_level(g).give(g);
                g.shadow_depth = Graphics::default().shadow_depth;
            }
            Part::Interface => p.classic_interface = false,
            Part::Mouse => p.order_button = OrderButton::Right,
            Part::Aids => Aids::default().give(p),
            Part::Movement => p.movement = Movement::Modern,
            Part::Limit => p.unit_limit = Gameplay::default().unit_limit,
        }
    }

    /// As `from` has it.
    fn take(self, config: &mut Config, from: &Config) {
        let (g, p) = (&mut config.graphics, &mut config.gameplay);
        let (drawn, played) = (&from.graphics, &from.gameplay);
        match self {
            Part::Camera => g.camera = drawn.camera,
            Part::Units => {
                g.unit_style = drawn.unit_style;
                (g.unit_skin, g.enemy_unit_skin) = (drawn.unit_skin.clone(), drawn.enemy_unit_skin.clone());
            }
            Part::Worlds => g.world_style = drawn.world_style,
            Part::Effects => {
                Light::of(drawn).give(g);
                g.shadow_depth = drawn.shadow_depth;
            }
            Part::Interface => p.classic_interface = played.classic_interface,
            Part::Mouse => p.order_button = played.order_button,
            Part::Aids => Aids::of(played).give(p),
            Part::Movement => p.movement = played.movement,
            Part::Limit => p.unit_limit = played.unit_limit,
        }
    }

    /// Whether the side it is nearest to ([`Part::leans_classic`]) has it whole: nothing of the other's in it.
    pub fn whole(self, config: &Config) -> bool {
        if self.leans_classic(config) { self.classic(config) } else { self.reborn(config) }
    }

    /// Which of the two ways it is nearest to, for a switch between them: TA's, or TA Reborn's.
    pub fn leans_classic(self, config: &Config) -> bool {
        match self {
            // (Of the many settings in these, one of today's makes it today's.)
            Part::Effects | Part::Aids => self.classic(config),
            // (A skin over TA's own shapes is still them.)
            Part::Units => config.graphics.unit_style == ArtStyle::Classic,
            _ => self.classic(config),
        }
    }
}

/// The units' paint as the game has it, no skin over it (the id the skins know it by).
const NO_SKIN: &str = "reborn";

/// What lights a battle and moves in it, beyond TA's painted light: the settings of it that TA had none of. (What a
/// level sets for the computer's speed alone, antialiasing, the render scale, the shadows' and effects' detail, is in
/// neither experience's way.)
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub(crate) struct Light {
    bloom: bool,
    weather: bool,
    ambient_occlusion: bool,
    cloud_shadows: bool,
    heat_haze: bool,
    hd_surfaces: bool,
    trees_3d: bool,
    water_reflections: Reflections,
    terrain_relight: f32,
    directional_impacts: bool,
    ground_life: bool,
}

impl Default for Light {
    fn default() -> Self {
        Light::of(&Graphics::default())
    }
}

impl Light {
    /// None of it.
    const TA: Light = Light {
        bloom: false,
        weather: false,
        ambient_occlusion: false,
        cloud_shadows: false,
        heat_haze: false,
        hd_surfaces: false,
        trees_3d: false,
        water_reflections: Reflections::Off,
        terrain_relight: 0.0,
        directional_impacts: false,
        ground_life: false,
    };

    pub(crate) fn of(g: &Graphics) -> Light {
        Light {
            bloom: g.bloom,
            weather: g.weather,
            ambient_occlusion: g.ambient_occlusion,
            cloud_shadows: g.cloud_shadows,
            heat_haze: g.heat_haze,
            hd_surfaces: g.hd_surfaces,
            trees_3d: g.trees_3d,
            water_reflections: g.water_reflections,
            terrain_relight: g.terrain_relight,
            directional_impacts: g.directional_impacts,
            ground_life: g.ground_life,
        }
    }

    /// What the graphics level `g` is at has of it, and the rest as it comes.
    fn of_level(g: &Graphics) -> Light {
        let mut lit = Graphics::default();
        g.level_for_speed().apply(&mut lit);
        Light::of(&lit)
    }

    /// The light of `g` as the player means it, on a computer that keeps up with all of it (`whole`): what the graphics
    /// level leaves out for this one's sake is in it, what the player has switched off is not.
    pub(crate) fn meant(g: &Graphics, whole: Light) -> Light {
        let (own, level) = (Light::of(g), Light::of_level(g));
        if own == Light::TA {
            return own;
        }
        fn of<T: PartialEq>(own: T, level: T, whole: T) -> T {
            if own == level { whole } else { own }
        }
        Light {
            bloom: of(own.bloom, level.bloom, whole.bloom),
            weather: of(own.weather, level.weather, whole.weather),
            ambient_occlusion: of(own.ambient_occlusion, level.ambient_occlusion, whole.ambient_occlusion),
            cloud_shadows: of(own.cloud_shadows, level.cloud_shadows, whole.cloud_shadows),
            heat_haze: of(own.heat_haze, level.heat_haze, whole.heat_haze),
            hd_surfaces: of(own.hd_surfaces, level.hd_surfaces, whole.hd_surfaces),
            trees_3d: of(own.trees_3d, level.trees_3d, whole.trees_3d),
            water_reflections: of(own.water_reflections, level.water_reflections, whole.water_reflections),
            terrain_relight: of(own.terrain_relight, level.terrain_relight, whole.terrain_relight),
            directional_impacts: of(own.directional_impacts, level.directional_impacts, whole.directional_impacts),
            ground_life: of(own.ground_life, level.ground_life, whole.ground_life),
        }
    }

    pub(crate) fn give(self, g: &mut Graphics) {
        g.bloom = self.bloom;
        g.weather = self.weather;
        g.ambient_occlusion = self.ambient_occlusion;
        g.cloud_shadows = self.cloud_shadows;
        g.heat_haze = self.heat_haze;
        g.hd_surfaces = self.hd_surfaces;
        g.trees_3d = self.trees_3d;
        g.water_reflections = self.water_reflections;
        g.terrain_relight = self.terrain_relight;
        g.directional_impacts = self.directional_impacts;
        g.ground_life = self.ground_life;
    }
}

impl Graphics {
    /// Whether battles are in TA's own painted light: its worlds as it painted them, and nothing over them that TA had none
    /// of (bloom, weather, ambient occlusion, clouds' shadows, heat haze, HD surfaces, 3D trees, reflections, relit slopes,
    /// sparks that fly on, the ground in the wind). A graphics level leaves them in it ([`Preset::apply`]).
    pub fn unlit(&self) -> bool {
        self.world_style == ArtStyle::Classic && Light::of(self) == Light::TA
    }

    /// The level nearest to these in what a level sets for the computer's speed alone, whatever they light a battle with.
    pub(crate) fn level_for_speed(&self) -> Preset {
        let mut unlit = Graphics { world_style: ArtStyle::Classic, ..self.clone() };
        Light::TA.give(&mut unlit);
        unlit.nearest_level()
    }
}

/// What helps along in a battle.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct Aids {
    strategic_icons: bool,
    unit_marks: bool,
    range_overlays: RangeOverlays,
    radial_menu: bool,
    ai_chatter: bool,
    coach: Coach,
    start_tips: bool,
}

impl Default for Aids {
    fn default() -> Self {
        Aids::of(&Gameplay::default())
    }
}

impl Aids {
    const NONE: Aids =
        Aids { strategic_icons: false, unit_marks: false, range_overlays: RangeOverlays::Off, radial_menu: false, ai_chatter: false, coach: Coach::Off, start_tips: false };

    fn of(p: &Gameplay) -> Aids {
        Aids {
            strategic_icons: p.strategic_icons,
            unit_marks: p.unit_marks,
            range_overlays: p.range_overlays,
            radial_menu: p.radial_menu,
            ai_chatter: p.ai_chatter,
            coach: p.coach,
            start_tips: p.start_tips,
        }
    }

    fn give(self, p: &mut Gameplay) {
        p.strategic_icons = self.strategic_icons;
        p.unit_marks = self.unit_marks;
        p.range_overlays = self.range_overlays;
        p.radial_menu = self.radial_menu;
        p.ai_chatter = self.ai_chatter;
        p.coach = self.coach;
        p.start_tips = self.start_tips;
    }
}

/// Everything an experience sets, as the player had it: how one is left, for it to come back so. (A key a file lacks is
/// as it comes: no file is unreadable for one.)
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct Left {
    camera: CameraStyle,
    unit_style: ArtStyle,
    world_style: ArtStyle,
    unit_skin: String,
    enemy_unit_skin: String,
    shadow_depth: f32,
    classic_interface: bool,
    order_button: OrderButton,
    movement: Movement,
    unit_limit: u32,
    /// The graphics level this light was of: with another picked since, it is that one's.
    level: Preset,
    light: Light,
    aids: Aids,
}

impl Default for Left {
    fn default() -> Self {
        Left::of(&Config::default())
    }
}

impl Left {
    fn of(config: &Config) -> Left {
        let (g, p) = (&config.graphics, &config.gameplay);
        Left {
            camera: g.camera,
            unit_style: g.unit_style,
            world_style: g.world_style,
            unit_skin: g.unit_skin.clone(),
            enemy_unit_skin: g.enemy_unit_skin.clone(),
            shadow_depth: g.shadow_depth,
            classic_interface: p.classic_interface,
            order_button: p.order_button,
            movement: p.movement,
            unit_limit: p.unit_limit,
            level: g.level_for_speed(),
            light: Light::of(g),
            aids: Aids::of(p),
        }
    }

    fn give(&self, config: &mut Config) {
        let (g, p) = (&mut config.graphics, &mut config.gameplay);
        g.camera = self.camera;
        (g.unit_style, g.world_style) = (self.unit_style, self.world_style);
        (g.unit_skin, g.enemy_unit_skin) = (self.unit_skin.clone(), self.enemy_unit_skin.clone());
        g.shadow_depth = self.shadow_depth;
        p.classic_interface = self.classic_interface;
        p.order_button = self.order_button;
        p.movement = self.movement;
        p.unit_limit = self.unit_limit;
        self.aids.give(p);
        let mut light = self.light;
        if light != Light::TA && self.level != g.level_for_speed() {
            // (What is no level's stays as it was left.)
            let Light { terrain_relight, directional_impacts, ground_life, .. } = light;
            light = Light { terrain_relight, directional_impacts, ground_life, ..Light::of_level(g) };
        }
        light.give(g);
    }
}

/// Which experience the settings came from, and how each of them was left. (Written down only as far as there is
/// something of it to tell.)
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Experiences {
    /// The one the settings were last whole in, CLASSIC or REBORN: what the settings screens hold them against to tell
    /// what was changed, and put them back to.
    #[serde(skip_serializing_if = "Experience::as_it_comes")]
    from: Experience,
    /// CUSTOM was asked for: it is called that even while all of it is one way.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    custom: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    classic: Option<Left>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reborn: Option<Left>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mixture: Option<Left>,
    /// The one the mixture was made from, for when it comes back (`from` is then the one the player comes from).
    #[serde(skip_serializing_if = "Experience::as_it_comes")]
    mixture_from: Experience,
}

impl Experiences {
    pub(crate) fn as_it_comes(&self) -> bool {
        *self == Self::default()
    }

    /// Values the settings may have, whatever a file says (and none that is no number, which is never equal to itself).
    pub(crate) fn sanitize(&mut self) {
        let as_it_comes = Graphics::default();
        let within = |v: &mut f32, range: std::ops::RangeInclusive<f32>, default: f32| *v = if v.is_finite() { v.clamp(*range.start(), *range.end()) } else { default };
        for left in [&mut self.classic, &mut self.reborn, &mut self.mixture].into_iter().flatten() {
            within(&mut left.light.terrain_relight, limits::TERRAIN_RELIGHT, as_it_comes.terrain_relight);
            within(&mut left.shadow_depth, limits::SHADOW_DEPTH, as_it_comes.shadow_depth);
        }
    }

    fn left(&mut self, experience: Experience) -> &mut Option<Left> {
        match experience {
            Experience::Classic => &mut self.classic,
            Experience::Reborn => &mut self.reborn,
            Experience::Custom => &mut self.mixture,
        }
    }
}

impl Config {
    /// The experience these settings are: the one that holds whole, else CUSTOM (as when that was asked for).
    pub fn experience(&self) -> Experience {
        if self.experiences.custom {
            return Experience::Custom;
        }
        [Experience::Reborn, Experience::Classic].into_iter().find(|one| one.holds(self)).unwrap_or(Experience::Custom)
    }

    /// The one of the two these settings are, or were made from.
    pub fn experience_from(&self) -> Experience {
        match self.experience() {
            Experience::Custom if self.experiences.from == Experience::Classic => Experience::Classic,
            Experience::Custom => Experience::Reborn,
            whole => whole,
        }
    }

    /// The player chooses an experience: the settings it is made of are put as it has them, or as the player left them
    /// when it was last theirs, and those they had are kept for when they come back. Whether anything came of it.
    pub fn choose_experience(&mut self, chosen: Experience) -> bool {
        let now = self.experience();
        if chosen == now {
            return false;
        }
        let from = self.experience_from();
        *self.experiences.left(now) = Some(Left::of(self));
        if now == Experience::Custom {
            self.experiences.mixture_from = from;
        }
        self.experiences.custom = chosen == Experience::Custom;
        self.experiences.from = match chosen {
            Experience::Custom if self.experiences.mixture.is_some() => self.experiences.mixture_from,
            Experience::Custom => from,
            whole => whole,
        };
        match self.experiences.left(chosen).clone() {
            Some(left) => left.give(self),
            // (Never left, so all of it as it comes: any army will do for TA REBORN, TA's small one is none of its own.)
            None if (now, chosen) == (Experience::Classic, Experience::Reborn) => Part::Limit.set_reborn(self),
            None => {}
        }
        // (As it was left, one setting may have been against it; and what makes it up may be another in a newer version.)
        chosen.put(self);
        // (One the game is still to pick for the graphics card stays that.)
        if self.graphics.preset != Preset::Auto {
            self.graphics.preset = self.graphics.matching_preset();
        }
        self.sanitize();
        true
    }

    /// A switch with TA's way of `part` at one end and TA Reborn's at the other, put at TA's (`classic`) or at the other.
    /// It comes back as it was before the player began with the switches (`was`), where it was at that end then; else as
    /// that way has it. At the end it is at already, it is made whole there. Whether anything came of it.
    pub fn switch_part(&mut self, part: Part, classic: bool, was: &Config) -> bool {
        let there = part.leans_classic(self) == classic;
        if there && part.whole(self) {
            return false;
        }
        if !there && part.leans_classic(was) == classic {
            part.take(self, was);
        } else if classic {
            part.set_classic(self);
        } else {
            part.set_reborn(self);
        }
        if self.graphics.preset != Preset::Auto {
            self.graphics.preset = self.graphics.matching_preset();
        }
        self.sanitize();
        self.note_experience();
        true
    }

    /// Takes note of the experience the settings are in, for [`Config::experience_from`]: after any change to them.
    pub fn note_experience(&mut self) {
        self.experiences.from = self.experience_from();
    }

    /// Every setting that is against `experience` put as it has it, nothing of it kept: what the settings are held
    /// against, and put back to, where they came from it.
    pub fn put_experience(&mut self, experience: Experience) {
        experience.put(self);
    }

    /// Back to how the game comes: which experience it is, and nothing left of any.
    pub fn forget_experiences(&mut self) {
        self.experiences = Experiences::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GpuKind, Quality};

    fn classic() -> Config {
        let mut config = Config::default();
        assert!(config.choose_experience(Experience::Classic));
        config
    }

    fn at(level: Preset) -> Config {
        let mut config = Config::default();
        level.apply(&mut config.graphics);
        config.graphics.preset = level;
        config
    }

    /// Each part goes to either end of its switch by itself, and comes back from there as the player had it; all of them at
    /// one end are that experience, whole.
    #[test]
    fn each_part_goes_over_by_itself_and_comes_back() {
        let mut was = at(Preset::High);
        (was.graphics.weather, was.graphics.shadow_depth, was.graphics.unit_skin) = (false, 0.7, "builtin:desert".into());
        (was.gameplay.unit_limit, was.gameplay.coach) = (3000, Coach::Always);
        was.sanitize();
        was.graphics.preset = was.graphics.matching_preset();
        assert_eq!(was.experience(), Experience::Reborn);
        for part in Part::ALL {
            let mut config = was.clone();
            assert!(!config.switch_part(part, false, &was), "{part:?} is there");
            assert!(config.switch_part(part, true, &was) && part.classic(&config) && part.whole(&config), "{part:?}");
            // (Armies of 250 alone are not against TA Reborn: it takes any limit.)
            let still = if part == Part::Limit { Experience::Reborn } else { Experience::Custom };
            assert_eq!(config.experience(), still, "{part:?}");
            assert!(Part::ALL.into_iter().all(|other| other == part || !other.leans_classic(&config)), "{part:?} alone");
            assert!(!config.switch_part(part, true, &was));
            assert!(config.switch_part(part, false, &was));
            assert_eq!(config, was, "{part:?} as the player had it");
        }
        let mut config = was.clone();
        for part in Part::ALL { config.switch_part(part, true, &was); }
        assert_eq!(config.experience(), Experience::Classic);
        // (From CLASSIC TA, never having been the other way: as TA Reborn comes.)
        let was = classic();
        let mut config = was.clone();
        for part in Part::ALL { assert!(config.switch_part(part, false, &was) && part.reborn(&config), "{part:?}"); }
        assert_eq!((config.experience(), config.gameplay.unit_limit), (Experience::Reborn, Gameplay::default().unit_limit));
    }

    /// A skin over TA's own shapes, or a single icon among TA's own ways, is a switch at one end but not whole there; a
    /// press at that end makes it so.
    #[test]
    fn a_part_that_is_not_whole_is_made_so() {
        let mut config = classic();
        config.graphics.unit_skin = "builtin:desert".into();
        assert!(Part::Units.leans_classic(&config) && !Part::Units.whole(&config));
        let was = config.clone();
        assert!(config.switch_part(Part::Units, true, &was) && Part::Units.whole(&config));
        assert_eq!(config.graphics.unit_skin, NO_SKIN);
        config.gameplay.strategic_icons = true;
        assert!(!Part::Aids.leans_classic(&config) && !Part::Aids.whole(&config));
        let was = config.clone();
        assert!(config.switch_part(Part::Aids, false, &was) && Part::Aids.whole(&config));
    }

    /// The game comes as TA Reborn; CLASSIC TA is TA's camera, art, light, interface, mouse, movement and armies, and
    /// nothing besides; and either is told from the settings alone.
    #[test]
    fn each_experience_is_told_from_its_settings() {
        let mut config = Config::default();
        assert_eq!((config.experience(), config.experience_from()), (Experience::Reborn, Experience::Reborn));
        assert!(!config.choose_experience(Experience::Reborn), "it is that already");
        config.choose_experience(Experience::Classic);
        assert_eq!((config.experience(), config.experience_from()), (Experience::Classic, Experience::Classic));
        for part in Part::ALL {
            assert!(part.classic(&config) && part.leans_classic(&config), "{part:?}");
            assert!(part == Part::Limit || !part.reborn(&config), "{part:?} is one or the other");
        }
        let (g, p) = (&config.graphics, &config.gameplay);
        assert_eq!((g.camera, g.unit_style, g.world_style, g.terrain_relight, g.shadow_depth), (CameraStyle::Classic, ArtStyle::Classic, ArtStyle::Classic, 0.0, 1.0));
        assert_eq!((p.classic_interface, p.order_button, p.movement, p.unit_limit, p.coach), (true, OrderButton::Left, Movement::Classic, 250, Coach::Off));
        // (Nothing over the battlefield that was not there in 1997.)
        assert_eq!((p.strategic_icons, p.unit_marks, p.radial_menu, p.range_overlays), (false, false, false, RangeOverlays::Off));
        // (Told without the note of it, and nothing else is touched.)
        let mut untold = config.clone();
        untold.forget_experiences();
        assert_eq!(untold.experience(), Experience::Classic);
        untold.choose_experience(Experience::Reborn);
        untold.forget_experiences();
        assert_eq!(untold, Config::default());
    }

    /// A mixture comes back with the experience it was made from, whichever the player comes back to it from: what its
    /// settings are held against, and put back to. A file keeps that.
    #[test]
    fn a_mixture_keeps_what_it_was_made_from() {
        for (made_from, other) in [(Experience::Classic, Experience::Reborn), (Experience::Reborn, Experience::Classic)] {
            let mut config = Config::default();
            config.choose_experience(made_from);
            if made_from == Experience::Classic { Part::Camera.set_reborn(&mut config) } else { Part::Camera.set_classic(&mut config) }
            config.note_experience();
            assert_eq!((config.experience(), config.experience_from()), (Experience::Custom, made_from));
            let mixture = config.clone();
            for _ in 0..2 {
                config.choose_experience(other);
                assert_eq!((config.experience(), config.experience_from()), (other, other));
                config = toml::from_str(&toml::to_string(&config).unwrap()).unwrap();
                config.choose_experience(Experience::Custom);
                assert_eq!((config.experience(), config.experience_from()), (Experience::Custom, made_from));
                assert!((&config.graphics, &config.gameplay) == (&mixture.graphics, &mixture.gameplay));
                config.choose_experience(made_from);
                config.choose_experience(Experience::Custom);
                assert_eq!(config.experience_from(), made_from);
            }
        }
    }

    /// Any one of what makes an experience up set against it makes it CUSTOM, and set back it is whole again.
    #[test]
    fn a_setting_against_it_makes_it_custom() {
        for whole in [Experience::Classic, Experience::Reborn] {
            for part in Part::ALL {
                let mut config = Config::default();
                config.choose_experience(whole);
                let before = config.clone();
                if whole == Experience::Classic { part.set_reborn(&mut config) } else { part.set_classic(&mut config) }
                if whole == Experience::Reborn && part == Part::Limit {
                    assert_eq!(config.experience(), Experience::Reborn, "a small army is TA Reborn's as well");
                    continue;
                }
                assert_eq!((config.experience(), config.experience_from()), (Experience::Custom, whole), "{whole:?} with {part:?} the other way");
                if whole == Experience::Classic { part.set_classic(&mut config) } else { part.set_reborn(&mut config) }
                assert_eq!(config, before, "{part:?} put back");
            }
        }
    }

    /// What is the computer's speed or the player's comfort leaves an experience as it is; and a level picked for speed
    /// leaves TA's own light be, and is known by its name in it.
    #[test]
    fn speed_and_comfort_are_no_experience() {
        for level in Preset::LEVELS {
            assert_eq!(at(level).experience(), Experience::Reborn, "{level:?} is TA Reborn all the same");
            let mut config = classic();
            level.apply(&mut config.graphics);
            assert_eq!((config.experience(), config.graphics.matching_preset(), config.graphics.level_for_speed()), (Experience::Classic, level, Preset::Auto), "{level:?} in TA's light");
            config.graphics.preset = level;
            assert_eq!(config.graphics.level_for_speed(), level);
        }
        let mut reborn = Config::default();
        reborn.gameplay.unit_limit = 250;
        (reborn.gameplay.coach, reborn.gameplay.start_tips, reborn.gameplay.ai_chatter) = (Coach::Off, false, false);
        (reborn.graphics.unit_skin, reborn.graphics.shadow_depth) = ("builtin:desert".into(), 1.0);
        assert_eq!(reborn.experience(), Experience::Reborn);
        let mut classic = classic();
        (classic.graphics.msaa, classic.graphics.shadows, classic.graphics.effects, classic.graphics.render_scale) = (1, Quality::Low, Quality::High, 0.6);
        (classic.gameplay.ui_scale, classic.gameplay.cursor_scale, classic.gameplay.unit_limit) = (1.5, 2.0, 500);
        (classic.gameplay.classic_pixels, classic.graphics.shadow_depth) = (true, 0.3);
        assert_eq!(classic.experience(), Experience::Classic);
        classic.graphics.bloom = true;
        assert_eq!((classic.experience(), classic.experience_from()), (Experience::Custom, Experience::Classic), "TA had none of it");
    }

    /// Nothing is lost by trying the other: each comes back as it was left, its light and its skin too.
    #[test]
    fn each_comes_back_as_it_was_left() {
        let mut config = at(Preset::Ultra);
        config.graphics.unit_skin = "builtin:navy".into();
        config.graphics.terrain_relight = 0.8;
        (config.gameplay.unit_limit, config.gameplay.coach) = (4000, Coach::Off);
        let reborn = config.clone();
        config.choose_experience(Experience::Classic);
        assert_eq!((config.graphics.preset, config.graphics.unit_skin.as_str(), config.graphics.msaa), (Preset::Ultra, "reborn", 8));
        config.gameplay.unit_limit = 400;
        config.gameplay.classic_pixels = true;
        config.choose_experience(Experience::Reborn);
        assert_eq!((&config.graphics, config.gameplay.unit_limit, config.gameplay.coach), (&reborn.graphics, 4000, Coach::Off));
        assert!(config.gameplay.classic_pixels, "no part of either: it stays as set");
        config.choose_experience(Experience::Classic);
        assert_eq!((config.experience(), config.gameplay.unit_limit), (Experience::Classic, 400));
        // (A mixture is kept too, and comes back with CUSTOM; from the other it was made, still.)
        Part::Camera.set_reborn(&mut config);
        assert_eq!(config.experience(), Experience::Custom);
        config.choose_experience(Experience::Classic);
        assert_eq!((config.experience(), config.graphics.camera), (Experience::Classic, CameraStyle::Classic), "whole again");
        config.choose_experience(Experience::Custom);
        assert_eq!((config.experience(), config.graphics.camera, config.gameplay.classic_interface), (Experience::Custom, CameraStyle::Modern, true));
    }

    /// Another graphics level picked meanwhile holds in the one come back to: its own light, and as much more as was the
    /// player's own.
    #[test]
    fn another_level_picked_meanwhile_holds() {
        let mut config = at(Preset::Ultra);
        config.graphics.terrain_relight = 0.8;
        config.choose_experience(Experience::Classic);
        Preset::Medium.apply(&mut config.graphics);
        config.graphics.preset = Preset::Medium;
        config.choose_experience(Experience::Reborn);
        let mut medium = at(Preset::Medium);
        medium.graphics.terrain_relight = 0.8;
        assert_eq!(config.graphics, medium.graphics);
        // (Chosen before a level was picked for the graphics card: the game's own first start, on Linux.)
        let mut config = classic();
        assert_eq!(config.graphics.preset, Preset::Auto, "still to be picked");
        Preset::Low.apply(&mut config.graphics);
        config.graphics.preset = Preset::Low;
        assert_eq!(config.experience(), Experience::Classic);
        config.choose_experience(Experience::Reborn);
        assert_eq!(config.graphics, at(Preset::Low).graphics);
    }

    /// CUSTOM asked for is CUSTOM before anything is changed, and changes nothing by itself.
    #[test]
    fn custom_is_what_was_asked_for() {
        for whole in [Experience::Classic, Experience::Reborn] {
            let mut config = Config::default();
            config.choose_experience(whole);
            let before = config.clone();
            assert!(config.choose_experience(Experience::Custom));
            assert_eq!((config.experience(), config.experience_from()), (Experience::Custom, whole));
            assert_eq!((&config.graphics, &config.gameplay), (&before.graphics, &before.gameplay));
            config.choose_experience(whole);
            assert_eq!((config.experience(), &config.graphics, &config.gameplay), (whole, &before.graphics, &before.gameplay));
        }
    }

    /// Settings made by hand to be all of TA's are the classic ones, whatever was chosen; and noted as that, one
    /// changed after it is held against them.
    #[test]
    fn settings_made_by_hand_are_known_for_what_they_are() {
        let mut config = Config::default();
        for part in Part::ALL {
            part.set_classic(&mut config);
        }
        assert_eq!(config.experience(), Experience::Classic);
        config.note_experience();
        config.graphics.camera = CameraStyle::Modern;
        assert_eq!((config.experience(), config.experience_from()), (Experience::Custom, Experience::Classic));
    }

    /// What the settings are held against is the experience they are of: CLASSIC TA as chosen has no change of the
    /// player's in it, at any graphics level, and one setting changed in it is that one alone.
    #[test]
    fn classic_as_chosen_is_as_it_came() {
        let screen = Some((2560, 1440));
        let kind = Some(GpuKind::Discrete);
        for level in Preset::LEVELS {
            let mut config = at(level);
            (config.graphics.width, config.graphics.height, config.graphics.window_mode) = (2560, 1440, crate::WindowMode::Fullscreen);
            config.choose_experience(Experience::Classic);
            let came = config.as_it_came(screen, kind);
            assert_eq!(came.gameplay, config.gameplay);
            assert!(!came.graphics.level_options_differ(&config.graphics), "{level:?}");
            assert_eq!((came.graphics.camera, came.graphics.terrain_relight, came.graphics.shadow_depth, came.graphics.preset), (CameraStyle::Classic, 0.0, 1.0, level));
            config.graphics.bloom = true;
            let mut came = config.as_it_came(screen, kind).graphics;
            assert!(!came.bloom && came.preset == level, "{level:?}: held against the same");
            came.bloom = true;
            assert!(!came.level_options_differ(&config.graphics), "{level:?}: that one alone");
        }
    }

    /// The settings file: nothing of this in one that never chose, all of it in one that did, and read back the same;
    /// and one with less in it, or more, is read for the rest.
    #[test]
    fn the_file_tells_of_a_choice_only_where_there_was_one() {
        let untouched = toml::to_string_pretty(&Config::default()).unwrap();
        assert!(!untouched.contains("experience"), "{untouched}");
        let mut config = classic();
        config.choose_experience(Experience::Reborn);
        let text = toml::to_string_pretty(&config).unwrap();
        assert!(text.contains("[experience.classic]") && !text.contains("from ="), "{text}");
        assert_eq!(toml::from_str::<Config>(&text).unwrap(), config);
        config.choose_experience(Experience::Classic);
        let text = toml::to_string_pretty(&config).unwrap();
        assert!(text.contains("[experience]\nfrom = \"Classic\"\n"), "{text}");
        assert_eq!(toml::from_str::<Config>(&text).unwrap(), config);
        let mut odd: Config = toml::from_str("[experience]\nfrom = \"Classic\"\nsomething_newer = 3\n[experience.reborn]\nunit_limit = 900\nshadow_depth = nan\n[gameplay]\nunit_limit = 700\n").unwrap();
        assert!(odd.sanitize());
        assert_eq!((odd.gameplay.unit_limit, odd.experience()), (700, Experience::Reborn));
        odd.choose_experience(Experience::Classic);
        odd.choose_experience(Experience::Reborn);
        assert_eq!((odd.gameplay.unit_limit, odd.graphics.shadow_depth), (700, 0.0));
    }
}
