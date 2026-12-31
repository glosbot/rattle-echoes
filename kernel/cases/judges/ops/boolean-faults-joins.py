# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Join: claws on a ring, a ring with balls, rods and balls, and a pawn of cones and a ball with its mould."""
# The inputs of body/tests/faults (joins.rs, made.rs, mould.rs) as far as a judge can build them. A shaft is made of
# cones along x, each (x, radius) to (x, radius), and a ball; OpenSCAD gets the shaft as one turned outline.
import math

from judge import Case
from occt import box, common, compound, cone, cut, cylinder, join, sphere, torus

ROD = ('module rod(a, b, r, s) { d = b - a; l = norm(d); translate(a) rotate([0, acos(d[2]/l), atan2(d[1], d[0])])\n'
       '    cylinder(h = l, r1 = r, r2 = s); }\n')


def along(a, b, r, s):
    """A rod or cone from the point a to the point b with the radii r and s."""
    d = [y - x for x, y in zip(a, b)]
    long = math.hypot(*d)
    up = [x / long for x in d]
    return cylinder(r, long, a, up) if r == s else cone(r, s, long, a, up)


# A torus with cones that begin inside of its tube, with its radius

def claw_cones(p):
    cx = p.centre[0]
    out = []
    for i in range(p.count):
        a = math.radians(360 * i / p.count)

        def turned(q):
            x, y = q[0] - cx, q[1]
            return (cx + x * math.cos(a) - y * math.sin(a), x * math.sin(a) + y * math.cos(a), q[2])
        out.append(along(turned(p.start), turned(p.tip), p.begin, p.end))
    return out


def ring_of(p):
    return torus(p.major, p.minor, tuple(p.centre))


CLAW = ROD + ('module ring() translate(centre) rotate_extrude() translate([major, 0]) circle(minor);\n'
              'module claws() for (i = [0 : count - 1]) translate(centre) rotate([0, 0, 360 * i / count])\n'
              '    translate(-centre) rod(start, tip, begin, end);\n')


def claw_case(name, why, count, work, scad):
    given = dict(centre=[100, 0, 0], major=13.6, minor=3, start=[109.6, 9.6, 0], tip=[131, 31, 26], begin=3, end=2.6,
                 count=count)
    return Case(name, why, given, occt=work, scad=CLAW + scad)


CLAWS = [
    claw_case('claw_join', 'A cone that begins inside the tube of a ring with the radius of the tube; the join failed.',
              1, lambda p: join(ring_of(p), *claw_cones(p)), 'union() { ring(); claws(); }'),
    Case('claw_common', 'What the cone and the ring share: their walls graze each other where the cone begins.',
         dict(centre=[100, 0, 0], major=13.6, minor=3, start=[109.6, 9.6, 0], tip=[131, 31, 26], begin=3, end=2.6, count=1),
         occt=lambda p: common(ring_of(p), *claw_cones(p)),
         no_scad='where the walls graze, the facets cross at another place for each number of them: the volume moves by '
                 '0.001 between 48 and 192, more than the limit that the three values give'),
    claw_case('claw_cut', 'The ring with the cone cut out of it, so that the grazing walls are those of a hole.', 1,
              lambda p: cut(ring_of(p), *claw_cones(p)), 'difference() { ring(); claws(); }'),
    claw_case('claws_four', 'Four such cones around one ring.', 4, lambda p: join(ring_of(p), *claw_cones(p)),
              'union() { ring(); claws(); }'),
]


# A ring with two balls on its middle line

def ring_areas(major, minor, r, count=2000):
    """The areas above the equator of one ball and of one of the two ring pieces: a half each, less what lies inside of
    the other body, which is one integral."""
    def integral(to, value):
        step = to / count
        return sum(value((i + 0.5) * step) for i in range(count)) * step

    def turn(cos):
        return math.acos(max(-1.0, min(1.0, cos)))

    def on_ball(t):
        h, half = minor * math.sin(t), minor * math.cos(t)
        level = math.sqrt(r * r - h * h)
        cos = [(f * f - major * major - level * level) / (2 * major * level) for f in (major - half, major + half)]
        return 2 * (turn(cos[0]) - turn(cos[1])) * half

    def on_ring(v):
        out, up = major + minor * math.cos(v), minor * math.sin(v)
        return out * 2 * turn((out * out + major * major + up * up - r * r) / (2 * major * out))
    inside_tube = r * integral(math.pi / 2, on_ball)
    inside_ball = minor * integral(math.pi, on_ring)
    above = 2 * math.pi ** 2 * major * minor
    return 2 * math.pi * r * r - inside_tube, (above - 2 * inside_ball) / 2


