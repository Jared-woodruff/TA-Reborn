//! `ta-tools brand <dir>`: what is made of TA Reborn's own art, the emblem `tools/branding/emblem.py` draws
//! (`branding/emblem-*.png`, see `ta_ui::icon`) and the launcher's own steel (`ta_ui::steel`): the executables' icon
//! (every size Windows asks for, PNG-compressed) and Setup's two pictures, so that the repository needs no hand-made
//! image files. Run it after redrawing the emblem and commit the results (`branding/`).

use std::path::Path;

use anyhow::{Context, Result};
use egui::{Color32, ColorImage, Painter, Pos2, Rect, TextureOptions, Vec2, pos2, vec2};
use ta_ui::icon::emblem_rgba;
use ta_ui::steel::{self, Piece, Way, Works};
use ta_ui::theme::BG;
use ta_ui::{logo, metal, raster};

/// Sizes Windows picks from for the taskbar, Explorer views and shortcuts at every scale.
const ICON_SIZES: [u32; 10] = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256];

/// Pixels of Setup's pictures for one of the dialog's own at 96 DPI: Setup brings them down to its real controls
/// (`installer/artwork.nsh`), so that no picture is ever made larger on a high-DPI screen.
const INSTALLER_SCALE: u32 = 4;

pub fn run(out: &Path) -> Result<()> {
    std::fs::create_dir_all(out).with_context(|| format!("creating {}", out.display()))?;
    write_ico(&out.join("ta-reborn.ico"))?;
    let (welcome, header) = (welcome(), header());
    welcome.write_bmp(&out.join("installer-welcome.bmp"))?;
    header.write_bmp(&out.join("installer-header.bmp"))?;
    // For looking at: every icon size side by side, at 1:1 and enlarged, and Setup's pictures.
    std::fs::write(out.join("icon-sheet.png"), sheet().png()?)?;
    std::fs::write(out.join("installer-sheet.png"), welcome.beside(&header).png()?)?;
    println!("wrote the icon ({} sizes) and the installer art to {}", ICON_SIZES.len(), out.display());
    Ok(())
}

fn png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>> {
    let image = image::RgbaImage::from_raw(width, height, rgba.to_vec()).context("image size")?;
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png)?;
    Ok(bytes.into_inner())
}

