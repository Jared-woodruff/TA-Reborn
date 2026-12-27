//! The settings on a page of their own, as the launcher has them: the categories are buttons on the wall, each joined
//! by a conduit to the great screen their settings are listed on; beside that one stands the screen that says what the
//! setting looked at does, a picture of the host's over it, or, where the page is too narrow for two side by side, under
//! them both. Where each of them stands is worked out here, from the page's room alone.

use egui::{Rect, pos2, vec2};

use crate::screen::{self, Screen, by};

/// From this width of a page the categories have their names; under it their signs alone, on buttons this wide.
const NAMED: f32 = 760.0;
const SIGNS: f32 = 48.0;
/// The list is at least this wide beside the screen that tells of its settings: their names and their controls side by
/// side, a level's four plates among them.
pub(super) const LIST_BESIDE: f32 = 500.0;
/// CHANGED stands apart from the categories, by this many of their steps.
const APART: f32 = 1.25;
/// The categories stand at most this far apart (in a tall window CHANGED alone goes down with the screen's foot).
const STEP_MOST: f32 = 92.0;

/// What there is to lay out.
#[derive(Clone, Copy, Debug)]
pub(super) struct Asked {
    /// The page's room under its head.
    pub room: Rect,
    /// How heavy its steel is ([`crate::screen`]).
    pub weight: f32,
    /// How many categories there are, CHANGED not among them.
    pub categories: usize,
    /// How wide the longest of their names is, in the letters of a button [`tall`] at that weight.
    pub longest: f32,
    /// How wide the screen beside the list is, where the page has one ([`aside`]).
    pub aside: Option<f32>,
    /// There is a picture to show over what is told of a setting.
    pub picture: bool,
}

/// Where the parts of the page stand.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Wall {
    /// The categories' buttons have their names on them (else their signs).
    pub named: bool,
    /// The categories', and CHANGED's last, level with the great screen's top and its foot.
    pub buttons: Vec<Rect>,
    /// The great screen the settings are listed on.
    pub list: Screen,
    /// The one that says what the setting looked at does; whether it stands beside the list.
    pub says: Screen,
    pub beside: bool,
    /// The one over that, for the host's picture.
    pub picture: Option<Screen>,
}

/// How tall a category's button is, as long as there is the height.
pub(super) fn tall(weight: f32) -> f32 {
    by(weight, 28.0, 42.0).round()
}

/// How wide the buttons are, for names the longest of which is `longest` wide.
fn across(weight: f32, longest: f32) -> f32 {
    (longest + 2.0 * crate::metal::slab_inset(vec2(f32::INFINITY, tall(weight))) + 10.0).clamp(by(weight, 136.0, 176.0), by(weight, 172.0, 206.0)).round()
}

/// Between the buttons and the great screen: the conduits', and the figures over them.
fn gap(weight: f32) -> f32 {
    by(weight, 30.0, 44.0).round()
}

/// How tall the screen under the list is, conduit to conduit: two lines of words.
fn told(weight: f32) -> f32 {
    by(weight, 54.0, 66.0).round()
}

/// Whether a page `width` wide has the room for the screen `aside` wide beside the list, the list its own.
pub(super) fn stands_beside(width: f32, weight: f32, longest: f32, aside: f32) -> bool {
    width >= NAMED && width - across(weight, longest) - gap(weight) - screen::apart(weight) - aside >= LIST_BESIDE
}

/// The least height of the page's room: as low as the categories stand close together, and some rows are in sight.
pub(super) fn least(weight: f32, beside: bool) -> f32 {
    Screen::over(weight) + 244.0 + if beside { 0.0 } else { screen::apart(weight) + told(weight) }
}

