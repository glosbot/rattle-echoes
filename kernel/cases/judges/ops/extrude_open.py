# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Extrude: open outlines and outlines without ends as leaning sheets."""
import math

from judge import Case
from occt import common, compound, extrude, faces, join, line, polygon, revolve
from ops.extrude_curves import around, face, frustum, half, leaning, leans, rim, tan
from ops.extrude_events import over

# A sheet has no volume, and OpenSCAD knows only volumes. So it gets the walls laid flat, 1 mm thick: as many mm3 as the
# sheet has mm2. `degrees` leans to the right of the way along the outline.
FLAT = '''
function turn(a, b, c) = let(u = b - a, v = c - b) atan2(u[0] * v[1] - u[1] * v[0], u * v);
module plate(low, more, i) translate([0, 0, 3 * i]) linear_extrude(1)
    polygon([[0, 0], [low, 0], [low + more, height / cos(degrees)], [0, height / cos(degrees)]]);
module chain(p) { n = len(p) - 1; for (i = [0:n - 1]) plate(norm(p[i + 1] - p[i]), height * tan(degrees) *
    ((i > 0 ? tan(turn(p[i - 1], p[i], p[i + 1]) / 2) : 0) + 
        (i < n - 1 ? tan(turn(p[i], p[i + 1], p[i + 2]) / 2) : 0)), i); }
// The part of a cone within an angle, unrolled
module unrolled(r, angle, i, s = tan(degrees)) translate([0, 0, 3 * i]) linear_extrude(1) {
    q = max(r + s * height, 0); w = abs(sin(degrees)); a = angle * w;
    polygon([for (k = [0:$fn]) (max(r, q) / w) * [cos(a * k / $fn), sin(a * k / $fn)],
             for (k = [$fn:-1:0]) (min(r, q) / w) * [cos(a * k / $fn), sin(a * k / $fn)]]);
}
'''
AREA = dict(scad_is=lambda m: {'area': m.volume})


def chain(corners):
    return [[0, 0, 1, *a, *b] for a, b in zip(corners, corners[1:])]


def strip(p):
    """One flat wall after the other. The corner above lies on the line that halves the turn."""
    corners = [r[3:5] for r in p.outline] + [p.outline[-1][5:7]]
    by, height = p.height * tan(p.degrees), p.height

    def out(a, b):
        long = math.hypot(b[0] - a[0], b[1] - a[1])
        return (b[1] - a[1]) / long, (a[0] - b[0]) / long
    ways = [out(a, b) for a, b in zip(corners, corners[1:])]
    above = []
    for i, (x, y) in enumerate(corners):
        a, b = ways[max(i - 1, 0)], ways[min(i, len(ways) - 1)]
        share = by / (1 + a[0] * b[0] + a[1] * b[1])
        above.append([x + (a[0] + b[0]) * share, y + (a[1] + b[1]) * share, height])
    walls = [polygon([[*corners[i], 0], [*corners[i + 1], 0], above[i + 1], above[i]]) for i in range(len(ways))]
    return walls[0] if len(walls) == 1 else join(*walls)


def skin(body, where):
    """Some faces of a body, still joined at their edges."""
    return compound(faces(body, where))


def round_wall(x, y, r, start, end, p):
    """A part of a cone around (x, y)."""
    top = r + p.height * tan(p.degrees)
    way = math.cos(math.radians(start)), math.sin(math.radians(start))
    low, high = [x + r * way[0], y + r * way[1], 0], [x + top * way[0], y + top * way[1], p.height]
    return revolve(line(low, high), end - start, (x, y, 0))


def slanted(p, length, heights):
    """The area of walls that lean: the length of the outline at each height, by steps between these heights."""
    size = over(length, heights)['volume'] / math.cos(math.radians(p.degrees))
    return {'area': size}


def arc_and_line(p):
    """At a height the line lies g beside its old place, and the arc has the radius 6 + g."""
    def length(z):
        g = z * tan(20)
        return (6 + g) * (math.pi / 2 + math.asin(g / (6 + g))) + math.sqrt((6 + g)**2 - g * g)
    return slanted(p, length, [0, 1, 2, 3, 4])


def side_vanishes(p):
    """The short wall loses (2 - sqrt(2)) sqrt(2) mm for each mm of height, and has none from 1 + sqrt(1/2) mm on."""
    k = math.sqrt(2) - 1

    def length(z):
        return 9 - k * z + math.sqrt(2) * (1 - (1 - k) * z) + 7 - k * z if z < last else 18 - 2 * z
    last = 1 / (1 - k)
    return {**slanted(p, length, [0, last, 5]), 'faces': 3}


BEND = [[0, 0], [10, 0], [10, 6]]
ZIGZAG = [[0, 0], [8, 0], [11, 4], [20, 4], [20, 12]]

