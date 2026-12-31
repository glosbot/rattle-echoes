# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Lines of constant parameter through a point of a face, cut to the face."""
import math
import types

from judge import Case
from occt import Refused, box, compound, cut, cylinder, cone, sphere, torus, distance, length_of, parts, centre_of, spot

try:
    from OCP.Bnd import Bnd_Box
    from OCP.BRep import BRep_Tool
    from OCP.BRepAdaptor import BRepAdaptor_Surface
    from OCP.BRepAlgoAPI import BRepAlgoAPI_Common
    from OCP.BRepBndLib import BRepBndLib
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeVertex,
                                    BRepBuilderAPI_MakeWire)
    from OCP.BRepPrimAPI import BRepPrimAPI_MakePrism
    from OCP.BRepTools import BRepTools
    from OCP.BRep import BRep_Tool
    from OCP.GeomAbs import GeomAbs_Plane
    from OCP.Geom import Geom_BSplineCurve
    from OCP.GeomAPI import GeomAPI_ProjectPointOnSurf
    from OCP.TColgp import TColgp_Array1OfPnt
    from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
    from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_VERTEX
    from OCP.gp import gp_Pnt, gp_Vec
except ImportError:
    pass        # occt.py says that OpenCascade is missing

NO_SCAD = 'OpenSCAD has no lines on faces'
NEAR = 0.01     # a point this far from the face still counts as on it


def face_at(shape, point):
    """The face that holds the point; a curved one where two do, as at the tip of a cone."""
    vertex = BRepBuilderAPI_MakeVertex(spot(point)).Vertex()
    found = [f for f in parts(shape, TopAbs_FACE) if distance(f, vertex) <= NEAR]
    if not found:
        raise Refused('the point does not lie on the shape')
    curved = [f for f in found if BRepAdaptor_Surface(f).GetType() != GeomAbs_Plane]
    return (curved or found)[0]


def place_of(surface, point):
    found = GeomAPI_ProjectPointOnSurf(spot(point), surface)
    return found.LowerDistanceParameters()


def pieces(edges):
    """How many connected chains the edges make."""
    ends = [[tuple(v.Coord()) for v in (BRep_Tool.Pnt_s(x) for x in parts(e, TopAbs_VERTEX))] for e in edges]
    group = list(range(len(edges)))

    def top(i):
        while group[i] != i:
            i = group[i]
        return i
    for i in range(len(edges)):
        for j in range(i):
            if any(math.dist(a, b) < 1e-5 for a in ends[i] for b in ends[j]):
                group[top(i)] = top(j)
    return len({top(i) for i in range(len(edges))})


def measured(prefix, face, curve, low, high, origin):
    """Number, length, centre and box of what lies on the face, relative to `origin`."""
    found = {prefix + name: 0.0 for name in ('n', 'length', 'x', 'y', 'z', 'lx', 'ly', 'lz', 'hx', 'hy', 'hz')}
    spots = [curve.Value(low + (high - low) * k / 8).Coord() for k in range(9)]
    if max(math.dist(spots[0], p) for p in spots) < 1e-6:
        return found                    # a line that is a point, at a pole or a tip
    edge = BRepBuilderAPI_MakeEdge(curve, low, high).Edge()
    common = BRepAlgoAPI_Common(edge, face)
    common.Build()
    edges = parts(common.Shape(), TopAbs_EDGE)
    if not edges:
        return found
    whole, centre, bounds = 0.0, [0.0, 0.0, 0.0], Bnd_Box()
    for e in edges:
        props = length_of(e)
        whole += props.Mass()
        centre = [c + props.Mass() * x for c, x in zip(centre, centre_of(props))]
        BRepBndLib.AddOptimal_s(e, bounds, False, False)
    bounds.SetGap(0.0)
    limits = bounds.Get()
    found[prefix + 'n'] = pieces(edges)
    found[prefix + 'length'] = whole
    for k, axis in enumerate('xyz'):
        found[prefix + axis] = centre[k] / whole - origin[k]
        found[prefix + 'l' + axis] = limits[k] - origin[k]
        found[prefix + 'h' + axis] = limits[k + 3] - origin[k]
    return found


