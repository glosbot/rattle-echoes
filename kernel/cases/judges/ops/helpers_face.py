# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Rules and sizes from a flat sketch to a face: a point or a line on it, a line parallel or square to it, a distance.

No judge has sketches, so OpenCascade builds the one true solution itself and measures it. Each sketch has a rule more,
which makes the answer unique: a point or the end of a line lies on a fixed line of the sketch, or a line begins at a
fixed place. OpenCascade crosses that line in space with the face, or with the surface at the wished distance beside it
(GeomAPI_IntCS; beside a round face a Geom_OffsetSurface), and measures the distance of the found point to the face with
BRepExtrema_DistShapeShape. Where the line crosses twice, the crossing nearest to the start counts. The formula repeats
it here by hand for planes, cylinders and balls, and says the distance that was wished.

The sketch lies on the plane `origin`, `normal`, `right`. Points and lines of the sketch are given in its coordinates:
`start` where a point begins, `rail` a fixed line as [x, y, dx, dy], `from` where a line begins. The face is `face` with
its own place, `radius` and `slope` (the half angle of a cone in degrees). `wish` is the distance from the face.
"""
from math import cos, radians, sin, sqrt, tan

import numpy as np

import occt
from judge import Case
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeVertex
from OCP.BRepExtrema import BRepExtrema_DistShapeShape
from OCP.Geom import (Geom_ConicalSurface, Geom_CylindricalSurface, Geom_Line, Geom_OffsetSurface, Geom_Plane,
                      Geom_SphericalSurface)
from OCP.GeomAPI import GeomAPI_ExtremaCurveCurve, GeomAPI_IntCS
from OCP.gp import gp_Ax3, gp_Dir, gp_Pnt

NO_SCAD = 'OpenSCAD has no sketches and measures no distance'


def v(p):
    return np.array(p, dtype=float)


def unit(a):
    return a / np.linalg.norm(a)


def axes(normal, right):
    z = unit(v(normal))
    x = unit(v(right) - z * np.dot(v(right), z))
    return x, np.cross(z, x), z


def world(p, at):
    """A point of the sketch in space."""
    x, y, _ = axes(p.normal, p.right)
    return v(p.origin) + x * at[0] + y * at[1]


def rail(p, row):
    """A fixed line of the sketch in space: its point and unit direction."""
    a, b = world(p, row[:2]), world(p, [row[0] + row[2], row[1] + row[3]])
    return a, unit(b - a)


# OpenCascade

def pnt(p):
    return gp_Pnt(*map(float, p))


def array(p):
    return v([p.X(), p.Y(), p.Z()])


def place(p):
    return gp_Ax3(pnt(p.at), gp_Dir(*map(float, unit(v(p.way)))), gp_Dir(*map(float, axes(p.way, p.side)[0])))


def surface(p):
    if p.face == 'plane':
        return Geom_Plane(place(p))
    if p.face == 'cylinder':
        return Geom_CylindricalSurface(place(p), p.radius)
    if p.face == 'sphere':
        return Geom_SphericalSurface(place(p), p.radius)
    return Geom_ConicalSurface(place(p), radians(p.slope), p.radius)


def patch(p):
    """A large part of the surface, to measure distances to."""
    s = surface(p)
    if p.face == 'plane':
        return BRepBuilderAPI_MakeFace(s, -1000, 1000, -1000, 1000, 1e-7).Face()
    if p.face == 'sphere':
        return BRepBuilderAPI_MakeFace(s, 1e-7).Face()
    if p.face == 'cylinder':
        return BRepBuilderAPI_MakeFace(s, 0, 2 * np.pi, -200, 200, 1e-7).Face()
    # From the tip of the cone on
    tip = -p.radius / sin(radians(p.slope))
    return BRepBuilderAPI_MakeFace(s, 0, 2 * np.pi, tip, 200, 1e-7).Face()


def distance(p, point):
    vertex = BRepBuilderAPI_MakeVertex(pnt(point)).Vertex()
    found = BRepExtrema_DistShapeShape(vertex, patch(p))
    if not found.IsDone():
        raise occt.Refused('OpenCascade measures no distance')
    return found.Value()


def crossings(line, s):
    point, way = line
    found = GeomAPI_IntCS(Geom_Line(pnt(point), gp_Dir(*map(float, way))), s)
    if not found.IsDone():
        raise occt.Refused('OpenCascade crosses nothing')
    return [array(found.Point(i)) for i in range(1, found.NbPoints() + 1)]


def nearest(found, start):
    if not found:
        raise occt.Refused('the line does not reach the face')
    return min(found, key=lambda q: np.linalg.norm(q - start))


def shifted_plane(p, by, through=None):
    """The plane of the face moved by `by` along its normal, or through a point."""
    normal = unit(v(p.way))
    origin = v(p.at) + normal * by if through is None else through
    return Geom_Plane(pnt(origin), gp_Dir(*map(float, normal)))


def side_of(p, point):
    return 1.0 if np.dot(point - v(p.at), unit(v(p.way))) > 0 else -1.0


def normal_in_sketch(p):
    _x, _y, z = axes(p.normal, p.right)
    return abs(np.dot(z, unit(v(p.way))))


def parallel_to_sketch(p):
    return p.face == 'plane' and abs(1 - normal_in_sketch(p)) < 1e-12


def solve_point(p):
    start = world(p, p.start)
    line = rail(p, p.rail)
    if p.face == 'plane':
        target = shifted_plane(p, side_of(p, start) * p.wish)
    elif p.wish:
        target = Geom_OffsetSurface(surface(p), p.wish)
    else:
        target = surface(p)
    return [nearest(crossings(line, target), start)]


def solve_line(p):
    if p.rule in ('on', 'distance'):
        starts = [world(p, p.start), world(p, p.start2)]
        by = side_of(p, (starts[0] + starts[1]) / 2) * p.wish
        return [nearest(crossings(rail(p, row), shifted_plane(p, by)), s) for row, s in zip((p.rail, p.rail2), starts)]
    begin, line = world(p, p.start), rail(p, p.rail)
    if p.rule == 'parallel':
        return [begin, nearest(crossings(line, shifted_plane(p, 0, begin)), world(p, p.start2))]
    if normal_in_sketch(p) > 1e-9:
        raise occt.Refused('the normal of the face leaves the plane of the sketch')
    way = Geom_Line(pnt(begin), gp_Dir(*map(float, unit(v(p.way)))))
    meet = GeomAPI_ExtremaCurveCurve(Geom_Line(pnt(line[0]), gp_Dir(*map(float, line[1]))), way)
    a, b = gp_Pnt(), gp_Pnt()
    meet.NearestPoints(a, b)
    if meet.LowerDistance() > 1e-9:
        raise occt.Refused('the normal misses the fixed line')
    return [begin, array(a)]


def numbers(p, points, distances):
    found = {}
    for i, (q, d) in enumerate(zip(points, distances), 1):
        found.update({'x%d' % i: q[0], 'y%d' % i: q[1], 'z%d' % i: q[2], 'd%d' % i: d})
    return found


def whole(p):
    """A face parallel to the sketch: every point of the sketch has one distance from it."""
    found = [distance(p, world(p, q)) for q in (p.start, [p.start[0] + 30, p.start[1] - 17])]
    if abs(found[0] - p.wish) > 1e-7:
        raise occt.Refused('the sketch is %g mm from the face everywhere' % found[0])
    return {'d1': found[0], 'd2': found[1]}


def solved(p):
    if parallel_to_sketch(p):
        return whole(p)
    points = solve_point(p) if p.what == 'point' else solve_line(p)
    return numbers(p, points, [distance(p, q) for q in points])


# The same by hand

def crossing_by_hand(p, line, start, by):
    point, way = line
    o = v(p.at)
    if p.face == 'plane':
        n = unit(v(p.way))
        return point + way * ((by - np.dot(point - o, n)) / np.dot(way, n))
    rel = point - o
    if p.face == 'cylinder':
        axis = unit(v(p.way))
        rel, way2 = rel - axis * np.dot(rel, axis), way - axis * np.dot(way, axis)
    else:
        way2 = way
    a, b, c = np.dot(way2, way2), 2 * np.dot(rel, way2), np.dot(rel, rel) - (p.radius + by) ** 2
    root = sqrt(b * b - 4 * a * c)
    return nearest([point + way * ((-b + sign * root) / (2 * a)) for sign in (-1, 1)], start)


def hand(p):
    if parallel_to_sketch(p):
        return {'d1': p.wish, 'd2': p.wish}
    if p.what == 'point':
        if p.face == 'cone':
            return {'d1': abs(p.wish)}
        start = world(p, p.start)
        by = side_of(p, start) * p.wish if p.face == 'plane' else p.wish
        return numbers(p, [crossing_by_hand(p, rail(p, p.rail), start, by)], [abs(p.wish)])
    if p.rule in ('on', 'distance'):
        starts = [world(p, p.start), world(p, p.start2)]
        by = side_of(p, (starts[0] + starts[1]) / 2) * p.wish
        points = [crossing_by_hand(p, rail(p, row), s, by) for row, s in zip((p.rail, p.rail2), starts)]
        return numbers(p, points, [abs(p.wish)] * 2)
    begin, (point, way), n = world(p, p.start), rail(p, p.rail), unit(v(p.way))
    if p.rule == 'parallel':
        end = point + way * (np.dot(begin - point, n) / np.dot(way, n))
    else:
        # begin + n * s = point + way * t
        s = np.linalg.lstsq(np.column_stack([n, -way]), point - begin, rcond=None)[0]
        end = begin + n * s[0]
    return {'x1': begin[0], 'y1': begin[1], 'z1': begin[2], 'x2': end[0], 'y2': end[1], 'z2': end[2]}


# The cases

FLAT = dict(origin=[0.0, 0.0, 0.0], normal=[0.0, 0.0, 1.0], right=[1.0, 0.0, 0.0])
ASKEW = dict(origin=[30.0, -20.0, 10.0], normal=[1.0, 2.0, 2.0], right=[2.0, 1.0, -2.0])


def in_space(sketch, at, direction=False):
    """Own coordinates of a sketch as a place or a direction in space."""
    x, y, z = axes(sketch['normal'], sketch['right'])
    found = x * at[0] + y * at[1] + z * at[2] + (0 if direction else v(sketch['origin']))
    return [float(c) for c in found]


def face_of(sketch, kind, at, way, radius=0.0, slope=0.0):
    """A face given in the coordinates of the sketch."""
    way = unit(v(way))
    side = [1.0, 0.0, 0.0] if abs(way[0]) < 0.9 else [0.0, 1.0, 0.0]
    side = unit(v(side) - way * np.dot(side, way))
    return dict(face=kind, at=in_space(sketch, at), way=in_space(sketch, way, True),
                side=in_space(sketch, side, True), radius=radius, slope=slope)


def leaning(sketch, degrees, x=15.0):
    """A plane at this angle to the sketch; its trace runs askew to both axes."""
    a = radians(degrees)
    return face_of(sketch, 'plane', [x, 0.0, 0.0], [sin(a) * 0.8, sin(a) * 0.6, cos(a)])


RAIL = [3.0, 4.0, 1.0, 0.25]
RAIL2 = [-2.0, 12.0, 1.0, -0.2]


def case(name, why, what, rule, sketch, face, wish=0.0, **more):
    given = dict(what=what, rule=rule, wish=wish, **sketch, **face)
    given.update(more)
    return Case(name, why, given, occt=solved, no_scad=NO_SCAD, formula=hand)


def refusal(name, why, what, rule, sketch, face, wish=0.0, **more):
    given = dict(what=what, rule=rule, wish=wish, **sketch, **face)
    given.update(more)
    return Case(name, why, given, occt=solved, refused=True)


def point(name, why, sketch, face, wish=0.0, start=(3.0, 4.0), rail_=RAIL):
    rule = 'distance' if wish and face['face'] == 'plane' else 'beside' if wish else 'on'
    return case(name, why, 'point', rule, sketch, face, wish, start=list(start), rail=rail_)


def two_ends(name, why, rule, sketch, face, wish=0.0, start=(-2.0, 1.0), start2=(5.0, 9.0)):
    return case(name, why, 'line', rule, sketch, face, wish, start=list(start), start2=list(start2),
                rail=[-2.0, 1.0, 1.0, 0.1], rail2=RAIL2)


def from_place(name, why, rule, sketch, face):
    return case(name, why, 'line', rule, sketch, face, start=[-2.0, 1.0], start2=[5.0, 2.5], rail=[5.0, 2.5, 0.3, 1.0])


UPRIGHT = face_of(ASKEW, 'cylinder', [5.0, 5.0, 0.0], [0.0, 0.0, 1.0], 6.0)
SLANTED = face_of(ASKEW, 'cylinder', [5.0, 5.0, 3.0], [1.0, 0.0, 2.0], 6.0)
CONE = face_of(ASKEW, 'cone', [5.0, 5.0, 0.0], [0.0, 0.0, 1.0], 6.0, 17.0)
BALL = face_of(ASKEW, 'sphere', [1.0, 2.0, 4.0], [1.0, 0.0, 2.0], 7.0)

CASES = [
    point('point_on_upright', 'A point on a plane that stands upright on the sketch.', FLAT, leaning(FLAT, 90.0)),
    point('point_on_60', 'A point on a plane at 60 degrees, on a sketch aslant.', ASKEW, leaning(ASKEW, 60.0)),
    point('point_on_30', 'A point on a plane at 30 degrees.', ASKEW, leaning(ASKEW, 30.0)),
    point('point_on_5', 'A point on a plane at only 5 degrees to the sketch.', ASKEW, leaning(ASKEW, 5.0)),
    two_ends('line_on_60', 'A line on a plane at 60 degrees.', 'on', FLAT, leaning(FLAT, 60.0)),
    two_ends('line_on_askew', 'A line on a plane at 120 degrees, on a sketch aslant.', 'on', ASKEW,
             leaning(ASKEW, 120.0)),
    from_place('line_parallel_40', 'A line parallel to a plane at 40 degrees runs along its trace.', 'parallel',
               FLAT, leaning(FLAT, 40.0)),
    from_place('line_parallel_askew', 'The same on a sketch aslant, to a plane at 75 degrees.', 'parallel', ASKEW,
               leaning(ASKEW, 75.0)),
    from_place('line_square_upright', 'A line square to a plane that stands upright.', 'square', FLAT,
               leaning(FLAT, 90.0)),
    from_place('line_square_askew', 'The same on a sketch aslant.', 'square', ASKEW, leaning(ASKEW, 90.0)),
    point('distance_upright', 'A point 7 mm from an upright plane.', FLAT, leaning(FLAT, 90.0), 7.0),
    point('distance_60', 'A point 7 mm from a plane at 60 degrees: in the sketch it is farther.', ASKEW,
          leaning(ASKEW, 60.0), 7.0),
    point('distance_30', 'The same at 30 degrees: in the sketch twice as far.', ASKEW, leaning(ASKEW, 30.0), 7.0),
    point('distance_5', 'At 5 degrees, 1 mm from the face is 11.5 mm in the sketch.', ASKEW, leaning(ASKEW, 5.0), 1.0),
    two_ends('line_distance_60', 'A line 2 mm from a plane at 60 degrees.', 'distance', ASKEW, leaning(ASKEW, 60.0),
             2.0),
    two_ends('line_distance_30', 'A line 4.5 mm from a plane at 30 degrees, on the other side.', 'distance', FLAT,
             leaning(FLAT, 30.0), 4.5, start=(30.0, 1.0), start2=(30.0, 9.0)),
    point('on_cylinder_upright', 'A point on a cylinder whose axis stands upright: a circle.', ASKEW, UPRIGHT),
    point('on_cylinder_slanted', 'A point on a slanted cylinder: an ellipse.', ASKEW, SLANTED),
    point('on_cone', 'A point on a cone: a circle.', ASKEW, CONE),
    point('on_ball', 'A point on a ball.', ASKEW, BALL),
    point('beside_cylinder', 'A point 1.5 mm outside a slanted cylinder.', ASKEW, SLANTED, 1.5),
    point('inside_cylinder', 'A point 2 mm inside an upright cylinder.', ASKEW, UPRIGHT, -2.0),
    point('beside_cone', 'A point 1.5 mm outside a cone.', ASKEW, CONE, 1.5),
    point('beside_ball', 'A point 3 mm outside a ball.', ASKEW, BALL, 3.0),
    case('parallel_holds', 'A plane parallel to the sketch: the wished distance is the one that it has.', 'point',
         'distance', ASKEW, face_of(ASKEW, 'plane', [1.0, 2.0, 6.0], [0.0, 0.0, 1.0]), 6.0, start=[3.0, 4.0],
         rail=RAIL),
    refusal('parallel_other', 'A plane parallel to the sketch has one distance: another one is refused.', 'point',
            'distance', ASKEW, face_of(ASKEW, 'plane', [1.0, 2.0, 6.0], [0.0, 0.0, 1.0]), 5.0, start=[3.0, 4.0],
            rail=RAIL),
    refusal('square_to_slanted', 'No line of the sketch is square to a plane that leans.', 'line', 'square', FLAT,
            leaning(FLAT, 40.0), start=[-2.0, 1.0], start2=[5.0, 2.5], rail=[5.0, 2.5, 0.3, 1.0]),
]
