"""TA Reborn's emblem (original art) at every size the icons, the windows, the launcher and Setup show it: a six-sided
steel plate with two chevrons in cream armour, the peak of the upper one still being built by the nanolathe.

- 96 px and up: the render (tools/branding/render.py), brought down;
- 40 to 64 px: a plain cut in flat colours, the build line across the upper chevron;
- 16 to 32 px: a cut of its own on each size's pixel grid (a rim a pixel or two wide, chevrons at least two thick with
  a pixel or two between them, cream below, green above), not the large one shrunk.

    python tools/branding/emblem.py [--render <work>/emblem.png] [--out branding] [--preview <dir>]

Without `--render` the large sizes stay as they are. Writes branding/emblem-<size>.png and branding/emblem.svg (the
plain cut); then `ta-tools brand branding` packs the icon and draws Setup's pictures, and the game and the launcher
(ta_ui::icon) take their window icons from them. Needs Pillow and resvg (https://github.com/linebender/resvg) on the
PATH; oxipng, when on the PATH, makes the PNGs smaller."""
import argparse
import math
import pathlib
import shutil
import subprocess
import tempfile

from PIL import Image, ImageDraw

# The sizes brought down from the render: the icon's (ta_tools::brand::ICON_SIZES) and 512 for larger pictures.
LARGE = [96, 128, 256, 512]
# The cuts, by their size (pixels): how wide the dark outline is and the rim, how far the chevrons reach to each side
# and drop (shares of the size), how thick they are and how far apart.
CUTS = {
    16: (1.0, 1.25, .25, .16, 2.0, 1.0),
    20: (1.0, 1.5, .25, .17, 2.2, 1.5),
    24: (1.0, 2.0, .225, .176, 2.6, 1.6),
    32: (1.25, 2.5, .225, .172, 3.4, 2.2),
    40: (1.4, 3.2, .215, .160, 4.2, 2.8),
    48: (1.6, 3.8, .212, .158, 5.0, 3.4),
    64: (2.0, 5.0, .208, .154, 6.6, 4.6),
}
# From this size on the upper chevron shows where it is built up to, and from the next its lattice.
BUILDS, LATTICE = 40, 48

DEFS = """<defs>
<linearGradient id="rim" x1="0" y1="0" x2=".35" y2="1"><stop offset="0" stop-color="#dbe4ea"/><stop offset=".5" stop-color="#8f9ba4"/><stop offset="1" stop-color="#4a545c"/></linearGradient>
<linearGradient id="plate" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#16251a"/><stop offset="1" stop-color="#050805"/></linearGradient>
<linearGradient id="cream" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fffdf0"/><stop offset="1" stop-color="#cfcbaa"/></linearGradient>
<linearGradient id="green" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#7dff78"/><stop offset="1" stop-color="#1fc52c"/></linearGradient>
</defs>"""


def hexagon(r, c):
    return " ".join(f"{c + r * math.cos(math.radians(-90 + 60 * k)):.2f},{c + r * math.sin(math.radians(-90 + 60 * k)):.2f}" for k in range(6))


def chevron(y, half, drop, thick, c):
    """A band: its peak at (c, y), its arms reaching `half` to either side and dropping `drop`, `thick` from top to
    bottom, cut upright at their ends."""
    points = [(c, y), (c + half, y + drop), (c + half, y + drop + thick), (c, y + thick), (c - half, y + drop + thick), (c - half, y + drop)]
    return "M" + " L".join(f"{x:.2f},{y:.2f}" for x, y in points) + " Z"