def lines(shape, point, origin=(0, 0, 0), place=None, gap=False):
    """The lines u and v through a point. On a plane u is the line with a constant x, which runs along y."""
    face = face_at(shape, point)
    surface = BRep_Tool.Surface_s(face)
    u, v = place or place_of(surface, point)
    u0, u1, v0, v1 = BRepTools.UVBounds_s(face)
    along_u, along_v = surface.UIso(u), surface.VIso(v)
    first = (along_u, v0, v1)
    second = (along_v, u0, u1)
    if BRepAdaptor_Surface(face).GetType() == GeomAbs_Plane:
        way = gp_Pnt(), gp_Vec()
        along_u.D1((v0 + v1) / 2, *way)
        if abs(way[1].X()) > abs(way[1].Y()):
            first, second = second, first
    found = {**measured('u_', face, *first, origin), **measured('v_', face, *second, origin)}
    if gap:
        for p in ('u_', 'v_'):
            size = math.dist([found[p + 'l' + a] for a in 'xyz'], [found[p + 'h' + a] for a in 'xyz'])
            found[p + 'gap'] = size - found[p + 'length']
    return found


def straight(prefix, *spans, at):
    """A straight line in the direction `axis` made of the spans (from, to); `at` gives the two other numbers."""
    axis, others = at
    length = sum(b - a for a, b in spans)
    middle = sum((b - a) * (a + b) / 2 for a, b in spans) / length
    low, high = min(a for a, _ in spans), max(b for _, b in spans)
    found = {prefix + 'n': len(spans), prefix + 'length': length}
    for k, name in enumerate('xyz'):
        value = lambda x: x if k == axis else others[k]
        found[prefix + name] = value(middle)
        found[prefix + 'l' + name] = value(low)
        found[prefix + 'h' + name] = value(high)
    return found


def none(prefix):
    return {prefix + n: 0.0 for n in ('n', 'length', 'x', 'y', 'z', 'lx', 'ly', 'lz', 'hx', 'hy', 'hz')}


# Plates


def plate(p):
    shape = box(p.size)
    for x, y, r in p.holes:
        shape = cut(shape, cylinder(r, p.size[2] + 4, (x, y, -2)))
    for x0, y0, x1, y1 in p.slots:
        shape = cut(shape, box((x1 - x0, y1 - y0, p.size[2] + 4), (x0, y0, -2)))
    return shape


def one_hole(p):
    (x, y, r), (w, d, h) = p.holes[0], p.size
    px, py = p.point[0], p.point[1]
    half = math.sqrt(r * r - (py - y) ** 2)
    return {**straight('u_', (0, d), at=(1, (px, 0, h))),
            **straight('v_', (0, x - half), (x + half, w), at=(0, (0, py, h)))}


def two_holes(p):
    w, d, h = p.size
    px, py = p.point[0], p.point[1]
    cuts = []
    for x, y, r in p.holes:
        half = math.sqrt(r * r - (py - y) ** 2)
        cuts.append((x - half, x + half))
    x0, y0, x1, y1 = p.slots[0]
    return {**straight('u_', (0, y0), (y1, d), at=(1, (px, 0, h))),
            **straight('v_', (0, cuts[0][0]), (cuts[0][1], cuts[1][0]), (cuts[1][1], w), at=(0, (0, py, h)))}


# Round walls


def upright(p, r=None):
    point = [a + b for a, b in zip(p.point, getattr(p, 'origin', (0, 0, 0)))]
    body = cylinder(p.r, p.h, getattr(p, 'origin', (0, 0, 0)))
    for axis, z, radius in getattr(p, 'holes', []):
        o = p.origin
        way = (1, 0, 0) if axis == 0 else (0, 1, 0)
        start = [o[0] - 2 * p.r * way[0], o[1] - 2 * p.r * way[1], o[2] + z]
        body = cut(body, cylinder(radius, 4 * p.r, start, way))
    return lines(body, point, p.origin)


