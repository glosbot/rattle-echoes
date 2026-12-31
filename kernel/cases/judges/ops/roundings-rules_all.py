# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Round all: every outer edge and corner is rounded with the radius r, as if a ball had rolled inside the body.

Every case has `turn` = [ax, ay, az, degrees] and `at` = [x, y, z]: the body as described here is turned about the axis
(ax, ay, az) through the origin, then moved by `at`. `r` is the radius. Inner edges stay sharp. The word `kind` says
which body it is:

block: 0 <= x <= w, 0 <= y <= d, 0 <= z <= h. With h = 2r (thickness_exact) the result has two flat faces, four half
  cylinders and four ball pieces; for OpenCascade it is joined from a slab, half cylinders and quarter turns.
prism: the convex polygon `outline` in (x, z), along y from 0 to l.
tetrahedron: the regular one of edge `edge` with the corners (0, 0, 0), (edge, 0, 0), (edge/2, edge*sqrt(3)/2, 0),
  (edge/2, edge*sqrt(3)/6, edge*sqrt(2/3)).
pyramid: a regular pyramid with `sides` corners at the distance `radius` from the z axis in the plane z = 0, the first
  on the x axis, and its tip at (0, 0, h).
octahedron: the corners (+-a, 0, 0), (0, +-a, 0), (0, 0, +-a).
cylinder: radius `radius`, 0 <= z <= h. cone: radius `radius` at z = 0, tip (0, 0, h). frustum: radius `radius` at
  z = 0, `top` at z = h. halfball: radius `radius`, z >= 0.
half: a half cylinder lying along y, 0 <= y <= l: x^2 + z^2 <= radius^2, z >= 0.
quarter: the same with x >= 0 and z >= 0.
slanted: the cylinder x^2 + y^2 <= radius^2 from z = 0 up to the plane z = h + slope*x.
lprism: the outline `outline` in (x, z) (an L with one inner corner) along y from 0 to l. At the two ends of the inner
  edge the rounded edges meet in a sharp mitre (three sharp edges are left: the inner one and the two mitres).
pinplate: a plate |x|, |y| <= pw/2, 0 <= z <= th with a pin of radius `radius`, height h, about the z axis on it.
holeblock: the block 0 <= x <= w, 0 <= y <= d, 0 <= z <= h with a round hole of radius `hole` along z at (hx, hy).

