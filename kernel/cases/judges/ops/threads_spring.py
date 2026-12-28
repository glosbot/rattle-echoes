# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Springs of round wire: compression springs with their ends closed and ground, tension springs with hooks."""
# The exact definition is that of `feature/src/coil/spring.rs`, written here again. The wire is swept along its middle:
# OpenCascade along splines fitted to 1e-9 mm and along exact arcs and lines, OpenSCAD with one polyhedron whose rings
# follow the same way. A tube of round wire has the volume of its disc times the length of its middle (Pappus).
import importlib.util
import os
import types
from math import pi, tau, cos, sin, asin, atan, sqrt, hypot, radians, ceil

import numpy as np

import occt
from judge import Case

_spec = importlib.util.spec_from_file_location('sweeps', os.path.join(occt.__file__[:-len('occt.py')], 'ops',
                                                                     'threads_coil.py'))
sweeps = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(sweeps)

if not occt.MISSING:
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
    from OCP.gp import gp_Ax2, gp_Circ, gp_Dir

Z = sweeps.Z
PASSAGE = 0.25                  # by how many turns the pitch goes from that of the closed turns to the active one


def close_pitch(radius, apart):
    """The pitch with which the middles of two neighbouring turns are `apart` at their nearest places."""
    def nearest(pitch):
        # A point of the wire and a point of the next turn, `back` radians before the place straight above
        def square(back):
            return (2 * radius * sin(back / 2)) ** 2 + (pitch * (tau - back) / tau) ** 2
        a, b = 0.0, pi / 2
        for _ in range(100):
            one, two = a + (b - a) / 3, b - (b - a) / 3
            a, b = (one, b) if square(one) > square(two) else (a, two)
        return sqrt(square((a + b) / 2))
    low, high = apart, 2 * apart
    for _ in range(100):
        middle = (low + high) / 2
        low, high = (middle, high) if nearest(middle) < apart else (low, middle)
    return high


class Spring:
    """The middle of the wire of a case: `at(t)` gives height and climb per radian at the angle t of the coil."""

    def __init__(self, p):
        self.p, self.radius, self.wire = p, p.diameter / 2, p.wire
        if p.kind == 'tension':
            self.whole = p.turns * tau
            self.low = self.high = close_pitch(self.radius, p.wire + p.gap) / tau
            self.dead, self.first, self.climb = 0.0, 0.0, self.low * self.whole
            self.breaks = [0.0, self.whole]
            return
        dead = p.dead if p.end == 'closed' else 0.0
        low = close_pitch(self.radius, p.wire + p.gap) if dead else 0.0
        passage = PASSAGE if dead else 0.0

        def pitch(climb):
            return (climb - low * (2 * dead + passage)) / (p.active - passage)
        climb = p.length
        if not p.ground:
            # The wire ends in a disc that leans with the climb
            for _ in range(50):
                steep = low if dead else pitch(climb)
                climb = p.length - p.wire * cos(atan(steep / (tau * self.radius)))
        self.dead, self.low, self.high = dead * tau, low / tau, pitch(climb) / tau
        self.whole, self.climb = (p.active + 2 * dead) * tau, climb
        self.first = 0.0 if p.ground else (p.length - climb) / 2
        d, q = self.dead, PASSAGE * tau
        self.breaks = [0.0, d, d + q, self.whole - d - q, self.whole - d, self.whole] if dead else [0.0, self.whole]

    def rising(self, t):
        """Up to the middle of the spring."""
        if not self.dead:
            return self.high * t, self.high
        passage = PASSAGE * tau
        u = (t - self.dead) / passage
        if u <= 0:
            share, area = 0.0, 0.0
        elif u < 1:
            share, area = u ** 3 * (u * (6 * u - 15) + 10), u ** 4 * (u * (u - 3) + 2.5)
        else:
            share, area = 1.0, u - 0.5
        return self.low * t + (self.high - self.low) * area * passage, self.low + (self.high - self.low) * share

    def __call__(self, t):
        if self.dead and t > self.whole / 2:
            rest, speed = self.rising(self.whole - t)
            height = self.climb - rest
        else:
            height, speed = self.rising(t)
        return self.radius, self.first + height, 0.0, speed

    def plane(self, t):
        return sweeps.place(self, 'wire', t)


