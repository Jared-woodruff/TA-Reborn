//! MPEG-1 video (ISO/IEC 11172-2) and the packs it is carried in (11172-1), as Supreme Commander's films (`.sfd`) are:
//! [`video`] takes the video out of its packs, [`Decoder`] gives its pictures one after another, in the order they are
//! shown. Written from the standard, whose patents have run out. Nothing in a stream may make it panic or run away: what is broken in a slice is left
//! as it was in the picture before, a picture that needs one that is not there is passed over.
//!
//! A picture is cut into macroblocks of 16 by 16 dots: four blocks of 8 by 8 of its brightness, one each of its two
//! colours at half the size. An I picture stands alone; a P picture's macroblocks are taken from the reference before it,
//! each moved by a vector in half dots, and what is left is added; a B picture's from the references before and after it,
//! or from both, halfway. Each block is 64 waves (a discrete cosine transform), their strengths written in a zigzag as
//! runs of zeros and a level, most often in few bits.

use std::borrow::Cow;
use std::sync::OnceLock;

/// The largest picture read, dots a side: a header that says more is a broken one.
const MOST: usize = 4096;

// ---- The packs -------------------------------------------------------------------------------

/// The first video stream of `file`, taken out of its packs and packets; `file` itself where it is bare video. `None` where
/// it holds none.
pub fn video(file: &[u8]) -> Option<Cow<'_, [u8]>> {
    match file.get(..4)? {
        [0, 0, 1, 0xB3] => return Some(Cow::Borrowed(file)),
        [0, 0, 1, 0xBA] => {}
        _ => return None,
    }
    let mut out = Vec::with_capacity(file.len());
    let (mut at, mut stream) = (0, None);
    while let Some(code) = start_code(file, at) {
        at = code + 4;
        match file[code + 3] {
            // A pack's own header: eight bytes, and no length.
            0xBA => at += 8,
            0xB9 => break,
            id @ 0xBB.. => {
                let Some(&[high, low]) = file.get(at..at + 2) else { break };
                let body = at + 2;
                let end = (body + usize::from(u16::from_be_bytes([high, low]))).min(file.len());
                if (0xE0..=0xEF).contains(&id) && *stream.get_or_insert(id) == id {
                    out.extend_from_slice(payload(&file[body..end]));
                }
                at = end;
            }
            _ => {}
        }
    }
    (!out.is_empty()).then_some(Cow::Owned(out))
}

/// What a packet carries, its own header (stuffing, the buffer's size, its times) left out.
fn payload(packet: &[u8]) -> &[u8] {
    let mut at = packet.iter().take(16).take_while(|&&b| b == 0xFF).count();
    if packet.get(at).is_some_and(|b| b >> 6 == 1) { at += 2; }
    at += match packet.get(at).map(|b| b >> 4) {
        Some(2) => 5,
        Some(3) => 10,
        _ => 1,
    };
    packet.get(at..).unwrap_or_default()
}

/// Where the next start code (0, 0, 1 and a byte of its own) at `from` or after it is.
fn start_code(data: &[u8], from: usize) -> Option<usize> {
    let mut at = from;
    while at + 4 <= data.len() {
        match data[at + 2] {
            0 => at += 1,
            1 if data[at] == 0 && data[at + 1] == 0 => return Some(at),
            _ => at += 3,
        }
    }
    None
}

// ---- Bits ------------------------------------------------------------------------------------

/// A stream read bit by bit; past its end there are zeros.
struct Bits<'a> {
    data: &'a [u8],
    /// The next bit.
    at: usize,
}

impl Bits<'_> {
    /// The next 32 bits, left where they are.
    fn ahead(&self) -> u32 {
        let (byte, bit) = (self.at / 8, self.at % 8);
        let word = match self.data.get(byte..byte + 8) {
            Some(bytes) => u64::from_be_bytes(bytes.try_into().unwrap_or_default()),
            None => {
                let mut last = [0u8; 8];
                let left = self.data.get(byte..).unwrap_or_default();
                last[..left.len()].copy_from_slice(left);
                u64::from_be_bytes(last)
            }
        };
        (word << bit >> 32) as u32
    }

    fn take(&mut self, n: u32) -> u32 {
        if n == 0 { return 0; }
        let bits = self.ahead() >> (32 - n);
        self.at += n as usize;
        bits
    }

    fn over(&self) -> bool { self.at > self.data.len() * 8 }
}

/// A code of varying length, by the bits ahead: what it says, and how long it is (0: no such code).
struct Codes {
    bits: u32,
    table: Vec<(u16, u8)>,
}

impl Codes {
    /// The codes given: each one's bits, its length and what it says.
    fn new(codes: impl Iterator<Item = (u32, u32, u16)> + Clone) -> Codes {
        let bits = codes.clone().map(|(_, length, _)| length).max().unwrap_or(1);
        let mut table = vec![(0, 0); 1 << bits];
        for (code, length, says) in codes {
            let rest = bits - length;
            table[(code << rest) as usize..((code + 1) << rest) as usize].fill((says, length as u8));
        }
        Codes { bits, table }
    }

    fn read(&self, bits: &mut Bits) -> Option<u16> {
        let (says, length) = self.table[(bits.ahead() >> (32 - self.bits)) as usize];
        bits.at += usize::from(length);
        (length > 0).then_some(says)
    }
}

/// What a macroblock's type says of it.
const QUANT: u16 = 1;
const FORWARD: u16 = 2;
const BACKWARD: u16 = 4;
const PATTERN: u16 = 8;
const INTRA: u16 = 16;

