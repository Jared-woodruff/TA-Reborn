//! Faces lying in one plane, one over the other. TA's camera never moved: where a model has two
//! faces facing the same way in one plane (TA: Escalation's Forge has its dome twice over, plain
//! and painted with its glow; its Gargant has panels laid on its hull), TA drew one still picture
//! of them. A camera that moves sees them fight: the depth buffer, at its precision, takes one
//! face here and the other there, in a pattern that crawls and flickers as the view moves.
//!
//! So where two faces facing the same way lie in one plane (within `PLANE`) and overlap, the one
//! earlier in TA's order, of an earlier piece or earlier among its piece's faces, is set a hair
//! (`GAP`) behind the other, which shows over it steadily, as a painter laying the pieces down in
//! their order would have it, and as the modellers meant (the Forge's script shows its plain dome
//! once it is built and lights the painted ones over it in turn: the glow shows). The faces Reborn
//! adds give way to TA's own the same way: the caps closing its holes (caps.rs), and under them
//! what makes its forms whole (`FaceSource::late` in model.rs: a half made whole, a sheet's back,
//! a late cap), so that TA's faces and the caps of before are as they were with forms made whole
//! or not. The back halves.rs gives the inside of the Gargant's energy cell, a piece of its own
//! lying on the glowing prism's faces, never shows through them. Faces in one plane facing each
//! other's way round (a sheet and its back) need nothing: the one facing the eye is drawn.
//!
//! Only the faces set back move, and only along their normals, by no more than `PLANE` and `GAP`
//! (more where several lie one over another, a stack of faces of one kind up to `DEEPEST`): what
//! shows of them is where it was. Like the caps, it reads nothing but the faces, so mods' models
//! have it too, in both art styles.

use glam::{Vec2, Vec3};

/// Faces this near one plane (model units) lie in it: nearer than modellers lay one face over
/// another to show above it (a decal lies a unit or so over the face it marks).
pub(super) const PLANE: f32 = 0.05;
/// How far behind the face over it a face set back lies (model units): far enough for the depth
/// buffer to tell them apart wherever a unit is bigger on screen than a few pixels.
pub(super) const GAP: f32 = 0.04;
/// The furthest a stack of faces of one kind in one plane is set back (model units): three gaps,
/// as deep as any of TA's own models stack them. Deeper stacks are pressed into it, a smaller
/// gap each: the frames of an animation laid one over another (TA: Escalation's fusion reactor
/// shield upgrade has 24), copies of a piece lying as one (its Exp. Unit Foundry's clamps, nine
/// to a side). Set back further, a box's faces would part along its edges where the camera sees
/// them.
const DEEPEST: f32 = 3.0 * GAP;
/// Normals this near (the cosine of the angle between) face the same way.
const SAME_WAY: f32 = 0.9995;
/// A model of more faces of its own than this (a mod's dense mesh) keeps them where they are
/// (whatever TA Reborn adds to it: the same with its forms made whole or not).
const MOST_FACES: usize = 20_000;
/// Faces in one plane overlap where they cover each other further than this (model units) across
/// every edge: faces meeting along an edge, or at a corner, don't.
const OVERLAP: f32 = 0.05;

/// Whose a face is, which says which of two gives way to the other: what makes TA's forms whole
/// to the caps closing its holes, those to TA's own faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Whose {
    /// A half made whole, a sheet's back, a late cap (see `FaceSource::late` in model.rs).
    Forms,
    /// A cap closing a hole, as there are with forms made whole or not (see caps.rs).
    Caps,
    /// One of the model's own.
    Own,
}

/// A face of the model at rest: its corners (model space) as drawn, its normal facing out.
pub(super) struct Placed {
    pub corners: Vec<Vec3>,
    pub normal: Vec3,
    pub whose: Whose,
}

/// A face's plane and extent, for the search.
struct Flat {
    normal: Vec3,
    centre: Vec3,
    lo: Vec3,
    hi: Vec3,
}

