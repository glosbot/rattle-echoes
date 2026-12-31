# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Planes that lie best between points, and the plane in which edges lie."""
import math

import numpy as np

import occt
from judge import Case

from OCP.BRep import BRep_Builder
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
from OCP.BRepLib import BRepLib_FindSurface
from OCP.Geom import Geom_BezierCurve, Geom_Plane
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Elips, gp_Pnt
from OCP.GProp import GProp_PEquation
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.TopoDS import TopoDS_Compound

NO_SCAD = 'OpenSCAD has no helping planes'


def v(p):
    return np.array(p, dtype=float)


def unit(a):
    return a / np.linalg.norm(a)


def pnt(p):
    return gp_Pnt(*map(float, p))


def dirn(p):
    return gp_Dir(*map(float, p))


def signed(n, d):
    """The normal and the distance from the origin, with the first number that is not 0 positive."""
    n, d = v(n), float(d)
    for x in (*n, d):
        if abs(x) > 1e-9:
            if x < 0:
                n, d = -n, -d
            break
    return {'nx': float(n[0]), 'ny': float(n[1]), 'nz': float(n[2]), 'd': d}


def of_pln(pln):
    o, z = pln.Location(), pln.Axis().Direction()
    n = v([z.X(), z.Y(), z.Z()])
    return signed(n, n @ v([o.X(), o.Y(), o.Z()]))


def equation(points, tol):
    array = TColgp_Array1OfPnt(1, len(points))
    for number, p in enumerate(points, 1):
        array.SetValue(number, pnt(p))
    return GProp_PEquation(array, tol)


def points_occt(p):
    if len(p.points) < 3:
        raise occt.Refused('fewer than three points settle no plane')
    found = equation(p.points, p.tol)
    if not found.IsPlanar():
        raise occt.Refused('the points settle no plane: %s' % ('a line' if found.IsLinear() else
                                                              'a point' if found.IsPoint() else 'space'))
    pln = found.Plane()
    return dict(of_pln(pln), far=max(pln.Distance(pnt(q)) for q in p.points))


def fitted(points):
    """The best plane by the singular values of the points about their middle."""
    points = v(points)
    middle = points.mean(axis=0)
    n = np.linalg.svd(points - middle)[2][2]
    return n, n @ middle


def points_formula(p):
    n, d = fitted(p.points)
    return dict(signed(n, d), far=float(max(abs(v(q) @ n - d) for q in p.points)))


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
    centre, z, x = v(e[1:4]), unit(v(e[4:7])), v(e[7:10])
    x = unit(x - z * (x @ z))
    radii = (e[10], e[10]) if e[0] == 1 else (e[10], e[11])
    span = e[11:13] if e[0] == 1 else e[12:14]
    return centre, x, np.cross(z, x), z, radii, [math.radians(a) for a in span]


def edge(e):
    if e[0] == 0:
        return BRepBuilderAPI_MakeEdge(pnt(e[1:4]), pnt(e[4:7])).Edge()
    if e[0] == 3:
        points = TColgp_Array1OfPnt(1, 4)
        for i in range(4):
            points.SetValue(i + 1, pnt(e[1 + 3 * i:4 + 3 * i]))
        return BRepBuilderAPI_MakeEdge(Geom_BezierCurve(points)).Edge()
    centre, x, _y, z, radii, (low, high) = parts(e)
    frame = gp_Ax2(pnt(centre), dirn(z), dirn(x))
    made = gp_Circ(frame, float(radii[0])) if e[0] == 1 else gp_Elips(frame, float(radii[0]), float(radii[1]))
    return BRepBuilderAPI_MakeEdge(made, low, high).Edge()


def samples(e):
    """Points along an edge, its ends among them."""
    steps = np.linspace(0, 1, 33)
    if e[0] == 0:
        a, b = v(e[1:4]), v(e[4:7])
        return [a + (b - a) * t for t in steps]
    if e[0] == 3:
        net = v(e[1:]).reshape(4, 3)
        return [np.array([(1 - t)**3, 3 * (1 - t)**2 * t, 3 * (1 - t) * t * t, t**3]) @ net for t in steps]
    centre, x, y, _z, (major, minor), (low, high) = parts(e)
    return [centre + x * major * math.cos(t) + y * minor * math.sin(t) for t in low + (high - low) * steps]