const STUFFING: u16 = 34;
const ESCAPE: u16 = 35;
/// A block's end, and a level written out, among what the levels' codes say (else: the run in the upper byte, the level
/// in the lower).
const END: u16 = 0xFFFF;
const WRITTEN: u16 = 0xFFFE;

/// The standard's tables of codes (its annex B).
struct Tables {
    /// How far on the next macroblock is.
    step: Codes,
    /// A macroblock's type in I, P and B pictures.
    kinds: [Codes; 3],
    /// Which of its six blocks are there.
    pattern: Codes,
    /// How far a vector is from the last.
    motion: Codes,
    /// How many bits the difference of a block's mean from the last's has: brightness, colour.
    mean: [Codes; 2],
    levels: Codes,
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        const STEP: [(u32, u32); 33] = [
            (1, 1), (3, 3), (2, 3), (3, 4), (2, 4), (3, 5), (2, 5), (7, 7), (6, 7), (11, 8), (10, 8), (9, 8), (8, 8), (7, 8), (6, 8), (23, 10), (22, 10),
            (21, 10), (20, 10), (19, 10), (18, 10), (35, 11), (34, 11), (33, 11), (32, 11), (31, 11), (30, 11), (29, 11), (28, 11), (27, 11), (26, 11), (25, 11), (24, 11),
        ];
        const BOTH: u16 = FORWARD | BACKWARD;
        const I: &[(u32, u32, u16)] = &[(1, 1, INTRA), (1, 2, INTRA | QUANT)];
        const P: &[(u32, u32, u16)] = &[
            (1, 1, FORWARD | PATTERN), (1, 2, PATTERN), (1, 3, FORWARD), (3, 5, INTRA), (2, 5, QUANT | FORWARD | PATTERN), (1, 5, QUANT | PATTERN), (1, 6, INTRA | QUANT),
        ];
        const B: &[(u32, u32, u16)] = &[
            (2, 2, BOTH), (3, 2, BOTH | PATTERN), (2, 3, BACKWARD), (3, 3, BACKWARD | PATTERN), (2, 4, FORWARD), (3, 4, FORWARD | PATTERN), (3, 5, INTRA),
            (2, 5, QUANT | BOTH | PATTERN), (3, 6, QUANT | FORWARD | PATTERN), (2, 6, QUANT | BACKWARD | PATTERN), (1, 6, INTRA | QUANT),
        ];
        // (By the pattern, from 1.)
        const PATTERNS: [(u32, u32); 63] = [
            (11, 5), (9, 5), (13, 6), (13, 4), (23, 7), (19, 7), (31, 8), (12, 4), (22, 7), (18, 7), (30, 8), (19, 5), (27, 8), (23, 8), (19, 8), (11, 4),
            (21, 7), (17, 7), (29, 8), (17, 5), (25, 8), (21, 8), (17, 8), (15, 6), (15, 8), (13, 8), (3, 9), (15, 5), (11, 8), (7, 8), (7, 9), (10, 4),
            (20, 7), (16, 7), (28, 8), (14, 6), (14, 8), (12, 8), (2, 9), (16, 5), (24, 8), (20, 8), (16, 8), (14, 5), (10, 8), (6, 8), (6, 9), (18, 5),
            (26, 8), (22, 8), (18, 8), (13, 5), (9, 8), (5, 8), (5, 9), (12, 5), (8, 8), (4, 8), (4, 9), (7, 3), (10, 5), (8, 5), (12, 6),
        ];
        const MOTION: [(u32, u32); 17] = [
            (1, 1), (1, 2), (1, 3), (1, 4), (3, 6), (5, 7), (4, 7), (3, 7), (11, 9), (10, 9), (9, 9), (17, 10), (16, 10), (15, 10), (14, 10), (13, 10), (12, 10),
        ];
        const BRIGHT: [(u32, u32); 9] = [(4, 3), (0, 2), (1, 2), (5, 3), (6, 3), (14, 4), (30, 5), (62, 6), (126, 7)];
        const COLOUR: [(u32, u32); 9] = [(0, 2), (1, 2), (2, 2), (6, 3), (14, 4), (30, 5), (62, 6), (126, 7), (254, 8)];
        // By the run of zeros before it, each level from 1 up.
        const LEVELS: [&[(u32, u32)]; 32] = [
            &[
                (3, 2), (4, 4), (5, 5), (6, 7), (38, 8), (33, 8), (10, 10), (29, 12), (24, 12), (19, 12), (16, 12), (26, 13), (25, 13), (24, 13), (23, 13), (31, 14), (30, 14),
                (29, 14), (28, 14), (27, 14), (26, 14), (25, 14), (24, 14), (23, 14), (22, 14), (21, 14), (20, 14), (19, 14), (18, 14), (17, 14), (16, 14), (24, 15), (23, 15),
                (22, 15), (21, 15), (20, 15), (19, 15), (18, 15), (17, 15), (16, 15),
            ],
            &[(3, 3), (6, 6), (37, 8), (12, 10), (27, 12), (22, 13), (21, 13), (31, 15), (30, 15), (29, 15), (28, 15), (27, 15), (26, 15), (25, 15), (19, 16), (18, 16), (17, 16), (16, 16)],
            &[(5, 4), (4, 7), (11, 10), (20, 12), (20, 13)],
            &[(7, 5), (36, 8), (28, 12), (19, 13)],
            &[(6, 5), (15, 10), (18, 12)],
            &[(7, 6), (9, 10), (18, 13)],
            &[(5, 6), (30, 12), (20, 16)],
            &[(4, 6), (21, 12)],
            &[(7, 7), (17, 12)],
            &[(5, 7), (17, 13)],
            &[(39, 8), (16, 13)],
            &[(35, 8), (26, 16)],
            &[(34, 8), (25, 16)],
            &[(32, 8), (24, 16)],
            &[(14, 10), (23, 16)],
            &[(13, 10), (22, 16)],
            &[(8, 10), (21, 16)],
            &[(31, 12)], &[(26, 12)], &[(25, 12)], &[(23, 12)], &[(22, 12)], &[(31, 13)], &[(30, 13)], &[(29, 13)], &[(28, 13)], &[(27, 13)],
            &[(31, 16)], &[(30, 16)], &[(29, 16)], &[(28, 16)], &[(27, 16)],
        ];
        let numbered = |codes: &'static [(u32, u32)], from: u16| codes.iter().zip(from..).map(|(&(code, length), says)| (code, length, says));
        let levels = LEVELS.iter().zip(0u16..).flat_map(|(levels, run)| levels.iter().zip(1u16..).map(move |(&(code, length), level)| (code, length, run << 8 | level)));
        Tables {
            step: Codes::new(numbered(&STEP, 1).chain([(15, 11, STUFFING), (8, 11, ESCAPE)])),
            kinds: [I, P, B].map(|kinds| Codes::new(kinds.iter().copied())),
            pattern: Codes::new(numbered(&PATTERNS, 1)),
            motion: Codes::new(numbered(&MOTION, 0)),
            mean: [&BRIGHT, &COLOUR].map(|codes| Codes::new(numbered(codes, 0))),
            levels: Codes::new(levels.chain([(1, 6, WRITTEN), (2, 2, END)])),
        }
    })
}

