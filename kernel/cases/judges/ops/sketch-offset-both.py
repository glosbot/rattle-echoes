# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Curves to both sides at once: the frame between the two of an outline, the band between those of an open run."""
import importlib.util
import math
import os
from importlib.machinery import SourceFileLoader
from math import pi, sqrt

from judge import Case
from occt import BRepBuilderAPI_MakeEdge, Refused, compound, cut, length_of

# The helpers of the outlines around curves, and through them those of the offsets. Their cases stay over there.
_loader = SourceFileLoader('sketch_offset_around_ops',
                           os.path.join(os.path.dirname(__file__), 'sketch-offset-around.py'))
around = importlib.util.module_from_spec(importlib.util.spec_from_loader(_loader.name, _loader))
_loader.exec_module(around)
so = around.so
HEIGHT = so.HEIGHT


# `widths` are the two distances; the first belongs to the side where the point `towards` is.

def cut_frame(p):
    """With cut corners each border is put together from strips and fillings; see sketch-offset.py."""
    from types import SimpleNamespace
    out, inward = around.outer_inner(p)
    outer, inner = (so.grown(SimpleNamespace(outline=p.path, d=d), 'cut') for d in (out, -inward))
    return cut(outer, inner)


def ellipse_frame(p):
    x, y, a, b = map(float, p.ellipse)
    out, inward = p.widths                  # the point for the side lies outside
    # In eight pieces, because one whole curve is measured with too few places.
    old = so.wire([BRepBuilderAPI_MakeEdge(so.an_ellipse(p), i * pi / 4, (i + 1) * pi / 4).Edge() for i in range(8)])
    borders = so.moved_wires(old, out, so.GeomAbs_Arc) + so.moved_wires(old, -inward, so.GeomAbs_Arc)
    return compound([so.raised(f) for f in so.filled(borders)])


def frame(name, why, path, widths, towards, corners, **more):
    case = around.closed_case(name, why, path, widths, towards, 'sharp' if corners == 'cut' else corners, **more)
    if corners == 'cut':
        case.given['corners'] = corners
        out, inward = around.outer_inner(case_params(case))
        grow = 'offset(delta = %r, chamfer = true) polygon(points(path));'
        case.scad = so.scad('difference() { %s %s }' % (grow % float(out), grow % -float(inward)))
        case.occt = cut_frame
    return case


def case_params(case):
    from types import SimpleNamespace
    return SimpleNamespace(**case.given)


def run(name, why, path, widths, towards, corners='sharp', *, occt, scad, **more):
    return around.open_case(name, why, path, widths, towards, 'flat', corners, occt=occt, scad=scad, **more)


def egg_formula(p):
    """Beside a closed curve without dents: its length times both distances, and the two circles of the corners."""
    length = around.length_and_turn(p.path + [p.path[0]])[0]
    out, inward = around.outer_inner(p)
    return {'volume': HEIGHT * (length * (out + inward) + pi * (out ** 2 - inward ** 2)), 'bodies': 1}


def ellipse_formula(p):
    _, _, a, b = p.ellipse
    out, inward = p.widths
    return {'volume': HEIGHT * (so.around(a, b) * (out + inward) + pi * (out ** 2 - inward ** 2)), 'bodies': 1}


def inner_gone(p):
    """The curve on the outer side of the arc alone: nothing is left on the inner side, where the radius is used up."""
    edge, = so.pieces(p.path, closed=False)
    outer = around.offset_edge(edge, -p.widths[1])
    return {'near': 0.0, 'far': length_of(outer).Mass()}


L = so.lines
ELL_FAR = L((9000, -7000), (9040, -7000), (9040, -6980))

