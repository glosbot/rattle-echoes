# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Offset of areas: flat areas with holes made larger or smaller, pushed up by 10 mm so that they can be measured."""
import importlib.machinery
import importlib.util
import math
import os
from math import pi, sin, sqrt

from judge import Case
from occt import TopAbs_SOLID, compound, cut, join, merged, parts
from OCP.BRepBuilderAPI import BRepBuilderAPI_NurbsConvert
from OCP.GeomAbs import GeomAbs_Arc, GeomAbs_Intersection


def helpers():
    """The helpers of sketch-offset.py, whose name has a hyphen. Its cases stay in that module."""
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'sketch-offset.py')
    loader = importlib.machinery.SourceFileLoader('sketch_offset_helpers', path)
    module = importlib.util.module_from_spec(importlib.util.spec_from_loader(loader.name, loader))
    loader.exec_module(module)
    return module


so = helpers()


# The parameter `rows` holds all borders: [area, border, kind, x, y, ...], with the kinds of sketch-offset.py.
# Border 0 of an area is its outer one and goes counter-clockwise, its holes go clockwise. `ellipses` holds holes that
# are whole ellipses, [area, x, y, a, b].

def borders(p, area):
    found = {}
    for row in p.rows:
        if row[0] == area:
            found.setdefault(row[1], []).append(row[2:])
    return [found[n] for n in sorted(found)]


def area_numbers(p):
    return sorted({row[0] for row in p.rows})


def prisms(wires):
    return [so.extrude(f, so.HEIGHT) for f in so.filled(wires)]


def one(found):
    return compound(found) if len(found) < 2 else join(*found)


def moved_border(rows, d, kind):
    new = so.moved_wires(so.wire(so.pieces(rows)), d, kind)
    return [so.whole(w) for w in new] if any(r[0] == 2 for r in rows) else new


def ellipse_wire(x, y, a, b):
    # In eight pieces, because one whole curve is measured with too few places.
    elips = so.gp_Elips(so.frame((x, y, 0)), a, b)
    return so.wire([so.BRepBuilderAPI_MakeEdge(elips, i * pi / 4, (i + 1) * pi / 4).Edge() for i in range(8)])


def moved(p, kind=GeomAbs_Intersection):
    """Each area for itself: its outer border moved out, less its holes moved in. Then all of them joined."""
    found, curved = [], False
    for area in area_numbers(p):
        outer, *holes = borders(p, area)
        curved |= any(r[0] == 2 for rows in [outer, *holes] for r in rows)
        body = one(prisms(moved_border(outer, p.d, kind)))
        less = []
        for rows in holes:
            # A hole is moved the other way, as an outline of its own that goes counter-clockwise.
            less += prisms(moved_border(backwards(rows), -p.d, kind))
        for row in getattr(p, 'ellipses', []):
            if row[0] == area:
                less += prisms(so.moved_wires(ellipse_wire(*map(float, row[1:])), -p.d, GeomAbs_Arc))
        if less and parts(body, TopAbs_SOLID):
            body = cut(body, *less)
        found += parts(body, TopAbs_SOLID)
    # Merged here already: left to the judge, its list of faces keeps the halves of a round hole that its own count
    # makes one.
    body = merged(one(found))
    # It measures a surface of splines from knot to knot, and one that was pushed up with too few places.
    return BRepBuilderAPI_NurbsConvert(body, True).Shape() if curved else body


def round_moved(p):
    return moved(p, GeomAbs_Arc)


def backwards(rows):
    """The same outline the other way round."""
    ends = [r[1:3] for r in rows[1:]] + [rows[0][1:3]]
    found = []
    for row, end in reversed(list(zip(rows, ends))):
        if row[0] == 0:
            found.append([0, *end])
        elif row[0] == 1:
            found.append([1, *end, -row[3]])
        else:
            found.append([2, *end, *row[5:7], *row[3:5]])
    return found


def put_together(p):
    """The second way: the areas, and the strips and fillings beside all of their borders."""
    base, more = [], []
    for area in area_numbers(p):
        outer, *holes = borders(p, area)
        face = so.raised(so.face(so.wire(so.pieces(outer))))
        if holes:
            face = cut(face, *[so.raised(so.face(so.wire(so.pieces(backwards(h))))) for h in holes])
        base.append(face)
        for rows in [outer, *holes]:
            more += [so.raised(f) for f in so.swept(rows, [-p.d], p.corners)]
    body = one(base)
    return merged(join(body, *more) if p.d > 0 else cut(body, *more))