/// Where each strength of a block is, in the order they are written.
const ZIGZAG: [u8; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28,
    35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// How coarsely each wave is kept where a stream does not say: an I block's; any other's are all 16.
const COARSE: [u8; 64] = [
    8, 16, 19, 22, 26, 27, 29, 34, 16, 16, 22, 24, 27, 29, 34, 37, 19, 22, 26, 27, 29, 34, 34, 38, 22, 22, 26, 27, 29, 34, 37, 40,
    22, 26, 27, 29, 32, 35, 40, 48, 26, 27, 29, 32, 35, 40, 48, 58, 26, 27, 29, 34, 38, 46, 56, 69, 27, 29, 35, 38, 46, 56, 69, 83,
];

// ---- Pictures --------------------------------------------------------------------------------

/// A picture: its brightness at its own size, its two colours at half of it, each rows of whole macroblocks.
#[derive(Clone, Default)]
pub struct Frame {
    /// The picture's size, dots.
    pub width: usize,
    pub height: usize,
    /// Brightness, blue and red.
    planes: [Vec<u8>; 3],
    /// How long the rows of the brightness are; the colours' are half as long.
    stride: usize,
}

impl Frame {
    fn new(width: usize, height: usize) -> Frame {
        let (stride, rows) = (width.next_multiple_of(16), height.next_multiple_of(16));
        // (Black.)
        Frame { width, height, planes: [vec![16; stride * rows], vec![128; stride * rows / 4], vec![128; stride * rows / 4]], stride }
    }

    /// The picture's dots into `out`, row after row, `width` times `height` of them, each as `dot` makes it of its red, green
    /// and blue.
    pub fn paint<T>(&self, out: &mut [T], dot: impl Fn([u8; 3]) -> T) {
        let [bright, blue, red] = &self.planes;
        let (width, half) = (self.width, self.stride / 2);
        let rows = blue.len() / half.max(1);
        // (Everything in sixteen bits, a row at a time in loops of one step each: so the processor takes eight dots or
        // sixteen at once.)
        let mut down = [vec![0i16; half + 2], vec![0i16; half + 2]];
        let mut along = [vec![0i16; self.stride], vec![0i16; self.stride]];
        let mut lit = vec![0i16; width];
        let mut made = [vec![0u8; width], vec![0u8; width], vec![0u8; width]];
        for (y, line) in out.chunks_exact_mut(width.max(1)).take(self.height).enumerate() {
            // The colours lie amid each four dots: a dot has nine parts of its own, three of each of those beside it and
            // one of that across. First down, each colour as it stands on this row (four times over), the ends once more
            // past them; then along it.
            let own = y / 2;
            let other = if y % 2 == 0 { own.saturating_sub(1) } else { (own + 1).min(rows - 1) };
            for ((plane, down), along) in [blue, red].into_iter().zip(&mut down).zip(&mut along) {
                let (own, other) = (&plane[own * half..][..half], &plane[other * half..][..half]);
                for ((to, &own), &other) in down[1..=half].iter_mut().zip(own).zip(other) { *to = 3 * i16::from(own) + i16::from(other); }
                (down[0], down[half + 1]) = (down[1], down[half]);
                for ((pair, own), sides) in along.chunks_exact_mut(2).zip(&down[1..=half]).zip(down.windows(3)) {
                    // (128 times over, for `part`.)
                    (pair[0], pair[1]) = ((((3 * own + sides[0] + 8) >> 4) - 128) << 7, (((3 * own + sides[2] + 8) >> 4) - 128) << 7);
                }
            }
            for (to, &light) in lit.iter_mut().zip(&bright[y * self.stride..]) { *to = part((i16::from(light) - 16) << 6, 19_077) + 8; }
            let ([to_red, to_green, to_blue], [blue, red]) = (&mut made, [&along[0], &along[1]]);
            for ((to, &light), &red) in to_red.iter_mut().zip(&lit).zip(red) { *to = byte(light + part(red, 13_074)); }
            for (((to, &light), &blue), &red) in to_green.iter_mut().zip(&lit).zip(blue).zip(red) { *to = byte(light - part(blue, 3_209) - part(red, 6_660)); }
            for ((to, &light), &blue) in to_blue.iter_mut().zip(&lit).zip(blue) { *to = byte(light + part(blue, 16_525)); }
            for (((to, &red), &green), &blue) in line.iter_mut().zip(to_red.iter()).zip(to_green.iter()).zip(to_blue.iter()) { *to = dot([red, green, blue]); }
        }
    }

    /// Its brightness's rows and its two colours' as they are kept, and how long those of the brightness are.
    pub fn planes(&self) -> (&[Vec<u8>; 3], usize) { (&self.planes, self.stride) }
}

/// So many 65,536ths of `of`.
#[inline(always)]
fn part(of: i16, share: i16) -> i16 { ((i32::from(of) * i32::from(share)) >> 16) as i16 }

/// Sixteenths of a level as a whole one.
#[inline(always)]
fn byte(level: i16) -> u8 { (level >> 4).clamp(0, 255) as u8 }

/// What a stream says of its pictures before the first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Header {
    pub width: usize,
    pub height: usize,
    /// Pictures a second.
    pub rate: f64,
}

