//! A unit's animations (`objects3d/<id>.anims`, ta_formats' `anims`): its walk, its deaths and
//! what it plays as it works (a building's `active`, `open` and `upgrade`: [`super::work`]), made
//! from Forged Alliance's (`.sca`) for its model (docs/SUPCOM_UNITS.md).
//!
//! An animation turns and moves the mesh's bones, each relative to its parent; the model's pieces
//! are those bones laid along the model's axes at their places at rest ([`super::model`]). So a
//! frame's bones are composed down the skeleton (a bone the animation leaves alone keeps its place
//! and turn at rest under its parent), and each piece is drawn where its bone has gone, turned by
//! its bone's turn less its turn at rest: the piece then holds its vertices where the mesh's
//! skinning puts them. Each piece's place and turn under its parent piece, less where it stands in
//! the model, is the key, in a TA script's units and axes (moves along x negated, turns about z;
//! applied about y, then x, then z, as the engine composes a script's).
//!
//! A walk's root keeps to where it stands (the unit's own movement carries it): its going across
//! the ground over the cycle is taken out, its rise and fall kept. A death keeps all of its root's
//! movement (a falling, toppling body), as a building's clips do.
//!
//! A walk is a cycle: its last frame, at its end, is its first again. Some of Forged Alliance's end
//! elsewhere (UEL0106's knees 36° and 25° out, URL0107's upper leg 40°), which would jump back
//! once a step: the difference is eased in over the cycle's last quarter ([`close_loop`]). A
//! building's `active` loop is closed so too. A clip played at another rate than its animation's
//! (`SetRate(0.5)`: a Seraphim hydrocarbon plant's) has its times stretched by it.
//!
//! A turn has two sets of turns about y, x and z: past a quarter turn about x, the one with x
//! within a quarter turn has y and z half a turn off. Each frame's are those nearer the frame
//! before's (the first's those nearer none at all), so that a piece folding past upright (the
//! Soul Ripper's legs, 95° about x) turns on as it does rather than half a turn about y and z
//! between two keys, as anything going from key to key along each axis (a script's turns, the
//! game's clips) would show it ([`continuous`]).
//!
//! In plain arithmetic, with our own arctangent ([`crate::convert::trig`]): the same bytes on every
//! computer.

use ta_formats::anims::{Anims, Clip, Key};

use crate::convert::trig::atan2;
use crate::sca::Animation;
use crate::scm::Mesh;

/// A place and a turn (a unit quaternion, `[w, x, y, z]`).
pub type Pose = ([f64; 3], [f64; 4]);

/// The least move (65,536ths of a pixel) or turn (angle units) a piece must make in some frame
/// for the clip to move it.
const STILL: i32 = 64;

/// One of a unit's animations to make a clip of for its work (see [`super::work`]): what it is
/// played for, the animation, how fast it plays, and whether it is a cycle.
pub struct Work<'a> {
    pub name: &'a str,
    pub animation: &'a Animation,
    pub rate: f64,
    pub cycle: bool,
}

/// `walk` (a cycle), `deaths` and `work` made into clips for the model made of `mesh` (`pieces`:
/// each piece's bone, in the model's order: `model::Converted::bones`), its mesh units `pixels`
/// pixels. Clips that move no piece are left out.
pub fn anims(mesh: &Mesh, pieces: &[usize], pixels: f64, walk: Option<&Animation>, deaths: &[Animation], work: &[Work]) -> Anims {
    let mut clips = Vec::new();
    if let Some(w) = walk
        && let Some(c) = clip("walk", mesh, pieces, pixels, w, Root::Stays, 1.0, true)
    {
        clips.push(c);
    }
    for (k, d) in deaths.iter().enumerate() {
        let name = if k == 0 { "death".to_string() } else { format!("death{}", k + 1) };
        if let Some(c) = clip(&name, mesh, pieces, pixels, d, Root::Goes, 1.0, false) {
            clips.push(c);
        }
    }
    for w in work {
        if let Some(c) = clip(w.name, mesh, pieces, pixels, w.animation, Root::Goes, w.rate, w.cycle) {
            clips.push(c);
        }
    }
    Anims { clips }
}

