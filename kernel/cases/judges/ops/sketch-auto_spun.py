# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Spun profile: the largest outline of a body turned around an axis, turned back into a body."""
# The judges never ask our kernel: every case gives its outline by hand. A piece of an outline lies in the plane of the
# height h along the axis and the distance r from it. Where a formula exists it is an exact line, arc, hyperbola or spline;
# where none does (pins at a slant), the largest distance at each height is searched on the exact definition of the body.
import math
from functools import lru_cache

from judge import Case
from occt import Refused, join, revolve, turned as turn

try:
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
    from OCP.GeomAPI import GeomAPI_Interpolate
    from OCP.GC import GC_MakeArcOfCircle
    from OCP.Geom import Geom_BSplineCurve
    from OCP.TColgp import TColgp_Array1OfPnt, TColgp_HArray1OfPnt
    from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
    from OCP.gp import gp_Ax2, gp_Dir, gp_Hypr, gp_Pnt
except ImportError:
    pass        # occt.py says that OpenCascade is missing

SAMPLES = 160       # places of a curve without a formula, for OpenCascade
POLYGON = 900       # places of an arc for OpenSCAD
CHORDS = 300        # places of another curved piece: more, closer together, gave a volume 0.3 mm3 too large


def sub(a, b):
    return [x - y for x, y in zip(a, b)]


def add(a, b, k=1.0):
    return [x + k * y for x, y in zip(a, b)]


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def unit(a):
    size = math.sqrt(dot(a, a))
    return [x / size for x in a]


def basis(direction):
    """The unit way along the axis and two ways square to it."""
    d = unit(direction)
    e1 = unit(cross(d, [0, 0, 1] if abs(d[2]) < 0.9 else [1, 0, 0]))
    return d, e1, cross(d, e1)


def cosine(a, b, count):
    """Places between a and b that crowd at both ends."""
    return [a + (b - a) * (1 - math.cos(math.pi * i / count)) / 2 for i in range(count + 1)]


# Pieces of an outline: (kind, start (h, r), end (h, r), data)

def seg(a, b):
    return ('line', tuple(a), tuple(b), None)


def flat(h0, h1, r):
    return seg((h0, r), (h1, r))


def bow(hc, rc, radius):
    """The half circle above (hc, rc)."""
    return ('arc', (hc - radius, rc), (hc + radius, rc), (hc, rc + radius))


def hyper(m, k, h0, a, b):
    """r = sqrt(m² + (k (h - h0))²) from h = a to h = b."""
    r = lambda h: math.hypot(m, k * (h - h0))
    if m < 1e-9:
        return seg((a, r(a)), (b, r(b)))
    return ('hyper', (a, r(a)), (b, r(b)), (m, m / abs(k), h0))


def curve(points):
    return ('curve', tuple(points[0]), tuple(points[-1]), [tuple(p) for p in points])


def spline(points, knots, t0, t1):
    """A cubic spline whose control points are (h, r), from t0 to t1."""
    return ('spline', tuple(deboor(points, knots, t0)), tuple(deboor(points, knots, t1)), (points, knots, t0, t1))


def deboor(points, knots, t):
    n = len(points)
    k = min(max(i for i in range(len(knots)) if knots[i] <= t), n - 1)
    d = [list(map(float, points[j])) for j in range(k - 3, k + 1)]
    for r in range(1, 4):
        for j in range(3, r - 1, -1):
            a = (t - knots[j + k - 3]) / (knots[j + 1 + k - r] - knots[j + k - 3])
            d[j] = [(1 - a) * x + a * y for x, y in zip(d[j - 1], d[j])]
    return d[3]


def whole(walls):
    """The walls of one outline, in rising order, with the steps and both ends at the axis."""
    snap = lambda p: (p[0], 0.0 if abs(p[1]) < 1e-6 else p[1])     # a tip on the axis
    walls = [(kind, snap(a), snap(b), data) for kind, a, b, data in walls]
    pieces, here = [], (walls[0][1][0], 0.0)
    for piece in walls:
        a = piece[1]
        if math.dist(a, here) > 1e-9:
            pieces.append(seg(here, (a[0], a[1])))
        pieces.append(piece)
        here = piece[2]
    pieces.append(seg(here, (here[0], 0.0)))
    pieces.append(seg((here[0], 0.0), (walls[0][1][0], 0.0)))
    # A wall may begin or end on the axis
    return [piece for piece in pieces if piece[0] != 'line' or math.dist(piece[1], piece[2]) > 1e-9]