# The way as pieces: ('curve', from, to), ('arc', centre, axis, start, angle), ('line', start, along)

def spin(v, axis, angle):
    return v * cos(angle) + np.cross(axis, v) * sin(angle) + axis * np.dot(axis, v) * (1 - cos(angle))


def along(piece, s, spring=None):
    """A place on a piece; s is the angle of the coil or of the arc, and the share of a line."""
    if piece[0] == 'curve':
        return spring.plane(s)[0]
    if piece[0] == 'arc':
        _, centre, axis, start, _angle = piece
        return centre + spin(start - centre, axis, s)
    return piece[1] + piece[2] * s


def span(piece):
    if piece[0] == 'curve':
        return piece[1], piece[2]
    return 0.0, piece[4] if piece[0] == 'arc' else 1.0


def hook(spring, origin, ahead, up, words):
    """The pieces of a hook that leaves the coil at `origin` in the direction `ahead`; `up` is away from the coil."""
    kind = words[0]
    if kind == 'none':
        return []
    if kind == 'leg':
        return [('line', origin, ahead * words[1])]
    side = np.cross(ahead, up)
    side = side / np.linalg.norm(side)
    inwards = np.cross(side, ahead)
    if kind == 'side':
        return [('arc', origin + inwards * spring.radius, side, origin, radians(words[1]))]
    bend, rise, angle = words[1], words[2], radians(words[3])
    steep = asin(float(np.dot(ahead, up)))
    pieces = [('arc', origin + inwards * bend, side, origin, pi / 2 - steep)]
    start = along(pieces[0], pieces[0][4])
    if rise > 0:
        pieces.append(('line', start, up * rise))
        start = start + up * rise
    centre = Z * float(np.dot(start, Z))
    turns = np.cross(up, centre - start)
    pieces.append(('arc', centre, turns / np.linalg.norm(turns), start, angle))
    return pieces


def ends(p, spring):
    """The pieces of the lower and of the upper hook, both told from the coil outwards."""
    if p.kind != 'tension':
        return [], []
    found = []
    for t, sense, words in ((0.0, -1.0, p.low_hook), (spring.whole, 1.0, p.high_hook)):
        origin, x, y = spring.plane(t)
        ahead = np.cross(x, y) * sense              # x cross y runs along the wire, or against it
        out, height, grows, climbs = spring(t)
        tangent = np.array([-sin(t), cos(t), 0.0]) * out + Z * climbs
        tangent = tangent / np.linalg.norm(tangent) * sense
        if np.dot(ahead, tangent) < 0:
            ahead = -ahead
        found.append(hook(spring, origin, ahead, Z * sense, words))
    return found


def pieces_of(p):
    spring = Spring(p)
    low, high = ends(p, spring)
    coil = [('curve', a, b) for a, b in zip(spring.breaks, spring.breaks[1:])]
    return spring, low, coil, high


# OpenCascade

def edge_of(spring, piece):
    if piece[0] == 'curve':
        return sweeps.curve_edge(lambda t: spring.plane(t)[0], *piece[1:])
    if piece[0] == 'arc':
        _, centre, axis, start, angle = piece
        frame = gp_Ax2(sweeps.point(centre), gp_Dir(*map(float, axis)), gp_Dir(*map(float, start - centre)))
        return BRepBuilderAPI_MakeEdge(gp_Circ(frame, float(np.linalg.norm(start - centre))), 0.0,
                                       float(angle)).Edge()
    return BRepBuilderAPI_MakeEdge(sweeps.point(piece[1]), sweeps.point(piece[1] + piece[2])).Edge()


