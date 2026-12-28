# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Cut: a thread cut into a pin or into a hole."""
# The rods are those of `threads_rod.py`. A pin gets its thread by replacing the part between the ends of the thread by
# a rod, a hole by taking away the rod that the thread leaves free. Where the wall of the pin or the hole is the crest,
# the rod is made with ridges that go on beyond it, and the wall cuts them: so the crest is the wall itself.
# A run-out is a cone: from the ground of the thread, `runout` before its end, to the wall at its end.
import types
from math import pi, tau, radians, sin, cos

import numpy as np

import occt
from judge import Case
from ops import threads_rod as rods
from ops.threads_rod import INCH

ROUND = 40          # how far the turned tools reach from the axis


def level(z, r, g):
    return r + g * z


def lead_of(p, end):
    """The cone of a run-out as [height, radius, height, radius], a little longer at both
    ends, and the same up to the end of the thread."""
    last, length = p.ends[end], p.runout[end] * (1 if end == 0 else -1)
    inner = last + length
    deep, flush = p.deep + p.grows * inner, p.wall + p.grows * last if not p.inside or p.wall >= p.tip else 0
    if p.inside:
        flush = p.tip + p.grows * last
    slope = (flush - deep) / (last - inner)
    one, two = inner - 0.03 * (last - inner), last + 0.03 * (last - inner)
    return [one, deep + slope * (one - inner), two, deep + slope * (two - inner)], [
        one, deep + slope * (one - inner), last, flush]


def turned_piece(z0, r0, z1, r1):
    if z0 > z1:
        z0, r0, z1, r1 = z1, r1, z0, r0
    if abs(r0 - r1) < 1e-12:
        return occt.cylinder(r0, z1 - z0, (0, 0, z0))
    return occt.cone(r0, r1, z1 - z0, (0, 0, z0))


def pin(p, z0, z1):
    return turned_piece(z0, p.wall + p.grows * z0, z1, p.wall + p.grows * z1)


def occt_cut(p):
    over = (p.wall - p.tip) * (-1 if p.inside else 1)
    if over < -1e-9 and p.wall > 0:
        raise occt.Refused('the pin is thinner than the crest, or the hole wider')
    low, high = p.ends
    screw = rods.rod(p.chain, p.grows, p.lead, low, high)
    b0, b1 = p.heights
    if not p.inside:
        for lead in p.leads:
            screw = occt.join(screw, turned_piece(*lead))
        if p.leads:
            screw = occt.common(screw, turned_piece(low, ROUND, high, ROUND))
        if p.raised or p.leads:
            screw = occt.common(screw, pin(p, low, high))
        rest = ([pin(p, b0, low)] if low > b0 else []) + ([pin(p, high, b1)] if b1 > high else [])
        shape = occt.join(screw, *rest) if rest else screw
    else:
        for lead in p.leads:
            z0, r0, z1, r1 = lead
            far = z1 + (z1 - z0) * 0.1
            blank = turned_piece(z0, ROUND, far, ROUND)
            screw = occt.cut(screw, occt.cut(blank, turned_piece(*lead)))
        block = occt.box((p.block, p.block, b1 - b0), (-p.block / 2, -p.block / 2, b0))
        tools = [screw]
        if p.wall > 0 and p.raised:
            tools.append(occt.cylinder(p.wall, b1 - b0 + 2, (0, 0, b0 - 1)))
        elif p.wall > 0:
            tools += [occt.cylinder(p.wall, z1 - z0, (0, 0, z0)) for z0, z1 in ((b0, low), (high, b1)) if z1 > z0]
        shape = occt.cut(block, *tools)
    return rods.placed(shape, p)


PIECES = ('OpenCascade cuts a cylinder at its seam once for every turn and cannot join the pieces of the crest again, '
          'because no face there reaches around it more than once')


def faces(p):
    """By hand, for a crest on the wall: two ends, four sides of a block, a ground and two flanks for each start, and
    where the grooves end in the body a wall or a cone for each start. The crests are one face with the plain wall beside
    the thread; without such a wall every start has a crest of its own."""
    starts = round(p.lead / rods.THREADS[p.name.replace('_', ' ')]['pitch'])
    inner = (p.ends[0] > p.heights[0]) + (p.ends[1] < p.heights[1])
    return (6 if p.inside else 2) + (1 if inner else starts) + starts * (3 + inner)


