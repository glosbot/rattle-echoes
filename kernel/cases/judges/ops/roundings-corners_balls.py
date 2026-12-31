# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Corners in which three or more roundings of one radius meet: a ball rests in the corner."""
import itertools
import math
from math import acos, asin, pi, sin, sqrt

import numpy as np

from judge import Case
from occt import Refused, box, cut, cylinder, done, edges, extrude, fillet, join, near, turned
from ops.roundings_corners_help import numeric, sewn, unit
from ops.roundings_corners_help.balls import BITE, ONE, POCKET, hulled, sector_scad

try:
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeSolid,
                                    BRepBuilderAPI_MakeWire)
    from OCP.BRepOffset import BRepOffset_Mode
    from OCP.BRepOffsetAPI import BRepOffsetAPI_MakeOffsetShape
    from OCP.GeomAbs import GeomAbs_JoinType
    from OCP.TopAbs import TopAbs_SHELL
    from OCP.TopExp import TopExp_Explorer
    from OCP.TopoDS import TopoDS
    from OCP.GC import GC_MakeArcOfCircle
    from OCP.gp import gp_Pnt
except ImportError:
    pass    # judge.py says so


# ---- flat faces: the ball rests in every corner of the body moved inwards ----

BLOCK = [30, 20, 10]
FINE = (96, 192, 384)      # where the facets of 192 still decide


def cuboid(size, skew=None):
    """Corners and faces of a block or, with three directions, of a crooked one."""
    a, b, c = [np.array(v, dtype=float) for v in (skew or np.diag(size))]
    points = [p + q for p in (0 * a, a, a + b, b) for q in (0 * c, c)]
    faces = [[0, 6, 4, 2], [1, 3, 5, 7], [0, 2, 3, 1], [2, 4, 5, 3], [4, 6, 7, 5], [6, 0, 1, 7]]
    return points, faces


def prism_of(corners, high):
    n = len(corners)
    points = [np.array([x, y, z], float) for z in (0, high) for x, y in corners]
    faces = [list(range(n))[::-1], [n + k for k in range(n)]]
    faces += [[k, (k + 1) % n, n + (k + 1) % n, n + k] for k in range(n)]
    return points, faces


def sharp(degrees, long, high):
    wide = long * math.tan(math.radians(degrees) / 2)
    return prism_of([(0, 0), (long, -wide), (long, wide)], high)


def pyramid_of(sides, wide, high):
    points = [np.array([wide * math.cos(2 * pi * k / sides), wide * math.sin(2 * pi * k / sides), 0.0])
              for k in range(sides)] + [np.array([0.0, 0, high])]
    faces = [list(range(sides))[::-1]] + [[k, (k + 1) % sides, sides] for k in range(sides)]
    return points, faces


def tetra(points):
    return [np.array(p, float) for p in points], [[0, 1, 2], [0, 3, 1], [0, 2, 3], [1, 3, 2]]


def planes_of(points, faces):
    """For each face the normal n out of the body and c with n x = c."""
    centre = sum(points) / len(points)
    found = []
    for face in faces:
        a, b, c = (points[k] for k in face[:3])
        n = unit(np.cross(b - a, c - a))
        if n @ (a - centre) < 0:
            n = -n
        found.append((n, float(n @ a)))
    return found


def inset(points, faces, r):
    """The corners of the body whose faces lie r further in."""
    planes = [(n, c - r) for n, c in planes_of(points, faces)]
    corners = []
    for three in itertools.combinations(planes, 3):
        rows = np.array([n for n, _ in three])
        if abs(np.linalg.det(rows)) < 1e-9:
            continue
        p = np.linalg.solve(rows, [c for _, c in three])
        if all(n @ p <= c + 1e-7 for n, c in planes) and all(np.linalg.norm(p - q) > 1e-6 for q in corners):
            corners.append(p)
    return planes, corners


