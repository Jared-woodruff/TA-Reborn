"""Builds lang/<code>.toml from its translations so far and translated chunks, and checks it.

    python tools/i18n/merge.py <code> "<language name>" [--quiet]

Starts from lang/<code>.toml (when there is one), then takes every scratch/i18n/<code>/*.toml
(chunks: the numbers of scratch/i18n/chunks/ with the translations) over it, writes
lang/<code>.toml with every template string in the template's order, under its source files, and
reports: strings missing or left empty (MISSING), what cannot be right (PROBLEM: {placeholders}
that differ from the English, numbers of no string) and what looks wrong (LOOK: left in English,
capitals lost, too long for a button, a separator or a paragraph gone). Exit code 0 when nothing is
missing and nothing is a PROBLEM. A LOOK that is right as it is may stay.
"""
import json
import os
import re
import sys
import tomllib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from split import INDEX, ROOT, WORK, groups, quote  # noqa: E402

HEAD = '''# TA Reborn interface text. Copy template.toml to <code>.toml (e.g. de.toml), set the
# language's name and fill in the translations; empty ones keep the English. {name}
# placeholders stay as they are. `ta-tools i18n lang` adds new strings to every language.
'''
PLACEHOLDER = re.compile(r'\{[A-Za-z_][A-Za-z0-9_]*\}')
# Words that stay as they are in every language (BRIEF.md), and what is no word.
SAME = re.compile(r'\{[A-Za-z_][A-Za-z0-9_]*\}|\b(?:TA|Reborn|Total Annihilation|Cavedog|GOG(?:\.com)?|ModDB|Windows|Linux|macOS|Steam|Sofia Sans|Hadal Static|The War Reborn|Arm|Core|ARM|CORE|'
                  r'Ctrl|Shift|Alt|Enter|Escape|Esc|Tab|Space|Backspace|Delete|Insert|Home|End|PageUp|PageDown|F\d+|XP|GPU|CPU|HD|AI|FPS|DPI|MB|GB|KB|ms|px|Hz|Discord|GitHub|Vulkan|Direct3D|Metal|'
                  r'Supreme Commander|Forged Alliance|UEF|Cybran|Aeon|Seraphim|TOML|WebAssembly|FLAC|MP4|PNG|JPG|GIF|OK)\b|\+\w+|[\w.*/\\-]+\.(?:toml|tarep|tasav|ufo|hpi|gp3|ccx|exe|zip|rar|7z|wasm|fbi|tdf|com|org)\b')
CASELESS = ('zh', 'ja', 'ko', 'th', 'ar', 'he', 'hi')


def looks(code, english, own):
    """What looks wrong with a translation, in a few words each."""
    out = []
    bare = SAME.sub('', english)
    letters = [c for c in bare if c.isalpha()]
    if own == english and len(letters) > 3 and ' ' in bare.strip():
        out.append('left in English')
    if letters and all(c.isupper() for c in letters) and len(letters) > 2 and not code.startswith(CASELESS):
        low = [c for c in SAME.sub('', own) if c.islower()]
        if len(low) > 1:
            out.append('capitals lost')
    words = len(english.split())
    if words <= 3 and len(english) >= 5 and len(own) > max(len(english) * 1.7, len(english) + 7) and not code.startswith(CASELESS):
        out.append('long: %d letters for %d' % (len(own), len(english)))
    for sign, what in (('·', 'a · separator'), ('\n', 'a line break'), ('×', 'a ×')):
        if english.count(sign) != own.count(sign):
            out.append('%d for %d of %s' % (own.count(sign), english.count(sign), what))
    if english.rstrip().endswith('…') != own.rstrip().endswith('…'):
        out.append('the … at its end')
    return out


def main():
    # The language's own name (Русский, 日本語) printed on a Windows console that is not UTF-8.
    if hasattr(sys.stdout, 'reconfigure'):
        sys.stdout.reconfigure(encoding='utf-8', errors='replace')
    quiet = '--quiet' in sys.argv
    code, name = [a for a in sys.argv[1:] if a != '--quiet'][:2]
    template = open(os.path.join(ROOT, 'lang', 'template.toml'), encoding='utf-8').read()
    parts = groups(template)
    keys = [k for _, group in parts for k in group]
    key_set = set(keys)

    translated = {}
    existing = os.path.join(ROOT, 'lang', code + '.toml')
    if os.path.isfile(existing):
        for k, v in tomllib.loads(open(existing, encoding='utf-8').read()).get('strings', {}).items():
            if isinstance(v, str) and v.strip() and k in key_set:
                translated[k] = v

    index = {int(n): k for n, k in json.load(open(INDEX, encoding='utf-8')).items()} if os.path.isfile(INDEX) else {}
    src_dir = os.path.join(WORK, code)
    problems, now = [], set()
    for f in sorted(os.listdir(src_dir)) if os.path.isdir(src_dir) else []:
        if not f.endswith('.toml'):
            continue
        try:
            part = tomllib.loads(open(os.path.join(src_dir, f), encoding='utf-8-sig').read())
        except tomllib.TOMLDecodeError as e:
            problems.append('%s: not valid TOML: %s' % (f, e))
            continue
        for number, v in part.items():
            k = index.get(int(number)) if number.isdigit() else None
            if k is None:
                problems.append('%s: %r is the number of no string' % (f, number))
            elif not isinstance(v, str):
                problems.append('%s: %s is not a string' % (f, number))
            elif k in key_set and v.strip():
                translated[k] = v
                now.add(k)

    numbers = {k: n for n, k in index.items()}
    def who(k):
        return '%s %s' % (numbers.get(k, '-'), quote(k))
    missing = [k for k in keys if not translated.get(k, '').strip()]
    odd = []
    for k in keys:
        v = translated.get(k)
        if not v:
            continue
        if sorted(PLACEHOLDER.findall(k)) != sorted(PLACEHOLDER.findall(v)):
            problems.append('placeholders differ: %s -> %s' % (who(k), quote(v)))
        if k in now or not src_dir:
            odd += ['%s: %s -> %s' % (what, who(k), quote(v)) for what in looks(code, k, v)]

    lines = [HEAD, '[language]', 'name = ' + quote(name), '', '[strings]']
    for source, group in parts:
        lines += ['', '# ' + source] + [quote(k) + ' = ' + quote(translated.get(k, '')) for k in group]
    out = '\n'.join(lines) + '\n'
    tomllib.loads(out)
    open(existing, 'w', encoding='utf-8', newline='\n').write(out)

    print('%s (%s): %d of %d strings translated' % (code, name, len(keys) - len(missing), len(keys)))
    if missing:
        print('MISSING %d, e.g.:' % len(missing))
        for k in missing[:20]:
            print('   ', who(k))
    for p in problems[:60]:
        print('PROBLEM', p)
    if not quiet:
        print('LOOK at %d' % len(odd))
        for o in odd[:200]:
            print('LOOK', o)
    sys.exit(1 if missing or problems else 0)


if __name__ == '__main__':
    main()
