# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Rod: a thread from end to end, cut flat across the axis."""
# In the plane through the axis the thread is a chain of lines and arcs. A point of it at the distance r from the axis
# and the height z goes up while it turns; the cut across the axis at the height h meets it at 2 pi (h - z) / lead.
# So each piece of the chain gives a face whose lower and upper border lie in the ends, without any cutting:
#     r cos(a h - b), r sin(a h - b), h      with a = 2 pi / lead and b = a z
# OpenCascade gets these faces as splines fitted to 2e-9 of their size and sews them. OpenSCAD gets the cut across the
# axis as a twisted extrusion; a thread on a cone is not one,
# there and for square threads it is a polyhedron over the same points.
# The numbers of the standards are written down here a second time, from their formulas. `threads_cut.py` takes the rods
# from here.
import types
from math import pi, tau, cos, sin, tan, sqrt, hypot, radians, atan2, ceil

import numpy as np

import occt
from judge import Case
from ops import threads_coil as coil

if not occt.MISSING:
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeSolid, BRepBuilderAPI_Sewing
    from OCP.Geom import Geom_BSplineSurface
    from OCP.TColgp import TColgp_Array2OfPnt
    from OCP.TopAbs import TopAbs_SHELL

INCH = 25.4


# The threads: flanks in degrees (to the free end, to the head), thickness of the ridge, then for bolt and nut
# the largest, the pitch and the smallest diameter with the radius of the arc there, 0 for a flat one

def sixty(d, p, starts=1):
    """ISO 68-1 and ASME B1.1. The bolt has a round ground with H/6."""
    h = sqrt(0.75) * p
    d2 = d - 0.75 * h
    return dict(pitch=p, starts=starts, flanks=[30, 30], ridge=p / 2, taper=0,
                bolt=[d, d2, d2 - 2 * h / 3, 0, h / 6], nut=[d, d2, d - 1.25 * h, 0, 0])


def whitworth(d, tpi, taper=0.0):
    """ISO 228-1 and ISO 7-1. Their tables count with the height 0.640327 P rounded to 0.001 mm."""
    p = INCH / tpi
    h = round(0.640327 * p, 3)
    side = [d, d - h, d - 2 * h, 0.137329 * p, 0.137329 * p]
    return dict(pitch=p, starts=1, flanks=[27.5, 27.5], ridge=p / 2, taper=taper, bolt=side, nut=side)


def trapezoid(d, p, ac, starts=1):
    """ISO 2904."""
    return dict(pitch=p, starts=starts, flanks=[15, 15], ridge=p / 2, taper=0,
                bolt=[d, d - p / 2, d - p - 2 * ac, 0, 0], nut=[d + 2 * ac, d - p / 2, d - p, 0, 0])


THREADS = {
    'M10': sixty(10, 1.5), 'M1x0.25': sixty(1, 0.25), 'M64x6': sixty(64, 6), 'M12x1': sixty(12, 1),
    '1/4-20 UNC': sixty(0.25 * INCH, INCH / 20),
    'G 1/8': whitworth(9.728, 28), 'R 1/8': whitworth(9.728, 28, 1 / 32),
    'Rc 1/8': whitworth(9.728, 28, 1 / 32),
    'Tr 20x4': trapezoid(20, 4, 0.25), 'Tr 20x8 P4': trapezoid(20, 4, 0.25, 2),
    # ASME B1.5, general purpose: a gap of 0.01 inch at ten threads per inch
    '1/2-10 ACME': dict(pitch=INCH / 10, starts=1, flanks=[14.5, 14.5], ridge=INCH / 20, taper=0,
                        bolt=[0.5 * INCH, 0.45 * INCH, 0.38 * INCH, 0, 0],
                        nut=[0.52 * INCH, 0.45 * INCH, 0.4 * INCH, 0, 0]),
    # DIN 513: 3 degrees on the side of the load, 30 on the other
    'S 20x4': dict(pitch=4, starts=1, flanks=None, ridge=2, taper=0, bolt=[20, 17, 20 - 1.735534 * 4, 0, 0.12427 * 4],
                   nut=None),
    'Sq 20x8 P4': dict(pitch=4, starts=2, flanks=[0, 0], ridge=2, taper=0, bolt=[20, 18, 16, 0, 0],
                     nut=[20, 18, 16, 0, 0]),
    # DIN 405
    'Rd 20x1/8': dict(pitch=INCH / 8, starts=1, flanks=[15, 15], ridge=INCH / 16, taper=0,
                      bolt=[20, 20 - INCH / 16, 20 - INCH / 8, 0.238507 * INCH / 8, 0.238507 * INCH / 8],
                      nut=[20 + 0.1 * INCH / 8, 20 - INCH / 16, 20 - 0.9 * INCH / 8, 0.221047 * INCH / 8,
                           0.255967 * INCH / 8]),
}


