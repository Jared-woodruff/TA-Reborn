"""Splits lang/template.toml into chunks of about N strings for translating:
scratch/i18n/chunks/chunk_NN.toml, each string on one line with its number (a TOML basic string,
newlines as \\n), under `# <source file>` comments that say where the text appears.

    python tools/i18n/split.py [N]

A translator writes the same numbers with the translations: the English need not be written again,
which halves the work and leaves no key to miscopy. `scratch/i18n/chunks/index.json` says which
string each number is: `merge.py` reads it. Splitting anew numbers them anew, so what translators
wrote for the numbers before is put aside first (`scratch/i18n/done/`).
"""
import json
import os
import sys
import time
import tomllib

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
WORK = os.path.join(ROOT, 'scratch', 'i18n')
CHUNKS = os.path.join(WORK, 'chunks')
INDEX = os.path.join(CHUNKS, 'index.json')


def quote(s):
    out = []
    for ch in s:
        if ch == '\\':
            out.append('\\\\')
        elif ch == '"':
            out.append('\\"')
        elif ch == '\n':
            out.append('\\n')
        elif ch == '\t':
            out.append('\\t')
        elif ord(ch) < 0x20:
            out.append('\\u%04x' % ord(ch))
        else:
            out.append(ch)
    return '"' + ''.join(out) + '"'


def groups(template):
    """(source file, [keys]) in the template's order."""
    body = template.split('[strings]', 1)[1]
    parts = ('\n' + body).split('\n# ')
    out = []
    for part in parts[1:]:
        header, _, rest = part.partition('\n')
        keys = list(tomllib.loads(rest).keys())
        if keys:
            out.append((header.strip(), keys))
    return out


def fresh():
    """An empty folder for chunks; what was written for the numbers before is put aside."""
    done = os.path.join(WORK, 'done', time.strftime('%Y-%m-%d-%H%M%S'))
    for name in sorted(os.listdir(WORK)) if os.path.isdir(WORK) else []:
        path = os.path.join(WORK, name)
        if name != 'done' and os.path.isdir(path) and any(f.endswith('.toml') for f in os.listdir(path)):
            os.makedirs(done, exist_ok=True)
            os.replace(path, os.path.join(done, name))
    os.makedirs(CHUNKS, exist_ok=True)


def write_chunks(chunks):
    """Writes {file name: [(source file, [English])]}, numbered on through all of them, and the index."""
    index, number = {}, 0
    for name, parts in chunks.items():
        lines = []
        for source, keys in parts:
            lines += ['', '# ' + source]
            for key in keys:
                number += 1
                index[number] = key
                lines.append('%d = %s' % (number, quote(key)))
        content = '\n'.join(lines).strip('\n') + '\n'
        tomllib.loads(content)
        open(os.path.join(CHUNKS, name), 'w', encoding='utf-8', newline='\n').write(content)
    open(INDEX, 'w', encoding='utf-8', newline='\n').write(json.dumps(index, ensure_ascii=False, indent=0))
    return number


if __name__ == '__main__':
    N = int(sys.argv[1]) if len(sys.argv) > 1 else 250
    template = open(os.path.join(ROOT, 'lang', 'template.toml'), encoding='utf-8').read()
    fresh()
    chunks, parts, count = {}, [], 0
    for source, keys in groups(template):
        for start in range(0, len(keys)):
            if count >= N:
                chunks['chunk_%02d.toml' % (len(chunks) + 1)] = parts
                parts, count = [], 0
            if not parts or parts[-1][0] != source:
                parts.append((source, []))
            parts[-1][1].append(keys[start])
            count += 1
    if parts:
        chunks['chunk_%02d.toml' % (len(chunks) + 1)] = parts
    total = write_chunks(chunks)
    assert total == len(tomllib.loads(template)['strings']), total
    print(len(chunks), 'chunks,', total, 'strings, in', CHUNKS)