/// How the picture being read is coded.
#[derive(Clone, Copy, Default)]
struct Coding {
    /// 0: I, 1: P, 2: B.
    kind: usize,
    /// Its vectors: whether in whole dots, and how many bits finer they are written.
    whole: [bool; 2],
    finer: [u32; 2],
}

/// A macroblock's vectors into the references before and after it, in half dots (down, across); and which it is taken from.
#[derive(Clone, Copy, Default)]
struct Motion {
    vectors: [[i32; 2]; 2],
    from: [bool; 2],
}

/// A stream's pictures, one after another in the order they are shown.
pub struct Decoder<D> {
    data: D,
    at: usize,
    header: Header,
    coarse: [[u8; 64]; 2],
    /// The two references, the older first, and the picture being read.
    frames: [Frame; 3],
    /// How many references have been read since the start: with fewer than a picture needs, it is passed over.
    references: usize,
    /// Whether the newer reference is still to be shown.
    waiting: bool,
    block: [f32; 64],
}

impl<D: AsRef<[u8]>> Decoder<D> {
    /// The pictures of the video `data`. `None` where it does not begin as one, or its pictures are too large.
    pub fn new(data: D) -> Option<Decoder<D>> {
        let bytes = data.as_ref();
        let at = (0..).scan(0, |from, _| { let code = start_code(bytes, *from)?; *from = code + 4; Some(code) }).find(|&code| bytes[code + 3] == 0xB3)?;
        let mut coarse = [COARSE, [16; 64]];
        let header = sequence(&bytes[at + 4..], &mut coarse)?;
        let frame = Frame::new(header.width, header.height);
        Some(Decoder { data, at, header, coarse, frames: [frame.clone(), frame.clone(), frame], references: 0, waiting: false, block: [0.0; 64] })
    }

    pub fn header(&self) -> Header { self.header }

    /// Begins again with the first picture.
    pub fn rewind(&mut self) { (self.at, self.references, self.waiting) = (0, 0, false); }

    /// The next picture; `None` at the end.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<&Frame> {
        loop {
            let data = self.data.as_ref();
            let Some(code) = start_code(data, self.at) else {
                // (The last reference is shown at the very end.)
                return std::mem::take(&mut self.waiting).then_some(&self.frames[1]);
            };
            self.at = code + 4;
            match data[code + 3] {
                0xB3 => {
                    if let Some(header) = sequence(&data[code + 4..], &mut self.coarse) && (header.width, header.height) != (self.header.width, self.header.height) {
                        // (Another size in the same stream: the films have none. Its end.)
                        self.at = data.len();
                    }
                }
                0x00 => {
                    let mut bits = Bits { data: &data[code + 4..], at: 10 };
                    let kind = bits.take(3) as usize;
                    bits.take(16);
                    let mut coding = Coding { kind: kind.wrapping_sub(1), ..Coding::default() };
                    for side in 0..coding.kind.min(2) {
                        coding.whole[side] = bits.take(1) == 1;
                        coding.finer[side] = bits.take(3).max(1) - 1;
                    }
                    if coding.kind > 2 || self.references < coding.kind { continue; }
                    self.picture(coding);
                    if coding.kind == 2 { return Some(&self.frames[2]); }
                    // A reference: the one before it is shown now, itself when the next one comes.
                    self.frames.rotate_left(1);
                    self.references += 1;
                    if std::mem::replace(&mut self.waiting, true) { return Some(&self.frames[0]); }
                }
                _ => {}
            }
        }
    }

    /// Reads the slices of the picture at hand into the last frame.
    fn picture(&mut self, coding: Coding) {
        let mut frame = std::mem::take(&mut self.frames[2]);
        // (What a broken slice leaves out is as in the picture before.)
        if self.references > 0 { for (to, from) in frame.planes.iter_mut().zip(&self.frames[1].planes) { to.copy_from_slice(from); } }
        let data = self.data.as_ref();
        while let Some(code) = start_code(data, self.at) {
            let row = usize::from(data[code + 3]);
            if row == 0 || row > 0xAF {
                // (Extensions and what users write are no slices, and no end of them either.)
                if matches!(row, 0xB2 | 0xB5) { self.at = code + 4; continue; }
                break;
            }
            self.at = code + 4;
            let bits = Bits { data: &data[code + 4..], at: 0 };
            let mut slice = Slice { bits, coding, coarse: &self.coarse, references: [&self.frames[0], &self.frames[1]], frame: &mut frame, block: &mut self.block };
            slice.read(row - 1);
        }
        self.frames[2] = frame;
    }
}

