# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Roundings: edges that turn from inner to outer, radii larger than a corner, different and changing radii."""
import math
from math import pi

from judge import Case
from occt import box, common, cut, cylinder, done, edges, fillet, join, moved, near, revolve, turned

try:
    from OCP.Approx import Approx_ParametrizationType
    from OCP.BRepAdaptor import BRepAdaptor_Curve
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon,
                                    BRepBuilderAPI_MakeWire,
                                    BRepBuilderAPI_Transform)
    from OCP.BRepFilletAPI import BRepFilletAPI_MakeFillet
    from OCP.BRepOffsetAPI import BRepOffsetAPI_ThruSections
    from OCP.BRepPrimAPI import BRepPrimAPI_MakeRevol
    from OCP.GC import GC_MakeArcOfCircle
    from OCP.gp import gp_Ax1, gp_Dir, gp_Pnt
except ImportError:
    pass    # judge.py says so; OpenSCAD can judge alone

# What a ball leaves in a corner of 90 degrees, and how far its centre of area is from each face, both for radius 1.
AREA = 1 - pi / 4
ARM = (10 - 3 * pi) / (12 - 3 * pi)


def cross(r):
    return AREA * r * r


def integral(a, b, f, steps=4000):
    h = (b - a) / steps
    return sum((f(a + i * h) + 4 * f(a + (i + .5) * h) + f(a + (i + 1) * h)) * h / 6 for i in range(steps))


def volume_of(shape):
    from occt import measure
    return measure(shape)['volume']


# ---- a) a chain that is inner in one part and outer in another ----

def plate_block():
    plate = box((20, 30, 10), (-20, -15, 0))
    plate = fillet(plate, 3, edges(plate, lambda x, y, z: near(x, 0) and near(z, 10)))
    return join(plate, box((30, 8, 12), (-20, -8, 4)))


def feet(body, sides):
    """The inner edges at the foot of the block, in the planes y = 0 and, with two sides, y = -8."""
    def pick(x, y, z):
        if not any(near(y, side) for side in sides):
            return False
        top = near(z, 10) and x < -3
        bend = -3 < x < 0 and z > 7
        down = near(x, 0) and 4 < z < 7
        return top or bend or down
    return edges(body, pick)


def under(body, sides):
    """The outer edges under the block, where it stands out over the plate."""
    return edges(body, lambda x, y, z: near(z, 4) and x > 0.1 and any(near(y, side) for side in sides))


def one_part(body, r, chosen):
    return fillet(body, r, chosen(body))


def parts_apart(body, r, inner, outer):
    """Each part is rounded as if the other one were not there: what one adds is added, what the other takes is taken."""
    added = fillet(body, r, inner(body))
    lost = cut(body, fillet(body, r, outer(body)))
    return cut(added, lost)


def mixed(p, sides=(0,)):
    return parts_apart(plate_block(), p.r, lambda b: feet(b, sides), lambda b: under(b, sides))


def plate_block_volume():
    plate = 20 * 30 * 10 - cross(3) * 30
    return plate + 30 * 8 * 12 - (20 * 8 * 6 - cross(3) * 8)


def foot_adds(r):
    """Lines of 17 and 3, and a quarter circle of radius 3 around which the rounding runs outside."""
    return 20 * cross(r) + pi / 2 * (3 + ARM * r) * cross(r)


def mixed_formula(r, sides=1, inner=True, outer=True):
    return {'volume': plate_block_volume() + sides * (inner * foot_adds(r) - outer * 10 * cross(r)), 'bodies': 1}


def tab_disc():
    """A disc whose upper edge at the height 4 runs up a cone, and a tab whose upper side is level with that edge."""
    high = 4 + 4 * math.tan(pi / 6)
    outline = [(0, 0, 0), (10, 0, 0), (10, 0, 4), (6, 0, high), (0, 0, high)]
    maker = BRepBuilderAPI_MakePolygon()
    for point in outline:
        maker.Add(gp_Pnt(*map(float, point)))
    maker.Close()
    disc = revolve(BRepBuilderAPI_MakeFace(maker.Wire()).Face())
    return join(disc, box((4, 6, 4), (-2, 7, 0)))


def rim_of_tab(body, along_tab):
    def on_rim(edge):
        curve = BRepAdaptor_Curve(edge)
        a, b = curve.FirstParameter(), curve.LastParameter()
        spots = [curve.Value(a + (b - a) * k / 4) for k in range(5)]
        if not all(near(q.Z(), 4, 1e-5) and near(math.hypot(q.X(), q.Y()), 10, 1e-5) for q in spots):
            return False
        return (abs(spots[2].X()) < 2.01 and spots[2].Y() > 0) == along_tab
    return [e for e in edges(body) if on_rim(e)]


def tab_judged(p):
    body = tab_disc()
    added = fillet(body, p.r, rim_of_tab(body, True))
    taken = fillet(body, p.r, rim_of_tab(body, False))
    return {'volume': volume_of(added) + volume_of(taken) - volume_of(body)}


def tab_formula(p):
    """The sums of tests/edges/corners.rs, over the cross-section by the distance from the axis."""
    r, rise, half = p.r, pi / 6, 2.0
    along = lambda at: at * 2 * math.asin(half / at)
    around = lambda at: at * 2 * pi - along(at)
    x, z = 10 - r, 4 - r * math.tan(rise)

    def outer(t):
        at = x + r * math.cos(t)
        return (4 + (10 - at) * math.tan(rise) - z - r * math.sin(t)) * around(at) * r * math.sin(t)
    reach = r * math.tan(rise / 2)
    ix, iz = 10 + reach, 4 + r

    def inner(t):
        at = ix - r * math.sin(t)
        return (iz - r * math.cos(t) - 4 - max(10 - at, 0) * math.tan(rise)) * along(at) * r * math.cos(t)
    edge = math.asin(reach / r)
    taken = integral(0, pi / 2 - rise, outer)
    added = integral(0, edge, inner) + integral(edge, rise, inner)
    return {'volume': volume_of(tab_disc()) - taken + added}


