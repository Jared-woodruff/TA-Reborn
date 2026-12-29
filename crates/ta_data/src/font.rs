//! TrueType and OpenType font files as TA Reborn's interface reads them: whether one reads (egui
//! panics on font data it cannot parse, so a font is only ever handed to it once it does) and a
//! face's vertical metrics. Shared by the interface (`ta_ui::theme`) and the mod check
//! (`presentation`), so that a theme's font the check passes is one the game draws.

/// A face's vertical metrics, in ems.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VMetrics {
    pub ascent: f32,
    /// (Below the baseline: positive.)
    pub descent: f32,
    pub gap: f32,
    /// The height of its capitals.
    pub cap: f32,
}

impl VMetrics {
    /// The height of a line of it.
    pub fn row(&self) -> f32 {
        self.ascent + self.descent + self.gap
    }

    /// How far down to move its glyphs (in ems) so its capitals sit in the middle of their
    /// line: egui puts the baseline an ascent below the line's top and the whole line gap
    /// under the text, which leaves capitals high (by as much as 0.16 em), while
    /// everything centres text by its line (buttons, fields, rows beside lamps and arrows).
    pub fn cap_centring(&self) -> f32 {
        self.row() / 2.0 - (self.ascent - self.cap / 2.0)
    }
}

/// Whether a font file reads as egui reads it: a first face with a table directory that `skrifa`
/// opens, with the vertical metrics the interface sets it by (and so units per em).
pub fn reads(bytes: &[u8]) -> bool {
    has_face(bytes, 0) && skrifa::FontRef::from_index(bytes, 0).is_ok() && vmetrics(bytes, 0).is_some()
}

/// Whether the file's first face has every one of `letters`.
pub fn has_letters(bytes: &[u8], letters: &[char]) -> bool {
    use skrifa::MetadataProvider as _;
    let Ok(font) = skrifa::FontRef::from_index(bytes, 0) else { return false };
    let map = font.charmap();
    letters.iter().all(|c| map.map(*c).is_some_and(|glyph| glyph != skrifa::GlyphId::NOTDEF))
}

/// How wide `words` are in its first face, in ems (without the letters it lacks). None where it has none of them.
pub fn width(bytes: &[u8], words: &str) -> Option<f32> {
    use skrifa::MetadataProvider as _;
    let font = skrifa::FontRef::from_index(bytes, 0).ok()?;
    let (map, one) = (font.charmap(), skrifa::instance::Size::new(1.0));
    let glyphs = font.glyph_metrics(one, skrifa::instance::LocationRef::default());
    let wide: f32 = words.chars().filter_map(|c| glyphs.advance_width(map.map(c)?)).sum();
    (wide > 0.0).then_some(wide)
}

/// How high its first face's capitals are, in ems: its H as it is drawn, else what its metrics say ([`vmetrics`]).
pub fn capitals(bytes: &[u8]) -> Option<f32> {
    use skrifa::MetadataProvider as _;
    let font = skrifa::FontRef::from_index(bytes, 0).ok()?;
    let glyphs = font.glyph_metrics(skrifa::instance::Size::new(1.0), skrifa::instance::LocationRef::default());
    let drawn = font.charmap().map('H').and_then(|h| glyphs.bounds(h)).map(|b| b.y_max).filter(|top| *top > 0.0);
    drawn.or_else(|| vmetrics(bytes, 0).map(|m| m.cap))
}

/// The file with its first face's lines set anew: `ascent` over the baseline and `descent` under it (in ems), nothing
/// between them. (Whichever of its tables they are read from.) None for a file without those tables.
pub fn with_lines(bytes: &[u8], ascent: f32, descent: f32) -> Option<Vec<u8>> {
    let table = |tag: &[u8; 4]| table(bytes, 0, tag);
    let units = be16(bytes, table(b"head")?.checked_add(18)?)? as f32;
    let em = |v: f32| ((v * units).round().clamp(-32768.0, 32767.0) as i16).to_be_bytes();
    let mut made = bytes.to_vec();
    // (The ascent, the descent, negative there, and the gap stand one after another in both tables.)
    for start in [table(b"hhea").and_then(|at| at.checked_add(4)), table(b"OS/2").and_then(|at| at.checked_add(68))].into_iter().flatten() {
        for (at, value) in [(start, em(ascent)), (start + 2, em(-descent)), (start + 4, em(0.0))] {
            made.get_mut(at..at + 2)?.copy_from_slice(&value);
        }
    }
    Some(made)
}

/// A big-endian `u16` at `at`, where the file has one there.
fn be16(bytes: &[u8], at: usize) -> Option<u16> {
    bytes.get(at..at.checked_add(2)?).map(|b| u16::from_be_bytes([b[0], b[1]]))
}

/// A big-endian `u32` at `at`, where the file has one there.
fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    bytes.get(at..at.checked_add(4)?).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

