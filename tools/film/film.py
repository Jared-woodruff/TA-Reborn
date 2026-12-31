"""Films the game: a staged scene, or any battle it can show, as a clip with its sound.

    python tools/film/film.py apps/ta_game/backdrop/highland_crossing.toml --seconds 8 --out crossing.mp4
    python tools/film/film.py my_scene.toml --from 2 --seconds 5 --slow 2 --sheet
    python tools/film/film.py my_scene.toml --from 4 --still --size 3840x2160 --out cover.png
    python tools/film/film.py --seconds 10 --out duel.mp4 -- --map "Coast To Coast" --demo battle

The game runs on a clock of its own, so many pictures a second however long each takes to draw: a clip is as smooth from
a slow computer as from a fast one, and the same every time. A scene is a TOML file: which units stand where, what they
do and when, the light, and where the camera goes. Its format is at the top of apps/ta_game/src/stage.rs; there are scenes
to start from in apps/ta_game/{backdrop,benchmark,credits,launcher_pictures}. What stands after `--` goes to the game as it is.

--sheet puts a dozen of the clip's pictures on one beside it: the quickest way to see what was filmed.

The sounds are the battle's own, as the camera hears them, from your copy of Total Annihilation; there is no music in a
clip. --silent leaves them out. The game films with settings of its own, kept in the system's folder for temporary files:
everything at its finest, no seasonal decorations, no mods. --profile <folder> takes another's, --mods the mods on in it.

Needs the game with ta-tools beside it (built in target/release, or --game <the installed ta-reborn>), your own copy of
Total Annihilation, Python 3.11 or newer, ffmpeg, and numpy for the sound. On Windows the game's window is not shown while it films; elsewhere
it is there until the clip is done."""
import argparse
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time
import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[2]
WORK = pathlib.Path(tempfile.gettempdir()) / "ta-reborn-film"
EXE = ".exe" if os.name == "nt" else ""
DESKTOP = "ta-reborn-films"
# The settings a film is made with, where there are none yet.
SETTINGS = """# What tools/film/film.py films with, apart from the settings you play with.
[launcher]
seasonal_effects = false

[graphics]
preset = "Ultra"
window_mode = "Windowed"
vsync = false
fps_limit = 0
msaa = 8
shadows = "Ultra"
effects = "Ultra"
bloom = true
weather = true
ambient_occlusion = true
cloud_shadows = true
heat_haze = true
water_reflections = "Full"
hd_surfaces = true
trees_3d = true
ground_life = true
render_scale = 1.0
ray_tracing = true
"""


def pair(text):
    across, down = (int(n) for n in text.lower().split("x"))
    return across, down


def the_game(named):
    places = [pathlib.Path(named)] if named else [ROOT / "target" / "release" / f"ta-reborn{EXE}"]
    if not named and os.name == "nt":
        places += [pathlib.Path(os.environ[v]) / "TA Reborn" / "ta-reborn.exe" for v in ("ProgramFiles", "LOCALAPPDATA") if os.environ.get(v)]
    for place in places:
        if place.is_file():
            return place.resolve()
    sys.exit(f"no game at {', '.join(map(str, places))}: build it (cargo build --release -p ta_game -p ta_tools) or give --game")


