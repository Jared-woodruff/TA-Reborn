//! Battlefields as still pictures, for cards: each a map's land in relief, seen from low over it at dusk
//! with a column of light at each start, as the Play page's banner has its own. Each is drawn once, by the
//! banner's worker (`crate::relief`), and kept on disk: the next start has them all at once. The lands are
//! read on a thread of their own and handed over one by one, so that the banner goes on moving meanwhile.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};

use egui::{ColorImage, Context, TextureFilter, TextureHandle, TextureOptions};

use crate::fields::{self, Field};
use crate::modlist::ModList;
use crate::relief::{LOOKS, Land, Look, Reliefs, Source, Still, Store};

/// How large a still is (pixels): enough for a card of 400 points on a screen of twice the density.
const SIZE: [usize; 2] = [800, 500];
/// How large one is of a land whole, a model on its plate ([`Look::model`]); and what goes before its map's
/// name here, which is no map's own.
pub const MODEL: [usize; 2] = [1120, 460];
const WHOLE: char = '\u{1}';

/// The map a still is of, by what it is known as here, how large it is and how the land stands on it.
fn cut(known: &str) -> (&str, [usize; 2], Look) {
    known.strip_prefix(WHOLE).map_or((known, SIZE, Look::STANDING), |map| (map, MODEL, Look::model(0.0, 0.0, MODEL)))
}
/// How many are kept on disk, those last drawn (the box for everything has one of every map looked at); and how
/// many stay loaded, those last asked for (some 2 MB of the graphics card's memory each).
const KEPT: usize = 160;
const LOADED: usize = 36;

/// How a still stands.
enum Stands {
    /// To be looked for.
    Wanted,
    /// Being read or drawn.
    UnderWay,
    /// There, since then (egui's time).
    There(TextureHandle, f64),
    /// There is none to be had: no such map here.
    Missing,
}

/// What the thread that reads finds of a map.
enum Found {
    /// Its picture, kept from another time.
    Kept(ColorImage),
    /// Its land, to be drawn, and where the picture is to be kept.
    Land(Land, PathBuf),
    Nothing,
}

/// The stills of the maps of one install, and of the mods' battles were fought with.
#[derive(Default)]
pub struct Stills {
    root: Option<PathBuf>,
    /// Each by what it is known as (and the mods its map may be of), how it stands, and in which frame it was
    /// asked for last.
    stills: Vec<(Field, Stands, u64)>,
    /// The look through the mods they were asked for by ([`ModList::look`]).
    look: u64,
    reading: Option<Receiver<(String, Found)>>,
    /// One is with the worker: the next land waits its turn, rather than all of them in memory.
    drawing: bool,
}

