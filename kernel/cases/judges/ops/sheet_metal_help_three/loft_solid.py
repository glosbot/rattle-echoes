# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The folded lofted flange for OpenCascade and OpenSCAD.

Bent: both layers are sampled at the same angles, and ruled surfaces run between the two levels: splines through many
points with their end directions for OpenCascade, triangles for OpenSCAD. Facets: each layer is what all its planes leave
of a slab, cut with large boxes; the outer one of the planes of the inner one moved by the thickness.
"""
import math

import numpy as np

import occt
from occt import cone, cut, placed

from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon,
                                BRepBuilderAPI_MakeSolid, BRepBuilderAPI_MakeWire, BRepBuilderAPI_Sewing)
from OCP.BRepPrimAPI import BRepPrimAPI_MakeBox
from OCP.Geom import Geom_BSplineSurface
from OCP.GeomAPI import GeomAPI_Interpolate
from OCP.ShapeFix import ShapeFix_Solid
from OCP.TColgp import TColgp_Array2OfPnt, TColgp_HArray1OfPnt
from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal, TColStd_HArray1OfReal
from OCP.TopAbs import TopAbs_SHELL
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt, gp_Trsf, gp_Vec

from ops import sheet_metal_help_three as help3
from ops.sheet_metal_help_two import named

FINE = 192      # points around a whole turn for OpenSCAD with the most facets


def pnt(p):
    return gp_Pnt(float(p[0]), float(p[1]), float(p[2]))


def segments(p, parts, over, per_turn):
    """The layer as pieces from one level to the other: (lower points, upper points, end directions or None)."""
    h, found = p['height'], []
    for part in parts:
        if part[0] == 'flat':
            _, theta, a, b = part
            ends = [help3.ruling(a[k], b[k], theta, h, over) for k in (0, 1)]
            found.append(([ends[0][0], ends[1][0]], [ends[0][1], ends[1][1]], None))
            continue
        _, t0, t1, fa, fb = part
        steps = max(4, 4 * math.ceil(per_turn * (t1 - t0) / (2 * math.pi) / 4 - 1e-9))
        at = lambda th: help3.ruling(fa(th), fb(th), th, h, over)
        lines = [at(t0 + (t1 - t0) * i / steps) for i in range(steps + 1)]
        d = 1e-5
        tangents = [[(at(t + d)[k] - at(t - d)[k]) / (2 * d) * (t1 - t0) for t in (t0, t1)] for k in (0, 1)]
        found.append(([x[0] for x in lines], [x[1] for x in lines], tangents))
    return found


def same(points):
    return all(np.linalg.norm(q - points[0]) < 1e-9 for q in points)


def interpolated(points, tangents):
    """A spline through points at equal parameters from 0 to 1."""
    n = len(points)
    array = TColgp_HArray1OfPnt(1, n)
    params = TColStd_HArray1OfReal(1, n)
    for i, q in enumerate(points):
        array.SetValue(i + 1, pnt(q))
        params.SetValue(i + 1, i / (n - 1))
    make = GeomAPI_Interpolate(array, params, False, 1e-10)
    if tangents is not None:
        make.Load(gp_Vec(*map(float, tangents[0])), gp_Vec(*map(float, tangents[1])), False)
    make.Perform()
    return make.Curve()


def ruled(segment):
    """The face between the two curves of a segment, and each curve as an edge (None where it is a point)."""
    lower, upper, tangents = segment
    if tangents is None:
        corners = [lower[0], lower[1], upper[1], upper[0]]
        kept = [c for i, c in enumerate(corners) if np.linalg.norm(c - corners[i - 1]) > 1e-9]
        if len(kept) < 3:
            return None, [None, None]
        maker = BRepBuilderAPI_MakePolygon()
        for c in kept:
            maker.Add(pnt(c))
        maker.Close()
        face = BRepBuilderAPI_MakeFace(maker.Wire(), True).Face()
        edges = [None if same(c) else BRepBuilderAPI_MakeEdge(pnt(c[0]), pnt(c[1])).Edge() for c in (lower, upper)]
        return face, edges
    curves = [None if same(c) else interpolated(c, tangents[k]) for k, c in enumerate((lower, upper))]
    other = curves[0] or curves[1]
    if other is None:
        return None, [None, None]
    n = other.NbPoles()
    poles = TColgp_Array2OfPnt(1, n, 1, 2)
    for k, c in enumerate((lower, upper)):
        for i in range(n):
            poles.SetValue(i + 1, k + 1, curves[k].Pole(i + 1) if curves[k] else pnt(c[0]))
    knots = TColStd_Array1OfReal(1, other.NbKnots())
    mults = TColStd_Array1OfInteger(1, other.NbKnots())
    for i in range(1, other.NbKnots() + 1):
        knots.SetValue(i, other.Knot(i))
        mults.SetValue(i, other.Multiplicity(i))
    vk, vm = TColStd_Array1OfReal(1, 2), TColStd_Array1OfInteger(1, 2)
    for i in (1, 2):
        vk.SetValue(i, float(i - 1))
        vm.SetValue(i, 2)
    surface = Geom_BSplineSurface(poles, knots, vk, mults, vm, other.Degree(), 1)
    face = BRepBuilderAPI_MakeFace(surface, 1e-7).Face()
    return face, [c and BRepBuilderAPI_MakeEdge(c).Edge() for c in curves]


def flat_face(edges):
    maker = BRepBuilderAPI_MakeWire()
    for e in edges:
        maker.Add(e)
    return BRepBuilderAPI_MakeFace(maker.Wire(), True).Face()


def line(a, b):
    return BRepBuilderAPI_MakeEdge(pnt(a), pnt(b)).Edge()


def solid_of(faces):
    sew = BRepBuilderAPI_Sewing(1e-6)
    for f in faces:
        sew.Add(f)
    sew.Perform()
    walk = TopExp_Explorer(sew.SewedShape(), TopAbs_SHELL)
    if not walk.More():
        raise occt.Refused('the layers do not close')
    return ShapeFix_Solid().SolidFromShell(TopoDS.Shell_s(walk.Current()))


def bent_occt(p, parts, closed):
    """A closed one without its gap is the outer layer less the inner one; an open one is one solid."""
    layers = [segments(p, parts, help3.over_of(p, s), 512) for s in (0.0, 1.0)]     # inner, then outer
    built = [[ruled(s) for s in layer] for layer in layers]
    faces = [[f for f, _ in layer if f is not None] for layer in built]
    levels = [[[e[k] for _, e in layer if e[k] is not None] for layer in built] for k in (0, 1)]
    if closed:
        inner, outer = [solid_of(faces[i] + [flat_face(levels[k][i]) for k in (0, 1)]) for i in (0, 1)]
        return cut(outer, inner)
    inside, outside = layers
    ends = [(outside[0], inside[0], 0), (outside[-1], inside[-1], -1)]
    all_faces = faces[0] + faces[1]
    lids = []
    for a, b, i in ends:
        corners = [a[0][i], a[1][i], b[1][i], b[0][i]]
        maker = BRepBuilderAPI_MakePolygon()
        for c in corners:
            maker.Add(pnt(c))
        maker.Close()
        lids.append(BRepBuilderAPI_MakeFace(maker.Wire(), True).Face())
    for k, side in enumerate((0, 1)):
        points = [[layer[0][k][0], layer[-1][k][-1]] for layer in layers]
        all_faces.append(flat_face(levels[side][1] + [line(points[1][1], points[0][1])] +
                                   levels[side][0][::-1] + [line(points[0][0], points[1][0])]))
    return solid_of(all_faces + lids)


# Facets

def half_box(n, d, size):
    """The space beyond the plane n x = d, as a large box."""
    n = np.array(n, float)
    e1 = np.cross(n, (0, 0, 1))
    e1 /= np.linalg.norm(e1)
    e2 = np.cross(n, e1)
    corner = n * d - e1 * size - e2 * size
    frame = gp_Ax2(pnt(corner), gp_Dir(*map(float, n)), gp_Dir(*map(float, e1)))
    return BRepPrimAPI_MakeBox(frame, 2 * size, 2 * size, 2 * size).Shape()


def region(cuts, z0, z1, size):
    body = occt.box((2 * size, 2 * size, z1 - z0), (-size, -size, z0))
    for n, d in cuts:
        body = cut(body, half_box(n, d, 3 * size))
    return body


def facet_planes(p, parts, closed):
    """The planes of the inner and of the outer side of the sheet, and those of its ends."""
    faces = help3.planes(parts, p['height'])
    t = p['t']
    inner = faces if p['outside'] else [(n, d - t) for n, d in faces]
    outer = [(n, d + t) for n, d in faces] if p['outside'] else faces
    return inner, outer, [] if closed else help3.end_planes(parts, p['height'])


def size_of(p):
    numbers = [abs(float(x)) for row in (p['lower'], p['upper']) for x in row[1:]]
    return 4 * (max(numbers) + p['height'] + p['t'])


def facets_occt(p, parts, closed):
    inner, outer, ends = facet_planes(p, parts, closed)
    h, size = p['height'], size_of(p)
    return cut(region(outer + ends, 0.0, h, size), region(inner, -1.0, h + 1.0, size))


# Both

def concentric(p):
    a, b = p['lower'], p['upper']
    return a[0] == 0 and b[0] == 0 and a[1:3] == b[1:3] and p['facets'] == 0


def cone_radii(p):
    """The radii of the inner and the outer side at both levels."""
    r0, r1, h, t = p['lower'][3], p['upper'][3], p['height'], p['t']
    wide = t * math.hypot(h, r1 - r0) / h
    a, b = help3.over_of(p, 0.0) / t * wide, help3.over_of(p, 1.0) / t * wide
    return (r0 + a, r1 + a), (r0 + b, r1 + b)


def wedge(p, cut_parts):
    points, faces = help3.hull_faces(help3.seam_corners(cut_parts, p))
    made = []
    for f in faces:
        maker = BRepBuilderAPI_MakePolygon()
        for i in f:
            maker.Add(pnt(points[i]))
        maker.Close()
        made.append(BRepBuilderAPI_MakeFace(maker.Wire(), True).Face())
    return solid_of(made)


def turned_cone(p, parts, inner, outer):
    """A cone with an open seam as the section between its sides, turned from one end of the seam to the other."""
    _, cx, cy, _r = p['lower']
    h, a, b = p['height'], parts[0][1], parts[-1][2]
    corners = [(inner[0], 0.0), (outer[0], 0.0), (outer[1], h), (inner[1], h)]
    face = occt.polygon([(cx + r * math.cos(a), cy + r * math.sin(a), z) for r, z in corners])
    return occt.revolve(face, math.degrees(b - a), (cx, cy, 0))


def parts_of(p):
    """The whole chain without the gap, the chain with it, and whether it closes."""
    q = dict(p, gap=0)
    whole, closed = help3.layout(q)
    return whole, help3.layout(p)[0], closed


def occt_loft(p):
    p = dict(vars(p))
    whole, parts, closed = parts_of(p)
    if p['facets'] > 0:
        body = facets_occt(p, whole, closed)
    elif concentric(p):
        (i0, i1), (o0, o1) = cone_radii(p)
        _, cx, cy, _r = p['lower']
        h = p['height']
        solid = lambda a, b: occt.cylinder(a, h, (cx, cy, 0)) if abs(a - b) < 1e-9 else cone(a, b, h, (cx, cy, 0))
        body = cut(solid(o0, o1), solid(i0, i1))
        if p['gap'] > 0:        # turned from the section: OpenCascade sums a wedge-cut cylinder too roughly
            body = turned_cone(p, parts, (i0, i1), (o0, o1))
    else:
        body = bent_occt(p, whole, closed)
    if closed and p['gap'] > 0 and not (concentric(p) and p['facets'] == 0):
        body = cut(body, wedge(p, parts))
    m = help3.matrix(p)
    change = gp_Trsf()
    change.SetValues(*[float(x) for row in m for x in row])
    return placed(body, change)


# OpenSCAD

def numbers(v):
    if isinstance(v, (list, tuple, np.ndarray)):
        return '[%s]' % ', '.join(numbers(x) for x in v)
    if isinstance(v, (int, np.integer)):
        return str(v)
    return repr(float(v))


def polyhedron(rings):
    """The solid between a ring of points below and one above, point for point."""
    lower, upper = rings
    points, known = [], {}

    def index(q):
        key = tuple(np.round(q, 7))
        if key not in known:
            known[key] = len(points)
            points.append([float(x) for x in q])
        return known[key]
    a, b = [index(q) for q in lower], [index(q) for q in upper]
    faces = []
    for i in range(len(a)):
        j = (i + 1) % len(a)
        for f in ([a[i], b[j], a[j]], [a[i], b[i], b[j]]):
            if len(set(f)) == 3:
                faces.append(f)
    for ids, turn in ((a, 1), (b, -1)):
        lid = [x for i, x in enumerate(ids) if x != ids[i - 1]]
        faces.append(lid[::turn])
    return 'polyhedron(%s, %s, convexity = 10);' % (numbers(points), numbers(faces))


def tube(outer, inner):
    """The solid between two layers that go all the way round, point beside point: one polyhedron without a boolean, for
    two solids that end at the same height leave a skin there where a last digit comes out differently."""
    n, points, known = len(outer[0]), [], {}

    def index(q):
        key = tuple(np.round(q, 7))
        if key not in known:
            known[key] = len(points)
            points.append([float(x) for x in q])
        return known[key]
    a, b, c, d = [[index(q) for q in row] for row in (*outer, *inner)]
    faces = []
    for i in range(n):
        j = (i + 1) % n
        for one, other in ((a, b), (b, d), (d, c), (c, a)):
            faces += [f for f in ([one[i], other[j], one[j]], [one[i], other[i], other[j]]) if len(set(f)) == 3]
    return 'polyhedron(%s, %s, convexity = 10);' % (numbers(points), numbers(faces))


def ring(layer, closed, step):
    """The points of a layer at both levels, each corner between two pieces once."""
    lower, upper = [], []
    for i, (a, b, tangents) in enumerate(layer):
        by = step if tangents is not None else 1
        last = not closed and i == len(layer) - 1
        for k, out in ((0, lower), (1, upper)):
            chosen = (a, b)[k][::by]
            out += chosen if last else chosen[:-1]
    return lower, upper


def scad_bent(p, whole, closed):
    layers = [segments(p, whole, help3.over_of(p, s), FINE) for s in (0.0, 1.0)]
    text = []
    for fn in (48, 96, 192):
        rings = [ring(layer, closed, FINE // fn) for layer in layers]
        if closed:
            body = tube(rings[1], rings[0])
        else:
            body = polyhedron([rings[1][k] + rings[0][k][::-1] for k in (0, 1)])
        text.append('if ($fn == %d) %s' % (fn, body))
    return '\n'.join(text)


HALF = '''
// what lies behind the plane n x = d, as far as L: a tetrahedron, whose sides stay flat on OpenSCAD's grid
module half_(n, d, L) {
    e = cross(n, [0, 0, 1]); a = e / norm(e); b = cross(n, a);
    base = [for (w = [90, 210, 330]) n * d + 12 * L * (cos(w) * a + sin(w) * b)];
    polyhedron(concat(base, [n * d - 12 * L * n]), [[2, 1, 0], [0, 1, 3], [1, 2, 3], [2, 0, 3]]);
}
module region_(planes, z0, z1, L) {
    intersection() {
        translate([-L, -L, z0]) cube([2 * L, 2 * L, z1 - z0]);
        intersection_for (q = planes) half_(q[0], q[1], L);
    }
}
'''


def scad_facets(p, whole, closed):
    inner, outer, ends = facet_planes(p, whole, closed)
    h, size = p['height'], size_of(p)
    listed = lambda cuts: numbers([[list(n), d] for n, d in cuts])
    return HALF + 'difference() {\nregion_(%s, 0, %r, %r);\nregion_(%s, -1, %r, %r);\n}' % (
        listed(outer + ends), float(h), float(size), listed(inner), float(h) + 1, float(size))


def scad_loft(p):
    whole, parts, closed = parts_of(p)
    if p['facets'] > 0:
        body = scad_facets(p, whole, closed)
    elif concentric(p) and p['gap'] == 0:
        (i0, i1), (o0, o1) = cone_radii(p)
        _, cx, cy, _r = p['lower']
        h = p['height']
        body = ('translate([%r, %r, 0]) difference() { cylinder(r1 = %r, r2 = %r, h = %r); '
                'translate([0, 0, -1]) cylinder(r1 = %r, r2 = %r, h = %r); }') % (
                    cx, cy, o0, o1, h, i0 - (i1 - i0) / h, i1 + (i1 - i0) / h, h + 2)
    elif p['gap'] > 0 and closed:      # from the chain that ends at the seam: the other judge cuts a wedge
        return 'multmatrix(%s) {\n%s\n}' % (numbers(help3.matrix(p)), scad_bent(p, parts, False))
    else:
        body = scad_bent(p, whole, closed)
    head, body = ('', body) if not body.startswith(HALF) else (HALF, body[len(HALF):])
    if closed and p['gap'] > 0:
        points, faces = help3.hull_faces(help3.seam_corners(parts, p))
        tool = 'polyhedron(%s, %s);' % (numbers(points), numbers([f[::-1] for f in faces]))
        body = 'difference() {\nunion() {\n%s\n}\n%s\n}' % (body, tool)
    text = head + 'multmatrix(%s) {\n%s\n}' % (numbers(help3.matrix(p)), body)
    return named(text) if p['facets'] > 0 else text


def volume(p):
    """Of a bent closed one without a gap, from the support functions of both outlines: the area between a convex line
    h and the line h + w is the integral of h w - h' w' + (w^2 - w'^2) / 2, and h runs from one outline to the other."""
    parts, closed = help3.layout(p)
    h, t, side = p['height'], p['t'], 1.0 if p['outside'] else -1.0
    nodes, weights = np.polynomial.legendre.leggauss(40)
    total = 0.0
    for part in parts:
        if part[0] == 'flat':
            continue
        _, t0, t1, fa, fb = part
        for x, weight in zip(nodes, weights):
            th = (t0 + t1) / 2 + x * (t1 - t0) / 2
            u, v = help3.unit(th), help3.unit(th + math.pi / 2)
            a, b = fa(th), fb(th)
            k, dk = -float((b - a) @ u) / h, -float((b - a) @ v) / h
            w = t * math.sqrt(1 + k * k)
            dw = t * k * dk / math.sqrt(1 + k * k)
            mid = (a + b) / 2
            total += weight * (t1 - t0) / 2 * (float(mid @ u) * w - float(mid @ v) * dw + side * (w * w - dw * dw) / 2)
    return h * total