def players_copy():
    """Where the player's own settings say the original is: a copy the game finds nowhere by itself, chosen in the
    launcher once."""
    if os.name == "nt":
        top = pathlib.Path(os.environ.get("APPDATA", "")) / "TA Reborn"
    else:
        top = pathlib.Path(os.environ.get("XDG_CONFIG_HOME") or pathlib.Path.home() / ".config") / "ta-reborn"

    def read(file):
        try:
            return tomllib.loads(file.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            return {}
    # (Each commander has settings of their own; the one chosen last goes first.)
    chosen = read(top / "profiles.toml").get("active")
    places = [top / "profiles" / chosen / "config.toml"] if isinstance(chosen, str) else []
    return next((said for said in (read(f).get("game_dir") for f in [*places, top / "config.toml"]) if said), None)


def settings_in(folder):
    """The folder the game takes for its settings', with some in it."""
    at = folder / ("TA Reborn" if os.name == "nt" else "ta-reborn")
    at.mkdir(parents=True, exist_ok=True)
    if not (at / "config.toml").exists():
        (at / "config.toml").write_text(SETTINGS, encoding="utf-8")
    return {"APPDATA": str(folder), "XDG_CONFIG_HOME": str(folder)}


def run(command, env, log):
    """Runs the game to its end, its words into `log`; on Windows on a desktop nobody sees."""
    with open(log, "w", encoding="utf-8", errors="replace") as out:
        if os.name != "nt":
            return subprocess.run(command, env=env, cwd=ROOT, stdout=out, stderr=out).returncode
        import ctypes
        from ctypes import wintypes as w
        user32 = ctypes.WinDLL("user32", use_last_error=True)
        user32.CreateDesktopW.argtypes = [w.LPCWSTR, w.LPCWSTR, ctypes.c_void_p, w.DWORD, w.DWORD, ctypes.c_void_p]
        user32.CreateDesktopW.restype = w.HANDLE
        # (GENERIC_ALL: what a program needs of it. It goes with the last program on it.)
        if user32.CreateDesktopW(DESKTOP, None, None, 0, 0x10000000, None):
            return start_there(command, env, out)
        return subprocess.run(command, env=env, cwd=ROOT, stdout=out, stderr=out).returncode


def start_there(command, env, out):
    """Runs `command` on the desktop of ours (which `subprocess` has no word for)."""
    import ctypes
    import msvcrt
    from ctypes import wintypes as w

    class Startup(ctypes.Structure):
        _fields_ = [("cb", w.DWORD), ("reserved", w.LPWSTR), ("desktop", w.LPWSTR), ("title", w.LPWSTR), ("x", w.DWORD), ("y", w.DWORD),
                    ("x_size", w.DWORD), ("y_size", w.DWORD), ("x_chars", w.DWORD), ("y_chars", w.DWORD), ("fill", w.DWORD), ("flags", w.DWORD),
                    ("show", w.WORD), ("size2", w.WORD), ("reserved2", ctypes.c_void_p), ("stdin", w.HANDLE), ("stdout", w.HANDLE), ("stderr", w.HANDLE)]

    class Made(ctypes.Structure):
        _fields_ = [("process", w.HANDLE), ("thread", w.HANDLE), ("pid", w.DWORD), ("tid", w.DWORD)]

    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel32.CreateProcessW.argtypes = [w.LPCWSTR, w.LPWSTR, ctypes.c_void_p, ctypes.c_void_p, w.BOOL, w.DWORD, w.LPCWSTR, w.LPCWSTR, ctypes.POINTER(Startup), ctypes.POINTER(Made)]
    kernel32.WaitForSingleObject.argtypes = [w.HANDLE, w.DWORD]
    kernel32.GetExitCodeProcess.argtypes = [w.HANDLE, ctypes.POINTER(w.DWORD)]
    with open(os.devnull) as nothing:
        handles = [msvcrt.get_osfhandle(f.fileno()) for f in (nothing, out)]
        for handle in handles:
            os.set_handle_inheritable(handle, True)
        startup = Startup(desktop=DESKTOP, flags=0x100, stdin=handles[0], stdout=handles[1], stderr=handles[1])
        startup.cb = ctypes.sizeof(startup)
        made = Made()
        line = ctypes.create_unicode_buffer(subprocess.list2cmdline(command))
        words = ctypes.create_unicode_buffer("".join(f"{k}={v}\0" for k, v in sorted(env.items(), key=lambda kv: kv[0].upper())) + "\0")
        # (0x400: the words of the environment are Unicode.)
        if not kernel32.CreateProcessW(None, line, None, None, True, 0x400, ctypes.cast(words, w.LPCWSTR), str(ROOT), ctypes.byref(startup), ctypes.byref(made)):
            raise ctypes.WinError(ctypes.get_last_error())
        try:
            # (A moment at a time, so that Ctrl+C is heard.)
            while kernel32.WaitForSingleObject(made.process, 200) == 0x102:
                pass
        except KeyboardInterrupt:
            kernel32.TerminateProcess(w.HANDLE(made.process), 1)
            raise
        code = w.DWORD()
        kernel32.GetExitCodeProcess(made.process, ctypes.byref(code))
        return code.value


def ffmpeg(*words):
    subprocess.run(["ffmpeg", "-y", "-v", "error", *map(str, words)], check=True)


def sheet(clip, seconds, out):
    ffmpeg("-i", clip, "-vf", f"fps={12 / seconds:.6f},scale=640:-2:flags=lanczos,tile=4x3:padding=4", "-frames:v", "1", "-update", "1", "-q:v", "3", out)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("scene", nargs="?", type=pathlib.Path, help="the scene's TOML file")
    p.add_argument("--out", type=pathlib.Path, help="the clip (.mp4) or the still (.png): by default the scene's name, here")
    p.add_argument("--from", dest="start", type=float, default=0.5, help="where in the scene it begins, seconds (0.5)")
    p.add_argument("--seconds", type=float, default=8.0, help="how long the clip is (8)")
    p.add_argument("--size", type=pair, default=(1920, 1080), help="1920x1080; 1080x1920 for a phone, 3840x2160 for 4K")
    p.add_argument("--over", type=float, default=1.0, help="drawn so many times larger and scaled down (1.5: finer edges)")
    p.add_argument("--fps", type=int, default=60)
    pace = p.add_mutually_exclusive_group()
    pace.add_argument("--slow", type=float, default=1.0, help="so many times slower; the sounds start in step with the picture, at their own speed")
    pace.add_argument("--fast", type=int, default=1, help="a time-lapse: so many times faster")
    p.add_argument("--camera", help='the camera\'s way in place of the scene\'s: "0:x,z,zoom,yaw,pitch;5:..."')
    p.add_argument("--still", action="store_true", help="one picture")
    p.add_argument("--sheet", action="store_true", help="a dozen of its pictures on one, beside the clip")
    p.add_argument("--silent", action="store_true", help="no sound")
    p.add_argument("--quality", type=int, default=14, help="x264's CRF: less is better and larger (14; 18 to share)")
    p.add_argument("--set", action="append", default=[], metavar="NAME=VALUE", help="one of the game's switches (TA_TIME=17.5, TA_HUD=0...)")
    p.add_argument("--game", help="the game's program")
    p.add_argument("--profile", type=pathlib.Path, help="a folder holding the settings to film with")
    p.add_argument("--mods", action="store_true", help="with the mods that are on in that profile")
    p.add_argument("--mod", action="append", default=[], metavar="FOLDER", help="such a mod's folder, for its sounds")
    words = sys.argv[1:]
    cut = words.index("--") if "--" in words else len(words)
    a = p.parse_args(words[:cut])
    more = words[cut + 1:]
    if not a.scene and not more:
        p.error("a scene, or what the game shall show after --")
    if a.scene and not a.scene.is_file():
        p.error(f"no scene at {a.scene}")
    if a.seconds <= 0 or a.slow <= 0 or a.fast < 1:
        p.error("--seconds, --slow and --fast are above 0")
    if not shutil.which("ffmpeg"):
        sys.exit("ffmpeg is not on the PATH")

    game = the_game(a.game)
    out = (a.out or pathlib.Path((a.scene.stem if a.scene else "clip") + (".png" if a.still else ".mp4"))).resolve()
    out.parent.mkdir(parents=True, exist_ok=True)
    WORK.mkdir(exist_ok=True)
    pictures = pathlib.Path(tempfile.mkdtemp(prefix="frames-", dir=WORK))
    # The clock the game goes by: a picture of a clip at half speed is half as long in the battle.
    clock = a.fps * a.slow
    first, count = max(1, round(a.start * clock)), 1 if a.still else max(2, round(a.seconds * a.fps))
    across, down = (round(n * a.over / 2) * 2 for n in a.size)
    sounds = pictures / "sounds.jsonl"
    env = {**os.environ, "TA_TIPS": "0", "TA_CAPTURE_FPS": f"{clock:g}", "TA_LANG": os.environ.get("TA_LANG", "en")}
    # (Written down whatever is wanted: it keeps the game off the speakers.)
    env["TA_SOUND_LOG"] = str(sounds)
    # (A profile that names a copy of its own keeps it: the game asks its settings first.)
    copy = players_copy()
    if copy:
        env["TA_REBORN_GAME_DIR"] = copy
    env.update(settings_in(a.profile.resolve() if a.profile else WORK / "profile"))
    if not a.still:
        env.update(TA_SHOTS=str(count), TA_SHOT_STEP=str(a.fast))
    if a.camera:
        env["TA_CAMERA_PATH"] = a.camera
    if a.scene:
        env["TA_STAGE"] = str(a.scene.resolve())
        more = ["--demo", "stage", *more]
    env.update(kv.split("=", 1) for kv in a.set)
    if not a.mods:
        more = ["--no-mods", *more]
    began = time.time()
    log = pictures / "log.txt"
    code = run([str(game), *more, "--width", str(across), "--height", str(down), "--screenshot", str(pictures / "f.png"), "--frames", str(first)], env, log)
    made = sorted(pictures.glob("f*.png"), key=lambda f: int(f.stem[2:] or 0))
    if code or not made:
        said = log.read_text(encoding="utf-8", errors="replace").splitlines()
        sys.exit("\n".join([*said[-25:], f"the game ended with {code} and {len(made)} pictures; all it said is in {log}"]))
    fit = f"scale={a.size[0]}:{a.size[1]}:flags=lanczos"
    if a.still:
        ffmpeg("-i", made[0], "-vf", fit, "-update", "1", out)
    else:
        made[0].rename(pictures / "f_0.png")
        sound = []
        if not a.silent:
            wav = pictures / "sound.wav"
            mix = [sys.executable, str(pathlib.Path(__file__).with_name("mix.py")), str(sounds), str(wav), "--from", f"{first / clock:.9f}",
                   "--seconds", f"{len(made) * a.fast / clock:.9f}", "--slowmo", f"{a.slow / a.fast:.9g}", "--tools", str(game.with_name(f"ta-tools{EXE}"))]
            for mod in a.mod:
                mix += ["--mod", mod]
            subprocess.run(mix, check=True)
            sound = ["-i", wav, "-c:a", "aac", "-b:a", "256k", "-shortest"]
        colours = ["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709"]
        ffmpeg("-framerate", a.fps, "-i", pictures / "f_%d.png", *sound, "-vf", f"{fit}:out_color_matrix=bt709,format=yuv420p", "-c:v", "libx264", "-preset", "slow",
               "-crf", a.quality, *colours, "-movflags", "+faststart", out)
        if a.sheet:
            sheet(out, len(made) / a.fps, out.with_name(out.stem + "-sheet.jpg"))
    shutil.rmtree(pictures, ignore_errors=True)
    print(f"{out}: {'a still' if a.still else f'{len(made) / a.fps:g} s'} in {time.time() - began:.0f} s")


if __name__ == "__main__":
    main()