def meet(a, u, b, v):
    """Where the lines a + s u and b + t v meet."""
    det = u[0] * -v[1] + v[0] * u[1]
    if abs(det) < 1e-12:
        raise occt.Refused('two lines of the thread do not meet')
    s = ((b[0] - a[0]) * -v[1] + v[0] * (b[1] - a[1])) / det
    return a[0] + s * u[0], a[1] + s * u[1]


def chain_of(t, inside, sizes, air, raised=0.0):
    """The pieces of one lead: [r, z, r, z] for a line, [middle r, middle z, radius, from, to] for an arc in degrees.
    `raised` lets a flat crest (or, for the nut, its flat inner tips) stand out so far: the caller cuts there."""
    major, pitch_d, minor, over, under = sizes
    p, g = t['pitch'], t['taper']
    one, two = [radians(x) for x in (t['flanks'][::-1] if inside else t['flanks'])]
    if inside:
        g = -g
    gap = air if inside else -air                    # the void of a nut grows, a bolt shrinks
    half = t['ridge'] / 2
    low = (pitch_d / 2 - g * half, -half - gap / cos(one)), (cos(one), sin(one))
    high = (pitch_d / 2 + g * half, half + gap / cos(two)), (cos(two), -sin(two))
    lift = lambda q, n: (q[0] + g * p * n, q[1] + p * n)
    outer = major / 2 + gap + (0 if inside else raised)
    inner = minor / 2 + gap - (raised if inside else 0)
    flat = lambda r: ((r, 0.0), (g, 1.0))
    after = lift(low[0], 1), low[1]

    def tip(a, b, r, arc, away):
        """The end on flank a, the end on flank b and what lies between."""
        if not arc:
            ends = meet(*a, *flat(r)), meet(*b, *flat(r))
            if ends[1][1] - ends[0][1] < 1e-9:
                raise occt.Refused('the flanks cross before they reach the tip')
            return ends[0], ends[1], [*ends[0], *ends[1]]
        sharp = meet(*a, *b)
        # The arc touches both flanks; they are as steep on both sides of it, or not
        u = np.array(a[1]) * away
        v = np.array(b[1]) * away
        between = abs(atan2(u[0] * v[1] - u[1] * v[0], u @ v))
        far = arc / tan(between / 2)
        ends = np.array(sharp) - u * far, np.array(sharp) - v * far
        middle = np.array(sharp) - (u + v) / np.linalg.norm(u + v) * arc / sin(between / 2)
        angle = [atan2(*(e - middle)[::-1]) for e in ends]
        turn = (angle[1] - angle[0] + pi) % tau - pi
        return tuple(ends[0]), tuple(ends[1]), [*middle, arc, angle[0] * 180 / pi, (angle[0] + turn) * 180 / pi]

    # A gap makes the arcs of the side it is taken from sharper and the others rounder
    a, b, crest = tip(low, high, outer, over and over + gap, 1)
    c, d, ground = tip(high, after, inner, under and under - gap, -1)
    if b[0] <= c[0] or min(q[0] for q in (a, b, c, d)) <= 0:
        raise occt.Refused('the flanks have no length, or the thread reaches its axis')
    back = lift(d, -1)
    pieces = []
    for n in range(t['starts']):
        for piece in ([*back, *a], crest, [*b, *c], ground):
            q = [float(x) for x in piece]
            q[0] += g * p * n
            q[1] += p * n
            if len(q) == 4:
                q[2] += g * p * n
                q[3] += p * n
            pieces.append(q)
    return pieces, g


def at(piece, u):
    """Distance from the axis and height of the place u, from 0 to 1."""
    if len(piece) == 4:
        return piece[0] + (piece[2] - piece[0]) * u, piece[1] + (piece[3] - piece[1]) * u
    angle = radians(piece[3] + (piece[4] - piece[3]) * u)
    return piece[0] + piece[2] * cos(angle), piece[1] + piece[2] * sin(angle)


def spline(function, start, end):
    """The fit with as few pieces as it takes."""
    spans = 2
    while True:
        try:
            return coil.fit(function, start, end, spans)
        except ValueError:
            spans *= 2
            if spans > 3000:
                raise


