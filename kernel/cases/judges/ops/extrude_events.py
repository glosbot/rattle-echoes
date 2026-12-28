# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Extrude with a taper: sides that vanish or meet before the end, outlines that part or join, arcs that close."""
import math

from judge import Case
from occt import common, cut, join
from ops.extrude_curves import ONLY, SCAD, WHOLE, face, frustum, half, leaning, leans, rim, tan


def loop(*points, border=0, area=0):
    points = list(points)
    return [[area, border, 1, *p, *q] for p, q in zip(points, points[1:] + points[:1])]


def spots(outline, border=0):
    return [r[3:5] for r in outline if r[1] == border and r[2] == 1]


def hull(p):
    """An outline without inner corners: what all its half spaces have in common."""
    return leaning(spots(p.outline), p.height, tan(p.degrees))


HULL = 'leaning([for (r = outline) if (r[1] == 0) [r[3], r[4]]], height, tan(degrees));'


def lens(a, b, d):
    """What two discs share whose centres are d apart, b not larger than a."""
    if d >= a + b:
        return 0.0
    if d <= a - b:
        return math.pi * b * b
    far = (a * a - b * b + d * d) / (2 * d)
    part = lambda r, x: r * r * math.acos(x / r) - x * math.sqrt(max(r * r - x * x, 0.0))
    return part(a, far) + part(b, d - far)


def over(area, stops):
    """The integral of an area over the height, by Simpson's rule between the heights where something happens."""
    whole = 0.0
    for a, b in zip(stops, stops[1:]):
        n = 2000
        whole += sum(area(a + (b - a) * i / n) * (1 if i in (0, n) else 4 if i % 2 else 2)
                     for i in range(n + 1)) * (b - a) / n / 3
    return {'volume': whole}


ARC = math.degrees(math.acos(0.5))
H = loop([0, 0], [10, 0], [10, 4], [20, 4], [20, 0], [30, 0], [30, 10], [20, 10], [20, 6], [10, 6], [10, 10], [0, 10])
ROUND = [[0, 0, 1, 3, 0, 17, 0], [0, 0, 2, 17, 3, 3, -90, 0], [0, 0, 1, 20, 3, 20, 9], [0, 0, 2, 17, 9, 3, 0, 90],
         [0, 0, 1, 17, 12, 3, 12], [0, 0, 2, 3, 9, 3, 90, 180], [0, 0, 1, 0, 9, 0, 3], [0, 0, 2, 3, 3, 3, 180, 270]]
BITE = 25
PACMAN = [[0, 0, 2, 0, 0, 6, BITE, 360 - BITE],
          [0, 0, 1, 6 * math.cos(math.radians(BITE)), -6 * math.sin(math.radians(BITE)), 0, 0],
          [0, 0, 1, 0, 0, 6 * math.cos(math.radians(BITE)), 6 * math.sin(math.radians(BITE))]]
CLOSES = 6 * math.sin(math.radians(BITE)) / (1 - math.sin(math.radians(BITE)))


def pacman(p):
    """The cone without the wedge, which gets narrower. Its tip lies on the circle at the end or before."""
    slope, height, wide = tan(p.degrees), p.height, math.radians(BITE)
    way = [math.cos(wide), math.sin(wide)]
    low = min(height, CLOSES / slope)
    wedge = common(half([0, 0], [way[0], -way[1]], -slope, low), half(way, [0, 0], -slope, low))
    return cut(frustum(0, 0, 6, slope, height), wedge)


CUT = '''difference() {
    frustum(0, 0, 6, tan(degrees), height);
    intersection() {
        half([0, 0], [cos(25), -sin(25)], -tan(degrees), height + 1);
        half([cos(25), sin(25)], [0, 0], -tan(degrees), height + 1);
    }
}'''


def pacman_area(by):
    r, s, turn = 6 + by, by / math.sin(math.radians(BITE)), math.radians(BITE)
    if s >= r:
        return math.pi * r * r
    a = turn - math.asin(s * math.sin(turn) / r)
    return math.pi * r * r - (r * r * a - s * r * math.sin(a))


