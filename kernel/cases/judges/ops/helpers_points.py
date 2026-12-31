# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Helping points: where edges, planes, or an edge and a plane meet; centres, tips and corners."""
import math

import numpy as np

import occt
from judge import Case

from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve, BRepAdaptor_Surface
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
from OCP.BRepPrimAPI import (BRepPrimAPI_MakeBox, BRepPrimAPI_MakeCone, BRepPrimAPI_MakeCylinder,
                             BRepPrimAPI_MakeSphere, BRepPrimAPI_MakeTorus)
from OCP.Geom import Geom_BezierCurve, Geom_Circle, Geom_Ellipse, Geom_Line, Geom_Plane, Geom_TrimmedCurve
from OCP.GeomAPI import GeomAPI_ExtremaCurveCurve, GeomAPI_IntCS, GeomAPI_IntSS
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Elips, gp_Pln, gp_Pnt
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_VERTEX
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS

NO_SCAD = 'OpenSCAD has no helping points'
MEETS = 1e-5            # edges this far apart meet: our rule, in millimetres


def v(p):
    return np.array(p, dtype=float)


def unit(a):
    return a / np.linalg.norm(a)


def pnt(p):
    return gp_Pnt(*map(float, p))


def dirn(p):
    return gp_Dir(*map(float, p))


def xyz(a):
    return v([a.Coord(i) for i in (1, 2, 3)])


def point(p):
    return {'x': float(p[0]), 'y': float(p[1]), 'z': float(p[2])}


def several(points):
    found = {'count': float(len(points))}
    for number, p in enumerate(points, 1):
        found.update({'x%d' % number: float(p[0]), 'y%d' % number: float(p[1]), 'z%d' % number: float(p[2])})
    return found


# Edges as rows of numbers: 0 a line from two points; 1 an arc (centre, z, x, radius, from, to in degrees); 2 an arc of
# an ellipse (centre, z, x, major, minor, from, to); 3 a cubic Bezier curve from four points

def line(a, b):
    return [0, *a, *b]


def arc(centre, z, x, radius, low=0, high=360):
    return [1, *centre, *z, *x, radius, low, high]


def oval(centre, z, x, major, minor, low=0, high=360):
    return [2, *centre, *z, *x, major, minor, low, high]


def bezier(*points):
    return [3, *[c for p in points for c in p]]


def parts(e):
    """The frame and radii of a round edge."""
    centre, z, x = v(e[1:4]), unit(v(e[4:7])), v(e[7:10])
    x = unit(x - z * (x @ z))
    radii = (e[10], e[10]) if e[0] == 1 else (e[10], e[11])
    span = e[11:13] if e[0] == 1 else e[12:14]
    return centre, x, np.cross(z, x), z, radii, [math.radians(a) for a in span]


def curve(e, endless=False):
    if e[0] == 0:
        a, b = v(e[1:4]), v(e[4:7])
        whole = Geom_Line(pnt(a), dirn(b - a))
        return whole if endless else Geom_TrimmedCurve(whole, 0.0, float(np.linalg.norm(b - a)))
    if e[0] == 3:
        points = TColgp_Array1OfPnt(1, 4)
        for i in range(4):
            points.SetValue(i + 1, pnt(e[1 + 3 * i:4 + 3 * i]))
        return Geom_BezierCurve(points)
    centre, x, _y, z, radii, (low, high) = parts(e)
    frame = gp_Ax2(pnt(centre), dirn(z), dirn(x))
    whole = Geom_Circle(frame, float(radii[0])) if e[0] == 1 else Geom_Ellipse(frame, float(radii[0]), float(radii[1]))
    if abs(high - low) >= 2 * math.pi - 1e-9:
        return whole
    return Geom_TrimmedCurve(whole, min(low, high), max(low, high))


def lies_on(e, p):
    if e[0] == 0:
        a, b = v(e[1:4]), v(e[4:7])
        t = (p - a) @ (b - a) / ((b - a) @ (b - a))
        return -1e-9 <= t <= 1 + 1e-9 and np.linalg.norm(a + (b - a) * t - p) <= MEETS
    centre, x, y, z, radii, (low, high) = parts(e)
    d = p - centre
    t = math.atan2(d @ y / radii[1], d @ x / radii[0])
    return (t - min(low, high)) % (2 * math.pi) <= abs(high - low) + 1e-9


def one_of(places, one, other):
    """Of several places only the one that lies on both pieces themselves."""
    kept = []
    for p in places:
        if all(np.linalg.norm(p - q) > MEETS for q in kept):
            kept.append(p)
    if len(kept) > 1:
        kept = [p for p in kept if lies_on(one, p) and lies_on(other, p)]
    if len(kept) != 1:
        raise occt.Refused('the edges meet in no single place')
    return point(kept[0])