SCAD = rods.SCAD + '''
$fa = 1;
module piece(q) let (a = q[0] < q[2])
    translate([0, 0, min(q[0], q[2])]) cylinder(r1 = a ? q[1] : q[3], r2 = a ? q[3] : q[1], h = abs(q[2] - q[0]));
module pin(a, b) piece([a, wall + grows * a, b, wall + grows * b]);
// Here the crest is a part of the twisted outline: a cylinder with other facets would cut it to shreds
module outside() {
    rod(plain, ends[0], ends[1]);
    for (q = cones) piece(q);
    if (ends[0] > heights[0]) pin(heights[0], ends[0]);
    if (ends[1] < heights[1]) pin(ends[1], heights[1]);
}
module hole() difference() {
    translate([-block / 2, -block / 2, heights[0]]) cube([block, block, heights[1] - heights[0]]);
    difference() {
        rod(plain, ends[0], ends[1]);
        // Beside the cone, up to the end of the thread. There it is as wide as the crest: a cone that went on would cut
        // the crest to shreds
        for (q = cones) difference() {
            translate([0, 0, min(q[0], q[2])]) cylinder(r = 40, h = abs(q[2] - q[0]));
            piece(q);
        }
    }
    if (wall > 0 && ends[0] > heights[0]) translate([0, 0, heights[0]]) cylinder(r = wall, h = ends[0] - heights[0]);
    if (wall > 0 && ends[1] < heights[1]) translate([0, 0, ends[1]]) cylinder(r = wall, h = heights[1] - ends[1]);
}
place() if (inside == 1) hole(); else outside();
'''


def formula(p):
    """The volume from the area of the cuts across the axis, pi / lead times the integral of r^2 over one lead."""
    x, w = np.polynomial.legendre.leggauss(8)
    r, z, dz = [], [], []
    for q in p.chain:
        for k in range(200):
            for a, b in zip(x, w):
                u = (k + (a + 1) / 2) / 200
                one, two = rods.at(q, u)
                turn = radians(q[4] - q[3]) if len(q) == 5 else 0
                slope = q[3] - q[1] if len(q) == 4 else q[2] * cos(radians(q[3] + (q[4] - q[3]) * u)) * turn
                r.append(one), z.append(two), dz.append(slope * b / 400)
    r, z, dz = np.array(r), np.array(z), np.array(dz)
    low, high = p.ends
    stops = sorted({low, high, *[h for h in [low + p.runout[0], high - p.runout[1]] if low < h < high]})
    total = 0.0
    for a, b in zip(stops, stops[1:]):
        for k in range(40):
            for xi, wi in zip(x, w):
                h = a + (b - a) * (k + (xi + 1) / 2) / 40
                far = r + p.grows * (h - z)
                wall = p.wall + p.grows * h
                for end, (z0, r0, z1, r1) in zip([e for e in (0, 1) if p.runout[e]], p.leads):
                    if abs(h - p.ends[end]) <= p.runout[end]:
                        cone = r0 + (r1 - r0) * (h - z0) / (z1 - z0)
                        far = np.minimum(far, cone) if p.inside else np.maximum(far, cone)
                if p.inside:
                    far = np.maximum(far, wall if p.wall else 0)
                else:
                    far = np.minimum(far, wall)
                total += wi / 2 * (b - a) / 40 * pi / p.lead * (far ** 2 @ dz)
    b0, b1 = p.heights
    ring = lambda a, b: pi * (b - a) / 3 * sum(s * t for s, t in (
        (p.wall + p.grows * a, p.wall + p.grows * a), (p.wall + p.grows * a, p.wall + p.grows * b),
        (p.wall + p.grows * b, p.wall + p.grows * b))) if b > a and p.wall else 0
    total += ring(b0, low) + ring(high, b1)
    found = {'volume': p.block ** 2 * (b1 - b0) - total if p.inside else total, 'bodies': 1}
    if p.raised:
        found['faces'] = faces(p)
    if p.leads or p.grows:
        return found
    # Without cones every cut is the same: the skin of the thread, the pin or hole beside it, the ends and the walls
    clipped = clip(p.chain, p.wall, p.inside)
    thread, wall = rods.across(clipped, 0, p.lead, 0, 1), pi * p.wall ** 2
    found['area'] = rods.skin(clipped, p.lead, low, high) + tau * p.wall * (low - b0 + b1 - high)
    past = [low > b0, b1 > high]
    if p.inside:
        found['area'] += 4 * p.block * (b1 - b0) + sum(
            p.block ** 2 - wall + thread - wall if beyond else p.block ** 2 - thread for beyond in past)
    else:
        found['area'] += sum(wall + abs(wall - thread) if beyond else thread for beyond in past)
    return found


