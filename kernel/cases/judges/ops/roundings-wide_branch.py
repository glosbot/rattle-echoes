# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Roundings of edges that branch, and of edges beside faces that turn or bend away from each other along the way."""
import math
from math import pi

from judge import Case
from occt import box, common, cut, edges, extrude, fillet, join, near, polygon, revolve, sphere, turned

# Most of these bodies are convex: what a ball of radius r leaves of them is the body moved inwards by r and out again.
# Its volume follows from Steiner's formula, and OpenSCAD makes it with minkowski() of the shrunk body with a ball.

LONG, SHORT, HIGH = 15.0, 10.0, 12.0        # the ellipse of the prisms and their height
BIG = 10.0                                  # the radius of balls and of the half cylinder
AXIS, TURN = [1, 2, 3], 35                  # how the half cylinder is turned
THIRD = 2 * pi / 3


def integral(a, b, f, steps=4000):
    h = (b - a) / steps
    return sum((f(a + i * h) + 4 * f(a + (i + .5) * h) + f(a + (i + 1) * h)) * h / 6 for i in range(steps))


# At some corners of three edges beside a curved face OpenCascade's own surface lies inside the ball's: each such case
# names by how much, measured as the distance of its points from the body moved inwards.
def wrong_corner(by):
    return ('OpenCascade cuts its corner of three edges here %s mm deeper than the rolling ball; formula and OpenSCAD '
            'agree against it' % by)


ROUGH = 'the faceted balls of OpenSCAD do not come within what is allowed in a time one can wait for'


def short(by):
    """A wider limit for a volume on which only OpenSCAD can judge and whose facets do not extrapolate far enough."""
    return dict(fn=(48, 96, 192), wider={'volume': by},
                wider_why='OpenSCAD extrapolates its facets this far short of the formula of Steiner here')


def rough_facets(**wider):
    """Wider limits where only OpenSCAD can judge a number and its facets do not extrapolate that far: the volume of
    Steiner's formula, which the same body keeps to within 1e-8, shows it."""
    return dict(wider=wider, wider_why='OpenSCAD extrapolates its facets this far short of the exact body; its volume '
                'misses the formula of Steiner in the same way')


def occt_off(by, **wider):
    """Wider limits for an error of OpenCascade that only its points, faces or normals show."""
    return dict(wider=wider, wider_why=by)


# ---- prisms over a part of an ellipse ----

def kept(ring, normal, least):
    """The part of a polygon where normal . p >= least."""
    found = []
    for p, q in zip(ring, ring[1:] + ring[:1]):
        a, b = (normal[0] * v[0] + normal[1] * v[1] - least for v in (p, q))
        if a >= 0:
            found.append(p)
        if (a >= 0) != (b >= 0):
            t = a / (a - b)
            found.append((p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])))
    return found


def shrunk(major, minor, end, r):
    """The area and the way round of the section moved inwards by r: the ellipse from 0 to `end`, closed by one line
    along its long axis (half an ellipse) or by two lines through its centre (a third)."""
    third = end < pi - 1e-9
    steps = 100000
    low, high = (-0.4, end + 0.4) if third else (0.0, pi)
    ring = []
    for k in range(steps + 1):
        t = low + (high - low) * k / steps
        nx, ny = math.cos(t) / major, math.sin(t) / minor
        size = math.hypot(nx, ny)
        ring.append((major * math.cos(t) - r * nx / size, minor * math.sin(t) - r * ny / size))
    ring.append((-4.0, -6.0) if third else (0.0, -5.0))
    ring = kept(ring, (0, 1), r)
    if third:
        x, y = major * math.cos(end), minor * math.sin(end)
        ring = kept(ring, (y / math.hypot(x, y), -x / math.hypot(x, y)), r)
    pairs = list(zip(ring, ring[1:] + ring[:1]))
    area = sum(p[0] * q[1] - q[0] * p[1] for p, q in pairs) / 2
    return area, sum(math.hypot(q[0] - p[0], q[1] - p[1]) for p, q in pairs)