def edges_occt(p):
    one, other = [curve(e, endless=e[0] == 0) for e in (p.one, p.other)]
    found = GeomAPI_ExtremaCurveCurve(one, other)
    if p.one[0] == 0 and p.other[0] == 0 and one.Lin().Direction().IsParallel(other.Lin().Direction(), 1e-9):
        raise occt.Refused('the edges are parallel')
    if found.NbExtrema() == 0 or found.LowerDistance() > MEETS:
        raise occt.Refused('the edges miss each other')
    places = []
    for i in range(1, found.NbExtrema() + 1):
        if found.Distance(i) <= MEETS:
            a, b = gp_Pnt(), gp_Pnt()
            found.Points(i, a, b)
            places.append((xyz(a) + xyz(b)) / 2)
    return one_of(places, p.one, p.other)


def edges_formula(p):
    """Two lines: the nearest places. A line in the plane of an arc: the quadratic equation."""
    lines = [e for e in (p.one, p.other) if e[0] == 0]
    if len(lines) == 2:
        (a, b), (c, d) = [(v(e[1:4]), unit(v(e[4:7]) - v(e[1:4]))) for e in lines]
        s, t = np.linalg.lstsq(np.column_stack([b, -d]), c - a, rcond=None)[0]
        return point((a + b * s + c + d * t) / 2)
    straight, round_ = lines[0], p.other if p.one[0] == 0 else p.one
    a, d = v(straight[1:4]), unit(v(straight[4:7]) - v(straight[1:4]))
    centre, x, y, _z, radii, _span = parts(round_)
    flat = lambda w: v([w @ x / radii[0], w @ y / radii[1]])
    s, w = flat(a - centre), flat(d)
    roots = np.roots([w @ w, 2 * s @ w, s @ s - 1])
    # The line goes on beyond its ends, the arc does not
    places = [q for q in (a + d * float(t.real) for t in roots if abs(t.imag) < 1e-6) if lies_on(round_, q)]
    return one_of(places, p.one, p.other)


def planes_occt(p):
    planes = [Geom_Plane(gp_Pln(pnt(x[:3]), dirn(x[3:]))) for x in (p.one, p.two, p.three)]
    for i, j in ((0, 1), (0, 2), (1, 2)):
        cut = GeomAPI_IntSS(planes[i], planes[j], 1e-7)
        if not cut.IsDone() or cut.NbLines() != 1:
            raise occt.Refused('two of the planes share no single line')
    meet = GeomAPI_IntCS(GeomAPI_IntSS(planes[0], planes[1], 1e-7).Line(1), planes[2])
    if not meet.IsDone() or meet.NbPoints() != 1 or meet.NbSegments() > 0:
        raise occt.Refused('the line of two planes does not cross the third')
    return point(xyz(meet.Point(1)))


def planes_formula(p):
    planes = [(v(x[:3]), unit(v(x[3:]))) for x in (p.one, p.two, p.three)]
    return point(np.linalg.solve(np.array([n for _o, n in planes]), np.array([n @ o for o, n in planes])))


def edge_plane_occt(p):
    plane = Geom_Plane(gp_Pln(pnt(p.plane[:3]), dirn(p.plane[3:])))
    e = p.edge
    meet = GeomAPI_IntCS(curve(e, endless=e[0] == 0), plane)
    if not meet.IsDone() or meet.NbSegments() > 0 or meet.NbPoints() == 0:
        raise occt.Refused('the edge meets the plane in no single place')
    found = []
    for i in range(1, meet.NbPoints() + 1):
        _u, _w, t = meet.Parameters(i)
        found.append((t, xyz(meet.Point(i))))
    backwards = e[0] in (1, 2) and parts(e)[5][1] < parts(e)[5][0]
    found.sort(key=lambda f: -f[0] if backwards else f[0])
    return several([q for _t, q in found])


