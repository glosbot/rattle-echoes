# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""What the cases of wrap and emboss share, written without a look at our kernel's way of doing it.

The map that is judged is the exponential map of a surface: a point (x, y, z) goes along the geodesic that begins at
the seat in the direction (x, y), as far as the length of (x, y), and then z along the outward normal. It is written
in closed form on a plane, a cylinder, a cone and a ball, and solved with Runge and Kutta of order 4 (with halving of
the step) elsewhere.

A base is a word `base` with the numbers `size`, moved by `at`; `drill` rows [x, y, z, dx, dy, dz, r, h] are holes. A
stamp is `areas`, rows [kind, hole, numbers...]: kind 0 a polygon x0 y0 x1 y1 ..., kind 1 a circle cx cy r; a hole
follows its outer border. Reliefs are `frustum` [cx, cy, a, b, h] and `dome` [cx, cy, radius of the ball, height].

- OpenCascade: every mapped face is a spline of degree 5 through mapped places; the faces are sewn into a solid, which
  is joined to the body or cut from it.
- OpenSCAD: polyhedra of mapped grids, whose fineness grows with $fn, and facets for the bodies.
"""
import math

import numpy as np

import occt
from judge import Case
from occt import Refused

DEEP = 0.3              # how far a tool reaches through the face, in OpenCascade
ROOT = 0.5              # and in OpenSCAD, whose facets need more room
P = 5                   # degree of the fitted surfaces


def unit(v):
    return v / np.linalg.norm(v, axis=-1, keepdims=True)


def arr(*v):
    return np.array(v, dtype=float)


# Surfaces: `foot(xy)` gives the places on the surface and the normals out of the body

class Flat:
    def __init__(self, point, normal, direction):
        self.seat(point, normal, direction)

    def seat(self, point, normal, direction):
        self.p, self.n = np.array(point, dtype=float), unit(np.array(normal, dtype=float))
        d = np.array(direction, dtype=float)
        self.x = unit(d - self.n * (d @ self.n))
        self.y = np.cross(self.n, self.x)

    def way(self, xy):
        return xy[:, :1] * self.x + xy[:, 1:] * self.y

    def foot(self, xy):
        return self.p + self.way(xy), np.tile(self.n, (len(xy), 1))


class Round(Flat):
    """A cylinder around the z axis through `centre`, from outside (side 1) or inside (side -1)."""

    def __init__(self, centre, radius, side, point, direction):
        self.c, self.r, self.side = np.array(centre, dtype=float), float(radius), side
        rel = np.array(point, dtype=float) - self.c
        self.angle = math.atan2(rel[1], rel[0])
        self.seat(point, side * arr(math.cos(self.angle), math.sin(self.angle), 0), direction)

    def foot(self, xy):
        w = self.way(xy)
        around = arr(-math.sin(self.angle), math.cos(self.angle), 0)
        turn = self.angle + w @ around / self.r
        ray = np.stack([np.cos(turn), np.sin(turn), 0 * turn], 1)
        level = self.p[2] + w[:, 2]
        foot = arr(self.c[0], self.c[1], 0) + self.r * ray + level[:, None] * arr(0, 0, 1)
        return foot, self.side * ray


class Cone(Flat):
    """Radius `r1` at the height 0 and `r2` at `h`, around z through `centre`; unrolled, its wall is a sector."""

    def __init__(self, centre, r1, r2, h, point, direction):
        self.c = np.array(centre, dtype=float)
        self.half = math.atan2(r1 - r2, h)
        self.apex = h * r1 / (r1 - r2)
        rel = np.array(point, dtype=float) - self.c
        self.angle = math.atan2(rel[1], rel[0])
        self.far = (self.apex - rel[2]) / math.cos(self.half)
        out = arr(math.cos(self.angle) * math.cos(self.half), math.sin(self.angle) * math.cos(self.half),
                  math.sin(self.half))
        self.seat(point, out, direction)

    def unrolled(self, xy):
        w = self.way(xy)
        down = arr(math.cos(self.angle) * math.sin(self.half), math.sin(self.angle) * math.sin(self.half),
                   -math.cos(self.half))
        first = self.far + w @ down
        second = w @ np.cross(self.n, down)
        rho = np.hypot(first, second)
        if (rho < 1e-3).any() or ((first <= 0) & (abs(second) < 1e-3)).any():
            raise Refused('it reaches over the tip of the cone')
        return rho, np.arctan2(second, first)

    def foot(self, xy):
        rho, beta = self.unrolled(xy)
        s, c = math.sin(self.half), math.cos(self.half)
        turn = self.angle + beta / s
        ray = np.stack([np.cos(turn), np.sin(turn), 0 * turn], 1)
        foot = self.c + rho[:, None] * s * ray + (self.apex - rho * c)[:, None] * arr(0, 0, 1)
        return foot, c * ray + s * arr(0, 0, 1)


class Ball(Flat):
    def __init__(self, centre, radius, point, direction):
        self.c, self.r = np.array(centre, dtype=float), float(radius)
        self.seat(point, unit(np.array(point, dtype=float) - self.c), direction)

    def foot(self, xy):
        w = self.way(xy)
        t = np.linalg.norm(w, axis=1) / self.r
        share = np.where(t < 1e-8, 1.0, np.sin(t) / np.maximum(t, 1e-300))
        ray = np.cos(t)[:, None] * self.n + share[:, None] * w / self.r
        return self.c + self.r * ray, ray


class Curved(Flat):
    """A surface by `at(u, v)`, which gives the point and its derivatives u, v, uu, uv, vv; geodesics are followed."""

    def __init__(self, at, outwards, point, direction, start):
        self.at = at
        uv = np.array(start, dtype=float)
        for _ in range(60):
            r, ru, rv, ruu, ruv, rvv = (a[0] for a in at(uv[:1], uv[1:]))
            d = r - np.array(point, dtype=float)
            grad = arr(d @ ru, d @ rv)
            hess = np.array([[ru @ ru + d @ ruu, ru @ rv + d @ ruv], [ru @ rv + d @ ruv, rv @ rv + d @ rvv]])
            uv = uv - np.linalg.solve(hess, grad)
        r, ru, rv = (a[0] for a in at(uv[:1], uv[1:])[:3])
        assert np.linalg.norm(r - point) < 1e-6, 'the seat is not on the surface: %g' % np.linalg.norm(r - point)
        self.uv, self.ru, self.rv = uv, ru, rv
        n = unit(np.cross(ru, rv))
        self.sign = 1.0 if n @ outwards > 0 else -1.0
        self.seat(r, self.sign * n, direction)

    def slope(self, s):
        u, v, du, dv = s.T
        r, ru, rv, ruu, ruv, rvv = self.at(u, v)
        bend = ruu * (du * du)[:, None] + 2 * ruv * (du * dv)[:, None] + rvv * (dv * dv)[:, None]
        dot = lambda a, b: np.einsum('ij,ij->i', a, b)
        e, f, g, a, b = dot(ru, ru), dot(ru, rv), dot(rv, rv), dot(bend, ru), dot(bend, rv)
        q = e * g - f * f
        return np.stack([du, dv, (b * f - a * g) / q, (a * f - b * e) / q], 1)

    def follow(self, s, steps):
        h = 1.0 / steps
        for _ in range(steps):
            a = self.slope(s)
            b = self.slope(s + 0.5 * h * a)
            c = self.slope(s + 0.5 * h * b)
            d = self.slope(s + h * c)
            s = s + h / 6 * (a + 2 * b + 2 * c + d)
        return s

    def foot(self, xy):
        w = self.way(xy)
        g = np.array([[self.ru @ self.ru, self.ru @ self.rv], [self.ru @ self.rv, self.rv @ self.rv]])
        speed = np.linalg.solve(g, np.stack([w @ self.ru, w @ self.rv])).T
        start = np.hstack([np.tile(self.uv, (len(xy), 1)), speed])
        steps, old = 16, None
        while True:
            end = self.follow(start, steps)
            r, ru, rv = self.at(end[:, 0], end[:, 1])[:3]
            if old is not None and np.abs(r - old).max() < 1e-9:
                return r, self.sign * unit(np.cross(ru, rv))
            steps, old = 2 * steps, r
            assert steps < 5000, 'the geodesics do not settle'


def bezier(p, t):
    """Value and the two derivatives of a cubic with the four points p (rows) at the places t."""
    t = np.asarray(t, dtype=float)[:, None]
    a, b, c, d = p
    s = 1 - t
    return (s ** 3 * a + 3 * s * s * t * b + 3 * s * t * t * c + t ** 3 * d,
            3 * (s * s * (b - a) + 2 * s * t * (c - b) + t * t * (d - c)),
            6 * (s * (c - 2 * b + a) + t * (d - 2 * c + b)))


def ring_at(big, small, centre):
    def at(u, v):
        cu, su, cv, sv, o = np.cos(u), np.sin(u), np.cos(v), np.sin(v), 0 * u
        rho = big + small * cv
        stack = lambda x, y, z: np.stack([x, y, z], 1)
        return (centre + stack(rho * cu, rho * su, small * sv), stack(-rho * su, rho * cu, o),
                stack(-small * sv * cu, -small * sv * su, small * cv), stack(-rho * cu, -rho * su, o),
                stack(small * sv * su, -small * sv * cu, o), stack(-small * cv * cu, -small * cv * su, -small * sv))
    return at


def turned_at(net, centre):
    """A Bezier curve (r, z) turned around z; u along the curve, v the angle."""
    net = np.array(net, dtype=float).reshape(4, 2)

    def at(u, v):
        p, q, w = bezier(net, u)
        c, s, o = np.cos(v), np.sin(v), 0 * u
        stack = lambda r, z, c, s: np.stack([r * c, r * s, z], 1)
        return (centre + stack(p[:, 0], p[:, 1], c, s), stack(q[:, 0], q[:, 1], c, s), stack(p[:, 0], o, -s, c),
                stack(w[:, 0], w[:, 1], c, s), stack(q[:, 0], o, -s, c), stack(-p[:, 0], o, c, s))
    return at


def ruled_at(c0, c1, length, centre):
    """Straight lines from the curve (x, z) c0 at y = 0 to c1 at y = length."""
    c0, c1 = (np.array(c, dtype=float).reshape(4, 2) for c in (c0, c1))

    def at(u, v):
        a, da, dda = bezier(c0, u)
        b, db, ddb = bezier(c1, u)
        k, o = np.asarray(v, dtype=float)[:, None], 0 * u
        mix = lambda p, q: (1 - k) * p + k * q
        stack = lambda xz, y: np.stack([xz[:, 0], y, xz[:, 1]], 1)
        return (centre + stack(mix(a, b), length * k[:, 0]), stack(mix(da, db), o), stack(b - a, o + length),
                stack(mix(dda, ddb), o), stack(db - da, o), np.zeros((len(u), 3)))
    return at


# Bodies before: their surface at a seat, their shape and their OpenSCAD text

def base_surface(p):
    at, z, point, direction = np.array(p.at, dtype=float), p.size, np.array(p.seat, dtype=float), p.dir
    rel = point - at
    kind = p.base
    if kind == 'block':
        half = np.array(z) / 2
        off = (rel - half) / half
        k = int(np.argmin(np.abs(np.abs(off) - 1)))
        n = np.zeros(3)
        n[k] = math.copysign(1, off[k])
        return Flat(point, n, direction)
    if kind in ('pin', 'tube'):
        top = z[-1]
        if abs(rel[2] - top) < 1e-6 or abs(rel[2]) < 1e-6:
            return Flat(point, arr(0, 0, 1 if rel[2] > 0.5 * top else -1), direction)
        radius = math.hypot(rel[0], rel[1])
        inside = kind == 'tube' and abs(radius - z[1]) < 1e-3
        return Round(at, z[1] if inside else z[0], -1 if inside else 1, point, direction)
    if kind == 'cone':
        return Cone(at, z[0], z[1], z[2], point, direction)
    if kind == 'ball':
        return Ball(at, z[0], point, direction)
    if kind == 'ring':
        u = math.atan2(rel[1], rel[0])
        v = math.atan2(rel[2], math.hypot(rel[0], rel[1]) - z[0])
        out = arr(math.cos(v) * math.cos(u), math.cos(v) * math.sin(u), math.sin(v))
        return Curved(ring_at(z[0], z[1], at), out, point, direction, (u, v))
    if kind == 'hill':
        # size: the four points (x, z) of the top, the height of the bottom, half the width along y
        net = np.array(z[:8]).reshape(4, 2)
        at_ = ruled_at(net, net, 2 * z[9], at - arr(0, z[9], 0))
        start = (nearest_x(net, net, 0.5, rel[0]), (rel[1] + z[9]) / (2 * z[9]))
        return Curved(at_, arr(0, 0, 1), point, direction, start)
    if kind == 'vase':
        net = np.array(z).reshape(4, 2)
        t = np.linspace(0, 1, 2001)
        curve = bezier(net, t)[0]
        u = t[np.argmin(np.hypot(curve[:, 0] - math.hypot(rel[0], rel[1]), curve[:, 1] - rel[2]))]
        v = math.atan2(rel[1], rel[0])
        return Curved(turned_at(net, at), arr(math.cos(v), math.sin(v), 0), point, direction, (u, v))
    if kind == 'saddle':
        # size: the points (x, z) of both curves, the height of the bottom, the length along y
        c0, c1, length = z[:8], z[8:16], z[17]
        v = rel[1] / length
        start = (nearest_x(np.array(c0).reshape(4, 2), np.array(c1).reshape(4, 2), v, rel[0]), v)
        return Curved(ruled_at(c0, c1, length, at), arr(0, 0, 1), point, direction, start)
    raise ValueError(kind)


def nearest_x(c0, c1, v, x):
    t = np.linspace(0, 1, 2001)
    xs = (1 - v) * bezier(c0, t)[0][:, 0] + v * bezier(c1, t)[0][:, 0]
    return t[np.argmin(np.abs(xs - x))]


def on_surface(base, size, at, **where):
    """A place of a free base from its parameters, for the seat of a case."""
    at = np.array(at, dtype=float)
    u, v = arr(where['u']), arr(where.get('v', 0.0))
    if base == 'hill':
        fn = ruled_at(size[:8], size[:8], 2 * size[9], at - arr(0, size[9], 0))
    elif base == 'vase':
        fn = turned_at(size, at)
    elif base == 'saddle':
        fn = ruled_at(size[:8], size[8:16], size[17], at)
    else:
        fn = ring_at(size[0], size[1], at)
    return [round(float(x), 12) for x in fn(u, v)[0][0]]


def bspline_edge(points, weights=None):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
    from OCP.Geom import Geom_BezierCurve
    from OCP.TColgp import TColgp_Array1OfPnt
    from OCP.gp import gp_Pnt
    poles = TColgp_Array1OfPnt(1, len(points))
    for i, p in enumerate(points):
        poles.SetValue(i + 1, gp_Pnt(*map(float, p)))
    return BRepBuilderAPI_MakeEdge(Geom_BezierCurve(poles)).Edge()


def wire(edges):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeWire
    maker = BRepBuilderAPI_MakeWire()
    for e in edges:
        maker.Add(e)
    return maker.Wire()


def face(w):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
    return BRepBuilderAPI_MakeFace(w, True).Face()


def section(net, bottom, y):
    """The border of a hill or saddle in the plane y: the Bezier curve on top, three lines around the bottom."""
    top = [(net[2 * i], y, net[2 * i + 1]) for i in range(4)]
    a, b = (top[0][0], y, bottom), (top[3][0], y, bottom)
    return wire([bspline_edge(top), occt.line(top[3], b), occt.line(b, a), occt.line(a, top[0])])


def base_shape(p):
    z = p.size
    kind = p.base
    if kind == 'block':
        shape = occt.box(z)
    elif kind == 'pin':
        shape = occt.cylinder(z[0], z[1])
    elif kind == 'tube':
        shape = occt.cut(occt.cylinder(z[0], z[2]), occt.cylinder(z[1], z[2]))
    elif kind == 'cone':
        shape = occt.cone(z[0], z[1], z[2])
    elif kind == 'ball':
        shape = occt.sphere(z[0])
    elif kind == 'ring':
        shape = occt.torus(z[0], z[1])
    elif kind == 'hill':
        shape = occt.extrude(face(section(z[:8], z[8], -z[9])), (0, 2 * z[9], 0))
    elif kind == 'vase':
        top = [(z[2 * i], 0, z[2 * i + 1]) for i in range(4)]
        low, high = (0, 0, top[0][2]), (0, 0, top[3][2])
        edges = [bspline_edge(top), occt.line(top[3], high), occt.line(high, low), occt.line(low, top[0])]
        shape = occt.revolve(face(wire(edges)))
    elif kind == 'saddle':
        from OCP.BRepOffsetAPI import BRepOffsetAPI_ThruSections
        maker = BRepOffsetAPI_ThruSections(True, True)
        maker.CheckCompatibility(False)
        maker.AddWire(section(z[:8], z[16], 0))
        maker.AddWire(section(z[8:16], z[16], z[17]))
        shape = occt.done(maker, 'loft')
    for d in getattr(p, 'drill', []):
        shape = occt.cut(shape, occt.cylinder(d[6], d[7], d[:3], d[3:6]))
    return occt.moved(shape, p.at)


def fmt(x):
    return repr(float(x))


def vec(v):
    return '[%s]' % ', '.join(map(fmt, v))


def polyhedron(points, triangles):
    """`triangles` counter-clockwise from outside; OpenSCAD wants them the other way."""
    return 'polyhedron([%s], [%s], convexity = 10);' % (
        ', '.join(map(vec, points)), ', '.join('[%d, %d, %d]' % (t[0], t[2], t[1]) for t in triangles))


def base_scad(p, level):
    z, n = p.size, 48 * level
    kind = p.base
    if kind == 'block':
        text = 'cube(%s);' % vec(z)
    elif kind == 'pin':
        text = 'cylinder(r = %s, h = %s);' % (fmt(z[0]), fmt(z[1]))
    elif kind == 'tube':
        text = 'difference() { cylinder(r = %s, h = %s); translate([0, 0, -1]) cylinder(r = %s, h = %s); }' % (
            fmt(z[0]), fmt(z[2]), fmt(z[1]), fmt(z[2] + 2))
    elif kind == 'cone':
        text = 'cylinder(r1 = %s, r2 = %s, h = %s);' % tuple(map(fmt, z))
    elif kind == 'ball':
        pts = [(z[0] * math.cos(t), z[0] * math.sin(t)) for t in
               (math.pi * i / (n // 2) - math.pi / 2 for i in range(n // 2 + 1))]
        pts[0], pts[-1] = (0, -z[0]), (0, z[0])
        text = 'rotate_extrude() polygon([%s]);' % ', '.join(map(vec, pts))
    elif kind == 'ring':
        text = 'rotate_extrude() translate([%s, 0]) circle(%s);' % (fmt(z[0]), fmt(z[1]))
    elif kind in ('hill', 'vase'):
        net = np.array(z[:8]).reshape(4, 2)
        curve = bezier(net, np.linspace(0, 1, 24 * level + 1))[0]
        if kind == 'hill':
            pts = [*curve, (curve[-1][0], z[8]), (curve[0][0], z[8])]
            text = 'translate([0, %s, 0]) rotate([90, 0, 0]) linear_extrude(%s) polygon([%s]);' % (
                fmt(z[9]), fmt(2 * z[9]), ', '.join(map(vec, pts)))
        else:
            pts = [*curve, (0, curve[-1][1]), (0, curve[0][1])]
            text = 'rotate_extrude() polygon([%s]);' % ', '.join(map(vec, pts))
    elif kind == 'saddle':
        text = polyhedron(*saddle_mesh(z, 24 * level))
    holes = ''.join(' translate(%s) rotate([0, %s, %s]) cylinder(r = %s, h = %s);' % (
        vec(d[:3]), fmt(math.degrees(math.acos(d[5] / np.linalg.norm(d[3:6])))),
        fmt(math.degrees(math.atan2(d[4], d[3]))), fmt(d[6]), fmt(d[7])) for d in getattr(p, 'drill', []))
    if holes:
        text = 'difference() { %s%s }' % (text, holes)
    return 'translate(%s) %s' % (vec(p.at), text)


def saddle_mesh(z, n):
    length, bottom = z[17], z[16]
    t = np.linspace(0, 1, n + 1)
    c0, c1 = (bezier(np.array(c).reshape(4, 2), t)[0] for c in (z[:8], z[8:16]))
    m = n // 2
    points = []
    for j in range(m + 1):
        k = j / m
        c = (1 - k) * c0 + k * c1
        points += [(x, k * length, h) for x, h in c] + [(x, k * length, bottom) for x, _h in c]
    top = lambda i, j: j * 2 * (n + 1) + i
    low = lambda i, j: j * 2 * (n + 1) + n + 1 + i
    tris = []

    def quad(a, b, c, d):
        tris.extend([(a, b, c), (a, c, d)])
    for j in range(m):
        for i in range(n):
            quad(top(i, j), top(i + 1, j), top(i + 1, j + 1), top(i, j + 1))
            quad(low(i, j), low(i, j + 1), low(i + 1, j + 1), low(i + 1, j))
        quad(low(0, j), top(0, j), top(0, j + 1), low(0, j + 1))
        quad(low(n, j), low(n, j + 1), top(n, j + 1), top(n, j))
    for i in range(n):
        quad(low(i, 0), low(i + 1, 0), top(i + 1, 0), top(i, 0))
        quad(low(i, m), top(i, m), top(i + 1, m), low(i + 1, m))
    return points, tris


# Regions of a stamp

def regions(rows):
    found = []
    for row in rows:
        ring = ('circle', arr(*row[2:4]), float(row[4])) if row[0] == 1 else ('poly', np.array(row[2:]).reshape(-1, 2))
        if row[1]:
            found[-1][1].append(ring)
        else:
            found.append((ring, []))
    return found


def shrunk(ring, d):
    """The border of an area moved by d into the area; holes, which run the same way here, take -d."""
    if ring[0] == 'circle':
        return ('circle', ring[1], ring[2] - d)
    pts = ring[1]
    n = len(pts)
    out = []
    for i in range(n):
        a, b, c = pts[i - 1], pts[i], pts[(i + 1) % n]
        e, f = unit(b - a), unit(c - b)
        ne, nf = arr(-e[1], e[0]), arr(-f[1], f[0])
        out.append(b + d * (ne + nf) / (1 + ne @ nf))
    return ('poly', np.array(out))


def region_at(region, d):
    outer, holes = region
    return shrunk(outer, d), [shrunk(h, -d) for h in holes]


def segments(region):
    """The borders as maps s in [0, 1] to places, the outer one counter-clockwise, holes clockwise."""
    outer, holes = region
    found = []
    for k, ring in enumerate([outer, *holes]):
        hole = k > 0
        if ring[0] == 'circle':
            found.append([('circle', ring[1], ring[2], hole)])
        else:
            pts = ring[1][::-1] if hole else ring[1]
            found.append([('line', pts[i], pts[(i + 1) % len(pts)]) for i in range(len(pts))])
    return found


def along(seg, s):
    s = np.asarray(s)[:, None]
    if seg[0] == 'line':
        return (1 - s) * seg[1] + s * seg[2]
    a = (-1 if seg[3] else 1) * 2 * math.pi * s[:, 0]
    return seg[1] + seg[2] * np.stack([np.cos(a), np.sin(a)], 1)


def patches(region):
    """Maps of the unit square onto pieces of the area that fit to each other."""
    outer, holes = region
    quad = lambda a, b, c, d: lambda u, v: ((1 - u) * (1 - v) * a + u * (1 - v) * b + u * v * c + (1 - u) * v * d)

    def circle(c, r, k):
        return lambda u, v: c + r * np.hstack([np.cos((k + u) * math.pi / 2), np.sin((k + u) * math.pi / 2)])
    if not holes:
        if outer[0] == 'circle':
            c, r = outer[1], outer[2]

            def disc(u, v):
                a, b = 2 * u - 1, 2 * v - 1
                return c + r * np.hstack([a * np.sqrt(1 - b * b / 2), b * np.sqrt(1 - a * a / 2)])
            return [disc]
        p = outer[1]
        if len(p) == 4:
            return [quad(*p)]
        if len(p) == 6:
            return [quad(p[0], p[1], p[2], p[3]), quad(p[0], p[3], p[4], p[5])]
        if len(p) == 3:
            m = [(p[i] + p[(i + 1) % 3]) / 2 for i in range(3)]
            g = p.mean(axis=0)
            return [quad(p[i], m[i], g, m[i - 1]) for i in range(3)]
        raise ValueError('no way to cut this outline')
    (hole,) = holes
    if outer[0] == 'circle':
        def between(k):
            a, b = circle(outer[1], outer[2], k), circle(hole[1], hole[2], k)
            return lambda u, v: (1 - v) * a(u, v) + v * b(u, v)
        return [between(k) for k in range(4)]
    p = outer[1]
    if hole[0] == 'poly':
        q = hole[1]
        return [quad(p[i], p[(i + 1) % 4], q[(i + 1) % 4], q[i]) for i in range(4)]

    def beside(i):
        # The corners of the outline begin at the lower left, so the side i faces the angles from 225 degrees on
        arc = circle(hole[1], hole[2], i + 2.5)
        return lambda u, v: (1 - v) * ((1 - u) * p[i] + u * p[(i + 1) % 4]) + v * arc(u, v)
    return [beside(i) for i in range(4)]


def flat_mesh(region, levels, inset, n, place):
    """A closed mesh over the area between the levels z, with the borders moved in by `inset(z)`; n is a number of
    pieces or
    two, for both ways of the patches."""
    n, m = n if isinstance(n, tuple) else (n, n)
    u, v = (a.reshape(-1, 1) for a in np.meshgrid(np.linspace(0, 1, n + 1), np.linspace(0, 1, m + 1), indexing='ij'))
    index, numbers, tris2, layers = {}, [], [], []
    for k, z in enumerate(levels):
        pts = np.vstack([patch(u, v) for patch in patches(region_at(region, inset(z)))])
        if k == 0:
            for x in pts:
                key = tuple(np.round(x, 7))
                if key not in index:
                    index[key] = len(index)
                numbers.append(index[key])
            first = {}
            for at, number in enumerate(numbers):
                first.setdefault(number, at)
            pick = [first[i] for i in range(len(index))]
            for q in range(len(pts) // len(u)):
                base = q * len(u)
                for i in range(n):
                    for j in range(m):
                        a, b, c, d = (numbers[base + s * (m + 1) + t] for s, t in
                                      ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)))
                        for t in ((a, b, c), (a, c, d)):
                            if len(set(t)) == 3:
                                tris2.append(t)
        layers.append(pts[pick])
    count = len(layers[0])
    points = []
    for z, layer in zip(levels, layers):
        points += list(place(np.hstack([layer, np.full((count, 1), z)])))
    seen = set((t[i], t[(i + 1) % 3]) for t in tris2 for i in range(3))
    top = (len(levels) - 1) * count
    tris = [tuple(i + top for i in t) for t in tris2] + [(t[0], t[2], t[1]) for t in tris2]
    for a, b in seen:
        if (b, a) not in seen:
            for k in range(len(levels) - 1):
                low, high = k * count, (k + 1) * count
                tris += [(a + low, b + low, b + high), (a + low, b + high, a + high)]
    return points, tris


def mapped(surface, xyz):
    foot, out = surface.foot(xyz[:, :2])
    return foot + out * xyz[:, 2:]


def revolved_mesh(profile, centre, n, place):
    """A solid of revolution from its profile (radius, z) from its foot to its top, closed with flat discs, or with
    a point
    where the radius ends at 0."""
    m = 4 * n
    angle = np.linspace(0, 2 * math.pi, m, endpoint=False)
    pts = [(float(r), float(z)) for r, z in profile]
    top = pts[-1][1]
    pointed = pts[-1][0] < 1e-9
    if pointed:
        pts.pop()
    # The discs at both ends in rings, so that they can follow a curved face
    k = max(2, n // 2)
    all_ = [(pts[0][0] * i / k, pts[0][1]) for i in range(1, k)] + pts
    if not pointed:
        all_ += [(pts[-1][0] * i / k, pts[-1][1]) for i in range(k - 1, 0, -1)]
    rings = [np.stack([centre[0] + r * np.cos(angle), centre[1] + r * np.sin(angle), np.full(m, z)], 1) for r,
        z in all_]
    flat = np.vstack(rings + [[[centre[0], centre[1], pts[0][1]], [centre[0], centre[1], top]]])
    tris = []
    for j in range(len(rings) - 1):
        for i in range(m):
            a, b = j * m + i, j * m + (i + 1) % m
            tris += [(a, b, b + m), (a, b + m, a + m)]
    low, high = len(rings) * m, len(rings) * m + 1
    last = (len(rings) - 1) * m
    for i in range(m):
        tris += [(low, (i + 1) % m, i), (high, last + i, last + (i + 1) % m)]
    return list(place(flat)), tris


# Fitted surfaces for OpenCascade

def basis(knots, p, t):
    n = len(knots) - p - 1
    out = np.zeros((len(t), n))
    for row, x in enumerate(t):
        k = min(max(np.searchsorted(knots, x, side='right') - 1, p), n - 1)
        N = [1.0]
        left, right = [0] * (p + 1), [0] * (p + 1)
        for j in range(1, p + 1):
            left[j], right[j] = x - knots[k + 1 - j], knots[k + j] - x
            saved = 0.0
            for r in range(j):
                temp = N[r] / (right[r + 1] + left[j - r])
                N[r] = saved + right[r + 1] * temp
                saved = left[j - r] * temp
            N.append(saved)
        out[row, k - p:k + 1] = N
    return out


def clamped(a, b, intervals, p):
    knots = np.r_[[a] * p, np.linspace(a, b, intervals + 1), [b] * p]
    greville = np.array([knots[i + 1:i + p + 1].mean() for i in range(intervals + p)])
    greville[0], greville[-1] = a, b
    return knots, greville


def fitted(fn, a, b, m, c, d, n, q=P):
    """A spline surface through fn(u, v) on [a, b] x [c, d] with m x n pieces of degrees P and q."""
    from OCP.Geom import Geom_BSplineSurface
    from OCP.gp import gp_Pnt
    from OCP.TColgp import TColgp_Array2OfPnt
    from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
    ku, gu = clamped(a, b, m, P)
    kv, gv = clamped(c, d, n, q)
    u, v = (x.ravel() for x in np.meshgrid(gu, gv, indexing='ij'))
    F = fn(u, v).reshape(len(gu), len(gv), 3)
    A, B = basis(ku, P, gu), basis(kv, q, gv)
    X = np.linalg.solve(A, F.reshape(len(gu), -1)).reshape(F.shape)
    poles = np.linalg.solve(B, X.transpose(1, 0, 2).reshape(len(gv), -1)).reshape(len(gv), len(gu), 3)
    net = TColgp_Array2OfPnt(1, len(gu), 1, len(gv))
    for i in range(len(gu)):
        for j in range(len(gv)):
            net.SetValue(i + 1, j + 1, gp_Pnt(*map(float, poles[j, i])))

    def knots(k, p, count):
        values, mults = TColStd_Array1OfReal(1, count + 1), TColStd_Array1OfInteger(1, count + 1)
        for i in range(count + 1):
            values.SetValue(i + 1, float(k[p + i]))
            mults.SetValue(i + 1, p + 1 if i in (0, count) else 1)
        return values, mults
    (uk, um), (vk, vm) = knots(ku, P, m), knots(kv, q, n)
    return Geom_BSplineSurface(net, uk, vk, um, vm, P, q)


def pieces_for(length):
    return int(max(8, min(48, math.ceil(length / 0.7))))


def level_face(surface, region, z):
    """The area at the height z: a surface whose parameters are x and y themselves, trimmed by the borders."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
    from OCP.BRepLib import BRepLib
    from OCP.Geom2d import Geom2d_Circle, Geom2d_Line
    from OCP.gp import gp_Ax22d, gp_Dir2d, gp_Pnt2d
    rings = segments(region)
    pts = np.vstack([along(s, np.linspace(0, 1, 33)) for s in rings[0]])
    low, high = pts.min(axis=0), pts.max(axis=0)
    margin = 0.02 * (high - low).max()
    low, high = low - margin, high + margin
    fn = lambda x, y: mapped(surface, np.stack([x, y, np.full(len(x), z)], 1))
    skin = fitted(fn, low[0], high[0], pieces_for(high[0] - low[0]), low[1], high[1], pieces_for(high[1] - low[1]))

    def made(ring):
        maker = BRepBuilderAPI_MakeWire()
        for seg in ring:
            if seg[0] == 'line':
                a, b = seg[1], seg[2]
                length = float(np.linalg.norm(b - a))
                curve = Geom2d_Line(gp_Pnt2d(*map(float, a)), gp_Dir2d(*map(float, (b - a) / length)))
                edge = BRepBuilderAPI_MakeEdge(curve, skin, 0.0, length).Edge()
            else:
                axes = gp_Ax22d(gp_Pnt2d(*map(float, seg[1])), gp_Dir2d(1, 0), gp_Dir2d(0, -1 if seg[3] else 1))
                edge = BRepBuilderAPI_MakeEdge(Geom2d_Circle(axes, float(seg[2])), skin, 0.0, 2 * math.pi).Edge()
            maker.Add(edge)
        return maker.Wire()
    maker = BRepBuilderAPI_MakeFace(skin, made(rings[0]), True)
    for ring in rings[1:]:
        maker.Add(made(ring))
    result = maker.Face()
    BRepLib.BuildCurves3d_s(result, 1e-7)
    return result