def prism_left(major, minor, end, r, all_edges):
    """Steiner: what is left of the prism with all edges rounded, or with those at its foot kept sharp."""
    area, around = shrunk(major, minor, end, r)

    def grown(high):
        return (area * high + r * (2 * area + around * high) + r * r * pi * (high + around / 2)
                + 4 / 3 * pi * r ** 3)
    if all_edges:
        return grown(HIGH - 2 * r)
    return grown(0.0) / 2 + (area + around * r + pi * r * r) * (HIGH - r)


def outline_face(major, minor, end):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
    from OCP.gp import gp_Ax2, gp_Dir, gp_Elips, gp_Pnt
    ring = gp_Elips(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0)), major, minor)
    wire = BRepBuilderAPI_MakeWire()
    wire.Add(BRepBuilderAPI_MakeEdge(ring, 0.0, end).Edge())
    first = gp_Pnt(major, 0, 0)
    last = gp_Pnt(-major, 0, 0) if end >= pi - 1e-9 else gp_Pnt(major * math.cos(end), minor * math.sin(end), 0)
    corners = [last, first] if end >= pi - 1e-9 else [last, gp_Pnt(0, 0, 0), first]
    for a, b in zip(corners, corners[1:]):
        wire.Add(BRepBuilderAPI_MakeEdge(a, b).Edge())
    return BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()


def prism_of(p):
    body = extrude(outline_face(p.major, p.minor, math.radians(p.end)), HIGH)
    chosen = edges(body) if p.all_edges else edges(body, lambda x, y, z: z > 1e-3)
    body = fillet(body, p.r, chosen)
    return turned(body, p.angle, p.axis) if hasattr(p, 'axis') else body


# A ball with corners at its poles and around its equator, so that the flat faces of a grown body lie where they belong
BALL = '''
module ball(r) {
    k = $fn / 2;
    rotate_extrude() polygon([for (i = [0:k]) r * [i == 0 || i == k ? 0 : cos(180 * i / k - 90), sin(180 * i / k - 90)]]);
}
'''

# The shrunk body of a prism, grown again by a ball. Its outline is drawn point by point, with its corners where they
# belong: offset() of a faceted outline puts them beside their place by a part of the width of a facet. `tall` lets a
# tool reach out of a block.
ROUND_PRISM = BALL + '''
H = 12; n = ceil($fn * end / 180);
function off(t) = let(nx = cos(t) / major, ny = sin(t) / minor, s = norm([nx, ny]))
    [major * cos(t) - r * nx / s, minor * sin(t) - r * ny / s];
last = [major * cos(end), minor * sin(end)];
side = [last[1], -last[0]] / norm(last);                     // into the section, from the second line through the centre
function first(lo, hi, k) = let(m = (lo + hi) / 2) k == 0 ? m : off(m)[1] < r ? first(m, hi, k - 1) : first(lo, m, k - 1);
function second(lo, hi, k) = let(m = (lo + hi) / 2) k == 0 ? m
    : off(m) * side > r ? second(m, hi, k - 1) : second(lo, m, k - 1);
a = first(0, 90, 50);
b = end < 180 ? second(end - 90, end, 50) : 180 - a;
inner = concat([for (i = [0:n]) off(a + (b - a) * i / n)],
    end < 180 ? [[(r - side[1] * r) / side[0], r]] : []);
module section() { polygon(inner); }
module rounded(all, tall) {
    if (all) minkowski() { translate([0, 0, r]) linear_extrude(tall - 2 * r) section(); ball(r); }
    else intersection() {
        minkowski() { translate([0, 0, -r]) linear_extrude(tall) section(); ball(r); }
        translate([-40, -40, 0]) cube([80, 80, tall + 1]);
    }
}
'''