def edge_plane_formula(p):
    o, n = v(p.plane[:3]), unit(v(p.plane[3:]))
    e = p.edge
    if e[0] == 0:
        a, d = v(e[1:4]), v(e[4:7]) - v(e[1:4])
        return several([a + d * (((o - a) @ n) / (d @ n))])
    if e[0] == 3:
        net = v(e[1:]).reshape(4, 3)
        h = [(q - o) @ n for q in net]
        cubic = [-h[0] + 3 * h[1] - 3 * h[2] + h[3], 3 * h[0] - 6 * h[1] + 3 * h[2], -3 * h[0] + 3 * h[1], h[0]]
        places = []
        for t in sorted(t.real for t in np.roots(cubic) if abs(t.imag) < 1e-9 and -1e-9 <= t.real <= 1 + 1e-9):
            s = 1 - t
            places.append(np.array([s**3, 3 * s * s * t, 3 * s * t * t, t**3]) @ net)
        return several(places)
    centre, x, y, _z, (major, minor), (low, high) = parts(e)
    a, b, c = major * (x @ n), minor * (y @ n), (centre - o) @ n
    middle, half = math.atan2(b, a), math.acos(-c / math.hypot(a, b))
    found = []
    for t in (middle - half, middle + half):
        step = (t - min(low, high)) % (2 * math.pi)
        if step <= abs(high - low) + 1e-9:
            walked = -step if high < low else step
            found.append((walked, centre + x * major * math.cos(t) + y * minor * math.sin(t)))
    return several([q for _t, q in sorted(found, key=lambda f: f[0])])


AT = dict(origin=[5.0, -3.0, 2.0], z=[1.0, 2.0, 2.0], x=[2.0, -2.0, 1.0])


def frame_of(p):
    return gp_Ax2(pnt(p.origin), dirn(p.z), dirn(p.x))


def first(shape, kind):
    explorer = TopExp_Explorer(shape, kind)
    found = []
    while explorer.More():
        found.append(explorer.Current())
        explorer.Next()
    return found


def round_face(shape):
    for face in first(shape, TopAbs_FACE):
        face = TopoDS.Face_s(face)
        if BRep_Tool.Surface_s(face).DynamicType().Name() != 'Geom_Plane':
            return face
    raise occt.Refused('no round face')


def centre_occt(p):
    if p.of == 'ball':
        shape = BRepPrimAPI_MakeSphere(frame_of(p), p.radius).Shape()
    elif p.of == 'ring':
        shape = BRepPrimAPI_MakeTorus(frame_of(p), p.major, p.minor).Shape()
    elif p.of == 'cylinder':
        shape = BRepPrimAPI_MakeCylinder(frame_of(p), p.radius, 20.0).Shape()
    elif p.of == 'circle':
        edge = BRepBuilderAPI_MakeEdge(gp_Circ(frame_of(p), p.radius), *map(math.radians, p.span)).Edge()
        return point(xyz(BRepAdaptor_Curve(edge).Circle().Location()))
    else:
        edge = BRepBuilderAPI_MakeEdge(gp_Elips(frame_of(p), p.radius, p.minor), *map(math.radians, p.span)).Edge()
        return point(xyz(BRepAdaptor_Curve(edge).Ellipse().Location()))
    adaptor = BRepAdaptor_Surface(round_face(shape))
    try:
        found = (adaptor.Sphere() if p.of != 'ring' else adaptor.Torus()).Location()
    except Exception as error:      # a face without a centre
        raise occt.Refused('%s: no centre' % type(error).__name__) from None
    return point(xyz(found))


def tip_occt(p):
    far = p.radius + 20.0 * math.tan(math.radians(p.half))
    shape = (BRepPrimAPI_MakeCone(frame_of(p), p.radius, far, 20.0) if p.half else
             BRepPrimAPI_MakeCylinder(frame_of(p), p.radius, 20.0)).Shape()
    try:
        apex = BRepAdaptor_Surface(round_face(shape)).Cone().Apex()
    except Exception as error:
        raise occt.Refused('%s: no tip' % type(error).__name__) from None
    return point(xyz(apex))


def tip_formula(p):
    return point(v(p.origin) - unit(v(p.z)) * (p.radius / math.tan(math.radians(p.half))))


def axes(p):
    z = unit(v(p.z))
    x = unit(v(p.x) - z * (v(p.x) @ z))
    return v(p.origin), x, np.cross(z, x), z


def corners(p):
    o, x, y, z = axes(p)
    half = v(p.size) / 2
    return [o + x * half[0] * i + y * half[1] * j + z * half[2] * k for i in (-1, 1) for j in (-1, 1)
            for k in (-1, 1)]


def corner_occt(p):
    low = corners(p)[0]
    shape = BRepPrimAPI_MakeBox(gp_Ax2(pnt(low), dirn(p.z), dirn(p.x)), *map(float, p.size)).Shape()
    spots = [xyz(BRep_Tool.Pnt_s(TopoDS.Vertex_s(s))) for s in first(shape, TopAbs_VERTEX)]
    return point(min(spots, key=lambda q: np.linalg.norm(q - v(p.near))))


def corner_formula(p):
    return point(min(corners(p), key=lambda q: np.linalg.norm(q - v(p.near))))


