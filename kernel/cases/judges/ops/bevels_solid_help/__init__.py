# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Shared by the cases of bevels on corners and ends: a convex body from its planes, its bevels, for both judges."""
import itertools

import numpy as np

from occt import box, cut

try:
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeSolid,
                                    BRepBuilderAPI_MakeWire, BRepBuilderAPI_Sewing)
    from OCP.BRepLib import BRepLib
    from OCP.BRepPrimAPI import BRepPrimAPI_MakeBox
    from OCP.Geom import Geom_BezierCurve, Geom_BezierSurface
    from OCP.TColgp import TColgp_Array1OfPnt, TColgp_Array2OfPnt
    from OCP.TopAbs import TopAbs_SHELL
    from OCP.TopExp import TopExp_Explorer
    from OCP.TopoDS import TopoDS
    from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt
except ImportError:
    pass

V = np.array
BIG = 500.0         # the half width of a cutter; the block that is cut has a fifth of it


def unit(a):
    return a / np.linalg.norm(a)


# ---- a convex body: planes n.x <= c ----

class Poly:
    """A convex body from its planes."""

    def __init__(self, planes):
        self.planes = [(unit(V(n, float)), float(c) / np.linalg.norm(n)) for n, c in planes]

    def vertices(self):
        found = []
        for three in itertools.combinations(self.planes, 3):
            m = V([p[0] for p in three])
            if abs(np.linalg.det(m)) < 1e-9:
                continue
            x = np.linalg.solve(m, [p[1] for p in three])
            if all(n @ x <= c + 1e-9 for n, c in self.planes) and not any(np.linalg.norm(x - y) < 1e-7 for y in found):
                found.append(x)
        return found

    def on(self, x):
        return [k for k, (n, c) in enumerate(self.planes) if abs(n @ x - c) < 1e-7]


def block_planes(low, high):
    planes = []
    for k in range(3):
        n = [0.0] * 3
        n[k] = 1.0
        planes.append((n, high[k]))
        n = [0.0] * 3
        n[k] = -1.0
        planes.append((n, -low[k]))
    return planes


def hull_planes(points):
    """The faces of the convex body with these corners."""
    points = [V(p, float) for p in points]
    inside = sum(points) / len(points)
    planes = []
    for a, b, c in itertools.combinations(points, 3):
        n = np.cross(b - a, c - a)
        if np.linalg.norm(n) < 1e-9:
            continue
        n = unit(n)
        if n @ (a - inside) < 0:
            n = -n
        if all(n @ (p - a) < 1e-9 for p in points) and not any(n @ m > 1 - 1e-9 for m, _ in planes):
            planes.append((n, n @ a))
    return planes


# ---- its bevels ----

def bevel(body, a, b, first_normal, d1, d2):
    """The plane of the bevel along the edge a-b: `d1` on the face with the normal `first_normal`."""
    a, b = V(a, float), V(b, float)
    faces = [k for k in body.on(a) if k in body.on(b)]
    assert len(faces) == 2
    faces.sort(key=lambda k: -(body.planes[k][0] @ unit(V(first_normal, float))))
    (n1, _), (n2, _) = body.planes[faces[0]], body.planes[faces[1]]
    t = unit(b - a)
    into = []
    for n, other in ((n1, n2), (n2, n1)):
        u = unit(np.cross(n, t))
        into.append(-u if u @ other > 0 else u)
    p, q = a + into[0] * d1, a + into[1] * d2
    normal = unit(np.cross(q - p, t))
    if normal @ (a - p) < 0:
        normal = -normal
    return normal, normal @ p


def solve(planes):
    return np.linalg.solve(V([p[0] for p in planes]), [p[1] for p in planes])


class Bevelled:
    """A convex body with bevels. `edges` is a list of (a, b, first_normal, d1, d2); `corner` says what stands where
    three and more bevels meet."""

    def __init__(self, planes, edges, corner):
        body = Poly(planes)
        cuts = [bevel(body, *e) for e in edges]
        self.patches, extra = [], []
        for tip in body.vertices():
            here = [(e, cuts[k]) for k, e in enumerate(edges)
                    if min(np.linalg.norm(V(e[0], float) - tip), np.linalg.norm(V(e[1], float) - tip)) < 1e-7]
            if len(here) < 3 or corner == 'mitre':
                continue
            # once round the corner, the places at which two bevels meet on their common face
            faces = body.on(tip)
            points = []
            for f in faces:
                two = [c for e, c in here if f in body.on(V(e[0], float)) and f in body.on(V(e[1], float))]
                if len(two) == 2:
                    points.append((solve([body.planes[f], two[0], two[1]]), two))
            if len(here) != len(faces) or len(points) != len(here):
                raise ValueError('a corner with edges without a bevel')
            if corner == 'soft':
                assert len(here) == 3
                top = solve([c for _, c in here])
                self.patches.append((top, [p for p, _ in points]))
                continue
            p = [q for q, _ in points]
            n = unit(np.cross(p[1] - p[0], p[2] - p[0]))
            if n @ (tip - p[0]) < 0:
                n = -n
            assert all(abs(n @ (q - p[0])) < 1e-9 for q in p)
            extra.append((n, n @ p[0]))
        self.flat = Poly(body.planes + cuts + extra)