# The turned body for OpenCascade

def at(p, frame):
    """A place (h, r) of an outline in space."""
    origin, d, e1, _e2 = frame
    return gp_Pnt(*(float(origin[i] + p[0] * d[i] + p[1] * e1[i]) for i in range(3)))


def bspline_curve(points, knots, frame):
    def array(kind, values):
        result = kind(1, len(values))
        for i, v in enumerate(values):
            result.SetValue(i + 1, v)
        return result
    values = sorted(set(knots))
    return Geom_BSplineCurve(array(TColgp_Array1OfPnt, [at(p, frame) for p in points]),
                             array(TColStd_Array1OfReal, [float(k) for k in values]),
                             array(TColStd_Array1OfInteger, [knots.count(k) for k in values]), 3)


def edge(piece, frame):
    kind, a, b, data = piece
    if kind == 'line':
        return BRepBuilderAPI_MakeEdge(at(a, frame), at(b, frame)).Edge()
    if kind == 'arc':
        return BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(at(a, frame), at(data, frame), at(b, frame)).Value()).Edge()
    if kind == 'hyper':
        m, minor, h0 = data
        _origin, d, e1, _e2 = frame
        axes = gp_Ax2(at((h0, 0.0), frame), gp_Dir(*cross(e1, d)), gp_Dir(*e1))
        low, high = (math.asinh((p[0] - h0) / minor) for p in (a, b))
        return BRepBuilderAPI_MakeEdge(gp_Hypr(axes, m, minor), low, high).Edge()
    if kind == 'curve':
        array = TColgp_HArray1OfPnt(1, len(data))
        for i, p in enumerate(data):
            array.SetValue(i + 1, at(p, frame))
        maker = GeomAPI_Interpolate(array, False, 1e-10)
        maker.Perform()
        return BRepBuilderAPI_MakeEdge(maker.Curve()).Edge()
    points, knots, t0, t1 = data
    return BRepBuilderAPI_MakeEdge(bspline_curve(points, knots, frame), t0, t1).Edge()


def turned(outlines, origin, direction):
    """The body of the outlines, turned around the axis."""
    frame = (origin, *basis(direction))
    d = frame[1]
    bodies = []
    for pieces in outlines:
        wire = BRepBuilderAPI_MakeWire()
        for piece in pieces:
            wire.Add(edge(piece, frame))
        face = BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()
        if any(piece[0] in ('hyper', 'curve', 'spline') for piece in pieces):
            # One turned face that goes all the way round is integrated too coarsely by OpenCascade (its own moments of
            # inertia about two axes across the turning axis then differ, though the body is turned): two halves.
            half = revolve(face, 180, origin, d)
            bodies.append(join(half, turn(half, 180, d, origin)))
        else:
            bodies.append(revolve(face, 360, origin, d))
    if len(bodies) == 1:
        return bodies[0]
    from occt import compound
    return compound(bodies)


# The turned body for OpenSCAD

def places(piece):
    kind, a, b, data = piece
    if kind == 'line':
        return [a]
    if kind == 'arc':
        hc, top = data
        radius = top - a[1]
        return [(hc - radius * math.cos(math.pi * i / POLYGON), a[1] + radius * math.sin(math.pi * i / POLYGON))
                for i in range(POLYGON)]
    if kind == 'hyper':
        m, minor, h0 = data
        return [(h, math.hypot(m, m / minor * (h - h0))) for h in (a[0] + (b[0] - a[0]) * i / CHORDS
                                                                   for i in range(CHORDS))]
    if kind == 'curve':
        return data[:-1]
    points, knots, t0, t1 = data
    return [tuple(deboor(points, knots, t)) for t in cosine(t0, t1, POLYGON)[:-1]]


def scad_text(outlines, origin, direction):
    d, e1, e2 = basis(direction)
    matrix = [[e1[i], e2[i], d[i], origin[i]] for i in range(3)]
    parts = []
    for pieces in outlines:
        polygon = [[round(r, 9), round(h, 9)] for piece in pieces for h, r in places(piece)]
        # A turned polygon has no corner twice
        kept = [p for i, p in enumerate(polygon) if i == 0 or math.dist(p, polygon[i - 1]) > 1e-8]
        if math.dist(kept[0], kept[-1]) <= 1e-8:
            kept.pop()
        parts.append('rotate_extrude() polygon(%s);' % kept)
    return 'multmatrix(%s) { %s }' % (matrix, ' '.join(parts))


# The largest distance from the axis of a cylinder that stands at a slant