def numbers(x):
    return [float(a) for a in x]


def two_edges(name, why, one, other, refused=False):
    given = dict(what='edges', one=numbers(one), other=numbers(other))
    if refused:
        return Case(name, why, given, occt=edges_occt, refused=True)
    return Case(name, why, given, occt=edges_occt, no_scad=NO_SCAD, formula=edges_formula)


def three_planes(name, why, one, two, three, refused=False):
    given = dict(what='planes', one=numbers(one), two=numbers(two), three=numbers(three))
    if refused:
        return Case(name, why, given, occt=planes_occt, refused=True)
    return Case(name, why, given, occt=planes_occt, no_scad=NO_SCAD, formula=planes_formula)


def edge_plane(name, why, edge, plane, refused=False):
    given = dict(what='edge_plane', edge=numbers(edge), plane=numbers(plane))
    if refused:
        return Case(name, why, given, occt=edge_plane_occt, refused=True)
    return Case(name, why, given, occt=edge_plane_occt, no_scad=NO_SCAD, formula=edge_plane_formula)


def centre(name, why, of, frame=AT, span=(0.0, 360.0), refused=False, **size):
    given = dict(what='centre', of=of, span=numbers(span), **frame, **size)
    if refused:
        return Case(name, why, given, occt=centre_occt, refused=True)
    return Case(name, why, given, occt=centre_occt, no_scad=NO_SCAD, formula=lambda p: point(p.origin))


def tip(name, why, radius, half, refused=False):
    given = dict(what='tip', radius=float(radius), half=float(half), **AT)
    if refused:
        return Case(name, why, given, occt=tip_occt, refused=True)
    return Case(name, why, given, occt=tip_occt, no_scad=NO_SCAD, formula=tip_formula)


def corner(name, why, near, size=(10.0, 6.0, 4.0), frame=AT):
    given = dict(what='corner', size=numbers(size), near=numbers(near), **frame)
    return Case(name, why, given, occt=corner_occt, no_scad=NO_SCAD, formula=corner_formula)