def surface_face(skin):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
    return BRepBuilderAPI_MakeFace(skin, 1e-7).Face()


def sewn(found):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeSolid, BRepBuilderAPI_Sewing
    from OCP.BRepLib import BRepLib
    from OCP.TopAbs import TopAbs_SHELL
    sewing = BRepBuilderAPI_Sewing(1e-5)
    for f in found:
        sewing.Add(f)
    sewing.Perform()
    shells = occt.parts(sewing.SewedShape(), TopAbs_SHELL)
    if len(shells) != 1:
        raise ValueError('the faces do not sew into one shell: %d' % len(shells))
    solid = BRepBuilderAPI_MakeSolid(shells[0]).Solid()
    BRepLib.OrientClosedSolid_s(solid)
    return solid


def mapped_prism(surface, region, z0, z1, inset):
    """The area between two heights, laid around the surface; `inset(z)` moves the borders in."""
    found = [level_face(surface, region_at(region, inset(z)), z) for z in (z0, z1)]
    leaning = abs(inset(z1) - inset(z0)) > 0
    levels = [segments(region_at(region, inset(z))) for z in (z0, z1)]
    for k, ring in enumerate(levels[0]):
        for i, seg in enumerate(ring):
            def fn(s, z):
                xy = np.zeros((len(s), 2))
                for value in np.unique(z):
                    at = z == value
                    xy[at] = along(segments(region_at(region, inset(value)))[k][i], s[at])
                return mapped(surface, np.hstack([xy, z[:, None]]))
            length = np.linalg.norm(seg[2] - seg[1]) if seg[0] == 'line' else 2 * math.pi * seg[2]
            count = pieces_for(length) if seg[0] == 'line' else max(32, pieces_for(length))
            q, up = (P, 6) if leaning else (1, 1)
            found.append(surface_face(fitted(fn, 0, 1, count, z0, z1, up, q)))
    return sewn(found)