/// Whether a clip's root keeps to where it stands across the ground (a walk's: the unit's own
/// movement carries it) or goes where its animation takes it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Root {
    Stays,
    Goes,
}

/// One animation as a clip (its root as `root` says, played at `rate`, closed as a cycle where
/// it is one), or none if it moves nothing.
#[allow(clippy::too_many_arguments)]
fn clip(name: &str, mesh: &Mesh, pieces: &[usize], pixels: f64, anim: &Animation, root: Root, rate: f64, cycle: bool) -> Option<Clip> {
    let walk = root == Root::Stays;
    if anim.frames.is_empty() || pieces.is_empty() {
        return None;
    }
    let rest = rest(mesh);
    // Each mesh bone's in the animation, by name.
    let bone_in: Vec<Option<usize>> = mesh.bones.iter().map(|b| anim.bone(&b.name)).collect();
    let local = |b: usize, frame: usize| -> Pose {
        match bone_in[b] {
            Some(a) => {
                let (p, q) = anim.frames[frame].keys[a];
                (p.map(f64::from), normalized(q.map(f64::from)))
            }
            None => (mesh.bones[b].position.map(f64::from), normalized(mesh.bones[b].rotation.map(f64::from))),
        }
    };
    // Where the walk's root starts, across the ground (taken out of every frame).
    let roots: Vec<usize> = (0..mesh.bones.len()).filter(|&b| mesh.bones[b].parent.is_none()).collect();
    let start: Vec<[f64; 3]> = roots.iter().map(|&b| local(b, 0).0).collect();
    let mut frames: Vec<Vec<Key>> = Vec::with_capacity(anim.frames.len());
    for f in 0..anim.frames.len() {
        // The bones composed down the skeleton (parents come first in a mesh).
        let mut world: Vec<Pose> = Vec::with_capacity(mesh.bones.len());
        for b in 0..mesh.bones.len() {
            let (mut place, turn) = local(b, f);
            let pose = match mesh.bones[b].parent {
                None => {
                    if walk && let Some(r) = roots.iter().position(|&r| r == b) {
                        place[0] = start[r][0];
                        place[2] = start[r][2];
                    }
                    (place, turn)
                }
                Some(p) => {
                    let (pp, pq) = world[p];
                    let moved = rotate(pq, place);
                    ([pp[0] + moved[0], pp[1] + moved[1], pp[2] + moved[2]], multiply(pq, turn))
                }
            };
            world.push(pose);
        }
        // Each piece drawn where its bone is, turned by its bone's turn less its turn at rest.
        let drawn: Vec<Pose> = (0..mesh.bones.len()).map(|b| (world[b].0, multiply(world[b].1, conjugate(rest[b].1)))).collect();
        let keys = pieces
            .iter()
            .map(|&b| {
                let (place, turn, at_rest) = match mesh.bones[b].parent {
                    None => (drawn[b].0, drawn[b].1, rest[b].0),
                    Some(p) => {
                        let back = conjugate(drawn[p].1);
                        let d = [drawn[b].0[0] - drawn[p].0[0], drawn[b].0[1] - drawn[p].0[1], drawn[b].0[2] - drawn[p].0[2]];
                        let r = [rest[b].0[0] - rest[p].0[0], rest[b].0[1] - rest[p].0[1], rest[b].0[2] - rest[p].0[2]];
                        (rotate(back, d), multiply(back, drawn[b].1), r)
                    }
                };
                key(place, turn, at_rest, pixels)
            })
            .collect();
        frames.push(keys);
    }
    continuous(&mut frames);
    // The pieces it moves.
    let moved: Vec<usize> = (0..pieces.len())
        .filter(|&k| frames.iter().any(|keys| keys[k].moved.iter().chain(&keys[k].turned).any(|v| v.abs() >= STILL)))
        .collect();
    if moved.is_empty() {
        return None;
    }
    let first = anim.frames[0].time;
    // (Played at `rate`: its times stretched by it.)
    let rate = if rate > 0.0 && rate.is_finite() { rate as f32 } else { 1.0 };
    let seconds = anim.duration.max(anim.frames.last().map_or(0.0, |f| f.time - first)) / rate;
    let times: Vec<f32> = anim.frames.iter().map(|f| ((f.time - first) / rate).max(0.0).min(seconds)).collect();
    if cycle {
        close_loop(&mut frames, &times, seconds);
    }
    Some(Clip {
        name: name.to_string(),
        seconds,
        pieces: moved.iter().map(|&k| k as u32).collect(),
        times,
        keys: frames.iter().flat_map(|keys| moved.iter().map(|&k| keys[k])).collect(),
    })
}