impl Wall {
    pub fn of(asked: &Asked) -> Self {
        let Asked { room, weight, categories, longest, aside, picture } = *asked;
        let named = room.width() >= NAMED;
        let across = if named { across(weight, longest) } else { SIGNS };
        let (apart, gap) = (screen::apart(weight), if named { gap(weight) } else { by(weight, 22.0, 30.0).round() });
        let whole = Screen::within(weight, room);
        let beside = aside.is_some();
        // From the page's right edge in: the words' screen, the list's in the rest.
        let mut list = whole.path.with_min_x((room.min.x + across + gap).round());
        let mut says = whole.path;
        if let Some(aside) = aside {
            says.min.x = (room.max.x - aside).round();
            list.max.x = says.min.x - apart;
        } else {
            says.min.y = (says.max.y - told(weight)).round();
            list.max.y = says.min.y - apart;
        }
        // (A picture where the words under it keep theirs.)
        let height = (says.width() * 0.66).min(says.height() * 0.42).round();
        let picture = (picture && beside && says.height() - height - apart >= by(weight, 210.0, 290.0)).then(|| {
            let picture = says.with_max_y(says.min.y + height);
            says.min.y = picture.max.y + apart;
            Screen { path: picture, weight }
        });
        // The buttons from the list's upper conduit to its lower one, no closer than they can be told apart.
        let steps = categories.saturating_sub(1) as f32 + APART;
        let close = 0.86;
        let tall = tall(weight).min((close * list.height() / (steps + close)).floor()).max(18.0);
        let step = ((list.height() - tall) / steps).min(STEP_MOST);
        let at = |top: f32| Rect::from_min_size(pos2(room.min.x, top.round()), vec2(across, tall));
        let mut buttons: Vec<Rect> = (0..categories).map(|k| at(list.min.y + k as f32 * step)).collect();
        buttons.push(at(list.max.y - tall));
        Self { named, buttons, list: Screen { path: list, weight }, says: Screen { path: says, weight }, beside, picture }
    }

    /// How high the conduits run that join the list's screen to those beside it.
    pub fn joints(&self) -> Vec<f32> {
        if !self.beside {
            return Vec::new();
        }
        let part = |path: Rect, share: f32| (path.min.y + path.height() * share).round();
        match &self.picture {
            Some(picture) => vec![part(picture.path, 0.5), part(self.says.path, 0.5)],
            None => vec![part(self.says.path, 0.26), part(self.says.path, 0.74)],
        }
    }

