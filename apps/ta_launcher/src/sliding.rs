//! A list the player puts in order by hand (the load order): the row in hand follows the
//! pointer, the others slide apart to open the place it would land at, and every row glides to
//! its place whenever that changes, whatever changed it: a drop, a button, a key, UNDO, a mod
//! set. Where the rows belong is the list's to say; here is only how far from there each is
//! drawn, which goes to nothing, so that whatever happens goes on from where everything is.

use std::collections::BTreeMap;

use egui::Rangef;

/// A row in hand.
#[derive(Clone, Debug, PartialEq)]
pub struct Hand {
    /// Whose it is (the order may change under the drag: an install finishing turns a mod on).
    pub id: String,
    /// How far down the row it was taken.
    grip: f32,
    /// Where its top is drawn, under the top of the first row's place.
    top: f32,
    /// The place it would land at, were it let go now.
    pub slot: usize,
}

/// How far from their places the rows of a list are drawn, and the one in hand.
#[derive(Default)]
pub struct Sliding {
    /// The rows as they stood when last drawn, how far apart, and the frame that was.
    order: Vec<String>,
    pitch: f32,
    frame: u64,
    pub hand: Option<Hand>,
    /// How far under its place each row is that is not in it.
    off: BTreeMap<String, f32>,
    /// How far under its place the whole list is, its view having gone along with a row.
    all: f32,
    /// The row last in hand, or moved: over the others until it lies in its place, and how high
    /// it is lifted (1: in hand).
    lifted: Option<(String, f32)>,
    moving: bool,
}

/// Near enough to a place to be in it (points), and to lie on the list.
const THERE: f32 = 0.4;
const LYING: f32 = 0.02;

/// `share` of the way from `from` to `to`, and there once within `near` of it.
fn ease(from: f32, to: f32, share: f32, near: f32) -> f32 {
    let next = from + (to - from) * share;
    if (to - next).abs() < near { to } else { next }
}

/// How much of the way still before a row it goes in this frame: most of it within the time
/// everything glides in ([`ta_ui::motion::Pace`]), all at once for those who asked for less motion.
pub fn share(ctx: &egui::Context) -> f32 {
    let glide = ta_ui::motion::Pace::of(ctx).glide;
    if glide <= 0.0 { 1.0 } else { 1.0 - (-3.0 * ctx.input(|i| i.stable_dt).min(0.1) / glide).exp() }
}

impl Sliding {
    /// The list as it stands this frame (`frame`: its number), its rows `pitch` apart. A row whose
    /// place is another than last frame starts from where it was drawn; then everything goes `share`
    /// of the way it still has. A list not drawn a moment ago (its page just opened) is where it
    /// belongs at once.
    pub fn begin(&mut self, rows: &[String], frame: u64, pitch: f32, share: f32) {
        if self.frame + 2 < frame || self.order.is_empty() {
            *self = Sliding { order: rows.to_vec(), pitch, frame, ..Default::default() };
            return;
        }
        self.frame = frame;
        self.pitch = pitch;
        if self.order != rows {
            let was: BTreeMap<&str, usize> = self.order.iter().enumerate().map(|(at, id)| (id.as_str(), at)).collect();
            for (at, id) in rows.iter().enumerate() {
                if let Some(&then) = was.get(id.as_str()).filter(|then| **then != at) {
                    *self.off.entry(id.clone()).or_default() += (then as f32 - at as f32) * pitch;
                }
            }
            self.order = rows.to_vec();
            self.off.retain(|id, _| rows.contains(id));
            // (The mod in hand left the order: so does the drag.)
            if self.hand.as_ref().is_some_and(|hand| !rows.contains(&hand.id)) { self.hand = None; }
        }
        self.moving = false;
        let from = self.taken_from();
        if from.is_some() || !self.off.is_empty() {
            for (at, id) in rows.iter().enumerate().filter(|(at, _)| Some(*at) != from) {
                let aim = (self.number(at) as f32 - at as f32) * pitch;
                let off = self.off.get(id).copied().unwrap_or(0.0);
                if off == aim {
                    if aim == 0.0 { self.off.remove(id); }
                    continue;
                }
                let next = ease(off, aim, share, THERE);
                self.moving |= next != aim;
                if next == 0.0 { self.off.remove(id); } else { self.off.insert(id.clone(), next); }
            }
        }
        if self.all != 0.0 {
            self.all = ease(self.all, 0.0, share, THERE);
            self.moving |= self.all != 0.0;
        }
        if let Some((id, height)) = &mut self.lifted {
            let aim = if from.is_some() { 1.0 } else { 0.0 };
            *height = ease(*height, aim, share, LYING);
            self.moving |= *height != aim;
            if *height == 0.0 && !self.off.contains_key(id) { self.lifted = None; }
        }
    }