/// How far to set each face back along its normal (model units; 0 for most): `faces` in TA's
/// order (pieces in the model's order, each one's faces in its order), each shown over those
/// before it in that order that it lies on, Reborn's own faces under TA's (see `Whose`).
pub(super) fn set_back(faces: &[Placed]) -> Vec<f32> {
    if faces.iter().filter(|f| f.whose == Whose::Own).count() > MOST_FACES {
        return vec![0.0; faces.len()];
    }
    let flats: Vec<Option<Flat>> = faces.iter().map(flat).collect();
    // Which face shows over which: TA's own faces over Reborn's, then later over earlier.
    let rank = |i: usize| (faces[i].whose, i);
    // The pairs that may touch, by their extents along the model's longest axis (sweep and
    // prune), then tied for real.
    let (lo, hi) = flats.iter().flatten().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), f| (lo.min(f.lo), hi.max(f.hi)));
    let axis = (hi - lo).max_position();
    let mut sweep: Vec<usize> = (0..faces.len()).filter(|&i| flats[i].is_some()).collect();
    sweep.sort_by(|&a, &b| flats[a].as_ref().unwrap().lo[axis].total_cmp(&flats[b].as_ref().unwrap().lo[axis]).then(a.cmp(&b)));
    let mut over: Vec<Vec<usize>> = vec![Vec::new(); faces.len()];
    for (k, &a) in sweep.iter().enumerate() {
        let fa = flats[a].as_ref().unwrap();
        for &b in &sweep[k + 1..] {
            let fb = flats[b].as_ref().unwrap();
            if fb.lo[axis] > fa.hi[axis] {
                break;
            }
            if fb.lo.cmpgt(fa.hi).any() || fb.hi.cmplt(fa.lo).any() {
                continue;
            }
            if tied(&faces[a], fa, &faces[b], fb) {
                let (under, top) = if rank(a) < rank(b) { (a, b) } else { (b, a) };
                over[under].push(top);
            }
        }
    }
    // Stacks of faces of one kind (see `Whose`: TA's own, caps, Reborn's others) lying one over
    // another deeper than `DEEPEST` pressed into it: the steps between faces of the stack smaller,
    // a step to a face of another kind `GAP` as ever (so TA's own faces lie as they would with
    // none of Reborn's, and its caps as they would with its forms left as TA built them). How
    // many of its kind each face lies under at the most, from the face shown over all others down.
    let mut order: Vec<usize> = (0..faces.len()).filter(|&i| !over[i].is_empty()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(rank(i)));
    let akin = |i: usize, top: usize| faces[i].whose == faces[top].whose;
    let mut under = vec![0usize; faces.len()];
    for &i in &order {
        for &top in over[i].iter().filter(|&&top| akin(i, top)) {
            under[i] = under[i].max(under[top] + 1);
        }
    }
    let of = stacks(&over, akin);
    let mut deepest = vec![0usize; faces.len()];
    for (i, &n) in under.iter().enumerate() {
        deepest[of[i]] = deepest[of[i]].max(n);
    }
    let step = |i: usize, top: usize| if akin(i, top) { GAP.min(DEEPEST / deepest[of[i]] as f32) } else { GAP };
    // Each face set behind those over it as they now lie, by the step.
    let mut back = vec![0.0f32; faces.len()];
    for &i in &order {
        for &top in &over[i] {
            let ft = flats[top].as_ref().unwrap();
            // (How far this face lies in front of the one over it, along that one's normal.)
            let lead = faces[i].corners.iter().map(|&p| (p - ft.centre).dot(ft.normal)).sum::<f32>() / faces[i].corners.len() as f32;
            back[i] = back[i].max(lead + back[top] + step(i, top));
        }
    }
    back
}

/// Which stack each face is in (by the first of its faces): those tied one to another, a face
/// and one over it that `akin` takes.
fn stacks(over: &[Vec<usize>], akin: impl Fn(usize, usize) -> bool) -> Vec<usize> {
    fn root(of: &mut [usize], mut i: usize) -> usize {
        while of[i] != i {
            of[i] = of[of[i]];
            i = of[i];
        }
        i
    }
    let mut of: Vec<usize> = (0..over.len()).collect();
    for (i, tops) in over.iter().enumerate() {
        for &top in tops.iter().filter(|&&top| akin(i, top)) {
            let (a, b) = (root(&mut of, i), root(&mut of, top));
            of[a.max(b)] = a.min(b);
        }
    }
    (0..over.len()).map(|i| root(&mut of, i)).collect()
}