def ring_disc():
    disc = cylinder(20, 10)
    disc = fillet(disc, 3, edges(disc, lambda x, y, z: near(z, 10)))
    ring = cut(cylinder(6, 10, (17, 0, 4)), cylinder(4, 12, (17, 0, 3)))
    return join(disc, ring)


def ring_edges(body, radius, below):
    """The edges at the outer wall of the ring: its foot on the disc, or the arcs under it beside the disc."""
    def on(edge):
        curve = BRepAdaptor_Curve(edge)
        a, b = curve.FirstParameter(), curve.LastParameter()
        spots = [curve.Value(a + (b - a) * k / 4) for k in range(5)]
        if not all(near(math.hypot(q.X() - 17, q.Y()), radius, 1e-3) for q in spots):
            return False
        if below:
            return all(near(q.Z(), 4) for q in spots)
        inside = all(math.hypot(q.X(), q.Y()) <= 20 + 1e-4 and q.Z() > 3.99 for q in spots)
        return inside and not all(near(q.Z(), 4) for q in spots)
    return [e for e in edges(body) if on(e)]


def ring_judged(p, parts):
    """The volume: each part alone by OpenCascade, and both together as the two changes added. The areas of the parts
    cannot be added, because the one rounding cuts off the faces of the other."""
    body = ring_disc()
    volume = volume_of(body)
    for below, wanted in ((False, 'inner'), (True, 'outer')):
        if wanted in parts:
            volume += volume_of(fillet(body, p.r, ring_edges(body, 6, below))) - volume_of(body)
    return {'volume': volume}


# ---- b) a radius larger than that of the corner ----

def corner_tool(corner, size, radius, r):
    """What a ball of radius r takes beyond the inset walls at a corner of radius `radius` < r: what lies outside of
    a circle whose radius shrinks towards the top, turned a quarter about the axis of the corner."""
    (sx, sy), (width, depth, high) = corner, size
    big, top = 2 * radius + 1, high - r + math.sqrt(radius * (2 * r - radius))
    centre, low = radius - r, high - r
    mid = math.asin(min(1.0, (top - low) / r)) / 2
    start, between = gp_Pnt(radius, 0, low), gp_Pnt(centre + r * math.cos(mid), 0, low + r * math.sin(mid))
    end, up = gp_Pnt(0, 0, top), gp_Pnt(0, 0, high + 1)
    arc = BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(start, between, end).Value()).Edge()
    far, low_far = gp_Pnt(big, 0, high + 1), gp_Pnt(big, 0, low)
    wire = BRepBuilderAPI_MakeWire()
    wire.Add(arc)
    for a, b in ((end, up), (up, far), (far, low_far), (low_far, start)):
        wire.Add(BRepBuilderAPI_MakeEdge(a, b).Edge())
    face = BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()
    axis = gp_Ax1(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1))
    tool = done(BRepPrimAPI_MakeRevol(face, axis, pi / 2), 'corner')
    start_angle = {(1, 1): 0, (-1, 1): 90, (-1, -1): 180, (1, -1): 270}[(sx, sy)]
    cx = width - radius if sx > 0 else radius
    cy = depth - radius if sy > 0 else radius
    return moved(turned(tool, start_angle), (cx, cy, 0))


CORNERS = [(-1, -1), (1, -1), (1, 1), (-1, 1)]      # as `corners`: (0,0), (X,0), (X,Y), (0,Y)


def rounded_plate(size, corners):
    """A plate with rounded upright edges, a radius for each corner."""
    body = box(size)
    maker = BRepFilletAPI_MakeFillet(body)
    for (sx, sy), radius in zip(CORNERS, corners):
        x, y = size[0] if sx > 0 else 0, size[1] if sy > 0 else 0
        for edge in edges(body, lambda a, b, c: near(a, x) and near(b, y)):
            maker.Add(float(radius), edge)
    return done(maker, 'plate')


def wide_plate(size, corners, r):
    """The upper rim rounded with r. Up to the corner radius OpenCascade does it itself; a larger r it rounds into
    another shape, so it is built from what stands: both pairs of walls rounded, the plate, and less at each corner."""
    plate = rounded_plate(size, corners)
    if all(r <= radius for radius in corners):
        return fillet(plate, r, edges(plate, lambda x, y, z: near(z, size[2])))
    for axis in (0, 1):
        walls = box(size)
        side = size[axis]
        walls = fillet(walls, r, edges(walls, lambda x, y, z: near(z, size[2]) and
                                       (near((x, y)[axis], 0) or near((x, y)[axis], side))))
        plate = common(plate, walls)
    for corner, radius in zip(CORNERS, corners):
        if radius < r:
            plate = cut(plate, corner_tool(corner, size, radius, r))
        else:
            # Where the corner is round enough, the ball makes a part of a torus: take what lies above it there.
            plate = cut(plate, torus_tool(corner, size, radius, r))
    return plate


def torus_tool(corner, size, radius, r):
    """What a rounding with r <= radius takes at one corner: the square beside the arc, turned about its axis."""
    (sx, sy), (width, depth, high) = corner, size
    centre, low, big = radius - r, high - r, radius + 1
    a, m = gp_Pnt(radius, 0, low), gp_Pnt(centre + r * math.cos(pi / 4), 0, low + r * math.sin(pi / 4))
    b = gp_Pnt(centre, 0, high)
    wire = BRepBuilderAPI_MakeWire()
    wire.Add(BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(a, m, b).Value()).Edge())
    top, far, low_far = gp_Pnt(centre, 0, high + 1), gp_Pnt(big, 0, high + 1), gp_Pnt(big, 0, low)
    for one, two in ((b, top), (top, far), (far, low_far), (low_far, a)):
        wire.Add(BRepBuilderAPI_MakeEdge(one, two).Edge())
    face = BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()
    tool = done(BRepPrimAPI_MakeRevol(face, gp_Ax1(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1)), pi / 2), 'ring')
    start_angle = {(1, 1): 0, (-1, 1): 90, (-1, -1): 180, (1, -1): 270}[(sx, sy)]
    cx = width - radius if sx > 0 else radius
    cy = depth - radius if sy > 0 else radius
    return moved(turned(tool, start_angle), (cx, cy, 0))


