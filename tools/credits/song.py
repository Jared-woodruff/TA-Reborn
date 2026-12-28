#!/usr/bin/env python3
"""The credits' song: "The War Reborn" by Hadal Static (its second recording, "2.0"; used with
permission, see assets/reborn/music/NOTICE.txt). From the band's file (not in the repository) this
writes the song the game ships, assets/reborn/music/the_war_reborn.ogg (Ogg Vorbis, quality 8), and
its cue sheet, apps/ta_game/credits/song.toml, which the credits' film (credits_show.rs) is cut to:

* the beats, tracked through the whole song (it was played, not programmed: it drifts from 136 to
  143 a minute): dynamic programming over the onset envelope (Ellis 2007);
* the moments the film lands on, measured where the low end or the whole leaps or falls: the band
  coming in, the sections, the breaks and what comes back after them, the last hit;
* the film's parts (PARTS below: which moments an act runs between) and in each of them the cuts:
  the beats its shots begin on, two bars apart or nearly, chosen so that they fall where the music
  itself turns (the drums' and the bass's leaps, the sound's colour changing).

    python tools/credits/song.py <the recording> [--no-ogg] [--table]

(From the repository root; ffmpeg on the PATH, numpy.) --table prints every beat with its accent.
"""
import argparse
import os
import subprocess

import numpy as np

ROOT = os.path.normpath(os.path.join(os.path.dirname(__file__), '..', '..'))
OGG = os.path.join(ROOT, 'assets', 'reborn', 'music', 'the_war_reborn.ogg')
CUE = os.path.join(ROOT, 'apps', 'ta_game', 'credits', 'song.toml')
# The path the game reads it by (assets/reborn is mounted over the install).
GAME_PATH = 'music/the_war_reborn.ogg'

# The tempo the beat tracker expects.
BPM = 139.5
# The playback gain (dB): the recording is mastered at -10.5 LUFS, TA's own music at -13 to -17.
GAIN_DB = -3.5

# The moments: about when (they are looked for an eighth of a second round that), whether the sound leaps or falls
# there, and whether that is told by its low end (the kick and the bass) or by all of it.
MOMENTS = [
    ('note', 0.10, 'leap', 'whole'),        # the first note
    ('low', 9.69, 'leap', 'low'),           # the low hits begin, and end
    ('hush', 11.44, 'fall', 'low'),
    ('band', 16.73, 'leap', 'low'),         # the band comes in
    ('beat', 23.74, 'leap', 'low'),         # the beat begins
    ('second', 38.77, 'leap', 'low'),       # the next section
    ('third', 59.67, 'leap', 'low'),        # and the next
    ('pause', 88.17, 'leap', 'low'),        # the last stroke before the break
    ('fourth', 90.70, 'leap', 'whole'),     # all of it back at once
    ('held', 131.99, 'leap', 'low'),        # the last stroke before one long note
    ('fifth', 136.99, 'leap', 'low'),       # the strokes after it
    ('breath', 139.50, 'fall', 'low'),
    ('again', 142.11, 'leap', 'low'),
    ('second_breath', 146.27, 'fall', 'low'),
    ('back', 148.90, 'leap', 'low'),
    ('fill', 150.77, 'fall', 'low'),
    ('sixth', 152.44, 'leap', 'low'),       # the loudest of it
    ('last_held', 182.79, 'leap', 'low'),   # the last long note
    ('hits', 191.17, 'leap', 'low'),
    ('last_breath', 193.68, 'fall', 'low'),
    ('last', 194.79, 'leap', 'low'),
    ('final', 199.97, 'leap', 'low'),       # the last two strokes, and the end
    ('final_second', 200.26, 'leap', 'low'),
    ('stop', 200.76, 'fall', 'whole'),
]

# The film's parts: which moment each begins and ends at (or so many beats after one); how its cuts are found (over so
# many beats a shot, or on the moments named); and how many of its last beats the doors have, shut before the next (or
# where they shut).
PARTS = [
    ('prologue', 'note', 'band', None, 0),
    ('one', 'band', 'second', 8, 4),
    ('two', 'second', 'third', 8, 4),
    ('three', 'third', 'fourth', 8, 'pause'),
    ('four', 'fourth', ('held', 2), 8, 'held'),
    ('space', ('held', 2), 'fifth', None, 0),
    ('five', 'fifth', 'sixth', ['fifth', 'again', 'second_breath'], 'fill'),
    ('six', 'sixth', 'last_held', 8, 4),
    ('finale', 'last_held', 'stop', None, 0),
]


def decode(path, rate):
    raw = subprocess.run(['ffmpeg', '-v', 'error', '-i', path, '-map', '0:a', '-ac', '1', '-ar', str(rate), '-f', 'f32le', '-'],
                         capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.float32).astype(np.float64)