def prism(name, why, r, all_edges, major=LONG, minor=SHORT, end=180, off=None, rough=False, limits=None, **more):
    given = dict(r=r, all_edges=all_edges, major=major, minor=minor, end=end, **more)
    scad = ROUND_PRISM + ('rotate(a = angle, v = axis) ' if 'axis' in more else '') + 'rounded(all_edges == 1, H);'
    judges = dict(occt=prism_of, scad=scad, fn=(32, 64, 128) if end == 180 else (48, 96, 192))
    if off:
        judges.update(occt=None, no_occt=wrong_corner(off))
    if rough:
        judges.update(scad=None, no_scad=ROUGH)
    judges.update(limits or {})
    return Case(name, why, given, formula=lambda p: {
        'volume': prism_left(p.major, p.minor, math.radians(p.end), p.r, p.all_edges), 'bodies': 1}, **judges)


def pocket_body(p):
    block = box((50, 40, HIGH + 5), (-25, -20, -5))
    body = cut(block, extrude(outline_face(LONG, SHORT, pi), HIGH + 1))
    chosen = edges(body, lambda x, y, z: -1e-3 <= z < HIGH - 0.1 and abs(x) < 15.1 and -0.1 < y < 10.1)
    assert len(chosen) == 4
    return fillet(body, p.r, chosen)


def pocket(name, why, r, off):
    scad = ('major = 15; minor = 10; end = 180;' + ROUND_PRISM
            + 'difference() { translate([-25, -20, -5]) cube([50, 40, H + 5]); rounded(true, H + 1 + r); }')
    return Case(name, why, dict(r=r), no_occt=wrong_corner(off), scad=scad, fn=(32, 64, 128),
                formula=lambda p: {'volume': 50 * 40 * (HIGH + 5) - prism_left(LONG, SHORT, pi, p.r, False),
                                   'bodies': 1})


# ---- a cone frustum, cut in half or beside its axis ----

SLOPE = math.atan(6 / 15)


def frustum(beside):
    """Radii 12 and 6, height 15; the half y >= 0, or what lies beyond y = beside."""
    face = polygon([(0, 0, 0), (12, 0, 0), (6, 0, 15), (0, 0, 15)])
    if beside == 0:
        return revolve(face, 180)
    return common(revolve(face), box((40, 20, 15), (-20, beside, 0)))


def frustum_left(beside, r):
    """Steiner for all edges: at the height z the wall of the shrunk body is nearer to the axis by r / cos of its slope,
    and its section is the part of a circle beyond y = beside + r."""
    a = beside + r
    wall = lambda z: 12 - 0.4 * z - r / math.cos(SLOPE)
    part = lambda z: wall(z) ** 2 * math.acos(a / wall(z)) - a * math.sqrt(wall(z) ** 2 - a * a)
    chord = lambda z: 2 * math.sqrt(wall(z) ** 2 - a * a)
    around = lambda z: 2 * wall(z) * math.acos(a / wall(z))
    low, high = r, 15 - r
    few = lambda f: integral(low, high, f)

    def upright(z):
        turn = math.acos(-a / wall(z) * math.cos(SLOPE))
        along = 0.4 * wall(z) / math.sqrt(wall(z) ** 2 - a * a)     # the edge is a hyperbola
        return 2 * math.sqrt(1 + along ** 2) * turn
    area = few(chord) + few(lambda z: around(z) / math.cos(SLOPE)) + part(low) + part(high)
    ends = ((chord(low) + chord(high)) * pi / 2 + around(low) * (pi / 2 + SLOPE) + around(high) * (pi / 2 - SLOPE)
            + few(upright))
    bend = ends / 2 + few(lambda z: around(z) / wall(z) / 2)
    return few(part) + area * r + bend * r ** 2 + 4 / 3 * pi * r ** 3


def chosen_of(body, which):
    if which == 'all':
        return edges(body)
    slanted = lambda x, y, z: near(y, 0, 1e-5) and near(z, 7.5, 1e-5)
    if which == 'slanted':
        return edges(body, slanted)
    return edges(body, lambda x, y, z: slanted(x, y, z) or near(y, 6, 1e-5) and near(z, 15, 1e-5))


