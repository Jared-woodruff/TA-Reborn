//! A surprise: a whole livery drawn by lot, for who would sooner pick than paint. The lot is not let
//! loose on the numbers. It draws a scheme first, a way machines are painted (camouflage, a beast's
//! stripes, armour in plates, a parade's gloss, bare metal, paint that has seen better days, signal
//! colours), which says what goes with what; then colours made for that scheme, by the name the skin will
//! go by; and only then, inside the scheme's bounds, how large, how crisp and how worn, and a shade of its
//! own. So each throw looks meant, the next is of another kind, what has just been seen stays away a good
//! while, and a number after the name tells two of a colour apart.

use std::collections::VecDeque;

use ta_skins::{Colour, Livery, Pattern};
use ta_ui::i18n::{n, t};

/// A livery drawn by lot, and the name it goes by.
#[derive(Clone, Debug, PartialEq)]
pub struct Surprise {
    pub name: String,
    pub livery: Livery,
}

/// From the least to the most of a value.
type Span = (f32, f32);

/// Colours made for a scheme: the name a livery of them has, the ground and the pattern's colours, and one along
/// the edges.
type Paints = (&'static str, &'static [u32], Option<u32>);

/// A way machines are painted.
struct Scheme {
    /// Its patterns, each as likely as it stands here often.
    patterns: &'static [Pattern],
    paints: &'static [Paints],
    scale: Span,
    sharpness: Span,
    detail: Span,
    gloss: Span,
    metal: Span,
    wear: Span,
    grime: Span,
    fade: Span,
}

const SCHEMES: [Scheme; 7] = [
    // The field: three earths of one place, matt and dusty.
    Scheme {
        patterns: &[Pattern::Blotch, Pattern::Splinter, Pattern::Digital, Pattern::Blotch],
        paints: &[
            (n("Bracken"), &[0x8a7443, 0x55492b, 0x2b2718], None),
            (n("Outback"), &[0xb4643a, 0x7b4128, 0x3a2319], None),
            (n("Estuary"), &[0x7b9690, 0x4c6763, 0x263634], None),
            (n("Glacier"), &[0xd5e1e6, 0x93b3c4, 0x486577], None),
            (n("Mangrove"), &[0x55703f, 0x35492f, 0x1b241a], None),
            (n("Heather"), &[0x85768a, 0x5c4f63, 0x2f2937], None),
        ],
        scale: (0.85, 1.4), sharpness: (0.6, 1.0), detail: (0.74, 0.86), gloss: (0.1, 0.26), metal: (0.0, 0.0), wear: (0.45, 0.72), grime: (0.2, 0.42), fade: (0.0, 0.12),
    },
    // A beast's stripes: loud, clean and a little glossy.
    Scheme {
        patterns: &[Pattern::Stripes],
        paints: &[
            (n("Viper"), &[0x9cbb2e, 0x161a0e], None),
            (n("Hornet"), &[0xe5b41c, 0x17140d], None),
            (n("Orca"), &[0x16191d, 0xe8ebec], None),
            (n("Barracuda"), &[0x6389a2, 0x1c2c39, 0xcfdce2], None),
            (n("Ember"), &[0x1c1513, 0xdb551f, 0x7d2613], None),
        ],
        scale: (0.8, 1.35), sharpness: (0.8, 1.0), detail: (0.7, 0.82), gloss: (0.3, 0.55), metal: (0.0, 0.1), wear: (0.3, 0.6), grime: (0.1, 0.3), fade: (0.0, 0.0),
    },
    // Armour in plates: dark enamel, half metal, its edges drawn in a colour that stands out.
    Scheme {
        patterns: &[Pattern::Hex],
        paints: &[
            (n("Cobalt"), &[0x1f4489, 0x183568, 0x0f1f3d], Some(0x7cb8ee)),
            (n("Garnet"), &[0x74182a, 0x4f111e, 0x2a0b12], Some(0xb9c2c9)),
            (n("Verdigris"), &[0x2f7262, 0x23554b, 0x14332d], Some(0xc88d4f)),
            (n("Obsidian"), &[0x202026, 0x2a2a33, 0x111116], Some(0x9a7be0)),
            (n("Magma"), &[0x2b2624, 0x1c1918, 0x3a2a24], Some(0xf0701e)),
        ],
        scale: (0.7, 1.25), sharpness: (0.88, 1.0), detail: (0.7, 0.84), gloss: (0.5, 0.75), metal: (0.3, 0.6), wear: (0.3, 0.5), grime: (0.08, 0.25), fade: (0.0, 0.0),
    },
    // A parade: one deep colour polished, its edges in gold or cream.
    Scheme {
        patterns: &[Pattern::Solid],
        paints: &[
            (n("Regent"), &[0x33205c], Some(0xcdaa52)),
            (n("Admiral"), &[0x12294f], Some(0xdcd6c3)),
            (n("Claret"), &[0x5a1220], Some(0xcdaa52)),
            (n("Paddock"), &[0x0f4029], Some(0xdccf95)),
            (n("Ivory"), &[0xeae4d4], Some(0x2c2b29)),
        ],
        scale: (1.0, 1.0), sharpness: (0.7, 0.7), detail: (0.58, 0.72), gloss: (0.7, 0.92), metal: (0.04, 0.2), wear: (0.1, 0.25), grime: (0.0, 0.1), fade: (0.0, 0.0),
    },
    // Bare metal, handled for years.
    Scheme {
        patterns: &[Pattern::Solid],
        paints: &[
            (n("Gunmetal"), &[0x616970], None),
            (n("Brass"), &[0xb8953f], None),
            (n("Copper"), &[0xb8673f], None),
            (n("Quicksilver"), &[0xcfd4d8], None),
            (n("Blued steel"), &[0x34486b], None),
        ],
        scale: (1.0, 1.0), sharpness: (0.7, 0.7), detail: (0.76, 0.92), gloss: (0.5, 0.8), metal: (0.82, 1.0), wear: (0.3, 0.7), grime: (0.1, 0.42), fade: (0.0, 0.0),
    },
    // Paint that has seen better days: bleached, chipped, streaked.
    Scheme {
        patterns: &[Pattern::Solid, Pattern::Blotch, Pattern::Solid],
        paints: &[
            (n("Rustbucket"), &[0x8f4d2c, 0x613422, 0x45403a], None),
            (n("Driftwood"), &[0xa0957f, 0x786d5b, 0x4e473c], None),
            (n("Old guard"), &[0x8a2f26, 0x5c2620], None),
            (n("Duck egg"), &[0xa0c4b4, 0x6c8d83], None),
            (n("Dustbowl"), &[0xc2a06b, 0x93764c], None),
        ],
        scale: (0.9, 1.4), sharpness: (0.4, 0.8), detail: (0.84, 1.0), gloss: (0.04, 0.16), metal: (0.0, 0.06), wear: (0.78, 0.96), grime: (0.42, 0.7), fade: (0.25, 0.5),
    },
    // Signal colours: to be seen from the next planet.
    Scheme {
        patterns: &[Pattern::Splinter, Pattern::Digital, Pattern::Stripes, Pattern::Tricolour],
        paints: &[
            (n("Lifeboat"), &[0xe4591f, 0xefe9dd, 0x1f2e45], None),
            (n("Lagoon"), &[0x17a2a3, 0x0e5f69, 0xeaf1ec], None),
            (n("Flamingo"), &[0xdf6a92, 0x8f3259, 0xf3e3e6], None),
            (n("Orchid"), &[0x8250b8, 0x42246b, 0xdcbdf0], None),
            (n("Marigold"), &[0xf0a51a, 0xefe6cf, 0x3b2a55], None),
            (n("Dazzle"), &[0xe6e7e5, 0x191c20, 0x76838d], None),
        ],
        scale: (0.85, 1.5), sharpness: (0.88, 1.0), detail: (0.66, 0.8), gloss: (0.35, 0.65), metal: (0.0, 0.12), wear: (0.18, 0.5), grime: (0.04, 0.22), fade: (0.0, 0.0),
    },
];