class Pin:
    def __init__(self, start, end, radius, origin, direction):
        d, e1, e2 = basis(direction)
        local = lambda p: [dot(sub(p, origin), e1), dot(sub(p, origin), e2), dot(sub(p, origin), d)]
        a, b = local(start), local(end)
        self.a, self.radius = a, radius
        self.length = math.dist(a, b)
        self.way = unit(sub(b, a))
        _w, self.one, self.two = basis(self.way)

    def point(self, s, angle):
        c, sn = self.radius * math.cos(angle), self.radius * math.sin(angle)
        return [self.a[i] + s * self.way[i] + c * self.one[i] + sn * self.two[i] for i in range(3)]

    def ends(self):
        """The lowest and the highest place of the pin along the axis."""
        spread = self.radius * math.hypot(self.one[2], self.two[2])
        heights = [self.a[2], self.a[2] + self.length * self.way[2]]
        return min(heights) - spread, max(heights) + spread

    def wall(self, h, angle):
        """The distance at height h on the line of the wall at this angle, or None where it does not reach."""
        base = self.point(0.0, angle)
        s = (h - base[2]) / self.way[2]
        if not 0.0 <= s <= self.length:
            return None
        p = self.point(s, angle)
        return math.hypot(p[0], p[1])

    def farthest(self, h):
        """The largest distance at height h and what reaches it: ('wall', angle), or ('end', number)."""
        best = (-1.0, ('none', 0))
        size = math.hypot(self.one[2], self.two[2])
        for number, s in enumerate((0.0, self.length)):
            rest = (h - self.a[2] - s * self.way[2]) / (self.radius * size)
            if abs(rest) <= 1.0 + 1e-12:
                middle, half = math.atan2(self.two[2], self.one[2]), math.acos(max(-1.0, min(1.0, rest)))
                for angle in (middle - half, middle + half):
                    p = self.point(s, angle)
                    best = max(best, (math.hypot(p[0], p[1]), ('end', number)))
        count = 720
        values = [(self.wall(h, 2 * math.pi * i / count), i) for i in range(count)]
        found = [(v, i) for v, i in values if v is not None]
        for v, i in sorted(found, reverse=True)[:4]:
            low, high = 2 * math.pi * (i - 1) / count, 2 * math.pi * (i + 1) / count
            for _ in range(60):
                third = (high - low) / 3
                if (self.wall(h, low + third) or 0) < (self.wall(h, high - third) or 0):
                    low += third
                else:
                    high -= third
            angle = (low + high) / 2
            value = self.wall(h, angle)
            if value is not None and value > best[0] + 1e-9:
                best = (value, ('wall', angle % (2 * math.pi)))
        return best


def same(a, b):
    if a[0] != b[0]:
        return False
    if a[0] == 'end':
        return a[1] == b[1]
    apart = abs(a[1] - b[1]) % (2 * math.pi)
    return min(apart, 2 * math.pi - apart) < 0.3


def pin_walls(pin):
    """The pieces of the outline, divided where another part of the pin becomes the farthest."""
    low, high = pin.ends()
    low, high = low + 1e-9, high - 1e-9
    steps = cosine(low, high, 600)
    what = [pin.farthest(h)[1] for h in steps]
    breaks = [low]
    for i in range(1, len(steps)):
        if not same(what[i - 1], what[i]):
            a, b = steps[i - 1], steps[i]
            for _ in range(45):
                middle = (a + b) / 2
                if same(what[i - 1], pin.farthest(middle)[1]):
                    a = middle
                else:
                    b = middle
            if b - breaks[-1] > 1e-6:
                breaks.append(b)
    if high - breaks[-1] < 1e-6:
        breaks.pop()
    breaks.append(high)
    walls = []
    for a, b in zip(breaks, breaks[1:]):
        points = [(h, pin.farthest(h)[0]) for h in cosine(a, b, SAMPLES)]
        walls.append(curve(points))
    # The pieces meet in one point
    for i in range(1, len(walls)):
        before, after = walls[i - 1], walls[i]
        if abs(before[2][1] - after[1][1]) < 1e-5:
            joint = before[2]
            walls[i] = curve([joint, *after[3][1:]])
    return walls