def turned_over(piece):
    """The same piece walked the other way."""
    if piece[0] == 'curve':
        return piece
    if piece[0] == 'line':
        return 'line', piece[1] + piece[2], -piece[2]
    _, centre, axis, start, angle = piece
    return 'arc', centre, -axis, along(piece, angle), angle


def tangent_at(spring, piece, s):
    a, b = span(piece)
    h = 1e-6 * max(1.0, b - a)
    d = along(piece, s + h, spring) - along(piece, s - h, spring)
    return d / np.linalg.norm(d)


def swept(spring, pieces):
    """The tube around a chain of pieces, walked from its start."""
    first = pieces[0]
    s = span(first)[0]
    centre, way = along(first, s, spring), tangent_at(spring, first, s)
    x = np.cross(way, Z if abs(way[2]) < 0.9 else np.array([1.0, 0.0, 0.0]))
    x = x / np.linalg.norm(x)
    wire = sweeps.profile(('circle', 0.0, spring.wire / 2), centre, x, np.cross(way, x))
    # The pieces of the coil are one edge, so that they make one face
    joined = []
    for q in pieces:
        if q[0] == 'curve' and joined and joined[-1][0] == 'curve':
            joined[-1] = (*joined[-1], q[2])
        else:
            joined.append(q)
    pieces = joined
    return sweeps.pipe(sweeps.wire_of([edge_of(spring, q) for q in pieces]), wire, 'frenet')


def parts(spring, piece):
    """A piece in parts of half a turn and less, for the search for places where the wire meets itself."""
    a, b = span(piece)
    if piece[0] == 'line':
        return [piece]
    n = max(1, ceil((b - a) / pi - 1e-9))
    cuts = [a + (b - a) * k / n for k in range(n + 1)]
    if piece[0] == 'curve':
        return [('curve', u, v) for u, v in zip(cuts, cuts[1:])]
    _, centre, axis, start, _angle = piece
    return [('arc', centre, axis, along(piece, u), v - u) for u, v in zip(cuts, cuts[1:])]


def meets_itself(spring, chain):
    """Whether two parts that are not neighbours share material."""
    found = [q for piece in chain for q in parts(spring, piece)]
    solids = [swept(spring, [q]) for q in found]
    for i in range(len(solids)):
        for j in range(i + 2, len(solids)):
            apart = occt.distance(solids[i], solids[j])
            if apart < 1e-9 and sweeps.volume_of(occt.common(solids[i], solids[j])) > 1e-6:
                return True
    return False


def occt_spring(p):
    if p.kind == 'tension' and p.turns <= 0:
        raise occt.Refused('a coil without a turn has no way to go')
    spring, low, coil, high = pieces_of(p)
    chain = [turned_over(q) for q in reversed(low)] + coil + high
    if p.refused and meets_itself(spring, chain):
        raise occt.Refused('the wire meets itself')
    shape = swept(spring, chain)
    if p.kind == 'compression' and p.ground:
        out = spring.radius + p.wire
        shape = occt.common(shape, occt.cylinder(out, p.length))
    if p.left:
        shape = occt.mirrored(shape, (0, 1, 0))
    return shape


# OpenSCAD