def frustum_of(p):
    body = frustum(p.beside)
    return fillet(body, p.r, chosen_of(body, p.which))


# A convex shrunk body as the hull of thin slices: at each height a circle beyond y = d, its corners exactly there.
# The other points are spread evenly, or, `lined`, lie in the directions of those of the ball.
SLICES = BALL + '''
step = 360 / $fn; m = $fn / 4; h = $fn / 2;
module slice(z, q, d, lined) {
    low = asin(d / q);
    angles = lined ? concat([low], [for (i = [0:h]) if (i * step > low && i * step < 180 - low) i * step], [180 - low])
        : [for (i = [0:h]) low + (180 - 2 * low) * i / h];
    translate([0, 0, z]) linear_extrude(0.00001) polygon([for (t = angles) q * [cos(t), sin(t)]]);
}
'''

FRUSTUM_SCAD = SLICES + '''
c = 15 / sqrt(261);                          // the cosine of the slope of the wall
function wall(z) = 12 - 0.4 * z - r / c;
minkowski() {
    hull() for (i = [0:m]) let(z = r + (15 - 2 * r - 0.00001) * i / m) slice(z, wall(z), beside + r, false);
    ball(r);
}'''


def cone_case(name, why, r, which='all', beside=0, off=None, rough=False, **more):
    given = dict(r=r, which=which, beside=beside)
    if which != 'all':
        return Case(name, why, given, occt=frustum_of,
                    no_scad='only some edges are round: the body is no shrunk body grown by a ball', **more)
    judges = {'occt': frustum_of, 'scad': FRUSTUM_SCAD, 'fn': (32, 64, 128), **more}
    if off:
        judges.update(occt=None, no_occt=wrong_corner(off))
    if rough:
        judges.update(scad=None, no_scad=ROUGH)
    return Case(name, why, given, formula=lambda p: {'volume': frustum_left(p.beside, p.r), 'bodies': 1}, **judges)


# ---- balls ----

def half_ball():
    return common(sphere(BIG), box((30, 30, 15), (-15, -15, 0)))


def half_ball_of(p):
    body = half_ball()
    return fillet(body, p.r, edges(body, lambda x, y, z: near(z, 0, 1e-5) and near(math.hypot(x, y), BIG, 1e-5)))


def half_ball_left(r):
    ball = BIG - r
    high = ball - r
    rim = math.sqrt(ball * ball - r * r)
    volume = pi * high * high * (3 * ball - high) / 3
    area = 2 * pi * ball * high + pi * rim * rim
    bend = 2 * pi * high + pi * rim * math.acos(-r / ball)
    return volume + area * r + bend * r * r + 4 / 3 * pi * r ** 3


# The section of the grown cap, turned: a ball times a ball would take OpenSCAD very long.
HALF_BALL_SCAD = '''
R = 10; n = $fn / 4;
foot = sqrt((R - r) * (R - r) - r * r);              // where the middle of the rolling ball goes around
turn = asin(r / (R - r));
rim = [for (a = concat([for (k = [0:n]) -90 + 90 * k / n], [for (k = [1:n]) turn * k / n]))
    [foot + r * cos(a), r + r * sin(a)]];                       // one point at its widest place
dome = [for (k = [0:n]) let(a = turn + (90 - turn) * k / n) R * [cos(a), sin(a)]];
rotate_extrude() polygon(concat([[0, 0]], rim, dome));'''


def half_ball_case(name, why, r):
    return Case(name, why, dict(r=r), occt=half_ball_of, scad=HALF_BALL_SCAD,
                formula=lambda p: {'volume': half_ball_left(p.r), 'bodies': 1})


def quarter_ball():
    return common(sphere(BIG), box((30, 15, 15), (-15, 0, 0)))


