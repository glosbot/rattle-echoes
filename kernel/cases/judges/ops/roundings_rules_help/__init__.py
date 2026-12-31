# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""What the files ops/roundings-rules_*.py share: outlines of lines and arcs, polyhedra, and the place of a body.

A flat outline is `Outline(start)` with `.line(p)` and `.arc(centre, p, ccw)`. The same outline gives the face of
OpenCascade with exact arcs, the points for OpenSCAD with $fn / 2 pieces for each arc, and its area and first moments
by Green's theorem, which the formulas use."""
import math
from math import pi, cos, sin, sqrt

import numpy as np

import occt

try:
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon,
                                    BRepBuilderAPI_MakeSolid, BRepBuilderAPI_MakeWire, BRepBuilderAPI_Sewing)
    from OCP.BRepFilletAPI import BRepFilletAPI_MakeFillet
    from OCP.GC import GC_MakeArcOfCircle
    from OCP.gp import gp_Pnt
    from OCP.TopAbs import TopAbs_SHELL
    from OCP.TopoDS import TopoDS
    from OCP.BRepCheck import BRepCheck_Analyzer
    from OCP.ShapeFix import ShapeFix_Solid
except ImportError:
    pass    # judge.py says so; OpenSCAD can judge alone

AREA = 1 - pi / 4                           # what a ball of radius 1 leaves in a right corner
ARM = (10 - 3 * pi) / (12 - 3 * pi)         # how far the centre of that is from each face
CORR = 5 / 3 - pi / 2                       # the integral of f(s)^2 where f(s) = 1 - sqrt(1 - (1 - s)^2)


def spandrel(r, t):
    """Area between a corner of the angle t (radians) and the circle of radius r that touches both sides."""
    return r * r * (1 / math.tan(t / 2) - (pi - t) / 2)


# ---- outlines ----

class Outline:
    def __init__(self, start):
        self.start, self.segs = tuple(map(float, start)), []

    def line(self, p):
        p = tuple(map(float, p))
        if math.dist(p, self.end()) > 1e-9:
            self.segs.append(('L', p))
        return self

    def arc(self, centre, p, ccw):
        self.segs.append(('A', tuple(map(float, p)), tuple(map(float, centre)), bool(ccw)))
        return self

    def end(self):
        return self.segs[-1][1] if self.segs else self.start

    def walk(self):
        a = self.start
        for s in self.segs:
            yield (a, *s)
            a = s[1]
        if math.dist(a, self.start) > 1e-9:
            yield a, 'L', self.start

    @staticmethod
    def angles(a, b, c, ccw):
        """The first angle of an arc and the angle that it turns by, with its sign."""
        a0 = math.atan2(a[1] - c[1], a[0] - c[0])
        a1 = math.atan2(b[1] - c[1], b[0] - c[0])
        d = (a1 - a0) % (2 * pi) if ccw else -((a0 - a1) % (2 * pi))
        return a0, d

    def moments(self):
        """(area, integral of x, integral of y), for an outline in either direction."""
        total = np.zeros(3)
        nodes, weights = np.polynomial.legendre.leggauss(24)
        for a, kind, b, *more in self.walk():
            if kind == 'L':
                pts = lambda t: (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, b[0] - a[0], b[1] - a[1])
            else:
                c, ccw = more
                a0, d = self.angles(a, b, c, ccw)
                rr = math.dist(a, c)
                pts = lambda t, c=c, a0=a0, d=d, rr=rr: (c[0] + rr * cos(a0 + d * t), c[1] + rr * sin(a0 + d * t),
                                                          -rr * d * sin(a0 + d * t), rr * d * cos(a0 + d * t))
            for n, w in zip(nodes, weights):
                x, y, dx, dy = pts((n + 1) / 2)
                total += w / 2 * np.array([x * dy, x * x / 2 * dy, -y * y / 2 * dx])
        return total if total[0] > 0 else -total

    def face(self, to3):
        """The face of OpenCascade; `to3(u, v)` puts a point of the outline into space."""
        def P(p):
            return gp_Pnt(*map(float, to3(*p)))
        wire = BRepBuilderAPI_MakeWire()
        for a, kind, b, *more in self.walk():
            if kind == 'L':
                wire.Add(BRepBuilderAPI_MakeEdge(P(a), P(b)).Edge())
            else:
                c, ccw = more
                a0, d = self.angles(a, b, c, ccw)
                rr = math.dist(a, c)
                m = (c[0] + rr * cos(a0 + d / 2), c[1] + rr * sin(a0 + d / 2))
                wire.Add(BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(P(a), P(m), P(b)).Value()).Edge())
        return BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()

    def sample(self, n):
        """The corners of the outline with n pieces in place of each arc."""
        out = []
        for a, kind, b, *more in self.walk():
            out.append(a)
            if kind == 'A':
                c, ccw = more
                a0, d = self.angles(a, b, c, ccw)
                rr = math.dist(a, c)
                out += [(c[0] + rr * cos(a0 + d * i / n), c[1] + rr * sin(a0 + d * i / n)) for i in range(1, n)]
        return out

    def scad(self):
        """The points as an OpenSCAD expression."""
        parts = ['[[%r, %r]]' % self.start]
        for a, kind, b, *more in self.walk():
            if kind == 'L':
                parts.append('[[%r, %r]]' % b)
            else:
                c, ccw = more
                a0, d = self.angles(a, b, c, ccw)
                parts.append('[for (i = [1 : $fn / 2]) [%r + %r * cos(%r + %r * i / ($fn / 2)), '
                             '%r + %r * sin(%r + %r * i / ($fn / 2))]]' %
                             (c[0], math.dist(a, c), math.degrees(a0), math.degrees(d),
                              c[1], math.dist(a, c), math.degrees(a0), math.degrees(d)))
        return 'concat(%s)' % ', '.join(parts)

    def polygon(self):
        return 'polygon(%s);' % self.scad()


