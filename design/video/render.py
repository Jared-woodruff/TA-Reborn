"""Makes a picture of a template of this folder with your words in it, or a film of it coming and going, its ground
transparent so that it lies over your footage.

    python design/video/render.py lower-third --title "Kestrel" --words "Commander, Arm"
    python design/video/render.py lower-third --title "Kestrel" --words "Commander, Arm" --film 4 --out kestrel.webm
    python design/video/render.py thumbnail --picture my-battle.png --title "One base left" --words ""

The templates are the .html files beside this one: open one in a browser to see it, and look into it for the words it has
(data-word="title" is --title; given empty, as above, that line is left out). --blank leaves out every word, for an editor
that sets its own (with the typefaces of crates/ta_ui/fonts). --size 1280x720 and --scale 2 change the picture's size and
its fineness. A film is a .webm or a .mov (ProRes 4444), both with their transparency, or an .mp4 without; 60 pictures a
second unless --fps says otherwise.

Needs Python 3.9 or later and Chrome, Edge or Chromium (TA_BROWSER=<program> names another); for films ffmpeg too."""
import argparse
import base64
import json
import os
import pathlib
import re
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import time
import urllib.parse
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
# When everything that comes in is in its place, seconds, and how long before its end a film begins to go (template.css).
STANDS, GOES = 1.0, .38