impl Stills {
    /// Asks for the pictures of `fields` (the first of them first) of the install at `root`, or of the `mods`
    /// each was fought with, kept in `cache`. Those there already, or on their way, are not asked for again.
    pub fn want(&mut self, ctx: &Context, root: Option<&Path>, fields: impl IntoIterator<Item = Field>, mods: &ModList, cache: PathBuf) {
        if self.root.as_deref() != root {
            *self = Stills { root: root.map(Path::to_path_buf), ..Stills::default() };
        }
        let Some(root) = self.root.clone() else { return };
        // (A mod may have come since that has a map there was none of.)
        if std::mem::replace(&mut self.look, mods.look) != mods.look {
            for (_, still, _) in self.stills.iter_mut().filter(|(field, still, _)| matches!(still, Stands::Missing) && !field.mods.is_empty()) {
                *still = Stands::Wanted;
            }
        }
        let pass = ctx.cumulative_pass_nr();
        for field in fields {
            match self.stills.iter_mut().find(|(known, ..)| known.map == field.map) {
                Some((.., asked)) => *asked = pass,
                None => self.stills.push((field, Stands::Wanted, pass)),
            }
        }
        self.thin_out(pass);
        if self.reading.is_some() {
            return;
        }
        let wanted: Vec<_> = self.stills.iter_mut().filter(|(_, still, _)| matches!(still, Stands::Wanted)).map(|(field, still, _)| {
            *still = Stands::UnderWay;
            (field.map.clone(), field.packs(mods))
        }).collect();
        if wanted.is_empty() {
            return;
        }
        let (tx, rx) = sync_channel(1);
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new().name("launcher battlefields".into()).spawn(move || {
            let tell = |map: String, found: Found| {
                let heard = tx.send((map, found)).is_ok();
                ctx.request_repaint();
                heard
            };
            let builtin = ta_vfs::builtin_dir();
            // (Those kept first: they are there at once.)
            let mut lands = Vec::new();
            for (map, packs) in wanted {
                let (name, size, _) = cut(&map);
                let kept: Vec<PathBuf> = fields::stamps(builtin.as_deref(), name, &packs).iter()
                    .map(|stamp| crate::library::cache_file(&cache, &format!("still|{}|{}|{stamp}|{}x{}|v{LOOKS}", root.display(), name.to_lowercase(), size[0], size[1]))).collect();
                match kept.iter().find_map(|file| crate::library::read_cached(file)) {
                    Some(picture) => if !tell(map, Found::Kept(picture)) { return },
                    None => lands.push((map, packs, kept)),
                }
            }
            if lands.is_empty() {
                return;
            }
            crate::library::trim_cache(&cache, KEPT);
            let mut store = Store::default();
            for (map, packs, kept) in lands {
                let found = match (Source::installed(&root, builtin.clone(), cut(&map).0, packs).read)(&mut store) {
                    Ok(land) => {
                        let file = kept[usize::from(land.modded)].clone();
                        Found::Land(land, file)
                    }
                    Err(error) => {
                        log::info!("a battlefield's picture: {error:#}");
                        Found::Nothing
                    }
                };
                if !tell(map, found) {
                    return;
                }
            }
        });
        match spawned {
            Ok(_) => self.reading = Some(rx),
            Err(error) => log::warn!("the battlefields' pictures: {error}"),
        }
    }

    /// Lets go of the pictures that have not been asked for the longest, where there are many (a match history
    /// scrolled through); not of any asked for lately. They come back from the disk.
    fn thin_out(&mut self, pass: u64) {
        let there = |(_, still, _): &(Field, Stands, u64)| matches!(still, Stands::There(..));
        let mut over = self.stills.iter().filter(|still| there(still)).count().saturating_sub(LOADED);
        while over > 0 && let Some(at) = (0..self.stills.len()).filter(|&k| there(&self.stills[k]) && self.stills[k].2 + 120 < pass).min_by_key(|&k| self.stills[k].2) {
            self.stills.swap_remove(at);
            over -= 1;
        }
    }

    /// Asks for the pictures of `fields` as models, whole on their plates ([`Stills::model`]).
    pub fn want_models(&mut self, ctx: &Context, root: Option<&Path>, fields: impl IntoIterator<Item = Field>, mods: &ModList, cache: PathBuf) {
        self.want(ctx, root, fields.into_iter().map(|field| Field { map: format!("{WHOLE}{}", field.map), ..field }), mods, cache);
    }

    /// Takes in what has come of them, and has the next one drawn (each frame of a page that shows them).
    pub fn poll(&mut self, ctx: &Context, reliefs: &mut Reliefs) {
        for (map, picture) in reliefs.stills_drawn() {
            self.drawing = false;
            self.settle(ctx, &map, picture);
        }
        while !self.drawing && let Some(rx) = &self.reading {
            match rx.try_recv() {
                Ok((map, Found::Kept(picture))) => self.settle(ctx, &map, Some(picture)),
                Ok((map, Found::Nothing)) => self.settle(ctx, &map, None),
                Ok((map, Found::Land(land, file))) => {
                    let (_, size, look) = cut(&map);
                    reliefs.draw_still(ctx, Still { of: map, land, look, size, file });
                    self.drawing = !reliefs.refused();
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.reading = None,
            }
        }
        if reliefs.refused() {
            // (There will be no more: the pages have other pictures.)
            (self.reading, self.drawing) = (None, false);
            for (_, still, _) in self.stills.iter_mut().filter(|(_, still, _)| matches!(still, Stands::Wanted | Stands::UnderWay)) {
                *still = Stands::Missing;
            }
        }
    }

    fn settle(&mut self, ctx: &Context, map: &str, picture: Option<ColorImage>) {
        let Some((_, still, _)) = self.stills.iter_mut().find(|(known, ..)| known.map == map) else { return };
        *still = match picture {
            Some(picture) => {
                // (Mipmapped: most cards are far smaller.)
                let options = TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };
                Stands::There(ctx.load_texture(format!("battlefield {map}"), picture, options), ctx.input(|i| i.time))
            }
            None => Stands::Missing,
        };
    }

