"""Mixes the sound of something filmed from the game's sound log (`TA_SOUND_LOG`). `film.py`, beside it, runs it for a clip.

    python tools/film/mix.py LOG.jsonl OUT.wav --from SECONDS --seconds N [--slowmo S] [--tape]
                  [--skip KINDS] [--with KINDS] [--gain G] [--kind-gain KIND=G ...]
                  [--ceiling DB] [--quiet]

LOG is what the game played during a capture, on the capture's clock (one JSON object a line;
the format is described in apps/ta_game/src/sound_log.rs). OUT is a 48 kHz stereo WAV of the
capture's span [from, from + seconds): `t` seconds into the capture are (t - from) * S seconds
into the WAV, so a clip whose first frame is capture frame k gets --from k / TA_CAPTURE_FPS.

Each sound is played as the game's mixer plays it: the game's own decoding of the sound file
(and its de-click), its cubic (Catmull-Rom) resampling at the logged pitch, the logged left and
right gains (distance and pan for the camera of that moment, ramped over 10 ms when they change),
loops, fades and stops (checked against the game's own offline mix of a capture: the same to
within -70 dB, to the sample). The player's bus and master volumes are left out; instead the sum
is scaled by --gain (headroom: 0.5 by default, where the game plays at 0.72 by default) and goes
through a look-ahead soft limiter (5 ms attack, 150 ms release) whose ceiling is --ceiling dBFS
(-1): nothing clips.

Slow motion, --slowmo S: the picture plays the capture S times slower (below 1: a time-lapse). By default every sound starts, moves and stops when the
picture shows it happening, and plays at its real speed and pitch (as a film cuts slow motion:
the shots and blasts in step with the picture, TA's sounds as they are). --tape instead slows the
whole soundtrack with the picture, like tape played slower: everything lower and longer.

Kinds (the log's "kind"): world (weapons, explosions, units at work, thunder), ambience (the
wind), voice (units answering), alert (under attack), interface (clicks), narration, movie.
--skip defaults to interface,alert,narration,movie; --with adds kinds back. --mod <folder>: a capture
with a mod on (its sounds come from the game with that mod mounted).

The sounds come from your own copy of the game through `ta-tools cat` (the one in target/release, or
--tools, or TA_TOOLS), kept in the system's folder for temporary files (never in the repository: they
are the game's owners'); sounds TA Reborn makes itself (the wind) come from the WAV the log names
beside it. Needs numpy; ffmpeg for compressed sounds.
"""
import argparse, hashlib, json, math, os, pathlib, subprocess, sys, tempfile, wave

import numpy as np

ROOT = pathlib.Path(__file__).resolve().parents[2]
CACHE = pathlib.Path(tempfile.gettempdir()) / "ta-reborn-film" / "sounds"
TOOLS = ROOT / "target" / "release" / ("ta-tools.exe" if os.name == "nt" else "ta-tools")
RATE = 48_000
KINDS = ["world", "ambience", "voice", "alert", "interface", "narration", "movie", "music"]
# The game's mixer: a stopped or stolen voice fades over its stop's fade; gains ramp over a block.
RAMP = 512


# ---------------------------------------------------------------------------------------------
# Sounds, decoded as the game decodes them (crates/ta_audio/src/decode).

