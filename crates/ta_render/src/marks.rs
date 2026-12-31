//! The marks a battle leaves on the ground (scorches, tread marks, footprints), kept on the graphics card while they
//! fade.
//!
//! A big battle has twelve thousand of them, each lying on a handful of the ground's cells, and nothing about one changes
//! but how far it has faded. Made, copied and laid on the ground anew for every frame, they took longer than all the
//! battle's units did. So the game says only what is new ([`Marks`]); the card has each one's picture from then on, in a
//! ring ([`KeptMarks`]), and the shader works out what is left of it (`faded` in sprite.wgsl). What a frame still needs is
//! which of the ground's cells in its view have a mark on them, and that only changes with the view or a new mark.

use std::collections::VecDeque;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};

use glam::Vec2;

use crate::kept::HandOver;
use crate::sprites::{FrameInfo, LaidCell, MOST_LAID, SpriteInstance, cells_under};

/// A mark lying on more of the ground's cells than this (a nuclear blast's lies on twenty thousand) is laid anew for each
/// view, on the cells in it alone.
const MANY_CELLS: usize = 1024;

/// A mark on the ground: its picture, as strong as it is when it is new (its alpha), and when it was made (game seconds).
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub picture: SpriteInstance,
    pub born: f32,
}

/// The marks of a kind, the oldest first: each lies over those before it, and they all fade alike.
#[derive(Debug)]
pub struct Marks {
    /// How long one lasts (seconds), and how it fades: by what is left of that time, to this power.
    life: f32,
    power: f32,
    /// The most there may be at once: one more, and the oldest goes.
    most: usize,
    list: VecDeque<Mark>,
    /// How many there were before those in the list.
    gone: u64,
    /// Which marks these are: others once they have been cleared away. The renderer goes by it.
    serial: u64,
}

impl Marks {
    pub fn new(life: f32, power: f32, most: usize) -> Marks {
        Marks { life, power, most: most.max(1), list: VecDeque::new(), gone: 0, serial: next_serial() }
    }

    /// Leaves a mark on the ground.
    pub fn add(&mut self, mark: Mark) {
        if self.list.len() >= self.most {
            self.list.pop_front();
            self.gone += 1;
        }
        self.list.push_back(mark);
    }

    /// Lets go of the oldest, as far as their time is over at `now`. (One that is over behind one that is not stays for a
    /// moment: nothing is left of it to see.)
    pub fn fade(&mut self, now: f32) {
        while self.list.front().is_some_and(|m| now - m.born >= self.life) {
            self.list.pop_front();
            self.gone += 1;
        }
    }

    /// Clears them all away: the battle went back, or is another.
    pub fn clear(&mut self) {
        self.list.clear();
        self.gone = 0;
        self.serial = next_serial();
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Mark> {
        self.list.iter()
    }

    /// What is left of a mark at `now`, 1 new to 0 gone: as the shader has it (`faded` in sprite.wgsl).
    pub fn left(&self, mark: &Mark, now: f32) -> f32 {
        (1.0 - (now - mark.born) / self.life).clamp(0.0, 1.0).powf(self.power)
    }

    /// How a mark fades, as the shader reads it.
    pub(crate) fn fading(&self, mark: &Mark) -> HandOver {
        HandOver::fading(mark.born, self.life, self.power)
    }

    /// The marks' numbers, counted from the first there was.
    fn numbers(&self) -> Range<u64> {
        self.gone..self.gone + self.list.len() as u64
    }

    /// Those of these numbers.
    fn numbered(&self, numbers: Range<u64>) -> impl Iterator<Item = &Mark> {
        let count = numbers.end.saturating_sub(numbers.start) as usize;
        self.list.iter().skip(numbers.start.saturating_sub(self.gone) as usize).take(count)
    }
}

fn next_serial() -> u64 {
    static SERIAL: AtomicU64 = AtomicU64::new(1);
    SERIAL.fetch_add(1, Ordering::Relaxed)
}

/// Where a mark lies: round which point, how far, and on how many of the ground's cells ([`Laid::cells`]). Of one that
/// lies on more than [`MANY_CELLS`] none are kept, but what they are found by.
#[derive(Debug)]
struct Lies {
    at: Vec2,
    reach: f32,
    cells: u32,
    large: Option<Box<(SpriteInstance, FrameInfo)>>,
}

/// The ground's cells that the marks of a kind lie on, the oldest mark's first.
#[derive(Default)]
struct Laid {
    lies: VecDeque<Lies>,
    cells: VecDeque<LaidCell>,
}

impl Laid {
    /// Takes in a mark of the picture `s`, at `place` in the ring, on ground of `ground` cells.
    fn add(&mut self, s: &SpriteInstance, place: u32, frame: Option<&FrameInfo>, ground: [u32; 2]) {
        let Some(frame) = frame else {
            // (No such picture, nothing to lay; its place in the ring is its own all the same.)
            return self.lies.push_back(Lies { at: Vec2::ZERO, reach: 0.0, cells: 0, large: None });
        };
        let [w, h, origin_x, origin_y] = frame.geom;
        let scale = s.params[1].abs();
        // (About how many cells it lies on, before they are looked for one by one.)
        let large = w * scale * h * scale / 256.0 > MANY_CELLS as f32;
        let from = self.cells.len();
        if !large {
            cells_under(s, frame, ground, (Vec2::splat(f32::MIN), Vec2::splat(f32::MAX)), |x, z| self.cells.push_back(LaidCell { sprite: place, cell: x | z << 16 }));
        }
        // (From its anchor to its furthest corner, whichever way it is turned; and a cell further: a view begins and ends
        // with a whole one.)
        let reach = Vec2::new(origin_x.abs().max((w - origin_x).abs()), origin_y.abs().max((h - origin_y).abs())).length() * scale + 16.0;
        self.lies.push_back(Lies { at: Vec2::new(s.pos[0], s.pos[2]), reach, cells: (self.cells.len() - from) as u32, large: large.then(|| Box::new((*s, *frame))) });
    }