def mapped_revolved(surface, centre, profile):
    """A solid of revolution laid around the surface: `profile(t)` for t in [0, 1] gives the radii and the heights."""
    def disc(t):
        r, z = (float(a[0]) for a in profile(np.array([t])))
        return level_face(surface, (('circle', arr(*centre), r), []), z) if r > 1e-9 else None

    def fn(s, t):
        a = 2 * math.pi * s
        r, z = profile(t)
        return mapped(surface, np.stack([centre[0] + r * np.cos(a), centre[1] + r * np.sin(a), z], 1))
    count = max(32, pieces_for(2 * math.pi * float(profile(np.array([0.0]))[0][0])))
    return sewn([f for f in (disc(0.0), disc(1.0), surface_face(fitted(fn, 0, 1, count, 0, 1, 8))) if f])


def wall_of(p, low=0.0):
    """The profile of a relief from the height `low` to its top, mirrored downwards for one that is sunk."""
    _centre, radius, h = relief(p)
    s = -1 if sunk(p) else 1
    if hasattr(p, 'frustum'):
        def profile(t):
            z = low + (h - low) * np.asarray(t, dtype=float)
            return radius(z), s * z
    else:
        big = p.dome[2]
        first = math.asin((big - h + low) / big)

        def profile(t):
            a = first + (math.pi / 2 - first) * np.asarray(t, dtype=float)
            return big * np.cos(a), s * (big * np.sin(a) - big + h)
    return profile