def decode_riff(b: bytes):
    """RIFF WAVE to (rate, float32 frames x channels), as ta_audio's wav.rs reads it."""
    fmt, data, pos = None, None, 12
    while pos + 8 <= len(b):
        cid, size = b[pos:pos + 4], int.from_bytes(b[pos + 4:pos + 8], "little")
        start = pos + 8
        if cid == b"data" and size in (0, 0xFFFFFFFF):
            data = data if data is not None else b[start:]
            break
        body = b[start:start + min(size, len(b) - start)]
        if cid == b"fmt " and fmt is None:
            fmt = body
        elif cid == b"data" and data is None:
            data = body
        pos = start + size + (size & 1)
    if fmt is None or data is None or len(fmt) < 14:
        raise ValueError("no fmt or data chunk")
    tag, channels = int.from_bytes(fmt[0:2], "little"), int.from_bytes(fmt[2:4], "little")
    rate, align = int.from_bytes(fmt[4:8], "little"), int.from_bytes(fmt[12:14], "little")
    bits = int.from_bytes(fmt[14:16], "little") if len(fmt) >= 16 else 8
    if tag == 0xFFFE and len(fmt) >= 26:  # WAVE_FORMAT_EXTENSIBLE: the sub-format's tag
        tag = int.from_bytes(fmt[24:26], "little")
    if channels < 1 or rate < 1:
        raise ValueError(f"{channels} channels at {rate} Hz")
    width = (bits + 7) // 8
    by_align = align // channels if align % channels == 0 else 0
    if 1 <= by_align <= 8 and by_align >= width:
        width = by_align
    if tag == 1:
        n = len(data) // width
        raw = np.frombuffer(data[:n * width], dtype=np.uint8)
        if width == 1:
            s = (raw.astype(np.float32) - 128.0) / 128.0
        elif width == 2:
            s = raw.view("<i2").astype(np.float32) / 32768.0
        elif width == 3:
            r = raw.reshape(-1, 3).astype(np.int32)
            s = (((r[:, 2] << 24) | (r[:, 1] << 16) | (r[:, 0] << 8)) >> 8).astype(np.float32) / 8388608.0
        elif width == 4:
            s = raw.view("<i4").astype(np.float32) / 2147483648.0
        else:
            raise ValueError(f"{bits}-bit PCM")
    elif tag == 3 and width in (4, 8):
        n = len(data) // width
        s = np.frombuffer(data[:n * width], dtype="<f4" if width == 4 else "<f8").astype(np.float32)
        s = np.where(np.isfinite(s), np.clip(s, -1.0, 1.0), 0.0).astype(np.float32)
    else:
        return None  # another codec: ffmpeg decodes it
    frames = len(s) // channels
    s = s[:frames * channels].reshape(frames, channels)
    return rate, s[:, :2] if channels > 2 else s


def declick(rate: int, s: np.ndarray):
    """The game's de-click: a sound cut mid-waveform fades in over 2 ms or out over 5 ms."""
    frames = len(s)
    if frames < 4:
        return s
    s = s.copy()
    if np.abs(s[0]).max() > 0.05:
        n = min(max(rate // 500, 2), frames // 2)
        s[:n] *= (np.arange(n, dtype=np.float32) / n)[:, None]
    if np.abs(s[-1]).max() > 0.05:
        n = min(max(rate // 200, 2), frames // 2)
        s[frames - n:] *= (np.arange(n, dtype=np.float32)[::-1] / n)[:, None]
    return s


def decode(path: pathlib.Path, game_file: bool = True):
    """A sound file as the game's bank holds it: its own files de-clicked, the sounds it makes
    itself (written beside the log) as they are."""
    b = path.read_bytes()
    out = None
    if len(b) >= 12 and b[:4] == b"RIFF" and b[8:12] == b"WAVE":
        out = decode_riff(b)
        if out is None:
            info = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "a:0", "-show_entries", "stream=sample_rate,channels",
                                   "-of", "csv=p=0", str(path)], capture_output=True, text=True, check=True).stdout.strip().split(",")
            rate, channels = int(info[0]), min(int(info[1]), 2)
            pcm = subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), "-f", "f32le", "-ac", str(channels), "-"], capture_output=True, check=True).stdout
            out = rate, np.frombuffer(pcm, dtype="<f4").reshape(-1, channels)
    elif b[:4] == b"OggS":
        # (TA Reborn's own spoken lines, the tutorial's: Ogg Vorbis, through ffmpeg.)
        info = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "a:0", "-show_entries", "stream=sample_rate,channels",
                               "-of", "csv=p=0", str(path)], capture_output=True, text=True, check=True).stdout.strip().split(",")
        rate, channels = int(info[0]), min(int(info[1]), 2)
        pcm = subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), "-f", "f32le", "-ac", str(channels), "-"], capture_output=True, check=True).stdout
        out = rate, np.frombuffer(pcm, dtype="<f4").reshape(-1, channels)
        return rate, out[1]
    else:
        # (TA's headerless leftover: unsigned 8-bit at 11 025 Hz.)
        out = 11_025, ((np.frombuffer(b, dtype=np.uint8).astype(np.float32) - 128.0) / 128.0)[:, None]
    rate, s = out
    return rate, declick(rate, s) if game_file else s