def rod(pieces, g, lead, low, high):
    """The solid between two heights, right-handed, with its axis along z."""
    if high - low < 1e-9:
        raise occt.Refused('a thread without a length')
    a = tau / lead
    up, edges = spline(lambda h: (cos(a * h), sin(a * h), h * cos(a * h), h * sin(a * h), h), low, high), {0: [], 1: []}
    sewing = BRepBuilderAPI_Sewing(1e-6)
    for piece in pieces:
        def across(u):
            r, z = at(piece, u)
            level = r - g * z
            return level * cos(a * z), level * sin(a * z), cos(a * z), sin(a * z), 1.0
        uknots, umults, side = spline(across, 0.0, 1.0)
        knots, mults, way = up
        net = TColgp_Array2OfPnt(1, len(side), 1, len(way))
        for i, (x, y, c, s, _) in enumerate(side, 1):
            for j, (cx, sx, hc, hs, h) in enumerate(way, 1):
                net.SetValue(i, j, coil.point((x * cx + y * sx + g * (c * hc + s * hs),
                                               x * sx - y * cx + g * (c * hs - s * hc), h)))
        surface = Geom_BSplineSurface(net, coil.reals(uknots), coil.reals(knots), coil.whole_numbers(umults),
                                      coil.whole_numbers(mults), 5, 5)
        sewing.Add(BRepBuilderAPI_MakeFace(surface, 1e-7).Face())
        for end, h in enumerate((low, high)):
            def rim(u):
                r, z = at(piece, u)
                r += g * (h - z)
                return r * cos(a * (h - z)), r * sin(a * (h - z)), h
            spans = 2
            while True:
                try:
                    edges[end].append(coil.curve_edge(rim, 0.0, 1.0, per_turn=spans * tau))
                    break
                except ValueError:
                    spans *= 2
    for rim in edges.values():
        sewing.Add(BRepBuilderAPI_MakeFace(coil.wire_of(rim), True).Face())
    sewing.Perform()
    shells = occt.parts(sewing.SewedShape(), TopAbs_SHELL)
    if len(shells) != 1:
        raise occt.Refused('the faces do not close up')
    return coil.outwards(BRepBuilderAPI_MakeSolid(shells[0]).Solid())


def placed(shape, p):
    if p.left:
        shape = occt.mirrored(shape, (0, 1, 0))
    if p.lean:
        shape = occt.turned(shape, p.lean, (0, 1, 0))
    return occt.moved(shape, p.at)


def occt_rod(p):
    low, high = p.ends
    chain, g = chain_of(THREADS[p.name.replace('_', ' ')], p.inside, p.sizes, p.air)
    shape = rod(chain, g, p.lead, low, high)
    crest = max(at(q, u)[0] - g * at(q, u)[1] for q in chain for u in (0, 0.5, 1))
    long = high - low + p.lead
    for h, into, by in ((low, 1, p.chamfers[0]), (high, -1, p.chamfers[1])):
        if by:
            r = crest + g * h - by
            shape = occt.common(shape, occt.cone(r, r + long, long, (0, 0, h), (0, 0, into)))
    return placed(shape, p)


SCAD = '''
// Points on a piece of the chain, more of them where it goes far around the axis
function spot(q, u) = len(q) == 4 ? [q[0] + (q[2] - q[0]) * u, q[1] + (q[3] - q[1]) * u]
    : let (w = q[3] + (q[4] - q[3]) * u) [q[0] + q[2] * cos(w), q[1] + q[2] * sin(w)];
// An arc gets a point in its middle, which is its farthest one
function count(q) = (len(q) == 4 ? 1 : 2) * $fn / 24
    * max(1, ceil((len(q) == 4 ? 24 : 12) * abs(spot(q, 1)[1] - spot(q, 0)[1]) / lead - 1e-6));
function spots(chain) = [for (q = chain) for (i = [0 : count(q) - 1]) spot(q, i / count(q))];
function round_at(r, w, h) = [r * cos(w), r * sin(w), h];
module rod(chain, low, high) {
    long = high - low;
    steps = max(1, ceil(24 * long / lead - 1e-6)) * $fn / 24;
    // OpenSCAD divides the sides of flat screws now one way, now the other, and its volume does not run evenly
    screws = len([for (q = chain) if (len(q) == 4 && q[1] == q[3]) 1]) > 0;
    if (grows == 0 && !screws)
        // Flat outlines get cut to a grid: a larger outline that is scaled back loses 64 times less
        translate([0, 0, low]) scale([1 / 64, 1 / 64, 1])
            linear_extrude(height = long, twist = -360 * long / lead, slices = steps)
                polygon([for (q = spots(chain)) let (w = 360 * (low - q[1]) / lead) 64 * q[0] * [cos(w), sin(w)]]);
    else {
        points = spots(chain);
        m = len(points);
        rings = [for (i = [0 : steps]) let (h = low + long * i / steps)
            [for (q = points) round_at(q[0] + grows * (h - q[1]), 360 * (h - q[1]) / lead, h)]];
        // One step up and one step along the chain turn against each other: the diagonal that joins both hardly turns
        polyhedron([for (r = rings, q = r) q], concat(
            [for (i = [0 : steps - 1], j = [0 : m - 1], t = [0 : 1]) let (k = (j + 1) % m)
                t == 0 ? [i * m + j, i * m + k, (i + 1) * m + k] : [i * m + j, (i + 1) * m + k, (i + 1) * m + j]],
            [[for (j = [m - 1 : -1 : 0]) j]], [[for (j = [0 : m - 1]) steps * m + j]]));
    }
}
module place() translate(at) rotate([0, lean, 0]) if (left == 1) mirror([0, 1, 0]) children(); else children();
'''

