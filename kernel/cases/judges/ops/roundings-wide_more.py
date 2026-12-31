# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Roundings beside flat cones, at sharp and flat angles, tiny and far away, and what has to be refused."""
import math
from math import pi

from judge import Case
from occt import box, cylinder, edges, extrude, fillet, moved, near, polygon, revolve, turned

# A case is a cross-section (a polygon in x and y, against the clock) with one of its corners rounded. `long` is the
# length of a prism; without it the section is turned around the axis, x being the radius and y the height.

SCAD = '''
n = len(profile); V = profile[corner];
a = (profile[(corner + n - 1) % n] - V) / norm(profile[(corner + n - 1) % n] - V);
b = (profile[(corner + 1) % n] - V) / norm(profile[(corner + 1) % n] - V);
open = atan2(abs(a[0] * b[1] - a[1] * b[0]), a * b);
C = V + (a + b) / norm(a + b) * r / sin(open / 2);
P1 = V + a * r / tan(open / 2); P2 = V + b * r / tan(open / 2);
s = atan2(P1[1] - C[1], P1[0] - C[0]); e = atan2(P2[1] - C[1], P2[0] - C[0]);
d = e - s > 180 ? e - s - 360 : e - s < -180 ? e - s + 360 : e - s;
m = $fn / 4;
points = concat([for (i = [0:1:corner - 1]) profile[i]],
    [for (k = [0:m]) C + r * [cos(s + d * k / m), sin(s + d * k / m)]],
    [for (i = [corner + 1:1:n - 1]) profile[i]]);
'''
# OpenSCAD moves the corners of a flat drawing on a coarse grid before it raises or turns it, which shows on slivers: so
# the drawing is made 1000 times as large and shrunk afterwards.
TURNED_SCAD = SCAD + 'scale(0.001) rotate_extrude() polygon(points * 1000);'
RAISE = 'scale([0.001, 0.001, 1]) linear_extrude(long) polygon(points * 1000);'
PRISM_SCAD = SCAD + 'translate([0, 0, low]) ' + RAISE


def unit(x, y):
    size = math.hypot(x, y)
    return x / size, y / size


def section(p):
    """The volume of the body: the polygon, less or more what the ball leaves in the corner (Pappus around an axis)."""
    pts, i, r = p.profile, p.corner, p.r
    around = not hasattr(p, 'long')
    volume = 0.0
    for (x0, y0), (x1, y1) in zip(pts, pts[1:] + pts[:1]):
        cross = x0 * y1 - x1 * y0
        volume += cross / 2 * (2 * pi * (x0 + x1) / 3 if around else p.long)
    v, before, after = pts[i], pts[i - 1], pts[(i + 1) % len(pts)]
    a, b = unit(before[0] - v[0], before[1] - v[1]), unit(after[0] - v[0], after[1] - v[1])
    open_ = math.atan2(abs(a[0] * b[1] - a[1] * b[0]), a[0] * b[0] + a[1] * b[1])
    convex = (v[0] - before[0]) * (after[1] - v[1]) - (v[1] - before[1]) * (after[0] - v[0]) > 0
    half = open_ / 2
    tangent, far, bend = r / math.tan(half), r / math.sin(half), pi - open_
    kites, fan = tangent * r, r * r * bend / 2
    area = kites - fan
    moment = (kites * (tangent * math.cos(half) + far) / 3
              - fan * (far - 4 * r * math.sin(bend / 2) / (3 * bend)))
    u = unit(a[0] + b[0], a[1] + b[1])
    piece = 2 * pi * (v[0] * area + u[0] * moment) if around else area * p.long
    return {'volume': volume + (-piece if convex else piece), 'bodies': 1}


def plain(p):
    """OpenCascade rounds these itself."""
    v = p.profile[p.corner]
    if hasattr(p, 'long'):
        low = getattr(p, 'low', 0)
        body = extrude(polygon([(x, y, low) for x, y in p.profile]), p.long)
        chosen = edges(body, lambda x, y, z: near(x, v[0], 1e-6) and near(y, v[1], 1e-6))
    else:
        body = revolve(polygon([(x, 0, y) for x, y in p.profile]))
        chosen = [e for e in edges(body) if on_circle(e, v)]
    body = fillet(body, p.r, chosen)
    if hasattr(p, 'axis'):
        body = turned(body, p.angle, p.axis)
    return body