def track(path):
    """The beats (seconds)."""
    rate, hop, win = 22050, 256, 2048
    a = decode(path, rate).astype(np.float32)
    n = (len(a) - win) // hop
    spec = np.empty((n, win // 2 + 1), np.float32)
    window = np.hanning(win).astype(np.float32)
    for c in range(0, n, 4000):
        at = np.arange(win)[None, :] + hop * np.arange(c, min(n, c + 4000))[:, None]
        spec[c:c + at.shape[0]] = np.abs(np.fft.rfft(a[at] * window, axis=1))
    logspec = np.log1p(spec * 20)
    onset = np.maximum(np.diff(logspec, axis=0, prepend=logspec[:1]), 0).sum(1)
    k = 64
    onset = onset - np.convolve(onset, np.ones(k) / k, mode='same')
    onset = np.maximum(onset, 0) / (onset.std() + 1e-9)
    fps = rate / hop
    period = 60 / BPM * fps
    score = onset.copy()
    back = np.full(n, -1)
    lo, hi = int(round(period / 2)), int(round(period * 2))
    offsets = np.arange(-hi, -lo + 1)
    penalty = -400.0 * np.log(-offsets / period) ** 2
    for i in range(hi, n):
        came = score[i + offsets] + penalty
        j = int(np.argmax(came))
        if came[j] > 0:
            score[i] = onset[i] + came[j]
            back[i] = i + offsets[j]
    tail = np.arange(n - int(period * 2), n)
    i = int(tail[np.argmax(score[tail])])
    beats = []
    while i >= 0:
        beats.append(i)
        i = back[i]
    return np.array(beats[::-1]) / fps


class Levels:
    """The song's levels over time, in 2 ms steps: its low end, and all of it; and its colour."""

    FPS = 500

    def __init__(self, path):
        self.rate = 24000
        self.x = decode(path, self.rate)
        self.length = len(self.x) / self.rate
        spectrum, freq = np.fft.rfft(self.x), np.fft.rfftfreq(len(self.x), 1 / self.rate)
        keep = 1 / (1 + np.exp(np.clip(-(freq - 35) / 2.8, -60, 60))) / (1 + np.exp(np.clip((freq - 130) / 6.5, -60, 60)))
        self.low = self.envelope(np.fft.irfft(spectrum * keep, len(self.x)))
        self.whole = self.envelope(self.x)

    def envelope(self, x):
        n = int(self.rate * 0.024)
        return np.sqrt(np.convolve(x * x, np.ones(n) / n, 'same'))[::self.rate // self.FPS]

    @staticmethod
    def db(e):
        return 20 * np.log10(e + 1e-6)

    def step(self, e, i, k=25):
        """How much louder (dB) the 50 ms from step `i` on are than those before it."""
        return self.db(e[i:i + k].mean()) - self.db(e[i - k:i].mean())

    def moment(self, near, how, which):
        """The time close to `near` where the level leaps (or falls) the most."""
        e = self.low if which == 'low' else self.whole
        sign = 1 if how == 'leap' else -1
        steps = range(max(int((near - 0.125) * self.FPS), 25), min(int((near + 0.125) * self.FPS), len(e) - 25))
        return max(steps, key=lambda i: sign * self.step(e, i)) / self.FPS

    def bands(self, t, n=4096):
        """The spectrum at `t` in thirds of an octave (dB)."""
        i = max(int(t * self.rate), 0)
        s = self.x[i:i + n]
        s = np.pad(s, (0, n - len(s))) * np.hanning(n)
        spec, freq = np.abs(np.fft.rfft(s)), np.fft.rfftfreq(n, 1 / self.rate)
        edges = 60 * 2 ** (np.arange(0, 22) / 3)
        return np.array([self.db(np.sqrt((spec[(freq >= a) & (freq < b)] ** 2).mean())) for a, b in zip(edges[:-1], edges[1:])])

    def accent(self, t):
        """How much the music turns at a beat: its colour's change over it, and its low end's leap (0 none, 1 much)."""
        change = np.abs(self.bands(t + 0.05) + self.bands(t + 0.20) - self.bands(t - 0.38) - self.bands(t - 0.20)).mean() / 2
        i = int(t * self.FPS)
        leap = max((self.step(self.low, j) for j in range(max(i - 30, 25), min(i + 30, len(self.low) - 25), 5)), default=0.0)
        return float(np.clip((change - 2.0) / 4.0, 0, 1) * 0.6 + np.clip(leap / 20.0, 0, 1) * 0.4)


def cuts(beats, accents, start, end, every):
    """The beats a part's shots begin on: the first at its start, then `every` beats or nearly, where the accents are."""
    first = int(np.argmin(np.abs(beats - start)))
    last = int(np.argmin(np.abs(beats - end)))
    cost = {0: 0.0, 1: 0.28, 2: 0.7}
    best, back = {first: 0.0}, {}
    for k in range(first + 1, last + 1):
        ways = []
        for apart in range(every - 2, every + 3):
            if k - apart in best:
                ways.append((best[k - apart] + (accents[k] if k < last else 0.0) - cost[abs(apart - every)], k - apart))
        if ways:
            best[k], back[k] = max(ways)
    chosen = [last]
    while chosen[-1] != first:
        chosen.append(back[chosen[-1]])
    return chosen[::-1]


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument('recording')
    args.add_argument('--no-ogg', action='store_true')
    args.add_argument('--table', action='store_true')
    args = args.parse_args()

    beats, levels = track(args.recording), Levels(args.recording)
    moments = {name: levels.moment(near, how, which) for name, near, how, which in MOMENTS}
    # (The beats said to be where the moments are: a drop is on its beat, whatever the tracker made of it.)
    for t in moments.values():
        k = int(np.argmin(np.abs(beats - t)))
        if abs(beats[k] - t) < 0.12:
            beats[k] = t
    accents = np.array([levels.accent(t) for t in beats])
    if args.table:
        for k, (t, a) in enumerate(zip(beats, accents)):
            print(f'{k:4d} {t:8.3f} {a:5.2f} {"#" * int(a * 40)}')

    def at(when):
        if isinstance(when, str):
            return moments[when]
        moment, after = when
        return beats[int(np.argmin(np.abs(beats - moments[moment]))) + after]

    parts = []
    for name, start, end, how, doors in PARTS:
        a, b = at(start), at(end)
        # (Where its last shot ends: where its doors shut, or with the part.)
        shut = b
        if isinstance(doors, str):
            shut = moments[doors]
        elif doors:
            shut = beats[int(np.argmin(np.abs(beats - b))) - doors]
        if isinstance(how, int):
            places = [beats[k] for k in cuts(beats, accents, a, shut, how)]
            places[0], places[-1] = a, shut
        else:
            places = [at(m) for m in how or [start]] + [shut]
        parts.append((name, places, (shut, b) if doors else None))
        gaps = ' '.join(f'{y - x:.2f}' for x, y in zip(places, places[1:]))
        print(f'{name:9s} {a:7.2f} to {b:7.2f}: {len(places) - 1:2d} shots of {gaps}' + (f'; the doors {b - shut:.2f}' if doors else ''))

    with open(CUE, 'w', encoding='utf-8', newline='\n') as f:
        w = lambda line='': f.write(line + '\n')
        w('# The credits\' song: "The War Reborn" by Hadal Static, (c) Hadal Static, used with permission')
        w('# in TA Reborn (assets/reborn/music/NOTICE.txt). Written by tools/credits/song.py from the band\'s')
        w('# recording; the credits\' film (credits_show.rs) is cut to it. Seconds of the song.')
        w(f'path = "{GAME_PATH}"')
        w(f'length = {levels.length:.3f}')
        w(f'gain_db = {GAIN_DB}')
        w('# Every beat.')
        w('beats = [')
        for k in range(0, len(beats), 12):
            w('    ' + ' '.join(f'{t:.3f},' for t in beats[k:k + 12]))
        w(']')
        w()
        w('# The moments the film lands on.')
        w('[moments]')
        for name, *_ in MOMENTS:
            w(f'{name} = {moments[name]:.3f}')
        w()
        w('# The film\'s parts: where the shots of each begin (the last: where the last of them ends), and when the doors shut')
        w('# after them and open on the next.')
        for name, places, doors in parts:
            w('[[part]]')
            w(f'id = "{name}"')
            w('cuts = [' + ', '.join(f'{t:.3f}' for t in places) + ']')
            if doors:
                w(f'doors = [{doors[0]:.3f}, {doors[1]:.3f}]')
    print(f'{len(beats)} beats, {levels.length:.2f} s: {os.path.relpath(CUE, ROOT)}')

    if not args.no_ogg:
        # (No tags but whose it is: the band's file carries its maker's.)
        subprocess.run(['ffmpeg', '-v', 'error', '-y', '-i', args.recording, '-map', '0:a', '-map_metadata', '-1',
                        '-metadata', 'TITLE=The War Reborn', '-metadata', 'ARTIST=Hadal Static',
                        '-metadata', 'COPYRIGHT=(c) Hadal Static. Used with permission in TA Reborn.',
                        '-ar', '48000', '-ac', '2', '-c:a', 'libvorbis', '-q:a', '8', OGG], check=True)
        print(f'{os.path.relpath(OGG, ROOT)}: {os.path.getsize(OGG) / 1e6:.2f} MB')


if __name__ == '__main__':
    main()
