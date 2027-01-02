//! How a side's transmissions look (`[TRANSMISSION]` within its `[SIDE<n>]`): TA Reborn's own. The card
//! a computer player's words come in on (`apps/ta_game/src/hud/comms.rs`) shows its Commander, lit in
//! the player's colour; a side may have another picture, light, frame and heading there:
//!
//! ```text
//! [SIDE2]
//! {
//!     name=RAIDERS;
//!     ...
//!     [TRANSMISSION]
//!     {
//!         Picture=bitmaps/raiders_chief.png;   (on its screen, in place of its Commander: a picture, or a unit's name)
//!         Frame=bitmaps/raiders_frame.png;     (a picture laid over the screen and a little round it)
//!         Color=1 0.45 0.1;                    (its light: red, green and blue, 0 to 1; the player's colour without)
//!         Heading=STOLEN FREQUENCY;            (in place of INCOMING TRANSMISSION)
//!     }
//! }
//! ```
//!
//! Presentation only: the simulation never reads it.

use ta_formats::tdf::TdfSection;

/// The pictures a card is given: PNG, JPEG or a GIF's first frame, by their content, or a PCX in its own
/// colours, by its name.
pub const PICTURES: [&str; 5] = ["png", "jpg", "jpeg", "gif", "pcx"];

/// A card's picture is kept no larger than this (pixels a side): its screen is 88 points across.
pub const KEPT: u32 = 384;

/// How a side's transmissions look, each part empty or none where it gives none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TransmissionDef {
    /// What its screen shows (`Picture`): a picture's path from the top of the game's files, or a unit's
    /// name for that unit's portrait.
    pub picture: String,
    /// The picture laid over the screen (`Frame`, a path).
    pub frame: String,
    /// Its light (`Color`).
    pub color: Option<[f32; 3]>,
    /// Its heading (`Heading`, English).
    pub heading: String,
}

/// The keys of a `[TRANSMISSION]` section.
pub const KEYS: [&str; 4] = ["Picture", "Frame", "Color", "Heading"];

impl TransmissionDef {
    /// The `[TRANSMISSION]` of a side's section; none without, or with nothing in it.
    pub fn of(side: &TdfSection) -> Option<TransmissionDef> {
        let s = section(side)?;
        let text = |key: &str| s.get(key).unwrap_or("").trim().to_string();
        let def = TransmissionDef { picture: ta_vfs::normalize(&text("Picture")), frame: ta_vfs::normalize(&text("Frame")), color: s.get("Color").and_then(crate::weapon::rgb), heading: text("Heading") };
        (def != TransmissionDef::default()).then_some(def)
    }
}

/// A side's `[TRANSMISSION]` section.
pub fn section(side: &TdfSection) -> Option<&TdfSection> {
    side.sections.iter().find(|s| s.name.eq_ignore_ascii_case("TRANSMISSION"))
}

/// Whether what a `Picture` names is a picture's file, by its name (else a unit's).
pub fn is_file(picture: &str) -> bool {
    picture.rsplit_once('.').is_some_and(|(_, extension)| PICTURES.iter().any(|p| p.eq_ignore_ascii_case(extension)))
}

/// The picture `path` (`bytes`) as a card shows it: no larger than [`KEPT`], each colour multiplied by its
/// alpha already (so that a frame's clear middle lends its edges no colour as it is made smaller).
pub fn decode(path: &str, bytes: Vec<u8>) -> Result<image::RgbaImage, String> {
    let mut picture = if path.to_ascii_lowercase().ends_with(".pcx") {
        let pcx = ta_formats::pcx::PcxImage::parse(&bytes).map_err(|e| e.to_string())?;
        image::RgbaImage::from_raw(pcx.width, pcx.height, pcx.to_rgba()).ok_or("it is cut short")?
    } else {
        crate::presentation::decode_theme_picture(bytes)?
    };
    for pixel in picture.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        pixel.0 = [r, g, b, 255].map(|c| ((u32::from(c) * u32::from(a) + 127) / 255) as u8);
    }
    let (w, h) = picture.dimensions();
    let long = w.max(h);
    Ok(if long > KEPT { image::imageops::thumbnail(&picture, (w * KEPT / long).max(1), (h * KEPT / long).max(1)) } else { picture })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(text: &str) -> Option<TransmissionDef> {
        TransmissionDef::of(&ta_formats::tdf::parse(&format!("[SIDE0]{{name=X;{text}}}")).sections[0])
    }

    #[test]
    fn a_sides_card_is_read() {
        let def = side("[TRANSMISSION]{Picture=Bitmaps\\Chief.PNG; Frame=bitmaps/frame.png; Color=1 0.45 0.1; Heading= STOLEN FREQUENCY ;}").unwrap();
        assert_eq!(def, TransmissionDef { picture: "bitmaps/chief.png".into(), frame: "bitmaps/frame.png".into(), color: Some([1.0, 0.45, 0.1]), heading: "STOLEN FREQUENCY".into() });
        assert!(is_file(&def.picture) && !is_file("armflea") && !is_file("raider.old"));
        assert_eq!(side("[Transmission]{Picture=ARMFLEA;}").unwrap().picture, "armflea");
        assert_eq!((side(""), side("[TRANSMISSION]{}"), side("[TRANSMISSION]{Color=red;}")), (None, None, None));
    }

    /// A picture is read by its content, a PCX by its name, and kept small; what is clear in it lends no
    /// colour to what is not.
    #[test]
    fn a_cards_picture_is_read() {
        let picture = image::RgbaImage::from_fn(800, 400, |x, _| if x < 400 { image::Rgba([200, 100, 50, 255]) } else { image::Rgba([255, 0, 255, 0]) });
        let mut png = std::io::Cursor::new(Vec::new());
        picture.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let read = decode("bitmaps/chief.png", png.into_inner()).unwrap();
        assert_eq!(read.dimensions(), (384, 192));
        assert_eq!((read.get_pixel(10, 10).0, read.get_pixel(380, 10).0), ([200, 100, 50, 255], [0; 4]));
        let pcx = ta_formats::pcx::write_rgb(2, 1, &[255, 0, 0, 0, 0, 255]);
        assert_eq!(decode("bitmaps/Chief.PCX", pcx).unwrap().into_raw(), [255, 0, 0, 255, 0, 0, 255, 255]);
        assert!(decode("bitmaps/chief.png", b"no picture".to_vec()).is_err() && decode("bitmaps/chief.pcx", vec![1, 2, 3]).is_err());
    }
}
