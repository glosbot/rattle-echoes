# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""A part whose points a map moves, for OpenCascade, for OpenSCAD and for a formula.

The maps here are written from their definitions. A map is smooth between the heights `breaks`; `at(points, piece)` moves
points of the piece with that number (0 below the first break) by the rule that holds there, also beyond it.

OpenCascade gets the faces of each box and each rod as spline surfaces of degree 5 through a grid of mapped points, whose
poles are solved for here. OpenSCAD gets polyhedra of a mapped grid with `$fn / 4` cells on each side, each cell in four
triangles around its own mapped middle, so that the error falls with the square of the number.
"""
import numpy as np

from occt import Refused, cone, cut, cylinder, done, join, sphere, torus

POINTS = 33
DEGREE = 5


class Map:
    """A map in the frame of a case. `keeps` says which primitives it leaves as they are."""

    def __init__(self, at, breaks=(), keeps=lambda kind, row: False):
        self.at, self.breaks, self.keeps = at, sorted(breaks), keeps

    def piece(self, z):
        return int(sum(z > b for b in self.breaks))

    def spans(self, low, high):
        """The pieces of the heights from `low` to `high`: (low, high, number)."""
        stops = [low] + [b for b in self.breaks if low + 1e-9 < b < high - 1e-9] + [high]
        return [(a, b, self.piece((a + b) / 2)) for a, b in zip(stops, stops[1:])]

    def all(self, p):
        """Points that may lie in different pieces."""
        found = np.empty_like(p)
        numbers = np.sum(p[..., 2:3] > np.array(self.breaks or [np.inf])[None, :], axis=-1)
        for k in np.unique(numbers):
            found[numbers == k] = self.at(p[numbers == k], int(k))
        return found


# The B-splines of one direction, as OpenCascade counts them

def direction(count, periodic):
    """Parameters of the points, knots, multiplicities, and the matrix of the poles at the parameters."""
    from OCP.Geom import Geom_BSplineCurve
    from OCP.TColgp import TColgp_Array1OfPnt
    from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
    from OCP.gp import gp_Pnt
    if periodic:
        t = np.arange(count) / count
        knots, mults = np.arange(count + 1) / count, [1] * (count + 1)
    else:
        t = np.linspace(0, 1, count)
        inner = [t[j:j + DEGREE].mean() for j in range(1, count - DEGREE)]
        knots, mults = np.array([0] + inner + [1]), [DEGREE + 1] + [1] * len(inner) + [DEGREE + 1]
    k, m = TColStd_Array1OfReal(1, len(knots)), TColStd_Array1OfInteger(1, len(knots))
    for i, (value, many) in enumerate(zip(knots, mults)):
        k.SetValue(i + 1, float(value))
        m.SetValue(i + 1, many)
    basis = np.zeros((len(t), count))
    for j in range(count):
        poles = TColgp_Array1OfPnt(1, count)
        for i in range(count):
            poles.SetValue(i + 1, gp_Pnt(float(i == j), 0, 0))
        curve = Geom_BSplineCurve(poles, k, m, DEGREE, periodic)
        basis[:, j] = [curve.Value(float(u)).X() for u in t]
    return t, k, m, basis


def surface(at, round_u=False, round_v=False, count=POINTS):
    """The spline surface through `at(u, v)`, u and v from 0 to 1."""
    from OCP.Geom import Geom_BSplineSurface
    from OCP.TColgp import TColgp_Array2OfPnt
    from OCP.gp import gp_Pnt
    tu, ku, mu, a = direction(count, round_u)
    tv, kv, mv, b = direction(count, round_v)
    u, v = np.meshgrid(tu, tv, indexing='ij')
    points = at(u, v)
    poles = np.stack([np.linalg.solve(a, np.linalg.solve(b, points[..., i].T).T) for i in range(3)], axis=-1)
    given = TColgp_Array2OfPnt(1, count, 1, count)
    for i in range(count):
        for j in range(count):
            given.SetValue(i + 1, j + 1, gp_Pnt(*map(float, poles[i, j])))
    return Geom_BSplineSurface(given, ku, kv, mu, mv, DEGREE, DEGREE, round_u, round_v), points


def face(at, round_u=False, round_v=False):
    """A face through mapped points; one whose points lie in a plane is made as that plane."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
    from OCP.gp import gp_Dir, gp_Pln, gp_Pnt
    made, points = surface(at, round_u, round_v)
    flat = points.reshape(-1, 3)
    middle = flat.mean(axis=0)
    _, spread, axes = np.linalg.svd(flat - middle, full_matrices=False)
    if np.max(np.abs((flat - middle) @ axes[2])) > 1e-9:
        return BRepBuilderAPI_MakeFace(made, 1e-7).Face()
    # A plane: its border, with straight sides as lines
    sides = []
    if not round_v:
        sides += [(made.VIso(float(v)), points[:, j]) for v, j in ((0, 0), (1, -1))]
    if not round_u:
        sides += [(made.UIso(float(u)), points[i, :]) for u, i in ((0, 0), (1, -1))]
    wire = BRepBuilderAPI_MakeWire()
    order = [0, 3, 1, 2] if not (round_u or round_v) else range(len(sides))
    for k in order:
        curve, along = sides[k]
        if np.ptp(along, axis=0).max() < 1e-9:
            continue
        way = along[-1] - along[0]
        length = np.linalg.norm(way)
        off = np.linalg.norm(np.cross(along - along[0], way / length), axis=1).max() if length > 1e-9 else 1
        if off < 1e-9:
            wire.Add(BRepBuilderAPI_MakeEdge(gp_Pnt(*map(float, along[0])), gp_Pnt(*map(float, along[-1]))).Edge())
        else:
            wire.Add(BRepBuilderAPI_MakeEdge(curve).Edge())
    plane = gp_Pln(gp_Pnt(*map(float, middle)), gp_Dir(*map(float, axes[2])))
    return BRepBuilderAPI_MakeFace(plane, wire.Wire(), True).Face()