def browser():
    named = os.environ.get("TA_BROWSER")
    if named:
        return named
    for name in ("google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "microsoft-edge", "chrome", "msedge"):
        if found := shutil.which(name):
            return found
    places = [pathlib.Path(root) / program for root in (os.environ.get(v, "") for v in ("ProgramFiles", "ProgramFiles(x86)", "LocalAppData")) if root
              for program in ("Google/Chrome/Application/chrome.exe", "Microsoft/Edge/Application/msedge.exe", "Chromium/Application/chrome.exe")]
    places += [pathlib.Path(f"/Applications/{name}.app/Contents/MacOS/{name}") for name in ("Google Chrome", "Microsoft Edge", "Chromium")]
    for place in places:
        if place.exists():
            return str(place)
    sys.exit("no Chrome, Edge or Chromium found: name one in TA_BROWSER")


class Page:
    """A page in a browser without a window, told what to do over its debugging connection."""

    def __init__(self, width, height, scale):
        self.said = 0
        self.profile = tempfile.mkdtemp(prefix="ta-template-")
        self.process = subprocess.Popen([browser(), "--headless=new", "--remote-debugging-port=0", f"--user-data-dir={self.profile}", "--no-first-run", "--no-default-browser-check",
                                         "--hide-scrollbars", "--allow-file-access-from-files", "--force-color-profile=srgb", "about:blank"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        port = self.wait(lambda: (pathlib.Path(self.profile) / "DevToolsActivePort").read_text().split()[0])
        page = self.wait(lambda: next(t for t in json.load(urllib.request.urlopen(f"http://127.0.0.1:{port}/json/list")) if t["type"] == "page"))
        address = urllib.parse.urlsplit(page["webSocketDebuggerUrl"])
        self.line = socket.create_connection((address.hostname, address.port), timeout=60)
        self.line.sendall((f"GET {address.path} HTTP/1.1\r\nHost: {address.netloc}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
                           f"Sec-WebSocket-Key: {base64.b64encode(os.urandom(16)).decode()}\r\nSec-WebSocket-Version: 13\r\n\r\n").encode())
        self.read = self.line.makefile("rb")
        while self.read.readline().strip():
            pass
        self.tell("Emulation.setDeviceMetricsOverride", width=width, height=height, deviceScaleFactor=scale, mobile=False)
        self.tell("Emulation.setDefaultBackgroundColorOverride", color={"r": 0, "g": 0, "b": 0, "a": 0})

    def wait(self, look):
        until = time.monotonic() + 30
        while True:
            try:
                return look()
            except (OSError, StopIteration, IndexError, ValueError):
                if self.process.poll() is not None or time.monotonic() > until:
                    sys.exit("the browser did not start")
                time.sleep(.05)

    def message(self):
        """The next thing the browser says."""
        whole = b""
        while True:
            head = self.read.read(2)
            size = head[1] & 127
            if size > 125:
                size, = struct.unpack(">H" if size == 126 else ">Q", self.read.read(2 if size == 126 else 8))
            part, kind = self.read.read(size), head[0] & 15
            if kind < 3:
                whole += part
                if head[0] & 128:
                    return json.loads(whole)

    def tell(self, what, **how):
        self.said += 1
        words = json.dumps({"id": self.said, "method": what, "params": how}).encode()
        size = bytes([128 | len(words)]) if len(words) < 126 else bytes([254]) + struct.pack(">H", len(words)) if len(words) < 65536 else bytes([255]) + struct.pack(">Q", len(words))
        # (A client's words go out masked: with noughts, which leave them as they are.)
        self.line.sendall(b"\x81" + size + bytes(4) + words)
        while True:
            answer = self.message()
            if answer.get("id") == self.said:
                if "error" in answer:
                    sys.exit(f"{what}: {answer['error']['message']}")
                return answer["result"]

    def run(self, script):
        return self.tell("Runtime.evaluate", expression=script, awaitPromise=True, returnByValue=True)["result"].get("value")

    def open(self, address):
        self.tell("Page.navigate", url=address)
        until = time.monotonic() + 30
        while not self.run("location.href !== 'about:blank' && document.readyState === 'complete'"):
            if time.monotonic() > until:
                sys.exit(f"{address} never came")
            time.sleep(.02)
        self.run("Promise.resolve(globalThis.ready).then(() => true)")

    def picture(self, at):
        """The page `at` seconds into its film, as a PNG."""
        self.run(f"globalThis.show?.({at}); new Promise(then => requestAnimationFrame(() => then(true)))")
        return base64.b64decode(self.tell("Page.captureScreenshot", format="png")["data"])

    def close(self):
        try:
            self.tell("Browser.close")
            self.process.wait(10)
        except (OSError, subprocess.TimeoutExpired, IndexError, ValueError):
            self.process.kill()
        for _ in range(40):
            shutil.rmtree(self.profile, ignore_errors=True)
            if not os.path.exists(self.profile):
                break
            time.sleep(.1)


def size_of(template):
    """The size a template is made for, which its title tells."""
    found = re.search(r"<title>.*?(\d+) × (\d+)", template.read_text(encoding="utf-8"))
    return (int(found[1]), int(found[2])) if found else (1920, 1080)


def pictures_of(template):
    """The pictures a template has a place for."""
    return set(re.findall(r'data-picture="([^"]+)"', template.read_text(encoding="utf-8")))


def address(template, words, film=None, blank=False):
    asked = dict(words)
    if film:
        asked["film"] = f"{film:g}"
    if blank:
        asked["blank"] = "1"
    return template.as_uri() + ("?" + urllib.parse.urlencode(asked, quote_via=urllib.parse.quote) if asked else "")


def render(template, out, words=None, size=None, scale=1, film=None, fps=60, blank=False):
    """`template` (its name, or a file) with `words` as the picture or the film `out`."""
    template = pathlib.Path(template).resolve() if str(template).endswith(".html") else HERE / f"{template}.html"
    out = pathlib.Path(out)
    out.parent.mkdir(parents=True, exist_ok=True)
    pictures = pictures_of(template)
    page = Page(*(size or size_of(template)), scale)
    try:
        page.open(address(template, {name: value for name, value in (words or {}).items() if name not in pictures}, film, blank))
        for name in pictures.intersection(words or {}):
            # (A file beside whoever asks, not beside the template.)
            file = pathlib.Path(words[name]).resolve().as_uri() if words[name] else ""
            if not page.run(f"putPicture({json.dumps(name)}, {json.dumps(file)})"):
                sys.exit(f"{words[name]} is no picture that can be shown")
        if not film:
            out.write_bytes(page.picture(60))
            return
        coded = {".webm": ["-c:v", "libvpx-vp9", "-pix_fmt", "yuva420p", "-crf", "22", "-b:v", "0", "-auto-alt-ref", "0", "-row-mt", "1"],
                 ".mov": ["-c:v", "prores_ks", "-profile:v", "4444", "-pix_fmt", "yuva444p10le"],
                 ".mp4": ["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "17", "-movflags", "+faststart"]}.get(out.suffix.lower())
        if not coded:
            sys.exit("a film is a .webm, a .mov or an .mp4")
        making = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "image2pipe", "-framerate", str(fps), "-c:v", "png", "-i", "-", *coded, str(out)], stdin=subprocess.PIPE)
        resting = None
        for k in range(round(film * fps)):
            at = k / fps
            still = STANDS <= at < film - GOES
            picture = resting if still and resting else page.picture(at)
            resting = picture if still else None
            making.stdin.write(picture)
        making.stdin.close()
        if making.wait():
            sys.exit("ffmpeg could not make the film")
    finally:
        page.close()


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("template", help=", ".join(sorted(f.stem for f in HERE.glob("*.html"))))
    p.add_argument("--out")
    p.add_argument("--size")
    p.add_argument("--scale", type=float, default=1)
    p.add_argument("--film", type=float)
    p.add_argument("--fps", type=int, default=60)
    p.add_argument("--blank", action="store_true")
    a, rest = p.parse_known_args()
    if len(rest) % 2 or not all(name.startswith("--") for name in rest[::2]):
        p.error("words are given as --title \"…\" --words \"…\"")
    words = {name[2:]: value for name, value in zip(rest[::2], rest[1::2])}
    out = a.out or f"{pathlib.Path(a.template).stem}.{'webm' if a.film else 'png'}"
    render(a.template, out, words, tuple(map(int, a.size.lower().split("x"))) if a.size else None, a.scale, a.film, a.fps, a.blank)
    print(out)


if __name__ == "__main__":
    main()