def ring_balls(p):
    return join(torus(p.major, p.minor), *[sphere(p.ball, (s * p.major, 0, 0)) for s in (-1, 1)])


def ring_case(name, major, minor, ball):
    return Case(name, 'A ring with a ball on either side: the looks along its axis and aslant to it need the lines that '
                'the two make.', dict(major=major, minor=minor, ball=ball), occt=ring_balls,
                scad='union() { rotate_extrude() translate([major, 0]) circle(minor);\n'
                     '    for (x = [-major, major]) translate([x, 0, 0]) sphere(ball); }',
                formula=lambda p: {'area': 4 * sum(ring_areas(p.major, p.minor, p.ball)), 'bodies': 1})


RINGS = [ring_case('ring_balls', 18, 4, 7), ring_case('ring_balls_large', 28, 6, 11)]


# Rods with balls at both ends, apart from each other

def lamp_ends(p):
    out = []
    for i in range(p.count):
        a = math.radians(360 * i / p.count)
        b = a + math.radians(p.turn)
        out.append(((p.low * math.cos(a), p.low * math.sin(a), 0), (p.high * math.cos(b), p.high * math.sin(b), p.height)))
    return out


def ball_on_rod(big, r):
    """What a ball of radius `big` adds to a rod of radius r that ends in its middle."""
    deep = math.sqrt(big * big - r * r)
    shared = math.pi * r * r * deep + math.pi * (big - deep) ** 2 * (2 * big + deep) / 3
    return 4 / 3 * math.pi * big ** 3 - shared


def lamp_volume(p):
    long = math.dist(*lamp_ends(p)[0])
    return p.count * (math.pi * p.r ** 2 * long + 2 * ball_on_rod(p.ball, p.r))


def lamp(p):
    shapes = []
    for low, high in lamp_ends(p):
        shapes.append(join(along(low, high, p.r, p.r), sphere(p.ball, low), sphere(p.ball, high)))
    return compound(shapes)


LAMP = ROD + ('for (i = [0 : count - 1]) { a = 360 * i / count;\n'
              '    p = [low*cos(a), low*sin(a), 0]; q = [high*cos(a + turn), high*sin(a + turn), height];\n'
              '    rod(p, q, r, r); translate(p) sphere(ball); translate(q) sphere(ball); }')


def lamp_case(name, why, loose):
    return Case(name, why, dict(count=14, low=58, high=46, turn=90, height=125, r=1.4, ball=3, loose=loose),
                occt=lamp, scad=LAMP, formula=lambda p: {'volume': lamp_volume(p), 'bodies': p.count}, fn=(12, 24, 48))


LAMPS = [
    lamp_case('lamp_apart', 'Fourteen rods, each joined with its balls, lie apart; joining them again took minutes.', 0),
    lamp_case('lamp_loose', 'The same from forty-two single rods and balls in one call, which did not end in ten '
              'minutes.', 1),
]


# Rods of one radius from a point, and a ball in it

def star(p):
    shapes = [sphere(p.r)]
    for axis in range(3):
        for sign in (1, -1):
            up = [sign if i == axis else 0 for i in range(3)]
            shapes.append(cylinder(p.r, p.long, (0, 0, 0), up))
    return join(*shapes)


STAR = Case('star', 'Six rods of one radius from one point with a ball of the same radius there: the walls cross in '
            'ellipses that all pass through two points.', dict(r=2, long=12), occt=star,
            scad='union() { sphere(r); cylinder(r = r, h = 2 * long, center = true);\n'
                 '    rotate([0, 90, 0]) cylinder(r = r, h = 2 * long, center = true);\n'
                 '    rotate([90, 0, 0]) cylinder(r = r, h = 2 * long, center = true); }',
            formula=lambda p: {'volume': 6 * math.pi * p.r ** 2 * p.long - 16 * p.r ** 3 +
                               (16 - 8 * math.sqrt(2)) * p.r ** 3})


def lattice(p):
    shapes = [sphere(p.r)]
    for i in range(8):
        corner = [p.half if i & bit == 0 else -p.half for bit in (1, 2, 4)]
        shapes += [along((0, 0, 0), corner, p.r, p.r), sphere(p.r, corner)]
    return join(*shapes)


LATTICE = Case('lattice_cell', 'Eight aslant rods with balls of their radius at both ends, as the bars of a lattice.',
               dict(r=1.5, half=10), occt=lattice,
               scad=ROD + 'union() { sphere(r); for (x = [-half, half], y = [-half, half], z = [-half, half]) {\n'
                          '    rod([0, 0, 0], [x, y, z], r, r); translate([x, y, z]) sphere(r); } }', fn=(24, 48, 96))