/// A turn's other turns about x, y and z (a script's, `[x, y, z]` in angle units, z negated as a
/// script turns): the same turn (`R = Ry Rx Rz` with y and z half a turn on, x the other side of
/// a quarter turn: `Ry(y + pi) Rx(pi - x) Rz(z + pi)`).
fn other_turns(t: [i32; 3]) -> [i32; 3] {
    let wrap = |a: i64| -> i32 { (a.rem_euclid(65536) as i32 + 32768) % 65536 - 32768 };
    [wrap(32768 - t[0] as i64), wrap(t[1] as i64 + 32768), wrap(t[2] as i64 + 32768)]
}

/// How far apart two sets of turns are: about each axis the short way round, added up.
fn apart(a: [i32; 3], b: [i32; 3]) -> i64 {
    (0..3).map(|c| ((a[c] as i64 - b[c] as i64).rem_euclid(65536) as i32 as i16 as i64).abs()).sum()
}

/// Each piece's turns in each frame those of its two sets (see the module's notes) nearer the
/// frame before's; in the first, those nearer no turn at all (a tie: as `key` has them).
pub fn continuous(frames: &mut [Vec<Key>]) {
    let Some(pieces) = frames.first().map(Vec::len) else { return };
    for k in 0..pieces {
        let mut before = [0i32; 3];
        for keys in frames.iter_mut() {
            let Some(key) = keys.get_mut(k) else { break };
            let other = other_turns(key.turned);
            if apart(other, before) < apart(key.turned, before) {
                key.turned = other;
            }
            before = key.turned;
        }
    }
}

/// The share of a walk's cycle over which a last frame out of step with its first is eased back.
const EASE: f32 = 0.25;

/// A cycle's last frame, where it ends the cycle (at its length: the next frame shown is its
/// first), made its first again, the difference eased in over the cycle's last quarter (at least
/// its last frame's step) so nothing jumps. A cycle whose last frame comes before its length is
/// already closed: the clip goes back to its first frame over the time left.
pub fn close_loop(frames: &mut [Vec<Key>], times: &[f32], seconds: f32) {
    let n = frames.len().min(times.len());
    if n < 2 || times[n - 1] + 1e-4 < seconds {
        return;
    }
    let end = times[n - 1];
    let window = (seconds * EASE).max(end - times[n - 2]).max(1e-6);
    let from = end - window;
    let wrap = |a: i64| -> i32 { (a.rem_euclid(65536) as i32 + 32768) % 65536 - 32768 };
    for k in 0..frames[0].len() {
        let (a, z) = (frames[0][k], frames[n - 1][k]);
        let moved: [i64; 3] = std::array::from_fn(|c| a.moved[c] as i64 - z.moved[c] as i64);
        let turned: [i64; 3] = std::array::from_fn(|c| wrap(a.turned[c] as i64 - z.turned[c] as i64) as i64);
        if moved.iter().chain(&turned).all(|&d| d == 0) {
            continue;
        }
        for f in 1..n {
            if times[f] <= from {
                continue;
            }
            let share = ((times[f] - from) / window).clamp(0.0, 1.0) as f64;
            let key = &mut frames[f][k];
            for c in 0..3 {
                key.moved[c] = (key.moved[c] as i64 + (moved[c] as f64 * share).round() as i64).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
                key.turned[c] = wrap(key.turned[c] as i64 + (turned[c] as f64 * share).round() as i64);
            }
        }
    }
}

