# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Coil: an outline carried around an axis and at the same time along it or away from it."""
# The way of the outline's origin: at the angle t it is `radius + widens * t` from the axis and `climb * t` high. The
# outline lies with x away from the axis and y along it (across 'axis'), or across the way with x level (across 'wire').
# A left coil is the mirror image of a right one. `threads_spring.py` takes the sweeping from here.
#
# On a cylinder OpenCascade sweeps along the exact helix (a straight line in the surface's own numbers) with the
# binormal held along the axis. That keeps the plane of the outline only while the climb keeps its angle: on a cone or a
# flat spiral the faces are built from the definition as splines fitted to 1e-9 mm. OpenSCAD gets one polyhedron with $fn
# steps for each turn.
import types
from math import pi, tau, cos, sin, tan, sqrt, hypot, radians, ceil

import numpy as np

import occt
from judge import Case

if not occt.MISSING:
    from OCP.BRep import BRep_Builder
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeSolid,
                                    BRepBuilderAPI_MakeWire, BRepBuilderAPI_Sewing)
    from OCP.BRepGProp import BRepGProp
    from OCP.BRepLib import BRepLib
    from OCP.BRepOffsetAPI import BRepOffsetAPI_MakePipeShell
    from OCP.Geom import Geom_BSplineCurve, Geom_BSplineSurface, Geom_CylindricalSurface
    from OCP.Geom2d import Geom2d_Line
    from OCP.GeomAbs import GeomAbs_C2
    from OCP.GProp import GProp_GProps
    from OCP.ShapeFix import ShapeFix_Face
    from OCP.TColgp import TColgp_Array1OfPnt, TColgp_Array2OfPnt
    from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal, TColStd_Array2OfReal
    from OCP.TopAbs import TopAbs_FACE, TopAbs_SHELL
    from OCP.gp import gp_Ax2, gp_Ax3, gp_Circ, gp_Dir, gp_Dir2d, gp_Pnt, gp_Pnt2d

Z = np.array([0.0, 0.0, 1.0])


def point(p):
    return gp_Pnt(*map(float, p))


# Outlines, as loops of ('circle', cx, radius) or ('poly', corners). The first loop is the outer one.

def outline(kind, size, beside, hole=0.0):
    depth = size * sqrt(0.75) if kind.startswith('tip') else size
    middle = {'inside': -depth / 2, 'on': 0.0, 'outside': depth / 2}[beside]
    d, s = depth / 2, size / 2
    if kind == 'round':
        loops = [('circle', middle, s)]
        if hole:
            loops.append(('circle', middle, hole))
        return loops
    corners = {'square': [(-d, -s), (d, -s), (d, s), (-d, s)], 'tip_out': [(-d, -s), (d, 0.0), (-d, s)],
               'tip_in': [(d, -s), (d, s), (-d, 0.0)]}[kind]
    return [('poly', [(middle + x, y) for x, y in corners])]


def area_and_centre(loop):
    """Area and x of the centre of area."""
    if loop[0] == 'circle':
        return pi * loop[2] ** 2, loop[1]
    pts = loop[1]
    both = list(zip(pts, pts[1:] + pts[:1]))
    cross = [a[0] * b[1] - b[0] * a[1] for a, b in both]
    area = sum(cross) / 2
    return area, sum((a[0] + b[0]) * c for (a, b), c in zip(both, cross)) / (6 * area)


# The way and the plane of the outline

class Way:
    """`radius + widens * t` from the axis and `climb * t` high, for t from 0 to `whole`."""

    def __init__(self, radius, widens, climb, whole):
        self.radius, self.widens, self.climb, self.whole = radius, widens, climb, whole

    def __call__(self, t):
        return self.radius + self.widens * t, self.climb * t, self.widens, self.climb


def place(way, across, t):
    """Origin, x and y of the plane of the outline at the angle t, for a right coil."""
    out, height, grows, climbs = way(t)
    away, side = np.array([cos(t), sin(t), 0.0]), np.array([-sin(t), cos(t), 0.0])
    origin = away * out + Z * height
    if across == 'axis':
        return origin, away, Z
    along = side * out + away * grows + Z * climbs
    level = away * out - side * grows
    x = level / np.linalg.norm(level)
    return origin, x, np.cross(x, along) / np.linalg.norm(along)


# Splines through exact points

