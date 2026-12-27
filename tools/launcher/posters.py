"""The pictures of the launcher's ways into the game (apps/ta_launcher/posters/*.jpg), drawn by TA Reborn's
own renderers from posters.toml.

    python tools/launcher/posters.py [--only skirmish,conquest] [--preview <dir>] [--keep <dir>]
                                     [--launcher-tests <exe>] [--render-tests <exe>] [--game <exe>]

Three programs draw them, each at twice the size that is shipped: the launcher's tests (the maps on the war
room's table, `bake_the_table_posters`), ta_render's (the world from orbit, `a_world_from_orbit`) and the game
(`--open space`). They are built with cargo where no built one is named. The table's need the original game
installed, for its palette alone: the maps are TA Reborn's own, and nothing of the original's is in them.

Then each is brought to its size, its shadows a little deeper and its edges darker, and saved as a JPEG.
"""
import argparse
import io
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import tomllib

from PIL import Image, ImageChops, ImageEnhance, ImageFilter

ROOT = pathlib.Path(__file__).resolve().parents[2]
HERE = pathlib.Path(__file__).resolve().parent
OUT = ROOT / "apps" / "ta_launcher" / "posters"
SIZE = (640, 800)
QUALITY = 86


def test_program(package):
    """Builds `package`'s unit tests and says where the program is."""
    made = subprocess.run(["cargo", "test", "--release", "-p", package, "--no-run", "--message-format=json"], cwd=ROOT, stdout=subprocess.PIPE, check=True)
    for line in made.stdout.decode("utf-8").splitlines():
        message = json.loads(line)
        if message.get("reason") == "compiler-artifact" and message["profile"]["test"] and message.get("executable") and package.replace("-", "_") in message["package_id"].replace("-", "_"):
            if "lib" in message["target"]["kind"] or "bin" in message["target"]["kind"]:
                return message["executable"]
    sys.exit(f"no test program of {package}")


def vignette(size):
    """Light in the middle, a little less towards the edges and the corners."""
    small = Image.new("L", (64, 80))
    for y in range(80):
        for x in range(64):
            u, v = (x + 0.5) / 32 - 1, (y + 0.5) / 40 - 1
            away = min(1.0, (u * u * 0.8 + v * v * 0.6) ** 0.5)
            small.putpixel((x, y), int(255 * (1 - 0.34 * max(0.0, away - 0.45) / 0.55)))
    return small.resize(size, Image.Resampling.BICUBIC)


