# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Extrude: from and up to flat and curved faces and chains of faces, with a distance beyond them."""
import math

from judge import Case
from occt import Refused, cone, cut, extrude, moved, solids, sphere, torus, turned
from ops.extrude_curves import SCAD, face, leaning, rim, tan
from ops.extrude_events import over, spots

# The target is a body whose section `profile` lies in the plane y = 0 (its second number is z) and goes from y = -40
# to 40, or a ball, a cone or a torus. `faces` are the pieces of the profile at which the extrusion ends. `long` is only
# for the judges: so far they extrude before they cut, and that lies inside of the target.
MAKE = '''
module thing() {
    if (target == "profile") translate([0, 40, 0]) rotate([90, 0, 0]) linear_extrude(80) flat(0, profile);
    if (target == "ball") translate([profile[0], profile[1], profile[2]]) sphere(profile[3], $fn = 2 * $fn);
    if (target == "cone") translate([0, 0, profile[0]]) cylinder(r1 = 0, r2 = profile[1], h = profile[2]);
    if (target == "torus") translate([0, 0, profile[2]]) rotate_extrude() translate([profile[0], 0]) circle(profile[1]);
}
module above(h) linear_extrude(h) flat();
module raised(h, d = degrees) if (d == 0) above(h);
    else leaning([for (r = outline) [r[3], r[4]]], h, tan(d));
module along(w) multmatrix([[1, 0, w[0] / w[2], 0], [0, 1, w[1] / w[2], 0], [0, 0, 1, 0]]) children();
step = way / norm(way) * beyond;
'''
UP_TO = MAKE + 'difference() { along(way) raised(long); translate(step) thing(); }'


def thing(p):
    n = p.profile
    if p.target == 'profile':
        return moved(turned(extrude(face(n), 80), 90, (1, 0, 0)), (0, 40, 0))
    if p.target == 'ball':
        return sphere(n[3], n[:3])
    if p.target == 'cone':
        return cone(0, n[1], n[2], (0, 0, n[0]))
    return torus(n[0], n[1], (0, 0, n[2]))


def step(p, by):
    size = math.sqrt(sum(x * x for x in p.way))
    return [x / size * by for x in p.way]


def long(p, height):
    if p.degrees:
        return leaning(spots(p.outline), height, tan(p.degrees))
    return extrude(face(p.outline), [x / p.way[2] * height for x in p.way])


def lowest(shape):
    """The part that stands on the plane of the outline."""
    found = [s for s in solids(shape) if min(at(s)) < 1e-6]
    if len(found) != 1:
        raise Refused('%d parts begin in the plane of the outline' % len(found))
    return found[0]


def at(solid):
    from OCP.Bnd import Bnd_Box
    from OCP.BRepBndLib import BRepBndLib
    box = Bnd_Box()
    BRepBndLib.AddOptimal_s(solid, box, False, False)
    box.SetGap(0.0)
    return [box.Get()[2]]


def up_to(p):
    return lowest(cut(long(p, p.long), moved(thing(p), step(p, p.beyond))))


def profile(*points):
    return [[0, 0, 1, *a, *b] for a, b in zip(points, points[1:] + points[:1])]


# Its lower side rises by 1 mm in 4
SLOPE = profile([-40, 0], [40, 20], [40, 60], [-40, 60])
STAIRS = profile([-20, 6], [2, 6], [2, 9], [20, 9], [20, 40], [-20, 40])
# From below: flat, a quarter of a round groove, upright, flat
GROOVE = [[0, 0, 1, -30, 8, -2, 8], [0, 0, 2, -2, 12, 4, -90, 0], [0, 0, 1, 2, 12, 2, 15], [0, 0, 1, 2, 15, 30, 15],
          [0, 0, 1, 30, 15, 30, 50], [0, 0, 1, 30, 50, -30, 50], [0, 0, 1, -30, 50, -30, 8]]
ROUND = [[0, 0, 2, 0, 20, 12, -180, 0], [0, 0, 1, 12, 20, 12, 60], [0, 0, 1, 12, 60, -12, 60],
         [0, 0, 1, -12, 60, -12, 20]]
BORE = [*rim(-30, -30, 30, 60), [0, 1, 2, 0, 0, 12, 360, 0]]
WAVE = [[0, 0, 4, 0, 1, -20, 10, -5, 2, 5, 22, 20, 10], [0, 0, 1, 20, 10, 20, 60], [0, 0, 1, 20, 60, -20, 60],
        [0, 0, 1, -20, 60, -20, 10]]