def lost_at_rim(size, corners, r):
    """The volume that a rounding of the upper rim takes: the area of the outline at each inset, summed."""
    def area(s):
        return (size[0] - 2 * s) * (size[1] - 2 * s) - corners_area(corners, s)

    def at(a):
        s = r * (1 - math.sin(a))
        return (area(0) - area(s)) * r * math.sin(a)
    kinks = sorted(math.asin(1 - radius / r) for radius in corners if radius < r)
    ends = [0, *kinks, pi / 2]
    return sum(integral(a, b, at) for a, b in zip(ends, ends[1:]) if b > a)


def corners_area(corners, s):
    return sum((4 - pi) / 4 * max(radius - s, 0) ** 2 for radius in corners)


def wide_formula(p):
    size = p.size
    base = size[0] * size[1] - corners_area(p.corners, 0)
    return {'volume': base * size[2] - lost_at_rim(size, p.corners, p.r), 'bodies': 1}


def pocket_formula(p):
    hole, depth = p.size, p.block[2] - p.at[2]     # the tool is higher than the pocket is deep
    base = hole[0] * hole[1] - corners_area(p.corners, 0)
    return {'volume': p.block[0] * p.block[1] * p.block[2] - (base * depth - lost_at_rim(hole, p.corners, p.r)),
            'bodies': 1}


def mirrored_down(shape, at):
    """The plate upside down, its upper face at `at`: the rounded rim becomes the floor of a pocket."""
    from OCP.gp import gp_Ax2, gp_Trsf
    change = gp_Trsf()
    change.SetMirror(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1)))
    return moved(BRepBuilderAPI_Transform(shape, change, True).Shape(), at)


def wide_pocket(p):
    hole = mirrored_down(wide_plate(p.size, p.corners, p.r), (p.at[0], p.at[1], p.at[2] + p.size[2]))
    return cut(box(p.block), hole)


# The outline at the inset s, with a corner that is sharp where the radius is used up. `$fn / 4` steps in a quarter.
LAYERS = '''
n = $fn / 4; eps = 0.00001; X = size[0]; Y = size[1]; H = size[2];
module layer(s) {
    function at(i, k) = let(R = corners[i], m = max(R, s), rho = max(R - s, 0),
        c = i == 0 ? [m, m] : i == 1 ? [X - m, m] : i == 2 ? [X - m, Y - m] : [m, Y - m],
        a = 180 + 90 * i + 90 * k / n) c + rho * [cos(a), sin(a)];
    hull() polygon([for (i = [0:3], k = [0:n]) at(i, k)]);
}
module rim() {
    hull() {
        linear_extrude(H - r) layer(0);
        for (a = concat([for (k = [0:n]) 90 * k / n], [for (R = corners) if (R < r) asin(1 - R / r)]))
            translate([0, 0, H - r * (1 - cos(a)) - eps]) linear_extrude(eps) layer(r * (1 - sin(a)));
    }
}
'''
WIDE_SCAD = LAYERS + 'rim();'
POCKET_SCAD = LAYERS + '''difference() {
    cube(block);
    translate([at[0], at[1], at[2] + size[2]]) mirror([0, 0, 1]) rim();
}'''


def wide(name, why, size, corners, r, **more):
    return Case(name, why, dict(size=size, corners=corners, r=r), occt=lambda p: wide_plate(p.size, p.corners, p.r),
                scad=WIDE_SCAD, formula=wide_formula, **more)


def pocket(name, why, corners, r, **more):
    return Case(name, why, dict(block=[30, 40, 12], size=[20, 30, 10], at=[5, 5, 4], corners=corners, r=r),
                occt=wide_pocket, scad=POCKET_SCAD, formula=pocket_formula, **more)


# ---- c) three radii that meet in a corner ----

def upright(body, x, y):
    return edges(body, lambda a, b, c: near(a, x) and near(b, y))


def top_chain(body, x, y, z, r1):
    """The two upper edges that meet the rounded upright, with the arc between them."""
    def pick(a, b, c):
        return near(c, z) and (near(a, x, 1e-6) or near(b, y, 1e-6) or (a > x - r1 and b > y - r1))
    return edges(body, pick)


def unequal_box(p):
    """Two steps: the large radius first, then the two small ones along line, arc and line."""
    (X, Y, Z), body = p.size, box(p.size)
    body = fillet(body, p.r1, upright(body, X, Y))
    return fillet(body, p.r2, top_chain(body, X, Y, Z, p.r1))


def unequal_loss(h, one, two, r1, r2):
    """`one` and `two` are the lengths of the upper edges, up to the sharp corner."""
    return h * cross(r1) + (one + two - 2 * r1) * cross(r2) + pi / 2 * (r1 - ARM * r2) * cross(r2)


def unequal_formula(p):
    X, Y, Z = p.size
    return {'volume': X * Y * Z - unequal_loss(Z, X, Y, p.r1, p.r2), 'bodies': 1}


def spline_sections(r, path, e=0.4):
    """One section of what a ball takes (or adds): the arc through the two places where it rests, and a margin of e
    into the two faces and past the corner."""
    c, u, w = path
    add = lambda *terms: gp_Pnt(*(c[i] + sum(k * v[i] for k, v in terms) for i in range(3)))
    on_w, on_u = add((r, w)), add((r, u))
    middle = add((r * (1 - math.sqrt(.5)), u), (r * (1 - math.sqrt(.5)), w))
    wire = BRepBuilderAPI_MakeWire()
    wire.Add(BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(on_u, middle, on_w).Value()).Edge())
    corners = [on_w, add((r, w), (-e, u)), add((-e, u), (-e, w)), add((r, u), (-e, w)), on_u]
    for a, b in zip(corners, corners[1:]):
        wire.Add(BRepBuilderAPI_MakeEdge(a, b).Edge())
    return wire.Wire()