SCAD = sweeps.SWEEP + '''
r = diameter / 2;
// The nearest distance of two neighbouring turns, and the pitch that makes it `far`
function square(p, back) = pow(2 * r * sin(back / 2), 2) + pow(p * (360 - back) / 360, 2);
function lowest(p, a, b, k) = k == 0 ? sqrt(square(p, (a + b) / 2))
    : let (one = a + (b - a) / 3, two = b - (b - a) / 3)
      square(p, one) > square(p, two) ? lowest(p, one, b, k - 1) : lowest(p, a, two, k - 1);
function closing(far, low, high, k) = k == 0 ? high : let (mid = (low + high) / 2)
    lowest(mid, 0, 90, 90) < far ? closing(far, mid, high, k - 1) : closing(far, low, mid, k - 1);

tensioned = kind == "tension";
closed = !tensioned && end == "closed";
spread = closed ? dead : 0;
low = tensioned || closed ? closing(wire + gap, wire + gap, 2 * (wire + gap), 60) : 0;
passage = closed ? 0.25 : 0;
function pitched(c) = (c - low * (2 * spread + passage)) / (active - passage);
function lean(c, k) = k == 0 ? c : lean(length - wire * cos(atan((closed ? low : pitched(c)) / (2 * PI * r))), k - 1);
climb = tensioned ? low * turns : ground ? length : lean(length, 40);
high = tensioned ? low / (2 * PI) : pitched(climb) / (2 * PI);
bottom = low / (2 * PI);
whole = 2 * PI * (tensioned ? turns : active + 2 * spread);
first = tensioned || ground ? 0 : (length - climb) / 2;
q = 0.25 * 2 * PI;
// Height and climb per radian after the angle a (radians), up to the middle
function rising(a) = !closed ? [high * a, high] : let (u = (a - spread * 2 * PI) / q,
      share = u <= 0 ? 0 : u < 1 ? u * u * u * (u * (6 * u - 15) + 10) : 1,
      sum = u <= 0 ? 0 : u < 1 ? u * u * u * u * (u * (u - 3) + 2.5) : u - 0.5)
    [bottom * a + (high - bottom) * sum * q, bottom + (high - bottom) * share];
function lifted(a) = closed && a > whole / 2 ? [climb - rising(whole - a)[0], rising(whole - a)[1]] : rising(a);
function frame_at(t) = let (h = lifted(t * PI / 180)) plane(t, r, first + h[0], 0, h[1], true);
circle2 = [for (i = [0 : $fn - 1]) [wire / 2 * cos(360 * i / $fn), wire / 2 * sin(360 * i / $fn)]];
coil_rings = [for (t = places(stops)) ring(frame_at(t), circle2)];

// Hooks: the rings of one end, carried on along arcs and lines
function spin(v, k, a) = v * cos(a) + cross(k, v) * sin(a) + k * (k * v) * (1 - cos(a));
function arc_rings(from, c, k, list) = [for (j = [1 : len(list) - 1])
    [for (p = from) c + spin(p - c, k, list[j])]];
function last(v) = v[len(v) - 1];
function hook_rings(t, sense, words, stops1, stops2) =
    let (kind_ = words[0], f = frame_at(t), origin = f[0], n_ = cross(f[1], f[2]), h = lifted(t * PI / 180)[1],
         way = unit([-sin(t), cos(t), 0] * r + [0, 0, h]) * sense, ahead = n_ * way > 0 ? n_ : -n_,
         up = [0, 0, sense], base = ring(f, circle2))
    kind_ == "none" ? []
    : kind_ == "leg" ? [[for (p = base) p + ahead * words[1]]]
    : let (side = unit(cross(ahead, up)), inwards = cross(side, ahead))
      kind_ == "side" ? arc_rings(base, origin + inwards * r, side, places(stops1))
    : let (bend = words[1], rise = words[2], angle = words[3], c1 = origin + inwards * bend,
           quarter = 90 - asin(ahead * up), one = arc_rings(base, c1, side, places(stops1)),
           mid_start = c1 + spin(origin - c1, side, quarter),
           two = rise > 0 ? [[for (p = last(one)) p + up * rise]] : [],
           start = mid_start + up * rise, c2 = [0, 0, start[2]], turns_ = unit(cross(up, c2 - start)),
           three = arc_rings(len(two) > 0 ? two[0] : last(one), c2, turns_, places(stops2)))
      concat(one, two, three);
below = tensioned ? hook_rings(0, -1, low_hook, stops_low1, stops_low2) : [];
above = tensioned ? hook_rings(whole * 180 / PI, 1, high_hook, stops_up1, stops_up2) : [];
rings = concat([for (i = [len(below) - 1 : -1 : 0]) if (i >= 0) below[i]], coil_rings, above);
module spring() {
    if (!tensioned && ground)
        intersection() {
            tube(rings, $fn, false);
            translate([-diameter - wire, -diameter - wire, 0])
                cube([2 * (diameter + wire), 2 * (diameter + wire), length]);
        }
    else
        tube(rings, $fn, false);
}
if (left == 1) mirror([0, 1, 0]) spring(); else spring();
'''


