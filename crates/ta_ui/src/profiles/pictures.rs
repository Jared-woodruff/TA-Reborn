//! Pictures read from disk off the interface's thread (an achievement's moment): being read,
//! its texture after, or that it could not be read. Those looked at last are kept; one looked at
//! again after many others is read again, as one whose file has changed is.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use egui::{Context, Id, TextureHandle};

/// Pictures are brought down to this many pixels across at most.
const MOST: u32 = 1280;

/// How many are kept, those asked for last: each is some megabytes of the graphics card's memory.
const KEPT: usize = 6;

#[derive(Clone)]
enum Slot {
    Reading,
    Read(Arc<egui::ColorImage>),
    Ready(TextureHandle),
    Failed,
}

/// A picture's file, and when it was last changed.
type Key = (PathBuf, Option<std::time::SystemTime>);

/// The pictures, and the pass each was last asked for in.
type Slots = BTreeMap<Key, (Slot, u64)>;

type Shared = Arc<Mutex<Slots>>;

fn key(path: &Path) -> Key {
    (path.to_path_buf(), std::fs::metadata(path).and_then(|m| m.modified()).ok())
}

fn shared(ctx: &Context) -> Shared {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Shared>(Id::new("ta_ui::profiles::pictures")).clone())
}

/// What there is of a picture.
#[derive(Clone)]
pub enum Picture {
    /// Being read.
    Reading,
    Ready(TextureHandle),
    /// It cannot be read (not a picture, damaged, gone): it is not read again unless its file
    /// changes.
    Failed,
}

/// The picture at `path`: being read, read, or not to be read.
pub fn texture(ctx: &Context, path: &Path) -> Picture {
    let (key, pass) = (key(path), ctx.cumulative_pass_nr());
    let shared = shared(ctx);
    let mut slots = shared.lock().unwrap_or_else(|e| e.into_inner());
    let picture = match slots.get(&key).map(|(slot, _)| slot.clone()) {
        Some(Slot::Ready(texture)) => Picture::Ready(texture),
        Some(Slot::Read(image)) => Picture::Ready(ctx.load_texture(format!("picture {}", path.display()), Arc::unwrap_or_clone(image), egui::TextureOptions::LINEAR)),
        Some(Slot::Reading) => Picture::Reading,
        Some(Slot::Failed) => Picture::Failed,
        None => {
            let (key, shared, ctx) = (key.clone(), shared.clone(), ctx.clone());
            std::thread::spawn(move || {
                let slot = match read(&key.0) {
                    Ok(image) => Slot::Read(Arc::new(image)),
                    Err(error) => {
                        log::warn!("could not read {}: {error}", key.0.display());
                        Slot::Failed
                    }
                };
                if let Some((stands, _)) = shared.lock().unwrap_or_else(|e| e.into_inner()).get_mut(&key) { *stands = slot; }
                ctx.request_repaint();
            });
            Picture::Reading
        }
    };
    let slot = match &picture {
        Picture::Ready(texture) => Slot::Ready(texture.clone()),
        Picture::Reading => Slot::Reading,
        Picture::Failed => Slot::Failed,
    };
    slots.insert(key, (slot, pass));
    thin_out(&mut slots, pass);
    picture
}

/// [`texture`], where the picture has been asked for before and is still kept: none is read for this.
pub fn known(ctx: &Context, path: &Path) -> Option<Picture> {
    let kept = shared(ctx).lock().unwrap_or_else(|e| e.into_inner()).contains_key(&key(path));
    kept.then(|| texture(ctx, path))
}

/// Lets go of the pictures not asked for the longest, of more than are kept; never of one on show.
fn thin_out(slots: &mut Slots, pass: u64) {
    let there = |slot: &Slot| matches!(slot, Slot::Read(_) | Slot::Ready(_));
    while slots.values().filter(|(slot, _)| there(slot)).count() > KEPT
        && let Some(oldest) = slots.iter().filter(|(_, (slot, asked))| there(slot) && asked + 2 < pass).min_by_key(|(_, (_, asked))| *asked).map(|(key, _)| key.clone())
    {
        slots.remove(&oldest);
    }
}

fn read(path: &Path) -> Result<egui::ColorImage, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path).map_err(|e| e.to_string())?.take(16 * 1024 * 1024).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    let mut image = image::load_from_memory(&bytes).map_err(|e| e.to_string())?;
    if image.width() > MOST {
        image = image.resize(MOST, MOST, image::imageops::FilterType::Triangle);
    }
    let rgba = image.to_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Many pictures looked at one after another leave only the last of them on the graphics card; one
    /// looked at again is read again, and those on show at once all stay, however many.
    #[test]
    fn only_the_pictures_looked_at_last_are_kept() {
        let dir = std::env::temp_dir().join(format!("ta_ui_pictures_kept_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let files: Vec<PathBuf> = (0..KEPT + 5).map(|k| dir.join(format!("{k}.png"))).collect();
        for file in &files {
            image::RgbaImage::from_pixel(4, 3, image::Rgba([90, 120, 60, 255])).save(file).unwrap();
        }
        let ctx = Context::default();
        let run = |look: &dyn Fn(&Context)| {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| look(ui.ctx()));
            output.textures_delta.clear();
        };
        let all_there = |files: &[PathBuf]| {
            let since = std::time::Instant::now();
            loop {
                let there = std::cell::Cell::new(0);
                run(&|ctx| there.set(files.iter().filter(|file| matches!(texture(ctx, file), Picture::Ready(_))).count()));
                if there.get() == files.len() { break; }
                assert!(since.elapsed() < std::time::Duration::from_secs(20), "it never came");
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        };
        run(&|_| {});
        let own = ctx.tex_manager().read().num_allocated();
        let kept = || ctx.tex_manager().read().num_allocated() - own;
        for file in &files {
            all_there(std::slice::from_ref(file));
            for _ in 0..3 { run(&|_| {}); }
        }
        all_there(&files[files.len() - 1..]);
        assert_eq!(kept(), KEPT);
        assert!(known(&ctx, &files[0]).is_none() && matches!(known(&ctx, &files[files.len() - 1]), Some(Picture::Ready(_))));
        all_there(&files);
        assert_eq!(kept(), files.len());
        let _ = std::fs::remove_dir_all(dir);
    }
}