def basis(knots, degree, t):
    """All basis functions at the places t: one row for each."""
    rows = np.zeros((len(t), len(knots) - degree - 1))
    for r, x in enumerate(t):
        span = min(max(np.searchsorted(knots, x, side='right') - 1, degree), len(knots) - degree - 2)
        n, left, right = [1.0], [0.0], [0.0]
        for j in range(1, degree + 1):
            left.append(x - knots[span + 1 - j])
            right.append(knots[span + j] - x)
            saved = 0.0
            for k in range(j):
                temp = n[k] / (right[k + 1] + left[j - k])
                n[k] = saved + right[k + 1] * temp
                saved = left[j - k] * temp
            n.append(saved)
        rows[r, span - degree:span + 1] = n
    return rows


def fit(function, start, end, spans):
    """A quintic spline with simple knots that agrees with `function` (rows of numbers) from start to end."""
    degree = 5
    knots = np.concatenate([[start] * degree, np.linspace(start, end, spans + 1), [end] * degree])
    t = np.linspace(start, end, 8 * spans + 1)
    values = np.array([function(x) for x in t])
    matrix = basis(knots, degree, t)
    poles = np.zeros((matrix.shape[1], values.shape[1]))
    poles[0], poles[-1] = values[0], values[-1]
    rest = values - matrix[:, [0]] * poles[0] - matrix[:, [-1]] * poles[-1]
    poles[1:-1] = np.linalg.lstsq(matrix[:, 1:-1], rest, rcond=None)[0]
    check = np.linspace(start, end, 5 * spans + 3)
    off = abs(basis(knots, degree, check) @ poles - np.array([function(x) for x in check])).max()
    if off > 2e-9 * max(1.0, abs(values).max()):
        raise ValueError('the spline is %g beside the way' % off)
    mults = [degree + 1] + [1] * (spans - 1) + [degree + 1]
    return np.linspace(start, end, spans + 1), mults, poles


def reals(values):
    a = TColStd_Array1OfReal(1, len(values))
    for i, v in enumerate(values, 1):
        a.SetValue(i, float(v))
    return a


def whole_numbers(values):
    a = TColStd_Array1OfInteger(1, len(values))
    for i, v in enumerate(values, 1):
        a.SetValue(i, int(v))
    return a


def curve_edge(function, *cuts, per_turn=48):
    """One edge along `function` from the first cut to the last, fitted piece by piece between the cuts."""
    knots, mults, poles = [], [], []
    for start, end in zip(cuts, cuts[1:]):
        k, m, q = fit(function, start, end, max(32, ceil(per_turn * (end - start) / tau)))
        if knots:
            mults[-1], k, m, q = 5, k[1:], m[1:], q[1:]
        knots, mults, poles = knots + list(k), mults + m, poles + list(q)
    pts = TColgp_Array1OfPnt(1, len(poles))
    for i, p in enumerate(poles, 1):
        pts.SetValue(i, point(p))
    curve = Geom_BSplineCurve(pts, reals(knots), whole_numbers(mults), 5)
    return BRepBuilderAPI_MakeEdge(curve).Edge()


def helix_edge(way):
    """The exact way on a cylinder: a straight line in the surface's own numbers."""
    surface = Geom_CylindricalSurface(gp_Ax3(), float(way.radius))
    line = Geom2d_Line(gp_Pnt2d(0, 0), gp_Dir2d(1.0, float(way.climb)))
    edge = BRepBuilderAPI_MakeEdge(line, surface, 0.0, way.whole * hypot(1.0, way.climb)).Edge()
    BRepLib.BuildCurves3d_s(edge, 1e-9, GeomAbs_C2, 14, 400)
    return edge


def wire_of(edges):
    maker = BRepBuilderAPI_MakeWire()
    for e in edges:
        maker.Add(e)
    return maker.Wire()


def profile(loop, origin, x, y):
    """The wire of a loop in the plane with this origin, x and y."""
    def at(p):
        return origin + x * p[0] + y * p[1]
    if loop[0] == 'circle':
        axis = gp_Ax2(point(at((loop[1], 0))), gp_Dir(*map(float, np.cross(x, y))), gp_Dir(*map(float, x)))
        return wire_of([BRepBuilderAPI_MakeEdge(gp_Circ(axis, float(loop[2]))).Edge()])
    pts = loop[1]
    return wire_of([BRepBuilderAPI_MakeEdge(point(at(a)), point(at(b))).Edge() for a, b in zip(pts, pts[1:] + pts[:1])])


def volume_of(shape):
    g = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, g, 1e-9, False, False)
    return g.Mass()


def outwards(solid):
    if volume_of(solid) < 0:
        solid.Reverse()
    return solid


