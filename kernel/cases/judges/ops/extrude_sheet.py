# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Extrude: outlines as surfaces that end at flat and curved faces and at chains of faces."""
import math

from judge import Case
from occt import compound, cut, extrude, faces, moved
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeWire
from ops.extrude_curves import edge, rim, tan
from ops.extrude_events import over
from ops.extrude_open import AREA, chain, strip
from ops.extrude_to import ROUND, SLOPE, STAIRS, given, step, thing

# A sheet has no volume, so OpenSCAD gets the walls laid flat, 1 mm thick. `top(x)` is where they end above x.
FLAT = '''
module wall(p, i, n) { long = norm(p[i + 1] - p[i]); translate([0, 0, 3 * i]) linear_extrude(1)
    polygon([[0, 0], [long, 0], for (k = [n:-1:0]) [long * k / n, top(p[i][0] + (p[i + 1][0] - p[i][0]) * k / n)]]); }
module laid(p, n = 1) for (i = [0:len(p) - 2]) wall(p, i, n);
'''
SLOPED = 'function top(x) = 10 + x / 4 + beyond;'
UNDER = 'function top(x) = 20 - sqrt(144 - x * x) + beyond;'


def up_to(p):
    """The long surface without what lies in the target. The target reaches further up than the surface."""
    if p.degrees:
        class Long:
            outline, height, degrees = p.outline, p.long, p.degrees
        long = strip(Long)
    else:
        wire = BRepBuilderAPI_MakeWire()
        for row in p.outline:
            wire.Add(edge(row))
        long = extrude(wire.Wire(), [x / p.way[2] * p.long for x in p.way])
    return compound(faces(cut(long, moved(thing(p), step(p, p.beyond))), lambda x, y, z: True))


def along(top, x, size, start, end):
    """The area below top(x) over a curve: `x` and `size`, mm for each step, are functions of a parameter."""
    return {'area': over(lambda t: top(x(t)) * size(t), [start, end])['volume']}


def slope(x):
    return 10 + x / 4


def under(x):
    return 20 - math.sqrt(144 - x * x)


def leaning_corner(p):
    """Both walls reach up to the height where their corner meets the slope; the first one is cut off by it."""
    t = tan(15)
    last = 50 / (4 - t)
    first = 10 * last + t * last**2 / 2 - 2 * (last - 10)**2
    return {'area': (first + 6 * last + t * last**2 / 2) / math.cos(math.radians(15))}


LINE, HOOK = [[-4, -3], [5, 4]], [[-6, 2], [4, 2], [4, -5], [9, -5]]

CASES = [
    Case('slope', 'One wall up to a face that rises along it.', given(SLOPE, [0], chain(LINE)), occt=up_to,
         scad=FLAT + SLOPED + 'laid([[-4, -3], [5, 4]]);',
         formula=lambda p: {'area': math.hypot(9, 7) * slope(0.5), 'faces': 1}, **AREA),
    Case('slope_beyond', 'Three walls, 2.5 mm beyond the face.', given(SLOPE, [0], chain(HOOK), beyond=2.5),
         occt=up_to, scad=FLAT + SLOPED + 'laid([[-6, 2], [4, 2], [4, -5], [9, -5]]);',
         formula=lambda p: {'area': 22 * 12.5 + (10 * -1 + 7 * 4 + 5 * 6.5) / 4, 'faces': 3}, **AREA),
    Case('slope_aslant', 'Along a direction that is not square to the outline.',
         given(SLOPE, [0], chain([[-4, 0], [5, 0]]), way=(0, 3, 4)), occt=up_to,
         scad=FLAT + 'function top(x) = 1.25 * (10 + x / 4); laid([[-4, 0], [5, 0]]);',
         formula=lambda p: {'area': 9 * slope(0.5) * 1.25}, **AREA),
    Case('slope_leaning', 'Leaning walls whose corner runs along a slope and ends in one.',
         given(SLOPE, [0], chain([[0, 0], [10, 0], [10, 6]]), degrees=15), occt=up_to,
         no_scad='it has no sheets, and laid flat these walls are no simple figures', formula=leaning_corner),
    Case('ellipse', 'A quarter of an ellipse up to a face that rises.',
         given(SLOPE, [0], [[0, 0, 3, 0, 0, 8, 5, 0, 0, 90]]), occt=up_to,
         no_scad='it has no length along an ellipse',
         formula=lambda p: along(slope, lambda t: 8 * math.cos(t),
                                 lambda t: math.hypot(8 * math.sin(t), 5 * math.cos(t)),
                                 0, math.pi / 2)),
    Case('frame', 'A closed rectangle without ends.', given(SLOPE, [0], rim(-4, -3, 5, 4)), occt=up_to,
         scad=FLAT + SLOPED + 'laid([[-4, -3], [5, -3], [5, 4], [-4, 4], [-4, -3]]);',
         formula=lambda p: {'area': 32 * slope(0.5), 'faces': 4}, **AREA),
    Case('tiny', 'A wall of a sixteenth of a millimetre up to a face of 80 mm.',
         given(SLOPE, [0], chain([[0, 0], [0.0625, 0]])), occt=up_to,
         scad=FLAT + SLOPED + 'laid([[0, 0], [0.0625, 0]]);', formula=lambda p: {'area': 0.0625 * slope(0.03125)}, **AREA),
    Case('stairs', 'Across a chain of two steps and the wall between them.',
         given(STAIRS, [0, 1, 2], chain([[-6, 0], [10, 12]])), occt=up_to,
         scad='linear_extrude(1) polygon([[0, 0], [20, 0], [20, 9], [10, 9], [10, 6], [0, 6]]);',
         formula=lambda p: {'area': 10 * 6 + 10 * 9, 'faces': 1}, **AREA),
    Case('round', 'Walls up to a cylinder.', given(ROUND, [0], chain(HOOK)), occt=up_to,
         scad=FLAT + UNDER + 'laid([[-6, 2], [4, 2], [4, -5], [9, -5]], $fn);',
         formula=lambda p: {'area': over(under, [-6, 4])['volume'] + 7 * under(4) + over(under, [4, 9])['volume']},
         **AREA),
    Case('round_before', 'An arc under a cylinder; it stops 1.5 mm before.',
         given(ROUND, [0], [[0, 0, 2, 1, 0, 6, 10, 170]], beyond=-1.5), occt=up_to,
         scad=UNDER + '''long = 6 * 160 * PI / 180;
             linear_extrude(1) polygon([[0, 0], [long, 0], for (k = [$fn:-1:0])
                 [long * k / $fn, top(1 + 6 * cos(10 + 160 * k / $fn))]]);''',
         formula=lambda p: along(lambda x: under(x) - 1.5, lambda t: 1 + 6 * math.cos(t), lambda t: 6,
                                 math.radians(10), math.radians(170)), **AREA),
    Case('ball', 'A circle around the axis of a ball: everywhere the same height.',
         given([0, 0, 20, 9], [], [[0, 0, 2, 0, 0, 5, 0, 360]], kind='ball', long=20), occt=up_to,
         scad='linear_extrude(1) square([10 * PI, 20 - sqrt(81 - 25)]);',
         formula=lambda p: {'area': 10 * math.pi * (20 - math.sqrt(56)), 'faces': 1}, **AREA),
]