def flat_formula(points, faces, r):
    """Steiner: the body moved inwards, its area and half the sum of length times angle of its edges."""
    planes, corners = inset(points, faces, r)
    inner = sum(corners) / len(corners)
    volume, area, on = 0.0, 0.0, []
    for n, c in planes:
        here = [p for p in corners if abs(n @ p - c) < 1e-6]
        on.append(here)
        middle = sum(here) / len(here)
        x = unit(here[0] - middle)
        y = np.cross(n, x)
        here = sorted(here, key=lambda p: math.atan2((p - middle) @ y, (p - middle) @ x))
        size = sum(np.cross(a - middle, b - middle) @ n for a, b in zip(here, here[1:] + here[:1])) / 2
        area += size
        volume += size * (c - n @ inner) / 3
    bend = 0.0
    for (i, (n, _)), (j, (m, _)) in itertools.combinations(enumerate(planes), 2):
        both = [p for p in on[i] if any(np.linalg.norm(p - q) < 1e-6 for q in on[j])]
        if len(both) == 2:
            bend += np.linalg.norm(both[0] - both[1]) * acos(float(np.clip(n @ m, -1, 1))) / 2
    return {'volume': volume + area * r + bend * r * r + 4 / 3 * pi * r ** 3,
            'area': area + 2 * bend * r + 4 * pi * r * r, 'bodies': 1}


def flat_solid(points, faces):
    return sewn([[points[k] for k in f] for f in faces], 'flat body')


def all_round(body, r):
    return fillet(body, r, edges(body))


def grown(points, faces, r):
    """A second way of OpenCascade: the body moved inwards, grown by a ball. Where four and more faces meet, its own
    rounding of all edges leaves a corner that is not the ball, by up to 0.05 mm."""
    planes, corners = inset(points, faces, r)
    found = []
    for n, d in planes:
        here = [p for p in corners if abs(n @ p - d) < 1e-6]
        middle = sum(here) / len(here)
        x = unit(here[0] - middle)
        y = np.cross(n, x)
        found.append(sorted(here, key=lambda p: math.atan2((p - middle) @ y, (p - middle) @ x)))
    return offset(sewn(found, 'inset body'), r)


def offset(inner, r):
    """The body that a ball of radius r fills that moves in `inner`."""
    maker = BRepOffsetAPI_MakeOffsetShape()
    maker.PerformByJoin(inner, float(r), 1e-7, BRepOffset_Mode.BRepOffset_Skin, False, False,
                        GeomAbs_JoinType.GeomAbs_Arc)
    shell = TopExp_Explorer(maker.Shape(), TopAbs_SHELL).Current()
    return done(BRepBuilderAPI_MakeSolid(TopoDS.Shell_s(shell)), 'offset')


def flats(name, why, body, r, turn=None, fn=(48, 96, 192)):
    points, faces = body
    # Each face turns left when seen from outside.
    centre = sum(points) / len(points)
    faces = [f if np.cross(points[f[1]] - points[f[0]], points[f[2]] - points[f[0]]) @ (points[f[0]] - centre) > 0
             else f[::-1] for f in faces]
    given = dict(r=r, points=[[float(x) for x in q] for q in points], faces=faces)
    if turn:
        given.update(angle=turn[0], axis=turn[1])
    planes, corners = inset(points, faces, r)
    four = max(sum(k in f for f in faces) for k in range(len(points))) > 3
    count = len(faces) + len({frozenset((a, b)) for f in faces for a, b in zip(f, f[1:] + f[:1])}) + len(points)

    def occt_(p):
        found = grown(points, faces, p.r) if four else all_round(flat_solid(points, faces), p.r)
        return turned(found, p.angle, p.axis) if turn else found

    def formula(p):
        found = flat_formula(points, faces, p.r)
        found.update(faces=count, edges=0)
        return found
    code = hulled(planes, corners)
    if turn:
        code = code.replace('cloud(concat', 'rotate(a = angle, v = axis) cloud(concat')
    return Case(name, why, given, occt=occt_, scad=code, formula=formula, fn=fn)


# ---- prisms with arcs ----

def segment(radius, off):
    """A circle beyond a line at a distance from the centre: area, arc, chord."""
    half = acos(off / radius)
    return radius * radius * (half - sin(half) * math.cos(half)), 2 * radius * half, 2 * radius * sin(half)


def prism_formula(area, around, high, r):
    """`area` and `around` of the inset outline, `high` of the body before it is moved inwards."""
    high -= 2 * r
    volume, size = area * high, 2 * area + around * high
    bend = pi * high + pi / 2 * around
    return {'volume': volume + size * r + bend * r * r + 4 / 3 * pi * r ** 3,
            'area': size + 2 * bend * r + 4 * pi * r * r, 'bodies': 1}