def edges_occt(p):
    spots = [q for e in p.edges for q in samples(e)]
    # On one line the finder of surfaces takes any of the planes through it
    if equation(spots, 1e-5).IsLinear():
        raise occt.Refused('the edges lie on one line')
    whole, builder = TopoDS_Compound(), BRep_Builder()
    builder.MakeCompound(whole)
    for e in p.edges:
        builder.Add(whole, edge(e))
    found = BRepLib_FindSurface(whole, p.limit, True)
    if not found.Found():
        raise occt.Refused('no plane holds the edges')
    surface = found.Surface()
    if surface.DynamicType().Name() != 'Geom_Plane':
        raise occt.Refused('the surface that was found is no plane')
    return of_pln(Geom_Plane.DownCast_s(surface).Pln() if hasattr(Geom_Plane, 'DownCast_s') else surface.Pln())


def edges_formula(p):
    return signed(*fitted([q for e in p.edges for q in samples(e)]))


def numbers(x):
    return [float(a) for a in x]


def between(name, why, points, tol, refused=False):
    given = dict(what='points', points=[numbers(q) for q in points], tol=float(tol))
    if refused:
        return Case(name, why, given, occt=points_occt, refused=True)
    return Case(name, why, given, occt=points_occt, no_scad=NO_SCAD, formula=points_formula)


def of_edges(name, why, edges, refused=False):
    given = dict(what='edges', edges=[numbers(e) for e in edges], limit=1e-5)
    if refused:
        return Case(name, why, given, occt=edges_occt, refused=True)
    return Case(name, why, given, occt=edges_occt, no_scad=NO_SCAD, formula=edges_formula)


def turned(angle, axis, move=(0, 0, 0)):
    """A turn about an axis through the origin and a shift."""
    a, k = math.radians(angle), unit(v(axis))

    def apply(q):
        q = v(q)
        out = q * math.cos(a) + np.cross(k, q) * math.sin(a) + k * (k @ q) * (1 - math.cos(a)) + v(move)
        return [round(float(x), 12) for x in out]
    return apply


ASLANT = turned(33, (2, -1, 1), (4, -7, 11))
AWAY = turned(57, (1, 3, -2), (5000, -5000, 5000))
FACE = [(0, 0, 4), (10, 0, 4), (10, 6, 4), (0, 6, 4)]
# A fixed list of noise, in millimetres, for places on a plane
NOISE = [0.11, -0.07, 0.02, 0.09, -0.12, 0.04, -0.03, 0.08, -0.10, 0.01, 0.06, -0.05]
GRID = [(x, y) for x in (0.0, 7.0, 19.0, 30.0) for y in (0.0, 9.0, 21.0)]
NOISY = [(x, y, 0.2 * x - 0.3 * y + 5 + n) for (x, y), n in zip(GRID, NOISE)]
SQUARE = [(10, 10, 1), (-10, 10, -1), (-10, -10, 1), (10, -10, -1)]
CIRCLE = [(15 * math.cos(k * 0.7), 8 * math.sin(k * 0.7), 0.001 * (-1)**k) for k in range(9)]

Z, X = [0, 0, 1], [1, 0, 0]


def move_edge(e, apply):
    """An edge moved: its points and directions."""
    if e[0] == 0:
        return line(apply(e[1:4]), apply(e[4:7]))
    if e[0] == 3:
        return bezier(*[apply(e[1 + 3 * i:4 + 3 * i]) for i in range(4)])
    o = v(apply([0, 0, 0]))
    spin = lambda w: [round(float(c), 12) for c in v(apply(w)) - o]
    return [e[0], *apply(e[1:4]), *spin(e[4:7]), *spin(e[7:10]), *e[10:]]