/// An .ico with a PNG image per size (Windows Vista and later read those at every size).
fn write_ico(path: &Path) -> Result<()> {
    let images: Vec<(u32, Vec<u8>)> = ICON_SIZES.iter().map(|&s| Ok((s, png(s, s, &emblem_rgba(s))?))).collect::<Result<_>>()?;
    let mut file = Vec::new();
    file.extend(0u16.to_le_bytes());
    file.extend(1u16.to_le_bytes());
    file.extend((images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len() as u32;
    for (size, data) in &images {
        // 0 means 256.
        let edge = if *size >= 256 { 0 } else { *size as u8 };
        file.extend([edge, edge, 0, 0]);
        file.extend(1u16.to_le_bytes());
        file.extend(32u16.to_le_bytes());
        file.extend((data.len() as u32).to_le_bytes());
        file.extend(offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in &images {
        file.extend(data);
    }
    std::fs::write(path, file).with_context(|| format!("writing {}", path.display()))
}

/// A picture without a cover, from its upper left.
struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<[u8; 3]>,
}

impl Canvas {
    fn new(width: u32, height: u32, color: [u8; 3]) -> Canvas {
        Canvas { width, height, pixels: vec![color; (width * height) as usize] }
    }

    fn rect(&mut self, x: u32, y: u32, w: u32, h: u32, color: [u8; 3]) {
        for row in y..(y + h).min(self.height) {
            self.pixels[(row * self.width + x) as usize..][..w.min(self.width - x) as usize].fill(color);
        }
    }

    /// Puts a square straight-alpha RGBA picture over what is there.
    fn image(&mut self, x: u32, y: u32, size: u32, rgba: &[u8]) {
        for (k, texel) in rgba.chunks_exact(4).enumerate() {
            let (px, py) = (x + k as u32 % size, y + k as u32 / size);
            if px < self.width && py < self.height {
                let pixel = &mut self.pixels[(py * self.width + px) as usize];
                let cover = u32::from(texel[3]);
                *pixel = std::array::from_fn(|c| ((u32::from(texel[c]) * cover + u32::from(pixel[c]) * (255 - cover) + 127) / 255) as u8);
            }
        }
    }

    /// The two of them side by side.
    fn beside(&self, other: &Canvas) -> Canvas {
        let mut both = Canvas::new(self.width + 32 + other.width, self.height.max(other.height), [255; 3]);
        for (from, left) in [(self, 0), (other, self.width + 32)] {
            for y in 0..from.height {
                both.pixels[(y * both.width + left) as usize..][..from.width as usize].copy_from_slice(&from.pixels[(y * from.width) as usize..][..from.width as usize]);
            }
        }
        both
    }

    fn png(&self) -> Result<Vec<u8>> {
        let rgba: Vec<u8> = self.pixels.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect();
        png(self.width, self.height, &rgba)
    }

    /// A 24-bit BMP (what NSIS wants for its pictures).
    fn write_bmp(&self, path: &Path) -> Result<()> {
        std::fs::write(path, self.bmp()).with_context(|| format!("writing {}", path.display()))
    }

    fn bmp(&self) -> Vec<u8> {
        let row = (self.width * 3).div_ceil(4) * 4;
        let size = 54 + row * self.height;
        let mut out = Vec::with_capacity(size as usize);
        out.extend(b"BM");
        out.extend(size.to_le_bytes());
        out.extend(0u32.to_le_bytes());
        out.extend(54u32.to_le_bytes());
        out.extend(40u32.to_le_bytes());
        out.extend((self.width as i32).to_le_bytes());
        out.extend((self.height as i32).to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(24u16.to_le_bytes());
        out.extend(0u32.to_le_bytes());
        out.extend((row * self.height).to_le_bytes());
        out.extend(2835i32.to_le_bytes());
        out.extend(2835i32.to_le_bytes());
        out.extend(0u32.to_le_bytes());
        out.extend(0u32.to_le_bytes());
        // Bottom-up rows of BGR, padded to four bytes.
        for y in (0..self.height).rev() {
            let start = out.len();
            for x in 0..self.width {
                let [r, g, b] = self.pixels[(y * self.width + x) as usize];
                out.extend([b, g, r]);
            }
            out.resize(start + row as usize, 0);
        }
        out
    }
}

/// A picture for a slot of `slot` (the dialog's own pixels at 96 DPI), drawn on a page `across` points wide as the
/// launcher draws its window: the wall, and what `add` puts on it.
fn on_the_wall(slot: [u32; 2], across: f32, add: impl Fn(&Painter, Rect)) -> Canvas {
    let size = slot.map(|v| v * INSTALLER_SCALE);
    let scale = size[0] as f32 / across;
    let picture = raster::page(vec2(across, size[1] as f32 / scale), scale, None, |ui| {
        let (painter, page) = (ui.painter().clone(), ui.ctx().viewport_rect());
        painter.add(steel::wall(ui.ctx(), page, BG));
        add(&painter, page);
    });
    assert_eq!(picture.size, size.map(|v| v as usize));
    Canvas { width: size[0], height: size[1], pixels: picture.pixels.iter().map(|p| [p.r(), p.g(), p.b()]).collect() }
}

/// The emblem, `size` points across, over the shadow it throws.
fn emblem(painter: &Painter, middle: Pos2, size: f32) {
    let ctx = painter.ctx();
    let pixels = (size * ctx.pixels_per_point()).round() as u32;
    let picture = ColorImage::from_rgba_unmultiplied([pixels as usize; 2], &emblem_rgba(pixels));
    let texture = ctx.load_texture("the emblem", picture, TextureOptions::LINEAR);
    let at = Rect::from_center_size(middle, Vec2::splat(size));
    let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    for k in 0..24 {
        let round = Vec2::angled(k as f32 / 24.0 * std::f32::consts::TAU) * size * if k % 2 == 0 { 0.045 } else { 0.022 };
        painter.image(texture.id(), at.translate(vec2(0.022, 0.034) * size + round), whole, Color32::from_black_alpha(18));
    }
    painter.image(texture.id(), at, whole, Color32::WHITE);
    // (The picture is drawn from it once this has returned.)
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("the emblem").with(pixels), texture));
}

/// Beside Setup's first and last page (164 x 314): the emblem and the name on the wall, conduits coming down past them.
fn welcome() -> Canvas {
    on_the_wall([164, 314], 271.0, |painter, page| {
        let mut works = Works::new(painter.ctx(), 0.62);
        for k in 0..4 {
            let (x, y) = (23.0 + 8.3 * k as f32, page.max.y - 40.0 - 27.0 * k as f32);
            works.conduit(pos2(x, -10.0), pos2(x, y));
            works.conduit(pos2(x, y), pos2(page.max.x - 38.0, y));
            works.put(Piece::BottomLeft, pos2(x, y));
            works.ring(pos2(page.max.x - 38.0, y), Way::Right);
        }
        for at in [page.right_top() + vec2(-12.0, 13.0), page.right_bottom() + vec2(-12.0, -14.0)] {
            works.put(Piece::Bolt, at);
        }
        painter.add(works.done());
        let middle = page.min.x + 153.0;
        emblem(painter, pos2(middle, page.min.y + 124.0), 146.0);
        logo::flat(painter, pos2(middle - 82.0, page.min.y + 232.0), 164.0, Color32::WHITE);
    })
}

/// At the right of the head of Setup's other pages (150 x 57): the Core's sign in the wall, the emblem; and to its left
/// the wall goes over into the plain colour of the rest of the head (`MUI_BGCOLOR` in `installer/ta_reborn.nsi`).
fn header() -> Canvas {
    on_the_wall([150, 57], 262.0, |painter, page| {
        painter.add(steel::sign(painter.ctx(), Rect::from_center_size(pos2(page.min.x + 104.0, page.center().y + 8.0), Vec2::splat(128.0)), false, 1.0));
        painter.add(metal::hgrad(Rect::from_min_max(page.min, pos2(page.min.x + 118.0, page.max.y)), BG, Color32::TRANSPARENT));
        emblem(painter, pos2(page.max.x - 56.0, page.center().y), 84.0);
    })
}

/// Every icon size at 1:1, then the small ones enlarged ×4, on a dark and a light ground.
fn sheet() -> Canvas {
    let mut c = Canvas::new(1320, 992, [30, 34, 40]);
    c.rect(0, 496, 1320, 496, [236, 238, 240]);
    for top in [0, 496] {
        let mut x = 16;
        for &s in &ICON_SIZES {
            c.image(x, top + 16, s, &emblem_rgba(s));
            x += s + 16;
        }
        let mut x = 16;
        for &s in ICON_SIZES.iter().take(6) {
            let rgba = emblem_rgba(s);
            let big: Vec<u8> = (0..s * 4)
                .flat_map(|y| (0..s * 4).map(move |x| (((y / 4) * s + x / 4) * 4) as usize))
                .flat_map(|i| [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]])
                .collect();
            c.image(x, top + 288, s * 4, &big);
            x += s * 4 + 16;
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installer_masters_are_high_resolution_bmps() {
        for (canvas, expected) in [(welcome(), (656, 1256)), (header(), (600, 228))] {
            let bmp = canvas.bmp();
            let field = |offset: usize| u32::from_le_bytes(bmp[offset..offset + 4].try_into().unwrap());
            assert_eq!(&bmp[..2], b"BM");
            assert_eq!((field(18), field(22)), expected);
            assert_eq!(u16::from_le_bytes(bmp[28..30].try_into().unwrap()), 24);
            assert_eq!(field(30), 0, "uncompressed RGB for Windows bitmap loading");
            assert_eq!(field(2) as usize, bmp.len());
            let stride = (field(18) * 3).div_ceil(4) * 4;
            // Check channel order and bottom-up row storage at both ends of the image.
            for (x, y) in [(0, 0), (canvas.width / 2, canvas.height / 2), (canvas.width - 1, canvas.height - 1)] {
                let source = canvas.pixels[(y * canvas.width + x) as usize];
                let offset = (field(10) + (field(22) - 1 - y) * stride + x * 3) as usize;
                assert_eq!([bmp[offset + 2], bmp[offset + 1], bmp[offset]], source);
            }
        }
    }

    /// The head's picture goes over into the head's own colour without an edge; and the emblem is on both.
    #[test]
    fn the_heads_picture_has_no_edge() {
        let script = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../installer/ta_reborn.nsi")).unwrap();
        let named = script.split("!define MUI_BGCOLOR \"").nth(1).unwrap().get(..6).unwrap();
        let plain: [u8; 3] = std::array::from_fn(|c| u8::from_str_radix(&named[2 * c..2 * c + 2], 16).unwrap());
        assert_eq!(plain, [BG.r(), BG.g(), BG.b()]);
        let (header, welcome) = (header(), welcome());
        for y in 0..header.height {
            let first = header.pixels[(y * header.width) as usize];
            assert!((0..3).all(|c| first[c].abs_diff(plain[c]) <= 2), "{first:?} beside {plain:?} at {y}");
        }
        for (name, canvas) in [("header", header), ("welcome", welcome)] {
            let green = canvas.pixels.iter().filter(|p| p[1] > 120 && p[1] > p[0].saturating_add(60) && p[1] > p[2].saturating_add(60)).count();
            assert!(green > 500, "{name}: {green}");
        }
    }
}
