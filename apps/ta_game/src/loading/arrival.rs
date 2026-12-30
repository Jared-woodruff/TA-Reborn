//! The first moments of what was loaded, its loading screen still over them. A battle is handed over the
//! moment it is loaded, and what is left of the screen's shot plays over it: the last of the map lit,
//! the fall to where the player begins, and the table's picture going over into the battle's own as its
//! camera comes down the rest of the way (`flight.rs`). A saved game catches up with its battle under
//! it, the light on the map telling how far it is.
//!
//! While nothing of the battle shows yet a battle at this computer waits for it, and no input reaches
//! it: any key or button cuts the shot short. A battle over the network goes on for everybody, and so
//! it does here.
//!
//! The menus come up under the last of the world the game started with (`world.rs`), which is drawn
//! between what they stand over and themselves ([`Arrival::under`]), and take the player's input as soon
//! as they are to be seen. Over the intro it stands until that has something to show ([`Arrival::wait`]).

use glam::Vec3;
use ta_render::Camera;
use ta_render::orbit::Under;
use ta_render::sand_table::Fog;
use ta_ui::loading::opening::Sky;
use winit::event::WindowEvent;

use super::{CatchingUp, LoadingHost};

pub struct Arrival {
    host: LoadingHost,
    descent: Descent,
    catching_up: bool,
}

/// The battle's camera on its way down to where it is to be, the loading screen's picture going from
/// over it.
#[derive(Default)]
struct Descent {
    /// Where it is to be: known once there is a battle to look at (a saved game's has caught up).
    home: Option<(Vec3, f32)>,
    /// The player has moved the view: where it looks is theirs, and it goes on coming down over that.
    placed: bool,
    /// All of it is theirs: a view they called up has a height of its own.
    taken: bool,
}

impl Descent {
    /// The `camera` farther off than it is to be: `by` of the zoom it is to have (0..1), but no farther
    /// off than `farthest`, the zoom that shows the whole map.
    fn steer(&mut self, camera: &mut Camera, by: f32, farthest: f32) {
        if self.taken {
            return;
        }
        let (focus, zoom) = *self.home.get_or_insert((camera.focus, camera.zoom));
        if !self.placed {
            (camera.focus.x, camera.focus.z) = (focus.x, focus.z);
        }
        camera.zoom = (zoom * by).max(farthest.min(zoom));
    }

    /// The player's controls have had the `camera`, which looked at `was.0` from as near as `was.1`
    /// before: the `wheel` turned, or a view they had kept `recalled`.
    fn moved(&mut self, was: (Vec3, f32), camera: &Camera, wheel: bool, recalled: bool) {
        let Some((_, zoom)) = &mut self.home else { return };
        let elsewhere = (was.0.x, was.0.z) != (camera.focus.x, camera.focus.z);
        if recalled && (elsewhere || was.1 != camera.zoom) {
            self.taken = true;
        } else if wheel {
            // (As much nearer, or farther off, in the end.)
            *zoom = (*zoom * camera.zoom / was.1.max(1e-3)).min(crate::app::MAX_ZOOM);
            self.placed = true;
        } else if elsewhere {
            self.placed = true;
        }
    }
}

impl Arrival {
    /// The loading screen `host` goes on over what it loaded; none where it has nothing to go on with.
    pub fn over(host: LoadingHost) -> Option<Arrival> {
        (host.has_scene() || host.has_world()).then_some(Arrival { host, descent: Descent::default(), catching_up: false })
    }

    /// It is drawn under the game's interface: over the menus.
    pub fn under(&self) -> bool {
        !self.host.has_scene()
    }

    /// The title menu takes the name from it, in the sky it stands in there: none with reduced motion,
    /// which has it fade there.
    pub fn give_name(&mut self) -> Option<Sky> {
        let aspect = self.host.aspect();
        let world = self.host.world().filter(|w| w.gives_name())?;
        world.take_name();
        Some(world.sky(aspect))
    }

    /// The great logo's pictures, made for this screen, for the interface of the menus it is drawn under (`to`).
    pub fn lend_logo(&self, to: &egui::Context) {
        if self.under() {
            ta_ui::logo::borrow(&self.host.interface(), to);
            ta_ui::seasonal::borrow(&self.host.interface(), to);
        }
    }