OUTLINE = [line((0, 0, 0), (20, 0, 0)), arc((20, 5, 0), Z, X, 5, -90, 90), line((20, 10, 0), (8, 10, 0)),
           bezier((8, 10, 0), (6, 16, 0), (2, 6, 0), (0, 8, 0)), line((0, 8, 0), (0, 0, 0))]

CASES = [
    between('face_corners', 'The corners of a face of a tilted block give the face.', [ASLANT(q) for q in FACE], 1e-6),
    between('face_corners_far', 'The same 5 m away from the origin.', [AWAY(q) for q in FACE], 1e-6),
    between('noisy_grid', 'Points with noise from a fixed list on a tilted plane.', NOISY, 1.0),
    between('noisy_grid_aslant', 'The noisy points turned aslant.', [ASLANT(q) for q in NOISY], 1.0),
    between('noisy_grid_far', 'The noisy points 5 m away.', [AWAY(q) for q in NOISY], 1.0),
    between('square_lifted', 'A square with its corners in turn lifted and lowered: its own plane, each corner h off.',
            SQUARE, 3.0),
    between('square_lifted_aslant', 'The same turned aslant.', [ASLANT(q) for q in SQUARE], 3.0),
    between('three_points', 'Three points are held exactly.', [(1, 2, 3), (7, -1, 4), (0, 5, -2)], 1e-6),
    between('ellipse_of_points', 'Points around an ellipse, lifted and lowered by 0.001 mm.', CIRCLE, 0.1),
    between('points_on_a_line', 'Points on one line: many planes go through it.',
            [(0, 0, 0), (1, 2, 3), (2, 4, 6), (7, 14, 21)], 1e-5, refused=True),
    between('points_coincide', 'One point four times.', [(3, 4, 5)] * 4, 1e-5, refused=True),
    between('two_points', 'Two points settle no plane.', [(0, 0, 0), (1, 1, 1)], 1e-5, refused=True),
    of_edges('outline_flat', 'A closed flat outline with an arc and a free curve.', OUTLINE),
    of_edges('outline_aslant', 'The same outline turned aslant.', [move_edge(e, ASLANT) for e in OUTLINE]),
    of_edges('outline_far', 'The same outline 5 m away.', [move_edge(e, AWAY) for e in OUTLINE]),
    of_edges('one_circle', 'One circle alone.', [arc((1, 2, 3), (1, 2, 2), X, 6)]),
    of_edges('one_arc', 'One short arc alone.', [arc((1, 2, 3), (1, -1, 3), X, 6, 10, 40)]),
    of_edges('one_ellipse', 'A piece of an ellipse alone.', [oval((4, 0, -2), (2, 1, 2), (1, -2, 0), 9, 4, 30, 200)]),
    of_edges('one_spline', 'A free curve alone that lies in one plane.',
             [move_edge(bezier((0, 0, 0), (3, 9, 0), (6, -9, 0), (9, 3, 0)), ASLANT)]),
    of_edges('two_lines_cross', 'Two straight edges that cross.', [line((1, 1, 5), (4, 5, 5)), line((4, 1, 5), (1, 5, 5))]),
    of_edges('no_plane_lines', 'Skew edges lie in no plane.', [line((0, 0, 0), (10, 0, 0)), line((5, -5, 1), (5, 5, 1))],
             refused=True),
    of_edges('no_plane_arcs', 'Two arcs in different planes.',
             [arc((0, 0, 0), Z, X, 5, 0, 180), arc((0, 0, 0), (0, 1, 0), X, 5, 0, 180)], refused=True),
    of_edges('no_plane_spline', 'A free curve that leaves its plane.', [bezier((0, 0, 0), (3, 9, 0), (6, -9, 2), (9, 3, 0))],
             refused=True),
    of_edges('one_line', 'Edges on one line, which many planes hold.',
             [line((0, 0, 0), (5, 0, 0)), line((9, 0, 0), (14, 0, 0))], refused=True),
]
