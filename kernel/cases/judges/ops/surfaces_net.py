# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Net: a surface through curves in two directions."""
import os
import sys
from math import cos, pi, radians, sin

import numpy as np

sys.path.append(os.path.dirname(os.path.abspath(__file__)))
from surfaces_ruled import area_of, exactly, face, line, plate  # noqa: E402

from judge import Case  # noqa: E402

# OpenCascade has no surface through a net. But the curves of a surface that is a polynomial of degree 3 in both directions,
# four or more each way, settle it: the net has to give back that surface. So the surface is put together in OpenCascade
# from its formula. A height is a list of sixteen numbers: z = sum of c[4 i + j] x^i y^j, with x and y as parts of the
# size of the net.


def height(c, u, v):
    return sum(c[4 * i + j] * u ** i * v ** j for i in range(4) for j in range(4))


def bezier_through(function):
    """The Bezier points of a curve of degree 3 that a function of 0 to 1 gives."""
    p = [np.array(function(t), float) for t in (0, 1 / 3, 2 / 3, 1)]
    one = (-5 * p[0] + 18 * p[1] - 9 * p[2] + 2 * p[3]) / 6
    two = (2 * p[0] - 9 * p[1] + 18 * p[2] - 5 * p[3]) / 6
    return [0, *map(float, np.concatenate([p[0], one, two, p[3]]))]


def place(p, u, v):
    """Skewed by `lean`: x moves with v."""
    x, y = p['size']
    ox, oy, oz = p.get('at', (0, 0, 0))
    return np.array([ox + x * u + p.get('lean', 0) * v, oy + y * v, oz + height(p['c'], u, v)])


SHEET = '''
function z(u, v) = sum1([for (i = [0 : 3]) for (j = [0 : 3]) c[4 * i + j] * pow(u, i) * pow(v, j)]);
function sum1(l, i = 0) = i == len(l) ? 0 : l[i] + sum1(l, i + 1);
function s(u, v) = [size[0] * u + lean * v, size[1] * v, z(u, v)] + at;
'''


def net(name, why, us, vs, change=None, wider=None, wider_why=None, **given):
    """`us` are the shares v at which curves run along u, `vs` the shares u of the others."""
    p = {'size': [40, 30], 'lean': 0, 'at': [0, 0, 0], **given}
    along_u = [bezier_through(lambda t, v=v: place(p, t, v)) for v in us]
    along_v = [bezier_through(lambda t, u=u: place(p, u, t)) for u in vs]
    if change:
        along_u, along_v = change(along_u, along_v)
    low, high = [min(vs), min(us)], [max(vs), max(us)]

    def sheet(u, v):
        return place(p, low[0] + (high[0] - low[0]) * u, low[1] + (high[1] - low[1]) * v)
    rims = [bezier_through(lambda t: sheet(t, 0)), bezier_through(lambda t: sheet(t, 1)),
            bezier_through(lambda t: sheet(0, t)), bezier_through(lambda t: sheet(1, t))]
    judge = dict(no_scad='its files keep six digits') if max(map(abs, p['at'])) > 1000 else plate(
        SHEET.replace('function s(', 'function whole(') + 'function s(u, v) = whole(%r + %r * u, %r + %r * v);' % (
            low[0], high[0] - low[0], low[1], high[1] - low[1]), rims)
    params = dict(along_u=along_u, along_v=along_v, **p)
    return Case(name, why, params, occt=lambda _: face(exactly(sheet, (3, 3))), formula=lambda _: {'area': area_of(sheet)},
                wider=wider, wider_why=wider_why, **judge)


HILLS = [0, 9, -20, 12, 14, -30, 25, 0, -30, 40, 0, -10, 18, 0, -20, 5]
STEEP = [0, 60, -150, 90, 80, 0, 0, 0, -200, 0, 0, 0, 120, 0, 0, 0]
FLAT = [2, 5, 0, 0, -7] + [0] * 11
FOUR, FIVE = [0, 0.3, 0.65, 1], [0, 0.2, 0.45, 0.8, 1]


def back_and_mixed(us, vs):
    """The curves in another order, some of them the other way round."""
    def turned(row):
        points = np.array(row[1:]).reshape(-1, 3)[::-1]
        return [row[0], *map(float, points.ravel())]
    return [us[0], turned(us[2]), us[3], us[1]], [turned(vs[4]), vs[0], vs[3], turned(vs[1]), vs[2]]


CASES = [
    net('hills', 'Four and five curves of one surface of degree 3: the net gives that surface.', FOUR, FIVE, c=HILLS),
    net('order', 'The same curves in another order and direction.', FOUR, FIVE, change=back_and_mixed, c=HILLS),
    net('steep', 'High waves between the curves.', FIVE, FOUR, c=STEEP,
        wider={'area': 4e-5}, wider_why='it sums the area at too few places: 1684.4711 mm2, but the formula and OpenSCAD agree on 1684.5270'),
    net('flat', 'All curves are lines in one plane.', FOUR, FOUR, c=FLAT),
    net('leaning', 'Curves that do not cross at right angles.', FOUR, FIVE, lean=35, c=HILLS),
    net('uneven', 'Two curves lie very near each other.', [0, 0.49, 0.5, 1], [0, 0.02, 0.6, 1], c=HILLS),
    net('jutting', 'The curves reach beyond the outermost ones; the surface ends there.', [0.1, 0.4, 0.7, 0.9],
        [0.15, 0.3, 0.6, 0.95], c=HILLS),
    net('longer', 'Only the curves of one direction are longer, on one side.', [0.0, 0.4, 0.7, 0.85], FIVE, c=[x / 2 for x in HILLS]),
    net('far_away', 'The same 20 metres away.', FOUR, FIVE, at=[20000, -8000, 3000], c=HILLS),
    net('tiny', 'A net of a tenth of a millimetre.', FOUR, FIVE, size=[0.1, 0.08],
        c=[x / 400 for x in HILLS]),
    net('narrow', 'A long strip: 600 mm by 1 mm.', FOUR, FIVE, size=[600, 1], c=[x / 4 for x in HILLS]),
    net('many', 'Nine curves one way and four the other.', [k / 8 for k in range(9)], FOUR, c=HILLS),
]