def clip(chain, wall, inside):
    """The chain with everything on the far side of a wall laid onto the wall."""
    found = []
    for q in chain:
        if len(q) == 5 or not wall:
            found.append(q)
            continue
        (r0, z0), (r1, z1) = q[:2], q[2:]
        out = lambda r: r < wall - 1e-12 if inside else r > wall + 1e-12
        if out(r0) and out(r1):
            found.append([wall, z0, wall, z1])
        elif out(r0) or out(r1):
            z = z0 + (z1 - z0) * (wall - r0) / (r1 - r0)
            found += [[wall, z0, wall, z], [wall, z, r1, z1]] if out(r0) else [[r0, z0, wall, z], [wall, z, wall, z1]]
        else:
            found.append(q)
    return found


def case(name, why, thread, wall=None, heights=(0, 10), block=0, runout=(0, 0), through=(1, 0), refused=False,
         fn=(24, 48, 96), touches=False, **given):
    more = {k: given.pop(k) for k in ('wider', 'wider_why', 'exact') if k in given}
    p = rods.parameters(thread, **given)
    t = rods.THREADS[thread]
    chain, g = rods.chain_of(t, p['inside'], p['sizes'], p['air'])
    levels = [r - g * z for q in chain for r, z in (rods.at(q, u) for u in (0, 0.5, 1))]
    tip, deep = (min(levels), max(levels)) if p['inside'] else (max(levels), min(levels))
    if wall is None:
        wall = tip
    raised, plain = 0.0, chain
    if abs(wall - tip) < 1e-9 and not p['sizes'][4 if p['inside'] else 3]:
        raised = 0.05 * t['pitch']
        chain, g = rods.chain_of(t, p['inside'], p['sizes'], p['air'], raised)
    p.update(chain=chain, plain=plain, grows=g, tip=tip, deep=deep, wall=wall, heights=list(heights), block=block,
             raised=raised, runout=list(runout), through=list(through))
    both = [lead_of(types.SimpleNamespace(**p), end) for end in (0, 1) if runout[end]]
    p['leads'], p['cones'] = [one for one, _ in both], [one for _, one in both]
    if raised:
        more['pieces'] = PIECES
    if refused:
        return Case(name, why, p, occt=occt_cut, refused=True)
    if not p['leads']:
        p['leads'] = p['cones'] = [0]
        plain_scad = SCAD.replace('leads', 'none').replace('cones', 'none').replace('$fa = 1;', 'none = [];')
        if touches:
            return Case(name, why, p, scad=plain_scad, formula=lambda q: formula(bare(q)), fn=fn, no_occt='the face '
                        'beside the thread is pinched to nothing where the round crest touches the wall, and '
                        'OpenCascade makes no triangles for it')
        if max(abs(x) for x in p['at']) > 100:
            return Case(name, why, p, occt=without_leads, formula=lambda q: formula(bare(q)), no_scad=rods.FAR, **more)
        return Case(name, why, p, occt=without_leads, scad=plain_scad, formula=lambda q: formula(bare(q)), fn=fn,
                    **more)
    return Case(name, why, p, occt=occt_cut, scad=SCAD, formula=formula, fn=fn, **more)


def bare(p):
    p.leads = []
    return p


def without_leads(p):
    return occt_cut(bare(p))