def on_circle(edge, v):
    from OCP.BRepAdaptor import BRepAdaptor_Curve
    curve = BRepAdaptor_Curve(edge)
    a, b = curve.FirstParameter(), curve.LastParameter()
    spots = [curve.Value(a + (b - a) * k / 4) for k in range(5)]
    return all(near(q.Z(), v[1], 1e-5) and near(math.hypot(q.X(), q.Y()), v[0], 1e-5) for q in spots)


def by_hand(p):
    """The section with its arc drawn here, then raised or turned: OpenCascade's own rounding takes faces that meet with
    less than a few degrees for smooth and finds no edge."""
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire)
    from OCP.GC import GC_MakeArcOfCircle
    from OCP.gp import gp_Pnt
    pts, i = p.profile, p.corner
    v, before, after = pts[i], pts[i - 1], pts[(i + 1) % len(pts)]
    a, b = unit(before[0] - v[0], before[1] - v[1]), unit(after[0] - v[0], after[1] - v[1])
    half = math.atan2(abs(a[0] * b[1] - a[1] * b[0]), a[0] * b[0] + a[1] * b[1]) / 2
    u = unit(a[0] + b[0], a[1] + b[1])
    on = lambda d, way: (v[0] + d * way[0], v[1] + d * way[1])
    one, two = on(p.r / math.tan(half), a), on(p.r / math.tan(half), b)
    middle = on(p.r / math.sin(half) - p.r, u)
    place = (lambda q: gp_Pnt(q[0], q[1], 0)) if hasattr(p, 'long') else (lambda q: gp_Pnt(q[0], 0, q[1]))
    wire = BRepBuilderAPI_MakeWire()
    ring = [two] + pts[i + 1:] + pts[:i] + [one]
    for start, end in zip(ring, ring[1:]):
        wire.Add(BRepBuilderAPI_MakeEdge(place(start), place(end)).Edge())
    wire.Add(BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(place(one), place(middle), place(two)).Value()).Edge())
    face = BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()
    return extrude(face, p.long) if hasattr(p, 'long') else revolve(face)


def case(name, why, profile, corner, r, made=plain, no_scad=None, **more):
    given = dict(profile=profile, corner=corner, r=r)
    given.update({k: more.pop(k) for k in ('long', 'low', 'axis', 'angle') if k in more})
    scad = PRISM_SCAD if 'long' in given else TURNED_SCAD
    if 'long' in given and 'low' not in given:
        given['low'] = 0
    if 'axis' in given:
        scad = SCAD + 'rotate(a = angle, v = axis) ' + RAISE
    return Case(name, why, given, occt=made, scad=None if no_scad else scad, no_scad=no_scad, formula=section, **more)


def cone_top(slope):
    return 8 + 10 * math.tan(math.radians(slope))


def cone_rim(name, slope, r, **more):
    return case('cone_rim_' + name, 'The rim of a disc whose top is a cone of %g degrees.' % slope,
                [[0, 0], [10, 0], [10, 8], [0, cone_top(slope)]], 2, r, **more)


def cone_pin(name, slope, r):
    foot = 8 + 7 * math.tan(math.radians(slope))
    return case('cone_pin_' + name, 'A pin of radius 3 on a cone of %g degrees.' % slope,
                [[0, 0], [10, 0], [10, 8], [3, foot], [3, 20], [0, 20]], 3, r)


def wedge(open_):
    """A corner of `open_` degrees at the origin, its first face along x."""
    a = math.radians(open_)
    c, s = 30 * math.cos(a), 30 * math.sin(a)
    if open_ <= 120:
        return [[0, 0], [30, 0], [c, s]]
    return [[0, 0], [30, 0], [30, s + 1], [c, s + 1], [c, s]]      # thin, so that the facets show