# ---- the body for OpenCascade ----

def occ_half_space(n, c):
    """A large block on the outer side of the plane n.x = c."""
    side = unit(np.cross(n, [0.0, 0.0, 1.0] if abs(n[2]) < 0.9 else [1.0, 0.0, 0.0]))
    other = np.cross(n, side)
    corner = n * c - side * BIG - other * BIG
    place = gp_Ax2(gp_Pnt(*map(float, corner)), gp_Dir(*map(float, n)), gp_Dir(*map(float, side)))
    return BRepPrimAPI_MakeBox(place, 2 * BIG, 2 * BIG, BIG).Shape()


def occ_convex(planes):
    """A block cut by each plane."""
    shape = box((0.4 * BIG,) * 3, (-0.2 * BIG,) * 3)
    for n, c in planes:
        shape = cut(shape, occ_half_space(n, c))
    return shape


def array(points):
    a = TColgp_Array1OfPnt(1, len(points))
    for i, p in enumerate(points):
        a.SetValue(i + 1, gp_Pnt(*map(float, p)))
    return a


def patch_solid(top, points):
    """What the soft patch takes off the mitre: the patch and three flat faces from the apex."""
    a, b, c = points
    rows = [[a, a, a], [top, top, top], [b, top, c]]
    net = TColgp_Array2OfPnt(1, 3, 1, 3)
    for i, row in enumerate(rows):
        for k, p in enumerate(row):
            net.SetValue(i + 1, k + 1, gp_Pnt(*map(float, p)))
    faces = [BRepBuilderAPI_MakeFace(Geom_BezierSurface(net), 1e-7).Face()]

    def line(p, q):
        return BRepBuilderAPI_MakeEdge(gp_Pnt(*map(float, p)), gp_Pnt(*map(float, q))).Edge()
    for p, q in ((a, b), (b, c), (c, a)):
        wire = BRepBuilderAPI_MakeWire(BRepBuilderAPI_MakeEdge(Geom_BezierCurve(array([p, top, q]))).Edge(),
                                       line(q, top), line(top, p)).Wire()
        faces.append(BRepBuilderAPI_MakeFace(wire, True).Face())
    sew = BRepBuilderAPI_Sewing(1e-6)
    for f in faces:
        sew.Add(f)
    sew.Perform()
    found = TopExp_Explorer(sew.SewedShape(), TopAbs_SHELL)
    solid = BRepBuilderAPI_MakeSolid(TopoDS.Shell_s(found.Current())).Solid()
    BRepLib.OrientClosedSolid_s(solid)
    return solid


def occ_bevelled(made):
    shape = occ_convex(made.flat.planes)
    for top, points in made.patches:
        shape = cut(shape, patch_solid(top, points))
    return shape


# ---- the body for OpenSCAD ----

def vector(v):
    # rounded, so that corners that belong to one face lie in it for OpenSCAD too
    return '[%s]' % ', '.join(repr(round(float(x), 9) + 0.0) for x in v)


def scad_hull(made):
    """The hull of all corners; a soft patch gives its own points instead of its apex."""
    fixed = [v for v in made.flat.vertices()
             if not any(np.linalg.norm(v - top) < 1e-7 for top, _ in made.patches)]
    lines = ['n = max(4, floor($fn / 3));', 'P = [%s];' % ', '.join(vector(v) for v in fixed)]
    for k, (top, points) in enumerate(made.patches):
        a, b, c = (p - top for p in points)
        lines.append('Q%d = [for (i = [0:n], k = [0:n]) let(t = i / n, s = k / n) %s + pow(1 - t, 2) * %s + '
                     'pow(t, 2) * (pow(1 - s, 2) * %s + pow(s, 2) * %s)];' % (k, vector(top), vector(a), vector(b),
                                                                              vector(c)))
    every = 'concat(%s)' % ', '.join(['P'] + ['Q%d' % k for k in range(len(made.patches))])
    lines.append('A = %s;' % every)
    lines.append('hull() polyhedron(A, [for (i = [0:len(A) - 1]) [i, (i + 1) % len(A), (i + 2) % len(A)]]);')
    return '\n'.join(lines)


def sizes(m):
    """Where corners have no places on OpenSCAD's grid of 1/1048576 mm, it splits flat faces into slivers there; then
    it judges the sizes and places only, and OpenCascade the faces and edges."""
    return {'volume': m.volume, 'area': m.area, 'centre': m.centre, 'box': m.box, 'inertia': m.inertia}