def stops_of(p):
    """Where OpenSCAD has to take rings so that the box is right with any number of facets; degrees."""
    spring, low, coil, high = pieces_of(p)
    r = p.wire / 2

    def rim(piece):
        def at(s):
            c = along(piece, s, spring)
            d = tangent_at(spring, piece, s)
            # The farthest points of the disc across the wire, along x, y and z and against them
            found = []
            for k in range(3):
                e = np.eye(3)[k]
                out = e - d * d[k]
                size = np.linalg.norm(out)
                out = out / size if size > 1e-9 else out
                found += [c + out * r, c - out * r]
            return np.array(found)
        return at

    def listed(start, end, inside):
        found = [start]
        for t in sorted(inside) + [end]:
            if t - found[-1] > 2e-3:
                found.append(t)
        found[-1] = end
        # A search finds these places, and its last digits are not the same on every computer
        return [round(float(t) * 180 / pi, 5) for t in found]
    inside = [t for c in coil for t in sweeps.extreme_places(rim(c), c[1], c[2], max(20, ceil((c[2] - c[1]) * 15)))]
    found = {'stops': listed(0.0, spring.whole, inside)}
    for name, chain in (('low', low), ('up', high)):
        arcs = [q for q in chain if q[0] == 'arc']
        for i in range(2):
            if i < len(arcs):
                angle = arcs[i][4]
                found['stops_%s%d' % (name, i + 1)] = listed(0.0, angle, sweeps.extreme_places(rim(arcs[i]), 0.0,
                                                                                                angle, 90))
            else:
                found['stops_%s%d' % (name, i + 1)] = [0.0, 15.0]
    return found


# Formulas

def length_of(spring, chain):
    x, w = np.polynomial.legendre.leggauss(8)
    total = 0.0
    for piece in chain:
        if piece[0] == 'line':
            total += np.linalg.norm(piece[2])
        elif piece[0] == 'arc':
            total += piece[4] * np.linalg.norm(piece[3] - piece[1])
        else:
            a, b = piece[1], piece[2]
            n = max(1, ceil((b - a) / tau * 8))
            for k in range(n):
                for xi, wi in zip(x, w):
                    t = a + (b - a) * (k + (xi + 1) / 2) / n
                    total += wi / 2 * (b - a) / n * hypot(spring.radius, spring(t)[3])
    return total


def formula(p):
    spring, low, coil, high = pieces_of(p)
    if p.kind == 'compression' and p.ground:
        out = spring.radius + p.wire / 2
        return {'bodies': 1, 'box': [-out, -out, 0, out, out, p.length]} if p.end == 'closed' else {'bodies': 1}
    length = length_of(spring, low + coil + high)
    disc = pi * (p.wire / 2) ** 2
    return {'bodies': 1, 'volume': disc * length, 'area': pi * p.wire * length + 2 * disc}


def case(name, why, kind, **given):
    p = dict(kind=kind, wire=1.0, diameter=10.0, left=0, refused=0, gap=0.05)
    if kind == 'compression':
        p.update(active=5.0, length=25.0, end='open', dead=1.0, ground=0)
    else:
        p.update(turns=8.0, low_hook=['none'], high_hook=['none'])
    fn = given.pop('fn', (24, 48, 96))
    p.update(given)
    if kind == 'tension':
        # The same hooks once more, as words and numbers apart, which is how our test reads them
        for end in ('low', 'high'):
            p[end + '_kind'], p[end + '_sizes'] = p[end + '_hook'][0], p[end + '_hook'][1:] or [0]
    refused = bool(p['refused'])
    if refused:
        return Case(name, why, p, occt=occt_spring, refused=True)
    p.update(stops_of(types.SimpleNamespace(**p)))
    more = {}
    if kind == 'compression' and p['ground'] and p['end'] == 'closed':
        # Judged by OpenSCAD and by the formula: the planes leave exactly 0 to the length
        more = {'wider': {'box': 0.51 if p['wire'] < 2 else 1.51},
                'wider_why': 'OpenCascade takes the box of a trimmed spline face from its parameter range: down to '
                'half a wire below the ground plane, where nothing is left. OpenSCAD and the formula give 0 to the '
                 'length'}
    return Case(name, why, p, occt=occt_spring, scad=SCAD, formula=formula, fn=fn, **more)