    /// Where the conduits run down that join it to the one under it.
    pub fn joints_down(&self) -> Vec<f32> {
        if self.beside {
            return Vec::new();
        }
        let path = self.list.path;
        [0.16, 0.84].map(|share| (path.min.x + path.width() * share).round()).to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steel;

    /// The pages of the launcher's windows, small to large, and the steel each has: how wide and tall the room under the
    /// page's head is.
    const PAGES: [(f32, f32, f32); 9] = [
        (0.62, 616.0, 330.0),
        (0.62, 752.0, 380.0),
        (0.62, 916.0, 410.0),
        (0.74, 808.0, 506.0),
        (0.86, 920.0, 580.0),
        (1.0, 1156.0, 668.0),
        (1.0, 1476.0, 840.0),
        (1.0, 1920.0, 1190.0),
        (0.62, 1000.0, 330.0),
    ];

    fn walls() -> impl Iterator<Item = (Asked, Wall)> {
        PAGES.into_iter().flat_map(|(weight, wide, high)| {
            let room = Rect::from_min_size(pos2(420.0, 144.0), vec2(wide, high));
            // (The longest name in English, one of a German's length, one of none.)
            [118.0, 164.0, 260.0].into_iter().flat_map(move |longest| {
                [false, true].into_iter().map(move |picture| {
                    let aside = (wide * 0.31).clamp(300.0, 620.0).min(wide * 0.5).floor();
                    let aside = stands_beside(wide, weight, longest, aside).then_some(aside);
                    let asked = Asked { room, weight, categories: 8, longest, aside, picture };
                    (asked, Wall::of(&asked))
                })
            })
        })
    }

    /// Everything stands in the page's room, nothing over anything else, the frames' fittings clear of each other.
    #[test]
    fn every_part_has_its_place() {
        for (asked, wall) in walls() {
            let clear = 2.0 * steel::reach(asked.weight);
            let frames: Vec<Rect> = [Some(wall.list), Some(wall.says), wall.picture].into_iter().flatten().map(|screen| screen.path).collect();
            for (i, a) in frames.iter().enumerate() {
                assert!(asked.room.expand(0.6).contains_rect(*a) && a.is_positive(), "{asked:?}: {a:?}");
                for b in &frames[i + 1..] {
                    let (across, down) = ((a.min.x - b.max.x).max(b.min.x - a.max.x), (a.min.y - b.max.y).max(b.min.y - a.max.y));
                    assert!(across.max(down) >= clear, "{asked:?}: {a:?} and {b:?}");
                }
            }
            for pair in wall.buttons.windows(2) {
                assert!(pair[1].min.y >= pair[0].max.y + 1.0, "{asked:?}: {pair:?}");
            }
            for button in &wall.buttons {
                assert!(button.max.x + 12.0 <= wall.list.path.min.x, "{asked:?}: {button:?}");
                assert!(button.min.y >= wall.list.path.min.y - 0.6 && button.max.y <= wall.list.path.max.y + 0.6, "{asked:?}: {button:?} beside {:?}", wall.list.path);
            }
            // (Its conduit goes into the list's upright one, clear of the block at that one's corner.)
            let first = wall.buttons[0].center().y - wall.list.path.min.y;
            assert!(first >= 11.0 * asked.weight + 1.0, "{asked:?}: the first conduit {first} under the corner");
        }
    }

    /// The buttons go down the great screen's side from its top to its foot, CHANGED set apart from the rest.
    #[test]
    fn the_categories_stand_along_the_list() {
        for (asked, wall) in walls() {
            assert_eq!(wall.buttons.len(), 9);
            let (first, last) = (wall.buttons[0], wall.buttons[8]);
            assert!((first.min.y - wall.list.path.min.y).abs() <= 1.0 && (last.max.y - wall.list.path.max.y).abs() <= 1.0, "{asked:?}");
            let step = wall.buttons[1].min.y - first.min.y;
            assert!(last.min.y - wall.buttons[7].min.y >= step * 1.15, "{asked:?}: CHANGED apart");
        }
    }

    /// The list has room for a setting's name beside its control wherever the words' screen stands beside it, and no
    /// less than the words where that is under it; the words' screen has a picture over it only with its own room kept.
    #[test]
    fn the_list_keeps_its_room() {
        let mut both = [false; 2];
        for (asked, wall) in walls() {
            both[usize::from(wall.beside)] = true;
            if wall.beside {
                assert!(wall.list.path.width() >= LIST_BESIDE - 1.0, "{asked:?}: {:?}", wall.list.path);
                assert!(wall.says.path.height() >= 200.0, "{asked:?}: {:?}", wall.says.path);
            } else {
                assert!(wall.says.path.width() > wall.list.path.width() && wall.picture.is_none(), "{asked:?}");
                assert!(wall.list.path.height() >= 200.0, "{asked:?}: {:?}", wall.list.path);
            }
        }
        assert_eq!(both, [true; 2], "pages of both kinds");
    }

    /// The least height it asks for is one it fits in.
    #[test]
    fn it_fits_in_the_least_it_asks_for() {
        for weight in [0.62, 0.74, 0.86, 1.0] {
            for aside in [None, Some(358.0)] {
                let room = Rect::from_min_size(pos2(0.0, 0.0), vec2(1156.0, least(weight, aside.is_some())));
                let wall = Wall::of(&Asked { room, weight, categories: 8, longest: 118.0, aside, picture: true });
                assert!(wall.list.path.height() >= 230.0, "{weight} {aside:?}: {:?}", wall.list.path);
                assert!(wall.buttons.iter().all(|button| button.height() >= 20.0), "{weight} {aside:?}: {:?}", wall.buttons[0]);
            }
        }
    }
}