def quarter_ball_of(p):
    body = quarter_ball()
    chosen = edges(body)
    assert len(chosen) >= 3
    return fillet(body, p.r, chosen)


def quarter_ball_left(r):
    """Steiner: the shrunk body is the ball of radius s = R - r beyond y = r and z = r, taken in slices across x."""
    s = BIG - r
    end = math.sqrt(s * s - 2 * r * r)

    def across(f):
        # With x = end sin(t) the slices run out without a root at their ends
        return integral(-pi / 2, pi / 2, lambda t: f(end * math.sin(t)) * end * math.cos(t))
    wide = lambda x: math.sqrt(s * s - x * x)

    def part(x):
        q = wide(x)
        y = math.sqrt(max(q * q - r * r, 0.0))
        below = lambda v: (v * math.sqrt(max(q * q - v * v, 0.0)) + q * q * math.asin(v / q)) / 2
        return below(y) - below(r) - r * (y - r)
    volume = across(part)
    curved = across(lambda x: s * (pi / 2 - 2 * math.asin(min(r / wide(x), 1.0))))
    rim = math.sqrt(s * s - r * r)
    flat = rim * rim * math.acos(r / rim) - r * math.sqrt(rim * rim - r * r)
    arc = rim * (pi - 2 * math.asin(r / rim))
    bend = curved / s + 2 * end * pi / 4 + 2 * arc * math.acos(-r / s) / 2
    return volume + (curved + 2 * flat) * r + bend * r * r + 4 / 3 * pi * r ** 3


QUARTER_BALL_SCAD = SLICES + '''
R = 10; s = R - r;
top = sqrt(s * s - r * r);
minkowski() {
    hull() for (i = [0:m]) let(low = asin(r / s), a = low + (asin(top / s) - low) * 0.99999 * i / m)
        slice(s * sin(a), s * cos(a), r, true);
    ball(r);
}'''


def quarter_ball_case(name, why, r, off, **more):
    return Case(name, why, dict(r=r), no_occt=wrong_corner(off), scad=QUARTER_BALL_SCAD, **{'fn': (32, 64, 128), **more},
                formula=lambda p: {'volume': quarter_ball_left(p.r), 'bodies': 1})


# A ball that stands out of the top of a block, its centre `deep` below the face

def sunk_of(p):
    body = join(box((40, 40, 20)), sphere(BIG, (20, 20, 20 - p.deep)))
    ring = math.sqrt(BIG ** 2 - p.deep ** 2)
    chosen = edges(body, lambda x, y, z: near(z, 20, 1e-5) and near(math.hypot(x - 20, y - 20), ring, 1e-5))
    return fillet(body, p.r, chosen)


def sunk_left(p):
    c, r = -p.deep, p.r
    rho = math.sqrt((BIG + r) ** 2 - (r - c) ** 2)
    touch = c + (r - c) * BIG / (BIG + r)
    added = pi * integral(0, touch, lambda z: (rho - math.sqrt(max(r * r - (z - r) ** 2, 0.0))) ** 2
                          - (BIG ** 2 - (z - c) ** 2))
    cap = BIG + c
    # The root at z = 0 makes the sum slow there: it is taken in z = u^2
    added = pi * integral(0, math.sqrt(touch), lambda u: 2 * u * (
        (rho - math.sqrt(max(r * r - (u * u - r) ** 2, 0.0))) ** 2 - (BIG ** 2 - (u * u - c) ** 2)))
    return 40 * 40 * 20 + pi * cap ** 2 * (3 * BIG - cap) / 3 + added


SUNK_SCAD = '''
R = 10; c = -deep; n = $fn / 4;
rho = sqrt((R + r) * (R + r) - (r - c) * (r - c));
last = atan2(c - r, -rho) + 360;                 // from the middle of the rolling ball to the one of the standing ball
low = asin(((r - c) * R / (R + r)) / R);
fill = [for (k = [0:n]) let(a = 270 - (270 - last) * k / n) [rho + r * cos(a), r + r * sin(a)]];
dome = [for (k = [0:n]) let(a = low + (90 - low) * k / n) [R * cos(a), c + R * sin(a)]];
union() {
    cube([40, 40, 20]);
    translate([20, 20, 20]) rotate_extrude() polygon(concat([[0, -0.02], [rho, -0.02]], fill, dome));
}'''