    /// Lets go of the `n` oldest.
    fn drop_oldest(&mut self, n: usize) {
        let cells: usize = self.lies.drain(..n.min(self.lies.len())).map(|l| l.cells as usize).sum();
        self.cells.drain(..cells);
    }

    /// Puts into `out` the cells of the marks that reach into the `view`, the oldest first, [`MOST_LAID`] at most.
    /// `place(n)`: the place in the ring of the `n`th of them.
    fn in_view(&self, view: (Vec2, Vec2), ground: [u32; 2], place: impl Fn(usize) -> u32, out: &mut Vec<LaidCell>) {
        out.clear();
        let (a, b) = self.cells.as_slices();
        let copy = |from: usize, to: usize, out: &mut Vec<LaidCell>| {
            for (part, before) in [(a, 0), (b, a.len())] {
                let [from, to] = [from, to].map(|k| k.saturating_sub(before).min(part.len()));
                out.extend_from_slice(&part[from..to]);
            }
        };
        // (The cells of marks in view one after another go over in one piece: `from` to `to`.)
        let (mut from, mut to) = (0, 0);
        for (n, l) in self.lies.iter().enumerate() {
            let seen = l.at.cmpge(view.0 - l.reach).all() && l.at.cmple(view.1 + l.reach).all();
            let next = to + l.cells as usize;
            if l.large.is_some() || !seen {
                copy(from, to, out);
                from = next;
            }
            if let Some((picture, frame)) = l.large.as_deref().filter(|_| seen) {
                let sprite = place(n);
                cells_under(picture, frame, ground, view, |x, z| {
                    if out.len() < MOST_LAID {
                        out.push(LaidCell { sprite, cell: x | z << 16 });
                    }
                });
            }
            to = next;
        }
        copy(from, to, out);
        out.truncate(MOST_LAID);
    }
}

/// The marks of a kind taken over from the game: which, where each lies, and its place in the card's ring of them (what
/// its number leaves over, divided by the `room` there is).
struct Ring {
    /// Whose they are, and the numbers of those taken in.
    serial: u64,
    has: Range<u64>,
    room: u64,
    /// The ground they lie on, so many cells of it.
    ground: [u32; 2],
    laid: Laid,
}

impl Ring {
    fn new(marks: &Marks, ground: [u32; 2]) -> Ring {
        Ring { serial: marks.serial, has: 0..0, room: marks.most as u64, ground, laid: Laid::default() }
    }