/// Where face `index`'s table directory starts: a collection's (`ttcf`) offset for it, else 0
/// for the one face of a plain font file.
fn face_offset(bytes: &[u8], index: u32) -> Option<usize> {
    if bytes.starts_with(b"ttcf") {
        let count = be32(bytes, 8)?;
        if index >= count { return None; }
        be32(bytes, 12usize.checked_add(4usize.checked_mul(index as usize)?)?).map(|o| o as usize)
    } else {
        (index == 0).then_some(0)
    }
}

/// Where face `index`'s table `tag` is in the file.
fn table(bytes: &[u8], index: u32, tag: &[u8; 4]) -> Option<usize> {
    let offset = face_offset(bytes, index)?;
    let tables = be16(bytes, offset.checked_add(4)?)? as usize;
    (0..tables).find_map(|i| {
        let record = offset.checked_add(12 + 16 * i)?;
        if bytes.get(record..record.checked_add(4)?)? == tag { be32(bytes, record + 8).map(|o| o as usize) } else { None }
    })
}

/// Whether the font file has a face `index` with a table directory (egui panics on font
/// data it cannot parse).
pub fn has_face(bytes: &[u8], index: u32) -> bool {
    let Some(offset) = face_offset(bytes, index) else { return false };
    // TrueType, CFF ("OTTO") or Apple's "true", and the directory's records in the file.
    matches!(be32(bytes, offset), Some(0x0001_0000 | 0x4F54_544F | 0x7472_7565))
        && be16(bytes, offset.saturating_add(4)).is_some_and(|tables| {
            offset.checked_add(12 + 16 * tables as usize).is_some_and(|end| bytes.len() >= end)
        })
}