def closed(faces):
    """A solid from faces that close."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeSolid, BRepBuilderAPI_Sewing
    from OCP.BRepLib import BRepLib
    from OCP.TopAbs import TopAbs_SHELL
    from occt import parts
    if len(faces) == 1:
        from OCP.BRep import BRep_Builder
        from OCP.TopoDS import TopoDS_Shell
        shell, builder = TopoDS_Shell(), BRep_Builder()
        builder.MakeShell(shell)
        builder.Add(shell, faces[0])
        made = BRepBuilderAPI_MakeSolid(shell).Solid()
        BRepLib.OrientClosedSolid_s(made)
        return made
    sewing = BRepBuilderAPI_Sewing(1e-6)
    for f in faces:
        sewing.Add(f)
    sewing.Perform()
    shells = parts(sewing.SewedShape(), TopAbs_SHELL)
    if len(shells) != 1:
        raise Refused('the faces do not close')
    made = BRepBuilderAPI_MakeSolid(shells[0]).Solid()
    BRepLib.OrientClosedSolid_s(made)
    return made


def mapped_box(m, low, high, k):
    low, high = np.array(low, float), np.array(high, float)
    faces = []
    for axis in range(3):
        a, b = (axis + 1) % 3, (axis + 2) % 3
        for side, (i, j) in ((low, (b, a)), (high, (a, b))):
            def at(u, v, side=side, i=i, j=j, axis=axis):
                p = np.empty(u.shape + (3,))
                p[..., axis] = side[axis]
                p[..., i] = low[i] + (high[i] - low[i]) * u
                p[..., j] = low[j] + (high[j] - low[j]) * v
                return m.at(p, k)
            faces.append(face(at))
    return closed(faces)


def rod_axes(row):
    """The base, the axis and two directions across it of a cone along x, y or z."""
    d = int(np.argmax(np.abs(row[3:6])))
    axis = np.eye(3)[d] * np.sign(row[3 + d])
    across = np.eye(3)[(d + 1) % 3]
    return np.array(row[:3], float), axis, across, np.cross(axis, across)


def mapped_rod(m, row, from_, to, k):
    """The part of a cone from the height `from_` to `to` along its own axis."""
    base, axis, a, b = rod_axes(row)
    r1, r2, height = row[6], row[7], row[8]

    def point(angle, t, share):
        r = (r1 + (r2 - r1) * t / height) * share
        return m.at(base + axis * t[..., None] + (a * np.cos(angle)[..., None] + b * np.sin(angle)[..., None]) * r[..., None],
                    k)
    side = face(lambda u, v: point(2 * np.pi * u, from_ + (to - from_) * v, np.ones_like(u)), round_u=True)
    ends = [face(lambda u, v, t=t: point(2 * np.pi * u, np.full(u.shape, float(t)), v), round_u=True)
            for t in (from_, to)]
    return closed([side] + ends)


def mapped_ball(m, row):
    centre, r = np.array(row[:3], float), row[3]
    k = m.piece(centre[2])

    def at(u, v):
        lon, lat = 2 * np.pi * u, np.pi * (v - 0.5)
        ring = np.cos(lat) * (v > 0) * (v < 1)
        return m.at(centre + r * np.stack([ring * np.cos(lon), ring * np.sin(lon), np.sin(lat)], axis=-1), k)
    return closed([face(at, round_u=True)])


def is_upright(row):
    return abs(row[3]) + abs(row[4]) < 1e-12


def shapes(p, m, before=''):
    """The primitives of a part, each where the map puts it."""
    g, found = vars(p), []
    for row in g.get(before + 'boxes', []):
        low, high = row[:3], [row[i] + row[3 + i] for i in range(3)]
        if m.keeps('box', row):
            from occt import box
            found.append(box(row[3:], row[:3]))
            continue
        parts = [mapped_box(m, low[:2] + [a], high[:2] + [b], k) for a, b, k in m.spans(low[2], high[2])]
        found.append(join(*parts))
    for row in g.get(before + 'cones', []):
        if m.keeps('cone', row):
            found.append(cylinder(row[6], row[8], row[:3], row[3:6]) if row[6] == row[7] else
                         cone(row[6], row[7], row[8], row[:3], row[3:6]))
        elif is_upright(row):
            sign = 1 if row[5] > 0 else -1
            ends = sorted([row[2], row[2] + sign * row[8]])
            parts = [mapped_rod(m, row, *sorted([(a - row[2]) * sign, (b - row[2]) * sign]), k)
                     for a, b, k in m.spans(*ends)]
            found.append(join(*parts))
        else:
            reach = max(row[6], row[7])
            assert len(m.spans(row[2] - reach, row[2] + reach)) == 1, 'a rod across the axis lies between two breaks'
            found.append(mapped_rod(m, row, 0, row[8], m.piece(row[2])))
    for row in g.get(before + 'balls', []):
        if m.keeps('ball', row):
            found.append(sphere(row[3], row[:3]))
        else:
            assert len(m.spans(row[2] - row[3], row[2] + row[3])) == 1, 'a ball lies between two breaks'
            found.append(mapped_ball(m, row))
    return found


def solid(p, m):
    result = join(*shapes(p, m))
    less = shapes(p, m, 'no_')
    return cut(result, *less) if less else result


# The formula: the volume is the integral of the growth over the body

def gauss(low, high, n=20):
    x, w = np.polynomial.legendre.leggauss(n)
    return (low + high) / 2 + (high - low) / 2 * x, (high - low) / 2 * w


def growth(m, p, k):
    """The determinant of the derivative of the map, by central differences."""
    h = 1e-5
    columns = [(m.at(p + np.eye(3)[i] * h, k) - m.at(p - np.eye(3)[i] * h, k)) / (2 * h) for i in range(3)]
    return np.linalg.det(np.stack(columns, axis=-1))


def box_volume(m, low, high):
    found = 0.0
    for a, b, k in m.spans(low[2], high[2]):
        (x, wx), (y, wy), (z, wz) = gauss(low[0], high[0]), gauss(low[1], high[1]), gauss(a, b)
        p = np.stack(np.meshgrid(x, y, z, indexing='ij'), axis=-1)
        found += float(np.einsum('ijk,i,j,k->', growth(m, p, k), wx, wy, wz))
    return found


def rod_volume(m, row, from_, to):
    base, axis, a, b = rod_axes(row)
    spans = [(from_, to, m.piece(base[2]))]
    if is_upright(row):
        sign = axis[2]
        spans = [(*sorted([(u - base[2]) * sign, (v - base[2]) * sign]), k)
                 for u, v, k in m.spans(*sorted([base[2] + sign * from_, base[2] + sign * to]))]
    angle = np.arange(64) * 2 * np.pi / 64
    found = 0.0
    for low, high, k in spans:
        (t, wt), (s, ws) = gauss(low, high), gauss(0, 1, 16)
        aa, tt, ss = np.meshgrid(angle, t, s, indexing='ij')
        full = row[6] + (row[7] - row[6]) * tt / row[8]
        p = base + axis * tt[..., None] + (a * np.cos(aa)[..., None] + b * np.sin(aa)[..., None]) * (full * ss)[..., None]
        found += float(np.einsum('ijk,ijk,j,k->', growth(m, p, k), full * full * ss, wt, ws)) * 2 * np.pi / 64
    return found


def ball_volume(m, row):
    centre, r = np.array(row[:3], float), row[3]
    lon = np.arange(64) * 2 * np.pi / 64
    (rr, wr), (c, wc) = gauss(0, r), gauss(-1, 1, 32)
    lo, ra, up = np.meshgrid(lon, rr, c, indexing='ij')
    level = np.sqrt(1 - up * up)
    p = centre + ra[..., None] * np.stack([level * np.cos(lo), level * np.sin(lo), up], axis=-1)
    return float(np.einsum('ijk,ijk,j,k->', growth(m, p, m.piece(centre[2])), ra * ra, wr, wc)) * 2 * np.pi / 64


def volume(p, m):
    """Boxes, rods and balls that do not overlap, less the holes; a hole counts as far as the box of the part reaches."""
    g = vars(p)
    found = sum(box_volume(m, b[:3], [b[i] + b[3 + i] for i in range(3)]) for b in g.get('boxes', []))
    found += sum(rod_volume(m, r, 0, r[8]) for r in g.get('cones', []))
    found += sum(ball_volume(m, b) for b in g.get('balls', []))
    for row in g.get('no_cones', []):
        base, axis, _a, _b = rod_axes(row)
        d = int(np.argmax(np.abs(axis)))
        around = g.get('boxes', []) or [[c[0], c[1], c[2], 0, 0, c[8]] for c in g.get('cones', [])]
        low, high = min(b[d] for b in around), max(b[d] + b[3 + d] for b in around)
        ends = sorted([(low - base[d]) * axis[d], (high - base[d]) * axis[d]])
        found -= rod_volume(m, row, max(0, ends[0]), min(row[8], ends[1]))
    return found


# OpenSCAD: `function f(p)` comes from the file of the operation

GRID = '''
n = $fn / 4; m = $fn;
function lv(lo, hi, br) = let (s = concat([lo], [for (b = br) if (b > lo + 1e-9 && b < hi - 1e-9) b], [hi]))
  concat([for (k = [0 : len(s) - 2]) for (i = [0 : n - 1]) s[k] + (s[k + 1] - s[k]) * i / n], [hi]);
// A grid of us x vs: its points, then the middles of its cells
function gp(us, vs, at) = concat([for (u = us) for (v = vs) f(at(u, v))],
  [for (i = [0 : len(us) - 2]) for (j = [0 : len(vs) - 2]) f(at((us[i] + us[i + 1]) / 2, (vs[j] + vs[j + 1]) / 2))]);
// Triangles of such a grid that look to where u x v points, clockwise as OpenSCAD wants them
function gt(nu, nv, o) = [for (i = [0 : nu - 2]) for (j = [0 : nv - 2])
  let (a = o + i * nv + j, b = a + nv, c = b + 1, d = a + 1, q = o + nu * nv + i * (nv - 1) + j)
  each [[b, a, q], [c, b, q], [d, c, q], [a, d, q]]];
module skin(grids) {
  pts = [for (g = grids) each gp(g[0], g[1], g[2])];
  sizes = [for (g = grids) len(g[0]) * len(g[1]) + (len(g[0]) - 1) * (len(g[1]) - 1)];
  function before(k) = k == 0 ? 0 : before(k - 1) + sizes[k - 1];
  polyhedron(pts, [for (k = [0 : len(grids) - 1]) each gt(len(grids[k][0]), len(grids[k][1]), before(k))], convexity = 6);
}
module gbox(q) {
  xs = lv(q[0], q[0] + q[3], []); ys = lv(q[1], q[1] + q[4], []); zs = lv(q[2], q[2] + q[5], br);
  x0 = q[0]; x1 = q[0] + q[3]; y0 = q[1]; y1 = q[1] + q[4]; z0 = q[2]; z1 = q[2] + q[5];
  skin([[ys, xs, function (u, v) [v, u, z0]], [xs, ys, function (u, v) [u, v, z1]],
        [xs, zs, function (u, v) [u, y0, v]], [zs, xs, function (u, v) [v, y1, u]],
        [zs, ys, function (u, v) [x0, v, u]], [ys, zs, function (u, v) [x1, u, v]]]);
}
module grod(q) {
  d = abs(q[3]) > 0.5 ? 0 : abs(q[4]) > 0.5 ? 1 : 2;
  axis = [q[3], q[4], q[5]] / norm([q[3], q[4], q[5]]);
  a = [[0, 1, 0], [0, 0, 1], [1, 0, 0]][d]; b = cross(axis, a);
  base = [q[0], q[1], q[2]]; h = q[8];
  ts = d == 2 ? [for (z = lv(min(q[2], q[2] + axis[2] * h), max(q[2], q[2] + axis[2] * h), br)) (z - q[2]) * axis[2]]
       : lv(0, h, []);
  up = axis[2] < 0 && d == 2 ? [for (i = [len(ts) - 1 : -1 : 0]) ts[i]] : ts;
  angles = [for (i = [0 : m]) 360 * i / m];
  shares = [for (i = [0 : n]) i / n];
  pt = function (w, t, s) base + axis * t + (a * cos(w) + b * sin(w)) * (q[6] + (q[7] - q[6]) * t / h) * s;
  skin([[angles, up, function (w, t) pt(w, t, 1)],
        [angles, shares, function (w, s) pt(w, 0, s)], [shares, angles, function (s, w) pt(w, h, s)]]);
}
module gball(q) {
  angles = [for (i = [0 : m]) 360 * i / m];
  lats = [for (i = [0 : m / 2]) 360 * i / m - 90];
  skin([[angles, lats, function (w, t) [q[0], q[1], q[2]] +
    q[3] * [abs(t) == 90 ? 0 : cos(t) * cos(w), abs(t) == 90 ? 0 : cos(t) * sin(w), sin(t)]]]);
}
'''


def scad(given, function, breaks, keeps=lambda kind, row: False, exact=()):
    """The text for OpenSCAD. `function` defines `f`, `breaks` is an OpenSCAD list, `exact` are the names of lists that the
    map leaves as they are."""
    from ops.deform_help import MODULES, placing

    def calls(before):
        found = []
        for name, module, kind in (('boxes', 'gbox', 'box'), ('cones', 'grod', 'cone'), ('balls', 'gball', 'ball')):
            for i, row in enumerate(given.get(before + name, [])):
                if keeps(kind, row):
                    found.append('all(%ss = [%s[%d]]);' % (kind, before + name, i))
                else:
                    found.append('%s(%s[%d]);' % (module, before + name, i))
        return ' '.join(found)
    body = 'union() { %s }' % calls('')
    less = calls('no_')
    if less:
        body = 'difference() { %s %s }' % (body, less)
    return MODULES + 'br = %s;\n%s\n%s\n%s%s' % (breaks, function, GRID, placing(given), body)