/// A face's plane and extent (grown by `PLANE`), if it has an area.
fn flat(face: &Placed) -> Option<Flat> {
    let normal = face.normal.try_normalize()?;
    if face.corners.len() < 3 {
        return None;
    }
    let area = (1..face.corners.len() - 1).map(|k| (face.corners[k] - face.corners[0]).cross(face.corners[k + 1] - face.corners[0])).sum::<Vec3>().length() * 0.5;
    if area < 1e-4 {
        return None;
    }
    let centre = face.corners.iter().sum::<Vec3>() / face.corners.len() as f32;
    let (lo, hi) = face.corners.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &p| (lo.min(p), hi.max(p)));
    Some(Flat { normal, centre, lo: lo - Vec3::splat(PLANE), hi: hi + Vec3::splat(PLANE) })
}

/// Whether two faces face the same way, lie in one plane and overlap.
fn tied(a: &Placed, fa: &Flat, b: &Placed, fb: &Flat) -> bool {
    if fa.normal.dot(fb.normal) < SAME_WAY {
        return false;
    }
    let near = |corners: &[Vec3], f: &Flat| corners.iter().all(|&p| (p - f.centre).dot(f.normal).abs() <= PLANE);
    if !near(&b.corners, fa) || !near(&a.corners, fb) {
        return false;
    }
    // Laid flat in a's plane: no edge of either (each one's outline taken as convex) sets them
    // apart by less than an overlap.
    let u = fa.normal.any_orthonormal_vector();
    let v = fa.normal.cross(u);
    let flatten = |corners: &[Vec3]| corners.iter().map(|&p| Vec2::new(p.dot(u), p.dot(v))).collect::<Vec<_>>();
    let (pa, pb) = (flatten(&a.corners), flatten(&b.corners));
    let apart = |poly: &[Vec2]| {
        (0..poly.len()).any(|k| {
            let edge = poly[(k + 1) % poly.len()] - poly[k];
            let Some(axis) = edge.perp().try_normalize() else { return false };
            let span = |q: &[Vec2]| q.iter().map(|p| p.dot(axis)).fold((f32::MAX, f32::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)));
            let ((alo, ahi), (blo, bhi)) = (span(&pa), span(&pb));
            ahi.min(bhi) - alo.max(blo) <= OVERLAP
        })
    };
    !apart(&pa) && !apart(&pb)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square `half` across each way from `at`, lying flat, facing up (or down), TA's own or
    /// what makes a form whole.
    fn square(at: Vec3, half: f32, up: bool, late: bool) -> Placed {
        let mut corners = vec![at + Vec3::new(-half, 0.0, -half), at + Vec3::new(-half, 0.0, half), at + Vec3::new(half, 0.0, half), at + Vec3::new(half, 0.0, -half)];
        if !up {
            corners.reverse();
        }
        Placed { corners, normal: if up { Vec3::Y } else { Vec3::NEG_Y }, whose: if late { Whose::Forms } else { Whose::Own } }
    }

    #[test]
    fn of_two_faces_in_one_plane_the_earlier_goes_behind_the_later() {
        // The Forge's two domes: the same faces, a hair apart, in two pieces.
        let back = set_back(&[square(Vec3::ZERO, 10.0, true, false), square(Vec3::new(0.0, 0.00002, 0.0), 10.0, true, false)]);
        assert!((back[0] - (GAP - 0.00002)).abs() < 1e-6, "{back:?}");
        assert_eq!(back[1], 0.0);
        // A small panel on a big face: the panel, later, shows; the big face goes behind.
        let back = set_back(&[square(Vec3::ZERO, 10.0, true, false), square(Vec3::new(4.0, 0.0, 4.0), 2.0, true, false)]);
        assert!((back[0] - GAP).abs() < 1e-6 && back[1] == 0.0, "{back:?}");
        // The panel first: it goes behind (a painter would have painted the big face over it).
        let back = set_back(&[square(Vec3::new(4.0, 0.0, 4.0), 2.0, true, false), square(Vec3::ZERO, 10.0, true, false)]);
        assert!((back[0] - GAP).abs() < 1e-6 && back[1] == 0.0, "{back:?}");
    }

    #[test]
    fn faces_apart_meeting_at_an_edge_or_back_to_back_stay_where_they_are() {
        // A decal laid a fifth of a unit over the face it marks: its modeller's layering.
        assert_eq!(set_back(&[square(Vec3::ZERO, 10.0, true, false), square(Vec3::new(0.0, 0.2, 0.0), 2.0, true, false)]), [0.0, 0.0]);
        // Two faces side by side in one plane, meeting along an edge.
        assert_eq!(set_back(&[square(Vec3::ZERO, 1.0, true, false), square(Vec3::new(2.0, 0.0, 0.0), 1.0, true, false)]), [0.0, 0.0]);
        // A sheet and its back: the one facing the eye is drawn.
        assert_eq!(set_back(&[square(Vec3::ZERO, 1.0, true, false), square(Vec3::ZERO, 1.0, false, false)]), [0.0, 0.0]);
        // Faces at an angle crossing each other: not in one plane.
        let mut tilted = square(Vec3::ZERO, 1.0, true, false);
        tilted.corners = vec![Vec3::new(-1.0, -0.2, -1.0), Vec3::new(-1.0, -0.2, 1.0), Vec3::new(1.0, 0.2, 1.0), Vec3::new(1.0, 0.2, -1.0)];
        tilted.normal = (tilted.corners[1] - tilted.corners[0]).cross(tilted.corners[2] - tilted.corners[1]).normalize() * -1.0;
        assert_eq!(set_back(&[square(Vec3::ZERO, 1.0, true, false), tilted]), [0.0, 0.0]);
    }

    #[test]
    fn reborns_faces_give_way_to_tas_and_stacked_faces_each_go_behind_those_over_them() {
        // A sheet's back given by halves.rs (late, after TA's faces in the order) lying on a face of
        // an earlier piece facing its way: the back goes behind.
        let back = set_back(&[square(Vec3::ZERO, 1.0, true, false), square(Vec3::ZERO, 1.0, true, true)]);
        assert!(back[0] == 0.0 && (back[1] - GAP).abs() < 1e-6, "{back:?}");
        // Three in one plane: the last shows, the second behind it, the first behind both.
        let back = set_back(&[square(Vec3::ZERO, 1.0, true, false), square(Vec3::ZERO, 1.0, true, false), square(Vec3::ZERO, 1.0, true, false)]);
        assert!((back[0] - 2.0 * GAP).abs() < 1e-6 && (back[1] - GAP).abs() < 1e-6 && back[2] == 0.0, "{back:?}");
        // A stack of ten, an animation's frames: in order, pressed into three gaps' depth.
        let back = set_back(&(0..10).map(|_| square(Vec3::ZERO, 1.0, true, false)).collect::<Vec<_>>());
        assert!((back[0] - DEEPEST).abs() < 1e-5 && back[9] == 0.0 && back.windows(2).all(|w| w[0] > w[1]), "{back:?}");
        // Beside it, a stack of two keeps its gap, and so does a back given under the ten.
        let mut faces: Vec<Placed> = (0..10).map(|_| square(Vec3::ZERO, 1.0, true, false)).collect();
        faces.extend([square(Vec3::new(5.0, 0.0, 0.0), 1.0, true, false), square(Vec3::new(5.0, 0.0, 0.0), 1.0, true, false), square(Vec3::ZERO, 1.0, true, true)]);
        let back = set_back(&faces);
        assert!((back[0] - DEEPEST).abs() < 1e-5 && (back[10] - GAP).abs() < 1e-6 && back[11] == 0.0 && (back[12] - DEEPEST - GAP).abs() < 1e-5, "{back:?}");
        // Ten backs given under one of TA's faces: a gap behind it, pressed among themselves.
        let mut faces: Vec<Placed> = (0..10).map(|_| square(Vec3::ZERO, 1.0, true, true)).collect();
        faces.push(square(Vec3::ZERO, 1.0, true, false));
        let back = set_back(&faces);
        assert!(back[10] == 0.0 && (back[9] - GAP).abs() < 1e-6 && (back[0] - GAP - DEEPEST).abs() < 1e-5, "{back:?}");
        // One already lying the gap behind the face over it stays.
        assert_eq!(set_back(&[square(Vec3::new(0.0, -0.045, 0.0), 1.0, true, false), square(Vec3::ZERO, 1.0, true, false)]), [0.0, 0.0]);
        // A cap closing a hole gives way to TA's faces, and a back given with forms made whole to
        // the cap, whatever their order: the caps are as they were with forms made whole or not.
        let cap = Placed { whose: Whose::Caps, ..square(Vec3::ZERO, 1.0, true, false) };
        let back = set_back(&[square(Vec3::ZERO, 1.0, true, true), cap, square(Vec3::ZERO, 1.0, true, false)]);
        assert!((back[0] - 2.0 * GAP).abs() < 1e-6 && (back[1] - GAP).abs() < 1e-6 && back[2] == 0.0, "{back:?}");
    }
}