def pipe(path, wire, mode='binormal'):
    """OpenCascade's own sweep of a wire along a path."""
    maker = BRepOffsetAPI_MakePipeShell(path)
    if mode == 'binormal':
        maker.SetMode(gp_Dir(0, 0, 1))
    else:
        maker.SetMode(False)        # its corrected Frenet frame; a round wire looks the same in every frame
    maker.Add(wire)
    maker.SetTolerance(1e-7, 1e-7, 1e-6)
    maker.SetMaxDegree(11)
    maker.SetMaxSegments(1000)
    maker.Build()
    if not maker.IsDone() or not maker.MakeSolid():
        raise occt.Refused('OpenCascade cannot sweep')
    return outwards(maker.Shape())


# The faces from the definition

QUARTERS = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1), (1, 0)]


def own_sweep(way, across, loop, spans):
    """The solid of one loop as spline faces: origin, x and y are fitted, the outline enters linearly."""
    def frame(t):
        return np.concatenate(place(way, across, t))
    knots, mults, poles = fit(frame, 0.0, way.whole, spans)
    o, x, y = poles[:, 0:3], poles[:, 3:6], poles[:, 6:9]
    if loop[0] == 'circle':
        cx, r = loop[1], loop[2]
        rows = [(cx + r * a, r * b, sqrt(0.5) if a and b else 1.0) for a, b in QUARTERS]
        pieces = [(rows, [0, 1, 2, 3, 4], [3, 2, 2, 2, 3], 2)]
    else:
        pts = loop[1]
        pieces = [([(*a, 1.0), (*b, 1.0)], [0, 1], [2, 2], 1) for a, b in zip(pts, pts[1:] + pts[:1])]
    sewing = BRepBuilderAPI_Sewing(1e-6)
    for rows, uknots, umults, degree in pieces:
        net = TColgp_Array2OfPnt(1, len(rows), 1, len(poles))
        weights = TColStd_Array2OfReal(1, len(rows), 1, len(poles))
        for i, (px, py, w) in enumerate(rows, 1):
            for j in range(len(poles)):
                net.SetValue(i, j + 1, point(o[j] + x[j] * px + y[j] * py))
                weights.SetValue(i, j + 1, float(w))
        surface = Geom_BSplineSurface(net, weights, reals(uknots), reals(knots), whole_numbers(umults),
                                      whole_numbers(mults), degree, 5)
        sewing.Add(BRepBuilderAPI_MakeFace(surface, 1e-7).Face())
    for t in (0.0, way.whole):
        sewing.Add(BRepBuilderAPI_MakeFace(profile(loop, *place(way, across, t)), True).Face())
    sewing.Perform()
    shells = occt.parts(sewing.SewedShape(), TopAbs_SHELL)
    if len(shells) != 1:
        raise occt.Refused('the faces do not close up')
    return outwards(BRepBuilderAPI_MakeSolid(shells[0]).Solid())


# The coil of a case

def numbers(p):
    """Turns and the height of each."""
    if p.size == 'turns_height':
        return p.turns, p.height / p.turns if p.turns else 0.0
    if p.size == 'height_pitch':
        return p.height / p.pitch, p.pitch
    if p.size == 'spiral':
        return p.turns, 0.0
    return p.turns, p.pitch


def way_of(p):
    turns, climb = numbers(p)
    widens = p.pitch if p.size == 'spiral' else climb * tan(radians(p.taper))
    return Way(p.radius, widens / tau, climb / tau, turns * tau)


def loops_of(p):
    return outline(p.kind, p.wire, p.beside, p.hole)


def spans_of(whole):
    return max(8, ceil(40 * whole / tau))


def solid_of(p, loop, way):
    if way.whole <= 0:
        raise occt.Refused('a coil without a turn has no way to go')
    if way.widens and not (p.size == 'spiral' and p.across == 'wire') or p.size == 'spiral' and p.across == 'axis':
        return own_sweep(way, p.across, loop, spans_of(way.whole))
    if p.size == 'spiral':
        def middle(t):
            return place(way, 'axis', t)[0]
        path = wire_of([curve_edge(middle, 0.0, way.whole)])
    else:
        path = wire_of([helix_edge(way)])
    return pipe(path, profile(loop, *place(way, p.across, 0.0)))