Z, X = [0, 0, 1], [1, 0, 0]
FAR = [5000, -5000, 5000]
CASES = [
    two_edges('edges_cross', 'Two edges that cross.', line([1, 1, 5], [4, 5, 5]), line([4, 1, 5], [1, 5, 5])),
    two_edges('edges_cross_aslant', 'Edges that cross aslant in space.', line([1, 2, 3], [7, 5, 9]),
              line([4, 0.5, 8], [4, 6.5, 4])),
    two_edges('edges_beyond_ends', 'Edges that would meet beyond their ends.', line([0, 0, 1], [2, 1, 1]),
              line([20, 0, 1], [20, 3, 1])),
    two_edges('edges_corner', 'Two edges that end in one corner.', line([0, 0, 0], [7, 1, 2]),
              line([7, 1, 2], [3, 9, -4])),
    two_edges('edges_far_5m', 'Edges that cross 5 m away.', line([5000, -5000, 5000], [5006, -4996, 5002]),
              line([5003, -5000, 5000], [5003, -4996, 5002])),
    two_edges('edges_narrow', 'Edges at 1 degree.', line([0, 0, 0], [100, 0, 0]), line([0, -1, 0], [100, 0.75, 0])),
    two_edges('line_circle_one', 'A line and a short arc: of the two places only one lies on the arc.',
              line([-10, 3, 0], [10, 3, 0]), arc([0, 0, 0], Z, X, 5, 0, 90)),
    two_edges('line_circle_tangent', 'A line that goes on smoothly from the end of an arc.', line([5, -8, 0], [5, 0, 0]),
              arc([0, 0, 0], Z, X, 5, 0, 90)),
    two_edges('line_beyond_circle', 'A short line that would reach the arc beyond its end.', line([-10, 3, 0], [-8, 3, 0]),
              arc([0, 0, 0], Z, X, 5, 100, 200)),
    two_edges('edges_miss_tiny', 'Edges that miss each other by 0.0001 mm, ten times our limit.',
              line([0, 0, 0], [10, 0, 0]), line([5, -5, 0.0001], [5, 5, 0.0001]), refused=True),
    two_edges('edges_miss_1', 'Edges that miss each other by 1 mm.', line([0, 0, 0], [10, 0, 0]),
              line([5, -5, 1], [5, 5, 1]), refused=True),
    two_edges('edges_parallel', 'Parallel edges.', line([0, 0, 0], [10, 0, 0]), line([0, 3, 0], [10, 3, 0]),
              refused=True),
    two_edges('line_circle_two', 'A line through an arc twice: neither place is the answer.',
              line([-10, 3, 0], [10, 3, 0]), arc([0, 0, 0], Z, X, 5, 0, 180), refused=True),
    two_edges('line_misses_arc', 'A line that crosses the circle only where the arc is not.', line([-10, 3, 0], [10, 3, 0]),
              arc([0, 0, 0], Z, X, 5, 190, 350), refused=True),
    three_planes('three_planes_square', 'Three square planes.', [1, 0, 0, 1, 0, 0], [0, 2, 0, 0, 1, 0],
                 [0, 0, 3, 0, 0, 1]),
    three_planes('three_planes_aslant', 'Three planes aslant.', [1, 2, 3, 1, 2, 2], [7, -1, 4, 2, -1, 3],
                 [0, 4, -2, -1, 3, 1]),
    three_planes('three_planes_far', 'Three planes that meet 5 m away.', [5000, 0, 0, 1, 1, 0],
                 [0, 5000, 0, 0, 1, 1], [0, 0, 5000, 1, 0, 1]),
    three_planes('three_planes_line', 'Three planes that share a line have no point of their own.',
                 [0, 0, 0, 1, 0, 0], [0, 0, 0, 0, 1, 0], [0, 0, 0, 1, 1, 0], refused=True),
    three_planes('three_planes_parallel', 'Two of the planes are parallel.', [0, 0, 0, 1, 0, 0],
                 [4, 0, 0, 1, 0, 0], [0, 0, 0, 0, 1, 0], refused=True),
    edge_plane('line_plane', 'A straight edge through a plane.', line([0, 0, 0], [4, 5, 9]), [0, 0, 3, 1, 1, 4]),
    edge_plane('line_plane_beyond', 'A straight edge that goes through the plane only beyond its end.',
               line([0, 0, 0], [1, 1, 1]), [0, 0, 50, 0, 0, 1]),
    edge_plane('circle_two', 'A circle through a plane has two places.', arc([1, 2, 3], [1, 2, 2], X, 6),
               [1, 2, 4, 1, -1, 1]),
    edge_plane('arc_one', 'An arc that reaches only one of them.', arc([0, 0, 0], Z, X, 5, 0, 120), [1, 0, 0, 1, 0, 0]),
    edge_plane('arc_backwards', 'An arc walked backwards gives its places in walking order.',
               arc([0, 0, 0], Z, X, 5, 300, 20), [0, 2, 0, 0, 1, 0]),
    edge_plane('ellipse_two', 'An ellipse through a plane aslant.', oval([1, 2, 3], [1, 2, 2], [2, -2, 1], 8, 3),
               [2, 2, 3, 1, 0.3, -0.2]),
    edge_plane('spline_three', 'A free curve that goes through the plane three times.',
               bezier([0, -3, 0], [3, 9, 1], [6, -9, 2], [9, 3, 0]), [0, 0, 0, 0, 1, 0]),
    edge_plane('line_parallel', 'A straight edge beside the plane.', line([0, 0, 1], [5, 0, 1]), [0, 0, 0, 0, 0, 1],
               refused=True),
    edge_plane('line_in_plane', 'A straight edge in the plane meets it everywhere.', line([0, 0, 0], [5, 0, 0]),
               [0, 0, 0, 0, 0, 1], refused=True),
    edge_plane('circle_short', 'A circle that does not reach the plane.', arc([0, 0, 0], Z, X, 5),
               [9, 0, 0, 1, 0, 0], refused=True),
    centre('centre_ball', 'The centre of a ball.', 'ball', radius=9.0),
    centre('centre_ring', 'The centre of a ring lies where nothing of it is.', 'ring', major=20.0, minor=6.0),
    centre('centre_circle', 'The centre of a full circle.', 'circle', radius=6.0),
    centre('centre_arc', 'The centre of a short arc lies far from the arc.', 'circle', span=(20, 35), radius=60.0),
    centre('centre_ellipse_arc', 'The centre of a piece of an ellipse.', 'ellipse', span=(30, 100), radius=8.0,
           minor=3.0),
    centre('centre_cylinder', 'A cylinder has an axis and no centre.', 'cylinder', refused=True, radius=4.0),
    tip('tip_widening', 'The tip of a widening cone lies behind its start.', 8, 17),
    tip('tip_narrowing', 'The tip of a narrowing cone lies ahead, beyond the face.', 8, -10),
    tip('tip_cylinder', 'A cylinder has no tip.', 8, 0, refused=True),
    corner('corner_near_point', 'The corner of a tilted block nearest to a point.', [20, 0, 9]),
    corner('corner_inside', 'The point inside the block, near another corner.', [3.0, -4.5, 0.5]),
]