/// A sequence's header, and the coarseness it says.
fn sequence(data: &[u8], coarse: &mut [[u8; 64]; 2]) -> Option<Header> {
    const RATES: [f64; 8] = [24000.0 / 1001.0, 24.0, 25.0, 30000.0 / 1001.0, 30.0, 50.0, 60000.0 / 1001.0, 60.0];
    let mut bits = Bits { data, at: 0 };
    let (width, height) = (bits.take(12) as usize, bits.take(12) as usize);
    bits.take(4);
    let rate = *RATES.get((bits.take(4) as usize).wrapping_sub(1))?;
    bits.take(30);
    if !(1..=MOST).contains(&width) || !(1..=MOST).contains(&height) { return None; }
    let mut said = [COARSE, [16; 64]];
    for table in &mut said {
        if bits.take(1) == 1 { for &at in &ZIGZAG { table[usize::from(at)] = bits.take(8).max(1) as u8; } }
    }
    if bits.over() { return None; }
    *coarse = said;
    Some(Header { width, height, rate })
}

// ---- Slices ----------------------------------------------------------------------------------

struct Slice<'a> {
    bits: Bits<'a>,
    coding: Coding,
    coarse: &'a [[u8; 64]; 2],
    /// Before the picture and after it, for a B picture; the newer is a P picture's.
    references: [&'a Frame; 2],
    frame: &'a mut Frame,
    block: &'a mut [f32; 64],
}