def rounded(points, radii):
    """The polygon with the corner number i rounded with radius radii[i]; inner corners are filled."""
    n = len(points)
    area = sum(points[i][0] * points[(i + 1) % n][1] - points[(i + 1) % n][0] * points[i][1] for i in range(n))
    ccw_all = area > 0
    pieces = []
    for i in range(n):
        p, a, b = np.array(points[i], float), np.array(points[i - 1], float), np.array(points[(i + 1) % n], float)
        r = radii.get(i, 0)
        if not r:
            pieces.append((tuple(p), None, None, None))
            continue
        u, v = (a - p) / np.linalg.norm(a - p), (b - p) / np.linalg.norm(b - p)
        t = math.acos(float(np.clip(u @ v, -1, 1)))
        length = r / math.tan(t / 2)
        bis = (u + v) / np.linalg.norm(u + v)
        centre = p + bis * r / sin(t / 2)
        cross = (-u[0]) * v[1] - (-u[1]) * v[0]        # the turn of the walk at p
        convex = (cross > 0) == ccw_all
        pieces.append((tuple(p + u * length), tuple(centre), tuple(p + v * length), ccw_all if convex else not ccw_all))
    first = pieces[0]
    out = Outline(first[0] if first[1] is None else first[2])
    for piece in pieces[1:] + pieces[:1]:
        if piece[1] is None:
            out.line(piece[0])
        else:
            out.line(piece[0])
            out.arc(piece[1], piece[2], piece[3])
    return out


def plain(points):
    out = Outline(points[0])
    for p in points[1:]:
        out.line(p)
    return out


# ---- prisms and turned bodies ----

def xz(y=0.0):
    """Outline points (x, z) in the plane at this y."""
    return lambda u, v: (u, y, v)


def along_y(outline, y0, y1):
    """A prism along y; the outline is in (x, z)."""
    return occt.extrude(outline.face(xz(y0)), (0, y1 - y0, 0))


def scad_along_y(outline, y0, y1):
    return 'translate([0, %r, 0]) rotate([90, 0, 0]) linear_extrude(%r) %s' % (float(y1), float(y1 - y0),
                                                                             outline.polygon())


def along_x(outline, x0, x1):
    """A prism along x; the outline is in (y, z)."""
    return occt.extrude(outline.face(lambda u, v: (x0, u, v)), (x1 - x0, 0, 0))