def loft(wires, ruled=False, closed=False, even=False):
    maker = BRepOffsetAPI_ThruSections(True, ruled)
    for wire in wires:
        maker.AddWire(wire)
    if closed:
        maker.AddWire(wires[0])
    maker.CheckCompatibility(False)
    if even:    # equal steps of the parameter from section to section
        maker.SetParType(Approx_ParametrizationType.Approx_IsoParametric)
    return done(maker, 'loft')


def along_edge(segments, law, adds=False, body=None, closed=False, count=64, extend=0.5, even=False):
    """The body after a rounding whose radius is `law(share of the length)`. `segments` are (length, place) with
    place(s) -> (point on the edge, direction into the one face, into the other) for s from 0 to 1. Each cross-section
    stands square to the edge. Outer edges: the lofted solid is taken away; inner ones: it is added."""
    total = sum(length for length, _ in segments)
    tools, walked = [], 0.0
    for number, (length, place) in enumerate(segments):
        wires = [spline_sections(law((walked + length * k / count) / total), place(k / count))
                 for k in range(count + (0 if closed else 1))]
        tools.append(loft(wires, closed=closed, even=even))
        for end, sign, share in ((0, -1, 0.0), (1, 1, 1.0)):
            flat = (number == 0 and end == 0) or (number == len(segments) - 1 and end == 1)
            if closed or adds or not flat or not extend:
                continue
            # Past the end of an open chain, to cut through the face across. The radius keeps its slope there.
            step = 1e-6
            slope = (law(share) - law(share - sign * step)) / (sign * step) / total
            c, u, w = place(end)
            d = place(end + sign * 1e-4)[0]
            along = [(d[i] - c[i]) / (1e-4 * length) * sign * sign for i in range(3)]
            beyond = tuple(c[i] + along[i] * extend for i in range(3))
            r = law(share) + slope * sign * extend
            here = spline_sections(law(share), (c, u, w))
            there = spline_sections(r, (beyond, u, w))
            tools.append(loft([here, there] if sign > 0 else [there, here], ruled=True))
        walked += length
    for tool in tools:
        body = join(body, tool) if adds else cut(body, tool)
    return body


def straight(a, b, u, w):
    length = math.dist(a, b)
    return length, lambda s: (tuple(a[i] + (b[i] - a[i]) * s for i in range(3)), u, w)


def arc_of(centre, radius, start, stop, z, down=(0, 0, -1), outward=False):
    """A part of a circle in the plane z; the first face direction is radial, the second goes down (or up)."""
    def place(s):
        a = start + (stop - start) * s
        c = (centre[0] + radius * math.cos(a), centre[1] + radius * math.sin(a), z)
        sign = 1 if outward else -1
        return c, (sign * math.cos(a), sign * math.sin(a), 0.0), down
    return radius * abs(stop - start), place


def all_different(p):
    """The large radius on the upright, then line, arc (radius growing with the angle) and line."""
    (X, Y, Z), r1, a, b = p.size, p.r1, p.a, p.b
    body = box(p.size)
    body = fillet(body, r1, upright(body, X, Y))
    centre = (X - r1, Y - r1)
    first = straight((X, 0, Z), (X, Y - r1, Z), (-1, 0, 0), (0, 0, -1))
    bend = arc_of(centre, r1, 0.0, pi / 2, Z)
    last = straight((X - r1, Y, Z), (0, Y, Z), (0, -1, 0), (0, 0, -1))
    total = first[0] + bend[0] + last[0]
    one, two = first[0] / total, (first[0] + bend[0]) / total

    def law(share):
        return a if share <= one else b if share >= two else a + (b - a) * (share - one) / (two - one)
    return along_edge([first, bend, last], law, body=body)


def different_loss(h, one, two, r1, a, b):
    """`one` and `two` are the lengths of the edges with the radius a and b, up to the sharp corner."""
    arc = pi / 2 * AREA * (r1 * (a * a + a * b + b * b) / 3 - ARM * (a ** 3 + a * a * b + a * b * b + b ** 3) / 4)
    return h * cross(r1) + (one - r1) * cross(a) + (two - r1) * cross(b) + arc


def different_formula(p):
    X, Y, Z = p.size
    return {'volume': X * Y * Z - different_loss(Z, Y, X, p.r1, p.a, p.b), 'bodies': 1}


# One corner of a box rounded: upright with r1, the walls x = X and y = Y at the top with a and b, the radius on the
# arc between growing evenly with the angle. The layers are the outline at each depth t.
CORNER = '''
n = $fn / 4; eps = 0.00001; X = size[0]; Y = size[1]; H = size[2];
function s(r, t) = t < r ? r - sqrt(r * r - (r - t) * (r - t)) : 0;
module layer(t) {
    polygon(concat([[0, 0], [X - s(a, t), 0]],
        [for (k = [0:n]) let(w = 90 * k / n, rr = a + (b - a) * k / n)
            [X - r1, Y - r1] + (r1 - s(rr, t)) * [cos(w), sin(w)]],
        [[0, Y - s(b, t)]]));
}
module solid() {
    hull() {
        linear_extrude(H - max(a, b)) layer(max(a, b));
        for (rr = [a, b], k = [0:n]) let(t = rr * (1 - cos(90 * k / n)))
            translate([0, 0, H - t - eps]) linear_extrude(eps) layer(t);
    }
}
'''


def pocket_corner(p):
    """The same inside: upright edge of a pocket with r1, two floor edges with r2."""
    X, Y, depth = p.size
    hole = box(p.size)
    hole = fillet(hole, p.r1, upright(hole, X, Y))
    hole = fillet(hole, p.r2, top_chain(hole, X, Y, depth, p.r1))
    return cut(box(p.block), mirrored_down(hole, (p.at[0], p.at[1], p.at[2] + depth)))