def relief(p):
    """(centre, radius at the height z, lowest, highest) of a relief of revolution."""
    if hasattr(p, 'frustum'):
        cx, cy, a, b, h = p.frustum
        return (cx, cy), lambda z: a + (b - a) * np.asarray(z) / h, h
    cx, cy, big, h = p.dome
    deep = big - h
    return (cx, cy), lambda z: np.sqrt(big * big - (deep + np.asarray(z)) ** 2), h


# Checking that a stamp lies on its face

def samples(p, n=14):
    """Places of the flat stamp: a grid over its areas, borders included."""
    grid = np.linspace(0, 1, n + 1)
    u, v = (a.reshape(-1, 1) for a in np.meshgrid(grid, grid, indexing='ij'))
    if hasattr(p, 'areas'):
        return np.vstack([patch(u, v) for r in regions(p.areas) for patch in patches(r)])
    centre, radius, h = relief(p)
    a = float(radius(0.0))
    disc = (('circle', arr(*centre), a), [])
    return np.vstack([patch(u, v) for patch in patches(disc)])


def carried(p, surface, shape):
    """Refuses a stamp of which a place does not lie on the face of the seat."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeVertex
    from OCP.gp import gp_Pnt
    from OCP.TopAbs import TopAbs_FACE
    skin = occt.parts(shape, TopAbs_FACE)
    seat = BRepBuilderAPI_MakeVertex(gp_Pnt(*map(float, p.seat))).Vertex()
    best = min(skin, key=lambda f: occt.distance(seat, f))
    for x in surface.foot(samples(p, 24))[0]:
        if occt.distance(BRepBuilderAPI_MakeVertex(gp_Pnt(*map(float, x))).Vertex(), best) > 1e-5:
            raise Refused('the stamp does not lie on the face with all of its area')


def slope_of(p):
    return math.tan(math.radians(getattr(p, 'slope', 0.0)))


def height_of(p):
    if getattr(p, 'height', 1.0) <= 0:
        raise Refused('a height of 0 raises nothing')
    return p.height


def sunk(p):
    return getattr(p, 'relief', 'raised') == 'cut'


def tools_of(p, surface):
    """The mapped tools of an emboss, each a solid."""
    if hasattr(p, 'areas'):
        h, t = height_of(p), slope_of(p)
        z0, z1, sign = (-h, DEEP, -1) if sunk(p) else (-DEEP, h, 1)
        return [mapped_prism(surface, r, z0, z1, lambda z: sign * z * t) for r in regions(p.areas)]
    centre = relief(p)[0]
    return [mapped_revolved(surface, centre, wall_of(p, -DEEP))]


def embossed(p):
    """OpenCascade's answer for an emboss on any face, by mapped faces."""
    height_of(p) if hasattr(p, 'areas') else None
    shape = base_shape(p)
    surface = base_surface(p)
    surface_check(p, surface)
    carried(p, surface, shape)
    apply = occt.cut if sunk(p) else occt.join
    for tool in tools_of(p, surface):
        shape = apply(shape, tool)
    if p.base == 'vase':
        # OpenCascade adds up the moments of a trimmed surface of revolution wrongly (they are not 0 where symmetry says
        # so); as a spline surface, which is the same surface, it does it right
        from OCP.BRepBuilderAPI import BRepBuilderAPI_NurbsConvert
        shape = BRepBuilderAPI_NurbsConvert(shape, True).Shape()
    return shape