def kept_for(mods):
    """The name of the folder these mods' sounds are kept in: another for each other set of them, in their order, and
    for each state of their files (a sound its maker has changed is taken out again)."""
    said = hashlib.sha256()
    for mod in mods:
        files = [f.stat() for f in pathlib.Path(mod).rglob("*") if f.is_file()]
        said.update(f"{mod}|{len(files)}|{max((f.st_mtime_ns for f in files), default=0)}\n".encode())
    return "+".join(pathlib.Path(m).name for m in mods)[:80] + "-" + said.hexdigest()[:16]


def log_ends(voices):
    """When the last thing the log tells of is over: three seconds after the last start or change, for what sounds on
    from there, and not before the last stop has faded out."""
    last = max([v.start for v in voices] + [c[0] for v in voices for c in v.changes] + [0.0])
    return max([last + 3.0] + [sum(v.stop) for v in voices if v.stop is not None])


class Sounds:
    """The game's sounds by VFS path, each taken out of its archives once."""

    def __init__(self, log_dir: pathlib.Path, tools: pathlib.Path, mods=()):
        self.log_dir, self.tools, self.memo = log_dir, tools, {}
        # (A mod's sounds come from the game with it mounted, kept apart from the game's own.)
        self.mods = [str(pathlib.Path(m).resolve()) for m in mods]
        self.cache = CACHE / "mods" / kept_for(self.mods) if self.mods else CACHE

    def get(self, path: str, file: str | None):
        key = file or path
        if key not in self.memo:
            self.memo[key] = self.load(path, file)
        return self.memo[key]

    def load(self, path: str, file: str | None):
        if file:
            on_disk = self.log_dir / file
        elif not self.mods and (ROOT / "assets" / "reborn" / pathlib.PurePosixPath(path)).is_file():
            # TA Reborn's own sounds (the tutorial's voice...) straight from the repository: a copy
            # kept would go on being used after its line is recorded again.
            on_disk = ROOT / "assets" / "reborn" / pathlib.PurePosixPath(path)
        else:
            on_disk = self.cache / pathlib.PurePosixPath(path)
            if not on_disk.exists():
                on_disk.parent.mkdir(parents=True, exist_ok=True)
                mounts = [arg for m in self.mods for arg in ("--mod", m)]
                r = subprocess.run([str(self.tools), *mounts, "cat", path, "--out", str(on_disk)], cwd=ROOT, capture_output=True, text=True)
                if r.returncode != 0 or not on_disk.exists():
                    print(f"  {path}: not in the game's files ({r.stderr.strip()[-200:]})", file=sys.stderr)
                    return None
        try:
            return decode(on_disk, game_file=not file)
        except Exception as e:  # a broken file plays nothing, as in the game
            print(f"  {path}: {e}", file=sys.stderr)
            return None


# ---------------------------------------------------------------------------------------------
# The log.

class Voice:
    def __init__(self, e, when):
        self.id, self.kind, self.path, self.file = e["id"], e.get("kind", "world"), e["path"], e.get("file")
        self.start, self.gains, self.pitch = when, tuple(e["gains"]), float(e.get("pitch", 1.0))
        self.loop, self.at, self.fade = bool(e.get("loop")), float(e.get("at", 0.0)), float(e.get("fade", 0.0))
        self.changes = []  # (time, "gains" | "pitch", value)
        self.stop = None   # (time, fade seconds)


def read_log(path: pathlib.Path):
    header, voices, bad = {}, {}, 0
    with open(path, encoding="utf-8") as f:
        lines = [line for line in f if line.strip()]
    for line in lines:
        try:
            e = json.loads(line)
        except json.JSONDecodeError:
            bad += 1  # (a capture cut short ends in half a line)
            continue
        if e.get("ev") == "log":
            header = e
    fps = header.get("fps")

    def when(e):
        # Exactly frame / fps on a capture's clock (t is rounded to the microsecond).
        return e["frame"] / fps if fps else e["t"]

    for line in lines:
        try:
            e = json.loads(line)
        except json.JSONDecodeError:
            continue
        ev = e.get("ev")
        if ev == "play":
            voices[e["id"]] = Voice(e, when(e))
        elif ev in ("gains", "pitch", "stop"):
            v = voices.get(e["id"])
            if v is None or v.stop is not None:
                continue
            if ev == "gains":
                v.changes.append((when(e), "gains", tuple(e["gains"])))
            elif ev == "pitch":
                v.changes.append((when(e), "pitch", float(e["pitch"])))
            else:
                v.stop = (when(e), float(e.get("fade", 0.01)))
    return header, list(voices.values()), bad


