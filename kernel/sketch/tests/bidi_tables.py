#!/usr/bin/env python3
# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Writes src/letters/bidi/tables.rs from the files of Unicode 15.1 (Debian: package unicode-data).

    python3 -I -B bidi_tables.py [FOLDER of Unicode] [FILE to write]

Then "format sketch".
"""
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
UCD = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else '/usr/share/unicode')
OUT = pathlib.Path(sys.argv[2] if len(sys.argv) > 2 else HERE.parent / 'src/letters/bidi/tables.rs')
# The order of `Class` and of `CLASSES` in bidi/classes.rs.
CLASSES = 'L R AL EN ES ET AN CS NSM BN B S WS ON LRE LRO RLE RLO PDF LRI RLI FSI PDI'.split()
LONG = {'Left_To_Right': 'L', 'Right_To_Left': 'R', 'Arabic_Letter': 'AL', 'European_Terminator': 'ET'}
END = 0x110000


def lines(name):
    """The fields of every line of data, without comments."""
    for line in (UCD / name).read_text(encoding='utf-8').splitlines():
        if line := line.split('#')[0].strip():
            yield [field.strip() for field in line.split(';')]


def span(text):
    first, _, last = text.partition('..')
    return range(int(first, 16), int(last or first, 16) + 1)


def classes():
    """The class of every code point: first the defaults of the "@missing" lines, then the listed ones."""
    name = 'extracted/DerivedBidiClass.txt'
    of = [CLASSES.index('L')] * END
    for line in (UCD / name).read_text(encoding='utf-8').splitlines():
        if line.startswith('# @missing:'):
            where, what = (part.strip() for part in line.split(':', 1)[1].split(';'))
            for code in span(where):
                of[code] = CLASSES.index(LONG[what])
    for where, what in lines(name):
        for code in span(where):
            of[code] = CLASSES.index(what)
    return of


def main():
    of = classes()
    starts = [code << 8 | of[code] for code in range(END) if code == 0 or of[code] != of[code - 1]]

    mirrors = sorted((int(a, 16), int(b, 16)) for a, b in lines('BidiMirroring.txt'))

    # Brackets that are the same character by canonical equivalence (BD16): singletons of UnicodeData.
    single = {}
    for fields in lines('UnicodeData.txt'):
        if fields[5] and ' ' not in fields[5] and not fields[5].startswith('<'):
            single[int(fields[0], 16)] = int(fields[5], 16)
    opening, closing = [], []
    for code, pair, kind in lines('BidiBrackets.txt'):
        code, pair = int(code, 16), int(pair, 16)
        # Both sides are named by the closing bracket in its canonical form.
        other = pair if kind == 'o' else code
        {'o': opening, 'c': closing}[kind].append((code, single.get(other, other)))
    opening.sort()
    closing.sort()

    assert all(a < 0x10000 and b < 0x10000 for a, b in mirrors), 'mirrored pairs no longer fit 16 bits'
    assert all(a < 0x10000 and b < 0x10000 for a, b in opening + closing), 'brackets no longer fit 16 bits'

    def table(name, comment, values):
        # Without leading zeros no number is longer than 10 characters, so rustfmt puts several on a line.
        words = ''.join(f'0x{v:X},\n' for v in values)
        return f'{comment}\npub(super) static {name}: [u32; {len(values)}] = [\n{words}];\n'

    head = '''//! Written by tests/bidi_tables.py from extracted/DerivedBidiClass.txt, BidiMirroring.txt, BidiBrackets.txt and
//! UnicodeData.txt of Unicode 15.1: do not change it by hand.
//!
//! Unicode data files, Copyright © 1991-2023 Unicode, Inc. Licensed under the Unicode License v3 (SPDX: Unicode-3.0),
//! https://www.unicode.org/license.txt
'''
    parts = [
        head,
        table('RANGES', '/// Where each stretch of one class begins, up to the next: `first << 8 | class`, the class as its\n'
              '/// place in `CLASSES`. Unassigned code points have the defaults of DerivedBidiClass.', starts),
        table('MIRRORS', '/// `character << 16 | mirror image`, sorted.', [a << 16 | b for a, b in mirrors]),
        table('OPENING', '/// `bracket << 16 | closing bracket of its pair`, sorted. The closing one is in its canonical form, so\n'
              '/// that equivalent brackets meet.', [a << 16 | b for a, b in opening]),
        table('CLOSING', '/// The same for closing brackets.', [a << 16 | b for a, b in closing]),
    ]
    OUT.write_text('\n'.join(parts), encoding='utf-8')
    print(f'{OUT}: {len(starts)} stretches, {len(mirrors)} mirrored, {len(opening)} bracket pairs')


main()