def whole_round(prefix, r, z, x0=0.0):
    """A whole circle of radius r around the z axis."""
    found = {prefix + 'n': 1, prefix + 'length': 2 * math.pi * r, prefix + 'x': x0, prefix + 'y': 0.0,
             prefix + 'z': z}
    found.update({prefix + 'lx': x0 - r, prefix + 'ly': -r, prefix + 'lz': z,
                  prefix + 'hx': x0 + r, prefix + 'hy': r, prefix + 'hz': z})
    return found


def arcs(prefix, r, spans, at):
    """Arcs of one circle around the z axis: `spans` in angles, `at` the height of the circle and its middle."""
    z, x0 = at
    spots = []
    for a, b in spans:
        spots += [a, b] + [k * math.pi / 2 for k in range(-8, 9) if a < k * math.pi / 2 < b]
    whole = sum(b - a for a, b in spans)
    found = {prefix + 'n': len(spans), prefix + 'length': r * whole,
             prefix + 'x': x0 + r * sum(math.sin(b) - math.sin(a) for a, b in spans) / whole,
             prefix + 'y': r * sum(math.cos(a) - math.cos(b) for a, b in spans) / whole, prefix + 'z': z}
    xs, ys = [x0 + r * math.cos(a) for a in spots], [r * math.sin(a) for a in spots]
    found.update({prefix + 'lx': min(xs), prefix + 'ly': min(ys), prefix + 'lz': z,
                  prefix + 'hx': max(xs), prefix + 'hy': max(ys), prefix + 'hz': z})
    return found


def beside_hole(p):
    """Level with a hole along x: the straight line is whole, the circle loses both mouths."""
    mouth = math.asin(p.holes[0][2] / p.r)
    x, y, z = p.point
    return {**straight('u_', (0, p.h), at=(2, (x, y, 0))),
            **arcs('v_', p.r, [(mouth, math.pi - mouth), (math.pi + mouth, 2 * math.pi - mouth)], (z, 0))}


def wrap_hole(p):
    """Level with a hole along y: the mouths are at 90 and 270 degrees, and one arc runs over the angle 0."""
    mouth = math.asin(p.holes[0][2] / p.r)
    x, y, z = p.point
    half = math.pi / 2
    return {**straight('u_', (0, p.h), at=(2, (x, y, 0))),
            **arcs('v_', p.r, [(mouth - half, half - mouth), (half + mouth, 3 * half - mouth)], (z, 0))}


def slanted(p):
    r = p.r - (p.r - p.top) * p.point[2] / p.h
    c, s = math.cos(1), math.sin(1)
    found = {'u_n': 1, 'u_length': math.hypot(p.r - p.top, p.h), 'u_x': (p.r + p.top) / 2 * c,
             'u_y': (p.r + p.top) / 2 * s, 'u_z': p.h / 2, 'u_lx': p.top * c, 'u_ly': p.top * s, 'u_lz': 0.0,
             'u_hx': p.r * c, 'u_hy': p.r * s, 'u_hz': p.h}
    return {**found, **whole_round('v_', r, p.point[2])}


def on_ring(p):
    """The round section at 90 degrees and the whole circle around the axis through (0, 23, 4)."""
    v = math.atan2(4, 3)
    z = p.minor * math.sin(v)
    return {'u_n': 1, 'u_length': 2 * math.pi * p.minor, 'u_x': 0.0, 'u_y': p.major, 'u_z': 0.0, 'u_lx': 0.0,
            'u_ly': p.major - p.minor, 'u_lz': -p.minor, 'u_hx': 0.0, 'u_hy': p.major + p.minor, 'u_hz': p.minor,
            **whole_round('v_', p.major + p.minor * math.cos(v), z)}


def on_cut_ring(p):
    gone = math.acos(p.cut / p.major)
    top = on_ring(types.SimpleNamespace(major=p.major, minor=p.minor))
    section = {k: v for k, v in top.items() if k.startswith('u_')}
    return {**section, **arcs('v_', p.major, [(gone, 2 * math.pi - gone)], (p.minor, 0))}