CASES = [
    case('bolt', 'The wall of the pin is the crest: one face for both.', 'M10', ends=[0, 6]),
    case('bolt_with_run_out', 'The groove ends on a cone.', 'M10', ends=[0, 7], runout=(0, 3)),
    case('stud_with_two_run_outs', 'A thread in the middle of a pin, shallower to both sides.', 'M10', ends=[2, 10],
         heights=(0, 12), runout=(2.5, 2.5), through=(0, 0)),
    case('between_two_walls', 'A thread in the middle of a pin that ends at walls.', 'M10', ends=[2, 7],
         through=(0, 0)),
    case('left_hand_bolt', 'Left, with a run-out.', 'M10', left=1, ends=[0, 6], runout=(0, 2)),
    case('thicker_pin', 'The pin is turned down to the crest.', 'M10', wall=5.6, ends=[0, 5]),
    case('trapezoid_two_starts', 'Two grooves in a pin.', 'Tr 20x8 P4', ends=[0, 14], heights=(0, 20)),
    case('square_with_run_out', 'Flanks straight across the axis, two starts, and a cone.', 'Sq 20x8 P4', ends=[0, 14],
         heights=(0, 18), runout=(0, 5), wider={'inertia': 0.02},
         wider_why='OpenCascade integrates the moments of flat screws wrongly, see `threads_rod.py`'),
    case('buttress', 'Two different flanks.', 'S 20x4', ends=[0, 9], heights=(0, 14)),
    case('round_crest', 'The round crest touches the wall of the pin only along a line.', 'G 1/8',
         ends=[0, 4.5 * INCH / 28], heights=(0, 6), touches=True),
    case('round_crest_below_the_wall', 'The pin is a little thicker than the round crest.', 'G 1/8', wall=4.95,
         ends=[0, 4.5 * INCH / 28], heights=(0, 6)),
    case('on_a_cone', 'A pin with the cone of the thread.', 'R 1/8',
         ends=[-2 * INCH / 28, 2.25 * INCH / 28], heights=(-2 * INCH / 28, 4), touches=True),
    case('nut', 'Through a block with the hole of the thread.', 'M10', inside=1, ends=[0, 8], heights=(0, 8), block=17,
         through=(1, 1)),
    case('left_hand_nut', 'The same, left.', 'M10', inside=1, left=1, ends=[0, 5], heights=(0, 5), block=17,
         through=(1, 1)),
    case('deep_hole', 'The thread ends at a wall in a hole that goes on.', 'M10', inside=1, ends=[0, 6], block=16),
    case('deep_hole_with_run_out', 'The thread runs out in a hole that goes on.', 'M10', inside=1, ends=[0, 7],
         block=16, runout=(0, 3), exact=True),
    case('without_a_hole', 'Nothing is there yet: the hole is made with the thread.', 'M10', inside=1, wall=0,
         ends=[0, 6], block=16),
    case('smaller_hole', 'The hole is bored to the crest.', 'M10', inside=1, wall=3.0, ends=[0, 6], block=16),
    case('round_crest_in_a_hole', 'The round crest touches the wall of the hole only along a line.', 'G 1/8',
         inside=1, ends=[0, 4.5 * INCH / 28], heights=(0, 6), block=14, touches=True),
    case('round_crest_in_a_smaller_hole', 'The hole is a little smaller than the round crest.', 'G 1/8', inside=1,
         wall=4.2, ends=[0, 4.5 * INCH / 28], heights=(0, 6), block=14),
    case('trapezoid_nut_with_air', 'Two starts, with a gap for printing.', 'Tr 20x8 P4', inside=1, air=0.15,
         ends=[0, 9], heights=(0, 9), block=30, through=(1, 1)),
    case('tiny', 'One millimetre across, with a run-out.', 'M1x0.25', ends=[0, 1.2], heights=(0, 2), runout=(0, 0.5)),
    case('large', 'Sixty four millimetres across.', 'M64x6', ends=[0, 9], heights=(0, 12),
         fn=(48, 96, 192)),
    case('far_and_leaning', 'Far away and at a slant.', 'M10', ends=[0, 5], heights=(0, 8), at=[900, -400, 300],
         lean=35),
    case('thin_pin', 'The pin is thinner than the crest: the thread would not be whole.', 'M10', wall=4.9, ends=[0, 5],
         refused=True),
    case('wide_hole', 'The hole is wider than the crest.', 'M10', inside=1, wall=4.3, ends=[0, 5], block=16,
         refused=True),
    case('one_starts_too_thin', 'A cylinder under a thread that needs a cone.', 'R 1/8', wall=4.6, ends=[-2, 2],
         heights=(-2, 4), refused=True),
]