def of(outlines, d):
    """The same way for one outline that stands for areas that are joined first."""
    def make(p):
        return merged(one(prisms(so.moved_wires(so.wire(so.pieces(outlines)), d, GeomAbs_Intersection))))
    return make


# OpenSCAD: all areas at once, then the offset.
SCAD_AREAS = '''
function pick(a, b) = [for (r = rows) if (r[0] == a && r[1] == b) [for (i = [2 : len(r) - 1]) r[i]]];
module areas() {
    for (a = [0 : max([for (r = rows) r[0]])]) difference() {
        polygon(points(pick(a, 0)));
        for (b = [1 : 4]) if (len(pick(a, b)) > 0) polygon(points(pick(a, b)));
        %s
    }
}
'''
ELLIPSES = 'for (e = ellipses) if (e[0] == a) translate([e[1], e[2]]) scale([1, e[4] / e[3]]) circle(e[3]);'


def scad(offset, ellipses=False):
    return so.scad(offset + ' areas();') + SCAD_AREAS % (ELLIPSES if ellipses else '')


SHARP = scad('offset(delta = d)')
ROUND = scad('offset(r = d)')
CUT = scad('offset(delta = d, chamfer = true)')


def B(area, border, outline):
    return [[area, border, *row] for row in outline]


def box(x, y, w, h):
    return so.lines((x, y), (x + w, y), (x + w, y + h), (x, y + h))


def hole(x, y, w, h):
    return so.lines((x, y), (x, y + h), (x + w, y + h), (x + w, y))


def disc(x, y, r):
    return [[1, x - r, y, 1.0], [1, x + r, y, 1.0]]


def ring(x, y, r):
    return [[1, x - r, y, -1.0], [1, x + r, y, -1.0]]


# A half disc of 10 mm as a hole, and a slot with round ends, 16 long and 12 wide.
D_HOLE = backwards([[0, 20, 14], [1, 40, 14, 1.0]])
SLOT_HOLE = backwards([[0, 22, 14], [1, 38, 14, 1.0], [0, 38, 26], [1, 22, 26, 1.0]])
EGG = [[2, 10, 15, 10, -1, 44, 3], [2, 44, 15, 44, 27, 10, 31]]
EGG_HOLE = backwards(EGG)

PLATE = box(0, 0, 60, 40)
ROUND_HOLE = B(0, 0, PLATE) + B(0, 1, ring(30, 20, 8))
SQUARE_HOLE = B(0, 0, PLATE) + B(0, 1, hole(20, 15, 20, 10))
HALF_DISC = B(0, 0, PLATE) + B(0, 1, D_HOLE)


def volume(area, **more):
    return dict(volume=so.HEIGHT * area, **more)


def around(a, b):
    return so.around(a, b)


def lens(r, apart):
    """What two discs of the same size share."""
    return 2 * r * r * math.acos(apart / (2 * r)) - apart / 2 * sqrt(4 * r * r - apart * apart)


def shared(a, b, apart):
    """What two discs share whose borders cross."""
    one, other = math.acos((apart ** 2 + a * a - b * b) / (2 * apart * a)), math.acos(
        (apart ** 2 + b * b - a * a) / (2 * apart * b))
    return a * a * one + b * b * other - apart * a * sin(one)


def d_area(d):
    """The half disc of 10 mm grown by d with sharp corners."""
    r = 10 + d
    return r * r * (pi / 2 + math.asin(d / r)) + d * sqrt(r * r - d * d)


CUT_OFF = (sqrt(2) - 1) ** 2


def sh(name, why, rows, d, formula=None, corners='sharp', occt=moved, **more):
    kind = {'sharp': SHARP, 'straight': SHARP, 'round': ROUND, 'cut': CUT}[corners]
    if corners == 'round' and occt is moved:
        occt = round_moved
    if corners == 'cut' and occt is moved:
        occt = put_together
    if 'no_scad' not in more:
        more.setdefault('scad', kind)
    given = dict(rows=rows, d=d, corners=corners)
    if 'ellipses' in more:
        given['ellipses'] = more.pop('ellipses')
    return Case(name, why, given, occt=occt, formula=formula, **more)