def cut_equator(p):
    gone = math.acos(p.cut / p.r)
    half = {'u_n': 1, 'u_length': math.pi * p.r, 'u_x': 0.0, 'u_y': 2 * p.r / math.pi, 'u_z': 0.0, 'u_lx': 0.0,
            'u_ly': 0.0, 'u_lz': -p.r, 'u_hx': 0.0, 'u_hy': p.r, 'u_hz': p.r}
    return {**half, **arcs('v_', p.r, [(gone, 2 * math.pi - gone)], (0, 0))}


def along_spline(p, t):
    """de Boor on the control points of the case."""
    k = max(i for i in range(3, len(p.points)) if p.knots[i] <= t)
    d = [list(map(float, p.points[j])) for j in range(k - 3, k + 1)]
    for r in range(1, 4):
        for j in range(3, r - 1, -1):
            a = (t - p.knots[j + k - 3]) / (p.knots[j + 1 + k - r] - p.knots[j + k - 3])
            d[j] = [(1 - a) * x + a * y for x, y in zip(d[j - 1], d[j])]
    return d[3]


def through_wall(p):
    """The line up a spline wall at (x, y) loses what lies inside the hole; the values of the line along it are
    left to OpenCascade."""
    t, z = p.place
    x, y = along_spline(p, t)
    hx, hz, r = p.hole
    half = math.sqrt(r * r - (x - hx) ** 2)
    return straight('u_', (0, hz - half), (hz + half, p.h), at=(2, (x, y, 0)))


def plain_cylinder(p):
    x, y, z = p.point
    return {**straight('u_', (0, p.h), at=(2, (x, y, 0))), **whole_round('v_', p.r, z)}


def through_hole(p):
    """The line along the wall at (x, y) meets the hole along x of the radius s at the height c."""
    x, y, z = p.point
    _axis, c, s = p.holes[0]
    half = math.sqrt(s * s - y * y)
    return {**straight('u_', (0, c - half), (c + half, p.h), at=(2, (x, y, 0))), **whole_round('v_', p.r, z)}


def meridian_half(prefix, r, x0=0.0):
    """Half a circle from pole to pole at the angle 0."""
    found = {prefix + 'n': 1, prefix + 'length': math.pi * r, prefix + 'x': x0 + 2 * r / math.pi, prefix + 'y': 0.0,
             prefix + 'z': 0.0}
    found.update({prefix + 'lx': x0, prefix + 'ly': 0.0, prefix + 'lz': -r,
                  prefix + 'hx': x0 + r, prefix + 'hy': 0.0, prefix + 'hz': r})
    return found


def ball(p):
    x, y, z = p.point
    return {**meridian_half('u_', p.r, p.x0), **whole_round('v_', math.hypot(x - p.x0, y), z, p.x0)}


# Spline walls


def bspline(p):
    def array(kind, values):
        result = kind(1, len(values))
        for i, v in enumerate(values):
            result.SetValue(i + 1, v)
        return result
    knots = sorted(set(p.knots))
    points = [gp_Pnt(float(a), float(b), 0.0) for a, b in p.points]
    return Geom_BSplineCurve(array(TColgp_Array1OfPnt, points), array(TColStd_Array1OfReal, [float(k) for k in knots]),
                             array(TColStd_Array1OfInteger, [p.knots.count(k) for k in knots]), 3)


def spline_body(p):
    """The outline pushed up by h: a spline, closed by the straight pieces through `corners`."""
    curve = bspline(p)
    maker = BRepBuilderAPI_MakeWire(BRepBuilderAPI_MakeEdge(curve).Edge())
    ends = [p.points[-1], *p.corners, p.points[0]]
    for a, b in zip(ends, ends[1:]):
        if a != b:
            maker.Add(BRepBuilderAPI_MakeEdge(spot(a), spot(b)).Edge())
    face = BRepBuilderAPI_MakeFace(maker.Wire(), True).Face()
    body = BRepPrimAPI_MakePrism(face, gp_Vec(0, 0, float(p.h))).Shape()
    x, z, r = p.hole
    return cut(body, cylinder(r, 80, (x, -40, z), (0, 1, 0)))