impl Slice<'_> {
    /// Reads the slice that begins on the macroblocks' row `row`; as far as it reads.
    fn read(&mut self, row: usize) -> Option<()> {
        let tables = tables();
        let across = self.frame.stride / 16;
        let count = across * (self.frame.planes[0].len() / self.frame.stride / 16);
        let mut scale = self.bits.take(5) as i32;
        while self.bits.take(1) == 1 { self.bits.take(8); if self.bits.over() { return None; } }
        // The macroblock before the first.
        let mut at = (row * across).wrapping_sub(1);
        let mut first = true;
        let mut means = [128i32; 3];
        let mut motion = Motion::default();
        loop {
            let mut step = 0;
            loop {
                match tables.step.read(&mut self.bits)? {
                    STUFFING => {}
                    ESCAPE => step += 33,
                    on => { step += usize::from(on); break; }
                }
                if self.bits.over() || step > count { return None; }
            }
            // Those passed over: a P picture's as they were, a B picture's moved as the last was.
            if !first && step > 1 {
                means = [128; 3];
                if self.coding.kind != 2 { motion = Motion { from: [true, false], ..Motion::default() }; }
                for skipped in at + 1..(at + step).min(count) { self.predict(skipped % across, skipped / across, &motion); }
            }
            at = at.wrapping_add(step);
            first = false;
            if at >= count { return None; }
            let (x, y) = (at % across, at / across);
            let kind = tables.kinds[self.coding.kind].read(&mut self.bits)?;
            if kind & QUANT != 0 { scale = self.bits.take(5) as i32; }
            if scale == 0 { return None; }
            if kind & INTRA != 0 {
                motion = Motion::default();
                for part in 0..6 { self.intra(part, scale, &mut means)?; self.put(part, x, y, false); }
            } else {
                means = [128; 3];
                if self.coding.kind == 1 && kind & FORWARD == 0 {
                    motion = Motion { from: [true, false], ..Motion::default() };
                } else {
                    for (side, says) in [FORWARD, BACKWARD].into_iter().enumerate() {
                        motion.from[side] = kind & says != 0;
                        if motion.from[side] {
                            for axis in [1, 0] { motion.vectors[side][axis] = self.vector(motion.vectors[side][axis], self.coding.finer[side])?; }
                        }
                    }
                }
                let pattern = if kind & PATTERN != 0 { tables.pattern.read(&mut self.bits)? } else { 0 };
                self.predict(x, y, &motion);
                for part in 0..6 {
                    if pattern & (32 >> part) != 0 { self.rest(scale)?; self.put(part, x, y, true); }
                }
            }
            // (A slice ends where a start code follows: at least 23 zeros.)
            if self.bits.ahead() >> 9 == 0 || self.bits.over() { return Some(()); }
        }
    }

    /// The next number of a vector, that before it `last`.
    fn vector(&mut self, last: i32, finer: u32) -> Option<i32> {
        let code = i32::from(tables().motion.read(&mut self.bits)?);
        if code == 0 { return Some(last); }
        let back = self.bits.take(1) == 1;
        let by = ((code - 1) << finer) + self.bits.take(finer) as i32 + 1;
        // (It wraps round at the end of what it can be.)
        let half = 16 << finer;
        let to = last + if back { -by } else { by };
        Some(if to < -half { to + 2 * half } else if to >= half { to - 2 * half } else { to })
    }

    /// A block that stands alone: its mean, by the last one's of its plane, then its waves.
    fn intra(&mut self, part: usize, scale: i32, means: &mut [i32; 3]) -> Option<()> {
        let plane = part.saturating_sub(3);
        let size = u32::from(tables().mean[plane.min(1)].read(&mut self.bits)?);
        if size > 0 {
            let by = self.bits.take(size) as i32;
            means[plane] += if by >> (size - 1) == 0 { by - (1 << size) + 1 } else { by };
        }
        self.block.fill(0.0);
        self.block[0] = (means[plane] * 8) as f32;
        self.waves(1, |level, coarse| 2 * level * scale * coarse / 16, 0)
    }

    /// A block that is added to what is there.
    fn rest(&mut self, scale: i32) -> Option<()> {
        self.block.fill(0.0);
        self.waves(0, |level, coarse| (2 * level + level.signum()) * scale * coarse / 16, 1)
    }

    /// A block's waves from the `from`th on, each level made its strength by `strength`.
    fn waves(&mut self, from: usize, strength: impl Fn(i32, i32) -> i32, table: usize) -> Option<()> {
        let levels = &tables().levels;
        let coarse = &self.coarse[table];
        let mut at = from;
        loop {
            let ahead = self.bits.ahead();
            // (A block's first wave cannot be its end: a single bit says level 1 there.)
            let (says, length) = if at == 0 && ahead >> 31 == 1 { (1, 1) } else { levels.table[(ahead >> (32 - levels.bits)) as usize] };
            let (run, level, length) = match says {
                _ if length == 0 => return None,
                END => { self.bits.at += usize::from(length); return Some(()); }
                WRITTEN => {
                    let run = (ahead >> 20) as usize & 63;
                    match (ahead >> 12) as u8 {
                        0 => (run, (ahead >> 4) as i32 & 255, 28),
                        128 => (run, ((ahead >> 4) as i32 & 255) - 256, 28),
                        level => (run, i32::from(level as i8), 20),
                    }
                }
                says => {
                    let level = i32::from(says & 255);
                    let back = ahead >> (31 - u32::from(length)) & 1 == 1;
                    (usize::from(says >> 8), if back { -level } else { level }, usize::from(length) + 1)
                }
            };
            self.bits.at += length;
            at += run;
            let &place = ZIGZAG.get(at)?;
            let mut value = strength(level, i32::from(coarse[usize::from(place)]));
            // (Never even: so no error of rounding grows from picture to picture.)
            if value & 1 == 0 { value -= value.signum(); }
            self.block[usize::from(place)] = value.clamp(-2048, 2047) as f32;
            at += 1;
        }
    }

    /// The block at hand as dots, in its place as the `part`th of macroblock (`x`, `y`): over what is there, or `added`.
    fn put(&mut self, part: usize, x: usize, y: usize, added: bool) {
        dots(self.block);
        let (plane, stride, left, top) = match part {
            0..4 => (0, self.frame.stride, x * 16 + part % 2 * 8, y * 16 + part / 2 * 8),
            _ => (part - 3, self.frame.stride / 2, x * 8, y * 8),
        };
        for (row, line) in self.block.chunks_exact(8).enumerate() {
            let Some(to) = self.frame.planes[plane].get_mut((top + row) * stride + left..).and_then(|rest| rest.get_mut(..8)) else { return };
            for (to, &dot) in to.iter_mut().zip(line) {
                let under = if added { f32::from(*to) } else { 0.0 };
                *to = (under + dot.round_ties_even()).clamp(0.0, 255.0) as u8;
            }
        }
    }

    /// Macroblock (`x`, `y`) taken from the references as `motion` says.
    fn predict(&mut self, x: usize, y: usize, motion: &Motion) {
        // (A P picture's one reference is the newer.)
        let of = |side: usize| if self.coding.kind == 1 { self.references[1] } else { self.references[side] };
        let mut second = false;
        for side in 0..2 {
            if !motion.from[side] { continue; }
            let [down, right] = motion.vectors[side].map(|v| if self.coding.whole[side] { v * 2 } else { v });
            let from = of(side);
            for plane in 0..3 {
                // (A colour's vector is half as long, cut short towards nought.)
                let (size, stride, [down, right]) = if plane == 0 { (16, from.stride, [down, right]) } else { (8, from.stride / 2, [down / 2, right / 2]) };
                copy(&mut self.frame.planes[plane], &from.planes[plane], stride, size, (x * size, y * size), (right, down), second);
            }
            second = true;
        }
    }
}

/// A square of `size` dots at `to` of one plane, taken from another `by` half dots away; `mixed`: halfway between that and
/// what is there. What a vector reaches for past the edge is the edge's.
fn copy(plane: &mut [u8], from: &[u8], stride: usize, size: usize, to: (usize, usize), by: (i32, i32), mixed: bool) {
    let rows = plane.len() / stride;
    let (x, y) = (to.0 as i32 + (by.0 >> 1), to.1 as i32 + (by.1 >> 1));
    let (half_x, half_y) = (by.0 & 1 == 1, by.1 & 1 == 1);
    let mut held = [0u8; 17 * 17];
    // (The square and the row and column past it, where they are needed.)
    let need = size as i32 + 1;
    let (source, wide) = if x >= 0 && y >= 0 && x + need <= stride as i32 && y + need <= rows as i32 {
        (&from[y as usize * stride + x as usize..], stride)
    } else {
        for (j, row) in held.chunks_exact_mut(17).take(need as usize).enumerate() {
            let line = (y + j as i32).clamp(0, rows as i32 - 1) as usize * stride;
            for (i, dot) in row.iter_mut().take(need as usize).enumerate() { *dot = from[line + (x + i as i32).clamp(0, stride as i32 - 1) as usize]; }
        }
        (&held[..], 17)
    };
    for j in 0..size {
        let line = &mut plane[(to.1 + j) * stride + to.0..][..size];
        let (upper, lower) = (&source[j * wide..], &source[(j + 1) * wide..]);
        let mut made = [0u8; 16];
        let made = &mut made[..size];
        match (half_x, half_y) {
            (false, false) => made.copy_from_slice(&upper[..size]),
            (true, false) => for ((to, &a), &b) in made.iter_mut().zip(&upper[..size]).zip(&upper[1..size + 1]) { *to = ((u16::from(a) + u16::from(b) + 1) >> 1) as u8; },
            (false, true) => for ((to, &a), &b) in made.iter_mut().zip(&upper[..size]).zip(&lower[..size]) { *to = ((u16::from(a) + u16::from(b) + 1) >> 1) as u8; },
            (true, true) => for (i, to) in made.iter_mut().enumerate() {
                *to = ((u16::from(upper[i]) + u16::from(upper[i + 1]) + u16::from(lower[i]) + u16::from(lower[i + 1]) + 2) >> 2) as u8;
            },
        }
        if mixed {
            for (to, &a) in line.iter_mut().zip(&*made) { *to = ((u16::from(*to) + u16::from(a) + 1) >> 1) as u8; }
        } else {
            line.copy_from_slice(made);
        }
    }
}