def given(target, faces, outline=None, long=30, beyond=0, degrees=0, way=(0, 0, 1), by='faces', kind='profile'):
    return dict(outline=outline or rim(-4, -3, 5, 4), target=kind, profile=target, faces=faces, by=by, long=long,
                beyond=beyond, degrees=degrees, way=list(way))


def round_top(z):
    """The volume below z(x) over the rectangle from x = -4 to 5 and y = -3 to 4."""
    return lambda p: {'volume': over(z, [-4, 5])['volume'] * 7}


# The border of the outline meets a round face between two corners of its facets, so that many are needed
FINE = (192, 384, 768)

CASES = [
    Case('slope', 'Up to a face that is not square to the way.', given(SLOPE, [0]),
         occt=up_to, scad=SCAD + UP_TO, formula=lambda p: {'volume': 63 * (10 + 0.5 / 4), 'faces': 6}),
    Case('slope_beyond', 'The same and 2.5 mm further: the end keeps its slope.', given(SLOPE, [0], beyond=2.5),
         occt=up_to, scad=SCAD + UP_TO, formula=lambda p: {'volume': 63 * (12.5 + 0.5 / 4)}),
    Case('slope_leaning', 'Leaning sides that end in the slope.', given(SLOPE, [0], degrees=15),
         occt=up_to, scad=SCAD + UP_TO),
    Case('slope_aslant', 'Along a direction that is not square to the outline, 1.5 mm further along it.',
         given(SLOPE, [0], way=(1, -2, 4), beyond=1.5), occt=up_to, scad=SCAD + UP_TO),
    Case('small_face', 'The face is smaller than the outline: its plane goes on.',
         given(profile([-1, 9], [1, 9], [1, 40], [-1, 40]), [0], by='small'),
         occt=lambda p: extrude(face(p.outline), 9), scad=SCAD + 'linear_extrude(9) flat();',
         formula=lambda p: {'volume': 63 * 9}),
    Case('round', 'Up to a cylinder from outside.', given(ROUND, [0]), occt=up_to, scad=SCAD + UP_TO,
         formula=round_top(lambda x: 20 - math.sqrt(144 - x * x)), fn=FINE),
    Case('round_before', 'It stops 3 mm before the cylinder, with the same round end.', given(ROUND, [0], beyond=-3),
         occt=up_to, scad=SCAD + UP_TO, formula=round_top(lambda x: 17 - math.sqrt(144 - x * x)), fn=FINE),
    Case('bore', 'From the middle of a bore up to its wall.', given(BORE, [4]), occt=up_to, scad=SCAD + UP_TO,
         formula=round_top(lambda x: math.sqrt(144 - x * x)), fn=FINE),
    Case('bore_leaning', 'With sides that lean outwards.', given(BORE, [4], degrees=20), occt=up_to,
         scad=SCAD + UP_TO, fn=FINE),
    Case('ball', 'Up to a ball.', given([1, 0, 20, 9], [], kind='ball', long=20), occt=up_to, scad=SCAD + UP_TO),
    Case('ball_beyond', 'Up to the surface of a ball and 4 mm further.',
         given([1, 0, 20, 9], [], kind='ball', long=20, beyond=4, by='surface'), occt=up_to, scad=SCAD + UP_TO),
    Case('cone', 'Up to a cone whose tip points at the outline.', given([6, 24, 30], [], kind='cone'),
         occt=up_to, scad=SCAD + UP_TO),
    Case('torus', 'Up to the lower side of a ring.',
         given([12, 5, 15], [], kind='torus', outline=rim(10, -2, 14, 2), long=15), occt=up_to, scad=SCAD + UP_TO),
    Case('stairs', 'A chain of two steps and the wall between them.', given(STAIRS, [0, 1, 2]), occt=up_to,
         scad=SCAD + UP_TO, formula=lambda p: {'volume': 7 * (6 * 6 + 3 * 9), 'faces': 8}),
    Case('groove', 'A chain of flat and round faces that pass smoothly into each other, and 1 mm beyond.',
         given(GROOVE, [0, 1, 2, 3], beyond=1), occt=up_to, scad=SCAD + UP_TO,
         formula=lambda p: {'volume': 7 * ((2 * 9) + over(lambda x: 13 - math.sqrt(max(16 - x * x, 0)),
                                                         [0, 3, 3.9, 3.99, 3.999, 4])['volume'] + 3 * 16)}, fn=FINE),
    Case('spline', 'Up to a face behind a spline, with bends to both sides.', given(WAVE, [0]), occt=up_to,
         scad=SCAD + UP_TO, fn=FINE),
]
