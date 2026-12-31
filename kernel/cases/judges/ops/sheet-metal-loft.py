# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Lofted flanges: a sheet between two outlines in parallel planes, rolled or folded into facets.

The judges build them from the outlines alone, see `ops/sheet_metal_help_three/loft_solid.py`. A cone is two exact cones.
Other bent ones are ruled surfaces through many points of both layers. Facets are what planes leave of a slab. The volume
of a bent closed one without a gap also follows from the support functions of its outlines.
"""
import math

from judge import Case

from ops.sheet_metal_help_three.loft_solid import occt_loft, scad_loft, volume


def circle(r, x=0, y=0):
    return [0, x, y, r]


def rect(a, b, rho=0, x=0, y=0):
    return [1, a, b, rho, x, y]


def stump(n, r0, r1, h, t, outside):
    """The volume of a sheet of n facets between two concentric circles, the corners on the circles."""
    a0, a1 = r0 * math.cos(math.pi / n), r1 * math.cos(math.pi / n)
    wide = t * math.hypot(h, a1 - a0) / h * (1 if outside else -1)
    one = lambda a, b: n * math.tan(math.pi / n) * h * (a * a + a * b + b * b) / 3
    return abs(one(a0 + wide, a1 + wide) - one(a0, a1))


def sizes_only(m):
    """What of OpenSCAD's answer counts where its faces do not: it rounds every corner to a multiple of 1/1048576 mm,
    so facets that lie in one plane, or meet in one point, fall apart into many."""
    return {k: getattr(m, k) for k in ('volume', 'area', 'centre', 'box', 'inertia')}


def loft(name, why, formula=True, rounded=False, **given):
    p = dict(lower=circle(40), upper=circle(20), height=50.0, t=2.0, outside=1, gap=0.0, facets=0.0,
             origin=[0, 0, 0], x=[1, 0, 0], y=[0, 1, 0])
    p.update(given)
    hand = None
    if formula is True and p['gap'] == 0 and p['facets'] == 0 and p['lower'][0] < 2 and p['origin'] == [0, 0, 0]:
        hand = lambda q: {'volume': volume(dict(vars(q))), 'bodies': 1}
    elif callable(formula):
        hand = formula
    return Case(name, why, p, occt=occt_loft, scad=scad_loft(p), formula=hand, scad_is=sizes_only if rounded else None)


CASES = [
    loft('cone', 'A cone outside of its outlines: the thickness is square to the slanting wall, not level.'),
    loft('cone_inside', 'The same circles with the sheet inside of them.', outside=0),
    loft('tube_gap', 'A tube with a seam that is open: the gap is a chord and not an angle.',
         lower=circle(20, 5, 7), upper=circle(20, 5, 7), height=30.0, t=1.0, gap=3.0,
         formula=lambda p: {'volume': math.pi * (441 - 400) * 30 * (1 - 2 * math.asin(1.5 / 40) * 2 / (2 * math.pi)),
                            'bodies': 1}),
    loft('tube_oblique', 'Two equal circles whose centres are shifted: an elliptic cylinder, its wall not even in level.',
         lower=circle(20), upper=circle(20, 18, 9), height=40.0, t=1.5),
    loft('cone_oblique', 'An oblique cone: every line of the wall has its own slope.',
         lower=circle(35), upper=circle(15, 14, -8), height=45.0, t=2.0),
    loft('cone_oblique_inside', 'An oblique cone with the sheet inside.', lower=circle(30), upper=circle(18, -9, 7),
         height=40.0, t=1.5, outside=0),
    loft('pyramid_bent', 'Square to square: round outer edges that are cut level, not square to the edge.',
         lower=rect(30, 30), upper=rect(15, 15), height=40.0),
    loft('rectangles_bent', 'Rectangles with other proportions: two slopes, and edges that lean both ways.',
         lower=rect(40, 20), upper=rect(18, 28, x=4, y=-3), height=35.0, t=1.5),
    loft('square_to_circle', 'A square below and a circle above, with an open seam: flat triangles and four cones.',
         lower=rect(30, 30), upper=circle(20), height=45.0, t=1.5, gap=1.0),
    loft('square_to_circle_welded', 'The same without a gap: the seam must leave no trace.',
         lower=rect(30, 30), upper=circle(20), height=45.0, t=1.5),
    loft('rounded_to_circle', 'A rectangle with round corners to a circle, the sheet outside.',
         lower=rect(36, 26, 8), upper=circle(16, 5, 2), height=40.0, t=2.0),
    loft('rounded_inside', 'Rounded rectangles with the sheet inside: no corner may be tighter than the sheet.',
         lower=rect(36, 26, 8), upper=rect(22, 18, 7, x=5, y=2), height=40.0, t=2.0, outside=0),
    loft('cone_facets_twelve', rounded=True, why='Facets of at most 30 degrees: a pyramid of 12 sides with its corners on the circles.',
         facets=30.0, formula=lambda p: {'volume': stump(12, 40, 20, 50, 2, True), 'bodies': 1}),
    loft('cone_facets_fifty', rounded=True, why='At most 50 degrees gives 8 facets of 45 degrees, not 7.2; the sheet inside.',
         facets=50.0, outside=0, formula=lambda p: {'volume': stump(8, 40, 20, 50, 2, False), 'bodies': 1}),
    loft('pyramid_facets_gap', 'A pyramid with creases at its edges and a seam that is open.',
         lower=rect(30, 30), upper=rect(15, 15), height=40.0, facets=45.0, gap=2.0),
    loft('square_to_circle_facets', rounded=True, why='A square to a circle in facets: the facets fan out from each corner of the square.',
         lower=rect(30, 30), upper=circle(20), height=45.0, t=1.5, facets=30.0),
    loft('square_to_circle_fine', rounded=True, why='Finer facets, a thick sheet and an open seam.',
         lower=rect(30, 30), upper=circle(20), height=45.0, t=4.0, facets=15.0, gap=1.5),
    loft('rectangles_facets_inside', 'Facets with the sheet inside of rectangles of other proportions.',
         lower=rect(40, 20), upper=rect(18, 28, x=4, y=-3), height=35.0, t=1.5, outside=0, facets=40.0),
    loft('cone_oblique_facets', rounded=True, why='An oblique cone in facets: none of its facets is like its neighbour.',
         lower=circle(35), upper=circle(15, 14, -8), height=45.0, facets=30.0),
    loft('angle_open_bent', 'Two sides that lean, with a round edge outside; the ends are open.',
         lower=[2, 0, 0, 40, 0, 40, 30], upper=[2, 5, 4, 33, 4, 33, 22], height=25.0),
    loft('u_open_facets', rounded=True, why='An open U with round corners in facets, narrower above.',
         lower=[3, 60, 40, 10], upper=[3, 60, 30, 6], height=30.0, t=1.5, facets=30.0),
    loft('u_open_bent', 'The same U rolled.', lower=[3, 60, 40, 10], upper=[3, 60, 30, 6], height=30.0, t=1.5),
    loft('aslant', rounded=True, why='A hood placed aslant in space and far from the origin.', lower=rect(36, 26, 8), upper=circle(16),
         height=40.0, facets=45.0, gap=2.0, origin=[150, -80, 40], x=[0.6, 0.8, 0], y=[-0.48, 0.36, 0.8]),
    loft('tiny', 'A cone of a few millimetres of thin foil: nothing may be lost to tolerances.',
         lower=circle(1.2), upper=circle(0.8), height=1.5, t=0.1),
    loft('large', 'A hopper of several metres.', lower=rect(1200, 900, 0), upper=circle(300, 100, 50), height=1800.0,
         t=8.0, gap=10.0),
]