/// A face's vertical metrics as egui reads them: OS/2's typographic ones when the font asks
/// for them, else hhea's (`skrifa`'s rule); its capitals' height from OS/2 (else an
/// estimate). None for a face without them (or of no units per em).
pub fn vmetrics(bytes: &[u8], index: u32) -> Option<VMetrics> {
    let be16 = |at: usize| be16(bytes, at);
    let table = |tag: &[u8; 4]| table(bytes, index, tag);
    let units = be16(table(b"head")?.checked_add(18)?)? as f32;
    let hhea = table(b"hhea")?;
    let hhea = (be16(hhea.checked_add(4)?)? as i16, be16(hhea.checked_add(6)?)? as i16, be16(hhea.checked_add(8)?)? as i16);
    let os2 = table(b"OS/2");
    let typo = os2.and_then(|os2| Some((be16(os2.checked_add(62)?)?, (be16(os2.checked_add(68)?)? as i16, be16(os2.checked_add(70)?)? as i16, be16(os2.checked_add(72)?)? as i16))));
    let (ascent, descent, gap) = match typo {
        Some((selection, typo)) if selection & 0x80 != 0 => typo,
        _ if hhea.0 != 0 || hhea.1 != 0 => hhea,
        Some((_, typo)) => typo,
        None => return None,
    };
    // (sCapHeight is in OS/2 from its version 2.)
    let cap = os2.filter(|&os2| be16(os2).is_some_and(|version| version >= 2)).and_then(|os2| be16(os2.checked_add(88)?)).map(|c| c as i16).filter(|&c| c > 0);
    let em = |v: i16| v as f32 / units;
    (units > 0.0).then(|| VMetrics { ascent: em(ascent), descent: em(descent).abs(), gap: em(gap).max(0.0), cap: cap.map_or(em(ascent) * 0.7, em) })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A font file of one face whose table directory names `tables` (tag, offset), each table's
    /// bytes laid at its offset.
    fn font(tables: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        let mut bytes = vec![0, 1, 0, 0];
        bytes.extend((tables.len() as u16).to_be_bytes());
        bytes.extend([0u8; 6]);
        let mut at = 12 + 16 * tables.len();
        let mut data: Vec<u8> = Vec::new();
        for (tag, table) in tables {
            bytes.extend(*tag);
            bytes.extend([0u8; 4]);
            bytes.extend((at as u32).to_be_bytes());
            bytes.extend((table.len() as u32).to_be_bytes());
            at += table.len();
            data.extend(table);
        }
        bytes.extend(data);
        bytes
    }

    fn head(units: u16) -> Vec<u8> {
        let mut head = vec![0u8; 54];
        head[18..20].copy_from_slice(&units.to_be_bytes());
        head
    }

    fn hhea(ascent: i16, descent: i16, gap: i16) -> Vec<u8> {
        let mut hhea = vec![0u8; 36];
        hhea[4..6].copy_from_slice(&ascent.to_be_bytes());
        hhea[6..8].copy_from_slice(&descent.to_be_bytes());
        hhea[8..10].copy_from_slice(&gap.to_be_bytes());
        hhea
    }

    #[test]
    fn a_faces_metrics_are_read_from_its_tables() {
        let bytes = font(&[(b"head", head(1000)), (b"hhea", hhea(800, -200, 100))]);
        assert!(has_face(&bytes, 0));
        let metrics = vmetrics(&bytes, 0).unwrap();
        assert_eq!((metrics.ascent, metrics.descent, metrics.gap), (0.8, 0.2, 0.1));
        assert!((metrics.row() - 1.1).abs() < 1e-6);
        // No units per em: no metrics, and so it does not read.
        let bytes = font(&[(b"head", head(0)), (b"hhea", hhea(800, -200, 100))]);
        assert!(vmetrics(&bytes, 0).is_none());
        assert!(!reads(&bytes));
    }

    /// The interface's titles' face, a real one.
    const TITLES: &[u8] = include_bytes!("../../ta_ui/fonts/SofiaSans-Title.ttf");

    /// Which letters a face has, how wide words are in it and how high its capitals are: as they are drawn, or, without a
    /// drawing of them, by its tables.
    #[test]
    fn a_faces_letters_are_measured() {
        assert!(has_letters(TITLES, &['A', 'z', 'ß', 'Ї', 'д']) && has_letters(TITLES, &[]));
        // (Georgian, which it has not.)
        assert!(!has_letters(TITLES, &['A', 'ა']) && !has_letters(b"no font", &[]));
        let one = width(TITLES, "H").unwrap();
        assert!((0.2..0.8).contains(&one) && (width(TITLES, "HHH").unwrap() - 3.0 * one).abs() < 1e-3);
        assert!((width(TITLES, "HაH").unwrap() - 2.0 * one).abs() < 1e-3, "a letter it has not is no room");
        assert!(width(TITLES, "ა").is_none() && width(TITLES, "").is_none() && width(b"no font", "H").is_none());
        let high = capitals(TITLES).unwrap();
        assert!((0.55..0.85).contains(&high) && (high - vmetrics(TITLES, 0).unwrap().cap).abs() < 0.03, "{high}");
        let bare = font(&[(b"head", head(1000)), (b"hhea", hhea(800, -200, 100))]);
        assert_eq!(capitals(&bare), vmetrics(&bare, 0).map(|m| m.cap));
        assert!(capitals(b"no font").is_none());
    }

    /// A face's lines set anew are read back as they were set, its letters as they were.
    #[test]
    fn a_faces_lines_are_set_anew() {
        let set = with_lines(TITLES, 0.95, 0.31).unwrap();
        assert_eq!(set.len(), TITLES.len());
        let (was, is) = (vmetrics(TITLES, 0).unwrap(), vmetrics(&set, 0).unwrap());
        assert!((is.ascent - 0.95).abs() < 2e-3 && (is.descent - 0.31).abs() < 2e-3 && is.gap == 0.0 && (was.ascent, was.descent) != (is.ascent, is.descent), "{is:?}");
        assert!(reads(&set) && capitals(&set) == capitals(TITLES) && width(&set, "ABC") == width(TITLES, "ABC"));
        // (One of the two tables they may be read from is enough; without the units they are in, none can be.)
        assert!(with_lines(&font(&[(b"head", head(1000)), (b"hhea", hhea(800, -200, 100))]), 1.0, 0.25).is_some_and(|set| vmetrics(&set, 0).is_some_and(|m| (m.ascent, m.descent, m.gap) == (1.0, 0.25, 0.0))));
        assert!(with_lines(&font(&[(b"hhea", hhea(800, -200, 100))]), 1.0, 0.25).is_none() && with_lines(b"no font", 1.0, 0.25).is_none());
    }

    /// Cut-off, garbage and lying files are refused, never a panic (a theme's font is any file a
    /// mod names): every prefix of a font and of a collection, and offsets past the file's end.
    #[test]
    fn broken_font_files_do_not_read_and_never_panic() {
        let whole = font(&[(b"head", head(1000)), (b"hhea", hhea(800, -200, 100))]);
        let mut collection = b"ttcf".to_vec();
        collection.extend([0, 1, 0, 0]);
        collection.extend(1u32.to_be_bytes());
        collection.extend(16u32.to_be_bytes());
        collection.extend(&whole);
        assert!(reads(&whole));
        // (Its directory: the header and two records.)
        let directory = 12 + 16 * 2;
        for (file, start) in [(&whole, 0), (&collection, 16)] {
            for end in 0..file.len() {
                let cut = &file[..end];
                let _ = (has_face(cut, 0), vmetrics(cut, 0), has_face(cut, 3), vmetrics(cut, 3), reads(cut));
                let _ = (has_letters(cut, &['A']), width(cut, "A"), capitals(cut), with_lines(cut, 1.0, 0.2));
                if end < start + directory { assert!(!has_face(cut, 0) && !reads(cut), "a font cut at {end} of {} bytes", file.len()); }
            }
        }
        // A collection's header alone, or one whose face lies past its end.
        assert!(!has_face(b"ttcf\0\x01\0\0\0\0\0\x01", 0));
        let mut far = b"ttcf\0\x01\0\0\0\0\0\x01".to_vec();
        far.extend(u32::MAX.to_be_bytes());
        assert!(!has_face(&far, 0) && vmetrics(&far, 0).is_none());
        // A directory of more tables than the file holds, and plain garbage.
        let mut lying = whole.clone();
        lying[4..6].copy_from_slice(&u16::MAX.to_be_bytes());
        assert!(!has_face(&lying, 0));
        assert!(!reads(&[0xffu8; 64]) && !reads(b"") && !reads(b"OTTO"));
    }
}