# OpenSCAD

def tool_scad(p, surface, level, n1, z_parts):
    place = lambda xyz: mapped(surface, xyz)
    n = tuple(k * level for k in n1) if isinstance(n1, tuple) else n1 * level
    if hasattr(p, 'areas'):
        h, t = height_of(p), slope_of(p)
        z0, z1, sign = (-h, ROOT, -1) if sunk(p) else (-ROOT, h, 1)
        nz = z_parts * level
        levels = np.linspace(z0, z1, nz + 1)
        return [polyhedron(*flat_mesh(r, levels, lambda z: sign * z * t, n, place)) for r in regions(p.areas)]
    wall = wall_of(p)
    profile = list(zip(*wall(np.linspace(0, 1, 12 * level + 1))))
    profile = [(profile[0][0], ROOT if sunk(p) else -ROOT), *profile]
    return [polyhedron(*revolved_mesh(profile, relief(p)[0], n, place))]


def by_level(texts):
    """One text for each fineness: $fn is 48, 96 or 192, anything else is the first."""
    return ' else '.join('if ($fn == %d) { %s }' % (48 * k, t) for k, t in ((4, texts[2]), (2, texts[1]))) \
        + ' else { %s }' % texts[0]


def emboss_scad(p, n1, z_parts):
    surface = base_surface(p)
    texts = []
    for level in (1, 2, 4):
        tools = tool_scad(p, surface, level, n1, z_parts)
        body = base_scad(p, level)
        if sunk(p):
            texts.append('difference() { %s %s }' % (body, ' '.join(tools)))
        else:
            texts.append('union() { %s %s }' % (body, ' '.join(tools)))
    return by_level(texts)