def poly_walls(vertices, edges, origin, direction):
    """A convex body with straight edges: at each height the farthest edge, a piece of a hyperbola or a line."""
    d, e1, e2 = basis(direction)
    local = [[dot(sub(p, origin), e1), dot(sub(p, origin), e2), dot(sub(p, origin), d)] for p in vertices]
    lines = []      # r² = a h² + b h + c from one height to another
    for i, j in edges:
        p, q = local[i], local[j]
        if abs(q[2] - p[2]) < 1e-9:
            continue
        if p[2] > q[2]:
            p, q = q, p
        slope = [(q[0] - p[0]) / (q[2] - p[2]), (q[1] - p[1]) / (q[2] - p[2])]
        start = [p[0] - slope[0] * p[2], p[1] - slope[1] * p[2]]
        a, b, c = dot(slope, slope), 2 * dot(start, slope), dot(start, start)
        lines.append((p[2], q[2], a, b, c))
    heights = {round(p[2], 10) for p in local}
    for k, one in enumerate(lines):
        for two in lines[k + 1:]:
            a, b, c = (one[n] - two[n] for n in (2, 3, 4))
            roots = []
            if abs(a) < 1e-12:
                roots = [-c / b] if abs(b) > 1e-12 else []
            elif b * b - 4 * a * c > 0:
                roots = [(-b + s * math.sqrt(b * b - 4 * a * c)) / (2 * a) for s in (-1, 1)]
            heights.update(round(h, 10) for h in roots
                           if max(one[0], two[0]) < h < min(one[1], two[1]))
    heights = sorted(heights)
    pieces = []     # [from, to, a, b, c]
    for u, v in zip(heights, heights[1:]):
        if v - u < 1e-7:
            continue
        middle = (u + v) / 2
        found = [line for line in lines if line[0] <= middle <= line[1]]
        best = max(found, key=lambda x: (x[2] * middle + x[3]) * middle + x[4])
        kind = best[2:]
        if pieces and all(abs(x - y) < 1e-7 for x, y in zip(pieces[-1][2:], kind)):
            pieces[-1][1] = v
        else:
            pieces.append([u, v, *kind])
    walls = []
    for u, v, a, b, c in pieces:
        if a < 1e-12:
            walls.append(flat(u, v, math.sqrt(c)))
        else:
            h0 = -b / (2 * a)
            walls.append(hyper(math.sqrt(max(c - a * h0 * h0, 0.0)), math.sqrt(a), h0, u, v))
    return walls


def block_parts(low, size):
    corners = [[low[0] + (i & 1) * size[0], low[1] + (i >> 1 & 1) * size[1], low[2] + (i >> 2 & 1) * size[2]]
               for i in range(8)]
    edges = [(i, i | 1 << k) for i in range(8) for k in range(3) if not i & 1 << k]
    return corners, edges


def case(name, why, given, walls, *, formula=None, no_scad=None, fn=(48, 96, 192), free=False):
    """One case: `walls` gives for each outline its pieces."""
    given = {'origin': [0.0, 0.0, 0.0], 'direction': [0.0, 0.0, 1.0], 'limit': 1e-6, **given}

    @lru_cache(None)
    def outlines():
        return [whole(w) for w in walls()]

    def body(p):
        return turned(outlines(), given['origin'], given['direction'])
    scad = None if no_scad else (lambda: scad_text(outlines(), given['origin'], given['direction']))
    pieces = 'its full turn is integrated too coarsely by OpenCascade, so it is turned in halves' if free else None
    return Case(name, why, given, occt=body, scad=scad, no_scad=no_scad, formula=formula, fn=fn, pieces=pieces)


# The cases

def volume_of(walls):
    """Cylinders only: π r² h."""
    return math.pi * sum(r * r * (b - a) for a, b, r in walls)


def cube_tip():
    s = 10.0
    corners, edges = block_parts([0, 0, 0], [s, s, s])
    return [poly_walls(corners, edges, [0, 0, 0], [1, 1, 1])]


def slant_edge(d, alpha, high):
    # The prism's far edge lies in the plane x = d at the angle alpha to the axis: r² = d² + (h tan alpha)²
    t = math.tan(math.radians(alpha))
    return lambda: [[hyper(d, t, 0.0, -high, high)]]


SLANT = math.radians(30)
PIN_END = [30 * math.sin(SLANT), 0.0, 30 * math.cos(SLANT)]
SKEW_FROM = [6.0, 3.0, -4.0]
SKEW_TO = [SKEW_FROM[0] + 30 * 0.5, SKEW_FROM[1], SKEW_FROM[2] + 30 * math.sqrt(0.75)]
ACROSS = [math.sin(math.radians(35)), 0.0, math.cos(math.radians(35))]