    /// Something is still on its way: the list wants another frame.
    pub fn moving(&self) -> bool { self.moving }

    /// Where the row in hand belongs in the order.
    fn taken_from(&self) -> Option<usize> {
        self.hand.as_ref().and_then(|hand| self.order.iter().position(|id| *id == hand.id))
    }

    /// The place the row `at` would have were the row in hand let go now (its own, with none).
    pub fn number(&self, at: usize) -> usize {
        let (Some(from), Some(hand)) = (self.taken_from(), &self.hand) else { return at };
        if at == from { hand.slot }
        else if from < at && at <= hand.slot { at - 1 }
        else if hand.slot <= at && at < from { at + 1 }
        else { at }
    }

    /// How far under its place the row `id`, at `at`, is drawn.
    pub fn off(&self, id: &str, at: usize) -> f32 {
        match &self.hand {
            Some(hand) if hand.id == id => hand.top - at as f32 * self.pitch,
            _ => self.off.get(id).copied().unwrap_or(0.0) + self.all,
        }
    }

    /// How far under its place what stands over and under the rows is drawn.
    pub fn all(&self) -> f32 { self.all }

    /// The row over the others, and how high (1: in hand).
    pub fn lifted(&self) -> Option<(&str, f32)> {
        self.lifted.as_ref().map(|(id, height)| (id.as_str(), *height))
    }

    pub fn holds(&self, id: &str) -> bool { self.hand.as_ref().is_some_and(|hand| hand.id == id) }

    /// Takes the row `id`, at `at`, in hand: `grip` down from its top.
    pub fn take(&mut self, id: &str, at: usize, grip: f32) {
        let top = at as f32 * self.pitch + self.off(id, at);
        self.raise(id, 0.0);
        self.hand = Some(Hand { id: id.to_string(), grip: grip.clamp(0.0, self.pitch), top, slot: at });
    }

    /// The row in hand goes with the pointer, at the height `pointer`; `first` is the top of the first
    /// row's place and `view` what is in sight of the list, both as the pointer is measured. It stays
    /// wholly in sight, and so near the place it would land at.
    pub fn hold(&mut self, pointer: f32, first: f32, view: Rangef) {
        let (last, pitch) = (self.order.len().saturating_sub(1), self.pitch);
        let Some(hand) = &mut self.hand else { return };
        let within = |low: f32, high: f32, y: f32| y.max(low).min(high.max(low));
        let top = within(view.min - first, view.max - first - pitch, pointer - hand.grip - first);
        hand.top = within(-0.25 * pitch, (last as f32 + 0.25) * pitch, top);
        hand.slot = (((hand.top + 0.5 * pitch) / pitch).floor().max(0.0) as usize).min(last);
    }

    /// Lets go of the row in hand where it is: from which place to which, where that is another. It
    /// glides from where it is drawn.
    pub fn let_go(&mut self) -> Option<(usize, usize)> {
        let from = self.taken_from();
        let hand = self.hand.take()?;
        let from = from?;
        self.off.insert(hand.id, hand.top - from as f32 * self.pitch - self.all);
        self.moving = true;
        (hand.slot != from).then_some((from, hand.slot))
    }