    /// The film of a menu theme the game started under, for the menus to go on with ([`crate::menu_theme::Look::go_on_with`]).
    pub fn give_film(&mut self) -> Option<ta_ui::film::Film> {
        self.host.world().and_then(|world| world.give_film())
    }

    /// How long nothing is seen of the menus' own picture once the world begins to go from over it (seconds).
    pub fn covers_for(&mut self) -> f32 {
        self.host.world().map_or(0.0, |world| world.covers_for())
    }

    /// The light of what it loaded, for the clouds that part over it.
    pub fn lit(&mut self, lands: Under) {
        if let Some(world) = self.host.world() {
            world.lit(lands);
        }
    }

    /// What it loaded has nothing to show yet (`waits`): the world stays over it, whole, till it has.
    pub fn wait(&mut self, waits: bool) {
        if let Some(world) = self.host.world() {
            world.wait(waits);
        }
    }

    /// The world the game started under is still whole over what it loaded.
    pub fn stands(&mut self) -> bool {
        self.host.world().is_some_and(|world| world.stands())
    }

    /// Nothing of the battle shows yet.
    pub fn covers(&self) -> bool {
        self.host.moment().is_some_and(|m| m.covers())
    }

    /// It is all over, and the battle's camera down. (And the game speaks for the window again.)
    pub fn gone(&self) -> bool {
        self.host.world_gone() && self.host.moment().is_none_or(|m| m.gone() || m.over >= 1.0 && self.descent.taken) && !self.host.is_read_out()
    }

    /// The player has seen enough of it. (Not of a saved game catching up: that takes as long as it
    /// does.)
    pub fn cut_short(&mut self) {
        if !self.catching_up {
            self.host.cut_short();
        }
    }

    /// A window's event: for the way out of a battle catching up; and whether the window has the focus,
    /// without which the screen holds still.
    pub fn event(&mut self, event: &WindowEvent) {
        if self.catching_up || matches!(event, WindowEvent::Focused(_)) {
            self.host.interface_event(event);
        }
    }

    /// CANCEL pressed while the battle catches up.
    pub fn take_way_out(&mut self) -> bool {
        self.host.take_way_out()
    }

    /// A screen reader (`active`: one listens) hears of this screen while a battle catches up under it, its
    /// way out with it; else of the `game`.
    pub fn read_out(&mut self, game: &mut egui_winit::State, active: bool) {
        self.host.read_out(game, self.catching_up, active);
    }

    /// Its own part of the window's voice: what is asked of it by a screen reader; none where the game has it.
    pub fn read_by(&mut self) -> Option<&mut LoadingHost> {
        self.host.is_read_out().then_some(&mut self.host)
    }

    /// The battle's camera while the picture is over it: farther off than it is to be, and coming down
    /// as the picture goes. No farther off than `farthest`, the zoom that shows the whole map.
    pub fn steer(&mut self, camera: &mut Camera, farthest: f32) {
        if let Some(moment) = self.host.moment().filter(|_| !self.catching_up) {
            self.descent.steer(camera, moment.zoom(), farthest);
        }
    }

    /// The player's controls have had the battle's `camera`, which looked at `was.0` from as near as
    /// `was.1` before ([`Descent::moved`]).
    pub fn moved(&mut self, was: (Vec3, f32), camera: &Camera, wheel: bool, recalled: bool) {
        self.descent.moved(was, camera, wheel, recalled);
    }

    /// The view is on its way to a place the player asked for: it comes down there.
    pub fn looks_elsewhere(&mut self) {
        self.descent.placed = true;
    }

    /// `dt` seconds on, over a battle seen by `camera` (or one catching up) under the player's `fog` of
    /// war, and laid out for its next frame ([`Self::draw`]).
    pub fn frame(&mut self, dt: f32, camera: &Camera, fog: Option<Fog>, catching_up: Option<CatchingUp>) {
        self.catching_up = catching_up.is_some();
        self.host.over_the_game(dt, camera, fog, catching_up);
    }