def on_spline(p):
    """The case gives the parameter along the outline and the height: u runs along the outline, v up."""
    t, z = p.place
    q = bspline(p).Value(t)
    point = (q.X(), q.Y(), z)
    found = lines(spline_body(p), point)
    return found


OUTLINE = [[20, 0], [20, 10], [10, 18], [-12, 16], [-20, 0], [-12, -15], [10, -17], [20, -10], [20, 0]]
RING_KNOTS = [0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 6, 6, 6]
OPEN = [[-20, 0], [-12, 10], [0, 4], [12, 14], [20, 6]]
OPEN_KNOTS = [0, 0, 0, 0, 1, 2, 2, 2, 2]


def ball_cut(p):
    return cut(sphere(p.r), box((30, 40, 40), (p.cut, -20, -20)))


CASES = [
    Case('plate_hole', 'One line passes a round hole, the other one is divided by it.',
         dict(size=[40, 30, 4], holes=[[10, 12, 5]], slots=[], point=[30, 15, 4]),
         occt=lambda p: lines(plate(p), p.point), no_scad=NO_SCAD, formula=one_hole),
    Case('two_holes_slot', 'A line through two holes and a slot comes back in three pieces.',
         dict(size=[60, 40, 5], holes=[[15, 20, 4], [45, 20, 6]], slots=[[20, 28, 36, 32]], point=[30, 20, 5]),
         occt=lambda p: lines(plate(p), p.point), no_scad=NO_SCAD, formula=two_holes),
    Case('cylinder', 'A straight line and a whole circle on a round wall.',
         dict(r=10, h=40, point=[7.648421872844885, 6.442176872376911, 13], origin=[0, 0, 0], holes=[]),
         occt=upright, no_scad=NO_SCAD, formula=plain_cylinder),
    Case('cross_hole_through', 'The line along the wall runs through a cross hole.',
         dict(r=10, h=40, point=[9.539392014169456, 3, 5], origin=[0, 0, 0], holes=[[0, 20, 6]]),
         occt=upright, no_scad=NO_SCAD, formula=through_hole),
    Case('cross_hole_beside', 'Level with the cross hole the circle is two arcs and the straight line beside it whole.',
         dict(r=10, h=40, point=[0, 10, 20], origin=[0, 0, 0], holes=[[0, 20, 6]]),
         occt=upright, no_scad=NO_SCAD, formula=beside_hole),
    Case('cross_hole_wrap', 'An arc that runs over the start of the circle is one piece.',
         dict(r=10, h=40, point=[10, 0, 20], origin=[0, 0, 0], holes=[[1, 20, 6]]),
         occt=upright, no_scad=NO_SCAD, formula=wrap_hole),
    Case('cross_hole_far', 'The same as through the hole, but 100 m away from the origin.',
         dict(r=10, h=40, point=[9.539392014169456, 3, 5], origin=[100000, -200000, 30000], holes=[[0, 20, 6]]),
         occt=upright, no_scad=NO_SCAD, formula=through_hole),
    Case('cone', 'On a cone the straight line is slanted.',
         dict(r=12, top=4, h=15, point=[4.75466029163963, 7.40494466630949, 6]),
         occt=lambda p: lines(cone(p.r, p.top, p.h), p.point), no_scad=NO_SCAD, formula=slanted),
    Case('cone_tip', 'In the tip of a cone the circle is a point, and the straight line at the angle 0 comes back.',
         dict(r=6, h=8, point=[0, 0, 8]),
         occt=lambda p: lines(cone(p.r, 0, p.h), p.point, place=(0.0, math.hypot(p.r, p.h))), no_scad=NO_SCAD,
         formula=lambda p: {**{'u_n': 1, 'u_length': 10.0, 'u_x': 3.0, 'u_y': 0.0, 'u_z': 4.0, 'u_lx': 0.0,
                               'u_ly': 0.0, 'u_lz': 0.0, 'u_hx': 6.0, 'u_hy': 0.0, 'u_hz': 8.0}, **none('v_')}),
    Case('ball', 'Half a circle from pole to pole and a circle of latitude.',
         dict(r=8, x0=5, point=[9.8, 0, 6.4]),
         occt=lambda p: lines(sphere(p.r, (p.x0, 0, 0)), p.point), no_scad=NO_SCAD, formula=ball),
    Case('ball_pole', 'At a pole the circle of latitude is a point.',
         dict(r=8, x0=5, point=[5, 0, 8]),
         occt=lambda p: lines(sphere(p.r, (p.x0, 0, 0)), p.point, place=(0.0, math.pi / 2)), no_scad=NO_SCAD,
         formula=lambda p: {**meridian_half('u_', p.r, p.x0), **none('v_')}),
    Case('ball_cut_meridian', 'A plane cuts the ball, and the meridian at the angle 0 is left in two pieces.',
         dict(r=10, cut=6, point=[3.420201433256689, 0, 9.396926207859083]),
         occt=lambda p: lines(ball_cut(p), p.point), no_scad=NO_SCAD),
    Case('ball_cut_equator', 'The equator of the cut ball is one arc, the meridian beside the cut is whole.',
         dict(r=10, cut=6, point=[0, 10, 0]),
         occt=lambda p: lines(ball_cut(p), p.point), no_scad=NO_SCAD, formula=cut_equator),
    Case('ring', 'The round section and the circle around the axis of a ring.',
         dict(major=20, minor=5, point=[0, 23, 4]),
         occt=lambda p: lines(torus(p.major, p.minor), p.point), no_scad=NO_SCAD, formula=on_ring),
    Case('ring_cut', 'A ring with one side cut away: the circle around it becomes one arc over the angle 0.',
         dict(major=20, minor=5, cut=18, point=[0, 20, 5]),
         occt=lambda p: lines(cut(torus(p.major, p.minor), box((30, 60, 20), (p.cut, -30, -10))), p.point),
         no_scad=NO_SCAD, formula=on_cut_ring),
    Case('spline_wall_hole', 'A round hole through a free wall: both lines through it are divided.',
         dict(points=OPEN, knots=OPEN_KNOTS, corners=[[20, -10], [-20, -10]], h=20, hole=[5, 10, 3],
              place=[1.25, 3]),
         occt=on_spline, no_scad=NO_SCAD, formula=through_wall),
    Case('spline_wall_beside', 'Level with the hole the line along the wall is divided, and the line up the wall beside it is whole.',
         dict(points=OPEN, knots=OPEN_KNOTS, corners=[[20, -10], [-20, -10]], h=20, hole=[5, 10, 3],
              place=[0.4, 10]),
         occt=on_spline, no_scad=NO_SCAD),
    Case('closed_spline_seam', 'On a wall that closes on itself a piece runs over the seam and is still one.',
         dict(points=OUTLINE, knots=RING_KNOTS, corners=[], h=20, hole=[0, 10, 4], place=[0.5, 10]),
         occt=on_spline, no_scad=NO_SCAD),
    Case('closed_spline_above', 'Above the holes the closed line is one whole piece.',
         dict(points=OUTLINE, knots=RING_KNOTS, corners=[], h=20, hole=[0, 10, 4], place=[2.5, 17]),
         occt=on_spline, no_scad=NO_SCAD),
    Case('tiny_on_huge', 'A hole of 0.6 mm in a plate of 3 m divides the line that passes 0.1 mm beside its middle.',
         dict(size=[3000, 2000, 10], holes=[[1500, 1000, 0.3]], slots=[], point=[700, 1000.1, 10]),
         occt=lambda p: lines(plate(p), p.point, gap=True), no_scad=NO_SCAD),
    Case('beside_the_face', 'A point 0.5 mm above the plate has no lines.',
         dict(size=[40, 30, 4], holes=[[10, 12, 5]], slots=[], point=[30, 15, 4.5]),
         occt=lambda p: lines(plate(p), p.point), refused=True),
    Case('in_the_hole', 'A point in the hole of the plate lies on no face.',
         dict(size=[40, 30, 4], holes=[[10, 12, 5]], slots=[], point=[10, 12, 4]),
         occt=lambda p: lines(plate(p), p.point), refused=True),
]