def outline_edge(a, b, through=None):
    def p(q):
        return gp_Pnt(float(q[0]), float(q[1]), 0.0)
    if through is None:
        return BRepBuilderAPI_MakeEdge(p(a), p(b)).Edge()
    return BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(p(a), p(through), p(b)).Value()).Edge()


def outline_face(pieces):
    wire = BRepBuilderAPI_MakeWire()
    for piece in pieces:
        wire.Add(outline_edge(*piece))
    return BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()


def half_disc(R):
    return outline_face([((R, 0), (-R, 0), (0, R)), ((-R, 0), (R, 0))])


def quarter_disc(R):
    s = R * sqrt(0.5)
    return outline_face([((0, 0), (R, 0)), ((R, 0), (0, R), (s, s)), ((0, R), (0, 0))])


def half_formula(R, high, r):
    area, arc, chord = segment(R - r, r)
    return prism_formula(area, arc + chord, high, r)


def quarter_formula(R, high, r):
    s = R - r
    top = sqrt(s * s - r * r)
    area = numeric(lambda x: sqrt(s * s - x * x) - r, r, top)
    around = s * (pi / 2 - 2 * asin(r / s)) + 2 * (top - r)
    return prism_formula(area, around, high, r)


def counted(found, faces):
    found.update(faces=faces, edges=0)
    return found


def half_cylinder(p):
    return all_round(extrude(half_disc(10), 12), p.r)


def half(name, why, r, turn=None, fn=(48, 96, 192)):
    given = dict(r=r)
    if turn:
        given.update(angle=turn[0], axis=turn[1])
    code = sector_scad(False, 12)
    if turn:
        code = code.replace('cloud(concat', 'rotate(a = angle, v = axis) cloud(concat')
    return Case(name, why, given,
                occt=lambda p: turned(half_cylinder(p), p.angle, p.axis) if turn else half_cylinder(p), scad=code,
                formula=lambda p: counted(half_formula(10, 12, p.r), 14), fn=fn)


# ---- a round bite out of a block ----

def bite_occt(p):
    body = cut(box((30, 20, 12), (-15, 0, 0)), cylinder(6, 20, (0, 20, -4)))
    return all_round(body, p.r)


def bite_formula(p):
    r = p.r
    area, arc, chord = segment(6 + r, r)
    x, y = 30 - 2 * r, 20 - 2 * r
    return counted(prism_formula(x * y - area, 2 * (x + y) - chord + arc, 12, r), 8 + 18 - 0 + 0)


# ---- a half round pocket in a plate, floor and upright edges ----

def pocket_occt(p):
    plate = box((40, 40, 15), (-20, -20, -10))
    body = cut(plate, extrude(half_disc(10), 8))
    chosen = edges(body, lambda x, y, z: x * x + y * y < 121 and z < 4)
    assert len(chosen) == 4, len(chosen)
    return fillet(body, p.r, chosen)


def pocket_formula(p):
    left = half_formula(10, 10, p.r)['volume'] / 2
    return {'volume': 40 * 40 * 15 - left, 'bodies': 1}


# ---- only the three edges of one corner of a half cylinder ----


def one_corner_occt(p):
    body = extrude(half_disc(10), 12)
    chosen = edges(body, lambda x, y, z: near(z, 12) or (near(x, 10) and near(y, 0) and near(z, 6)))
    assert len(chosen) == 3, len(chosen)
    return fillet(body, p.r, chosen)


# ---- a pin that stands in the inner corner of two walls and a floor ----

def pin_occt(p):
    body = join(box((30, 30, 5)), box((30, 4, 15)), box((4, 30, 15)), cylinder(3, 12, (6, 6, 0)))
    chosen = edges(body, lambda x, y, z: (near(z, 5) and 3.9 < x < 29.9 and 3.9 < y < 29.9)
                   or (5.1 < z < 12 and (near(x, 4) and 4 < y < 9 or near(y, 4) and 4 < x < 9)))
    assert len(chosen) == 6, len(chosen)        # OpenCascade has the pin's foot in two pieces
    return fillet(body, p.r, chosen)