    /// Lets go of what is gone from `marks`, whose pictures are of `frames`, and takes in what is new in them, on ground
    /// of `ground` cells: the numbers of the new ones, or nothing where all is as it was.
    fn follow(&mut self, marks: &Marks, frames: &[FrameInfo], ground: [u32; 2]) -> Option<Range<u64>> {
        let others = (self.serial, self.ground) != (marks.serial, ground);
        if others {
            *self = Ring::new(marks, ground);
        }
        let numbers = marks.numbers();
        let gone = numbers.start.min(self.has.end).saturating_sub(self.has.start);
        let new = numbers.start.max(self.has.end)..numbers.end;
        if !others && gone == 0 && new.is_empty() {
            return None;
        }
        self.laid.drop_oldest(gone as usize);
        for (number, mark) in new.clone().zip(marks.numbered(new.clone())) {
            self.laid.add(&mark.picture, self.place(number), frames.get(mark.picture.frame as usize), ground);
        }
        self.has = numbers;
        Some(new)
    }

    fn place(&self, number: u64) -> u32 {
        (number % self.room) as u32
    }

    /// The places in the ring of those of these numbers, in turn: one piece, or two round its end.
    fn places(&self, numbers: Range<u64>) -> [Range<u32>; 2] {
        let count = numbers.end.saturating_sub(numbers.start).min(self.room);
        let first = numbers.start % self.room;
        let before = count.min(self.room - first);
        [first as u32..(first + before) as u32, 0..(count - before) as u32]
    }

    fn in_view(&self, view: (Vec2, Vec2), out: &mut Vec<LaidCell>) {
        self.laid.in_view(view, self.ground, |n| self.place(self.has.start + n as u64), out);
    }
}

/// The marks of a kind as they lie on the graphics card.
pub(crate) struct KeptMarks {
    ring: Ring,
    pictures: wgpu::Buffer,
    fading: wgpu::Buffer,
    /// The ground's cells a frame draws them on, and the view they are in.
    cells: Vec<LaidCell>,
    cell_buffer: wgpu::Buffer,
    view: Option<(Vec2, Vec2)>,
    /// The two buffers with the atlas and the ground, as the shader has them (none where one of those is another now).
    pub(crate) group: Option<wgpu::BindGroup>,
}

impl KeptMarks {
    pub(crate) fn new(device: &wgpu::Device, marks: &Marks, ground: [u32; 2]) -> KeptMarks {
        let buffer = |label: &str, each: usize, usage: wgpu::BufferUsages| {
            device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: (marks.most * each) as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
        };
        KeptMarks {
            ring: Ring::new(marks, ground),
            // (The classic camera draws them flat, from the pictures themselves.)
            pictures: buffer("marks on the ground", size_of::<SpriteInstance>(), wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::VERTEX),
            fading: buffer("marks' fading", size_of::<HandOver>(), wgpu::BufferUsages::STORAGE),
            cells: Vec::new(),
            cell_buffer: Self::make_cells(device, 4096),
            view: None,
            group: None,
        }
    }