ROD_SCAD = SCAD + '''
long = ends[1] - ends[0] + lead;
place() intersection() {
    rod(chain, ends[0], ends[1]);
    if (chamfers[0] > 0) translate([0, 0, ends[0]])
        cylinder(r1 = crest - chamfers[0], r2 = crest - chamfers[0] + long, h = long);
    if (chamfers[1] > 0) translate([0, 0, ends[1] - long])
        cylinder(r2 = crest - chamfers[1], r1 = crest - chamfers[1] + long, h = long);
}
'''
PLAIN_SCAD = SCAD + 'place() rod(chain, ends[0], ends[1]);\n'


def across(chain, g, lead, low, high):
    """The volume between two heights: a cut has the area pi / lead times the integral of r^2 over the height."""
    x, w = np.polynomial.legendre.leggauss(24)
    total = 0.0
    # The cone changes the radius with the height: a second integral, of a polynomial of degree 2
    for xi, wi in zip(x, w):
        h = low + (high - low) * (xi + 1) / 2
        area = 0.0
        for q in chain:
            for a, b in zip(x, w):
                u, e = (a + 1) / 2, 1e-5
                r, z = at(q, u)
                if len(q) == 4:
                    dz = q[3] - q[1]
                else:
                    angle = radians(q[3] + (q[4] - q[3]) * u)
                    dz = q[2] * cos(angle) * radians(q[4] - q[3])
                area += b / 2 * (r + g * (h - z)) ** 2 * dz
        total += wi / 2 * (high - low) * pi / lead * area
    return total


def skin(chain, lead, low, high):
    """The area of the faces that wind around, without a cone: a piece r(u), z(u) that turns through the angle t and
    climbs with c = lead / 2 pi has the area t times the integral of sqrt(r^2 (r'^2 + z'^2) + c^2 r'^2)."""
    x, w = np.polynomial.legendre.leggauss(40)
    total, c = 0.0, lead / tau
    for q in chain:
        for a, b in zip(x, w):
            u = (a + 1) / 2
            r, _ = at(q, u)
            if len(q) == 4:
                dr, dz = q[2] - q[0], q[3] - q[1]
            else:
                angle, by = radians(q[3] + (q[4] - q[3]) * u), radians(q[4] - q[3])
                dr, dz = -q[2] * sin(angle) * by, q[2] * cos(angle) * by
            total += b / 2 * sqrt(r * r * (dr * dr + dz * dz) + (c * dr) ** 2)
    return total * (high - low) / c


def formula(p):
    if any(p.chamfers):
        return {'bodies': 1}
    volume = across(p.chain, p.grows, p.lead, *p.ends)
    if p.grows:
        return {'volume': volume, 'bodies': 1}
    area = skin(p.chain, p.lead, *p.ends) + 2 * volume / (p.ends[1] - p.ends[0])
    return {'volume': volume, 'area': area, 'bodies': 1}


def parameters(name, **given):
    t = THREADS[name]
    if t['flanks'] is None:
        t['flanks'] = [30, 3]
    p = dict(name=name.replace(' ', '_'), inside=0, ends=[0, 2.25 * t['pitch']], air=0.0, left=0, at=[0, 0, 0], lean=0,
             chamfers=[0, 0],
             **{'class': 'none'})
    sizes = given.pop('sizes', None)
    p.update(given)
    p['sizes'] = [float(x) for x in sizes or t['nut' if p['inside'] else 'bolt']]
    p['lead'] = t['pitch'] * t['starts']
    return p


FAR = 'OpenSCAD writes its triangles with six digits: this far from the origin they are too rough'