def turns_cross(p, way, loop):
    """Whether two pieces of the coil that are not neighbours share material. A piece is half a turn."""
    pieces = int(way.whole / pi)
    if pieces < 3:
        return False
    half = Way(way.radius, way.widens, way.climb, pi)
    first = solid_of(p, loop, half)
    for k in range(2, min(pieces, 4)):
        # A cylinder: every piece is the first one turned and lifted
        other = occt.moved(occt.turned(first, 180 * k), (0, 0, way.climb * pi * k))
        if volume_of(occt.common(first, other)) > 1e-9:
            return True
    return False


def occt_coil(p):
    way, loops = way_of(p), loops_of(p)
    if way.whole > 0 and not way.widens and turns_cross(p, way, loops[0]):
        raise occt.Refused('two turns of the coil share material')
    shape = solid_of(p, loops[0], way)
    for inner in loops[1:]:
        shape = occt.cut(shape, solid_of(p, inner, way))
    if p.left:
        shape = occt.mirrored(shape, (0, 1, 0))
    return occt.moved(shape, p.at)


# OpenSCAD: rings of points from one end to the other, and one polyhedron over them

SWEEP = '''
// A tube over rings of points. With two loops each ring holds the outer and then the inner one.
module tube(rings, m, hole) {
    n = len(rings) - 1;
    k = hole ? 2 * m : m;
    function id(j, i) = j * k + i;
    l1 = hole ? 1 : 0;
    // Each quad gets a point in its middle and four triangles: one diagonal would lean the volume to one side
    function mid(j, l, i) = (rings[j][l * m + i] + rings[j][l * m + (i + 1) % m] + rings[j + 1][l * m + i]
                             + rings[j + 1][l * m + (i + 1) % m]) / 4;
    function mid_id(j, l, i) = (n + 1) * k + j * k + l * m + i;
    sides = [for (j = [0 : n - 1], l = [0 : l1], i = [0 : m - 1], h = [0 : 3])
        let (a = id(j, l * m + i), b = id(j, l * m + (i + 1) % m), c = id(j + 1, l * m + (i + 1) % m),
             d = id(j + 1, l * m + i), q = [a, b, c, d], t = [q[h], q[(h + 1) % 4], mid_id(j, l, i)])
        l == 0 ? t : [t[2], t[1], t[0]]];
    first = hole ? [for (i = [0 : m - 1], h = [0 : 1]) let (j = (i + 1) % m)
                        h == 0 ? [id(0, i), id(0, m + i), id(0, j)] : [id(0, j), id(0, m + i), id(0, m + j)]]
                 : [[for (i = [m - 1 : -1 : 0]) id(0, i)]];
    last = hole ? [for (i = [0 : m - 1], h = [0 : 1]) let (j = (i + 1) % m)
                        h == 0 ? [id(n, i), id(n, j), id(n, m + i)] : [id(n, j), id(n, m + j), id(n, m + i)]]
                : [[for (i = [0 : m - 1]) id(n, i)]];
    polyhedron(points = concat([for (r = rings, q = r) q],
                        [for (j = [0 : n - 1], l = [0 : l1], i = [0 : m - 1]) mid(j, l, i)]),
               faces = concat(sides, first, last));
}
function deg(x) = x * 180 / PI;
function level(out, grows, t) = [out * cos(t) + grows * sin(t), out * sin(t) - grows * cos(t), 0];
function unit(v) = v / norm(v);
// The plane of the outline at the angle t in degrees: origin, x, y
function plane(t, out, height, grows, climbs, wire) =
    let (away = [cos(t), sin(t), 0], side = [-sin(t), cos(t), 0], o = away * out + [0, 0, height],
         along = side * out + away * grows + [0, 0, climbs], x = unit(level(out, grows, t)))
    wire ? [o, x, unit(cross(x, along))] : [o, away, [0, 0, 1]];
function ring(f, shape) = [for (q = shape) f[0] + f[1] * q[0] + f[2] * q[1]];
// The places along a way: between two stops even steps, 24 for a turn and then halved
function places(stops) = concat([stops[0]], [for (i = [1 : len(stops) - 1])
    let (from = stops[i - 1], to = stops[i], c = max(1, ceil((to - from) / 15 - 1e-6)) * $fn / 24)
    for (j = [1 : c]) from + (to - from) * j / c]);
'''