def straight(name, why, open_, r, **more):
    return case('angle_' + name, why, wedge(open_), 0, r, long=more.pop('long', 40), **more)


def knife(name, slope, r):
    return case('angle_knife_' + name, 'The knife rim of a turned disc, %g degrees.' % slope,
                [[0, 0], [10, 0], [0, 10 * math.tan(math.radians(slope))]], 1, r)


def blunt(name, open_, r, **more):
    top = 10 - 8 * math.tan(math.radians(180 - open_))
    return case('angle_rim_' + name, 'A rim of %g degrees, where a cylinder goes on as a flat cone.' % open_,
                [[0, 0], [10, 0], [10, 8], [top, 16], [0, 16]], 2, r, **more)


def refused(name, why, body, pick, r):
    def made(p):
        shape = body()
        return fillet(shape, p.r, edges(shape, pick))
    return Case(name, why, dict(r=r), occt=made, refused=True)


def smooth_block():
    """A block whose edge is rounded already: the line at y = 3 on its top is smooth."""
    body = box((40, 30, 20))
    return fillet(body, 3, edges(body, lambda x, y, z: near(y, 0) and near(z, 20)))


def top_edge(height, y=0):
    return lambda x, yy, z: near(yy, y) and near(z, height) and near(x, 20)


CASES = [
    cone_rim('faint', 0.05, 5),
    cone_rim('fifth', 0.2, 1),
    cone_rim('one', 1, 2),
    cone_rim('three', 3, 5),
    cone_rim('down_half', -0.5, 2),
    cone_rim('down_two', -2, 5, fn=(96, 192, 384)),
    cone_pin('faint', 0.05, 2),
    cone_pin('one', 1, 5),
    cone_pin('three', 3, 2),
    cone_pin('down_two', -2, 1),

    straight('tenth', 'Faces that meet with 0.1 degrees.', 0.1, 25 * math.tan(math.radians(0.05))),
    straight('one', 'Faces that meet with 1 degree.', 1, 5 * math.tan(math.radians(0.5))),
    straight('twenty', 'Faces that meet with 20 degrees.', 20, 1),
    straight('sixty', 'Faces that meet with 60 degrees.', 60, 4),
    straight('obtuse', 'Faces that meet with 120 degrees.', 120, 6),
    straight('flat_170', 'Faces that meet with 170 degrees.', 170, 30),
    straight('flat_178', 'Faces that meet with 178 degrees.', 178, 200, made=by_hand),
    straight('flat_almost', 'Faces that meet with 178.9 degrees; from 179 on they count as smooth.', 178.9, 400, made=by_hand),
    knife('half', 0.5, 2 * math.tan(math.radians(0.25))),
    knife('two', 2, 2 * math.tan(math.radians(1))),
    knife('ten', 10, 2 * math.tan(math.radians(5))),
    blunt('170', 170, 3),
    blunt('178', 178, 10, made=by_hand),
    straight('turned', 'An edge of 20 degrees that lies along no axis.', 20, 1, axis=[1, 2, 3], angle=35),
    case('angle_tiny_radius', 'A ball of 0.01 on a block of 1000.', [[0, 0], [1000, 0], [1000, 1000], [0, 1000]], 0,
         0.01, long=1000, no_scad='the facets of an arc of 0.01 do not show beside a volume of 1e9'),
    case('angle_far', 'A rounding 10 m from the origin.',
         [[10000, 10000], [10030, 10000], [10030, 10020], [10000, 10020]], 0, 3, long=40, low=10000),

    refused('refused_thin_plate', 'A plate 5 thick and a ball of 6: no face is left for it to rest on.',
            lambda: box((40, 30, 5)), top_edge(5), 6),
    refused('refused_radius_zero', 'A ball of no size.', lambda: box((40, 30, 20)), top_edge(20), 0),
    refused('refused_smooth_edge', 'The line where a rounding goes over into a face is no edge to round.',
            smooth_block, top_edge(20, 3), 2),
    refused('refused_disc', 'A ball larger than the disc.', lambda: cylinder(10, 20),
            lambda x, y, z: near(z, 20), 11),
]