class Names:
    def __init__(self, given):
        self.__dict__.update(given)


def emboss_case(name, why, given, formula=None, occt_=None, n1=6, z_parts=None, **more):
    given.setdefault('at', [0, 0, 0])
    given.setdefault('dir', [0.0, 0.0, 1.0])
    given.setdefault('relief', 'raised')
    refused = more.get('refused', False)
    if z_parts is None:
        z_parts = 3 if given.get('slope') else 1
    build = occt_ or embossed
    if refused:
        return Case(name, why, given, occt=build, **more)
    if 'no_scad' in more:
        return Case(name, why, given, occt=build, formula=formula, **more)
    return Case(name, why, given, occt=build, scad=lambda: emboss_scad(Names(given), n1, z_parts), formula=formula,
                **more)


# Flat stamps laid around without a body, for `wrap`

def wrapped(p):
    """OpenCascade's answer for a wrap: the flat body laid around the face."""
    surface = base_surface(p)
    surface_check(p, surface)
    found = []
    if hasattr(p, 'areas'):
        z0, z1 = p.z
        found = [mapped_prism(surface, r, z0, z1, lambda z: 0.0) for r in regions(p.areas)]
    else:
        found = [mapped_revolved(surface, relief(p)[0], wall_of(p))]
    return found[0] if len(found) == 1 else occt.compound(found)