    /// A game has the graphics card: what was still to come is asked for again once a page wants it.
    pub fn rest(&mut self) {
        (self.reading, self.drawing) = (None, false);
        for (_, still, _) in self.stills.iter_mut().filter(|(_, still, _)| matches!(still, Stands::UnderWay)) {
            *still = Stands::Wanted;
        }
    }

    /// The picture of `map` and since when it has been there (egui's time), once it is.
    pub fn picture(&self, map: &str) -> Option<(&TextureHandle, f64)> {
        self.stills.iter().find(|(known, ..)| known.map == map).and_then(|(_, still, _)| match still {
            Stands::There(picture, since) => Some((picture, *since)),
            _ => None,
        })
    }

    /// Whether the picture of `map` was asked for, whatever has come of it.
    pub fn known(&self, map: &str) -> bool {
        self.stills.iter().any(|(known, ..)| known.map == map)
    }

    /// Lets go of the picture of `map`, once it is there: it is on the disk still.
    pub fn let_go(&mut self, map: &str) {
        self.stills.retain(|(known, still, _)| known.map != map || matches!(still, Stands::Wanted | Stands::UnderWay));
    }

    /// Whether `map` has no picture, and never will.
    pub fn missing(&self, map: &str) -> bool {
        self.stills.iter().any(|(known, still, _)| known.map == map && matches!(still, Stands::Missing))
    }

    /// The picture of `map` as a model, as [`Stills::picture`] has its card's; an error where there never will
    /// be one.
    pub fn model(&self, map: &str) -> Result<Option<(&TextureHandle, f64)>, ()> {
        match self.stills.iter().find(|(known, ..)| known.map.strip_prefix(WHOLE) == Some(map)) {
            Some((_, Stands::There(picture, since), _)) => Ok(Some((picture, *since))),
            Some((_, Stands::Missing, _)) => Err(()),
            _ => Ok(None),
        }
    }

