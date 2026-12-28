# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Fonts of every kind that the judges read as well: both kinds of outlines, letters made of others, collections, a
variable font at its usual place, weights and slants of their own.

`units` is the size of the square that the letters of a font are drawn in. OpenSCAD gets the outlines of TrueType fonts as
polygons, by `text_faces.outline`; where a file is of another kind, it reads the font itself with `text()`.
"""
from judge import Case
from occt import join
from ops.text_faces import UNITS
from ops.text_lines import ALL, Type, codes, refusing, scad_font
from ops.text_order import OWN, OWN_WHY, pairs, pens

T, O = '/usr/share/fonts/truetype/', '/usr/share/fonts/opentype/'


def line(p):
    t = Type(p.font, 0, p.units)
    size, solids = p.height / p.units, []
    for c, x in pens(t, p.text)[0]:
        solids.append(t.solid(c, [x * size, 0.0], [size, 0.0], [0.0, size]))
    return join(*[s for s in solids if s is not None])


POLYGONS = '''
function pair(a, b) = let (k = [for (p = pairs_) if (p[0] == a && p[1] == b) p[2]]) len(k) ? k[0] : 0;
w_ = [for (i = [0 : len(text) - 1]) wide(text[i]) + (i + 1 < len(text) ? pair(text[i], text[i + 1]) : 0)];
raised_() scale(height / %d) for (i = [0 : len(text) - 1]) translate([add(w_, i), 0]) flat(text[i]);
'''


def case(name, why, text, font, *, units=UNITS, own=None, refused=None, **given):
    p = dict(ALL, text=codes(text), at=[0.0, 0.0], angle=0.0, setting='mixed', font=font, units=units)
    p.update(given)
    if refused:
        return Case(name, why, p, occt=refusing(refused), refused=True)
    if own is None:
        def drawn():
            return 'pairs_ = %r;' % pairs(font, [p['text']]) + scad_font(font, p['text']) + POLYGONS % units
        return Case(name, why, p, occt=line, scad=drawn)
    scad = ('scale(0.001) linear_extrude(1000) scale(1000) text(chr([for (c = text) c]), size = height * 0.72, font = "%s", '
            'spacing = version()[0] > 2021 ? 1 : 1.024, $fn = $fn / 4);' % own)
    return Case(name, why, p, occt=line, scad=scad, fn=(96, 192, 384), wider=OWN, wider_why=OWN_WHY)


CASES = [
    case('bold', 'The bold letters that a family has.', 'Bold', T + 'liberation/LiberationSans-Bold.ttf'),
    case('bold_italic', 'Bold and slanted ones.', 'dogs', T + 'liberation/LiberationSerif-BoldItalic.ttf'),
    case('mono', 'All letters have the same width.', 'mix', T + 'dejavu/DejaVuSansMono.ttf'),
    case('built', 'Letters made of a letter and an accent.', '\u00fc\u00f1\u00e2', T + 'liberation/LiberationSans-Regular.ttf'),
    case('thousand', 'Another size of the square: 1000 units.', 'hum', T + 'freefont/FreeSans.ttf', units=1000),
    case('greek', 'Greek letters.', '\u03b2\u03c9\u03b8', T + 'dejavu/DejaVuSerif.ttf'),
    case('cff', 'Curves of the third degree from a table CFF.', 'bone', O + 'inter/Inter-Regular.otf', units=2048, own='Inter'),
    case('cff_bold', 'The same family, black.', 'sum', O + 'inter/Inter-Bold.otf', units=2048, own='Inter:style=Bold'),
    case('cff_thousand', 'Another font of that kind, in a square of 1000 units.', 'node', O + 'cantarell/Cantarell-Regular.otf', units=1000,
         own='Cantarell'),
    case('collection', 'The first font of a collection.', '\u5927\u65e5', T + 'wqy/wqy-zenhei.ttc', units=1024,
         own='WenQuanYi Zen Hei'),
    case('variable', 'A variable font at its usual place.', 'cos', T + 'inter-vf/InterVariable.ttf', units=2048),
    case('no_file', 'A file that is no font is refused.', 'A', '/bin/sh', refused='no font'),
    case('no_letter', 'A letter that the font lacks is refused.', '\u5927', T + 'liberation/LiberationSans-Regular.ttf',
         refused='no letter'),
]