def scad_along_x(outline, x0, x1):
    return 'translate([%r, 0, 0]) rotate([90, 0, 90]) linear_extrude(%r) %s' % (float(x0), float(x1 - x0),
                                                                              outline.polygon())


def turned_body(outline, angle=360, start=0, centre=(0, 0)):
    """Outline in (radius, z), turned about the upright axis through `centre`, from the angle `start` (degrees)."""
    shape = occt.revolve(outline.face(lambda u, v: (u, 0, v)), angle)
    if start:
        shape = occt.turned(shape, start)
    return occt.moved(shape, (centre[0], centre[1], 0))


def scad_turned(outline, angle=360, start=0, centre=(0, 0)):
    return 'translate([%r, %r, 0]) rotate([0, 0, %r]) rotate_extrude(angle = %r) %s' % (
        float(centre[0]), float(centre[1]), float(start), float(angle), outline.polygon())


# ---- the place of the finished body ----

def place(shape, p):
    """Turned by turn = [ax, ay, az, degrees] about an axis through the origin, then moved by `at`."""
    ax, ay, az, deg = p.turn
    if deg:
        shape = occt.turned(shape, deg, (ax, ay, az))
    return occt.moved(shape, p.at)


def scad_place(body):
    return 'translate(at) rotate(a = turn[3], v = [turn[0], turn[1], turn[2]]) {\n%s\n}' % body


# ---- rings around a polygon ----

def arc_steps(n):
    """(d / r, height / r) of a quarter circle from a wall to a flat face."""
    return [(1 - cos(pi / 2 * i / n), sin(pi / 2 * i / n)) for i in range(n + 1)]


def offset_ring(points, d, r=0, n=0):
    """The polygon (counterclockwise) moved inwards by d (outwards for d < 0), inner corners sharp. With r its convex
    corners are rounded with r - d, which keeps their centres, in n pieces."""
    out, k = [], len(points)
    for i in range(k):
        p, a, b = (np.array(points[j % k], float) for j in (i, i - 1, i + 1))
        e1, e2 = (p - a) / np.linalg.norm(p - a), (b - p) / np.linalg.norm(b - p)
        n1, n2 = np.array([-e1[1], e1[0]]), np.array([-e2[1], e2[0]])     # inwards
        turn = math.atan2(e1[0] * e2[1] - e1[1] * e2[0], e1 @ e2)
        mitre = (n1 + n2) / (1 + n1 @ n2)
        if not r or turn < 0:
            out.append(tuple(p + mitre * d))
            continue
        centre = p + mitre * r
        start = math.atan2(-n1[1], -n1[0])
        out += [(centre[0] + (r - d) * cos(start + turn * j / n), centre[1] + (r - d) * sin(start + turn * j / n))
                for j in range(n + 1)]
    return out


def rounded_prism_rings(points, r, l, n):
    """A prism of the polygon (x, z) along y from 0 to l with all convex edges rounded with r: its sharp inner edges
    end in a mitre."""
    steps = [(r * (1 - sin(pi / 2 * i / n)), r * (1 - cos(pi / 2 * i / n))) for i in range(n + 1)]     # (d, y)
    rings = [[(x, y, z) for x, z in offset_ring(points, d, r, n)] for d, y in steps]
    rings += [[(x, l - y, z) for x, z in offset_ring(points, d, r, n)] for d, y in steps[::-1]]
    return rings, False


def rounded_prism_volume(points, r, l):
    """The same body: the area of the section at each y, integrated by hand (all corners 90 degrees)."""
    k = len(points)
    x, z = zip(*points)
    area = sum(x[i] * z[(i + 1) % k] - x[(i + 1) % k] * z[i] for i in range(k)) / 2
    round_ = sum(math.dist(points[i], points[(i + 1) % k]) for i in range(k))
    turns = [(points[i][0] - points[i - 1][0]) * (points[(i + 1) % k][1] - points[i][1]) -
             (points[i][1] - points[i - 1][1]) * (points[(i + 1) % k][0] - points[i][0]) for i in range(k)]
    outer, inner = sum(t > 0 for t in turns), sum(t < 0 for t in turns)
    ends = area * r - round_ * AREA * r ** 2 + (outer - inner) * CORR * r ** 3 - outer * AREA * 2 * r ** 3 / 3
    return (l - 2 * r) * (area - outer * AREA * r ** 2) + 2 * ends


