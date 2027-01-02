//! The pictures of the pieces of land put down on a map ([`super::super::pieces`]): each painted once for all the
//! places it stands, on level ground of its own, a tile of plain ground all round it.

use super::super::Laid;
use super::super::field::Field;
use super::super::pieces::{Piece, Put};
use super::super::place::Placed;
use super::super::terrain::Land;
use super::super::tracks::Tracks;
use super::share::{Plan, paint};
use super::{Art, Painter, Rgb};

/// The pictures' tiles, and which of them each place shows.
#[derive(Default)]
pub struct Pictures {
    pub tiles: Vec<Vec<Rgb>>,
    /// Places (tiles across the map) and the tile each shows.
    pub at: Vec<(usize, u32)>,
    /// The corners of those places, all plain ground of a kind.
    pub corners: Vec<(usize, u8)>,
}

/// Cells of plain ground round a piece on its own land.
const ROUND: usize = 4;

/// The pictures for the pieces on `art`'s land.
pub fn pictures(art: &Art, painter: &Painter) -> Pictures {
    let land = art.land;
    let tw = land.w / 2;
    let mut out = Pictures::default();
    let mut done: std::collections::BTreeMap<(usize, bool, bool, usize), Vec<((usize, usize), u32)>> = std::collections::BTreeMap::new();
    for p in &land.pieces.put {
        let kind = kind_at(art, p, &land.pieces.all[p.piece]);
        let tiles = done.entry((p.piece, p.turned, p.half, kind)).or_insert_with(|| {
            let piece = &land.pieces.all[p.piece];
            let piece = if p.turned { piece.turned() } else { piece.clone() };
            let (at, px) = picture(&piece, p.half, painter, kind, art.seed ^ (p.piece as u32 * 2 + p.turned as u32 + 1).wrapping_mul(0x5bd1_e995));
            let first = out.tiles.len() as u32;
            out.tiles.extend(px);
            at.into_iter().zip(first..).collect()
        });
        for &((x, y), tile) in tiles.iter() {
            let (tx, ty) = (p.x / 2 + x, p.row + y);
            if tx >= tw || ty >= land.h / 2 {
                continue;
            }
            out.at.push((ty * tw + tx, tile));
            let c = ty * (tw + 1) + tx;
            out.corners.extend([c, c + 1, c + tw + 1, c + tw + 2].map(|c| (c, kind as u8)));
        }
    }
    out
}

/// The kind of plain ground that lies round piece `p` where it stands: the one at most of its edge.
fn kind_at(art: &Art, p: &Put, piece: &Piece) -> usize {
    let mut n = [0usize; super::KINDS];
    for i in (0..piece.w * piece.h).filter(|&i| i % piece.w == 0 || i % piece.w == piece.w - 1 || i / piece.w == 0 || i / piece.w == piece.h - 1) {
        n[art.plain_kind((p.x + i % piece.w) as f32 * 16.0, (p.z + i / piece.w) as f32 * 16.0)] += 1;
    }
    (0..super::KINDS).max_by_key(|&k| (n[k], super::KINDS - k)).unwrap_or(0)
}

/// Piece `p` painted on ground of kind `kind`: the tiles that show any of it (their places from its first column and
/// its picture's first row, in which it starts half a tile down where `half`) and their pictures.
fn picture(p: &Piece, half: bool, painter: &Painter, kind: usize, seed: u32) -> (Vec<(usize, usize)>, Vec<Vec<Rgb>>) {
    let down = ROUND + half as usize;
    let (w, h) = (p.w + 2 * ROUND, p.h + 2 * ROUND + if half { 2 } else { 0 });
    let on = |v: &[f32], x: usize, z: usize| if x >= ROUND && x < ROUND + p.w && z >= down && z < down + p.h { v[(z - down) * p.w + x - ROUND] } else { 0.0 };
    let mut land = Land::level(w, h);
    land.height = Field::from_fn(w, h, |x, z| on(&p.rise, x, z));
    land.rough = (0..w * h).map(|i| on(&p.rough, i % w, i / w)).collect();
    let laid = Laid { land, placed: Placed::none(w, h), tracks: Tracks::none(w, h), hot: Field::new(w, h, 1e6), taken: Vec::new(), small: Vec::new(), metal: Default::default() };
    let (land, tw, th) = (&laid.land, w / 2, h / 2);
    // The tiles that show any of it: the ground it stands on as the camera sees it, some pixels round, and its shadow.
    let mut shows = vec![false; tw * th];
    for i in (0..w * h).filter(|&i| land.height.data[i] > 0.0 || land.rough[i] > 0.0) {
        let (x, y) = ((i % w * 16) as f32, (i / w * 16) as f32 - land.height.data[i] / 2.0);
        for row in ((y - 20.0) / 32.0) as usize..=((y + 20.0) / 32.0) as usize {
            for col in ((x - 20.0) / 32.0) as usize..=((x + 34.0) / 32.0) as usize {
                // (Never beyond its own ground, whatever its shadow does.)
                if col >= ROUND / 2 && col < tw - ROUND / 2 && row >= ROUND / 2 && row < th - ROUND / 2 {
                    shows[row * tw + col] = true;
                }
            }
        }
    }
    let art = Art::of(&laid, painter, seed, Some(kind));
    let plan = Plan::alone(&art, tw, th, &shows, kind);
    let at = plan.own.iter().map(|&i| (i as usize % tw - ROUND / 2, i as usize / tw - ROUND / 2)).collect();
    (at, paint(&art, &plan))
}