def case(name, why, thread, **given):
    fn = given.pop('fn', (24, 48, 96))
    refused = given.pop('refused', False)
    more = {k: given.pop(k) for k in ('wider', 'wider_why') if k in given}
    p = parameters(thread, **given)
    if refused:
        return Case(name, why, p, occt=occt_rod, refused=True)
    chain, g = chain_of(THREADS[thread], p['inside'], p['sizes'], p['air'])
    p.update(chain=chain, grows=g, crest=max(at(q, u)[0] - g * at(q, u)[1] for q in chain for u in (0, 0.5, 1)))
    if max(abs(x) for x in p['at']) > 100:
        return Case(name, why, p, occt=occt_rod, formula=formula, no_scad=FAR, **more)
    return Case(name, why, p, occt=occt_rod, scad=ROD_SCAD if any(p['chamfers']) else PLAIN_SCAD, formula=formula,
                fn=fn, **more)


CASES = [
    case('metric', 'The ordinary one: flat crest, round ground.', 'M10'),
    case('metric_fine_as_tool', 'What a nut leaves free: the crest and the ground are flat, other diameters.', 'M12x1',
         inside=1),
    case('unified', 'Sizes in inches.', '1/4-20 UNC', ends=[0, 5.0]),
    case('pipe', 'Crest and ground are both round.', 'G 1/8'),
    case('pipe_on_a_cone', 'The radius grows with the height, the flanks keep their angle.', 'R 1/8',
         ends=[-2 * INCH / 28, 2.25 * INCH / 28]),
    case('pipe_on_a_cone_as_tool', 'The void of a tapered hole gets narrower.', 'Rc 1/8', inside=1),
    case('trapezoid', 'Flat crest and ground.', 'Tr 20x4'),
    case('two_starts_left', 'Two ridges side by side, and the mirror image.', 'Tr 20x8 P4', left=1),
    case('trapezoid_as_tool', 'The nut has air at its ground.', 'Tr 20x4', inside=1),
    case('acme', 'Flanks of 14.5 degrees.', '1/2-10 ACME'),
    case('acme_as_tool', 'The nut of ACME.', '1/2-10 ACME', inside=1),
    case('buttress', 'The two flanks differ: 30 degrees to the free end, 3 to the head.', 'S 20x4'),
    case('square_two_starts', 'Flanks straight across the axis: flat screws.', 'Sq 20x8 P4',
         wider={'inertia': 0.02}, wider_why='OpenCascade integrates the moments of flat screws wrongly: they change by '
         '2 % with its own tolerance. Every cut across the axis is the same here, so the first two moments together '
         'are the third and L^2 V / 6: 130938.4 as of OpenSCAD, and not 131962.4'),
    case('round', 'Large arcs and short flanks.', 'Rd 20x1/8'),
    case('round_as_tool', 'The arcs of the nut differ from each other.', 'Rd 20x1/8', inside=1),
    # ISO 965-2, M10 6g: 9.732 to 9.968, 8.862 to 8.994
    case('thickest_6g', 'The largest bolt of the class.', 'M10', **{'class': '6g_tight'},
         sizes=[9.968, 8.994, 8.994 - sqrt(0.75), 0, sqrt(0.75) / 4]),
    case('thinnest_6g', 'The smallest bolt of the class.', 'M10', **{'class': '6g_loose'},
         sizes=[9.732, 8.862, 8.862 - sqrt(0.75), 0, sqrt(0.75) / 4]),
    case('air_for_printing', 'All sides give way: the crest gets narrower, the round ground wider.', 'M10', air=0.1),
    case('air_in_a_round_nut', 'The arc at the crest gets sharper, the other one rounder.', 'G 1/8', inside=1,
         air=0.05),
    case('chamfers', 'Both ends cut at 45 degrees.', 'M10', chamfers=[1.2, 0.8], ends=[0, 6]),
    case('shorter_than_a_pitch', 'Less than one turn between the ends.', 'M10', ends=[0.25, 0.8125],
         fn=(96, 192, 384)),
    case('tiny', 'One millimetre across.', 'M1x0.25', ends=[0, 1]),
    case('large', 'A long way around: many facets.', 'M64x6', ends=[0, 8]),
    case('leaning', 'At a slant and left.', 'M10', at=[9, -4, 3], lean=35, left=1, fn=(96, 192, 384)),
    case('far_and_leaning', 'Far from the origin and at a slant.', 'M10', at=[900, -400, 300], lean=35, left=1),
    case('too_much_air', 'The gap eats up the crest: the flanks cross.', 'M10', air=0.4, refused=True),
    case('no_length', 'Both ends at one height.', 'M10', ends=[1, 1], refused=True),
]