/// The lot: the same numbers from the same seed.
struct Lot(u64);

impl Lot {
    fn next(&mut self) -> u64 {
        // (splitmix64)
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, most: usize) -> usize { (self.next() % most.max(1) as u64) as usize }

    fn one<T: Copy>(&mut self, of: &[T]) -> T { of[self.below(of.len())] }

    /// To two places: it is a slider's value afterwards.
    fn within(&mut self, (least, most): Span) -> f32 {
        let at = self.below(1001) as f32 / 1000.0;
        ((least + (most - least) * at) * 100.0).round() / 100.0
    }
}

/// How many throws a set of colours stays away once it has come up: over half of all there are.
const RESTING: usize = 20;

/// The die, and what it fell on lately, the last at the end: the scheme's place in [`SCHEMES`], the colours' in it.
#[derive(Default)]
pub struct Die(VecDeque<(usize, usize)>);

impl Die {
    /// The livery the lot falls on from `seed`: of another scheme than the last, in colours that have not come up
    /// for a while, under a name not `taken`.
    pub fn throw(&mut self, seed: u64, taken: impl Fn(&str) -> bool) -> Surprise {
        let mut lot = Lot(seed);
        let last = self.0.back().map(|&(scheme, _)| scheme);
        let rested = |at: usize| (0..SCHEMES[at].paints.len()).filter(|&paint| !self.0.contains(&(at, paint))).collect::<Vec<_>>();
        let schemes: Vec<(usize, Vec<usize>)> = (0..SCHEMES.len()).filter(|&at| Some(at) != last).map(|at| (at, rested(at))).filter(|(_, paints)| !paints.is_empty()).collect();
        let (at, paints) = &schemes[lot.below(schemes.len())];
        let (at, paint) = (*at, lot.one(paints));
        self.0.push_back((at, paint));
        if self.0.len() > RESTING { self.0.pop_front(); }
        let scheme = &SCHEMES[at];
        let (name, colours, trim) = scheme.paints[paint];
        // (A shade of its own, the same for all its colours: they still go together.)
        let (light, warm) = (lot.within((0.92, 1.08)), lot.within((-0.04, 0.04)));
        let shade = |rgb: u32| {
            let Colour([r, g, b]) = Colour::rgb(rgb);
            let part = |value: u8, by: f32| (value as f32 * light * by).round().clamp(0.0, 255.0) as u8;
            Colour([part(r, 1.0 + warm), part(g, 1.0), part(b, 1.0 - warm)])
        };
        let livery = Livery {
            trim: trim.map(shade), scale: lot.within(scheme.scale), sharpness: lot.within(scheme.sharpness), seed: lot.below(100_000) as u32, detail: lot.within(scheme.detail),
            gloss: lot.within(scheme.gloss), metal: lot.within(scheme.metal), wear: lot.within(scheme.wear), grime: lot.within(scheme.grime), fade: lot.within(scheme.fade),
            ..Livery::new(lot.one(scheme.patterns), &colours.iter().map(|&rgb| shade(rgb)).collect::<Vec<_>>())
        };
        let first = lot.below(98);
        let numbered = |number: usize| format!("{} {}", t(name), 2 + (first + number) % 98);
        Surprise { name: (0..98).map(numbered).find(|name| !taken(name)).unwrap_or_else(|| numbered(0)), livery }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// Whatever the lot falls on may be saved, no scheme comes twice running, no colours come back before a good
    /// many others have been, and in the end every name comes up.
    #[test]
    fn every_throw_is_a_skin_and_none_is_like_the_last() {
        let scheme_of = |word: &str| SCHEMES.iter().position(|scheme| scheme.paints.iter().any(|(name, ..)| *name == word)).unwrap();
        let (mut die, mut names, mut words): (Die, BTreeSet<String>, Vec<String>) = Default::default();
        for seed in 0..600u64 {
            let drawn = die.throw(seed.wrapping_mul(0x1234_5678_9ABC), |name| names.contains(name));
            drawn.livery.check().unwrap_or_else(|e| panic!("{}: {e}", drawn.name));
            assert!(!names.contains(&drawn.name) && drawn.name.chars().count() <= ta_skins::MAX_NAME, "{}", drawn.name);
            let word = drawn.name.rsplit_once(' ').unwrap().0.to_owned();
            if let Some(last) = words.last() { assert_ne!(scheme_of(last), scheme_of(&word), "{word} after {last}"); }
            assert!(!words.iter().rev().take(RESTING).any(|lately| *lately == word), "{word} again");
            words.push(word);
            names.insert(drawn.name);
        }
        assert_eq!(words.iter().collect::<BTreeSet<_>>().len(), SCHEMES.iter().map(|scheme| scheme.paints.len()).sum::<usize>(), "every name comes up, and no two sets share one");
        assert_eq!(Die::default().throw(7, |_| false), Die::default().throw(7, |_| false), "the same seed, the same livery");
    }

    /// There is always something to fall on: with as many colours resting as may, some of every other scheme's are left
    /// to one of them at least.
    #[test]
    fn enough_colours_are_left_while_others_rest() {
        let all: usize = SCHEMES.iter().map(|scheme| scheme.paints.len()).sum();
        let most = SCHEMES.iter().map(|scheme| scheme.paints.len()).max().unwrap();
        assert!(all > RESTING + most, "{all} sets, {RESTING} resting, the last one's {most}");
    }

    /// Every value a scheme may draw is one the editor's sliders have, and a pattern finds the colours it needs.
    #[test]
    fn the_schemes_keep_to_what_a_livery_can_be() {
        for scheme in &SCHEMES {
            for (least, most) in [scheme.sharpness, scheme.detail, scheme.gloss, scheme.metal, scheme.wear, scheme.grime, scheme.fade] {
                assert!((0.0..=1.0).contains(&least) && least <= most && most <= 1.0);
            }
            assert!(ta_skins::SCALE.contains(&scheme.scale.0) && ta_skins::SCALE.contains(&scheme.scale.1) && scheme.scale.0 <= scheme.scale.1);
            for (name, colours, _) in scheme.paints {
                assert!((1..=ta_skins::MAX_COLOURS).contains(&colours.len()), "{name}");
                let plain = scheme.patterns.iter().all(|pattern| *pattern == Pattern::Solid);
                assert!(plain || colours.len() > 1, "{name} has one colour for a pattern");
            }
        }
    }
}