# A closed cubic spline, clamped, with its seam at the far right
OUTLINE = [[20, 0], [20, 10], [10, 18], [-12, 16], [-20, 0], [-12, -15], [10, -17], [20, -10], [20, 0]]
RING_KNOTS = [0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 6, 6, 6]
SPLINE_H, SPLINE_Y = 12.0, -25.0
# The wall of the vase as (distance from its own axis, height)
VASE = [[8, 0], [14, 4], [13, 9], [5, 13], [4, 17], [7, 20]]
VASE_KNOTS = [0, 0, 0, 0, 1, 2, 3, 3, 3, 3]
VASE_AT = 22.0


def spline_wall():
    """Above the axis along x only the upper side of the outline counts: r² = (y - y0)² + H²."""
    value = lambda t: deboor(OUTLINE, RING_KNOTS, t)

    def lowest():
        a, b = 2.0, 4.5
        for _ in range(90):
            third = (b - a) / 3
            if value(a + third)[0] > value(b - third)[0]:
                a += third
            else:
                b -= third
        return (a + b) / 2
    end = lowest()
    ts = cosine(end, 0.0, 4 * SAMPLES)
    points = [(value(t)[0], math.hypot(value(t)[1] - SPLINE_Y, SPLINE_H)) for t in ts]
    return [[curve(points)]]


def vase_wall():
    return [[spline([[z, rho + VASE_AT] for rho, z in VASE], VASE_KNOTS, 0.0, 3.0)]]


def ring_volume(d, r):
    """A cylinder up to the middle of the round part, and beyond it half a disc round the axis (Pappus)."""
    return math.pi * d * d * 2 * r + 2 * math.pi * (math.pi * r * r / 2) * (d + 4 * r / (3 * math.pi))