/// Each bone's place and turn in the model (mesh units) at the last frame of `anim` (as a weapon's
/// unpacking leaves it), composed down the skeleton as [`anims`] composes a frame's (a bone the
/// animation leaves alone keeps its place and turn at rest under its parent, the root goes where the
/// animation takes it); with no animation, or one without frames, at rest.
pub fn posed(mesh: &Mesh, anim: Option<&Animation>) -> Vec<Pose> {
    let Some((anim, frame)) = anim.and_then(|a| Some((a, a.frames.last()?))) else { return rest(mesh) };
    let mut world: Vec<Pose> = Vec::with_capacity(mesh.bones.len());
    for bone in &mesh.bones {
        let (place, turn) = match anim.bone(&bone.name).and_then(|a| frame.keys.get(a)) {
            Some((p, q)) => (p.map(f64::from), normalized(q.map(f64::from))),
            None => (bone.position.map(f64::from), normalized(bone.rotation.map(f64::from))),
        };
        world.push(match bone.parent {
            None => (place, turn),
            Some(p) => {
                let (pp, pq) = world[p];
                let moved = rotate(pq, place);
                ([pp[0] + moved[0], pp[1] + moved[1], pp[2] + moved[2]], multiply(pq, turn))
            }
        });
    }
    world
}

/// Each bone's place and turn at rest, its parents' composed with its own.
pub fn rest(mesh: &Mesh) -> Vec<Pose> {
    let mut out: Vec<Pose> = Vec::with_capacity(mesh.bones.len());
    for bone in &mesh.bones {
        let (place, turn) = (bone.position.map(f64::from), normalized(bone.rotation.map(f64::from)));
        out.push(match bone.parent {
            None => (place, turn),
            Some(p) => {
                let (pp, pq) = out[p];
                let moved = rotate(pq, place);
                ([pp[0] + moved[0], pp[1] + moved[1], pp[2] + moved[2]], multiply(pq, turn))
            }
        });
    }
    out
}

/// A piece at `place` under its parent turned by `turn`, standing at `at_rest` there in the model,
/// as a script's move and turn (mesh units `pixels` pixels).
fn key(place: [f64; 3], turn: [f64; 4], at_rest: [f64; 3], pixels: f64) -> Key {
    let fixed = |v: f64| (v * pixels * 65536.0).round().clamp(i32::MIN as f64, i32::MAX as f64) as i32;
    // (A script's x moves are negated: the engine's x is the mesh's.)
    let moved = [-fixed(place[0] - at_rest[0]), fixed(place[1] - at_rest[1]), fixed(place[2] - at_rest[2])];
    let (y, x, z) = euler_yxz(turn);
    let units = |radians: f64| -> i32 { ((radians * 32768.0 / std::f64::consts::PI).round() as i64).rem_euclid(65536) as i32 };
    let wrapped = |a: i32| if a >= 32768 { a - 65536 } else { a };
    // (And its z turns.)
    Key { moved, turned: [wrapped(units(x)), wrapped(units(y)), wrapped(units(-z))] }
}

/// Under this, the cosine of the turn about x counts as none: the piece points straight up or
/// down, where the turns about y and z are one.
const STRAIGHT_UP: f64 = 1e-6;

/// The turns about y, x and z (radians) that composed so (`R = Ry Rx Rz`) make `q`.
fn euler_yxz(q: [f64; 4]) -> (f64, f64, f64) {
    let [w, x, y, z] = q;
    let m00 = 1.0 - 2.0 * (y * y + z * z);
    let m01 = 2.0 * (x * y - w * z);
    let m02 = 2.0 * (x * z + w * y);
    let m22 = 1.0 - 2.0 * (x * x + y * y);
    let m10 = 2.0 * (x * y + w * z);
    let m11 = 1.0 - 2.0 * (x * x + z * z);
    let m12 = (2.0 * (y * z - w * x)).clamp(-1.0, 1.0);
    // asin(-m12), from the arctangent: the same bits everywhere.
    let cos_pitch = (1.0 - m12 * m12).max(0.0).sqrt();
    let pitch = atan2(-m12, cos_pitch);
    if cos_pitch < STRAIGHT_UP {
        // Pointing straight up or down (sin x = -m12, ±1), the turns about y and z are one: with
        // none about z, the row Ry Rx makes of x's axis holds the turn about y (its first two
        // entries cos y and sin y, the second's sign with sin x's).
        return (atan2(-m12 * m01, m00), pitch, 0.0);
    }
    (atan2(m02, m22), pitch, atan2(m10, m11))
}

