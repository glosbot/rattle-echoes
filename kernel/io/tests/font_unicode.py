# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Writes io/src/font/shape/tables.rs: what joining and placing letters has to know of the characters of Unicode.

    python3 -I io/tests/font_unicode.py /usr/share/unicode io/src/font/shape/tables.rs

The folder holds the files of the Unicode Character Database 15.1, as the Debian package unicode-data has them.
"""
import collections
import os
import sys

FOLDER, OUT = sys.argv[1:3]
LAST = 0x110000


def rows(name):
    with open(os.path.join(FOLDER, name), encoding='utf-8') as f:
        for line in f:
            line = line.split('#')[0].strip()
            if line:
                yield [x.strip() for x in line.split(';')]


def span(word):
    ends = [int(x, 16) for x in word.split('..')]
    return range(ends[0], ends[-1] + 1)


def ranges(values, other=0):
    """Where the value changes, as one number each: the first character times 256 and the value from there on."""
    out, last = [], other
    for code in range(LAST):
        value = values.get(code, other)
        if value != last:
            out.append(code << 8 | value)
            last = value
    return out


unicode_data = [x for x in rows('UnicodeData.txt')]
category, combining, pairs = {}, {}, {}
for fields in unicode_data:
    code = int(fields[0], 16)
    category[code], combining[code] = fields[2], int(fields[3])
    if fields[5] and not fields[5].startswith('<'):
        parts = [int(x, 16) for x in fields[5].split()]
        pairs[code] = (parts + [0])[:2]
excluded = {c for x in rows('CompositionExclusions.txt') for c in span(x[0])}
# Those that never come from a composition: excluded ones, singles, and those that begin with a mark.
one_way = {c for c, (a, b) in pairs.items() if c in excluded or b == 0 or combining.get(c, 0) or combining.get(a, 0)}

joining = {}
for code, kind in category.items():
    if kind in ('Mn', 'Me', 'Cf'):
        joining[code] = 'T'
for fields in rows('ArabicShaping.txt'):
    joining[int(fields[0], 16)] = fields[2]
groups = {int(x[0], 16): x[3] for x in rows('ArabicShaping.txt')}
KINDS = 'URLDCT'
joining = {c: KINDS.index(k) for c, k in joining.items() if k != 'U'}
# Two letters of Syriac need to know which one stands before them.
for code, group in groups.items():
    if group == 'ALAPH':
        joining[code] = 6
    if group == 'DALATH RISH':
        joining[code] = 7

short = {}
for x in rows('PropertyValueAliases.txt'):
    if x[0] == 'sc':
        short[x[2]] = x[1]
script = {}
for word, name in rows('Scripts.txt'):
    for code in span(word):
        script[code] = short[name]
# Scripts whose letters change their order or stack: these need rules of their own.
needs = collections.defaultdict(set)
for name in ('IndicPositionalCategory.txt', 'IndicSyllabicCategory.txt'):
    for word, kind in rows(name):
        if kind in ('Left', 'Top_And_Left', 'Left_And_Right', 'Top_And_Left_And_Right', 'Bottom_And_Left', 'Virama',
                    'Invisible_Stacker', 'Top_And_Bottom_And_Left', 'Consonant_Subjoined', 'Consonant_Prefixed'):
            for code in span(word):
                needs[script.get(code)].add(kind)
hard = sorted(s for s in needs if s not in (None, 'Zyyy', 'Zinh', 'Phag', 'Mong', 'Rohg', 'Adlm', 'Nkoo')) + ['Batk']
hard.sort()
scripts = sorted(set(script.values()) - {'Zyyy', 'Zinh'}, key=lambda s: (s in hard, s))
easy = len(scripts) - len(hard)
numbers = {'Zyyy': 0, 'Zinh': 1, **{s: i + 2 for i, s in enumerate(scripts)}}
assert len(numbers) < 256
TAGS = {'Hira': 'kana', 'Laoo': 'lao ', 'Yiii': 'yi  ', 'Nkoo': 'nko ', 'Vaii': 'vai '}

unseen = {c for x in rows('DerivedCoreProperties.txt') if x[1] == 'Default_Ignorable_Code_Point' for c in span(x[0])}
# These are letters of their own here: fillers of Hangul are drawn, and the marks of Mongolian choose a form.
marks = {c: 1 for c, k in category.items() if k in ('Mn', 'Me', 'Mc')}
kinds = {c: marks.get(c, 0) | (2 if c in unseen else 0) for c in set(marks) | unseen}

out = ['//! What Unicode 15.1 says of its characters. `tests/font_unicode.py` writes this file; do not change it by hand.',
       '//!',
       '//! Copyright © 1991-2023 Unicode, Inc. Licensed under the Unicode License v3 (SPDX: Unicode-3.0),',
       '//! https://www.unicode.org/license.txt, whose text is in `kernel/third_party/unicode`.',
       '//!',
       '//! In lists of ranges, a number is the first character of a range times 256, and what is true of it up to the next.', '']


def table(name, text, numbers_):
    out.append('/// ' + text)
    out.append('pub(super) static %s: [u32; %d] = [%s];' % (name, len(numbers_), ', '.join(map(str, numbers_))))
    out.append('')


table('SCRIPTS', 'The script, as a place in `TAGS` plus 2; 0 for characters of all scripts, 1 for those that go with the one before.',
      ranges({c: numbers[s] for c, s in script.items()}))
table('JOINING', 'How a letter joins: 0 not, 1 to the right, 2 to the left, 3 both, 4 makes others join, 5 is passed over, 6 Alaph, 7 Dalath and Rish.',
      ranges(joining))
table('COMBINING', 'The combining class of a mark.', ranges({c: v for c, v in combining.items() if v}))
table('KINDS', '1 for marks, plus 2 for characters that are never seen.', ranges(kinds))
flat = [n for c in sorted(pairs) for n in (c << 1 | (c in one_way), *pairs[c])]
table('PAIRS', 'What a letter is made of: twice the letter, plus 1 when it is never put together again, then its two parts.', flat)
# Letters of Arabic in the forms that have characters of their own: isolated, at the end, at the start, in the middle.
forms = []
for fields in unicode_data:
    code, words = int(fields[0], 16), fields[5].split()
    if 0xFB50 <= code <= 0xFEFC and words and words[0] in ('<isolated>', '<final>', '<initial>', '<medial>') and len(words) == 2:
        forms += [int(words[1], 16) << 8 | ('<isolated>', '<final>', '<initial>', '<medial>').index(words[0]), code]
rows_ = sorted(zip(forms[::2], forms[1::2]))
table('FORMS', 'For a letter times 256 plus its form (0 alone, 1 last, 2 first, 3 in the middle), the character that shows it.',
      [n for r in rows_ for n in r])
out.append('/// The names of the scripts in fonts. From `EASY` on, letters change their order or stack.')
out.append('pub(super) static TAGS: [&str; %d] = [%s];' % (len(scripts), ', '.join('"%s"' % TAGS.get(s, s.lower()) for s in scripts)))
out.append('')
out.append('/// So many scripts at the start of `TAGS` have letters that stay in their order.')
out.append('pub(super) const EASY: usize = %d;' % easy)
with open(OUT, 'w', encoding='utf-8', newline='\n') as f:
    f.write('\n'.join(out) + '\n')
print(len(scripts), 'scripts, of these', len(hard), 'hard:', ' '.join(hard))