def cut(n):
    """The emblem on a grid of `n` pixels."""
    c = n / 2
    outline, rim, half, drop, thick, gap = CUTS[n]
    half, drop = half * n, drop * n
    out = c - .25
    edge = out - outline
    well = edge - rim
    # (The pair a little over the middle, where the eye has it.)
    top = c - ((thick + gap) + drop + thick) / 2 - n * .02
    upper, lower = (chevron(y, half, drop, thick, c) for y in (top, top + thick + gap))
    if n < BUILDS:
        bevel, first = "", f'<path d="{upper}" fill="url(#green)"/>'
    else:
        built = top + drop * .74
        lines = "".join(f'<path d="M{c - half + k * n * .068:.2f} {top - 1:.2f}V{built:.2f}" stroke="#c9ffc4" stroke-opacity=".55" stroke-width="{n / 90:.2f}"/>' for k in range(1, 7)) if n >= LATTICE else ""
        bevel = f'<polygon points="{hexagon(edge - rim * .5, c)}" fill="none" stroke="#eef4f7" stroke-opacity=".35" stroke-width="{rim * .22:.2f}"/>'
        first = f"""<clipPath id="over"><rect width="{n}" height="{built:.2f}"/></clipPath><clipPath id="under"><rect y="{built:.2f}" width="{n}" height="{n}"/></clipPath><clipPath id="in"><path d="{upper}"/></clipPath>
<path d="{upper}" fill="url(#green)" clip-path="url(#over)"/><g clip-path="url(#in)">{lines}</g><path d="{upper}" fill="url(#cream)" clip-path="url(#under)"/>
<path d="M0 {built:.2f}H{n}" stroke="#eafff0" stroke-width="{n / 48:.2f}" clip-path="url(#in)"/>"""
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {n} {n}" width="{n}" height="{n}">
{DEFS}
<polygon points="{hexagon(out, c)}" fill="#050706" fill-opacity=".92"/>
<polygon points="{hexagon(edge, c)}" fill="url(#rim)"/>{bevel}
<polygon points="{hexagon(well + n * .012, c)}" fill="#050706"/>
<polygon points="{hexagon(well, c)}" fill="url(#plate)"/>
{first}
<path d="{lower}" fill="url(#cream)"/>
</svg>
"""


def drawn(n, folder, resvg):
    source, target = pathlib.Path(folder) / f"e{n}.svg", pathlib.Path(folder) / f"e{n}.png"
    source.write_text(cut(n), encoding="utf-8", newline="\n")
    subprocess.run([resvg, str(source), str(target)], check=True, capture_output=True)
    return Image.open(target).convert("RGBA")


def rendered(path):
    """The render in a square as large as it, with a little room round it."""
    picture = Image.open(path).convert("RGBA")
    x0, y0, x1, y1 = picture.getbbox()
    side = max(x1 - x0, y1 - y0) + 20
    square = Image.new("RGBA", (side, side))
    square.paste(picture, (side // 2 - (x0 + x1) // 2, side // 2 - (y0 + y1) // 2))
    return square


def preview(images, out):
    """Every size as it is, then the small ones five times as large, on a dark and a light ground."""
    w, h = 1400, 1180
    sheet = Image.new("RGB", (w, h), (30, 32, 35))
    ImageDraw.Draw(sheet).rectangle([0, h // 2, w, h], fill=(238, 239, 240))
    for top in (0, h // 2):
        x = 16
        for n in [*CUTS, 96, 128, 256]:
            sheet.paste(images[n], (x, top + 14), images[n])
            x += n + 16
        x = 16
        for n in CUTS:
            large = images[n].resize((n * 5, n * 5), Image.NEAREST)
            sheet.paste(large, (x, top + (285 if n < 64 else 265)), large)
            x += n * 5 + 12
    sheet.save(out)


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--render", help="render.py's emblem.png")
    ask.add_argument("--out", default="branding")
    ask.add_argument("--preview")
    a = ask.parse_args()
    resvg = shutil.which("resvg")
    if not resvg:
        raise SystemExit("resvg is not on the PATH: https://github.com/linebender/resvg")
    out = pathlib.Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    images, written = {}, []
    with tempfile.TemporaryDirectory() as folder:
        images.update((n, drawn(n, folder, resvg)) for n in CUTS)
    if a.render:
        square = rendered(a.render)
        images.update((n, square.resize((n, n), Image.LANCZOS)) for n in LARGE)
    for n, image in images.items():
        image.save(out / f"emblem-{n}.png")
        written.append(str(out / f"emblem-{n}.png"))
    (out / "emblem.svg").write_text(cut(64), encoding="utf-8", newline="\n")
    if oxipng := shutil.which("oxipng"):
        subprocess.run([oxipng, "-o", "3", "--strip", "safe", "-q", *written], check=True)
    if a.preview:
        pathlib.Path(a.preview).mkdir(parents=True, exist_ok=True)
        images.update((n, Image.open(out / f"emblem-{n}.png").convert("RGBA")) for n in LARGE)
        preview(images, pathlib.Path(a.preview) / "emblem-sizes.png")
    print(f"wrote emblem.svg and {len(written)} sizes to {out}")


if __name__ == "__main__":
    main()