COIL_SCAD = SWEEP + '''
depth = (kind == "tip_out" || kind == "tip_in") ? wire * sqrt(0.75) : wire;
middle = beside == "inside" ? -depth / 2 : beside == "on" ? 0 : depth / 2;
d = depth / 2; s = wire / 2;
function circle_points(r) = [for (i = [0 : $fn - 1]) [middle + r * cos(360 * i / $fn), r * sin(360 * i / $fn)]];
corners = kind == "square" ? [[-d, -s], [d, -s], [d, s], [-d, s]]
        : kind == "tip_out" ? [[-d, -s], [d, 0], [-d, s]] : [[d, -s], [d, s], [-d, 0]];
shape = kind == "round" ? (hole > 0 ? concat(circle_points(s), circle_points(hole)) : circle_points(s))
                        : [for (q = corners) [q[0] + middle, q[1]]];
m = kind == "round" ? $fn : len(corners);
count = size == "height_pitch" ? height / pitch : turns;
rise = size == "turns_height" ? height / turns : size == "spiral" ? 0 : pitch;
widens = (size == "spiral" ? pitch : rise * tan(taper)) / (2 * PI);
climb = rise / (2 * PI);
rings = [for (t = places(stops)) let (a = t * PI / 180)
    ring(plane(t, radius + widens * a, climb * a, widens, climb, across == "wire"), shape)];
module coil() tube(rings, m, hole > 0);
translate(at) if (left == 1) mirror([0, 1, 0]) coil(); else coil();
'''


def extreme_places(at, start, end, steps):
    """The places inside (start, end) where one of the points `at(t)` is farthest along x, y or z, or against them."""
    t = np.linspace(start, end, steps + 1)
    values = np.array([at(x) for x in t])          # (steps + 1, points, 3)
    found = []
    for axis in range(3):
        for sign in (1, -1):
            score = (sign * values[:, :, axis]).max(axis=1)
            k = int(score.argmax())
            a, b = t[max(k - 1, 0)], t[min(k + 1, steps)]
            for _ in range(60):
                one, two = a + (b - a) / 3, b - (b - a) / 3
                if (sign * at(one)[:, axis]).max() < (sign * at(two)[:, axis]).max():
                    a = one
                else:
                    b = two
            x = (a + b) / 2
            gain = (sign * at(x)[:, axis]).max() - max((sign * at(y)[:, axis]).max() for y in (start, end))
            if gain > 1e-7:
                found.append(x)
    return found


def rim(loop):
    """Points on the border of a loop."""
    if loop[0] == 'circle':
        a = np.linspace(0, tau, 96, endpoint=False)
        return [(loop[1] + loop[2] * cos(x), loop[2] * sin(x)) for x in a]
    return loop[1]


def stops_of(p):
    """Where OpenSCAD has to take a ring so that the box is right with any number of facets."""
    way, loop = way_of(p), loops_of(p)[0]
    if way.whole <= 0:
        return [0.0, 0.0]
    corners = rim(loop)

    def at(t):
        o, x, y = place(way, p.across, t)
        return np.array([o + x * a + y * b for a, b in corners])
    inside = extreme_places(at, 0.0, way.whole, ceil(way.whole / tau * 90))
    found = [0.0]
    for t in sorted(inside) + [way.whole]:
        if t - found[-1] > 1e-3:
            found.append(t)
    found[-1] = way.whole
    # A search finds these places, and its last digits are not the same on every computer
    return [round(float(t) * 180 / pi, 5) for t in found]


# Formulas

def length_of(way):
    """The length of the way, by Gauss."""
    x, w = np.polynomial.legendre.leggauss(8)
    total, pieces = 0.0, max(1, ceil(way.whole / tau * 8))
    for k in range(pieces):
        for xi, wi in zip(x, w):
            t = way.whole * (k + (xi + 1) / 2) / pieces
            total += wi / 2 * way.whole / pieces * sqrt((way.radius + way.widens * t) ** 2 + way.widens ** 2
                                                        + way.climb ** 2)
    return total


def formula(p):
    way, loops = way_of(p), loops_of(p)
    parts = [area_and_centre(loop) for loop in loops]
    parts = [(a if i == 0 else -a, x) for i, (a, x) in enumerate(parts)]
    area = sum(a for a, _ in parts)
    moment = sum(a * x for a, x in parts)
    found = {'bodies': 1}
    if p.across == 'axis':
        # Each piece of the outline sweeps its distance from the axis through the whole angle
        found['volume'] = way.whole * (area * (way.radius + way.widens * way.whole / 2) + moment)
    elif not way.widens and p.size != 'spiral':
        # Pappus: the centre of area runs beside the helix, whose bend is r / (r^2 + c^2) towards the axis
        bend = way.radius / (way.radius ** 2 + way.climb ** 2)
        found['volume'] = length_of(way) * (area + bend * moment)
    elif p.kind == 'round' and p.beside == 'on':
        found['volume'] = length_of(way) * area
    if p.across == 'wire' and p.kind == 'round' and p.beside == 'on':
        rim = sum(2 * pi * loop[2] for loop in loops)
        found['area'] = rim * length_of(way) + 2 * area
    return found


