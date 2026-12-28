# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: MIT

"""Keeps what `make` and `judge.py` found: `python3 keep.py FOLDER` writes made/OPERATION.txt for every operation in
FOLDER/list.txt. Only designs without a fault are kept; the program ends with 1 when there is another one."""
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent


def operations():
    """The ids of all operations, the longest first, so that sketch_offset is not taken for sketch."""
    text = ''.join(p.read_text(encoding='utf-8') for p in (HERE / 'src').glob('*/mod.rs'))
    return sorted(re.findall(r'^ +id: "(\w+)"', text, re.M), key=len, reverse=True)


def main(folder):
    folder, known, kept, faults = pathlib.Path(folder), operations(), {}, 0
    judged = folder / 'judged.txt'
    if not judged.exists():
        raise SystemExit('run judge.py first')
    for line in (folder / 'list.txt').read_text(encoding='utf-8').splitlines() + judged.read_text(encoding='utf-8').splitlines():
        kind, rest = line.split(None, 1)
        if kind in ('WRONG', 'DIFFERS'):
            print(line)
            faults += 1
        # The time is another one on every computer, and other values than those at the start are tried again anyway.
        if kind == 'TIME' or re.match(r'\w+ with ', rest):
            continue
        operation = next(o for o in known if rest.startswith(o + '_'))
        kept.setdefault(operation, []).append(line)
    if faults:
        return 1
    (HERE / 'made').mkdir(exist_ok=True)
    for operation, lines in kept.items():
        (HERE / 'made' / f'{operation}.txt').write_text('\n'.join(lines) + '\n', encoding='utf-8', newline='\n')
    print(f'kept {len(kept)} operations')
    return 0


if __name__ == '__main__':
    raise SystemExit(main(*sys.argv[1:]) if len(sys.argv) == 2 else __doc__)