def pocket_corner_formula(p):
    X, Y, depth = p.size
    whole = p.block[0] * p.block[1] * p.block[2]
    return {'volume': whole - X * Y * depth + unequal_loss(depth, X, Y, p.r1, p.r2), 'bodies': 1}


def pocket_scad_corner():
    return CORNER + '''difference() {
    cube(block);
    translate([at[0], at[1], at[2] + size[2]]) mirror([0, 0, 1]) solid();
}'''


def all_twelve(p):
    """The uprights with r1 first, then the upper and lower loops with r2."""
    (X, Y, Z), body = p.size, box(p.size)
    body = fillet(body, p.r1, edges(body, lambda a, b, c: (near(a, 0) or near(a, X)) and (near(b, 0) or near(b, Y))))
    return fillet(body, p.r2, edges(body, lambda a, b, c: near(c, 0) or near(c, Z)))


def all_twelve_formula(p):
    X, Y, Z = p.size
    loop = (2 * X + 2 * Y - 8 * p.r1) * cross(p.r2) + 2 * pi * (p.r1 - ARM * p.r2) * cross(p.r2)
    return {'volume': X * Y * Z - 4 * Z * cross(p.r1) - 2 * loop, 'bodies': 1, 'faces': 26}


TWELVE_SCAD = '''
n = $fn / 4; eps = 0.00001; X = size[0]; Y = size[1]; H = size[2];
function s(t) = r2 - sqrt(r2 * r2 - (r2 - t) * (r2 - t));
module layer(i) {
    hull() for (x = [r1, X - r1], y = [r1, Y - r1]) translate([x, y]) circle(r1 - i);
}
hull() for (k = [0:n]) let(t = r2 * (1 - cos(90 * k / n))) {
    translate([0, 0, H - t - eps]) linear_extrude(eps) layer(s(t));
    translate([0, 0, t]) linear_extrude(eps) layer(s(t));
}'''


def turned_corner(p):
    return turned(unequal_box(p), p.angle, p.axis)


# ---- d) a radius that changes ----

def slopes(places, closed):
    """The slopes of the monotone cubic of Fritsch and Carlson, as in scipy's PchipInterpolator."""
    x, y = [p[0] for p in places], [p[1] for p in places]
    h = [b - a for a, b in zip(x, x[1:])]
    m = [(b - a) / k for a, b, k in zip(y, y[1:], h)]

    def inner(h0, h1, m0, m1):
        if m0 * m1 <= 0:
            return 0.0
        w1, w2 = 2 * h1 + h0, h1 + 2 * h0
        return (w1 + w2) / (w1 / m0 + w2 / m1)

    def end(h0, h1, m0, m1):
        d = ((2 * h0 + h1) * m0 - h0 * m1) / (h0 + h1)
        if d * m0 <= 0:
            return 0.0
        return 3 * m0 if m0 * m1 < 0 and abs(d) > 3 * abs(m0) else d
    if len(places) == 2:
        return [m[0], m[0]]
    d = [inner(h[i - 1], h[i], m[i - 1], m[i]) for i in range(1, len(x) - 1)]
    if closed:
        around = inner(h[-1], h[0], m[-1], m[0])
        return [around, *d, around]
    return [end(h[0], h[1], m[0], m[1]), *d, end(h[-1], h[-2], m[-1], m[-2])]


def law_of(places, closed=False):
    d = slopes(places, closed)

    def law(share):
        i = next((i for i in range(len(places) - 1) if share <= places[i + 1][0]), len(places) - 2)
        (x0, y0), (x1, y1) = places[i], places[i + 1]
        h = x1 - x0
        t = (share - x0) / h
        return (y0 * (1 + 2 * t) * (1 - t) ** 2 + d[i] * h * t * (1 - t) ** 2 + y1 * t * t * (3 - 2 * t) +
                d[i + 1] * h * t * t * (t - 1))
    return law


def pieces(places):
    """The shares between which the law is one cubic."""
    return [(a[0], b[0]) for a, b in zip(places, places[1:])]


def area_along(law, places, length, extra=lambda r: 0.0, scale=1.0):
    """The volume of a rounding along a straight or round edge: the cross-section times the way of its middle."""
    return sum(integral(a, b, lambda s: cross(law(s)) * (scale + extra(law(s))), 2000)
               for a, b in pieces(places)) * length


def box_edge(p):
    """The upper edge y = Y along x, walked from x = 0."""
    (X, Y, Z), body = p.size, box(p.size)
    seg = straight((0, Y, Z), (X, Y, Z), (0, -1, 0), (0, 0, -1))
    return along_edge([seg], law_of(p.places), body=body, count=96)


def box_edge_formula(p):
    X, Y, Z = p.size
    return {'volume': X * Y * Z - area_along(law_of(p.places), p.places, X), 'bodies': 1, 'faces': 7}


# A straight edge whose radius runs straight: the rounded block is the hull of its two ends.
EDGE_SCAD = '''
n = $fn; eps = 0.00001; X = size[0]; Y = size[1]; Z = size[2];
module end(x, r) {
    translate([x, 0, 0]) rotate([90, 0, 90]) linear_extrude(eps) polygon(concat([[0, 0], [Y, 0]],
        [for (k = [0:n]) let(a = 90 * k / n) [Y - r + r * cos(a), Z - r + r * sin(a)]], [[0, Z]]));
}
hull() {
    end(0, places[0][1]);
    end(X - eps, places[1][1]);
}'''


def inner_edge_body(p):
    X, Y, Z = p.size
    cx, cz = p.step
    low = box((X, Y, cz))
    return join(low, box((X, cx, Z - cz), (0, 0, cz)))