CASES = [
    Case('one_line', 'A single wall is a leaning rectangle.',
         dict(outline=chain([[1, 2], [9, 8]]), height=5, degrees=30), occt=strip,
         scad=FLAT + 'chain([[1, 2], [9, 8]]);', formula=lambda p: {'area': 10 * 5 / math.cos(math.radians(30))},
         **AREA),
    Case('bend_outwards', 'Two walls that get longer at their corner; the ends move square to the walls.',
         dict(outline=chain(BEND), height=4, degrees=25), occt=strip,
         scad=FLAT + 'chain([[0, 0], [10, 0], [10, 6]]);', **AREA),
    Case('bend_inwards', 'The same to the other side.',
         dict(outline=chain(BEND), height=4, degrees=-25), occt=strip,
         scad=FLAT + 'chain([[0, 0], [10, 0], [10, 6]]);', **AREA),
    Case('zigzag', 'Corners to both sides: some walls get longer and others shorter.',
         dict(outline=chain(ZIGZAG), height=5, degrees=20), occt=strip,
         scad=FLAT + 'chain([[0, 0], [8, 0], [11, 4], [20, 4], [20, 12]]);', formula=lambda p: {'faces': 4}, **AREA),
    Case('sharp_corner', 'A corner that turns by nearly half a circle runs far out.',
         dict(outline=chain([[0, 0], [20, 0], [0, 5]]), height=2, degrees=30), occt=strip,
         scad=FLAT + 'chain([[0, 0], [20, 0], [0, 5]]);', **AREA),
    Case('far_away', 'Two walls ten metres away.',
         dict(outline=chain([[10000, 0], [10010, 0], [10010, 6]]), height=4, degrees=25), occt=strip,
         scad=FLAT + 'chain([[0, 0], [10, 0], [10, 6]]);', **AREA),
    Case('one_arc', 'A part of a cone with free borders.',
         dict(outline=[[0, 0, 2, 1, 2, 6, 20, 150]], height=4, degrees=25),
         occt=lambda p: round_wall(1, 2, 6, 20, 150, p), scad=FLAT + 'unrolled(6, 130, 0);',
         formula=lambda p: {'area': math.radians(130) * (6 + 2 * tan(25)) * 4 / math.cos(math.radians(25)),
                            'faces': 1}, **AREA),
    Case('smooth_hook', 'Line, half a circle, line: they pass smoothly into each other, below and above.',
         dict(outline=[[0, 0, 1, 0, 0, 10, 0], [0, 0, 2, 10, 5, 5, -90, 90], [0, 0, 1, 10, 10, 4, 10]],
              height=4, degrees=-20),
         occt=lambda p: join(
             polygon([[0, 0, 0], [10, 0, 0], [10, 4 * tan(20), 4], [0, 4 * tan(20), 4]]),
             round_wall(10, 5, 5, -90, 90, p),
             polygon([[10, 10, 0], [4, 10, 0], [4, 10 - 4 * tan(20), 4], [10, 10 - 4 * tan(20), 4]])),
         scad=FLAT + 'plate(10, 0, 0); unrolled(5, 180, 1); plate(6, 0, 2);',
         formula=lambda p: {'area': (16 + math.pi * (5 - 2 * tan(20))) * 4 / math.cos(math.radians(20)), 'faces': 3},
         **AREA),
    Case('arc_and_line', 'A corner between an arc and a line runs along a curve.',
         dict(outline=[[0, 0, 2, 0, 0, 6, 90, 180], [0, 0, 1, -6, 0, 0, 0]], height=4, degrees=20),
         occt=lambda p: skin(common(frustum(0, 0, 6, tan(20), 4), half([-6, 0], [0, 0], tan(20), 4),
                                    half([0, 0], [0, 1], 0, 4)),
                             lambda x, y, z: x < -1e-3 and 1e-3 < z < 3.999),
         no_scad='it has no wall of a cone that ends in a curve, laid flat', formula=arc_and_line),
    Case('side_vanishes', 'A short wall between two others is gone before the end, and they meet there.',
         dict(outline=chain([[0, 0], [9, 0], [10, 1], [10, 8]]), height=5, degrees=-45),
         occt=lambda p: skin(leaning([[0, 0], [9, 0], [10, 1], [10, 8], [0, 8]], 5, [-1, -1, -1, 0, 0]),
                             lambda x, y, z: x > 1e-3 and y < 7.999 and 1e-3 < z < 4.999),
         no_scad='it has no sheets, and laid flat these walls are no simple figures',
         formula=side_vanishes),
    Case('ring', 'A closed circle without ends.',
         dict(outline=[[0, 0, 2, 0, 0, 6, 0, 360]], height=4, degrees=15),
         occt=lambda p: skin(frustum(0, 0, 6, tan(15), 4), lambda x, y, z: 1e-3 < z < 3.999),
         scad=FLAT + 'unrolled(6, 360, 0);',
         formula=lambda p: {'area': 2 * math.pi * (6 + 2 * tan(15)) * 4 / math.cos(math.radians(15))}, **AREA),
    Case('frame', 'A closed rectangle without ends.',
         dict(outline=rim(0, 0, 12, 7), height=4, degrees=-15),
         occt=lambda p: skin(leaning([[0, 0], [12, 0], [12, 7], [0, 7]], 4, -tan(15)),
                             lambda x, y, z: 1e-3 < z < 3.999),
         scad=FLAT + 'for (i = [0:3]) plate([12, 7, 12, 7][i], -8 * tan(15), i);',
         formula=lambda p: {'area': (38 - 16 * tan(15)) * 4 / math.cos(math.radians(15)), 'faces': 4}, **AREA),
    Case('quarter_ellipse', 'A quarter of an ellipse: a wall with the same slope everywhere.',
         dict(outline=[[0, 0, 3, 0, 0, 8, 5, 0, 0, 90]], height=4, degrees=20),
         occt=lambda p: skin(common(leans(face([[0, 0, 3, 0, 0, 8, 5, 0, 0, 360]]), 4, 20),
                                    extrude(polygon([[0, 0], [50, 0], [50, 50], [0, 50]]), 4)),
                             lambda x, y, z: x > 1e-3 and y > 1e-3 and 1e-3 < z < 3.999),
         no_scad='it has no sheets, and this one cannot be laid flat with its tools',
         formula=lambda p: {'area': (around(8, 5) / 4 * 4 + math.pi / 2 * tan(20) * 8) / math.cos(math.radians(20))}),
]
