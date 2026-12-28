# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Letters below each other and above each other, in a font made for that: IPAGothic.

Its tables say how far the next letter stands (`vmtx`, 2048 units for all letters used here) and how much room is over a
letter. A letter hangs in the middle of its width. A column hangs
under its point, also one that is read upwards: the first letter is its lowest then. OpenCascade's letters stand where this file counts them. OpenSCAD draws
the text itself, with direction `ttb` or `btt`. Each case has a letter with curves: of a body with flat sides alone the
judges expect more digits than OpenSCAD's letters have.
"""
import struct

from judge import Case
from occt import join
from ops.text_lines import ALL, Type, codes, glyph, refusing, tables, width
from ops.text_order import OWN, OWN_WHY

IPA = '/usr/share/fonts/opentype/ipafont-gothic/ipag.ttf'


def hanging(font, code):
    """The height of a letter in a column, and the room over it."""
    t = tables(font)
    many = struct.unpack_from('>H', t['vhea'], 34)[0]
    n = glyph(font, code)
    high = struct.unpack_from('>H', t['vmtx'], 4 * min(n, many - 1))[0]
    at = 4 * n + 2 if n < many else 4 * many + 2 * (n - many)
    return high, struct.unpack_from('>h', t['vmtx'], at)[0]


def column(p):
    t = Type(p.font)
    size = p.height / 2048
    y, solids = 0.0, []
    for c in p.text[::-1] if p.setting == 'up' else p.text:
        high, room = hanging(p.font, c)
        top = t.ends(c, 1)
        if top:
            o = [p.at[0] - t.wide(c) / 2 * size, p.at[1] + (y - room - top[1]) * size]
            solids.append(t.solid(c, o, [size * p.width, 0.0], [0.0, size]))
        y -= high
    return join(*solids)


def case(name, why, text, *, refused=None, **given):
    p = dict(ALL, text=codes(text), at=[0.0, 0.0], angle=0.0, setting='down', font=IPA, across='middle')
    p.update(given)
    if refused:
        return Case(name, why, p, occt=refusing(refused), refused=True)
    # It counts places with 1000 for 1024. `spacing` puts the steps right; the first `translate` puts right how far a letter
    # hangs beside and under the pen: half its width, and 1802 units, the ascent of the font, which are the same for all
    # letters of a case.
    wide = {width(IPA, c) for c in p['text']}
    if len(wide) != 1:
        raise ValueError('letters of different widths')
    p_ = [-wide.pop() / 2 * 24 / 1024, -1802 * 24 / 1024]
    move = 'translate([%r, %r] * height / 2048) ' % tuple(p_)
    scad = ('scale(0.001) linear_extrude(1000) scale(1000) translate(at) ' + move + 'text(chr([for (c = text) c]), size = height * 0.72, '
            'font = "IPAGothic", spacing = version()[0] > 2021 ? 1 : 1.024, direction = setting == "up" ? "btt" : "ttb", $fn = $fn / 4);')
    return Case(name, why, p, occt=column, scad=scad, fn=(96, 192, 384), wider=OWN, wider_why=OWN_WHY)


CASES = [
    case('two', 'A sign with curves and one that is not as wide.', '\u5927\u65e5'),
    case('three', 'Signs of different height keep their distance.', '\u5927\u4e00\u4eba'),
    case('latin', 'Letters of half the width hang on the same middle line.', 'AB'),
    case('four', 'A longer column.', '\u5c71\u5ddd\u7530\u6728'),
    case('space', 'A space leaves room.', '\u5927\u3000\u65e5', height=5.0),
    case('one', 'One letter: only its place under the pen.', '\u4eba'),
    case('up', 'From below to above.', '\u5927\u65e5', setting='up'),
    case('up_latin', 'Latin letters from below to above.', 'JOB', setting='up'),
    case('elsewhere', 'Beside another point.', '\u5927\u4eba', at=[30.0, -20.0]),
    case('small', 'Letters of 2 mm.', '\u5ddd\u5927', height=2.0),
    case('accents', 'No accents can be set in a column yet, and it says so.', 'e\u0308\u0332', refused='no rule'),
    case('no_letter', 'A letter that the font lacks is refused.', '\u53e3\u0e20', refused='no letter'),
]