def inner_edge(p):
    X, Y, Z = p.size
    cx, cz = p.step
    seg = straight((0, cx, cz), (X, cx, cz), (0, 1, 0), (0, 0, 1))
    return along_edge([seg], law_of(p.places), adds=True, body=inner_edge_body(p), count=96)


def inner_edge_formula(p):
    X, Y, Z = p.size
    cx, cz = p.step
    base = X * Y * cz + X * cx * (Z - cz)
    return {'volume': base + area_along(law_of(p.places), p.places, X), 'bodies': 1, 'faces': 9}


INNER_SCAD = '''
n = $fn; eps = 0.00001; X = size[0]; Y = size[1]; Z = size[2]; cx = step[0]; cz = step[1];
r0 = places[0][1]; r1 = places[1][1]; slope = (r1 - r0) / X;
module at(x, grow) {
    translate([x, 0, 0]) rotate([90, 0, 90]) linear_extrude(eps) children();
}
module square_at(x) {
    r = r0 + slope * x;
    at(x) translate([cx, cz]) square([r, r]);
}
module disc_at(x) {
    r = r0 + slope * x;
    at(x) translate([cx + r, cz + r]) circle(r);
}
union() {
    cube([X, Y, cz]);
    translate([0, 0, cz]) cube([X, cx, Z - cz]);
    difference() {
        hull() { square_at(0); square_at(X - eps); }
        hull() { disc_at(-1); disc_at(X + 1); }
    }
}'''


def disc_rim(p):
    """The upper rim of a disc, from the point (p, 0) against the clock."""
    body = cylinder(p.radius, p.height)
    seg = arc_of((0, 0), p.radius, 0.0, 2 * pi, p.height)
    # The loft of many sections of a law with kinks in its bend crosses itself in OpenCascade; these numbers do not.
    uneven = len(p.places) > 3
    return along_edge([seg], law_of(p.places, True), body=body, closed=True, count=80 if uneven else 128, even=uneven)


def disc_formula(p, side=-1):
    law = law_of(p.places, True)
    whole = sum(integral(a, b, lambda s: cross(law(s)) * (p.radius + side * ARM * law(s)), 2000)
                for a, b in pieces(p.places)) * 2 * pi
    return {'volume': pi * p.radius ** 2 * p.height - whole, 'bodies': 1, 'faces': 4}


def pin_foot(p):
    """The foot of a pin on a plate, from the angle 0 against the clock."""
    (X, Y, Z), (cx, cy), R = p.size, p.at, p.radius
    body = join(box(p.size), cylinder(R, p.pin, (cx, cy, Z)))

    def place(s):
        a = 2 * pi * s
        c = (cx + R * math.cos(a), cy + R * math.sin(a), Z)
        return c, (math.cos(a), math.sin(a), 0.0), (0, 0, 1)
    return along_edge([(2 * pi * R, place)], law_of(p.places, True), adds=True, body=body, closed=True, count=128)


def pin_formula(p):
    (X, Y, Z), R = p.size, p.radius
    law = law_of(p.places, True)
    ring = sum(integral(a, b, lambda s: cross(law(s)) * (R + ARM * law(s)), 2000)
               for a, b in pieces(p.places)) * 2 * pi
    return {'volume': X * Y * Z + pi * R ** 2 * p.pin + ring, 'bodies': 1}


def plate_chain(p):
    """The wall x = X upwards from y = 0, round the upright of radius R, the wall y = Y back to x = 0."""
    (X, Y, Z), R = p.size, p.radius
    body = box(p.size)
    body = fillet(body, R, upright(body, X, Y))
    first = straight((X, 0, Z), (X, Y - R, Z), (-1, 0, 0), (0, 0, -1))
    bend = arc_of((X - R, Y - R), R, 0.0, pi / 2, Z)
    last = straight((X - R, Y, Z), (0, Y, Z), (0, -1, 0), (0, 0, -1))
    return along_edge([first, bend, last], law_of(p.places), body=body)


def chain_formula(p):
    (X, Y, Z), R = p.size, p.radius
    law = law_of(p.places)
    lengths = [Y - R, pi / 2 * R, X - R]
    total = sum(lengths)
    a, b = lengths[0] / total, (lengths[0] + lengths[1]) / total
    line_part = lambda lo, hi: integral(lo, hi, lambda s: cross(law(s))) * total
    bend = integral(a, b, lambda s: cross(law(s)) * (R - ARM * law(s))) / (b - a) * pi / 2
    base = X * Y * Z - cross(R) * Z
    return {'volume': base - line_part(0, a) - line_part(b, 1) - bend, 'bodies': 1}


def constant_along(p):
    (X, Y, Z), body = p.size, box(p.size)
    return fillet(body, p.places[0][1], edges(body, lambda a, b, c: near(b, Y) and near(c, Z)))


def refused_along(p):
    """The same with OpenCascade's own law from one end to the other."""
    (X, Y, Z), body = p.size, box(p.size)
    maker = BRepFilletAPI_MakeFillet(body)
    for edge in edges(body, lambda a, b, c: near(b, Y) and near(c, Z)):
        maker.Add(float(p.places[0][1]), float(p.places[-1][1]), edge)
    return done(maker, 'fillet')


NO_SCAD = 'OpenSCAD has no roundings, and one made by hand would only repeat the formula'
NO_SCAD_LAW = 'OpenSCAD has no body whose cross-section changes like this'

NO_SCAD_THREE = ('OpenSCAD has no such surface: the hull of its outlines at many heights stays 0.007 mm and more beside '
                 'the body, however fine it is')