CASES = [
    # A plate with a hole, all corners
    sh('round_hole_grown', 'The plate grows and its round hole shrinks.', ROUND_HOLE, 3,
       lambda p: volume(66 * 46 - pi * 25, bodies=1, faces=7)),
    sh('round_hole_shrunk', 'The plate shrinks and its round hole grows.', ROUND_HOLE, -3,
       lambda p: volume(54 * 34 - pi * 121, bodies=1, faces=7)),
    sh('square_hole_sharp', 'Sharp corners outside; those of the hole just meet.', SQUARE_HOLE, 3,
       lambda p: volume(66 * 46 - 14 * 4, faces=10)),
    sh('square_hole_straight', 'The corners of the hole point to where its border moves.', SQUARE_HOLE, -3,
       lambda p: volume(54 * 34 - 26 * 16, faces=10), corners='straight'),
    sh('square_hole_round', 'Arcs stand in the corners of the hole.', SQUARE_HOLE, -3,
       lambda p: volume(54 * 34 - (200 + 2 * 3 * 30 + 9 * pi), faces=14), corners='round'),
    sh('square_hole_grown_round', 'Arcs outside, none in the hole.', SQUARE_HOLE, 3,
       lambda p: volume(2400 + 2 * 3 * 100 + 9 * pi - 14 * 4, faces=14), corners='round'),
    sh('square_hole_cut', 'The corners of the hole are cut.', SQUARE_HOLE, -3,
       lambda p: volume(54 * 34 - (26 * 16 - 4 * 9 * CUT_OFF), faces=14), corners='cut'),
    sh('square_hole_grown_cut', 'The outer corners are cut, those of the hole just meet.', SQUARE_HOLE, 3,
       lambda p: volume(66 * 46 - 4 * 9 * CUT_OFF - 14 * 4, faces=14), corners='cut'),
    # Holes with arcs
    sh('d_hole_sharp', 'At the corners of a half disc the arc goes on on its circle.', HALF_DISC, -2,
       lambda p: volume(56 * 36 - d_area(2), faces=8),
       no_scad='OpenSCAD has facets for the arc, and the last of them goes on straight: see d_hole_straight'),
    sh('d_hole_straight', 'The same corners when the arc goes on straight.', HALF_DISC, -2,
       lambda p: volume(56 * 36 - (72 * pi + 48)), corners='straight', occt=None,
       no_occt='OpenCascade lets the arc go on on its circle: see d_hole_sharp', fn=(1536, 3072, 6144),
       wider={'volume': 1e-4, 'area': 1e-4, 'inertia': 2e-4},
       wider_why='OpenSCAD: the last facet of an arc stands half a facet beside its tangent, so the error falls with '
       'the number of facets and not with its square. The formula is exact.'),
    sh('d_hole_round', 'Arcs around the ends of an arc in a hole.', HALF_DISC, -2,
       lambda p: volume(56 * 36 - (50 * pi + (10 * pi + 20) * 2 + 4 * pi), faces=10), corners='round'),
    sh('d_hole_cut', 'Cut corners between an arc and a line.', HALF_DISC, -2,
       lambda p: volume(56 * 36 - (50 * pi + (10 * pi + 20) * 2 + 2 * pi + 2 * (4 - 4 * CUT_OFF)), faces=12),
       corners='cut',
       fn=(768, 1536, 3072)),
    sh('d_hole_grown', 'The half disc shrinks: its arc and line just meet.', HALF_DISC, 2,
       lambda p: volume(64 * 44 - (64 * math.acos(2 / 8) - 2 * sqrt(60)), faces=8), fn=(768, 1536, 3072)),
    sh('slot_hole_grown', 'A hole with round ends gets narrower.', B(0, 0, PLATE) + B(0, 1, SLOT_HOLE), 4,
       lambda p: volume(68 * 48 - (16 * 4 + pi * 4), faces=10)),
    sh('slot_hole_gone', 'A hole with round ends that is used up.', B(0, 0, PLATE) + B(0, 1, SLOT_HOLE), 6.5,
       lambda p: volume(73 * 53, faces=6)),
    # Holes that vanish, break out or merge
    sh('hole_fills', 'A hole that is narrower than twice the distance.', B(0, 0, PLATE) + B(0, 1, hole(20, 15, 6, 6)),
       4, lambda p: volume(68 * 48, faces=6, bodies=1), occt=put_together),
    sh('hole_just_fills', 'The walls of a hole meet at just this distance: nothing of it stays.',
       B(0, 0, PLATE) + B(0, 1, hole(20, 15, 6, 6)), 3, lambda p: volume(66 * 46, faces=6, bodies=1),
       occt=put_together),
    sh('round_hole_fills', 'A round hole that is smaller than the distance.', B(0, 0, PLATE) + B(0, 1, ring(30, 20, 3)),
       4, lambda p: volume(68 * 48, faces=6, bodies=1), occt=None,
       no_occt='OpenCascade does not finish the offset of a circle that is used up, which is no answer'),
    sh('hole_breaks_out', 'A hole that reaches the border when the plate shrinks.',
       B(0, 0, PLATE) + B(0, 1, hole(4, 10, 10, 10)), -2.5,
       lambda p: volume(55 * 35 - 14 * 15, faces=10, bodies=1)),
    sh('round_hole_breaks_out', 'A round hole that reaches two sides and cuts the corner off.',
       B(0, 0, PLATE) + B(0, 1, ring(10, 10, 7)), -2.5, lambda p: {'bodies': 2}, fn=(768, 1536, 3072)),
    sh('two_holes_merge', 'The wall between two holes goes, and they are one.',
       B(0, 0, PLATE) + B(0, 1, hole(10, 15, 18, 10)) + B(0, 2, hole(32, 15, 18, 10)), -3,
       lambda p: volume(54 * 34 - 46 * 16, faces=10, bodies=1)),
    sh('two_round_holes_merge', 'Two round holes that grow into each other.',
       B(0, 0, PLATE) + B(0, 1, ring(22, 20, 6)) + B(0, 2, ring(38, 20, 6)), -3,
       lambda p: volume(54 * 34 - 2 * pi * 81 + lens(9, 16), faces=8, bodies=1), fn=(768, 1536, 3072)),
    # Areas that fall apart or vanish
    sh('frame_falls_apart', 'Two walls of a frame go, and the other two are left.',
       B(0, 0, PLATE) + B(0, 1, hole(10, 3, 40, 34)), -2, lambda p: volume(2 * 6 * 36, faces=12, bodies=2)),
    sh('ring_opens', 'The thin side of a ring goes, and a C is left.', B(0, 0, disc(0, 0, 20)) + B(0, 1,
       ring(3, 0, 16)), -1.5, lambda p: volume(pi * 18.5 ** 2 - shared(18.5, 17.5, 3), bodies=1, faces=4),
       fn=(1536, 3072, 6144)),
    sh('hole_splits_plate', 'A large hole leaves thin walls, which go.', B(0, 0, PLATE) + B(0, 1, ring(30, 20, 18)),
       -3, lambda p: {'bodies': 2}, fn=(384, 768, 1536)),
    sh('nothing_left', 'Walls of 5 mm lose 3 mm from each side.', B(0, 0, PLATE) + B(0, 1, hole(5, 5, 50, 30)), -3,
       occt=put_together),
    # Several areas
    sh('areas_merge', 'Two areas grow into each other.', B(0, 0, box(0, 0, 20, 20)) + B(1, 0, box(24, 0, 20, 20)), 3,
       lambda p: volume(2 * 26 * 26 - 2 * 26, faces=6, bodies=1)),
    sh('areas_stay_apart', 'Two areas that grow and do not reach each other.',
       B(0, 0, box(0, 0, 20, 20)) + B(1, 0, box(28, 0, 20, 20)), 3,
       lambda p: volume(2 * 26 * 26, faces=12, bodies=2)),
    sh('discs_merge', 'Two discs grow into each other and keep their arcs.',
       B(0, 0, disc(0, 0, 8)) + B(1, 0, disc(20, 0, 8)), 3,
       lambda p: volume(2 * pi * 121 - lens(11, 20), bodies=1, faces=4), fn=(384, 768, 1536)),
    sh('corners_touch_grown', 'Two areas that touch in a point grow into one.',
       B(0, 0, box(0, 0, 20, 20)) + B(1, 0, box(20, 20, 20, 20)), 3,
       lambda p: volume(2 * 26 * 26 - 36, faces=10, bodies=1)),
    sh('corners_touch_shrunk', 'Two areas that touch in a point stay two, and smaller.',
       B(0, 0, box(0, 0, 20, 20)) + B(1, 0, box(20, 20, 20, 20)), -3,
       lambda p: volume(2 * 14 * 14, faces=12, bodies=2)),
    sh('sides_touch_shrunk', 'Two areas with a common side are one before they shrink.',
       B(0, 0, box(0, 0, 20, 20)) + B(1, 0, box(20, 0, 20, 20)), -3,
       lambda p: volume(34 * 14, faces=6, bodies=1), occt=of(box(0, 0, 40, 20), -3)),
    sh('overlap_shrunk', 'Two areas that lie over each other are one before they shrink.',
       B(0, 0, box(0, 0, 30, 20)) + B(1, 0, box(20, 10, 30, 20)), -3,
       lambda p: volume(2 * 24 * 14 - 4 * 4, faces=10, bodies=1),
       occt=of(so.lines((0, 0), (30, 0), (30, 10), (50, 10), (50, 30), (20, 30), (20, 20), (0, 20)), -3)),
    # An island inside of a hole
    sh('island_grown', 'The island grows and the hole around it shrinks.',
       B(0, 0, box(0, 0, 60, 60)) + B(0, 1, hole(10, 10, 40, 40)) + B(1, 0, box(20, 20, 20, 20)), 2,
       lambda p: volume(64 * 64 - 36 * 36 + 24 * 24, faces=16, bodies=2)),
    sh('island_shrunk', 'The island shrinks and the hole around it grows.',
       B(0, 0, box(0, 0, 60, 60)) + B(0, 1, hole(10, 10, 40, 40)) + B(1, 0, box(20, 20, 20, 20)), -3,
       lambda p: volume(54 * 54 - 46 * 46 + 14 * 14, faces=16, bodies=2)),
    sh('island_reaches', 'The island and the hole meet all around, and the plate is whole.',
       B(0, 0, box(0, 0, 60, 60)) + B(0, 1, hole(10, 10, 40, 40)) + B(1, 0, box(20, 20, 20, 20)), 6,
       lambda p: volume(72 * 72, faces=6, bodies=1), occt=put_together),
    # Small and far
    sh('tiny_hole_grows', 'A hole of 0.01 mm in a plate of 1000 mm gets 4 mm wide.',
       B(0, 0, box(0, 0, 1000, 1000)) + B(0, 1, hole(500, 500, 0.01, 0.01)), -2,
       lambda p: volume(996 * 996 - 4.01 * 4.01, faces=10)),
    sh('tiny_hole_fills', 'A hole of 0.01 mm that goes.',
       B(0, 0, box(0, 0, 1000, 1000)) + B(0, 1, hole(500, 500, 0.01, 0.01)), 2, lambda p: volume(1004 * 1004, faces=6),
       occt=put_together),
    sh('tiny_round_hole', 'A round hole of 0.005 mm radius gets 2 mm wider.',
       B(0, 0, box(0, 0, 1000, 1000)) + B(0, 1, ring(500, 500, 0.005)), -2,
       lambda p: volume(996 * 996 - pi * 2.005 ** 2, faces=7),
       # With some numbers of facets (48, 64, 96) OpenSCAD's STL of such tiny sides lies up to 0.4 mm off.
       fn=(12, 24, 48)),
    sh('far_away', 'A plate with a hole far from the origin.',
       B(0, 0, box(9000, -7000, 60, 40)) + B(0, 1, hole(9020, -6985, 20, 10)), 2.5,
       lambda p: volume(65 * 45 - 15 * 5, faces=10)),
    sh('far_away_round', 'A plate with a round hole far from the origin.',
       B(0, 0, box(9000, -7000, 60, 40)) + B(0, 1, ring(9030, -6980, 8)), 2.5,
       lambda p: volume(65 * 45 - pi * 5.5 ** 2, faces=7),
       no_scad='it measures curved bodies with corners of 24 bits, which this far out is 0.001 mm'),
    # Curves
    sh('ellipse_hole_grown', 'Beside an ellipse in a hole runs no ellipse.', B(0, 0, PLATE), 3,
       lambda p: volume(66 * 46 - (pi * 98 - around(14, 7) * 3 + 9 * pi)), ellipses=[[0, 30, 20, 14, 7]],
       scad=scad('offset(delta = d)', True), fn=(192, 384, 768)),
    sh('ellipse_hole_shrunk', 'An ellipse in a hole grows.', B(0, 0, PLATE), -3,
       lambda p: volume(54 * 34 - (pi * 98 + around(14, 7) * 3 + 9 * pi)), ellipses=[[0, 30, 20, 14, 7]],
       scad=scad('offset(delta = d)', True), fn=(192, 384, 768)),
    sh('egg_hole_grown', 'A hole of two curves of Bezier gets smaller.', B(0, 0, PLATE) + B(0, 1, EGG_HOLE), 3,
       lambda p: {'bodies': 1}, fn=(384, 768, 1536)),
    sh('egg_hole_shrunk', 'A hole of two curves of Bezier gets larger.', B(0, 0, box(-10, -10, 80, 60))
       + B(0, 1, EGG_HOLE), -3, lambda p: {'bodies': 1}, fn=(384, 768, 1536)),
]
