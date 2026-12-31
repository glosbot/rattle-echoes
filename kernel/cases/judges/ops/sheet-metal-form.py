# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Forms pressed into a sheet: louvres, beads, domes, bridges, dimples and collars, on a plate and on a bent leg.

Each is built from balls, cylinders, cones and boxes. A form has the far side of the sheet at w = 0, its own u along and v
to the left. A round one is `high` above the upper side and `half` wide on each side: its outer side is a circle whose
centre lies a = (half^2 - high^2) / (2 high) below the upper side, with the radius a + high; the inner side has the same
centre and is one thickness tighter. The outer body is added above the middle of the sheet, the inner one taken away
above its far side. By hand a round form grows the sheet by what the outer body has above the upper side less what the
inner one has above the far side.

A form is a row [kind, x, y, degrees, up, sizes...]: 0 louvre (length, width, height), 1 bead (length, width, height),
2 bridge (length, width, height), 3 dimple (radius, height, angle of the side, hole), 4 collar (radius, wall, height).
"""
import math

from judge import Case
from occt import box, common, cone, cut, cylinder, frame, join, moved, mirrored, polygon, revolve, turned

from OCP.BRepPrimAPI import BRepPrimAPI_MakeSphere

K = 0.44
FAR = 500.0


def arch(half, high, t):
    """The radius of the outer side, and the height of its axis above the far side of the sheet."""
    a = (half * half - high * high) / (2 * high)
    return a + high, t - a


def round_shape(row):
    kind, a, b, c = row[0], row[5], row[6], row[7]
    if kind == 0:       # length, width, height -> half width, straight length
        return b, a - 2 * b, c
    if kind == 1:
        return b / 2, a - b, c
    return a / 2, b, c


def cot(degrees):
    return 0.0 if degrees == 90 else 1 / math.tan(math.radians(degrees))


def radii(row, t):
    """Of a dimple: the radii of its outer side at w = t and at its end, of its inner side at w = 0 and at its end."""
    r, high, angle = row[5], row[6], row[7]
    inner = r - t * math.tan(math.radians(angle) / 2)
    return r, r - high * cot(angle), inner, inner - high * cot(angle)


# OpenCascade

def capsule(straight, radius, height):
    """A cylinder along u with two half balls, its axis at the height `height`."""
    # the poles on the line of the cylinder: else OpenCascade's mesh leaves a half ball without points
    pole = (1, 0, 0) if straight > 1e-9 else (0, 0, 1)
    ball = lambda u: BRepPrimAPI_MakeSphere(frame((u, 0, height), pole), radius).Shape()
    found = ball(-straight / 2)
    if straight > 1e-9:
        found = join(found, cylinder(radius, straight, (-straight / 2, 0, height), (1, 0, 0)),
                     ball(straight / 2))
    return found


def occt_tools(row, t):
    """What is added and what is taken away, in the frame of the form."""
    kind = row[0]
    above = lambda w: box((2 * FAR, 2 * FAR, FAR), (-FAR, -FAR, w))
    if kind in (0, 1, 2):
        half, straight, high = round_shape(row)
        radius, axis = arch(half, high, t)
        made = []
        for r, w in ((radius, t / 2), (radius - t, 0.0)):
            if kind == 2:
                body = cylinder(r, straight, (0, -straight / 2, axis), (0, 1, 0))
            else:
                body = capsule(straight, r, axis)
            body = common(body, above(w))
            if kind == 0:
                body = common(body, box((2 * FAR, FAR, 2 * FAR), (-FAR, 0, -FAR)))
            made.append(body)
        return made
    if kind == 3:
        high, hole = row[6], row[8]
        r, end, inner, inner_end = radii(row, t)
        slope = (r - end) / high
        added = cone(r + slope * t / 2, end, high + t / 2, (0, 0, t / 2)) if slope else cylinder(r, high + t / 2, (0, 0, t / 2))
        taken = cone(inner, inner_end, high) if slope else cylinder(inner, high)
        if hole > 0:
            taken = join(taken, cylinder(hole, 2 * t, (0, 0, high - t / 2)))
        return added, taken
    r, wall, high = row[5], row[6], row[7]
    return cylinder(r + wall, high + t / 2, (0, 0, t / 2)), cylinder(r, t + high)


def occt_placed(shape, row, t):
    _, x, y, degrees, up = row[:5]
    if not up:
        shape = moved(mirrored(shape, (0, 0, 1)), (0, 0, t))
    return moved(turned(shape, degrees), (x, y, 0))


def formed(plate, forms, t):
    tools = [[occt_placed(s, row, t) for s in occt_tools(row, t)] for row in forms]
    if not tools:
        return plate
    return cut(join(plate, *[a for a, _ in tools]), *[b for _, b in tools])


def leg_of(p):
    """Where the bend begins, how long the flat strip is, and how long the leg."""
    at, angle, r, length = p['bend']
    wide = math.radians(abs(angle)) * (r + K * p['t'])
    if p['how'] == 'fold':      # the middle of the strip at `at`; what lies beyond the strip is the leg
        return at - wide / 2, wide, p['size'][0] - at - wide / 2
    return p['size'][0] - r - p['t'], wide, length - r - p['t']       # a flange measured outside, within the plate


def occt_body(p):
    p = dict(vars(p))
    t, (long, deep) = p['t'], p['size']
    if p['how'] == 'flat':
        return formed(box((long, deep, t)), p['forms'], t)
    begin, wide, length = leg_of(p)
    _, angle, r, _ = p['bend']
    up = angle > 0
    height, axis = (t + r, (0, -1, 0)) if up else (-r, (0, 1, 0))
    standing = formed(box((begin, deep, t)), [f for f in p['forms'] if f[1] < begin], t)
    face = polygon([(begin, 0, 0), (begin, deep, 0), (begin, deep, t), (begin, 0, t)])
    bend = revolve(face, abs(angle), (begin, 0, height), axis)
    leg = formed(box((length, deep, t), (begin + wide, 0, 0)), [f for f in p['forms'] if f[1] >= begin], t)
    leg = turned(moved(leg, (-wide, 0, 0)), abs(angle), axis, (begin, 0, height))
    return join(standing, bend, leg)


# OpenSCAD. What is taken away goes a hair beyond the sides that it opens, and neighbouring parts reach into each other:
# where they only touched, a last digit that comes out differently would leave a skin.

HAIR = 1e-4
HELP = '''
module ball_(r) {
    n = ceil($fn / 2);
    rotate([0, 90, 0]) rotate_extrude()
        polygon(concat([[0, -r]], [for (i = [1 : n - 1]) [r * sin(180 * i / n), -r * cos(180 * i / n)]], [[0, r]]));
}
module capsule_(s, r, w) {
    hull() {
        translate([-s / 2, 0, w]) ball_(r);
        if (s > 0) translate([s / 2, 0, w]) ball_(r);
    }
}
module above_(w) { translate([-500, -500, w]) cube([1000, 1000, 500]); }
'''


def scad_tool(row, t, taken):
    kind = row[0]
    if kind in (0, 1, 2):
        half, straight, high = round_shape(row)
        radius, axis = arch(half, high, t)
        r, w = (radius - t, -HAIR) if taken else (radius, t / 2)
        beyond = HAIR if taken else 0.0
        if kind == 2:
            straight += 2 * beyond
            body = 'translate([0, %r, %r]) rotate([-90, 0, 0]) cylinder(r = %r, h = %r);' % (-straight / 2, axis, r, straight)
        else:
            body = 'capsule_(%r, %r, %r);' % (straight, r, axis)
        keep = 'above_(%r);' % w
        if kind == 0:
            keep = 'intersection() { above_(%r); translate([-500, %r, -500]) cube(1000); }' % (w, -beyond)
        return 'intersection() { %s %s }' % (body, keep)
    if kind == 3:
        high, hole = row[6], row[8]
        r, end, inner, inner_end = radii(row, t)
        slope = (r - end) / high
        if not taken:
            return 'translate([0, 0, %r]) cylinder(r1 = %r, r2 = %r, h = %r);' % (t / 2, r + slope * t / 2, end, high + t / 2)
        body = 'translate([0, 0, %r]) cylinder(r1 = %r, r2 = %r, h = %r);' % (-HAIR, inner + slope * HAIR, inner_end,
                                                                             high + HAIR)
        if hole > 0:
            body += ' translate([0, 0, %r]) cylinder(r = %r, h = %r);' % (high - t / 2, hole, 2 * t)
        return 'union() { %s }' % body
    r, wall, high = row[5], row[6], row[7]
    if not taken:
        return 'translate([0, 0, %r]) cylinder(r = %r, h = %r);' % (t / 2, r + wall, high + t / 2)
    return 'translate([0, 0, -1]) cylinder(r = %r, h = %r);' % (r, t + high + 2)


def scad_placed(row, t, taken):
    _, x, y, degrees, up = row[:5]
    flip = '' if up else 'translate([0, 0, %r]) mirror([0, 0, 1]) ' % t
    return 'translate([%r, %r, 0]) rotate([0, 0, %r]) %s%s' % (x, y, degrees, flip, scad_tool(row, t, taken))


def scad_formed(plate, forms, t):
    return 'difference() {\nunion() {\n%s\n%s\n}\n%s\n}' % (
        plate, '\n'.join(scad_placed(f, t, False) for f in forms),
        '\n'.join(scad_placed(f, t, True) for f in forms))


def scad_body(p):
    t, (long, deep) = p['t'], p['size']
    plate = lambda a, b: 'translate([%r, 0, 0]) cube([%r, %r, %r]);' % (a, b, deep, t)
    if p['how'] == 'flat':
        return HELP + scad_formed(plate(0, long), p['forms'], t)
    begin, wide, length = leg_of(p)
    _, angle, r, _ = p['bend']
    assert abs(angle) == 90
    up = angle > 0
    standing = scad_formed(plate(0, begin + HAIR), [f for f in p['forms'] if f[1] < begin], t)
    ring = 'rotate_extrude(angle = 90) translate([%r, 0]) square([%r, %r]);' % (r, t, deep)
    if up:
        bend = 'multmatrix([[1, 0, 0, %r], [0, 0, 1, 0], [0, 1, 0, %r]]) rotate([0, 0, -90]) %s' % (begin, t + r, ring)
    else:
        bend = 'multmatrix([[1, 0, 0, %r], [0, 0, 1, 0], [0, 1, 0, %r]]) %s' % (begin, -r, ring)
    leg = scad_formed(plate(begin + wide - HAIR, length + HAIR), [f for f in p['forms'] if f[1] >= begin], t)
    height = t + r if up else -r
    leg = 'translate([%r, 0, %r]) rotate(a = 90, v = [0, %d, 0]) translate([%r, 0, %r]) {\n%s\n}' % (
        begin, height, -1 if up else 1, -begin - wide, -height, leg)
    return HELP + 'union() {\n%s\n%s\n%s\n}' % (standing, bend, leg)


# By hand

def segment(r, a):
    return r * r * math.acos(a / r) - a * math.sqrt(r * r - a * a)


def cap(r, a):
    return math.pi * (r - a) ** 2 * (2 * r + a) / 3


def growth(row, t):
    kind = row[0]
    if kind in (0, 1, 2):
        half, straight, high = round_shape(row)
        radius, axis = arch(half, high, t)
        a = t - axis
        more = lambda of: of(radius, a) - of(radius - t, a - t)
        if kind == 2:
            return more(segment) * straight
        return (more(segment) * straight + more(cap)) / (2 if kind == 0 else 1)
    if kind == 3:
        high, hole = row[6], row[8]
        r, end, inner, inner_end = radii(row, t)
        frustum = lambda a, b: math.pi * high * (a * a + a * b + b * b) / 3
        return frustum(r, end) - frustum(inner, inner_end) - math.pi * hole ** 2 * t
    r, wall, high = row[5], row[6], row[7]
    return math.pi * ((r + wall) ** 2 - r * r) * high - math.pi * r * r * t


def by_hand(p):
    p = dict(vars(p))
    t, (long, deep) = p['t'], p['size']
    volume = long * deep * t
    if p['how'] != 'flat':
        begin, wide, length = leg_of(p)
        _, angle, r, _ = p['bend']
        volume = (begin + length) * deep * t + math.radians(abs(angle)) * (r + t / 2) * t * deep
    return {'volume': volume + sum(growth(f, t) for f in p['forms']), 'bodies': 1}


def louvre(x, y, length, width, height, degrees=0.0, up=1):
    return [0, x, y, degrees, up, length, width, height, 0]


def bead(x, y, length, width, height, degrees=0.0, up=1):
    return [1, x, y, degrees, up, length, width, height, 0]


def bridge(x, y, length, width, height, degrees=0.0, up=1):
    return [2, x, y, degrees, up, length, width, height, 0]


def dimple(x, y, radius, height, angle, hole=0.0, up=1):
    return [3, x, y, 0.0, up, radius, height, angle, hole]


def collar(x, y, radius, wall, height, up=1):
    return [4, x, y, 0.0, up, radius, wall, height, 0]


def form(name, why, forms, t=1.0, size=(100, 60), how='flat', bend=(0, 0, 0, 0), fn=(24, 48, 96)):
    p = dict(t=t, size=list(size), how=how, bend=list(bend), forms=forms)
    return Case(name, why, p, occt=occt_body, scad=scad_body(p), formula=by_hand, fn=fn)


CASES = [
    form('louvre_up', 'A louvre: the slit lies on its line, the hood to the left, the sheet under it is open.',
         [louvre(50, 25, 40, 12, 5)]),
    form('louvre_down_turned', 'Down and turned by 37 degrees: the hood stays to the left as seen from above.',
         [louvre(50, 30, 36, 8, 4, 37.0, 0)]),
    form('louvre_short', 'Twice as long as wide: nothing straight is left between the two half balls.',
         [louvre(50, 30, 16, 8, 4)]),
    form('louvre_row', 'Three louvres side by side in a thick sheet, one of them turned round.',
         [louvre(25, 15, 36, 10, 6, 0.0), louvre(25, 40, 36, 10, 6, 0.0), louvre(75, 35, 36, 10, 6, 180.0)], t=2.0,
         fn=(48, 96, 192)),
    form('bead_up', 'A long bead: a round ridge closed by two caps.', [bead(50, 30, 60, 14, 3.5)]),
    form('bead_down_turned', 'A bead pressed downwards, aslant on the plate.', [bead(50, 30, 50, 12, 3, 30.0, 0)], t=1.5),
    form('dome', 'As long as wide: a round dome, a cap of a ball.', [bead(50, 30, 24, 24, 5)]),
    form('dome_half_ball', 'The centre in the far side of the sheet: the dome begins square to it.',
         [bead(50, 30, 2 * math.sqrt(35), 2 * math.sqrt(35), 5)]),
    form('bridge_up', 'A strip cut free on both sides and raised: two slits and two openings.',
         [bridge(50, 30, 24, 6, 5)]),
    form('bridge_down_turned', 'A bridge downwards, turned by 120 degrees.', [bridge(50, 30, 30, 8, 4, 120.0, 0)], t=1.5),
    form('dimple_45', 'A cup with sides at 45 degrees, its wall as thick as the sheet.', [dimple(50, 30, 12, 4, 45)]),
    form('dimple_60_down_hole', 'Downwards at 60 degrees with a hole in the bottom.',
         [dimple(50, 30, 14, 5, 60, 4.0, 0)], t=1.5),
    form('dimple_straight_hole', 'A straight wall, a quarter turn, with a hole.', [dimple(50, 30, 10, 4, 90, 3.0)]),
    form('collar_up', 'A hole with a collar thinner than the sheet.', [collar(50, 30, 6, 1.2, 4)], t=1.5),
    form('collar_down_full', 'A collar as thick as the sheet, downwards.', [collar(50, 30, 8, 1.0, 3, 0)]),
    form('several', 'Forms of all kinds on one plate, some up and some down.',
         [louvre(22, 8, 30, 8, 3.5), bead(60, 48, 50, 8, 2.5, 0.0, 0), dimple(65, 20, 9, 3, 45, 2.5),
          collar(88, 20, 4, 0.8, 3, 0), bridge(20, 42, 20, 6, 3.5, 90.0)]),
    form('leg_folded', 'A louvre, a bead and a dimple on the leg of a fold: they move with their panel.',
         [louvre(80, 32, 30, 8, 4, 90.0), bead(62, 30, 40, 8, 2, 90.0, 0), dimple(25, 30, 10, 3, 60, 3.0)],
         how='fold', bend=(45, 90, 3, 0)),
    form('leg_folded_down', 'The same folded the other way.',
         [louvre(78, 30, 30, 8, 4, 90.0), collar(30, 30, 5, 1.0, 3)], how='fold', bend=(50, -90, 2, 0)),
    form('leg_of_flange', 'A dome and a bridge on the leg of a flange.',
         [bead(110, 30, 14, 14, 3), bridge(116, 14, 16, 6, 3, 90.0, 0)],
         how='flange', bend=(0, 90, 2, 40)),
]