CASES = [
    Case('corner_vanishes', 'A short side across a corner is gone after a part of the way; its wall is a triangle.',
         dict(outline=loop([2, 0], [20, 0], [20, 12], [0, 12], [0, 2]), height=5, degrees=-45),
         occt=hull, scad=SCAD + HULL, formula=lambda p: {'faces': 7}),
    Case('one_after_the_other', 'Short sides of different length vanish at different heights.',
         dict(outline=loop([0, 0], [17, 0], [20, 4], [20, 10], [18.5, 12], [0, 12]), height=5, degrees=-45),
         occt=hull, scad=SCAD + HULL),
    Case('roof', 'The two long walls meet in an edge before the end, and the body ends there.',
         dict(outline=rim(0, 0, 9, 4), height=6, degrees=-45),
         occt=hull, scad=SCAD + HULL, formula=lambda p: {'volume': 16 * 23 / 12, 'faces': 5}),
    Case('pyramid', 'All walls meet in one point.',
         dict(outline=rim(-3, -3, 3, 3), height=9, degrees=-30),
         occt=hull, scad=SCAD + HULL, formula=lambda p: {'volume': 12 * 3 / tan(30), 'faces': 5}),
    Case('cone_tip', 'A disc ends in the tip of a cone.',
         dict(outline=[[0, 0, 2, 1, 2, 3, 0, 360]], height=20, degrees=-30),
         occt=lambda p: frustum(1, 2, 3, tan(p.degrees), p.height),
         scad=SCAD + 'frustum(1, 2, 3, tan(degrees), height);',
         formula=lambda p: {'volume': math.pi * 9 * (3 / tan(30)) / 3, 'faces': 2}),
    Case('falls_apart', 'The bridge between two squares vanishes, and two ends are left.',
         dict(outline=H, height=3, degrees=-45),
         occt=lambda p: join(*(leaning([[x, 0], [x + 10, 0], [x + 10, 10], [x, 10]], 3, -1) for x in (0, 20)),
                             common(half([0, 4], [1, 4], -1, 1), half([1, 6], [0, 6], -1, 1),
                                    leaning([[5, 0], [25, 0], [25, 10], [5, 10]], 1, 0))),
         scad=SCAD + '''for (x = [0, 20]) leaning([[x, 0], [x + 10, 0], [x + 10, 10], [x, 10]], 3, -1);
             intersection() {
                 half([0, 4], [1, 4], -1, 1); half([1, 6], [0, 6], -1, 1); translate([5, 0, 0]) cube([20, 10, 1]);
             }''',
         formula=lambda p: {**over(lambda h: 2 * (10 - 2 * h)**2 + max(2 - 2 * h, 0) * (10 + 2 * h), [0, 1, 3]),
                            'faces': 13}),
    Case('holes_meet', 'Two holes of a plate grow into each other.',
         dict(outline=[*rim(0, 0, 30, 20), [0, 1, 2, 8, 10, 2, 360, 0], [0, 2, 2, 15, 10, 2, 360, 0]],
              height=2.5, degrees=-45),
         occt=lambda p: cut(leaning(spots(p.outline), 2.5, -1), frustum(8, 10, 2, 1, 2.5), frustum(15, 10, 2, 1, 2.5)),
         scad=SCAD + '''difference() {
             leaning([[0, 0], [30, 0], [30, 20], [0, 20]], 2.5, -1);
             for (x = [8, 15]) translate([0, 0, -1]) frustum(x, 10, 1, 1, 4);
         }''',
         formula=lambda p: over(lambda h: (30 - 2 * h) * (20 - 2 * h) - 2 * math.pi * (2 + h)**2
                                + lens(2 + h, 2 + h, 7), [0, 1.5, 1.6, 2.5])),
    Case('hole_reaches_the_border', 'A hole beside the middle of a disc breaks through its border.',
         dict(outline=[[0, 0, 2, 0, 0, 10, 0, 360], [0, 1, 2, 5, 0, 2, 360, 0]], height=2.4, degrees=-45),
         occt=lambda p: cut(frustum(0, 0, 10, -1, 2.4), frustum(5, 0, 2, 1, 2.4)),
         scad=SCAD + 'difference() { frustum(0, 0, 10, -1, 2.4); translate([0, 0, -1]) frustum(5, 0, 1, 1, 4); }',
         formula=lambda p: over(lambda h: math.pi * (10 - h)**2 - lens(10 - h, 2 + h, 5), [0, 1.5, 1.6, 2.4])),
    Case('arc_beyond_a_circle', 'The bite in a disc closes as the disc grows, and its arc becomes a whole circle.',
         dict(outline=PACMAN, height=7, degrees=40), occt=pacman, scad=SCAD + CUT,
         formula=lambda p: over(lambda h: pacman_area(h * tan(40)), [0, CLOSES / tan(40), 7])),
    Case('arc_almost_a_circle', 'The same just before the bite is closed.',
         dict(outline=PACMAN, height=4, degrees=40), occt=pacman, scad=SCAD + CUT,
         formula=lambda p: over(lambda h: pacman_area(h * tan(40)), [0, 4])),
    Case('half_disc_to_a_point', 'The arc touches the line at the end, and nothing is left there but a point.',
         dict(outline=[[0, 0, 2, 0, 0, 5, 0, 180], [0, 0, 1, -5, 0, 5, 0]], height=4, degrees=-45),
         occt=lambda p: common(frustum(0, 0, 5, -1, 4), half([-5, 0], [5, 0], -1, 4)),
         scad=SCAD + 'intersection() { frustum(0, 0, 5, -1, 4); half([-5, 0], [5, 0], -1, 4); }'),
    Case('lens_to_a_point', 'Two arcs that meet in the end.',
         dict(outline=[[0, 0, 2, 0, 0, 6, -ARC, ARC], [0, 0, 2, 6, 0, 6, 180 - ARC, 180 + ARC]],
              height=5, degrees=-35),
         occt=lambda p: common(frustum(0, 0, 6, -tan(35), 5), frustum(6, 0, 6, -tan(35), 5)),
         scad=SCAD + 'intersection() { frustum(0, 0, 6, -tan(35), 5); frustum(6, 0, 6, -tan(35), 5); }',
         formula=lambda p: over(lambda h: lens(6 - h * tan(35), 6 - h * tan(35), 6), [0, 3, 4, 4.28, 3 / tan(35)])),
    Case('arcs_vanish', 'The round corners of a plate shrink into their centres, and the corners are sharp from '
         'there on.',
         dict(outline=ROUND, height=5, degrees=-45),
         occt=lambda p: leans(face(p.outline), p.height, p.degrees), scad=SCAD + WHOLE,
         formula=lambda p: over(lambda h: (20 - 2 * h) * (12 - 2 * h) - (4 - math.pi) * max(3 - h, 0)**2, [0, 3, 5]),
         **ONLY),
    Case('slot_closes', 'A slot from the side of a plate gets narrower and is gone.',
         dict(outline=loop([0, 0], [20, 0], [20, 5], [8, 5], [8, 7], [20, 7], [20, 12], [0, 12]), height=3, degrees=40),
         occt=lambda p: cut(leaning([[0, 0], [20, 0], [20, 12], [0, 12]], 3, tan(40)),
                            leaning([[8, 5], [40, 5], [40, 7], [8, 7]], 1 / tan(40), -tan(40))),
         scad=SCAD + '''difference() {
             leaning([[0, 0], [20, 0], [20, 12], [0, 12]], 3, tan(40));
             leaning([[8, 5], [40, 5], [40, 7], [8, 7]], 3, -tan(40));
         }'''),
    Case('ring_closes', 'A gap in a frame closes, and the room inside is a hole from there on.',
         dict(outline=loop([0, 0], [20, 0], [20, 7], [15, 7], [15, 5], [5, 5], [5, 13], [15, 13], [15, 8], [20, 8],
                           [20, 18], [0, 18]), height=2, degrees=45),
         occt=lambda p: cut(leaning([[0, 0], [20, 0], [20, 18], [0, 18]], 2, 1),
                            leaning([[5, 5], [15, 5], [15, 13], [5, 13]], 2, -1),
                            leaning([[10, 7], [40, 7], [40, 8], [10, 8]], 0.5, -1)),
         scad=SCAD + '''difference() {
             leaning([[0, 0], [20, 0], [20, 18], [0, 18]], 2, 1);
             translate([0, 0, -1]) leaning([[4, 4], [16, 4], [16, 14], [4, 14]], 4, -1);
             translate([0, 0, -1]) leaning([[9, 6], [41, 6], [41, 9], [9, 9]], 4, -1);
         }'''),
    Case('tiny_on_huge', 'A side of a hundredth of a millimetre on a plate of 200 mm vanishes at once.',
         dict(outline=loop([-100, -100], [100, -100], [100, 99.99], [99.99, 100], [-100, 100]), height=3, degrees=-10),
         occt=lambda p: leaning(spots(p.outline), p.height, tan(p.degrees), 1000.0),
         scad=SCAD + 'leaning([for (r = outline) [r[3], r[4]]], height, tan(degrees), 1000);'),
    Case('straight_on_its_side', 'A side cannot lean by a quarter turn.',
         dict(outline=rim(0, 0, 9, 4), height=3, degrees=90), refused=True,
         occt=lambda p: leans(face(p.outline), p.height, p.degrees)),
]