# ---------------------------------------------------------------------------------------------
# Mixing.

def hermite(x0, x1, x2, x3, t):
    """ta_audio's dsp::hermite (Catmull-Rom)."""
    c1 = 0.5 * (x2 - x0)
    c2 = x0 - 2.5 * x1 + 2.0 * x2 - 0.5 * x3
    c3 = 0.5 * (x3 - x0) + 1.5 * (x1 - x2)
    return ((c3 * t + c2) * t + c1) * t + x1


def render_voice(v: Voice, sound, place, n_out: int, ramp: int, bus: np.ndarray):
    """Adds voice `v` to `bus` (n_out x 2). `place(t)` is a capture time's output sample (float)."""
    rate, x = sound
    frames = len(x)
    if frames == 0:
        return 0
    s0 = round(place(v.start))
    end = n_out if v.stop is None else min(n_out, round(place(v.stop[0])) + max(1, round(v.stop[1] * RATE)))
    if s0 >= n_out or end <= max(s0, 0):
        return 0
    # The source position at each output sample, piecewise by pitch.
    segments, pos, step = [], v.at * rate, rate / RATE * v.pitch
    last = s0
    for t, what, value in v.changes:
        if what != "pitch":
            continue
        at = max(round(place(t)), last)
        segments.append((last, pos, step))
        pos += (at - last) * step
        last, step = at, rate / RATE * value
    segments.append((last, pos, step))
    a = max(s0, 0)
    if not v.loop:
        # A one-shot plays while its position is inside the sound.
        for i, (s, p, st) in enumerate(segments):
            nxt = segments[i + 1][0] if i + 1 < len(segments) else None
            if st > 0:
                stop_at = s + math.ceil((frames - p) / st) if p < frames else s
                if nxt is None or stop_at <= nxt:
                    end = min(end, stop_at)
                    break
        if end <= a:
            return 0
    m = np.arange(a, end, dtype=np.float64)
    p = np.empty_like(m)
    for i, (s, p0, st) in enumerate(segments):
        nxt = segments[i + 1][0] if i + 1 < len(segments) else end
        sel = (m >= s) & (m < nxt) if i > 0 else (m < nxt)
        p[sel] = p0 + (m[sel] - s) * st
    idx = np.floor(p).astype(np.int64)
    frac = (p - idx).astype(np.float32)[:, None]
    if v.loop:
        taps = [x[np.mod(idx + k, frames)] for k in (-1, 0, 1, 2)]
    else:
        padded = np.concatenate([np.zeros((1, x.shape[1]), np.float32), x, np.zeros((3, x.shape[1]), np.float32)])
        taps = [padded[np.clip(idx + 1 + k, 0, frames + 3)] for k in (-1, 0, 1, 2)]
    y = hermite(*taps, frac)
    # Gains: the start's, then each change ramped over a block (of several changes in one frame
    # the last counts, as in the mixer; a ramp is cut short by the next change).
    targets = []
    for t, what, value in v.changes:
        if what != "gains":
            continue
        at = max(round(place(t)), s0)
        if targets and targets[-1][0] == at:
            targets[-1] = (at, value)
        else:
            targets.append((at, value))
    xs, gl, gr = [float(s0)], [v.gains[0]], [v.gains[1]]
    for i, (at, value) in enumerate(targets):
        nxt = targets[i + 1][0] if i + 1 < len(targets) else math.inf
        if at > xs[-1]:
            xs.append(float(at))
            gl.append(gl[-1])
            gr.append(gr[-1])
        xs.append(float(min(at + ramp, nxt)))
        gl.append(value[0])
        gr.append(value[1])
    env_l = np.interp(m, xs, gl)
    env_r = np.interp(m, xs, gr)
    env = np.ones_like(m)
    if v.fade > 0:
        env *= np.clip((m - s0) / (v.fade * RATE), 0.0, 1.0)
    if v.stop is not None:
        ss = place(v.stop[0])
        env *= np.clip(1.0 - (m - ss) / max(1.0, v.stop[1] * RATE), 0.0, 1.0)
    if y.shape[1] == 1:
        bus[a:end, 0] += y[:, 0] * env_l * env
        bus[a:end, 1] += y[:, 0] * env_r * env
    else:
        bus[a:end, 0] += y[:, 0] * env_l * env
        bus[a:end, 1] += y[:, 1] * env_r * env
    return 1


