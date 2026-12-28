# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Which letters of a font stand for a text, and in which order: right to left, both ways mixed, joined scripts, ligatures,
pairs, accents.

`drawn` is what must be seen, from left to right, worked out by hand from the rules of Unicode: the joined forms of Arabic
letters have codes of their own (U+FE70 and on), so OpenCascade, which knows no script, can draw them. It moves the pen
by its own widths and pairs. OpenSCAD gets the text itself wherever it can, and orders and joins it with its `text()`.
"""
import struct

from judge import Case
from occt import extrude, join
from ops.text_faces import DEJAVU, SANS, UNITS
from ops.text_lines import ALL, SERIF, Type, codes, glyph, refusing, scad_font, tables

# How far OpenSCAD's own letters lie from the numbers of the font files: 1484 units come out as 1483.909, 318 as 317.974,
# whatever their size. OpenCascade and the polygons of `text_lines.py` draw the numbers of the files.
OWN = {'volume': 6e-4, 'area': 4e-4, 'inertia': 2e-3, 'centre': 5e-3, 'box': 1e-2, 'points': 5e-3}
OWN_WHY = ("OpenSCAD's text() draws letters too small by up to 2 parts in 10,000: 1484 units of a font file come out as "
           "1483.909. The case asks which letters stand where; the wider limit is for OpenSCAD's outlines only")


def pens(t, row, spread=1.0):
    """The letters of a line with the places of the pen, and where it ends."""
    x, found = 0.0, []
    for i, c in enumerate(row):
        found.append((c, x))
        alone = t.wide(c)
        pair = t.font.AdvanceX(chr(c), chr(row[i + 1])) * t.scale - alone if i + 1 < len(row) else 0.0
        x += alone * spread + pair
    return found, x


def pairs(font, rows):
    """What the table `kern` of a font adds between the letters of the lines, read here for OpenSCAD."""
    kern = tables(font).get('kern')
    if kern is None:
        return []
    many = struct.unpack_from('>H', kern, 10)[0]
    told = {struct.unpack_from('>HH', kern, 18 + 6 * i): struct.unpack_from('>h', kern, 22 + 6 * i)[0] for i in range(many)}
    found = {(a, b): told.get((glyph(font, a), glyph(font, b)), 0) for r in rows for a, b in zip(r, r[1:]) if a and b}
    return [[a, b, k] for (a, b), k in found.items() if k]


def order(p):
    t = Type(p.font)
    size = p.height / UNITS
    solids = []
    for n, row in enumerate(p.drawn):
        row = [c for c in row if c]
        line, end = pens(t, row)
        start = {'left': 0.0, 'middle': -end / 2, 'right': -end}[p.across]
        for c, x in line:
            o = [p.at[0] + (start + x) * size, p.at[1] - n * (t.up + t.down) * size]
            solids.append(t.solid(c, o, [size, 0.0], [0.0, size]))
    return join(*[s for s in solids if s is not None])


POLYGONS = '''
rows_ = [for (r = drawn) [for (c = r) if (c) c]];
s_ = height / units;
function pair(a, b) = let (k = [for (p = pairs_) if (p[0] == a && p[1] == b) p[2]]) len(k) ? k[0] : 0;
raised_() for (n = [0 : len(rows_) - 1]) let (r = rows_[n],
    w = [for (i = [0 : len(r) - 1]) wide(r[i]) + (i + 1 < len(r) ? pair(r[i], r[i + 1]) : 0)], long = add(w, len(w)))
    for (i = [0 : len(w) - 1])
        at2(at + [(add(w, i) - (across == "left" ? 0 : across == "right" ? long : long / 2)) * s_, -n * (up_ + down_) * s_],
            [s_, 0], [0, s_]) flat(rows_[n][i]);
'''
NAMES = {SANS: 'Liberation Sans', SERIF: 'Liberation Serif', DEJAVU: 'DejaVu Sans'}


def case(name, why, text, drawn, *, own=None, refused=None, **given):
    """`own` holds direction and script for OpenSCAD's `text()`; without it OpenSCAD gets the letters in order."""
    p = dict(ALL, text=codes(text), at=[0.0, 0.0], angle=0.0, setting='mixed', drawn=[codes(r) or [0] for r in drawn])
    p.update(given)
    if refused:
        return Case(name, why, p, occt=refusing(refused), refused=True)
    if own is None:
        return Case(name, why, p, occt=order, scad=scad_font(p['font'], sum(p['drawn'], []))
                    + 'pairs_ = %r;' % pairs(p['font'], p['drawn']) + POLYGONS)
    # Its size 1 is 1 / 0.72 of an em. Version 2021.01 measures the widths with 1000 for 1024, 2025.02 does not any more.
    scad = ('raised_() translate(at) text(chr([for (c = text) c]), size = height * 0.72, font = "%s", '
            'spacing = version()[0] > 2021 ? 1 : 1.024, direction = "%s", script = "%s", $fn = $fn / 4);' % (NAMES[p['font']], *own))
    raised = 'module raised_() { scale(0.001) linear_extrude(1000) scale(1000) children(); }\n'
    return Case(name, why, p, occt=order, scad=raised + scad, fn=(96, 192, 384), wider=OWN, wider_why=OWN_WHY)