LOOP = ['centre', 1.5, 5.0, 290.0]

CASES = [
    case('open', 'A compression spring with open ends: the disc at each end leans, and the length counts from its '
         'lowest point.', 'compression'),
    case('open_ground', 'Open ends ground flat: the planes cut through the wire at a small angle.', 'compression',
         ground=1),
    case('closed', 'Closed ends: the pitch passes smoothly from the closed turn to the active ones.', 'compression',
         end='closed'),
    case('closed_ground', 'Closed and ground, the usual spring.', 'compression', end='closed', ground=1),
    case('open_left', 'A left compression spring.', 'compression', left=1, active=4.0, length=18.0),
    case('closed_ground_left', 'Closed, ground and left.', 'compression', end='closed', ground=1, left=1),
    case('two_closed_turns', 'Two closed turns at each end, ground.', 'compression', end='closed', dead=2.0,
         ground=1, active=4.0, length=22.0),
    case('long_open', 'Twelve turns.', 'compression', active=12.0, length=40.0, wire=0.8, diameter=8.0),
    case('thick_closed_ground', 'A thick wire on a small coil: close turns are far from a plain stack.', 'compression',
         wire=3.0, diameter=12.0, gap=0.1, active=4.0, length=28.0, end='closed', ground=1),
    case('fraction_closed', 'Three and a half active turns and three quarters of a closed one.', 'compression',
         end='closed', dead=0.75, active=3.5, length=16.0),
    case('length_too_short', 'The turns do not fit into the length.', 'compression', length=5.0, refused=1),
    case('no_hooks', 'A tension spring without ends: turns that lie on each other.', 'tension'),
    case('legs', 'Two straight legs, a torsion spring.', 'tension', low_hook=['leg', 10.0], high_hook=['leg', 10.0]),
    case('legs_long', 'Legs after five and a half turns: they point to different sides.', 'tension', turns=5.5,
         low_hook=['leg', 15.0], high_hook=['leg', 8.0]),
    case('side_loops', 'A loop beside the axis at each end.', 'tension',
         low_hook=['side', 270.0], high_hook=['side', 270.0]),
    case('side_loops_small', 'Side loops through half a turn.', 'tension',
         low_hook=['side', 180.0], high_hook=['side', 180.0],
         turns=6.25),
    case('centre_loops', 'Loops over the middle: an arc up, a straight piece and the loop.', 'tension', low_hook=LOOP,
         high_hook=LOOP),
    case('centre_no_rise', 'A loop over the middle that goes on from the arc without a straight piece.', 'tension',
         low_hook=['centre', 2.0, 0.0, 180.0], high_hook=['centre', 2.0, 0.0, 180.0]),
    case('leg_and_side', 'Different ends: a leg below, a side loop above.', 'tension', low_hook=['leg', 6.0],
         high_hook=['side', 200.0]),
    case('side_and_centre', 'A side loop below and a centre loop above.', 'tension',
         low_hook=['side', 270.0], high_hook=LOOP),
    case('left_centre_loops', 'Centre loops on a left spring.', 'tension', left=1,
         low_hook=LOOP, high_hook=LOOP, turns=6.0),
    case('loop_comes_back', 'A side loop through nearly a whole turn runs into the coil.', 'tension',
         high_hook=['side', 350.0], refused=1),
    case('no_turns', 'No turns.', 'tension', turns=0.0, refused=1),
]
