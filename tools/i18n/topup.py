"""Writes scratch/i18n/chunks/topup.toml: the template's strings that the languages lack (those
`ta-tools i18n lang` added, empty, since they were translated), numbered, in the template's order
under their source files.

    python tools/i18n/topup.py [code ...]      (default: every language in lang/)
"""
import glob
import os
import sys
import tomllib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from split import CHUNKS, ROOT, fresh, groups, write_chunks  # noqa: E402

if __name__ == '__main__':
    codes = sys.argv[1:] or sorted(os.path.splitext(os.path.basename(p))[0] for p in glob.glob(os.path.join(ROOT, 'lang', '*.toml')) if not p.endswith('template.toml'))
    lacking = set()
    for code in codes:
        strings = tomllib.loads(open(os.path.join(ROOT, 'lang', code + '.toml'), encoding='utf-8').read()).get('strings', {})
        lacking.update(k for k, v in strings.items() if not str(v).strip())
    template = open(os.path.join(ROOT, 'lang', 'template.toml'), encoding='utf-8').read()
    parts = [(source, new) for source, keys in groups(template) if (new := [k for k in keys if k in lacking])]
    fresh()
    count = write_chunks({'topup.toml': parts})
    print(count, 'strings to translate in', os.path.join(CHUNKS, 'topup.toml'))
