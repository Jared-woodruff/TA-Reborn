"""Sums up the benchmark's reports (`ta-reborn --benchmark <report.json>`, the launcher's in
`%APPDATA%\\TA Reborn\\benchmarks`): each part (its passes on the graphics card), each level of the
settings test, each size of the war that grows, each round of a stress test, the reference pass,
the effects test and the memory, in figures to set `ta_config::benchmark`'s `reference` by (the
reference pass's graphics card time, a tick of ten thousand units, the reference pass's work
besides the simulation).

    python tools/benchmark/summary.py <report.json>...
"""
import json
import math
import sys


def by_size(war, of):
    """What `of` came to at each size of the war, by the units there were: never less in a larger battle than in a
    smaller one (`Report::by_size`)."""
    points, most = [], 0.0
    for step in war:
        units, ms = step["stats"]["units"], step["stats"][of]
        most = max(most, ms)
        if ms > 0.0 and (not points or units > points[-1][0]):
            points.append((units, most))
    return points


def on_the_line(points, x):
    """`y` at `x` on a line through `points`, in logarithms: between the two either side of it, past the ends as the
    two there go on."""
    points = [(math.log(a), math.log(b)) for a, b in points]
    x = math.log(x)
    k = min(max(sum(1 for p in points if p[0] < x), 1), len(points) - 1)
    (x0, y0), (x1, y1) = points[k - 1], points[k]
    return math.exp(y0 + (y1 - y0) * (x - x0) / (x1 - x0))


def held(stats):
    """What of a frame's work was the simulation's, ms (`Stats::sim_ms`)."""
    return stats["held_ms"] if "held_ms" in stats else stats["tick_ms"] * stats["ticks_per_second"] / max(stats["fps"], 1.0)


def tick_at(war, units=10_000):
    """A tick of a battle of so many units, ms, as the scores compare them (`Report::tick_at`)."""
    points = by_size(war, "tick_ms")
    return on_the_line(points, units) if len(points) > 1 else points[0][1] * (units / points[0][0]) ** 1.2


def battle(war, fps=60):
    """The largest battle in which nine frames of ten come in time for `fps` a second (`Report::battle`, not rounded)."""
    points = by_size(war, "frame_p90")
    return on_the_line([(ms, units) for units, ms in points], 1000.0 / fps) if len(points) > 1 else points[0][0]


def main():
    for path in sys.argv[1:]:
        with open(path, encoding="utf-8") as f:
            r = json.load(f)
        content = r.get("content", 0)
        print(f"== {path}: {r.get('mode', 'full')} run, content {content}, {r['width']}x{r['height']}, {r['tested_msaa']}x antialiasing, reference pass at {r.get('reference_scale', 0):.2f}, memory {r['memory']}, other programs {r.get('others') or 0:.2f} threads")
        for p in r["parts"]:
            s = p["stats"]
            print(f"  {p['id']:9} fps {s['fps']:6.1f}  1% {s['low1']:6.1f}  0.1% {s['low01']:6.1f}  stutters {s.get('hitches', 0):3}  cpu {s['cpu_ms']:5.2f}  gpu {s['gpu_ms']:5.2f}  tick {s['tick_ms']:5.2f} ({s['ticks_per_second']:4.1f}/s)  units {s['units']}")
            if p.get("passes"):
                print("            " + ", ".join(f"{q['pass']} {q['ms']:.2f}" for q in p["passes"]))
        for level in r["levels"]:
            s = level["stats"]
            print(f"  {level['level']:9} fps {s['fps']:6.1f}  1% {s['low1']:6.1f}  cpu {s['cpu_ms']:5.2f}  gpu {s['gpu_ms']:5.2f}  frames {s['frames']}")
        for step in r.get("war") or []:
            s = step["stats"]
            print(f"  {step['units']:6} units  fps {s['fps']:6.1f}  1% {s['low1']:6.1f}  cpu {s['cpu_ms']:5.2f}  gpu {s['gpu_ms']:5.2f}  tick {s['tick_ms']:5.2f} ({s['ticks_per_second']:4.1f}/s)  frames {s['frames']}")
        rounds = r.get("rounds") or []
        if rounds:
            print("  rounds: " + ", ".join(f"{s['fps']:.1f} ({s['low1']:.0f})" for s in rounds))
        s = r.get("reference")
        if s and s.get("frames"):
            prep = s["cpu_ms"] - held(s)
            print(f"  reference fps {s['fps']:6.1f}  1% {s['low1']:6.1f}  cpu {s['cpu_ms']:5.2f} (besides the simulation {prep:5.2f})  gpu {s['gpu_ms']:5.2f}  frames {s['frames']}")
        effects = r.get("effects") or []
        high = next((e["stats"]["gpu_ms"] for e in effects if e["effect"] == "high"), None)
        for e in effects:
            ms = e["stats"]["gpu_ms"]
            cost = f"  (costs {high - ms:5.2f})" if high is not None and e["effect"] != "high" else ""
            print(f"  effect {e['effect']:18} gpu {ms:5.2f}{cost}")
        if r.get("war"):
            print(f"  a tick of 10,000 units: {tick_at(r['war']):.2f} ms; smooth battles: {battle(r['war']):.0f} units, at 30 frames a second {battle(r['war'], 30):.0f}")
        largest = next((p for p in r["parts"] if p["id"] == ("swarm" if content == 2 else "cinder")), None)
        if largest and content < 3:
            print(f"  largest battle: {largest['stats']['tick_ms']:.2f} ms a tick for {largest['stats']['units']} units")


if __name__ == "__main__":
    main()