    /// Whether some are still to come.
    pub fn loading(&self) -> bool {
        self.stills.iter().any(|(_, still, _)| matches!(still, Stands::Wanted | Stands::UnderWay))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;
    use crate::relief::tests::{STILLS_DRAWN, counting, until};

    /// Each map's picture is drawn once, one after the other, and kept: another start has them all from the
    /// disk. A map that is not there has none, and is not asked for again.
    #[test]
    fn a_battlefield_is_drawn_once_and_kept() {
        let folder = std::env::temp_dir().join(format!("ta_launcher_stills_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let (game, cache) = (folder.join("game"), folder.join("cache"));
        std::fs::create_dir_all(game.join("maps")).unwrap();
        for map in ["Meadow", "Marsh"] {
            std::fs::write(game.join("maps").join(format!("{map}.tnt")), crate::maps::tests::terrain()).unwrap();
        }
        std::fs::create_dir_all(game.join("palettes")).unwrap();
        std::fs::write(game.join("palettes/palette.pal"), [40u8; 1024]).unwrap();
        // (And one in a mod's archive, the battle's.)
        let mods = folder.join("mods");
        let pack = crate::fields::tests::map_pack(&mods, "pack", &["Moor"], true);
        let look = || ModList::scan(vec![crate::modlist::ModFolder { label: "test", path: mods.clone(), exists: true }], &[]);
        let maps = || ["Marsh", "Nowhere", "Meadow"].map(Field::own).into_iter().chain([Field { map: "Moor".into(), mods: vec!["pack".into()] }]);
        let run = |drawn: u32| {
            let ctx = Context::default();
            let (mut reliefs, mut stills, mods) = (counting(), Stills::default(), look());
            stills.want(&ctx, Some(&game), maps(), &mods, cache.clone());
            assert!(stills.loading() && stills.picture("Marsh").is_none());
            until("the battlefields", || {
                stills.poll(&ctx, &mut reliefs);
                !stills.loading()
            });
            assert!(["Marsh", "Meadow", "Moor"].iter().all(|map| stills.picture(map).is_some()));
            assert!(stills.missing("Nowhere") && !stills.missing("Marsh"));
            assert_eq!(STILLS_DRAWN.swap(0, Ordering::Relaxed), drawn);
            // (Asked for each frame, as a page does: nothing more comes of it.)
            stills.want(&ctx, Some(&game), maps(), &mods, cache.clone());
            assert!(!stills.loading());
        };
        run(3);
        run(0);
        assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 3);
        // The mod away, and back: its map is missing, and asked for again once the mods were looked for.
        std::fs::rename(&pack.path, folder.join("away")).expect("held open by nobody");
        let ctx = Context::default();
        let (mut reliefs, mut stills, moor) = (counting(), Stills::default(), || maps().last());
        let mut see = |stills: &mut Stills, mods: &ModList| {
            stills.want(&ctx, Some(&game), moor(), mods, cache.clone());
            let asked = stills.loading();
            until("the moor", || { stills.poll(&ctx, &mut reliefs); !stills.loading() });
            asked
        };
        let without = look();
        assert!(see(&mut stills, &without) && stills.missing("Moor"));
        assert!(!see(&mut stills, &without), "not asked for each frame");
        std::fs::rename(folder.join("away"), &pack.path).unwrap();
        assert!(see(&mut stills, &look()) && stills.picture("Moor").is_some());
        assert_eq!(STILLS_DRAWN.swap(0, Ordering::Relaxed), 0, "from the disk");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// While a game has the card none is drawn; what was to come is there once it has ended.
    #[test]
    fn what_a_game_interrupts_comes_after_it() {
        let ctx = Context::default();
        let mut stills = Stills { root: Some("game".into()), stills: vec![(Field::own("Marsh"), Stands::UnderWay, 0), (Field::own("Meadow"), Stands::Missing, 0)], drawing: true, ..Stills::default() };
        stills.rest();
        assert!(!stills.drawing && matches!(stills.stills[0].1, Stands::Wanted) && stills.missing("Meadow"));
        // (Another install: its maps are other maps.)
        stills.want(&ctx, None, [Field::own("Marsh")], &ModList::scan(Vec::new(), &[]), PathBuf::new());
        assert!(stills.stills.is_empty() && !stills.loading());
    }

    /// Of a long list only so many pictures stay loaded: those in sight, and those asked for last before them.
    #[test]
    fn what_was_not_asked_for_lately_is_let_go_of() {
        let ctx = Context::default();
        let picture = || Stands::There(ctx.load_texture("a battlefield", ColorImage::filled([2, 2], egui::Color32::GRAY), Default::default()), 0.0);
        let mut stills = Stills { stills: (0..LOADED + 20).map(|k| (Field::own(format!("map {k}")), picture(), k as u64)).collect(), ..Stills::default() };
        stills.stills[3].2 = 10_000;
        stills.stills.push((Field::own("nowhere"), Stands::Missing, 0));
        stills.thin_out(10_000);
        assert_eq!(stills.stills.len(), LOADED + 1);
        assert!(stills.picture("map 3").is_some() && stills.picture("map 2").is_none() && stills.picture(&format!("map {}", LOADED + 19)).is_some());
        assert!(stills.missing("nowhere"), "that a map is not here is remembered");
        // Those in sight stay, however many they are.
        for still in &mut stills.stills { still.2 = 10_000; }
        stills.stills.extend((0..30).map(|k| (Field::own(format!("more {k}")), picture(), 10_000)));
        stills.thin_out(10_010);
        assert_eq!(stills.stills.len(), LOADED + 31);
    }
}
