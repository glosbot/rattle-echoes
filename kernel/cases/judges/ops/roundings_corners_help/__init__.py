# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""What the files of cases roundings-corners share: the cross-section of a rounding or a bevel in both judges, and
integrals over it."""
import math
from math import acos, pi, sin, sqrt, tan

import numpy as np

from judge import Case
from occt import box, chamfer, done, edges, extrude, fillet, near, polygon

try:
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire,
                                    BRepBuilderAPI_Sewing, BRepBuilderAPI_MakeSolid)
    from OCP.GC import GC_MakeArcOfCircle
    from OCP.TopAbs import TopAbs_SHELL
    from OCP.TopExp import TopExp_Explorer
    from OCP.TopoDS import TopoDS
    from OCP.gp import gp_Pnt
except ImportError:
    pass    # judge.py says so


def unit(v):
    v = np.array(v, dtype=float)
    return v / np.linalg.norm(v)


# ---- the cross-section ----
# Between two faces whose ways into them are `into`, seen along the edge. `size` is the radius or the bevel distance.

def height(u, size, bevel):
    """How high the tool of a square edge is at the distance u from it."""
    return size - u if bevel else size - sqrt(max(0.0, size * size - (size - u) ** 2))


def over(size, long, bevel=False):
    """The integral of a length over the section of a square edge; the length depends on the distance from the edge."""
    ts, ws = np.polynomial.legendre.leggauss(200)
    total = 0.0
    for t, w in zip((ts + 1) / 2, ws / 2):      # u = size t^2 spreads the root at the edge
        u = size * t * t
        total += w * height(u, size, bevel) * long(u) * 2 * size * t
    return total


def taken(angle, r, bevel=False):
    """The area of the section of a rounding or a bevel in an edge of this angle."""
    a = math.radians(angle)
    return r * r * sin(a) / 2 if bevel else r * r * (1 / tan(a / 2) - (pi - a) / 2)


def section_points(into, size, bevel):
    """The corners of the section and, for a rounding, the middle of its arc."""
    one, two = unit(into[0]), unit(into[1])
    half = acos(float(one @ two)) / 2
    middle = unit(one + two)
    reach = size if bevel else size / tan(half)
    return one, two, half, middle, reach


def tool(origin, along, into, size, length, bevel=False, e=0.1):
    """What a rounding takes from an outer edge or gives to an inner one, as a prism of OpenCascade."""
    one, two, half, middle, reach = section_points(into, size, bevel)
    o = np.array(origin, dtype=float)
    out = [-unit(two - one * (one @ two)), -unit(one - two * (one @ two))]
    t1, t2 = o + one * reach, o + two * reach

    def p(v):
        return gp_Pnt(*map(float, v))
    wire = BRepBuilderAPI_MakeWire()
    path = [t2, t2 + out[1] * e, o - middle * (e / sin(half)), t1 + out[0] * e, t1]
    for a, b in zip(path, path[1:]):
        wire.Add(BRepBuilderAPI_MakeEdge(p(a), p(b)).Edge())
    if bevel:
        wire.Add(BRepBuilderAPI_MakeEdge(p(t1), p(t2)).Edge())
    else:
        spot = o + middle * (size / sin(half) - size)
        arc = GC_MakeArcOfCircle(p(t1), p(spot), p(t2)).Value()
        wire.Add(BRepBuilderAPI_MakeEdge(arc).Edge())
    face = BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()
    return extrude(face, list(unit(along) * length))


# The same section in OpenSCAD: the corner at the origin, x into the wedge. It is raised as a polyhedron, because
# OpenSCAD moves the corners of flat shapes to a coarser grid, by about 0.00001 mm.
SEC = '''
function twice(p, i = 0) = i == len(p) ? 0
    : p[i][0] * p[(i + 1) % len(p)][1] - p[(i + 1) % len(p)][0] * p[i][1] + twice(p, i + 1);
module raised(q, height) {
    n = len(q); p = twice(q) < 0 ? q : [for (i = [n - 1 : -1 : 0]) q[i]];
    polyhedron([for (z = [0, height]) for (c = p) [c[0], c[1], z]], concat(
        [[for (i = [n - 1 : -1 : 0]) i], [for (i = [0 : n - 1]) n + i]],
        [for (i = [0 : n - 1]) [i, (i + 1) % n, n + (i + 1) % n, n + i]]));
}
function sec(a, r, bevel = false, e = 0.1) =
    let (h = a / 2, n = $fn / 2, d = bevel ? r : r / tan(h), t1 = [d * cos(h), d * sin(h)], t2 = [t1[0], -t1[1]],
         // A bevel runs on a little beyond both faces: flat faces that end in one another leave slivers.
         arc = bevel ? [t1 + 0.02 * (t1 - t2), t2 + 0.02 * (t2 - t1)]
             : [for (k = [0 : n]) [r / sin(h) + r * cos(90 + h + (180 - a) * k / n),
                                   r * sin(90 + h + (180 - a) * k / n)]])
    concat(arc, [t2 + e * [-sin(h), -cos(h)], [-e / sin(h), 0], t1 + e * [-sin(h), cos(h)]]);
'''


def put(origin, along, into, points):
    """The corners `points` in the frame of the section, raised along the edge."""
    z = unit(along)
    x = unit(unit(into[0]) + unit(into[1]))
    y = np.cross(z, x)
    rows = ', '.join('[%r, %r, %r, %r]' % (float(x[i]), float(y[i]), float(z[i]), float(origin[i])) for i in range(3))
    return 'multmatrix([%s]) raised(%s, %s);' % (rows, points, '%s')


def bevelled(p):
    return bool(getattr(p, 'bevel', 0))


def change(body, p, chosen):
    """A rounding or, with `bevel`, a bevel of the chosen edges by OpenCascade."""
    return (chamfer if bevelled(p) else fillet)(body, p.r, chosen)


def numeric(f, a, b, n=400):
    xs, ws = np.polynomial.legendre.leggauss(n)
    return float(sum(w * f(a + (b - a) * (x + 1) / 2) for x, w in zip(xs, ws)) * (b - a) / 2)


def sewn(faces, name):
    """A solid from the corners of its flat faces."""
    sew = BRepBuilderAPI_Sewing(1e-7)
    for face in faces:
        sew.Add(polygon([tuple(map(float, q)) for q in face]))
    sew.Perform()
    shell = TopExp_Explorer(sew.SewedShape(), TopAbs_SHELL).Current()
    return done(BRepBuilderAPI_MakeSolid(TopoDS.Shell_s(shell)), name)


# The plate 20 x 30 x 10 with corners of 3: straight edges with one radius, arcs with another.

def step_plate():
    body = box((20, 30, 10), (-10, -15, 0))
    return fillet(body, 3, edges(body, lambda x, y, z: near(abs(x), 10) and near(abs(y), 15)))


def plain(name, why, given, occt, scad, formula):
    return Case(name, why, given, occt=occt, scad=lambda: scad(given), formula=formula)