def sliding_min(a: np.ndarray, w: int):
    """out[n] = min(a[n : n + w]) (past the end: 1)."""
    p, m = 1, np.concatenate([a, np.ones(w)])
    while p * 2 <= w:
        m = np.minimum(m, np.concatenate([m[p:], np.ones(p)]))
        p *= 2
    return np.minimum(m[:len(a)], m[w - p:w - p + len(a)])


def limit(x: np.ndarray, ceiling: float, lookahead: int, release_s: float):
    """Look-ahead soft limiter: the gain comes down smoothly over `lookahead` samples before a
    peak (never letting it past `ceiling`) and recovers exponentially. Returns (y, lowest gain)."""
    n = len(x)
    pad = np.zeros((lookahead, 2))
    xp = np.concatenate([pad, x, pad])
    peak = np.abs(xp).max(axis=1)
    need = np.minimum(1.0, ceiling / np.maximum(peak, 1e-12))
    h = sliding_min(need, lookahead + 1)
    # Release: depth d[n] = max(1 - h[n], d[n - 1] r), all at once in logs.
    log_r = -1.0 / (release_s * RATE)
    k = np.arange(len(h), dtype=np.float64)
    with np.errstate(divide="ignore"):
        log_e = np.log(1.0 - h)
    d = np.exp(k * log_r + np.maximum.accumulate(log_e - k * log_r))
    g = 1.0 - d
    # Attack: the mean over the last `lookahead` samples, which is never above what any of them
    # needs (each window's minimum looked that far ahead).
    c = np.concatenate([[0.0], np.cumsum(g)])
    lo = np.maximum(np.arange(1, len(g) + 1) - lookahead, 0)
    gs = (c[1:] - c[lo]) / (np.arange(1, len(g) + 1) - lo)
    y = xp * gs[:, None]
    return y[lookahead:lookahead + n], float(gs[lookahead:lookahead + n].min()) if n else 1.0


def stretch(x: np.ndarray, factor: float):
    """Plays `x` `factor` times slower (cubic resampling, as the game's mixer)."""
    n = round(len(x) * factor)
    p = np.arange(n) / factor
    idx = np.floor(p).astype(np.int64)
    frac = (p - idx)[:, None]
    xp = np.concatenate([np.zeros((1, 2)), x, np.zeros((3, 2))])
    taps = [xp[np.clip(idx + 1 + k, 0, len(x) + 3)] for k in (-1, 0, 1, 2)]
    return hermite(*taps, frac)


def write_wav(path: pathlib.Path, y: np.ndarray):
    pcm = np.clip(np.round(y * 32767.0), -32768, 32767).astype("<i2")
    path.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(path), "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(pcm.tobytes())