def surface_check(p, surface):
    """Refuses what the surface cannot carry: more than once around, over a tip or an end, folded."""
    xy = samples(p)
    if isinstance(surface, Round):
        around = surface.way(xy) @ arr(-math.sin(surface.angle), math.cos(surface.angle), 0)
        if np.abs(around).max() > math.pi * surface.r:
            raise Refused('longer than once around')
        deep = getattr(p, 'z', [0, 0])[0]
        if surface.side > 0 and deep <= -surface.r:
            raise Refused('it reaches beyond the axis')
    if isinstance(surface, Cone):
        surface.unrolled(xy)
    if isinstance(surface, Curved) and p.base in ('hill', 'vase', 'saddle'):
        g = np.array([[surface.ru @ surface.ru, surface.ru @ surface.rv],
                      [surface.ru @ surface.rv, surface.rv @ surface.rv]])
        w = surface.way(xy)
        speed = np.linalg.solve(g, np.stack([w @ surface.ru, w @ surface.rv])).T
        start = np.hstack([np.tile(surface.uv, (len(xy), 1)), speed])
        with np.errstate(all='ignore'):
            end = surface.follow(start, 256)
        u, v = end[:, 0], end[:, 1]
        if not ((u > -0.101) & (u < 1.101)).all() or (p.base != 'vase' and not ((v > -0.101) & (v < 1.101)).all()):
            raise Refused('it reaches beyond the end of the surface')