CASES = [
    # a) inner and outer in one chain
    Case('mixed_line_arc_line', 'The foot of a block on a plate with a rounded edge and the lower edge of the block: '
         'one chain that is inner and then outer. OpenCascade in one step makes another corner, so each part is '
         'rounded alone and the two are combined.', dict(r=1.5), occt=mixed, no_scad=NO_SCAD,
         formula=lambda p: mixed_formula(p.r)),
    Case('mixed_small', 'The same with a small radius.', dict(r=0.5), occt=mixed, no_scad=NO_SCAD,
         formula=lambda p: mixed_formula(p.r)),
    Case('mixed_wide', 'The same with a radius beyond that of the bend of the plate.', dict(r=2.5), occt=mixed,
         no_scad=NO_SCAD, formula=lambda p: mixed_formula(p.r)),
    Case('mixed_both_sides', 'The same on both sides of the block: two chains in one step.', dict(r=1.5),
         occt=lambda p: mixed(p, (0, -8)), no_scad=NO_SCAD, formula=lambda p: mixed_formula(p.r, sides=2)),
    Case('mixed_turned', 'The same turned in space.', dict(r=1, angle=35, axis=[1, 2, 3]),
         occt=lambda p: turned(mixed(p), p.angle, p.axis), no_scad=NO_SCAD, formula=lambda p: mixed_formula(p.r)),
    Case('mixed_inner_part', 'Only the inner part of that chain: it ends at the underside of the block.',
         dict(r=1.5), occt=lambda p: one_part(plate_block(), p.r, lambda b: feet(b, (0,))), no_scad=NO_SCAD,
         formula=lambda p: mixed_formula(p.r, outer=False)),
    Case('mixed_outer_part', 'Only the outer part: it ends at the side of the plate.', dict(r=1.5),
         occt=lambda p: one_part(plate_block(), p.r, lambda b: under(b, (0,))), no_scad=NO_SCAD,
         formula=lambda p: mixed_formula(p.r, inner=False)),
    Case('mixed_tab', 'A disc with a cone on top and a tab level with its upper edge: outer around, inner along the '
         'tab. Each part ends flat in the side of the tab.', dict(r=0.5), occt=tab_judged, no_scad=NO_SCAD,
         formula=tab_formula),
    Case('mixed_tab_small', 'The same with a small radius.', dict(r=0.2), occt=tab_judged, no_scad=NO_SCAD,
         formula=tab_formula),
    Case('mixed_ring', 'A ring that hangs over the rounded rim of a disc: its foot runs on the top, over the rim and '
         'down the side, and goes on as the outer edge under it. Judged by the parts alone, added.', dict(r=1),
         occt=lambda p: ring_judged(p, ('inner', 'outer')), no_scad=NO_SCAD),
    Case('mixed_ring_inner', 'Only the inner part of that chain, with splines where it crosses the rim.', dict(r=1),
         occt=lambda p: one_part(ring_disc(), p.r, lambda b: ring_edges(b, 6, False)), no_scad=NO_SCAD,
         wider={'points': 0.001, 'normals': 0.2, 'centre': 0.01},
         wider_why='the centre of the ball lies on a cylinder of 7 and a torus of 4: seen from there OpenCascade is '
                   '0.00056 mm beside the ball, with tighter settings too, and the kernel '
                   '0.00000007 mm. Its two mirrored faces differ from each other by 0.0016 mm2, ours do not'),

    # b) a radius larger than that of the corner
    wide('wide_above', 'A rim rounded with 4 around corners of 3: a mitre above and a part of a torus below.',
         [20, 30, 10], [3, 3, 3, 3], 4),
    wide('wide_far_above', 'Corners of 1 and a rounding of 4.', [20, 30, 10], [1, 1, 1, 1], 4),
    wide('wide_just_above', 'Barely above the corner radius.', [20, 30, 10], [3, 3, 3, 3], 3.01),
    wide('wide_at_radius', 'The corner radius itself: a part of a ball.', [20, 30, 10], [3, 3, 3, 3], 3),
    wide('wide_two_corners', 'Corners of 1, 6, 2 and 5 under a rounding of 4: two above and two below it.',
         [20, 30, 10], [1, 6, 2, 5], 4),
    wide('wide_nearly_sharp', 'A corner of 0.5 under a rounding of 5.', [20, 30, 10], [0.5, 0.5, 0.5, 0.5], 5),
    pocket('wide_pocket', 'The same as the floor of a pocket: the ball adds.', [3, 3, 3, 3], 4),
    pocket('wide_pocket_small_corners', 'A pocket with corners of 1 and a floor radius of 4.', [1, 1, 1, 1], 4),
    pocket('wide_pocket_two', 'A pocket with corners on both sides of the radius.', [1, 6, 2, 5], 4),
    Case('wide_turned', 'A wide rounding turned in space.',
         dict(size=[20, 30, 10], corners=[3, 3, 3, 3], r=4, angle=25, axis=[1, 1, 2]),
         occt=lambda p: turned(wide_plate(p.size, p.corners, p.r), p.angle, p.axis),
         scad=LAYERS + 'rotate(a = angle, v = axis) rim();', formula=wide_formula),
    Case('wide_too_large', 'A rounding larger than half of the plate.', dict(size=[20, 30, 10], r=11), refused=True,
         occt=lambda p: one_part(rounded_plate(p.size, [3, 3, 3, 3]), p.r,
                                 lambda b: edges(b, lambda x, y, z: near(z, p.size[2])))),

    # c) three radii in one corner
    Case('unequal_two_one', 'An upright of radius 2 with two upper edges of radius 1: an arc around the large one.',
         dict(size=[20, 30, 10], r1=2, r2=1), occt=unequal_box, formula=unequal_formula,
         scad=CORNER.replace('(a, t)', '(r2, t)').replace('(b, t)', '(r2, t)').replace('a + (b - a) * k / n', 'r2')
         .replace('max(a, b)', 'r2').replace('[a, b]', '[r2]') + 'solid();'),
    Case('unequal_five_one', 'The same with a much larger upright.', dict(size=[20, 30, 10], r1=5, r2=1),
         occt=unequal_box, formula=unequal_formula,
         scad=CORNER.replace('(a, t)', '(r2, t)').replace('(b, t)', '(r2, t)').replace('a + (b - a) * k / n', 'r2')
         .replace('max(a, b)', 'r2').replace('[a, b]', '[r2]') + 'solid();'),
    Case('unequal_close', 'Nearly equal radii: the arc is very short.', dict(size=[20, 30, 10], r1=3, r2=2.9),
         occt=unequal_box, formula=unequal_formula,
         scad=CORNER.replace('(a, t)', '(r2, t)').replace('(b, t)', '(r2, t)').replace('a + (b - a) * k / n', 'r2')
         .replace('max(a, b)', 'r2').replace('[a, b]', '[r2]') + 'solid();'),
    Case('unequal_pocket', 'The same at the inner corner of a pocket.',
         dict(block=[30, 40, 12], size=[20, 30, 8], at=[5, 5, 4], r1=2, r2=1), occt=pocket_corner,
         formula=pocket_corner_formula,
         scad=pocket_scad_corner().replace('(a, t)', '(r2, t)').replace('(b, t)', '(r2, t)')
         .replace('a + (b - a) * k / n', 'r2').replace('max(a, b)', 'r2').replace('[a, b]', '[r2]')),
    Case('unequal_turned', 'The same turned in space.',
         dict(size=[20, 30, 10], r1=3, r2=1, angle=40, axis=[2, -1, 1]), occt=turned_corner,
         formula=unequal_formula,
         scad=CORNER.replace('(a, t)', '(r2, t)').replace('(b, t)', '(r2, t)').replace('a + (b - a) * k / n', 'r2')
         .replace('max(a, b)', 'r2').replace('[a, b]', '[r2]') + 'rotate(a = angle, v = axis) solid();'),
    Case('unequal_all_edges', 'All twelve edges of a block, the uprights with the larger radius.',
         dict(size=[20, 30, 10], r1=3, r2=1), occt=all_twelve, scad=TWELVE_SCAD, formula=all_twelve_formula),
    Case('unequal_three', 'Three different radii: along the arc the radius grows evenly with the angle.',
         dict(size=[20, 30, 10], r1=2, a=1, b=1.5), occt=all_different, no_scad=NO_SCAD_THREE,
         formula=different_formula),
    Case('unequal_three_reversed', 'Three different radii, the two small ones changed over.',
         dict(size=[20, 30, 10], r1=2, a=1.5, b=1), occt=all_different, no_scad=NO_SCAD_THREE,
         formula=different_formula),
    Case('unequal_three_large', 'Three different radii that differ much.', dict(size=[20, 30, 10], r1=6, a=1, b=3),
         occt=all_different, no_scad=NO_SCAD_THREE, formula=different_formula),

    # d) a radius that changes
    Case('changing_edge', 'A radius from 1 to 2 along an edge of 20: a cone that stands askew.',
         dict(size=[20, 15, 10], places=[[0, 1], [1, 2]]), occt=box_edge, scad=EDGE_SCAD, formula=box_edge_formula),
    Case('changing_edge_fast', 'A radius from 0.5 to 3.', dict(size=[20, 15, 10], places=[[0, 0.5], [1, 3]]),
         occt=box_edge, scad=EDGE_SCAD, formula=box_edge_formula),
    Case('changing_inner_edge', 'The same at an inner edge.',
         dict(size=[20, 15, 10], step=[5, 5], places=[[0, 1], [1, 2.5]]), occt=inner_edge, scad=INNER_SCAD,
         formula=inner_edge_formula),
    Case('changing_same_ends', 'The same radius at both ends is a constant one.',
         dict(size=[20, 15, 10], places=[[0, 2], [1, 2]]), occt=constant_along, scad=EDGE_SCAD,
         formula=box_edge_formula),
    Case('changing_three_places', 'Up and down again: a smooth cubic with no slope at the top.',
         dict(size=[20, 15, 10], places=[[0, 1], [0.3, 2], [1, 1.5]]), occt=box_edge, no_scad=NO_SCAD_LAW,
         formula=box_edge_formula),
    Case('changing_rising_places', 'Three places that all rise: the harmonic mean of the slopes.',
         dict(size=[20, 15, 10], places=[[0, 1], [0.5, 1.2], [1, 2]]), occt=box_edge, no_scad=NO_SCAD_LAW,
         formula=box_edge_formula),
    Case('changing_disc_rim', 'Around the rim of a disc, 1, 2 and 1 again: the law is periodic.',
         dict(radius=10, height=10, places=[[0, 1], [0.5, 2], [1, 1]]), occt=disc_rim, no_scad=NO_SCAD_LAW,
         formula=disc_formula),
    Case('changing_disc_uneven', 'Four places around a rim, unevenly spread.',
         dict(radius=10, height=10, places=[[0, 1], [0.25, 2], [0.6, 1.2], [1, 1]]), occt=disc_rim,
         no_scad=NO_SCAD_LAW, formula=disc_formula,
         wider={'points': 0.003, 'normals': 1.5, 'centre': 0.01, 'area': 0.0001},
         wider_why='the loft goes through 80 sections, more cross themselves. Between two of them, where the radius '
                   'begins to grow, it lies 0.00185 mm beside the exact arc, '
                   'and the wall has 0.0145 mm2 more than its integral says; the kernel has that area exactly'),
    Case('changing_pin_foot', 'Around the foot of a pin: the ball adds.',
         dict(size=[30, 30, 5], at=[15, 15], radius=5, pin=10, places=[[0, 1], [0.5, 2], [1, 1]]), occt=pin_foot,
         no_scad=NO_SCAD_LAW, formula=pin_formula),
    Case('changing_chain', 'Line, arc and line: the radius runs with the length walked, across both joints.',
         dict(size=[20, 30, 10], radius=5, places=[[0, 1], [1, 2]]), occt=plate_chain, no_scad=NO_SCAD_LAW,
         formula=chain_formula),
    Case('changing_zero', 'A radius of 0 at both ends is no rounding.',
         dict(size=[20, 15, 10], places=[[0, 0], [1, 0]]), refused=True, occt=refused_along),
]