    /// Puts the row in hand back where it was taken from (it glides there).
    pub fn put_back(&mut self) { self.let_go(); }

    /// The row `id` over the others while it goes to its place, `height` high at least.
    pub fn raise(&mut self, id: &str, height: f32) {
        let now = self.lifted.take().filter(|(lifted, _)| lifted == id).map_or(0.0, |(_, height)| height);
        self.lifted = Some((id.to_string(), now.max(height)));
        self.moving = true;
    }

    /// The row `id` comes to its place from `off` under it, over the others, `height` high at least.
    pub fn come(&mut self, id: &str, off: f32, height: f32) {
        self.off.insert(id.to_string(), off);
        self.raise(id, height);
    }

    /// The list's view went `by` down along with a row: everything is drawn where it was, and glides
    /// from there.
    pub fn follow(&mut self, by: f32) {
        self.all += by;
        self.moving = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PITCH: f32 = 10.0;

    fn ids(list: &[&str]) -> Vec<String> { list.iter().map(|id| id.to_string()).collect() }

    /// Where every row is drawn, by the order `rows`.
    fn drawn(sliding: &Sliding, rows: &[String]) -> BTreeMap<String, f32> {
        rows.iter().enumerate().map(|(at, id)| (id.clone(), at as f32 * PITCH + sliding.off(id, at))).collect()
    }

    /// Whatever changes the order, nothing jumps: each row starts from where it was drawn and ends
    /// in its place, and the list then wants no more frames.
    #[test]
    fn rows_glide_from_where_they_are_to_their_places() {
        let (before, after) = (ids(&["a", "b", "c", "d"]), ids(&["c", "a", "new", "d"]));
        let mut sliding = Sliding::default();
        sliding.begin(&before, 1, PITCH, 0.2);
        assert!(!sliding.moving() && drawn(&sliding, &before)["d"] == 30.0, "in their places as the page opens");
        // (No way at all this frame: where they start from.)
        sliding.begin(&after, 2, PITCH, 0.0);
        let at = drawn(&sliding, &after);
        assert_eq!((at["a"], at["c"], at["d"], at["new"]), (0.0, 20.0, 30.0, 20.0));
        let mut frame = 2;
        while sliding.moving() {
            frame += 1;
            sliding.begin(&after, frame, PITCH, 0.2);
            assert!(frame < 60, "they get there");
        }
        assert_eq!(drawn(&sliding, &after), [("a", 10.0), ("c", 0.0), ("d", 30.0), ("new", 20.0)].map(|(id, y)| (id.to_string(), y)).into());
        // (Less motion asked for: at once.)
        sliding.begin(&before, frame + 1, PITCH, 1.0);
        assert!(!sliding.moving() && drawn(&sliding, &before)["a"] == 0.0);
        // (Changed while the page was away: where they belong as it comes back.)
        sliding.begin(&after, frame + 9, PITCH, 0.2);
        assert!(!sliding.moving() && drawn(&sliding, &after)["a"] == 10.0);
    }

    /// The row in hand follows the pointer, the others open its place and say the places they would
    /// have; let go, everything goes on from where it is drawn, moved or put back.
    #[test]
    fn a_row_in_hand_opens_its_place_and_lands_there() {
        let rows = ids(&["a", "b", "c", "d"]);
        let view = Rangef::new(100.0, 140.0);
        for back in [false, true] {
            let mut sliding = Sliding::default();
            sliding.begin(&rows, 1, PITCH, 0.2);
            sliding.take("a", 0, 4.0);
            sliding.hold(104.0, 100.0, view);
            assert_eq!((sliding.off("a", 0), sliding.hand.as_ref().unwrap().slot), (0.0, 0), "where it was, until the pointer moves");
            sliding.hold(125.0, 100.0, view);
            assert_eq!((sliding.off("a", 0), sliding.hand.as_ref().unwrap().slot), (21.0, 2));
            assert_eq!([0, 1, 2, 3].map(|at| sliding.number(at)), [2, 0, 1, 3], "the places they would have");
            sliding.begin(&rows, 2, PITCH, 1.0);
            assert_eq!(drawn(&sliding, &rows), [("a", 21.0), ("b", 0.0), ("c", 10.0), ("d", 30.0)].map(|(id, y)| (id.to_string(), y)).into(), "slid apart");
            let before = drawn(&sliding, &rows);
            let mut now = rows.clone();
            if back { sliding.put_back(); } else {
                assert_eq!(sliding.let_go(), Some((0, 2)));
                crate::modlist::move_to(&mut now, 0, 2);
            }
            assert!(sliding.moving());
            sliding.begin(&now, 3, PITCH, 0.0);
            assert_eq!(drawn(&sliding, &now), before, "nothing jumps");
            assert_eq!(sliding.lifted().map(|(id, _)| id), Some("a"), "over the others until it lies there");
            for frame in 4..60 { sliding.begin(&now, frame, PITCH, 0.3); }
            assert!(!sliding.moving() && sliding.lifted().is_none());
            assert_eq!(drawn(&sliding, &now)["a"], if back { 0.0 } else { 20.0 });
        }
    }

    /// However far the pointer goes, the row in hand and the place it would land at stay in sight,
    /// and within the list.
    #[test]
    fn the_place_to_land_stays_in_sight() {
        let rows: Vec<String> = (0..20).map(|n| n.to_string()).collect();
        let mut sliding = Sliding::default();
        sliding.begin(&rows, 1, PITCH, 0.2);
        sliding.take("7", 7, 5.0);
        // (The view: from the row 5 to the row 9, the first row's place 50 over it.)
        let view = Rangef::new(100.0, 150.0);
        for (pointer, slot) in [(-900.0, 5), (128.0, 7), (900.0, 9)] {
            sliding.hold(pointer, 50.0, view);
            assert_eq!(sliding.hand.as_ref().unwrap().slot, slot, "the pointer at {pointer}");
        }
        for (pointer, first, slot) in [(-900.0, 100.0, 0), (900.0, -50.0, 19)] {
            sliding.hold(pointer, first, view);
            assert_eq!(sliding.hand.as_ref().unwrap().slot, slot, "at the list's own ends");
        }
        // Its mod gone from the order: the drag with it.
        let without: Vec<String> = rows.iter().filter(|id| *id != "7").cloned().collect();
        sliding.begin(&without, 2, PITCH, 0.2);
        assert!(sliding.hand.is_none() && sliding.let_go().is_none());
    }

    /// The view going along with a moved row keeps that row where it is on the screen, the others
    /// passing it.
    #[test]
    fn a_view_that_goes_along_keeps_the_row_in_place() {
        let before = ids(&["a", "b", "c", "d"]);
        let mut sliding = Sliding::default();
        sliding.begin(&before, 1, PITCH, 0.2);
        let after = ids(&["b", "a", "c", "d"]);
        sliding.follow(PITCH);
        for frame in 2..12 {
            sliding.begin(&after, frame, PITCH, 0.3);
            // (On the screen: the view starts a row further down the list.)
            assert!((drawn(&sliding, &after)["a"] - PITCH).abs() < THERE, "frame {frame}: {}", drawn(&sliding, &after)["a"]);
        }
    }

    /// A row that comes from elsewhere is drawn there first, over the others, and glides to its place.
    #[test]
    fn a_row_comes_to_its_place_from_where_it_was() {
        let mut rows = Sliding::default();
        let ids: Vec<String> = ["a", "b"].iter().map(|id| id.to_string()).collect();
        rows.begin(&ids, 1, 50.0, 0.2);
        rows.come("b", 200.0, 0.7);
        assert_eq!(rows.off("b", 1), 200.0);
        assert!(rows.moving() && rows.lifted().is_some_and(|(id, height)| id == "b" && height > 0.0));
        for pass in 2..80 { rows.begin(&ids, pass, 50.0, 0.2); }
        assert!(rows.off("b", 1).abs() < 0.5 && !rows.moving(), "there: {}", rows.off("b", 1));
    }
}