# ---- polyhedra ----

def polyhedron_faces(rings, closed=False, triangles=False):
    """Corners and faces of the skin through rings of 3D points, all with the same number; equal points are one."""
    points, index = [], {}

    def number(p):
        key = tuple(round(float(c), 8) for c in p)
        if key not in index:
            index[key] = len(points)
            points.append(key)
        return index[key]
    ids = [[number(p) for p in ring] for ring in rings]
    faces = []

    def add(face):
        clean = [v for k, v in enumerate(face) if v != face[k - 1]]
        if len(set(clean)) < 3:
            return
        q = [np.array(points[v]) for v in clean]
        flat = sum(np.cross(q[k] - q[0], q[k + 1] - q[0]) for k in range(1, len(q) - 1))
        if np.linalg.norm(flat) > 1e-9:         # a ring that has shrunk to a line closes itself: no face there
            faces.append(clean)
    n = len(ids[0])
    pairs = list(zip(ids, ids[1:])) + ([(ids[-1], ids[0])] if closed else [])
    for a, b in pairs:
        for i in range(n):
            j = (i + 1) % n
            if triangles:               # the four corners need not lie in a plane
                add([a[i], a[j], b[j]])
                add([a[i], b[j], b[i]])
            else:
                add([a[i], a[j], b[j], b[i]])
    if not closed:
        add(ids[0][::-1])
        add(ids[-1])
    volume = sum(np.dot(points[f[0]], np.cross(points[f[k]], points[f[k + 1]]))
                 for f in faces for k in range(1, len(f) - 1))
    if volume > 0:                              # OpenSCAD wants them clockwise, seen from outside
        faces = [f[::-1] for f in faces]
    return points, faces


def scad_rings(rings, closed=False, triangles=False):
    points, faces = polyhedron_faces(rings, closed, triangles)
    return 'polyhedron(points = %s, faces = %s, convexity = 8);' % (
        '[%s]' % ', '.join('[%r, %r, %r]' % p for p in points), faces)


def scad_fn_rings(make, triangles=False):
    """A polyhedron whose number of points depends on $fn: `make(n)` gives (rings, closed). OpenSCAD picks the one
    that its $fn asks for; n is $fn / 2 for each arc."""
    return 'if ($fn == 48) %s else if ($fn == 96) %s else %s' % tuple(
        scad_rings(*make(n), triangles=triangles) for n in (24, 48, 96))


def scad_prism_rings(outline, y0, y1):
    """A prism along y as one polyhedron. OpenSCAD keeps the corners of a polyhedron to 1/1048576 mm; those of a
    `polygon` it keeps less closely, which shows on very thin bodies."""
    return scad_fn_rings(lambda n: ([[(x, y, z) for x, z in outline.sample(n)] for y in (y0, y1)], False))


def solid_of(rings):
    """The same skin for OpenCascade, for flat faces only."""
    points, faces = polyhedron_faces(rings)
    sewing = BRepBuilderAPI_Sewing(1e-7)
    for f in faces:
        maker = BRepBuilderAPI_MakePolygon()
        for v in f[::-1]:
            maker.Add(gp_Pnt(*points[v]))
        maker.Close()
        sewing.Add(BRepBuilderAPI_MakeFace(maker.Wire(), True).Face())
    sewing.Perform()
    shell = TopoDS.Shell_s(sewing.SewedShape())
    solid = BRepBuilderAPI_MakeSolid(shell).Solid()
    fix = ShapeFix_Solid(solid)
    fix.Perform()
    return fix.Solid()


def fillet_radii(body, chosen):
    """A rounding with its own radius for each edge: [(edge, radius)]."""
    maker = BRepFilletAPI_MakeFillet(body)
    for edge, r in chosen:
        maker.Add(float(r), edge)
    return occt.done(maker, 'fillet')


def refuse(text):
    raise occt.Refused(text)