def case(name, why, **given):
    p = dict(kind='round', wire=2.0, beside='on', hole=0.0, radius=10.0, size='turns_pitch', turns=3.5, pitch=4.0,
             height=0.0, taper=0.0, across='wire', left=0, at=[0, 0, 0])
    fn = given.pop('fn', (24, 48, 96))
    refused = given.pop('refused', False)
    p.update(given)
    p['stops'] = stops_of(types.SimpleNamespace(**p))
    if refused:
        return Case(name, why, p, occt=occt_coil, refused=True)
    if max(abs(x) for x in p['at']) + p['radius'] > 100:
        return Case(name, why, p, occt=occt_coil, formula=formula, no_scad='OpenSCAD 2021 writes STL with six digits: '
                    'with coordinates of 100 mm and more its corners are rounded by 0.001 mm and more')
    return Case(name, why, p, occt=occt_coil, scad=COIL_SCAD, formula=formula, fn=fn)


CASES = [
    case('round_across_the_wire', 'A round wire across its way: the plane of the outline leans with the climb.'),
    case('round_through_the_axis', 'A circle in a plane through the axis: the wire is not round.', across='axis'),
    case('square_through_the_axis', 'A square wire by turns and height: two of its faces are flat screws.',
         kind='square', size='turns_height', turns=3.0, height=12.0, across='axis'),
    case('square_across_the_wire', 'A square wire by height and pitch, two and a half turns.', kind='square',
         size='height_pitch', height=10.0, pitch=4.0),
    case('tip_out', 'A triangle with its tip away from the axis, as of a thread.', kind='tip_out', wire=2.5,
         across='axis', turns=4.0),
    case('tip_in', 'A triangle with its tip to the axis, across the wire: its centre lies beside the helix.',
         kind='tip_in', wire=2.5, turns=3.0, pitch=5.0, beside='outside'),
    case('cone_wider', 'A cone that gets wider: the radius grows and the plane across the wire follows.',
         turns=4.0, pitch=4.0, taper=15.0, radius=8.0),
    case('cone_narrower', 'A square wire through the axis on a cone that gets narrower.', kind='square',
         across='axis', turns=3.0, pitch=4.0, taper=-20.0, radius=12.0),
    case('left_hand', 'A left coil is the mirror image.', left=1, turns=2.5),
    case('left_square', 'A square wire on a left coil, by turns and height.', kind='square', left=1,
         size='turns_height', turns=2.5, height=11.0),
    case('spiral_outwards', 'A flat spiral that winds outwards, square wire.', kind='square', size='spiral',
         turns=3.0, pitch=3.0, radius=5.0, across='axis'),
    case('spiral_inwards', 'A flat spiral that winds inwards, square wire across it.', kind='square', size='spiral',
         turns=2.5, pitch=-3.0, radius=14.0),
    case('third_of_a_turn', 'Less than one turn: no two turns to look at.', turns=0.3),
    case('many_turns', 'Twenty five turns: the curve has to stay exact all the way.', kind='square', turns=25.0,
         wire=1.0, radius=5.0, pitch=1.6, fn=(12, 24, 48)),
    case('tiny', 'A radius of half a millimetre.', radius=0.5, wire=0.2, pitch=0.35, turns=4.0),
    case('large', 'A radius of 200 mm: many facets and long faces.', kind='square', radius=200.0, wire=5.0,
         pitch=12.0, turns=2.0),
    case('far_from_the_origin', 'The same as a small coil, far away: digits are lost there.',
         at=[1000.0, -2000.0, 500.0], turns=2.5),
    case('cooling_coil', 'A tube wound to a coil: an outline with a hole.', wire=3.0, hole=1.0, radius=12.0,
         pitch=5.0, turns=4.0),
    case('turns_cross', 'The pitch is smaller than the wire: the turns cross.', pitch=1.5, refused=True),
    case('no_turns', 'Zero turns.', turns=0.0, refused=True),
    case('reaches_the_axis', 'The radius is smaller than the wire and the turns are close: the wire meets itself at '
         'the axis.', radius=0.8, pitch=2.2, refused=True),
]