def finished(picture, crop=(1.0, 0.5, 0.5), gain=1.0, size=None):
    """A drawing at twice its size, as it is shipped: `crop` of it (its width as a share, and its middle),
    `gain` times as bright; a poster, or a picture of its own `size`, which keeps its edges."""
    share, x, y = crop
    w, h = picture.width * share, picture.height * share
    left, top = min(max(picture.width * x - w / 2, 0), picture.width - w), min(max(picture.height * y - h / 2, 0), picture.height - h)
    picture = picture.convert("RGB").resize(tuple(size or SIZE), Image.Resampling.LANCZOS, box=(left, top, left + w, top + h))
    if gain != 1.0:
        # (Its lights stay lights: brighter, and rolled off before they are cut.)
        picture = picture.point(lambda v: round(255 * (1 - (1 - v / 255) ** gain)))
    # (Its bright lines bleed into the dark round them, as they do through a lens.)
    glow = picture.point(lambda v: max(0, int((v - 150) * 1.6))).filter(ImageFilter.GaussianBlur(9))
    picture = ImageChops.screen(picture, ImageEnhance.Brightness(glow).enhance(0.55))
    picture = picture.point(lambda v: round(255 * ((v / 255) ** 1.06)))
    picture = ImageEnhance.Color(picture).enhance(1.06)
    return picture if size else ImageChops.multiply(picture, Image.merge("RGB", [vignette(SIZE)] * 3))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--only", default="")
    parser.add_argument("--preview", type=pathlib.Path)
    parser.add_argument("--keep", type=pathlib.Path)
    parser.add_argument("--launcher-tests")
    parser.add_argument("--render-tests")
    parser.add_argument("--game")
    args = parser.parse_args()
    scenes = tomllib.loads((HERE / "posters.toml").read_text(encoding="utf-8"))
    names = [scene["name"] for scene in [*scenes["table"], *scenes["orbit"], scenes["space"]]]
    only = [name for name in args.only.split(",") if name] or names
    if unknown := set(only) - set(names):
        sys.exit(f"no such picture: {', '.join(sorted(unknown))} (there are {', '.join(names)})")
    big = f"{SIZE[0] * 2}x{SIZE[1] * 2}"
    with tempfile.TemporaryDirectory() as scratch:
        drawn = args.keep.resolve() if args.keep else pathlib.Path(scratch)
        drawn.mkdir(parents=True, exist_ok=True)
        table = [scene["name"] for scene in scenes["table"] if scene["name"] in only]
        if table:
            program = args.launcher_tests or test_program("ta_launcher")
            subprocess.run([program, "bake_the_table_posters", "--ignored", "--nocapture"], check=True, cwd=ROOT / "apps" / "ta_launcher",
                           env=os.environ | {"TA_POSTERS_OUT": str(drawn), "TA_POSTERS_SIZE": big, "TA_POSTERS_ONLY": ",".join(table)})
        program = args.render_tests
        for orbit in scenes["orbit"]:
            if orbit["name"] not in only:
                continue
            program = program or test_program("ta_render")
            w, h = orbit.get("size", SIZE)
            subprocess.run([program, "a_world_from_orbit", "--ignored", "--nocapture"], check=True, cwd=ROOT / "crates" / "ta_render",
                           env=os.environ | {"TA_TABLE_OUT": str(drawn), "TA_TABLE_SIZE": f"{w * 2}x{h * 2}", "TA_ORBIT": f"{orbit['come']},{orbit['time']}"})
            (drawn / "orbit_0.png").replace(drawn / f"{orbit['name']}.png")
        space = scenes["space"]
        if space["name"] in only:
            game = [args.game] if args.game else ["cargo", "run", "--release", "-p", "ta_game", "--"]
            # (A profile of its own: the player's is left alone.)
            subprocess.run(game + ["--width", str(SIZE[0] * 2), "--height", str(SIZE[1] * 2), "--open", "space", "--screenshot", str(drawn / f"{space['name']}.png"), "--frames", "3"],
                           check=True, cwd=ROOT, env=os.environ | {"APPDATA": scratch, "TA_SPACE": str(HERE / space["scene"])})
        OUT.mkdir(parents=True, exist_ok=True)
        for name in only:
            of = next(scene for scene in [*scenes["table"], *scenes["orbit"], scenes["space"]] if scene["name"] == name)
            picture = finished(Image.open(drawn / f"{name}.png"), of.get("crop", (1.0, 0.5, 0.5)), of.get("gain", 1.0), of.get("size"))
            file = io.BytesIO()
            picture.save(file, "JPEG", quality=QUALITY, optimize=True, subsampling=0)
            (OUT / f"{name}.jpg").write_bytes(file.getvalue())
            print(f"{name}.jpg: {len(file.getvalue()) / 1024:.0f} KB")
    if args.preview:
        args.preview.mkdir(parents=True, exist_ok=True)
        tall = SIZE[1] // 2
        pictures = [Image.open(OUT / f"{name}.jpg") for name in names if (OUT / f"{name}.jpg").exists()]
        pictures = [picture.resize((picture.width * tall // picture.height, tall), Image.Resampling.LANCZOS) for picture in pictures]
        sheet = Image.new("RGB", (sum(picture.width + 12 for picture in pictures) + 12, tall + 24), (24, 24, 22))
        x = 12
        for picture in pictures:
            sheet.paste(picture, (x, 12))
            x += picture.width + 12
        sheet.save(args.preview / "posters.png")


if __name__ == "__main__":
    main()