    fn make_cells(device: &wgpu::Device, n: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("marks' ground cells"),
            size: (n * size_of::<LaidCell>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Whether there is room here for `marks`, and no more than that.
    pub(crate) fn fits(&self, marks: &Marks) -> bool {
        self.ring.room == marks.most as u64
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.ring.has.is_empty()
    }

    pub(crate) fn buffers(&self) -> [&wgpu::Buffer; 2] {
        [&self.pictures, &self.fading]
    }

    /// Goes on with `marks` (see [`Ring::follow`]): the card is given the new ones.
    pub(crate) fn follow(&mut self, queue: &wgpu::Queue, marks: &Marks, frames: &[FrameInfo], ground: [u32; 2]) {
        let Some(new) = self.ring.follow(marks, frames, ground) else { return };
        self.view = None;
        let (pictures, fading): (Vec<SpriteInstance>, Vec<HandOver>) = marks.numbered(new.clone()).map(|m| (m.picture, marks.fading(m))).unzip();
        let mut from = 0;
        for places in self.ring.places(new) {
            let part = from..from + places.len();
            if !part.is_empty() {
                queue.write_buffer(&self.pictures, u64::from(places.start) * size_of::<SpriteInstance>() as u64, bytemuck::cast_slice(&pictures[part.clone()]));
                queue.write_buffer(&self.fading, u64::from(places.start) * size_of::<HandOver>() as u64, bytemuck::cast_slice(&fading[part.clone()]));
            }
            from = part.end;
        }
    }

    /// Finds the cells of the ground that the marks in the `view` lie on, for the perspective camera.
    pub(crate) fn lay(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, view: (Vec2, Vec2)) {
        if self.view.replace(view) == Some(view) {
            return;
        }
        self.ring.in_view(view, &mut self.cells);
        if self.cells.is_empty() {
            return;
        }
        if size_of_val(self.cells.as_slice()) as u64 > self.cell_buffer.size() {
            self.cell_buffer = Self::make_cells(device, self.cells.len().next_power_of_two());
        }
        queue.write_buffer(&self.cell_buffer, 0, bytemuck::cast_slice(&self.cells));
    }

    /// Draws them on the cells [`KeptMarks::lay`] found.
    pub(crate) fn draw_laid<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        if !self.cells.is_empty() {
            pass.set_vertex_buffer(0, self.cell_buffer.slice(..));
            pass.draw(0..6, 0..self.cells.len() as u32);
        }
    }

    /// Draws them all flat, as the classic camera has them.
    pub(crate) fn draw_flat<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        pass.set_vertex_buffer(0, self.pictures.slice(..));
        for places in self.ring.places(self.ring.has.clone()) {
            if !places.is_empty() {
                pass.draw(0..6, places);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kept::tests::Dice;
    use crate::sprites::SpriteId;

    /// A scorch mark's picture, a tread's and a foot's, as the game makes them.
    fn frames() -> Vec<FrameInfo> {
        [[128.0, 128.0, 63.5, 63.5], [32.0, 16.0, 15.5, 7.5], [20.0, 34.0, 9.5, 16.5]].map(|geom| FrameInfo { uv: [0.0, 0.0, 1.0, 1.0], geom }).to_vec()
    }

    fn mark(dice: &mut Dice, born: f32) -> Mark {
        let frame = dice.roll() % 4;
        // (Now and then a nuclear blast's; and a picture there is none of.)
        let scale = if frame == 0 && dice.roll().is_multiple_of(8) { dice.within(5.0, 14.0) } else { dice.within(0.3, 2.0) };
        let at = [dice.within(-60.0, 4900.0), dice.within(0.0, 90.0), dice.within(-60.0, 3700.0)];
        Mark { picture: SpriteInstance::new(at, SpriteId(frame)).scale(scale).rotation(dice.within(-3.2, 3.2)).alpha(dice.within(0.8, 1.2)), born }
    }

    /// Only so many are kept, the oldest go first, and each has a number that stays its own.
    #[test]
    fn the_oldest_marks_go_first() {
        let mut dice = Dice(3);
        let mut marks = Marks::new(10.0, 0.6, 4);
        assert!(marks.is_empty());
        for born in 0..6 {
            marks.add(mark(&mut dice, born as f32));
        }
        let born = |marks: &Marks| marks.iter().map(|m| m.born).collect::<Vec<_>>();
        assert_eq!((born(&marks), marks.len(), marks.numbers()), (vec![2.0, 3.0, 4.0, 5.0], 4, 2..6));
        assert_eq!(marks.numbered(3..5).map(|m| m.born).collect::<Vec<_>>(), [3.0, 4.0]);
        marks.fade(12.9);
        assert_eq!((born(&marks), marks.numbers()), (vec![3.0, 4.0, 5.0], 3..6), "ten seconds are over for the first");
        let left = |born: f32, now: f32| marks.left(&Mark { born, ..marks.list[0] }, now);
        assert_eq!((left(5.0, 5.0), left(5.0, 4.0), left(5.0, 15.0), left(5.0, 40.0)), (1.0, 1.0, 0.0, 0.0));
        assert!((left(5.0, 10.0) - 0.5f32.powf(0.6)).abs() < 1e-6);
        let serial = marks.serial;
        marks.clear();
        assert!(marks.is_empty() && marks.numbers() == (0..0) && marks.serial != serial, "others from then on");
    }

    /// What a frame draws is each mark in its view on the cells under it, one after another, as when all were laid anew
    /// for every frame: whatever came and went before, wherever they lie in the ring. And each one's place in the ring
    /// has its own picture.
    #[test]
    fn a_views_marks_lie_on_the_cells_under_them() {
        let (frames, ground, mut dice) = (frames(), [300, 220], Dice(17));
        let mut marks = Marks::new(9.0, 0.6, 150);
        let mut ring = Ring::new(&marks, ground);
        let mut card: Vec<Option<[f32; 3]>> = vec![None; 150];
        let (mut wrapped, mut large, mut cells) = (0, 0, Vec::new());
        for step in 0..400 {
            let now = step as f32 * 0.25;
            if step == 250 {
                marks.clear();
            }
            // (A frame may come after many marks, or after none.)
            for _ in 0..[0, 3, 11, 0, 260, 6, 0, 1][step % 8] * usize::from(step % 40 < 30) {
                marks.add(mark(&mut dice, now));
            }
            marks.fade(now);
            if let Some(new) = ring.follow(&marks, &frames, ground) {
                let mut pictures = marks.numbered(new.clone()).map(|m| m.picture.pos);
                ring.places(new).into_iter().flatten().for_each(|place| card[place as usize] = Some(pictures.next().unwrap()));
                assert!(pictures.next().is_none());
            }
            assert_eq!(ring.has, marks.numbers());
            wrapped += usize::from(!ring.places(ring.has.clone())[1].is_empty());
            let from = Vec2::new(dice.within(-200.0, 4000.0), dice.within(-200.0, 3000.0));
            let view = (from, from + Vec2::new(dice.within(10.0, 2500.0), dice.within(10.0, 2000.0)));
            ring.in_view(view, &mut cells);
            let mut wanted = Vec::new();
            for (number, m) in marks.numbers().zip(marks.iter()) {
                let place = (number % 150) as u32;
                assert_eq!(card[place as usize], Some(m.picture.pos), "its own picture at its place");
                let Some(frame) = frames.get(m.picture.frame as usize) else { continue };
                large += usize::from(m.picture.params[1] > 4.5);
                cells_under(&m.picture, frame, ground, view, |x, z| wanted.push(LaidCell { sprite: place, cell: x | z << 16 }));
            }
            // (Those of a mark that reaches past the view's edge beyond it too, unless it is a large one.)
            let clip = |c: &LaidCell| {
                let at = |cell: u32, i: usize| cell as f32 >= (view.0[i] / 16.0).floor() && (cell as f32) < (view.1[i] / 16.0).ceil();
                at(c.cell & 0xffff, 0) && at(c.cell >> 16, 1)
            };
            assert_eq!(cells.iter().copied().filter(clip).collect::<Vec<_>>(), wanted, "step {step}");
            ring.in_view((Vec2::splat(9000.0), Vec2::splat(9100.0)), &mut cells);
            assert!(cells.is_empty(), "nothing of a view with no mark in it");
        }
        assert!(wrapped > 100 && large > 100, "{wrapped} times round the end of the ring, {large} large marks");
    }

    /// Nothing is done where nothing changed, and all of them anew where they are others.
    #[test]
    fn only_what_is_new_goes_to_the_card() {
        let (frames, mut dice) = (frames(), Dice(8));
        let mut marks = Marks::new(9.0, 0.6, 10);
        let mut ring = Ring::new(&marks, [99, 99]);
        assert_eq!(ring.follow(&marks, &frames, [99, 99]), None);
        for _ in 0..7 {
            marks.add(mark(&mut dice, 0.0));
        }
        assert_eq!((ring.follow(&marks, &frames, [99, 99]), ring.places(0..7)), (Some(0..7), [0..7, 0..0]));
        assert_eq!(ring.follow(&marks, &frames, [99, 99]), None);
        for _ in 0..5 {
            marks.add(mark(&mut dice, 1.0));
        }
        assert_eq!((ring.follow(&marks, &frames, [99, 99]), ring.places(7..12), ring.places(2..12)), (Some(7..12), [7..10, 0..2], [2..10, 0..2]));
        marks.fade(9.5);
        assert_eq!((ring.follow(&marks, &frames, [99, 99]), ring.has.clone(), ring.laid.lies.len()), (Some(12..12), 7..12, 5), "some are gone, none are new");
        marks.clear();
        assert_eq!((ring.follow(&marks, &frames, [99, 99]), ring.has.clone(), ring.laid.cells.len()), (Some(0..0), 0..0, 0));
        marks.add(mark(&mut dice, 0.0));
        assert_eq!(ring.follow(&marks, &frames, [99, 99]), Some(0..1));
        assert_eq!((ring.follow(&marks, &frames, [40, 99]), ring.follow(&marks, &frames, [40, 99])), (Some(0..1), None), "on other ground, laid anew");
    }
}