ARABIC, HEBREW = ('rtl', 'arab'), ('rtl', 'hebr')
CASES = [
    case('hebrew', 'The first letter of a word stands at the right.', '\u05e9\u05dc\u05d5\u05dd', ['\u05dd\u05d5\u05dc\u05e9'],
         font=DEJAVU),
    case('hebrew_other_font', 'The same rule in another font, two words.', '\u05e9\u05dc\u05d5\u05dd \u05d0\u05d1',
         ['\u05d1\u05d0 \u05dd\u05d5\u05dc\u05e9'], own=HEBREW),
    case('arabic_joined', 'First, middle and last form of three letters that join.', '\u0628\u064a\u062a',
         ['\ufe96\ufef4\ufe91'], font=DEJAVU, own=ARABIC),
    case('arabic_ligature', 'Lam and Alef become one letter; Alef joins nothing behind it.', '\u0628\u0644\u0627\u0645',
         ['\ufee1\ufefc\ufe91'], font=DEJAVU, own=ARABIC),
    case('arabic_alone', 'Letters that do not join the next one stay in their own forms.', '\u062f\u0627\u0631 \u0631\u0648',
         ['\u0648\u0631 \u0631\u0627\u062f'], font=DEJAVU, own=ARABIC),
    case('arabic_stretched', 'Strokes that touch in a whole edge become one body.', '\u0628\u0640\u0640\u062a',
         ['\ufe96\u0640\u0640\ufe91'], font=DEJAVU, own=ARABIC),
    case('numbers_inside', 'A number keeps its order inside a text that runs to the left.', '\u05d0\u05d1 12 \u05d2\u05d3',
         ['\u05d3\u05d2 12 \u05d1\u05d0'], font=DEJAVU),
    case('word_inside', 'An Arabic word inside a text that runs to the right.', 'to \u0628\u064a\u062a on',
         ['to \ufe96\ufef4\ufe91 on'], font=DEJAVU),
    case('latin_inside', 'A Latin word inside a text that runs to the left.', '\u05d0\u05d1 on \u05d2',
         ['\u05d2 on \u05d1\u05d0'], font=DEJAVU),
    case('brackets', 'Brackets are mirrored where the text runs to the left.', '\u05d0(\u05d1)', ['(\u05d1)\u05d0'], font=DEJAVU),
    case('lines_right', 'Two lines that end at the point.', '\u05e9\u05dc\u05d5\u05dd\n\u05d0\u05d1',
         ['\u05dd\u05d5\u05dc\u05e9', '\u05d1\u05d0'], font=DEJAVU, across='right', at=[4.0, 3.0]),
    case('forced_left', 'Latin letters are made to run to the left.', 'one', ['eno'], setting='left', own=('rtl', 'latn')),
    case('forced_right', 'Hebrew letters are made to run to the right.', '\u05d0\u05d1\u05d2', ['\u05d0\u05d1\u05d2'],
         setting='right', font=DEJAVU),
    case('pairs', 'Letters that move together: A and V, T and o.', 'AVATo', ['AVATo']),
    case('pairs_serif', 'The same in another font.', 'WAVY', ['WAVY'], font=SERIF),
    case('ligatures', 'f and i become one letter, twice.', 'fifi', ['\ufb01\ufb01'], font=DEJAVU, own=('ltr', 'latn')),
    case('accent', 'A letter and an accent of its own become the letter with the accent.', 'e\u0301a\u0308', ['\u00e9\u00e4'],
         font=DEJAVU),
    case('small', 'A joined word of 2 mm.', '\u0628\u064a\u062a', ['\ufe96\ufef4\ufe91'], font=DEJAVU, height=2.0),
    case('no_letter', 'A script that the font does not have is refused.', '\u0628\u064a\u062a', [''], refused='no letter'),
]