/// A block's waves made its dots (the inverse cosine transform): down its columns, all eight at once, then across.
fn dots(block: &mut [f32; 64]) {
    // (A mean alone: the same everywhere.)
    if block[1..].iter().all(|&v| v == 0.0) { let mean = block[0] / 8.0; return block.fill(mean); }
    for _ in 0..2 {
        // cos(k pi / 16) / 2, k from 1 to 7.
        const C1: f32 = 0.490_392_64;
        const C2: f32 = 0.461_939_77;
        const C3: f32 = 0.415_734_8;
        const C4: f32 = 0.353_553_4;
        const C5: f32 = 0.277_785_12;
        const C6: f32 = 0.191_341_72;
        const C7: f32 = 0.097_545_16;
        let rows: [[f32; 8]; 8] = std::array::from_fn(|r| std::array::from_fn(|c| block[r * 8 + c]));
        for c in 0..8 {
            let v: [f32; 8] = std::array::from_fn(|r| rows[r][c]);
            let (a, b) = ((v[0] + v[4]) * C4, (v[0] - v[4]) * C4);
            let (d, e) = (v[2] * C2 + v[6] * C6, v[2] * C6 - v[6] * C2);
            let even = [a + d, b + e, b - e, a - d];
            let odd = [
                v[1] * C1 + v[3] * C3 + v[5] * C5 + v[7] * C7,
                v[1] * C3 - v[3] * C7 - v[5] * C1 - v[7] * C5,
                v[1] * C5 - v[3] * C1 + v[5] * C7 + v[7] * C3,
                v[1] * C7 - v[3] * C5 + v[5] * C3 - v[7] * C1,
            ];
            // (Turned over: the second time puts it back.)
            for k in 0..4 {
                block[c * 8 + k] = even[k] + odd[k];
                block[c * 8 + 7 - k] = even[k] - odd[k];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small film of our own: a disc going round over a slope of colours, 20 pictures of 48 by 32 dots ([`drawn`]), I, P and
    /// B pictures among them. Made from those by `ffmpeg -f rawvideo -pix_fmt yuv444p -s 48x32 -r 25 -i drawn.yuv -pix_fmt
    /// yuv420p -c:v mpeg1video -q:v 2 -g 9 -bf 2 -f mpeg1video disc.m1v`.
    const DISC: &[u8] = include_bytes!("../tests/data/disc.m1v");
    const SIZE: (usize, usize) = (48, 32);
    const PICTURES: usize = 20;

    /// The brightness and the two colours of dot (`x`, `y`) of the film's picture `n`.
    fn drawn(n: usize, x: usize, y: usize) -> [u8; 3] {
        let turn = n as f32 * std::f32::consts::TAU / PICTURES as f32;
        let (dx, dy) = (x as f32 - 24.0 - 12.0 * turn.cos(), y as f32 - 16.0 - 7.0 * turn.sin());
        // (No dot lies on its edge itself, to fall in or out by a rounding.)
        if dx * dx + dy * dy < 36.5 { [210, 90, 170] } else { [(40 + x * 2) as u8, (110 + y) as u8, (150 - x / 2) as u8] }
    }

    /// How far apart two pictures' brightness is, in decibels (the more the nearer).
    fn likeness(frame: &Frame, n: usize) -> f64 {
        let (planes, stride) = frame.planes();
        let mut sum = 0.0;
        for y in 0..SIZE.1 { for x in 0..SIZE.0 { sum += (f64::from(planes[0][y * stride + x]) - f64::from(drawn(n, x, y)[0])).powi(2); } }
        10.0 * (255.0f64.powi(2) * (SIZE.0 * SIZE.1) as f64 / sum.max(1e-9)).log10()
    }

    /// `video` as a film carries it: in packs, with a header of the whole and packets of other streams between its own.
    fn packed(video: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        for (k, part) in video.chunks(700).enumerate() {
            out.extend([0, 0, 1, 0xBA, 0x21, 0, 1, 0, 1, 0x80, 0, 1]);
            if k == 0 { out.extend([0, 0, 1, 0xBB, 0, 6, 0x80, 0, 1, 4, 0x21, 0xFF]); }
            // (Sound, its bytes much like a start code; it is no video's.)
            out.extend([0, 0, 1, 0xC0, 0, 9, 0x0F, 0, 0, 1, 0xB3, 0, 0, 1, 0xE0]);
            // The video's: stuffing, the size of its buffer, and when it is due (every other one: that and when it is read).
            let head: &[u8] = match k % 3 { 0 => &[0xFF, 0xFF, 0x60, 0x20, 0x21, 0, 1, 0, 1], 1 => &[0x31, 0, 1, 0, 1, 0x11, 0, 1, 0, 1], _ => &[0x0F] };
            out.extend([0, 0, 1, 0xE0]);
            out.extend(((head.len() + part.len()) as u16).to_be_bytes());
            out.extend(head);
            out.extend(part);
        }
        out.extend([0, 0, 1, 0xB9]);
        out
    }

    #[test]
    fn a_film_is_read_as_it_was_drawn() {
        let mut film = Decoder::new(DISC).expect("a film");
        assert_eq!(film.header(), Header { width: SIZE.0, height: SIZE.1, rate: 25.0 });
        for round in 0..2 {
            for n in 0..PICTURES {
                let frame = film.next().unwrap_or_else(|| panic!("picture {n} of round {round}"));
                assert_eq!((frame.width, frame.height), SIZE);
                let like = likeness(frame, n);
                assert!(like > 40.0, "picture {n}: {like:.1} dB");
                // (And it is that one, no other: the disc moves on.)
                assert!(like > likeness(frame, (n + 3) % PICTURES) + 6.0, "picture {n} is another");
            }
            assert!(film.next().is_none() && film.next().is_none());
            film.rewind();
        }
    }

    #[test]
    fn the_video_comes_out_of_its_packs() {
        assert_eq!(video(&packed(DISC)).as_deref(), Some(DISC));
        // Bare video is itself; anything else is none.
        assert_eq!(video(DISC).as_deref(), Some(DISC));
        for other in [&b""[..], b"RIFF....", &[0, 0, 1], &[0, 0, 1, 0xBA], &[0, 0, 1, 0xBA, 0, 0, 1, 0xB9]] { assert_eq!(video(other), None); }
        // One cut off in the middle gives what there is of it.
        let whole = packed(DISC);
        let half = video(&whole[..whole.len() / 2]).expect("the first half");
        assert!(DISC.starts_with(&half) && half.len() > DISC.len() / 3);
    }

    /// However a film is broken it ends, and nothing panics; what is left of it is shown.
    #[test]
    fn a_broken_film_ends() {
        let mut seed = 0x9E37_79B9u32;
        let mut random = |most: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as usize % most
        };
        let mut shown = 0;
        for round in 0..400 {
            let mut film = DISC.to_vec();
            for _ in 0..1 + round % 12 { let at = random(film.len()); film[at] = random(256) as u8; }
            if round % 5 == 0 { film.truncate(random(film.len())); }
            let Some(mut film) = Decoder::new(film) else { continue };
            let mut count = 0;
            while film.next().is_some() { count += 1; assert!(count <= 2 * PICTURES); }
            shown += count;
        }
        assert!(shown > 200 * PICTURES, "{shown} pictures in all");
    }

    #[test]
    fn a_film_says_its_size() {
        let header = |width: u32, height: u32, rate: u8| {
            let size = (width << 12 | height).to_be_bytes();
            Decoder::new(vec![0, 0, 1, 0xB3, size[1], size[2], size[3], 0x10 | rate, 0xFF, 0xFF, 0xE0, 0x18, 0, 0, 0, 0]).map(|film| film.header())
        };
        assert_eq!(header(1024, 768, 5), Some(Header { width: 1024, height: 768, rate: 30.0 }));
        assert!(header(0, 768, 5).is_none() && header(1024, 0, 5).is_none(), "no picture at all");
        assert!(header(1024, 768, 0).is_none() && header(1024, 768, 15).is_none(), "no pace");
        assert!(Decoder::new(&DISC[..9]).is_none(), "cut off in its header");
        assert!(Decoder::new(&b"no film"[..]).is_none());
    }

    #[test]
    fn colours_are_those_of_the_picture() {
        let plain = |light: u8, blue: u8, red: u8| {
            let mut frame = Frame::new(5, 3);
            for (plane, value) in frame.planes.iter_mut().zip([light, blue, red]) { plane.fill(value); }
            let mut out = vec![[0; 3]; 15];
            frame.paint(&mut out, |dot| dot);
            assert!(out.iter().all(|dot| *dot == out[0]), "{out:?}");
            out[0]
        };
        assert_eq!(plain(16, 128, 128), [0, 0, 0]);
        assert_eq!(plain(235, 128, 128), [255, 255, 255]);
        let near = |a: [u8; 3], b: [u8; 3]| assert!(a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2), "{a:?}, not {b:?}");
        near(plain(81, 90, 240), [255, 0, 0]);
        near(plain(145, 54, 34), [0, 255, 0]);
        near(plain(41, 240, 110), [0, 0, 255]);
        // Between two of the colours' dots, a dot nearer the one has more of it; the same on either side.
        let mut frame = Frame::new(6, 4);
        frame.planes[0].fill(120);
        frame.planes[2][1] = 200;
        let mut out = vec![0; 24];
        frame.paint(&mut out, |[red, ..]| red);
        let reds = |row: usize| &out[row * 6..][..6];
        for row in 0..4 {
            let line = reds(row);
            assert!(line[0] < line[1] && line[1] < line[2] || row == 3, "{line:?}");
            assert!(line[2] == line[3] && line[1] == line[4] && line[0] == line[5], "{line:?}");
        }
        assert!(reds(0)[2] > reds(1)[2] && reds(1)[2] > reds(2)[2], "less of it farther down");
    }
}