def wrap_scad(p, n1):
    surface = base_surface(p)
    place = lambda xyz: mapped(surface, xyz)
    texts = []
    for level in (1, 2, 4):
        n = tuple(k * level for k in n1) if isinstance(n1, tuple) else n1 * level
        if hasattr(p, 'areas'):
            flat = type(surface) is Flat
            n = 1 if flat and all(row[0] == 0 for row in p.areas) else n
            levels = np.linspace(p.z[0], p.z[1], 2 if flat else level + 1)
            found = [polyhedron(*flat_mesh(r, levels, lambda z: 0.0, n, place)) for r in regions(p.areas)]
        else:
            profile = list(zip(*wall_of(p)(np.linspace(0, 1, 12 * level + 1))))
            found = [polyhedron(*revolved_mesh(profile, relief(p)[0], n if isinstance(n, int) else n[0], place))]
        texts.append(' '.join(found))
    return by_level(texts)


def wrap_case(name, why, given, formula=None, n1=8, **more):
    given.setdefault('at', [0, 0, 0])
    given.setdefault('dir', [0.0, 0.0, 1.0])
    if more.get('refused'):
        return Case(name, why, given, occt=wrapped, **more)
    if 'no_scad' not in more:
        more['scad'] = lambda: wrap_scad(Names(given), n1)
    return Case(name, why, given, occt=wrapped, formula=formula, **more)


# Formulas

def shoelace(pts):
    x, y = pts[:, 0], pts[:, 1]
    return 0.5 * float(np.sum(x * np.roll(y, -1) - np.roll(x, -1) * y))


def area_at(rows, d):
    total = 0.0
    for r in regions(rows):
        outer, holes = region_at(r, d)
        each = lambda ring: math.pi * ring[2] ** 2 if ring[0] == 'circle' else abs(shoelace(ring[1]))
        total += each(outer) - sum(map(each, holes))
    return total


def simpson(f, a, b, n=64):
    h = (b - a) / n
    return h / 3 * sum((1 if i in (0, n) else 2 + 2 * (i % 2)) * f(a + h * i) for i in range(n + 1))


def quadrature(region, f, n=40):
    """The integral of f(x, y) over an area, by Gauss on its patches."""
    x, w = np.polynomial.legendre.leggauss(n)
    x, w = (x + 1) / 2, w / 2
    u, v = (a.reshape(-1, 1) for a in np.meshgrid(x, x, indexing='ij'))
    weights = np.outer(w, w).ravel()
    total = 0.0
    for patch in patches(region):
        h = 1e-6
        du = (patch(u + h, v) - patch(u - h, v)) / (2 * h)
        dv = (patch(u, v + h) - patch(u, v - h)) / (2 * h)
        jac = du[:, 0] * dv[:, 1] - du[:, 1] * dv[:, 0]
        total += float(np.sum(weights * jac * f(patch(u, v))))
    return total

def rect(x0, y0, x1, y1, hole=0):
    return [0, hole, x0, y0, x1, y0, x1, y1, x0, y1]


def disc(x, y, r, hole=0):
    return [1, hole, x, y, r]


# Volumes by hand: the map stretches areas by a factor that is known on these surfaces

def plain(p):
    """The volume of the body before."""
    z, kind = p.size, p.base
    if kind == 'block':
        return z[0] * z[1] * z[2]
    if kind == 'pin':
        return math.pi * z[0] ** 2 * z[1]
    if kind == 'tube':
        return math.pi * (z[0] ** 2 - z[1] ** 2) * z[2]
    if kind == 'cone':
        return math.pi * z[2] / 3 * (z[0] ** 2 + z[0] * z[1] + z[1] ** 2)
    if kind == 'ball':
        return 4 / 3 * math.pi * z[0] ** 3
    if kind == 'ring':
        return 2 * math.pi ** 2 * z[0] * z[1] ** 2
    raise ValueError(kind)


def slab(p, surface, z):
    """The area at the height z beside the face, as a function of the height: the integral over the flat stamp of
    the factor
    by which the map stretches there."""
    rows, t = p.areas, slope_of(p)
    inset = z * t if not sunk(p) else -z * t
    total = 0.0
    for r in regions(rows):
        outer, holes = region_at(r, inset)

        def f(xy, outer=outer):
            if isinstance(surface, Round):
                return np.full(len(xy), 1 + surface.side * z / surface.r)
            if isinstance(surface, Ball):
                a = np.linalg.norm(surface.way(xy), axis=1) / surface.r
                return np.sinc(a / math.pi) * (1 + z / surface.r) ** 2
            if isinstance(surface, Cone):
                rho = surface.unrolled(xy)[0]
                return 1 + z / (math.tan(surface.half) * rho)
            return np.ones(len(xy))
        if outer[0] == 'circle' and not holes:
            # in polar coordinates, which are exact for a disc
            x, w = np.polynomial.legendre.leggauss(40)
            r_ = (x + 1) / 2 * outer[2]
            a = 2 * math.pi * np.arange(128) / 128
            xy = outer[1] + np.stack([np.outer(r_, np.cos(a)), np.outer(r_, np.sin(a))], 2).reshape(-1, 2)
            total += float(np.sum(f(xy) * np.repeat(w / 2 * outer[2] * r_ * 2 * math.pi / 128, 128)))
        elif not holes:
            total += quadrature((outer, []), f)
        else:
            total += quadrature((outer, []), f) - sum(quadrature((h, []), f) for h in holes)
    return total


def grown(p, surface):
    """The volume that a stamp of areas adds (negative: takes away)."""
    s = -1 if sunk(p) else 1
    return s * simpson(lambda d: slab(p, surface, s * d), 0, p.height, 16)


def by_hand(counts=None):
    """A formula for the volume on a plane, cylinder, cone or ball."""
    def formula(p):
        return dict(counts or {}, volume=plain(p) + grown(p, base_surface(p)))
    return formula


def volume_of(p):
    """The volume of a wrapped body on a plane, cylinder, cone or ball."""
    surface = base_surface(p)
    if hasattr(p, 'areas'):
        flat = Names(dict(vars(p), slope=0.0, relief='raised'))
        return simpson(lambda z: slab(flat, surface, z), p.z[0], p.z[1], 4)
    _centre, radius, h = relief(p)
    if isinstance(surface, Round):
        return simpson(lambda z: math.pi * float(radius(z)) ** 2 * (1 + surface.side * z / surface.r), 0, h, 64)
    raise ValueError('no formula')