def sunk_case(name, why, r, deep):
    return Case(name, why, dict(r=r, deep=deep), occt=sunk_of, scad=SUNK_SCAD, fn=(96, 192, 384),
                formula=lambda p: {'volume': sunk_left(p), 'bodies': 1})


# ---- a side wall that is twisted ----

def twisted_of(p):
    """A block 40 x 20 x 10 whose front wall leans from `lean` degrees inwards to as much outwards."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakePolygon
    from OCP.BRepOffsetAPI import BRepOffsetAPI_ThruSections
    from occt import done, spot
    way = 10 * math.tan(math.radians(p.lean))

    def ring(z, first, last):
        maker = BRepBuilderAPI_MakePolygon()
        for q in ((0, first, z), (40, last, z), (40, 20, z), (0, 20, z)):
            maker.Add(spot(q))
        maker.Close()
        return maker.Wire()
    loft = BRepOffsetAPI_ThruSections(True, True)
    loft.AddWire(ring(0, 0, 0))
    loft.AddWire(ring(10, way, -way))
    body = done(loft, 'loft')
    chosen = edges(body, lambda x, y, z: near(z, 10) and near(x, 20) and near(y, 0))
    assert len(chosen) == 1
    return fillet(body, p.r, chosen)


def twisted_case(name, why, r, lean=10, **more):
    return Case(name, why, dict(r=r, lean=lean), occt=twisted_of, **more,
                no_scad='the wall is a twisted surface: the body is no shrunk body grown by a ball')


# ---- what has to be refused ----

def refused(name, why, body, r, pick=None):
    def made(p):
        shape = body()
        return fillet(shape, p.r, edges(shape, pick))
    return Case(name, why, dict(r=r), occt=made, refused=True)


half_cylinder = dict(major=BIG, minor=BIG)
# The body with all edges rounded is a smaller one grown by the ball, so its box is known: its least y is -4.7786075
TURNED_BOX = dict(wider={'box': 2e-3}, wider_why='OpenSCAD extrapolates the box of facets that lie along no axis: it '
                  'gives -4.7775328 where the exact body, a smaller one grown by the ball, ends at -4.7786075')

CASES = [
    prism('branch_half_ellipse_all_one', 'All six edges of half an ellipse raised: three meet at both ends of the flat '
          'side, one of them an ellipse.', 1, 1, off=0.007),
    prism('branch_half_ellipse_all_two', 'The same with 2.', 2, 1, off=0.022),
    prism('branch_half_ellipse_all_four', 'The same with 4, near the smallest radius of the ellipse.', 4, 1, off=0.26),
    prism('branch_half_ellipse_top_one', 'The four edges that are not at the foot: the upright ones end below in a face '
          'that stays.', 1, 0, off=0.007),
    prism('branch_half_ellipse_top_two', 'The same with 2.', 2, 0, off=0.02),
    prism('branch_half_ellipse_top_four', 'The same with 4.', 4, 0, off=0.22),
    pocket('branch_pocket_one', 'The floor edges of a half elliptic pocket and its two upright inner edges.', 1, 0.007),
    pocket('branch_pocket_two', 'The same with 2.', 2, 0.02),
    prism('branch_third_all_two', 'A third of an ellipse between two lines through its centre, all edges: the corners '
          'have three different angles.', 2, 1, end=120, rough=True),
    prism('branch_third_top_one', 'The same, the edges at the foot kept sharp.', 1, 0, end=120, off=0.007, limits=rough_facets(inertia=1.5e-5)),
    prism('branch_third_top_three', 'The same with 3.', 3, 0, end=120, rough=True),
    prism('branch_cylinder_turned_all', 'Half a cylinder that lies along no axis, all six edges.', 2, 1,
          axis=AXIS, angle=TURN, **half_cylinder, off=0.015, limits=TURNED_BOX),
    prism('branch_cylinder_turned_top', 'The same, the edges at the foot kept sharp.', 3, 0, axis=AXIS, angle=TURN,
          **half_cylinder, off=0.037, limits=TURNED_BOX),

    cone_case('turn_cone_slanted_one', 'Only the two slanted edges of half a cone frustum: they run out into the flat '
              'ends.', 1, 'slanted'),
    cone_case('turn_cone_slanted_two', 'The same with 2.', 2, 'slanted', **occt_off(
        'OpenCascade makes the flat face beside the two roundings 195.68265 mm2; the integral of its border is '
        '195.66581', area=1e-4)),
    cone_case('turn_cone_all_half', 'All six edges of half a cone frustum.', 0.5, rough=True, **occt_off(
        'at its corners points of OpenCascade lie 0.0038 mm beside the body moved inwards by r and out again',
        points=4e-3, normals=2.5, area=1.5e-5)),
    cone_case('turn_cone_all_one', 'The same with 1.', 1, off=0.014, **short(2e-5)),
    cone_case('turn_cone_all_two', 'The same with 2.', 2, off=0.04),
    cone_case('turn_cut_one', 'A cone frustum cut 3 beside its axis, all edges: two of them are hyperbolas.', 1,
              beside=3, off=0.11),
    cone_case('turn_cut_small', 'The same with a ball of 0.1.', 0.1, beside=3, rough=True, **occt_off(
        'at its corners points of OpenCascade lie 0.0026 mm beside the body moved inwards by r and out again',
        points=3e-3, normals=4.0)),

    half_ball_case('turn_half_ball_one', 'The rim of half a ball: the ball turns away from the flat face.', 1),
    half_ball_case('turn_half_ball_two', 'The same with 2.', 2),
    half_ball_case('turn_half_ball_four', 'The same with 4.', 4),
    half_ball_case('turn_half_ball_almost', 'A ball of 4.9, just below the 5 where the two lines of contact meet.', 4.9),
    quarter_ball_case('turn_quarter_ball_one', 'A quarter of a ball, all three edges: two are half circles and both '
                      'corners join three edges.', 1, 0.0076, **rough_facets(area=1.5e-5)),
    quarter_ball_case('turn_quarter_ball_two', 'The same with 2.', 2, 0.064, fn=(48, 96, 192),
                      **rough_facets(volume=2.5e-5, area=2.5e-5, inertia=4e-5)),
    sunk_case('turn_sunk_ball_two', 'A ball that stands out of a block, the inner edge around it.', 2, 4),
    sunk_case('turn_sunk_ball_five', 'A ball of 5 around a ball that stands out nearly half.', 5, 1),
    twisted_case('turn_twisted_one', 'The upper edge of a wall that leans from 10 degrees in to 10 degrees out: the '
                 'angle of the edge changes all the way.', 1),
    twisted_case('turn_twisted_three', 'The same with 3.', 3,
                 **occt_off('the flat face of OpenCascade has 679.19496 mm2; the integral over the place of the ball, '
                            'which touches the exact wall, gives 679.153334, and so do we', area=1e-4, points=1e-3)),

    refused('turn_refused_half_ball', 'A ball of 6 does not fit between the face of half a ball and its curve.',
            half_ball, 6, lambda x, y, z: near(z, 0, 1e-5)),
    refused('turn_refused_cone', 'A ball of 7 on all edges of half a cone frustum of 6 to 12.', lambda: frustum(0), 7),
    refused('branch_refused_ellipse', 'A ball of 7 on all edges of a prism 12 high.',
            lambda: extrude(outline_face(LONG, SHORT, pi), HIGH), 7),
]