fn normalized(q: [f64; 4]) -> [f64; 4] {
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if n > 0.0 { q.map(|v| v / n) } else { [1.0, 0.0, 0.0, 0.0] }
}

pub fn conjugate(q: [f64; 4]) -> [f64; 4] {
    [q[0], -q[1], -q[2], -q[3]]
}

/// The quaternion product `a b`.
pub fn multiply(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let [aw, ax, ay, az] = a;
    let [bw, bx, by, bz] = b;
    [
        aw * bw - ax * bx - ay * by - az * bz,
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
    ]
}

/// `v` turned by the unit quaternion `q`.
pub fn rotate(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let [w, x, y, z] = q;
    let c = [y * v[2] - z * v[1], z * v[0] - x * v[2], x * v[1] - y * v[0]];
    let cc = [y * c[2] - z * c[1], z * c[0] - x * c[2], x * c[1] - y * c[0]];
    [v[0] + 2.0 * (w * c[0] + cc[0]), v[1] + 2.0 * (w * c[1] + cc[1]), v[2] + 2.0 * (w * c[2] + cc[2])]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sca::Frame;
    use crate::scm::Bone;

    /// A hip (the root, at rest 2 up) and a leg under it resting turned a quarter about x (as
    /// Supreme Commander's bones may rest), 1 ahead of it.
    fn mesh() -> Mesh {
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let bone = |name: &str, parent: Option<usize>, position: [f32; 3], rotation: [f32; 4]| Bone { name: name.into(), parent, position, rotation, rest_inverse: [0.0; 16] };
        Mesh { bones: vec![bone("Hip", None, [0.0, 2.0, 0.0], [1.0, 0.0, 0.0, 0.0]), bone("Leg", Some(0), [0.0, 0.0, 1.0], [s, s, 0.0, 0.0])], vertices: Vec::new(), triangles: Vec::new(), info: String::new() }
    }

    fn animation(keys: Vec<Vec<([f32; 3], [f32; 4])>>) -> Animation {
        let frames = keys.into_iter().enumerate().map(|(k, keys)| Frame { time: k as f32 * 0.5, flags: 0, keys }).collect();
        Animation { duration: 1.0, bones: vec!["hip".into(), "LEG".into()], parents: vec![None, Some(0)], root: ([0.0; 3], [1.0, 0.0, 0.0, 0.0]), frames }
    }

    #[test]
    fn a_bone_at_rest_is_a_piece_at_rest_and_its_turns_are_a_scripts() {
        let m = mesh();
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let rest = ([0.0, 2.0, 0.0], [1.0, 0.0, 0.0, 0.0]);
        let leg_rest = ([0.0, 0.0, 1.0], [s, s, 0.0, 0.0]);
        // The leg turned a further quarter about its own x (the model's x: it rests turned about
        // x), and the hip walked 3 ahead and up 0.5.
        let leg_on = ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0, 0.0]);
        let a = animation(vec![vec![rest, leg_rest], vec![([0.0, 2.5, 3.0], [1.0, 0.0, 0.0, 0.0]), leg_on]]);
        let clips = anims(&m, &[0, 1], 32.0, Some(&a), &[], &[]);
        let walk = clips.clip("walk").unwrap();
        assert_eq!(walk.pieces, [0, 1], "both move");
        assert_eq!(walk.frame(0), [Key::default(); 2], "the first frame is the rest");
        let [hip, leg] = [walk.frame(1)[0], walk.frame(1)[1]];
        assert_eq!(hip.moved, [0, (0.5 * 32.0 * 65536.0) as i32, 0], "the walk's root rises, its way ahead taken out");
        assert_eq!(leg.moved, [0, 0, 0]);
        assert_eq!(leg.turned, [16384, 0, 0], "a quarter about x");
        // A death keeps its root's going.
        let clips = anims(&m, &[0, 1], 32.0, None, &[a.clone(), a], &[]);
        assert_eq!(clips.clips.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["death", "death2"]);
        assert_eq!(clips.clip("death").unwrap().frame(1)[0].moved[2], (3.0 * 32.0 * 65536.0) as i32);
    }

    #[test]
    fn a_turn_about_z_or_y_reads_back_as_a_scripts() {
        // A script's z turn is negated (a positive one turns the piece's x towards -y).
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let k = key([0.0; 3], [half, 0.0, 0.0, half], [0.0; 3], 1.0);
        assert_eq!(k.turned, [0, 0, -16384]);
        let k = key([0.0; 3], [half, 0.0, half, 0.0], [0.0; 3], 1.0);
        assert_eq!(k.turned, [0, 16384, 0]);
        // A move along x is negated as well.
        assert_eq!(key([1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0], [0.0; 3], 2.0).moved, [-131072, 0, 0]);
    }

    /// A piece turned to point straight up or down keeps the rest of its turn: about x a quarter,
    /// and about y as much as it was (at that pitch the turns about y and z are one, all given to
    /// y). The rotation that sends x to -z and y to x.
    #[test]
    fn a_turn_straight_up_keeps_its_heading() {
        let k = key([0.0; 3], [0.5, 0.5, 0.5, -0.5], [0.0; 3], 1.0);
        assert_eq!(k.turned, [16384, 16384, 0]);
        // And down: a quarter the other way about x, and a quarter about y.
        let k = key([0.0; 3], [0.5, -0.5, 0.5, 0.5], [0.0; 3], 1.0);
        assert_eq!(k.turned, [-16384, 16384, 0]);
        // Composed back as the engine composes a script's turns (Ry Rx Rz), x goes where the
        // quaternion sends it.
        let (a, b, c) = euler_yxz([0.5, 0.5, 0.5, -0.5]);
        let x = [a.cos() * c.cos() + a.sin() * b.sin() * c.sin(), b.cos() * c.sin(), -a.sin() * c.cos() + a.cos() * b.sin() * c.sin()];
        assert!(x[0].abs() < 1e-9 && x[1].abs() < 1e-9 && (x[2] + 1.0).abs() < 1e-9, "{a} {b} {c}: {x:?}");
    }

    /// A walk ending out of step with its start (its leg a quarter turn further at the end) is
    /// eased back over its last quarter: its last frame its first, the frames before part way.
    #[test]
    fn a_walk_ends_where_it_starts() {
        let key = |x: i32| Key { moved: [0; 3], turned: [x, 0, 0] };
        let mut frames: Vec<Vec<Key>> = vec![vec![key(0)], vec![key(1000)], vec![key(2000)], vec![key(3000)], vec![key(16384)]];
        let times = [0.0, 0.25, 0.5, 0.75, 1.0];
        close_loop(&mut frames, &times, 1.0);
        assert_eq!(frames[4][0], key(0), "the last frame the first");
        assert_eq!((frames[0][0], frames[1][0], frames[2][0], frames[3][0]), (key(0), key(1000), key(2000), key(3000)), "only the last quarter eased");
        // Eased over a longer stretch: the frames in it go part way.
        let mut frames: Vec<Vec<Key>> = (0..9).map(|f| vec![key(if f == 8 { 8000 } else { f * 100 })]).collect();
        let times: Vec<f32> = (0..9).map(|f| f as f32 * 0.125).collect();
        close_loop(&mut frames, &times, 1.0);
        assert_eq!(frames[8][0], key(0));
        assert_eq!(frames[7][0], key(700 - 4000), "half the difference, half way through the quarter");
        // Turned the short way round, and a cycle that ends before its length is already closed.
        let mut frames = vec![vec![key(32000)], vec![key(32500)], vec![key(-32000)]];
        close_loop(&mut frames, &[0.0, 0.5, 1.0], 1.0);
        assert_eq!(frames[2][0], key(32000));
        let mut frames = vec![vec![key(0)], vec![key(5000)]];
        close_loop(&mut frames, &[0.0, 0.5], 1.0);
        assert_eq!(frames[1][0], key(5000));
    }

    /// A building's loop played at half its animation's rate takes twice as long; its root goes
    /// where the animation takes it (a piston rising), as a death's does, not a walk's.
    #[test]
    fn a_buildings_loop_plays_at_its_rate() {
        let m = mesh();
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let a = animation(vec![
            vec![([0.0, 2.0, 0.0], [1.0, 0.0, 0.0, 0.0]), ([0.0, 0.0, 1.0], [s, s, 0.0, 0.0])],
            vec![([0.0, 2.0, 3.0], [1.0, 0.0, 0.0, 0.0]), ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0, 0.0])],
        ]);
        let clips = anims(&m, &[0, 1], 32.0, None, &[], &[Work { name: "active", animation: &a, rate: 0.5, cycle: true }, Work { name: "upgrade", animation: &a, rate: 1.0, cycle: false }]);
        let pump = clips.clip("active").unwrap();
        assert_eq!((pump.seconds, pump.times.as_slice()), (2.0, &[0.0, 1.0][..]));
        assert_eq!(pump.frame(1)[0].moved[2], (3.0 * 32.0 * 65536.0) as i32, "its root goes ahead");
        assert_eq!(pump.frame(1)[1].turned, [16384, 0, 0]);
        let upgrade = clips.clip("upgrade").unwrap();
        assert_eq!((upgrade.seconds, upgrade.times.as_slice()), (1.0, &[0.0, 0.5][..]));
    }

    /// A piece folding about x past a quarter turn (85°, then 95°: read back as 85° with half
    /// a turn about y and z) turns on about x alone; one that starts past it keeps there.
    #[test]
    fn a_turn_past_upright_runs_on_about_x() {
        let degrees = |d: f64| (d * 65536.0 / 360.0).round() as i32;
        let about_x = |d: f64| {
            let h = d.to_radians() / 2.0;
            key([0.0; 3], [h.cos(), h.sin(), 0.0, 0.0], [0.0; 3], 1.0)
        };
        assert_eq!(about_x(95.0).turned, [degrees(85.0), -32768, -32768], "as read, with x within a quarter turn");
        let mut frames: Vec<Vec<Key>> = [0.0, 85.0, 95.0, 120.0].iter().map(|&d| vec![about_x(d)]).collect();
        continuous(&mut frames);
        let turns: Vec<[i32; 3]> = frames.iter().map(|f| f[0].turned).collect();
        assert_eq!(turns, [[0, 0, 0], [degrees(85.0), 0, 0], [degrees(95.0), 0, 0], [degrees(120.0), 0, 0]]);
        // The same turns either way round.
        let t = [degrees(30.0), degrees(-40.0), degrees(70.0)];
        let (a, b) = (t.map(|v| v as f64 * std::f64::consts::TAU / 65536.0), other_turns(t).map(|v| v as f64 * std::f64::consts::TAU / 65536.0));
        let x_axis = |r: [f64; 3]| {
            let (y, x, z) = (r[1], r[0], -r[2]);
            [y.cos() * z.cos() + y.sin() * x.sin() * z.sin(), x.cos() * z.sin(), -y.sin() * z.cos() + y.cos() * x.sin() * z.sin()]
        };
        let (p, q) = (x_axis(a), x_axis(b));
        assert!((0..3).all(|c| (p[c] - q[c]).abs() < 1e-3), "{p:?} {q:?}");
        // Folded from the first frame on: the nearer none at all.
        let mut frames: Vec<Vec<Key>> = [95.0, 60.0].iter().map(|&d| vec![about_x(d)]).collect();
        continuous(&mut frames);
        assert_eq!(frames[0][0].turned, [degrees(95.0), 0, 0]);
        assert_eq!(frames[1][0].turned, [degrees(60.0), 0, 0]);
    }

    #[test]
    fn an_animation_that_moves_nothing_is_no_clip() {
        let m = mesh();
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let still = animation(vec![vec![([0.0, 2.0, 0.0], [1.0, 0.0, 0.0, 0.0]), ([0.0, 0.0, 1.0], [s, s, 0.0, 0.0])]; 3]);
        assert!(anims(&m, &[0, 1], 32.0, Some(&still), std::slice::from_ref(&still), &[Work { name: "active", animation: &still, rate: 1.0, cycle: true }]).clips.is_empty());
    }
}