# ---- what has to be refused ----

def refused_block(p):
    return all_round(box((20, 14, 6)), p.r)


def refused_half(p):
    if p.r <= 0:
        raise Refused('nothing settles the answer')
    return half_cylinder(p)


TETRA = [(10, 10, 10), (10, -10, -10), (-10, 10, -10), (-10, -10, 10)]
CROOKED = [(0, 0, 0), (22, 1, 0), (5, 17, 2), (9, 6, 15)]
SKEW = [[20, 0, 0], [-12, 14, 0], [-7, -4, 14]]
OBLIQUE = (50, [1, 2, 3])

CASES = [
    flats('ball_block', 'All edges of a block: eight corners of three right angles.', cuboid(BLOCK), 2),
    flats('ball_block_limit', 'A radius just below half the height: faces 0.02 wide are left.', cuboid([20, 14, 6]),
          2.99),
    flats('ball_block_turned', 'All edges of a block turned about an oblique axis.', cuboid(BLOCK), 2, OBLIQUE),
    flats('ball_thin', 'A prism over a triangle with a corner of 10 degrees.', sharp(10, 40, 9), 0.5),
    flats('ball_thin_limit', 'The same with a radius near the largest that fits between its walls.', sharp(10, 40, 9),
          3.19, fn=FINE),
    flats('ball_triangle', 'A prism over an equilateral triangle: angles of 60 degrees.', sharp(60, 20, 9), 2),
    flats('ball_tetrahedron', 'A regular tetrahedron: corners far out, ends of roundings slanted to the faces.',
          tetra(TETRA), 1.5),
    flats('ball_tetrahedron_crooked', 'A tetrahedron without symmetry.', tetra(CROOKED), 1),
    flats('ball_pyramid', 'A square pyramid: four faces meet at the tip.', pyramid_of(4, 10, 12), 1),
    flats('ball_pyramid_six', 'A pyramid with six sides: six faces in the tip.', pyramid_of(6, 10, 15), 1),
    flats('ball_skew', 'A crooked parallelepiped: corners wide and narrow at the same time.', cuboid(None, SKEW), 2),
    half('ball_half_small', 'All edges of half a cylinder: corners of three beside a round face.', 0.3),
    half('ball_half_middle', 'The same with a radius of 2.', 2),
    half('ball_half_large', 'The same with a radius just below a quarter of its diameter.', 4.9, fn=FINE),
    half('ball_half_turned', 'The same turned about an oblique axis.', 2, OBLIQUE, fn=FINE),
    Case('ball_quarter_cylinder', 'All edges of a quarter of a cylinder.', dict(r=1.5),
         occt=lambda p: all_round(extrude(quarter_disc(10), 12), p.r), scad=sector_scad(True, 12),
         formula=lambda p: counted(quarter_formula(10, 12, p.r), 5 + 9 + 6)),
    Case('ball_bite', 'A block with a round bite: the wall of the bite bends away from the ball.', dict(r=2),
         occt=bite_occt, scad=BITE, fn=(24, 48, 96), formula=lambda p: {k: v for k, v in bite_formula(p).items()
                                                       if k not in ('faces', 'edges')}),
    Case('ball_pocket', 'A half round pocket: its floor and upright edges, all inner.', dict(r=2), occt=pocket_occt,
         scad=POCKET, formula=pocket_formula),
    Case('ball_one_corner', 'Only the three edges of one corner of half a cylinder; they end elsewhere.', dict(r=2),
         occt=one_corner_occt, scad=ONE, fn=FINE),
    Case('ball_pin', 'A pin in the inner corner of two walls and a floor: two corners of three beside its wall.',
         dict(r=1.5), occt=pin_occt, no_scad='OpenSCAD has no way to roll a ball into the corners of an open body'),
    Case('ball_refused_room', 'A radius larger than half the height of a block.', dict(r=3.5), occt=refused_block,
         refused=True),
    Case('ball_refused_half', 'A radius that has no room in half a cylinder.', dict(r=6), occt=refused_half,
         refused=True),
    Case('ball_refused_zero', 'A radius of 0.', dict(r=0), occt=refused_half, refused=True),
]