CASES = [
    # Outlines
    frame('rectangle', 'Both sides of a rectangle, the first distance outside.', so.RECTANGLE, [5, 2], [-10, 15],
          'sharp', formula=around.area(50 * 40 - 36 * 26, faces=10, bodies=1)),
    frame('towards_inside', 'The first distance belongs to the inside when the point lies there.', so.RECTANGLE,
          [5, 2], [20, 15], 'sharp', formula=around.area(44 * 34 - 30 * 20, faces=10, bodies=1)),
    frame('angle_round', 'Round corners on both sides.', so.ANGLE, [3, 4], [-10, 15], 'round',
          formula=lambda p: {'bodies': 1}),
    frame('angle_cut', 'Cut corners on both sides.', so.ANGLE, [3, 2], [-10, 15], 'cut',
          formula=lambda p: {'bodies': 1}),
    frame('rooms_two_holes', 'The inner side falls apart and the outer side does not.', so.ROOMS, [1, 3], [-10, 10],
          'round', formula=lambda p: {'bodies': 1}),
    frame('inner_vanishes', 'Nothing is left on the inner side.', so.RECTANGLE, [2, 16], [-10, 15], 'sharp',
          formula=around.area(44 * 34, faces=6, bodies=1)),
    Case('ellipse', 'Both sides of an ellipse are no ellipses.',
         dict(ellipse=[3, 1, 20, 8], closed=1, widths=[3, 2], towards=[-100, 0], corners='round'),
         occt=ellipse_frame, formula=ellipse_formula, fn=(192, 384, 768),
         scad='linear_extrude(10) translate([ellipse[0], ellipse[1]]) difference() { '
              'offset(r = widths[0]) scale([1, ellipse[3] / ellipse[2]]) circle(ellipse[2]); '
              'offset(r = -widths[1]) scale([1, ellipse[3] / ellipse[2]]) circle(ellipse[2]); }'),
    frame('egg', 'Both sides of an outline of two curves.', so.EGG, [3, 2], [-30, 0], 'round', formula=egg_formula,
          fn=(96, 192, 384)),
    frame('far_away', 'A place far from the origin.', L((9000, -7000), (9040, -7000), (9040, -6980), (9000, -6980)),
          [1, 3], [8990, -6990], 'sharp', formula=around.area(42 * 22 - 34 * 14, faces=10)),
    Case('tiny', 'Distances of 0.005 mm beside an outline of 1000 mm.',
         dict(path=L((0, 0), (1000, 0), (1000, 500), (0, 500)), closed=1, widths=[0.005, 0.005], towards=[-10, 15],
              corners='sharp', ends='flat'), occt=around.framed, formula=around.area(6000 * 0.005, faces=10, bodies=1),
         no_scad='it moves corners to a grid, which is too coarse for the moments of so thin a frame'),
    # Open runs: the two curves, closed across the ends
    run('arc_run', 'Beside an arc with distances that differ.', around.QUARTER, [5, 2], [0, 0], occt=around.band,
        scad='smooth', formula=around.band_formula),
    run('ess_run', 'Beside an S, which bends to both sides.', around.ESS, [3, 2], [0, 20], occt=around.band,
        scad='smooth', formula=around.band_formula, fn=(96, 192, 384)),
    run('line_arc_run', 'Beside a line that goes smoothly into an arc.', around.SWAN, [2, 4], [10, 15],
        occt=around.band, scad='smooth', formula=around.band_formula),
    run('ell_run_sharp', 'On the inner side of a corner the curves meet, on the outer side they go on.', around.ELL,
        [3, 1], [10, 10], occt=around.pieced, scad='lines', formula=around.area(50 * 4 - 9 + 1, faces=8)),
    run('zigzag_run_round', 'Round corners turn to both sides.', around.ZIGZAG, [3, 1], [5, 10], 'round',
        occt=around.pieced, scad='lines', fn=(96, 192, 384)),
    run('zigzag_run_cut', 'Cut corners turn to both sides.', L((0, 0), (20, 0), (20, 16), (45, 16)), [2, 3],
        [5, -10], 'cut', occt=around.pieced, scad='lines'),
    run('bump_side_vanishes', 'A bump in a run is narrower than twice the distance: below it, its sides are gone.',
        L((0, 0), (15, 0), (15, 4), (20, 4), (20, 0), (35, 0)), [6, 6], [5, 20], occt=around.pieced, scad='lines',
        formula=around.area(35 * 12 + 17 * 4, faces=10, bodies=1)),
    Case('arc_side_vanishes', 'Further inside an arc than its radius nothing is left on that side.',
         dict(path=around.QUARTER, closed=0, widths=[25, 2], towards=[0, 0], corners='sharp', ends='flat'),
         occt=inner_gone, formula=lambda p: {'near': 0.0, 'far': 22 * pi / 2},
         no_scad='OpenSCAD has no curves, and here there is no area'),
    # Wrong input
    Case('negative_distance', 'A distance below 0 is refused.',
         dict(path=around.LINE, closed=0, widths=[5, -2], towards=[10, 30], corners='sharp', ends='flat'),
         occt=around.negative, refused=True),
    Case('zero_distance', 'Both sides need a distance above 0.',
         dict(path=around.LINE, closed=0, widths=[0, 0], towards=[10, 30], corners='sharp', ends='flat'),
         occt=around.nothing_wide, refused=True),
    Case('apart', 'Curves that do not hang together have no sides.',
         dict(path=[[3, 0, 0, 20, 0], [3, 20, 5, 20, 20]], closed=0, widths=[2, 2], towards=[10, 10],
              corners='sharp', ends='flat'),
         occt=lambda p: so.wire([so.line(r[1:3], r[3:5]) for r in p.path]), refused=True),
]