# A ring with a hub and round spokes

def wheel(p):
    z = p.height
    shapes = [torus(p.major, p.minor, (0, 0, z)), cylinder(p.hub, 2 * p.half, (0, 0, z - p.half))]
    for i in range(3):
        a = math.radians(120 * i)
        way = (math.cos(a), math.sin(a))
        shapes.append(along((10 * way[0], 10 * way[1], z), (p.major * way[0], p.major * way[1], z), p.spoke, p.spoke))
    return join(*shapes)


def spoke_between(p, count=2000, around=400):
    """The volume of one spoke between the hub and the tube, integrated over its disc (midpoints in the angle, the
    squared radius taken evenly)."""
    total = 0.0
    for i in range(count):
        radius = p.spoke * math.sqrt((i + 0.5) / count)
        for j in range(around):
            angle = 2 * math.pi * (j + 0.5) / around
            y, z = radius * math.cos(angle), radius * math.sin(angle)
            end = math.sqrt((p.major - math.sqrt(p.minor ** 2 - z * z)) ** 2 - y * y)
            total += end - math.sqrt(p.hub ** 2 - y * y)
    return total * math.pi * p.spoke ** 2 / count / around


def wheel_volume(p):
    return 2 * math.pi ** 2 * p.major * p.minor ** 2 + math.pi * p.hub ** 2 * 2 * p.half + 3 * spoke_between(p)


WHEEL = Case('wheel', 'A ring with a hub and three round spokes that end inside the hub and the tube.',
             dict(height=330, major=110, minor=5, hub=16, half=4, spoke=3), occt=wheel,
             scad='union() { translate([0, 0, height]) rotate_extrude() translate([major, 0]) circle(minor);\n'
                  '    translate([0, 0, height - half]) cylinder(r = hub, h = 2 * half);\n'
                  '    for (a = [0, 120, 240]) translate([0, 0, height]) rotate([0, 0, a]) translate([10, 0, 0])\n'
                  '    rotate([0, 90, 0]) cylinder(r = spoke, h = major - 10); }',
             formula=lambda p: {'volume': wheel_volume(p)})


# A pawn: cones along x and a ball at the thin end

STEPS = [[-40, 18], [-35, 18], [-31, 14], [-27, 14], [-24, 12], [5, 5.5], [7, 10], [9, 10]]


def pawn_steps(p):
    return [tuple(s) for s in p.steps]


def pawn(p):
    steps = pawn_steps(p)
    shapes = [along((x, 0, 0), (y, 0, 0), r, s) for (x, r), (y, s) in zip(steps, steps[1:])]
    return join(*shapes, sphere(p.ball, (p.at, 0, 0)))


def pawn_volume(p):
    """The volume of a body of revolution: the square of the larger of the two radii, by Simpson's rule, which is exact
    for each piece between the places where the outline changes."""
    steps = pawn_steps(p)

    def cone_radius(x):
        for (a, r), (b, s) in zip(steps, steps[1:]):
            if a <= x <= b:
                return r + (s - r) * (x - a) / (b - a)
        return 0.0

    def ball_radius(x):
        return math.sqrt(max(0.0, p.ball ** 2 - (x - p.at) ** 2))

    ends = sorted({x for x, _ in steps} | {p.at - p.ball, p.at + p.ball})
    cuts = list(ends)
    for a, b in zip(ends, ends[1:]):
        def apart(x):
            return cone_radius(x) - ball_radius(x)
        inner = [a + (b - a) * k / 200 for k in range(1, 200)]
        for u, v in zip(inner, inner[1:]):
            if (apart(u) < 0) != (apart(v) < 0):
                for _ in range(60):
                    middle = (u + v) / 2
                    u, v = (middle, v) if (apart(middle) < 0) == (apart(u) < 0) else (u, middle)
                cuts.append(u)
    cuts.sort()
    total = 0.0
    for a, b in zip(cuts, cuts[1:]):
        def square(x):
            return max(cone_radius(x), ball_radius(x)) ** 2
        # A little inside of the ends, where the outline may jump.
        low, high = a + (b - a) * 1e-12, b - (b - a) * 1e-12
        total += (b - a) / 6 * (square(low) + 4 * square((a + b) / 2) + square(high))
    return math.pi * total