OpenCascade: BRepFilletAPI on all outer edges. The cone, which has no edge at its tip, and the polytopes: the offset by
r of the body whose faces are moved in by r (at a tip of four and more faces BRepFilletAPI does not give the shape
that a rolling ball leaves). The slanted cylinder likewise. OpenSCAD: a polyhedron with its corners on the surface. Formulas: Steiner, V = V' + S' r + M' r^2 + 4/3 pi r^3 for the body moved in by r, or Pappus.
"""
import math
from math import pi

import numpy as np

from judge import Case
from occt import box, cut, cylinder, edges, fillet, join, near
import occt
from ops.roundings_rules_help import (AREA, ARM, CORR, Outline, plain, rounded, place, scad_place, offset_ring,
                                      scad_fn_rings, rounded_prism_rings, rounded_prism_volume, along_y, solid_of,
                                      turned_body, scad_turned)

try:
    from OCP.BRepOffsetAPI import BRepOffsetAPI_MakeOffsetShape
except ImportError:
    pass


def case(name, why, shape, scad, formula, kind, turn=(0, 0, 1, 0), at=(0, 0, 0), no_scad=None, **given):
    given = dict(kind=kind, **given, turn=list(turn), at=list(at))
    p = type('P', (), given)
    return Case(name, why, given, occt=lambda p: place(shape(p), p), scad=scad and scad_place(scad(p)),
                no_scad=no_scad, formula=formula)


def all_rounded(body, r):
    return fillet(body, r, edges(body))


def answer(volume, faces, edges_=0):
    return {'volume': volume, 'bodies': 1, 'faces': faces, 'edges': edges_}


# ---- prisms over convex outlines ----

def prism_rings(boundary, r, l, n):
    """`boundary`: points of the shrunk cross-section (x, z), each with its outward normal. The section at the distance
    y from an end is that of the shrunk body widened by r sin(t), where y = r (1 - cos t)."""
    steps = [(r * math.sin(pi / 2 * i / n), r * (1 - math.cos(pi / 2 * i / n))) for i in range(n + 1)]
    ring = lambda rho, y: [(x + rho * nx, y, z + rho * nz) for (x, z), (nx, nz) in boundary]
    return [ring(*s) for s in steps] + [ring(rho, l - y) for rho, y in steps[::-1]], False


def turn_normals(point, a, b, n):
    """A corner: the normals from the angle a to the angle b."""
    return [(point, (math.cos(a + (b - a) * i / n), math.sin(a + (b - a) * i / n))) for i in range(n + 1)]


def polygon_boundary(pts, n):
    """The shrunk convex polygon (counterclockwise) with its corner normals."""
    out, k = [], len(pts)
    for i in range(k):
        a, p, b = pts[i - 1], pts[i], pts[(i + 1) % k]
        n1 = math.atan2(-(p[0] - a[0]), p[1] - a[1])
        n2 = math.atan2(-(b[0] - p[0]), b[1] - p[1])
        out += turn_normals(p, n1, n1 + (n2 - n1) % (2 * pi), n)
    return out


def steiner_prism(area, around, r, l):
    """A convex cross-section of this area and perimeter after shrinking, the whole length l."""
    h = l - 2 * r
    return area * h + r * (2 * area + around * h) + r * r * (pi * h + pi * around / 2) + 4 / 3 * pi * r ** 3


def block_body(p):
    return all_rounded(box((p.w, p.d, p.h)), p.r)


def block_case(name, why, no_scad=None, **given):
    w, h, d, r = given['w'], given['h'], given['d'], given['r']
    return case(name, why, block_body, no_scad=no_scad,
                scad=None if no_scad else lambda p: box_rings(w, d, h, r),
                formula=lambda p: answer(steiner_prism((p.w - 2 * p.r) * (p.h - 2 * p.r), 2 * (p.w + p.h - 4 * p.r),
                                                      p.r, p.d), 26), kind='block', **given)


def prism_case(name, why, **given):
    def shrunk(p):
        return offset_ring(p.outline, p.r)

    def formula(p):
        q = shrunk(p)
        area = sum(q[i - 1][0] * q[i][1] - q[i][0] * q[i - 1][1] for i in range(len(q))) / 2
        around = sum(math.dist(q[i - 1], q[i]) for i in range(len(q)))
        k = len(q)
        return answer(steiner_prism(area, around, p.r, p.l), (k + 2) + 3 * k + 2 * k)

    def shape(p):
        return all_rounded(along_y(plain(p.outline), 0, p.l), p.r)

    def scad(p):
        return scad_fn_rings(lambda n: prism_rings(polygon_boundary(shrunk(p), n), p.r, p.l, n))
    return case(name, why, shape, scad, formula, 'prism', **given)


# ---- polytopes ----

def poly_of(p):
    """Corners and faces (counterclockwise from outside) of the sharp body."""
    if p.kind == 'tetrahedron':
        e = p.edge
        v = [(0, 0, 0), (e, 0, 0), (e / 2, e * math.sqrt(3) / 2, 0), (e / 2, e * math.sqrt(3) / 6, e * math.sqrt(2 / 3))]
        return v, [[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]]
    if p.kind == 'pyramid':
        k = p.sides
        v = [(p.radius * math.cos(2 * pi * i / k), p.radius * math.sin(2 * pi * i / k), 0) for i in range(k)]
        return v + [(0, 0, p.h)], [list(range(k))[::-1]] + [[i, (i + 1) % k, k] for i in range(k)]
    a = p.a
    v = [(a, 0, 0), (-a, 0, 0), (0, a, 0), (0, -a, 0), (0, 0, a), (0, 0, -a)]
    faces = []
    for x in (0, 1):
        for y in (2, 3):
            for z in (4, 5):
                face = [x, y, z]
                if ((x == 1) + (y == 3) + (z == 5)) % 2:
                    face = [x, z, y]
                faces.append(face)
    return v, faces


def normal(v, f):
    n = np.cross(np.subtract(v[f[1]], v[f[0]]), np.subtract(v[f[2]], v[f[0]]))
    return n / np.linalg.norm(n)


def shrunk_poly(p):
    """The corners after all faces are moved inwards by r."""
    v, faces = poly_of(p)
    out = []
    for i in range(len(v)):
        here = [f for f in faces if i in f]
        a = np.array([normal(v, f) for f in here])
        b = np.array([normal(v, f) @ np.array(v[f[0]]) - p.r for f in here])
        q = np.linalg.lstsq(a, b, rcond=None)[0]
        assert np.abs(a @ q - b).max() < 1e-9, 'the faces of a corner do not meet in one point'
        out.append(tuple(float(c) for c in q))
    return out, faces


def poly_volume(p):
    v, faces = shrunk_poly(p)
    pts = np.array(v)
    volume = sum(pts[f[0]] @ np.cross(pts[f[k]], pts[f[k + 1]]) for f in faces for k in range(1, len(f) - 1)) / 6
    area = sum(np.linalg.norm(np.cross(pts[f[k]] - pts[f[0]], pts[f[k + 1]] - pts[f[0]]))
               for f in faces for k in range(1, len(f) - 1)) / 2
    lines = {}
    for f in faces:
        for i in range(len(f)):
            lines.setdefault(frozenset((f[i - 1], f[i])), []).append(normal(v, f))
    mean = sum(np.linalg.norm(pts[list(e)[0]] - pts[list(e)[1]]) * math.acos(float(np.clip(n[0] @ n[1], -1, 1)))
               for e, n in lines.items()) / 2
    return answer(float(volume + area * p.r + mean * p.r ** 2 + 4 / 3 * pi * p.r ** 3),
                  len(faces) + len(lines) + len(v))


def poly_shape(p):
    """The offset by r of the body whose faces are moved in by r."""
    maker = BRepOffsetAPI_MakeOffsetShape()
    maker.PerformByJoin(solid_of_faces(*shrunk_poly(p)), p.r, 1e-7)
    return maker.Shape()


def solid_of_faces(v, faces):
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon, BRepBuilderAPI_MakeSolid,
                                    BRepBuilderAPI_Sewing)
    from OCP.gp import gp_Pnt
    from OCP.TopoDS import TopoDS
    sewing = BRepBuilderAPI_Sewing(1e-7)
    for f in faces:
        maker = BRepBuilderAPI_MakePolygon()
        for i in f:
            maker.Add(gp_Pnt(*map(float, v[i])))
        maker.Close()
        sewing.Add(BRepBuilderAPI_MakeFace(maker.Wire(), True).Face())
    sewing.Perform()
    return BRepBuilderAPI_MakeSolid(TopoDS.Shell_s(sewing.SewedShape())).Solid()


def poly_skin(p, n):
    """The skin of the shrunk polytope widened by r: flat faces, a strip of a cylinder along each edge and a patch of
    a ball at each corner, its directions taken evenly between the normals of the faces there."""
    v, faces = shrunk_poly(p)
    normals = [normal(v, f) for f in faces]
    points, index, out = [], {}, []

    def number(i, d):
        d = d / np.linalg.norm(d)
        q = tuple(round(float(c), 8) for c in np.array(v[i]) + p.r * d)
        if q not in index:
            index[q] = len(points)
            points.append(q)
        return index[q]
    for f, face in enumerate(faces):
        out.append([number(i, normals[f]) for i in face])
    lines = {}
    for f, face in enumerate(faces):
        for k in range(len(face)):
            lines[face[k - 1], face[k]] = f
    for (i, j), f in lines.items():
        if i < j:
            g = lines[j, i]
            arc = [normals[f] * (n - s) + normals[g] * s for s in range(n + 1)]
            out += [[number(i, arc[s]), number(j, arc[s]), number(j, arc[s + 1]), number(i, arc[s + 1])]
                    for s in range(n)]
    for i in range(len(v)):
        here = [f for f, face in enumerate(faces) if i in face]
        order = [here[0]]                   # the faces around the corner, one after the other
        while len(order) < len(here):
            f = order[-1]
            before = faces[f][faces[f].index(i) - 1]
            order.append(lines[i, before])
        middle = sum(normals[f] for f in order)
        middle = middle / np.linalg.norm(middle)
        for k in range(len(order)):
            a, b = normals[order[k - 1]], normals[order[k]]
            at = lambda s, t: number(i, middle * (n - s - t) + a * s + b * t)
            for s in range(n):
                for t in range(n - s):
                    out.append([at(s, t), at(s + 1, t), at(s, t + 1)])
                    if t < n - s - 1:
                        out.append([at(s + 1, t), at(s + 1, t + 1), at(s, t + 1)])
    # Each face the right way round, and then all clockwise seen from outside.
    centre = np.mean(np.array(v), axis=0)
    clean = []
    for face in out:
        face = [q for k, q in enumerate(face) if q != face[k - 1]]
        if len(set(face)) < 3:
            continue
        pts = np.array([points[q] for q in face])
        area = sum(np.cross(pts[k] - pts[0], pts[k + 1] - pts[0]) for k in range(1, len(face) - 1))
        clean.append(face[::-1] if area @ (pts.mean(axis=0) - centre) > 0 else face)
    return 'polyhedron(points = %s, faces = %s, convexity = 8);' % (
        '[%s]' % ', '.join('[%r, %r, %r]' % q for q in points), clean)


def poly_scad(p):
    return 'if ($fn == 48) %s else if ($fn == 96) %s else %s' % tuple(poly_skin(p, n) for n in (8, 16, 32))


def poly_case(name, why, kind, **given):
    return case(name, why, poly_shape, poly_scad, poly_volume, kind, **given)


# ---- turned bodies ----

def turned_volume(out):
    return 2 * pi * out.moments()[1]


def revolved_case(name, why, kind, outline, sharp, faces, **given):
    """`outline(p)` is the rounded half section in (radius, z), `sharp(p)` the section before rounding."""
    def shape(p):
        body = turned_body(plain(sharp(p)))
        return all_rounded_rims(body, p)
    return case(name, why, shape, lambda p: scad_turned(outline(p)),
                lambda p: answer(turned_volume(outline(p)), faces), kind, **given)


def all_rounded_rims(body, p):
    """Every edge of a turned body that is a whole circle or an arc; seams are left out."""
    from OCP.BRepAdaptor import BRepAdaptor_Curve
    from OCP.GeomAbs import GeomAbs_Circle
    return fillet(body, p.r, [e for e in edges(body) if BRepAdaptor_Curve(e).GetType() == GeomAbs_Circle
                              and abs(BRepAdaptor_Curve(e).Circle().Axis().Direction().Z()) > 0.99])


def cyl_sharp(p):
    return [(0, 0), (p.radius, 0), (p.radius, p.h), (0, p.h)]


def cyl_outline(p):
    return rounded(cyl_sharp(p), {1: p.r, 2: p.r})


def frustum_sharp(p):
    return [(0, 0), (p.radius, 0), (p.top, p.h), (0, p.h)]


def frustum_outline(p):
    return rounded(frustum_sharp(p), {1: p.r, 2: p.r})


def cone_outline(p):
    half = math.atan2(p.radius, p.h)                    # half the angle at the tip
    base = rounded([(0, 0), (p.radius, 0), (0, p.h)], {1: p.r})
    c = p.h - p.r / math.sin(half)                      # the centre of the ball in the tip
    touch = (p.r * math.cos(half), c + p.r * math.sin(half))
    out = Outline((0, 0))
    for kind, to, *more in base.segs[:2]:
        if kind == 'L':
            out.line(to)
        else:
            out.arc(more[0], to, more[1])
    return out.line(touch).arc((0, c), (0, c + p.r), True)


def cone_shape(p):
    """The offset by r of the cone whose faces are moved in by r."""
    half = math.atan2(p.radius, p.h)
    tip = p.h - p.r / math.sin(half)
    base = p.r
    low = (tip - base) * math.tan(half)
    maker = BRepOffsetAPI_MakeOffsetShape()
    maker.PerformByJoin(occt.cone(low, 0, tip - base, (0, 0, base)), p.r, 1e-7)
    return maker.Shape()


def halfball_outline(p):
    x = math.sqrt((p.radius - p.r) ** 2 - p.r ** 2)
    on = (x * p.radius / (p.radius - p.r), p.r * p.radius / (p.radius - p.r))
    return Outline((0, 0)).line((x, 0)).arc((x, p.r), on, True).arc((0, 0), (0, p.radius), True)


def halfball_shape(p):
    out = Outline((0, 0)).line((p.radius, 0)).arc((0, 0), (0, p.radius), True)
    return all_rounded_rims(turned_body(out), p)


# ---- half and quarter cylinder ----

def segment_outline(p, quarter):
    """The shrunk cross-section: x^2 + z^2 <= a^2, z >= r (and x >= r)."""
    a, r = p.radius - p.r, p.r
    low = math.asin(r / a)
    reach = a * math.cos(low)
    if quarter:
        out = Outline((r, r)).line((reach, r))
        return out.arc((0, 0), (r, reach), True), low, pi / 2 - low
    out = Outline((-reach, r)).line((reach, r))
    return out.arc((0, 0), (-reach, r), True), low, pi - low


def segment_boundary(p, quarter, n):
    """The shrunk section with its normals: the flat sides, the arc with its own normals and the turns in between."""
    a, r = p.radius - p.r, p.r
    _out, low, high = segment_outline(p, quarter)
    at = lambda t: (a * math.cos(t), a * math.sin(t))
    reach = a * math.cos(low)
    arc = [(at(low + (high - low) * i / (2 * n)), (math.cos(low + (high - low) * i / (2 * n)),
                                                   math.sin(low + (high - low) * i / (2 * n))))
           for i in range(1, 2 * n)]
    if quarter:
        return (turn_normals((r, r), pi, 1.5 * pi, n) + turn_normals((reach, r), -pi / 2, low, n) + arc +
                turn_normals((r, reach), high, pi, n))
    return (turn_normals((-reach, r), high, 1.5 * pi, n) + turn_normals((reach, r), -pi / 2, low, n) + arc)


def segment_volume(p, quarter):
    out, low, high = segment_outline(p, quarter)
    area = out.moments()[0]
    a, r = p.radius - p.r, p.r
    reach = a * math.cos(low)
    flat = 2 * (reach - r) if quarter else 2 * reach
    return answer(steiner_prism(area, a * (high - low) + flat, r, p.l),
                  5 + 9 + 6 if quarter else 4 + 6 + 4)


def segment_shape(p, quarter):
    if quarter:
        out = Outline((0, 0)).line((p.radius, 0)).arc((0, 0), (0, p.radius), True)
    else:
        out = Outline((-p.radius, 0)).line((p.radius, 0)).arc((0, 0), (-p.radius, 0), True)
    body = occt.extrude(out.face(lambda u, v: (u, 0, v)), (0, p.l, 0))
    return all_rounded(body, p.r)


def segment_case(name, why, quarter, **given):
    return case(name, why, lambda p: segment_shape(p, quarter),
                lambda p: scad_fn_rings(lambda n: prism_rings(segment_boundary(p, quarter, n), p.r, p.l, n)),
                lambda p: segment_volume(p, quarter), 'quarter' if quarter else 'half', **given)


# ---- the slanted cylinder ----

def slanted_rings(p, n):
    """The skin of the shrunk body widened by r: bottom rim, side, and the rim at the slanted plane."""
    r, rho, k = p.r, p.radius - p.r, p.slope
    m = math.hypot(1, k)
    top = p.h - r * m
    around = [2 * pi * i / (4 * n) for i in range(4 * n)]
    rings = []
    for i in range(n + 1):
        t = pi / 2 * i / n
        rings.append([((rho + r * math.sin(t)) * math.cos(f), (rho + r * math.sin(t)) * math.sin(f),
                       r - r * math.cos(t)) for f in around])
    end = np.array([-k, 0, 1]) / m
    for i in range(n + 1):
        ring = []
        for f in around:
            start = np.array([math.cos(f), math.sin(f), 0])
            whole = math.acos(float(start @ end))
            v = (math.sin((1 - i / n) * whole) * start + math.sin(i / n * whole) * end) / math.sin(whole)
            q = np.array([rho * math.cos(f), rho * math.sin(f), top + k * rho * math.cos(f)])
            ring.append(tuple(float(c) for c in q + r * v))
        rings.append(ring)
    return rings, False


def slanted_volume(p):
    r, rho, k = p.r, p.radius - p.r, p.slope
    m = math.hypot(1, k)
    top = p.h - r * m
    height = top - r                                    # of the shrunk body, on the axis
    volume = pi * rho * rho * height
    area = pi * rho * rho * (1 + m) + 2 * pi * rho * height
    steps = 2000
    around = [2 * pi * i / steps for i in range(steps)]
    rim = sum(math.acos(-k * math.cos(f) / m) * rho * math.hypot(1, k * math.sin(f)) for f in around) * 2 * pi / steps
    mean = (pi / 2 * 2 * pi * rho + rim) / 2 + pi * height
    return answer(volume + area * r + mean * r * r + 4 / 3 * pi * r ** 3, 5)


def slanted_shape(p):
    """The offset by r of the shrunk body. BRepFilletAPI is 0.1 mm3 off along the ellipse, as formula and OpenSCAD
    show, so it is not used here."""
    r, rho = p.r, p.radius - p.r
    top = p.h - r * math.hypot(1, p.slope)
    reach = top + abs(p.slope) * rho + 5
    body = cylinder(rho, reach - r, (0, 0, r))
    big = 3 * p.radius
    corners = ((-big, -big), (big, -big), (big, big), (-big, big))
    above = solid_of([[(x, y, top + p.slope * x) for x, y in corners],
                      [(x, y, top + p.slope * x + 4 * big) for x, y in corners]])
    maker = BRepOffsetAPI_MakeOffsetShape()
    maker.PerformByJoin(cut(body, above), r, 1e-7)
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeSolid
    from OCP.TopoDS import TopoDS
    return BRepBuilderAPI_MakeSolid(TopoDS.Shell_s(maker.Shape())).Solid()


# ---- L prism, pin, hole ----

def l_shape(p):
    x, z = p.outline[3]
    body = along_y(plain(p.outline), 0, p.l)
    return fillet(body, p.r, edges(body, lambda a, b, c: not (near(a, x) and near(c, z))))


def box_volume(w, d, h, r):
    a, b, c = w - 2 * r, d - 2 * r, h - 2 * r
    return a * b * c + 2 * r * (a * b + b * c + c * a) + pi * r * r * (a + b + c) + 4 / 3 * pi * r ** 3


def box_rings(w, d, h, r):
    return scad_fn_rings(lambda n: rounded_prism_rings([(0, 0), (w, 0), (w, h), (0, h)], r, d, n))


def pinplate_shape(p):
    body = join(box((p.pw, p.pw, p.th), (-p.pw / 2, -p.pw / 2, 0)), cylinder(p.radius, p.h, (0, 0, p.th)))
    foot = lambda x, y, z: near(z, p.th) and near(math.hypot(x, y), p.radius, 1e-4)
    seam = lambda x, y, z: near(math.hypot(x, y), p.radius, 1e-4) and near(z, p.th + p.h / 2)
    return fillet(body, p.r, edges(body, lambda x, y, z: not foot(x, y, z) and not seam(x, y, z)))


def pinplate_scad(p):
    low = p.th - 0.02
    out = Outline((0, low)).line((p.radius, low)).line((p.radius, p.th + p.h - p.r))
    out.arc((p.radius - p.r, p.th + p.h - p.r), (p.radius - p.r, p.th + p.h), True).line((0, p.th + p.h))
    return 'union() {\ntranslate([-pw / 2, -pw / 2, 0]) %s\n%s\n}' % (box_rings(p.pw, p.pw, p.th, p.r),
                                                                    scad_turned(out))


def hole_shape(p):
    body = cut(box((p.w, p.d, p.h)), cylinder(p.hole, p.h + 2, (p.hx, p.hy, -1)))
    seam = lambda x, y, z: near(math.hypot(x - p.hx, y - p.hy), p.hole, 1e-4) and near(z, p.h / 2)
    return fillet(body, p.r, edges(body, lambda x, y, z: not seam(x, y, z)))


def hole_scad(p):
    a, r, h = p.hole, p.r, p.h
    tool = Outline((0, -1)).line((a + r, -1)).line((a + r, 0)).arc((a + r, r), (a, r), False).line((a, h - r))
    tool.arc((a + r, h - r), (a + r, h), False).line((a + r, h + 1)).line((0, h + 1))
    return 'difference() {\n%s\n%s\n}' % (box_rings(p.w, p.d, p.h, p.r), scad_turned(tool, centre=(p.hx, p.hy)))


def hole_volume(p):
    rim = 2 * pi * (p.hole + ARM * p.r) * AREA * p.r ** 2
    return answer(box_volume(p.w, p.d, p.h, p.r) - pi * p.hole ** 2 * p.h - 2 * rim, 29)


# ---- refused ----

def flat_block(p):
    return all_rounded(box((p.w, p.d, p.h)), p.r)


def apex(length, a, b):
    """The third corner of a triangle over (0, 0) - (length, 0) with the angles a and b there."""
    x = length * math.tan(math.radians(b)) / (math.tan(math.radians(a)) + math.tan(math.radians(b)))
    return [x, x * math.tan(math.radians(a))]


HEXAGON = [[12 * math.cos(pi / 3 * i), 12 * math.sin(pi / 3 * i)] for i in range(6)]
L_OUTLINE = [[0, 0], [30, 0], [30, 10], [12, 10], [12, 24], [0, 24]]


# ---- the block that the ball just fits ----

def pill_shape(p):
    """The same body joined from the slab, half cylinders along its four sides and quarter turns at the corners:
    BRepFilletAPI does not finish when no flat side face is left."""
    r, a, b = p.r, p.w - 2 * p.r, p.d - 2 * p.r
    body = box((a, b, p.h), (r, r, 0))
    sides = [((r, r), 0, a), ((p.w - r, r), 90, b), ((p.w - r, p.d - r), 180, a), ((r, p.d - r), 270, b)]
    for (x, y), turn, length in sides:
        # A half disk that bulges away from the slab, at the start of the side that runs in the direction `turn`.
        half = Outline((0, 0)).arc((0, r), (0, 2 * r), True)            # in (u outwards, z), u >= 0
        face = half.face(lambda u, v: (0, -u, v))
        side = occt.extrude(face, (length, 0, 0))
        lune = occt.revolve(face, 90, (0, 0, 0), (0, 0, -1))
        for piece in (side, lune):
            body = join(body, occt.moved(occt.turned(piece, turn), (x, y, 0)))
    return body


def pill_case():
    w, d, h, r = 20, 20, 4, 2
    return case('thickness_exact', 'The block is exactly 2r thick: the ball just fits, and no flat side face is left.',
                pill_shape, lambda p: box_rings(w, d, h, r),
                lambda p: answer((2 * (p.w - 2 * p.r) * (p.d - 2 * p.r)) * p.r +
                                 (pi * ((p.w - 2 * p.r) + (p.d - 2 * p.r))) * p.r ** 2 + 4 / 3 * pi * p.r ** 3, 10),
                'block', w=w, d=d, h=h, r=r)


def refused(name, why, **given):
    return Case(name, why, dict(kind='block', **given, turn=[0, 0, 1, 0], at=[0, 0, 0]), occt=flat_block,
                refused=True)


CASES = [
    block_case('block', 'A block: 12 quarter cylinders and 8 eighths of a ball.', w=20, d=15, h=10, r=2),
    prism_case('thin_triangle', 'A prism over a triangle with the angles 20, 80 and 80 degrees.',
               outline=[[0, 0], [30, 0], apex(30, 80, 20)], l=16, r=1.5),
    poly_case('tetrahedron', 'A regular tetrahedron: sharp corners of three.', 'tetrahedron', edge=30, r=2),
    poly_case('square_pyramid', 'A square pyramid: four faces at the tip.', 'pyramid', sides=4, radius=16, h=20,
              r=2),
    poly_case('hex_pyramid', 'A hexagonal pyramid: six faces at the tip.', 'pyramid', sides=6, radius=15, h=22, r=2),
    poly_case('octahedron', 'An octahedron: four faces at every corner.', 'octahedron', a=15, r=2),
    revolved_case('cylinder', 'A cylinder: both rims.', 'cylinder', cyl_outline, cyl_sharp, 5, radius=10, h=16, r=3),
    case('cone', 'A cone: its base rim, and its tip becomes a part of a ball.', cone_shape,
         lambda p: scad_turned(cone_outline(p)), lambda p: answer(turned_volume(cone_outline(p)), 4), 'cone',
         radius=10, h=20, r=2),
    revolved_case('frustum', 'A truncated cone.', 'frustum', frustum_outline, frustum_sharp, 5, radius=12, top=6, h=15,
                  r=2),
    segment_case('half_cylinder', 'A half cylinder: corners beside a round face.', False, radius=12, l=30, r=2),
    segment_case('quarter_wedge', 'A quarter of a cylinder.', True, radius=20, l=18, r=2.5),
    case('half_ball', 'A half ball: the rim between a ball and a flat face.', halfball_shape,
         lambda p: scad_turned(halfball_outline(p)), lambda p: answer(turned_volume(halfball_outline(p)), 3),
         'halfball', radius=15, r=3),
    case('slanted_cylinder', 'A cylinder cut by a slanted plane: a rim along an ellipse.', slanted_shape,
         lambda p: scad_fn_rings(lambda n: slanted_rings(p, n), triangles=True), slanted_volume, 'slanted', radius=10,
         h=18, slope=0.5, r=2),
    prism_case('hex_prism', 'A hexagonal prism.', outline=HEXAGON, l=14, r=2),
    case('l_prism', 'An L: its inner edge stays sharp.', l_shape,
         lambda p: scad_fn_rings(lambda n: rounded_prism_rings(p.outline, p.r, p.l, n)),
         lambda p: answer(rounded_prism_volume(p.outline, p.r, p.l), 35, 3), 'lprism', outline=L_OUTLINE, l=18, r=2.5),
    case('pin_on_plate', 'A plate with a pin: the foot of the pin stays sharp.', pinplate_shape, pinplate_scad,
         lambda p: answer(box_volume(p.pw, p.pw, p.th, p.r) + pi * p.radius ** 2 * p.h -
                          2 * pi * (p.radius - ARM * p.r) * AREA * p.r ** 2, 29, 1), 'pinplate', pw=30, th=6, radius=7,
         h=12, r=2),
    case('block_with_hole', 'A block with a through hole: both rims of the hole are rounded.', hole_shape, hole_scad,
         hole_volume, 'holeblock', w=30, d=24, h=12, hole=5, hx=14, hy=12, r=2),
    block_case('turned_far', 'A block turned in space, 1000 mm away.', w=18, d=12, h=9, r=2.5, turn=(1, -2, 3, 70),
               at=(800, -600, 500)),
    block_case('tiny_radius', 'A radius of 0.1 on a block of 200.', w=200, d=150, h=100, r=0.1,
               no_scad='facets change the measures of this body by less than one part in a million, so the judge takes '
                       'it for a flat body and counts its facets as faces'),
    pill_case(),
    refused('too_thick_ball', 'The ball is wider than the block is thick.', w=20, d=20, h=4, r=3),
    refused('radius_zero', 'A radius of 0.', w=20, d=20, h=4, r=0),
]