CASES = [
    case('block_beside', 'A block beside the axis: everything turns into one disc as wide as the farthest corner.',
         dict(low=[10, -4, 0], size=[6, 8, 5]), lambda: [[flat(0, 5, math.hypot(16, 4))]],
         formula=lambda p: {'volume': volume_of([(0, 5, math.hypot(16, 4))]), 'faces': 3, 'edges': 2, 'bodies': 1}),
    case('block_around', 'A block a by b round its middle axis: r = sqrt(a² + b²) / 2.',
         dict(low=[-20, -15, 3], size=[40, 30, 10]), lambda: [[flat(3, 13, 25)]],
         formula=lambda p: {'volume': math.pi * (40 ** 2 + 30 ** 2) / 4 * 10, 'faces': 3, 'edges': 2, 'bodies': 1}),
    case('block_across', 'An axis through the middle of a block at a slant: the farthest edges make hyperbolas.',
         dict(low=[-15, -5, -3], size=[30, 10, 6], direction=ACROSS),
         lambda: [poly_walls(*block_parts([-15, -5, -3], [30, 10, 6]), [0, 0, 0], ACROSS)], fn=(96, 192, 384), free=True),
    case('slant_edge', 'A far edge at the distance d and the angle alpha to the axis turns into a hyperbola.',
         dict(d=12, alpha=30, high=10, width=4, deep=1),
         slant_edge(12, 30, 10),
         formula=lambda p: {'volume': math.pi * (2 * p.high * p.d ** 2
                                                  + 2 / 3 * p.high ** 3 * math.tan(math.radians(p.alpha)) ** 2),
                           'faces': 3, 'edges': 2}, free=True),
    case('cube_tip', 'A cube on its tip: six edges meet the axis, the other six make one hyperbola.',
         dict(s=10, direction=unit([1, 1, 1])), cube_tip,
         formula=lambda p: {'volume': math.pi * p.s ** 3 / math.sqrt(3), 'bodies': 1, 'faces': 3, 'edges': 2}, fn=(96, 192, 384), free=True),
    case('slant_pin', 'A pin whose own axis meets the turning axis at 30 degrees.',
         dict(start=[0, 0, 0], end=PIN_END, radius=2),
         lambda: [pin_walls(Pin([0, 0, 0], PIN_END, 2, [0, 0, 0], [0, 0, 1]))], free=True),
    case('skew_pin', 'A pin whose own axis passes the turning axis at a distance.',
         dict(start=SKEW_FROM, end=SKEW_TO, radius=2),
         lambda: [pin_walls(Pin(SKEW_FROM, SKEW_TO, 2, [0, 0, 0], [0, 0, 1]))], free=True),
    case('stepped_gap', 'Two parts one behind the other with nothing between them give two outlines.',
         dict(discs=[[0, 5, 0, 10], [3, 9, 1, 4]], low=[-3, -3, 14], size=[6, 6, 6]),
         lambda: [[flat(0, 5, 10), flat(5, 9, 5)], [flat(14, 20, math.sqrt(18))]],
         formula=lambda p: {'volume': math.pi * (500 + 25 * 4 + 18 * 6), 'bodies': 2}),
    case('ball_beside', 'A ball beside the axis: half a circle on a disc.',
         dict(at=[12, 0, 7], radius=5), lambda: [[bow(7, 12, 5)]],
         formula=lambda p: {'volume': ring_volume(12, 5), 'faces': 3, 'edges': 0}),
    case('ring_around', 'A ring around the axis: what lies inside does not count.',
         dict(major=20, minor=5), lambda: [[bow(0, 20, 5)]],
         formula=lambda p: {'volume': ring_volume(20, 5), 'faces': 3, 'edges': 0}),
    case('ring_across', 'A ring whose axis stands square to the turning axis turns into a ball.',
         dict(major=20, minor=5, ring_axis=[1, 0, 0]), lambda: [[('arc', (-25, 0), (25, 0), (0, 25))]],
         formula=lambda p: {'volume': 4 / 3 * math.pi * 25 ** 3, 'faces': 1, 'edges': 0}),
    case('cone_beside', 'A cone beside the axis, its own axis beside it: the outline is a slanted line.',
         dict(at=10, bottom=8, top=3, high=12), lambda: [[seg((0, 18), (12, 13))]],
         formula=lambda p: {'volume': math.pi * 12 / 3 * (18 ** 2 + 18 * 13 + 13 ** 2), 'faces': 3, 'edges': 2}),
    case('spline_wall', 'A free wall pushed up, turned around an axis that lies across its height.',
         dict(points=OUTLINE, knots=RING_KNOTS, high=SPLINE_H, origin=[0, SPLINE_Y, 0], direction=[1, 0, 0]),
         spline_wall, free=True),
    case('spline_turned', 'A vase with a free wall that stands beside the turning axis.',
         dict(points=VASE, knots=VASE_KNOTS, aside=VASE_AT), vase_wall, free=True),
    case('tiny_on_huge', 'A pin of 0.3 mm radius on a plate of 1 m stands out of its outline by itself.',
         dict(low=[-500, -500, 0], size=[1000, 1000, 100], peg=[400, 0, 99.9], peg_high=0.5, peg_r=0.3),
         lambda: [[flat(0, 100, math.hypot(500, 500)), flat(100, 100.4, 400.3)]],
         formula=lambda p: {'volume': volume_of([(0, 100, math.hypot(500, 500)), (100, 100.4, 400.3)]),
                            'faces': 5, 'edges': 4}),
    case('far_away', 'The block round its middle axis, 100 m from the origin.',
         dict(low=[99980, -100015, 50003], size=[40, 30, 10], origin=[100000, -100000, 50000]),
         lambda: [[flat(3, 13, 25)]], no_scad='its STL file rounds to 0.008 mm at 100 m',
         formula=lambda p: {'volume': math.pi * 625 * 10, 'faces': 3, 'edges': 2}),
    case('holes_do_not_count', 'A tube with a cross hole turns into a full round bar.',
         dict(outer=12, inner=9, high=20, cross=3), lambda: [[flat(0, 20, 12)]],
         formula=lambda p: {'volume': math.pi * 144 * 20, 'faces': 3, 'edges': 2}),
]


def no_direction(p):
    try:
        gp_Dir(*map(float, p.direction))
    except Exception as error:
        raise Refused('OpenCascade: %s' % error) from None
    raise AssertionError('OpenCascade takes a direction without length')


def nothing_settles(_p):
    raise Refused('nothing settles the answer')


CASES += [
    Case('axis_without_direction', 'An axis whose direction is zero is no axis.',
         dict(low=[-5, -5, 0], size=[10, 10, 5], origin=[0, 0, 0], direction=[0, 0, 0], limit=1e-6),
         occt=no_direction, refused=True),
    Case('limit_zero', 'No curve can be followed to 0 mm.',
         dict(low=[-5, -5, 0], size=[10, 10, 5], origin=[0, 0, 0], direction=[0, 0, 1], limit=0),
         occt=nothing_settles, refused=True),
    Case('flat_sheet', 'A flat ring without thickness, square to the axis, has no outline.',
         dict(inner=2, outer=5, high=3, origin=[0, 0, 0], direction=[0, 0, 1], limit=1e-6),
         occt=nothing_settles, refused=True),
]