    /// Draws it into the game's frame, its interface and all: over the battle's, or under the menus'.
    pub fn draw(&mut self, encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) {
        self.host.encode_over(encoder, view);
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;

    const HOME: Vec3 = Vec3::new(1000.0, 0.0, 800.0);

    /// A camera at [`HOME`], 1.6 near, on its way down to there, `frames` of the way over.
    fn coming_down(frames: u32) -> (Descent, Camera) {
        let mut camera = Camera::new(Vec2::new(1600.0, 900.0));
        (camera.focus, camera.zoom) = (HOME, 1.6);
        let mut descent = Descent::default();
        for k in 0..frames {
            descent.steer(&mut camera, share(k), 0.1);
        }
        (descent, camera)
    }

    /// How much of its zoom it has in frame `k`: a third at first, all of it from the thirtieth on.
    fn share(k: u32) -> f32 {
        (0.36 + 0.64 * k as f32 / 30.0).min(1.0)
    }

    /// The rest of the way down, the player's hands off it.
    fn down(mut descent: Descent, mut camera: Camera, from: u32) -> Camera {
        for k in from..40 {
            let was = (camera.focus, camera.zoom);
            descent.moved(was, &camera, false, false);
            descent.steer(&mut camera, share(k), 0.1);
        }
        camera
    }

    #[test]
    fn left_alone_the_camera_comes_down_home() {
        let (descent, camera) = coming_down(10);
        assert!(camera.zoom < 1.0, "it is still far off: {}", camera.zoom);
        let camera = down(descent, camera, 10);
        assert_eq!((camera.focus, camera.zoom), (HOME, 1.6));
    }

    /// Scrolled as the battle comes up, the view is the player's, and it goes on coming down there: it
    /// stayed as far off as it was, two or three times what a battle begins at.
    #[test]
    fn a_view_scrolled_on_its_way_comes_down_there() {
        let (mut descent, mut camera) = coming_down(10);
        let was = (camera.focus, camera.zoom);
        camera.focus.x += 90.0;
        descent.moved(was, &camera, false, false);
        let camera = down(descent, camera, 10);
        assert_eq!((camera.focus, camera.zoom), (HOME + Vec3::X * 90.0, 1.6));
    }

    /// The wheel turned meanwhile counts for where it ends, as nearly as it is to come.
    #[test]
    fn the_wheel_counts_for_where_it_ends() {
        for (by, ends) in [(1.15, 1.6 * 1.15), (0.5, 0.8), (40.0, crate::app::MAX_ZOOM)] {
            let (mut descent, mut camera) = coming_down(10);
            let was = (camera.focus, camera.zoom);
            camera.zoom *= by;
            camera.focus.z += 30.0;
            descent.moved(was, &camera, true, false);
            let camera = down(descent, camera, 10);
            assert!((camera.zoom / ends - 1.0).abs() < 1e-4 && camera.focus.z == HOME.z + 30.0, "{by}: {}", camera.zoom);
        }
    }

    /// A view called up by its key is left as it is; the key of one never kept changes nothing.
    #[test]
    fn a_view_called_up_is_left_as_it_is() {
        let (mut descent, mut camera) = coming_down(10);
        let was = (camera.focus, camera.zoom);
        descent.moved(was, &camera, false, true);
        assert!(!descent.taken);
        (camera.focus, camera.zoom) = (Vec3::new(40.0, 0.0, 60.0), 0.3);
        descent.moved(was, &camera, false, true);
        let camera = down(descent, camera, 10);
        assert_eq!((camera.focus, camera.zoom), (Vec3::new(40.0, 0.0, 60.0), 0.3));
    }

    /// Turned meanwhile it comes down home, turned.
    #[test]
    fn turning_the_view_changes_nothing_of_it() {
        let (mut descent, mut camera) = coming_down(10);
        let was = (camera.focus, camera.zoom);
        camera.yaw = 0.7;
        descent.moved(was, &camera, false, false);
        let camera = down(descent, camera, 10);
        assert_eq!((camera.focus, camera.zoom, camera.yaw), (HOME, 1.6, 0.7));
    }
}