RIM = 11 * math.sqrt(1 - (8.43 / 11) ** 2)
THROUGH = dict(steps=STEPS + [[11.57, RIM]], ball=11, at=20)
CROSSED = dict(steps=STEPS + [[11.57, 7.07]], ball=11, at=19.5)

TURNED = ('module shaft() rotate([0, 90, 0]) rotate_extrude() polygon(concat([[0, steps[0][0]]],\n'
          '    [for (s = steps) [s[1], s[0]]], [[0, steps[len(steps) - 1][0]]]));\n'
          'module head() translate([at, 0, 0]) rotate([0, 90, 0]) sphere(ball);\n')
# rotate_extrude turns around z, and rotate([0, 90, 0]) lays z onto x and leaves the outline where it is.
PAWN = TURNED + 'module pawn() union() { shaft(); head(); }\n'


def half(p, side):
    """One half of the mould: the block without the part, on one side of the plane z = 0."""
    low, high = p.low, p.high
    block = box([high[0] - low[0], high[1] - low[1], high[2] - low[2]], low)
    z = 0 if side > 0 else low[2]
    part = box([high[0] - low[0], high[1] - low[1], high[2] if side > 0 else -low[2]], (low[0], low[1], z))
    return common(cut(block, pawn(p)), part)


def half_scad(side):
    return (PAWN + 'intersection() { difference() { translate(low) cube(high - low); pawn(); }\n'
            '    translate([low[0] - 1, low[1] - 1, %s]) cube([high[0] - low[0] + 2, high[1] - low[1] + 2, %s]); }'
            % (('0', 'high[2] + 1') if side > 0 else ('low[2] - 1', '1 - low[2]')))


def mould_case(name, why, pawn_of, side, block):
    low, high = block
    return Case(name, why, dict(**pawn_of, low=low, high=high, side=side), occt=lambda p: half(p, p.side),
                scad=half_scad(side), formula=lambda p: {'volume': (
                    (p.high[0] - p.low[0]) * (p.high[1] - p.low[1]) * (p.high[2] - p.low[2]) - pawn_volume(p)) / 2})


BLOCK = ([-50, -28, -28], [41, 28, 28])
PAWNS = [
    Case('pawn_rim', 'A pawn of cones and a ball that passes through the rim of the last cone.', dict(THROUGH),
         occt=pawn, scad=PAWN + 'pawn();', formula=lambda p: {'volume': pawn_volume(p), 'bodies': 1}),
    Case('pawn_crossed', 'The ball of the pawn goes through the side of the last cone.', dict(CROSSED), occt=pawn,
         scad=PAWN + 'pawn();', formula=lambda p: {'volume': pawn_volume(p), 'bodies': 1}),
    mould_case('pawn_mould_front', 'The half of the mould that opens along z; its parting surface was refused because '
               'its borders crossed.', THROUGH, 1, BLOCK),
    mould_case('pawn_mould_back', 'The other half of the mould of the pawn.', THROUGH, -1, BLOCK),
    mould_case('pawn_crossed_front', 'The front half for the pawn whose ball crosses the cone.', CROSSED, 1,
               ([-50, -28, -28], [50, 28, 28])),
]


# Shafts with steps and their moulds: a part of rods end to end has its axis along x and is pulled along z

def shaft(p):
    return join(*[cylinder(r, b - a, (a, 0, 0), (1, 0, 0)) for a, b, r in p.rods])


def shaft_half(p):
    block = box([100, 56, 28], (-50, -28, 0))
    return cut(block, shaft(p))


def shaft_volume(p):
    return sum(math.pi * r * r * (b - a) for a, b, r in p.rods)


SHAFT = ('module shaft() for (s = rods) translate([s[0], 0, 0]) rotate([0, 90, 0])\n'
         '    cylinder(r = s[2], h = s[1] - s[0]);\n'
         'difference() { translate([-50, -28, 0]) cube([100, 56, 28]); shaft(); }')


def shaft_case(name, why, rods):
    return Case(name, why, dict(rods=rods), occt=shaft_half, scad=SHAFT,
                formula=lambda p: {'volume': (100 * 56 * 56 - shaft_volume(p)) / 2})


SHAFTS = [
    shaft_case('shaft_two_front', 'The front half of the mould for a shaft with two diameters: the step between them is '
               'formed by both halves.', [[-30, 0, 10], [0, 30, 6]]),
    shaft_case('shaft_collar_front', 'The front half of the mould for a shaft with a collar.',
               [[-30, -3, 7], [-3, 3, 15], [3, 30, 7]]),
]

CASES = CLAWS + RINGS + LAMPS + [STAR, WHEEL] + PAWNS + SHAFTS + [LATTICE]
