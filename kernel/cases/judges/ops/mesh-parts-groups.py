# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Groups: the faces of a part that pass into each other with less than an angle, found from one point."""
from math import acos, cos, degrees, pi, radians, sin

from judge import Case
from occt import Refused, box, compound, cone, cylinder, edges, extrude, faces, fillet, near, normal_at, polygon, spot

try:
    from OCP.BRep import BRep_Tool
    from OCP.BRepAdaptor import BRepAdaptor_Curve
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeVertex
    from OCP.BRepExtrema import BRepExtrema_DistShapeShape
    from OCP.GeomAPI import GeomAPI_ProjectPointOnSurf
except ImportError:
    pass                            # the judge says itself that OpenCascade is missing


EQUAL = 1e-7        # degrees: an angle this near to the limit is equal to it, whatever an arc cosine says


def solid(p):
    if p.kind == 'prism':
        n = int(p.n)
        ring = [(p.r * cos(2 * pi * i / n), p.r * sin(2 * pi * i / n)) for i in range(n)]
        return extrude(polygon(ring), p.h)
    if p.kind == 'rod':
        return cylinder(p.r, p.h)
    if p.kind == 'cone':
        return cone(p.r, p.r2, p.h)
    if p.kind == 'plate':           # its upright edges are round
        plate = box((p.a, p.b, p.h))
        upright = [e for e in edges(plate) if near(abs(direction(e)[2]), 1)]
        return fillet(plate, p.r, upright)
    if p.kind == 'pillow':          # the edges around its upper side are round
        plate = box((p.a, p.b, p.h))
        return fillet(plate, p.r, [e for e in edges(plate) if near(middle(e)[2], p.h)])
    raise ValueError(p.kind)


def direction(edge):
    curve = BRepAdaptor_Curve(edge)
    a, b = curve.Value(curve.FirstParameter()), curve.Value(curve.LastParameter())
    far = a.Distance(b)
    return [(b.X() - a.X()) / far, (b.Y() - a.Y()) / far, (b.Z() - a.Z()) / far]


def middle(edge):
    curve = BRepAdaptor_Curve(edge)
    p = curve.Value((curve.FirstParameter() + curve.LastParameter()) / 2)
    return [p.X(), p.Y(), p.Z()]


def normal(face, p):
    foot = GeomAPI_ProjectPointOnSurf(spot(p), BRep_Tool.Surface_s(face))
    return normal_at(face, foot.LowerDistanceParameters())[1]


def turn(face, other, edge):
    """The angle between two faces in the middle of their edge, in degrees."""
    a, b = normal(face, middle(edge)), normal(other, middle(edge))
    return degrees(acos(max(-1.0, min(1.0, sum(x * y for x, y in zip(a, b))))))


def group(p):
    if not 0 < p.angle <= 180:
        raise Refused('an angle between two faces lies between 0 and 180 degrees')
    all_ = faces(solid(p))
    seed = BRepBuilderAPI_MakeVertex(spot(p.seed)).Vertex()
    first = min(range(len(all_)), key=lambda i: BRepExtrema_DistShapeShape(all_[i], seed).Value())
    taken, left = {first}, [first]
    while left:
        i = left.pop()
        for edge in edges(all_[i]):
            for j, other in enumerate(all_):
                if j not in taken and any(edge.IsSame(e) for e in edges(other)) and turn(all_[i], other, edge) < p.angle - EQUAL:
                    taken.add(j)
                    left.append(j)
    return compound([all_[i] for i in sorted(taken)])


def prism(name, why, n, angle, seed, sides, **more):
    """OpenSCAD has the same corners, so its area without the two ends is that of the sides."""
    r, h = 20.0, 7.0
    around = seed[2] < h
    side = 2 * r * sin(pi / n) * h
    top = n * r * r * sin(2 * pi / n) / 2
    given = dict(kind='prism', n=n, r=r, h=h, angle=angle, seed=seed)
    scad = 'cylinder(r = r, h = h, $fn = n);'
    if around:
        means = lambda m: {'area': (m.area - 2 * m.volume / h) * sides / n}
        known = {'area': sides * side, 'faces': sides}
    else:
        means = lambda m: {'area': m.volume / h}
        known = {'area': top, 'faces': 1}
    return Case(name, why, given, occt=group, scad=scad, scad_is=means, formula=lambda p: known, **more)


def other(name, why, given, known, **more):
    return Case(name, why, given, occt=group, no_scad='a group of faces is no solid', formula=lambda p: known, **more)


side = lambda n: [20 * cos(pi / n), 20 * sin(pi / n), 3.0]
quarter = lambda r: pi / 2 * r
CASES = [
    prism('five_below', 'A prism with 5 sides, just below the 72 degrees between them: each side is a group.', 5, 71.9,
          side(5), 1),
    prism('five_above', 'Just above them: all sides together, without the ends.', 5, 72.1, side(5), 5),
    prism('twelve_below', 'Twelve sides, 30 degrees apart.', 12, 29.9, side(12), 1),
    prism('twelve_above', 'Twelve sides as one group.', 12, 30.1, side(12), 12),
    prism('many_below', 'A prism with 64 sides, which looks round, just below its angle.', 64, 360 / 64 - 0.01, side(64), 1),
    prism('many_above', 'The same just above it.', 64, 360 / 64 + 0.01, side(64), 64),
    prism('end', 'The upper end of a prism at a large angle that is still below 90 degrees.', 8, 89.9, [0, 0, 7.0], 1),
    prism('equal', 'An angle equal to the one between the sides divides: less than it hangs together.', 6, 60.0, side(6), 1),
    other('round_wall', 'The wall of a cylinder: many flat triangles that turn all the way round.',
          dict(kind='rod', r=8.0, h=30.0, angle=20.0, seed=[8, 0, 10]), {'area': 2 * pi * 8 * 30, 'faces': 1}),
    other('cone', 'A cone up to its rim, without the ends.',
          dict(kind='cone', r=10.0, r2=4.0, h=12.0, angle=20.0, seed=[7, 0, 6]),
          {'area': pi * 14 * (36 + 144) ** 0.5, 'faces': 1}),
    other('around_a_plate', 'Four flat sides with round corners between them are one group.',
          dict(kind='plate', a=40.0, b=30.0, h=6.0, r=5.0, angle=20.0, seed=[20, 0, 3]),
          {'area': (2 * 30 + 2 * 20 + 4 * quarter(5)) * 6, 'faces': 8}),
    other('pillow', 'The upper side goes over round edges down into all four sides, and only the bottom is left out.',
          dict(kind='pillow', a=40.0, b=30.0, h=12.0, r=4.0, angle=20.0, seed=[20, 15, 12]),
          {'area': 32 * 22 + 2 * 4 * (32 * pi / 2 + 8 + 22 * pi / 2 + 8) + 2 * (40 + 30) * 8, 'faces': 9}),
    Case('no_angle', 'An angle of 0 holds nothing together.',
         dict(kind='rod', r=8.0, h=30.0, angle=0.0, seed=[8, 0, 10]), occt=group, refused=True),
    Case('too_wide', 'There is no angle above 180 degrees between two faces.',
         dict(kind='rod', r=8.0, h=30.0, angle=200.0, seed=[8, 0, 10]), occt=group, refused=True),
]
