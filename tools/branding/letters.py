"""TA Reborn's own letters: cut from armour plate, straight cuts only. A letter is 200 units high, y down:
its width, then its outline and its holes. Drawn for the logo (tools/branding/logo.py) and nothing else."""

STEM = 41

L = {
    "R": (107, [[(0, 0), (88, 0), (107, 19), (107, 93), (94, 107), (107, 121), (107, 200), (67, 200), (67, 128), (59, 120), (STEM, 120), (STEM, 200), (0, 200)],
                [(STEM, 33), (60, 33), (67, 40), (67, 81), (60, 88), (STEM, 88)]]),
    "E": (92, [[(0, 0), (92, 0), (92, 35), (STEM, 35), (STEM, 81), (83, 81), (83, 114), (STEM, 114), (STEM, 165), (92, 165), (92, 200), (0, 200)]]),
    "B": (107, [[(0, 0), (88, 0), (107, 19), (107, 85), (94, 98), (107, 111), (107, 181), (88, 200), (0, 200)],
                [(STEM, 33), (60, 33), (67, 40), (67, 77), (60, 84), (STEM, 84)],
                [(STEM, 113), (60, 113), (67, 120), (67, 160), (60, 167), (STEM, 167)]]),
    "O": (106, [[(19, 0), (87, 0), (106, 19), (106, 181), (87, 200), (19, 200), (0, 181), (0, 19)],
                [(48, 33), (58, 33), (65, 40), (65, 160), (58, 167), (48, 167), (STEM, 160), (STEM, 40)]]),
    "N": (112, [[(0, 0), (41, 0), (73, 92), (73, 0), (112, 0), (112, 200), (71, 200), (39, 108), (39, 200), (0, 200)]]),
    "T": (100, [[(0, 0), (100, 0), (100, 36), (70.5, 36), (70.5, 200), (29.5, 200), (29.5, 36), (0, 36)]]),
    "A": (108, [[(19, 0), (89, 0), (108, 19), (108, 200), (67, 200), (67, 140), (STEM, 140), (STEM, 200), (0, 200), (0, 19)],
                [(48, 33), (60, 33), (67, 40), (67, 106), (STEM, 106), (STEM, 40)]]),
    "L": (88, [[(0, 0), (STEM, 0), (STEM, 164), (88, 164), (88, 200), (0, 200)]]),
    "I": (STEM, [[(0, 0), (STEM, 0), (STEM, 200), (0, 200)]]),
    "H": (108, [[(0, 0), (STEM, 0), (STEM, 80), (67, 80), (67, 0), (108, 0), (108, 200), (67, 200), (67, 116), (STEM, 116), (STEM, 200), (0, 200)]]),
    " ": (52, []),
}


def layout(text, x=0.0, y=0.0, h=200.0, gap=10.0, wide=1.0):
    """The outlines of a word with its top left at (x, y), h high, its letters `gap` (of 200) apart and `wide`
    times as wide as they are drawn: a list a letter; and how wide the word is."""
    k, out, along = h / 200, [], 0.0
    for ch in text:
        w, shapes = L[ch]
        out.append([[(x + (along + px) * k * wide, y + py * k) for px, py in p] for p in shapes])
        along += w + gap
    return out, (along - gap) * k * wide


def path(letters):
    """An SVG path of them."""
    return "".join("M" + "L".join(f"{x:.3f} {y:.3f}" for x, y in p) + "Z" for letter in letters for p in letter)