def kinds(text: str):
    out = {k.strip().lower() for k in text.split(",") if k.strip()}
    unknown = out - set(KINDS)
    if unknown:
        raise argparse.ArgumentTypeError(f"unknown kinds {sorted(unknown)} (kinds: {', '.join(KINDS)})")
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0], formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("log", type=pathlib.Path)
    ap.add_argument("out", type=pathlib.Path)
    ap.add_argument("--from", dest="start", type=float, default=0.0, help="the span's start, seconds of the capture's clock")
    ap.add_argument("--seconds", type=float, default=None, help="the span's length on the capture's clock (default: to the log's end)")
    ap.add_argument("--slowmo", type=float, default=1.0, help="the picture plays the capture this many times slower")
    ap.add_argument("--tape", action="store_true", help="slow the sounds themselves with the picture (lower, longer)")
    ap.add_argument("--skip", type=kinds, default=kinds("interface,alert,narration,movie,music"))
    ap.add_argument("--with", dest="also", type=kinds, default=set(), help="kinds to mix after all")
    ap.add_argument("--gain", type=float, default=0.5, help="the sum's scale before the limiter")
    ap.add_argument("--kind-gain", action="append", default=[], help="KIND=G: a kind louder or quieter")
    ap.add_argument("--ceiling", type=float, default=-1.0, help="the limiter's ceiling, dBFS")
    ap.add_argument("--quiet", action="store_true")
    ap.add_argument("--mod", action="append", default=[], help="a mod's folder the capture had on (its sounds; repeatable, in load order)")
    ap.add_argument("--tools", type=pathlib.Path, default=pathlib.Path(os.environ.get("TA_TOOLS") or TOOLS), help="ta-tools (it ships beside the game)")
    a = ap.parse_args(argv)
    if a.slowmo <= 0:
        sys.exit("--slowmo must be above 0")
    if not a.tools.exists():
        sys.exit(f"no ta-tools at {a.tools}: build it (cargo build --release -p ta_tools) or give --tools")

    header, voices, bad = read_log(a.log)
    if not header:
        print(f"{a.log}: no header line; taking t as the clock", file=sys.stderr)
    fps = header.get("fps")
    seconds = a.seconds if a.seconds is not None else max(0.0, log_ends(voices) - a.start)
    # The output: the span at the picture's pace (tape: at the capture's, stretched afterwards).
    pace = 1.0 if a.tape else a.slowmo
    n_out = max(0, round(seconds * pace * RATE))
    ramp = min(RAMP, round(RATE / fps)) if fps else RAMP
    place = lambda t: (t - a.start) * pace * RATE  # noqa: E731
    skip = a.skip - a.also
    kind_gain = {}
    for kv in a.kind_gain:
        k, _, g = kv.partition("=")
        kind_gain[kinds(k).pop()] = float(g)

    sounds = Sounds(a.log.parent, a.tools.resolve(), a.mod)
    buses = {}
    mixed, skipped, missing = {}, {}, set()
    for v in voices:
        if v.kind in skip:
            skipped[v.kind] = skipped.get(v.kind, 0) + 1
            continue
        if round(place(v.start)) >= n_out:
            continue
        if v.stop is not None and round(place(v.stop[0])) + round(v.stop[1] * RATE) < 0:
            continue
        sound = sounds.get(v.path, v.file)
        if sound is None:
            missing.add(v.path)
            continue
        bus = buses.setdefault(v.kind, np.zeros((n_out, 2)))
        if render_voice(v, sound, place, n_out, ramp, bus):
            mixed[v.kind] = mixed.get(v.kind, 0) + 1
    total = np.zeros((n_out, 2))
    for kind, bus in buses.items():
        total += bus * kind_gain.get(kind, 1.0)
    total *= a.gain
    if a.tape and a.slowmo != 1.0:
        total = stretch(total, a.slowmo)
    raw_peak = float(np.abs(total).max()) if len(total) else 0.0
    ceiling = 10 ** (a.ceiling / 20.0)
    y, lowest = limit(total, ceiling, lookahead=round(0.005 * RATE), release_s=0.15)
    write_wav(a.out, y)
    if not a.quiet:
        db = lambda g: f"{20 * math.log10(g):+.1f} dB" if g > 0 else "-inf dB"  # noqa: E731
        what = ", ".join(f"{n} {k}" for k, n in sorted(mixed.items())) or "nothing"
        left = ", ".join(f"{n} {k}" for k, n in sorted(skipped.items()))
        print(f"{a.out.name}: {len(y) / RATE:.2f} s from {a.start:.3f} s of the capture"
              f"{f' at 1/{a.slowmo:g} speed' + (' (tape)' if a.tape else '') if a.slowmo != 1 else ''}: {what}"
              f"{f' (left out: {left})' if left else ''}; peak {db(raw_peak)} before the limiter,"
              f" {db(lowest)} at its lowest")
        if missing:
            print(f"  missing: {', '.join(sorted(missing))}")
        if bad:
            print(f"  {bad} unreadable line(s) in the log")
    return 0


if __name__ == "__main__":
    sys.exit(main())
