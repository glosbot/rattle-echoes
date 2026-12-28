# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Extrude: along any direction, from a plane beside the outline, to one side or to both, with a taper for each."""
import math

from judge import Case
from OCP.BRepOffsetAPI import BRepOffsetAPI_ThruSections
from OCP.TopoDS import TopoDS
from OCP.BRepTools import BRepTools
from occt import disc, done, extrude, join, moved, polygon
from ops.extrude_curves import SCAD, face, leaning, rim, tan
from ops.extrude_events import loop, over, spots

# `ends` is how far it goes against the direction and along it, `degrees` the taper on both ways, `start` the distance
# of the plane where it begins, measured along the direction.
SKEW = '''
w = way / norm(way);
module skew(from, h) translate(w * from) multmatrix([[1, 0, w[0] / w[2], 0], [0, 1, w[1] / w[2], 0], [0, 0, 1, 0]])
    children();
module upright() translate([0, 0, w[2] > 0 ? 0 : -ends[1] * abs(w[2]) - ends[0] * abs(w[2])])
    linear_extrude((ends[0] + ends[1]) * abs(w[2])) flat();
module straight() skew(start - ends[0]) upright();
// One half: above the plane, or below it as the mirror image
module side(h, d, s) skew(start) scale([1, 1, s]) leaning([for (r = outline) [r[3], r[4]]], h, tan(d));
module both() { side(ends[1] * w[2], degrees[1], 1); if (ends[0] > 0) side(ends[0] * w[2], degrees[0], -1); }
module round(h, d, s) skew(start) scale([1, 1, s]) translate([outline[0][3], outline[0][4], 0])
    cylinder(r1 = outline[0][5], r2 = outline[0][5] + h * tan(d), h = h);
'''


def unit(way):
    size = math.sqrt(sum(x * x for x in way))
    return [x / size for x in way]


def straight(p):
    way = unit(p.way)
    down, up = p.ends
    return moved(extrude(face(p.outline), [x * (down + up) for x in way]), [x * (p.start - down) for x in way])


def through(*flat):
    """The body between flat faces, one after the other."""
    maker = BRepOffsetAPI_ThruSections(True, True)
    for f in flat:
        maker.AddWire(BRepTools.OuterWire_s(TopoDS.Face_s(f)))
    return done(maker, 'the body between two outlines')


def leans_both_ways(p):
    way, parts = unit(p.way), []
    first = [x * p.start for x in way]
    for length, degrees, sign in ((p.ends[0], p.degrees[0], -1), (p.ends[1], p.degrees[1], 1)):
        if length == 0:
            continue
        by, at = length * abs(way[2]) * tan(degrees), [a + x * length * sign for a, x in zip(first, way)]
        if p.outline[0][2] == 2:
            x, y, r = p.outline[0][3:6]
            flat = [disc(r, (x + first[0], y + first[1], first[2])), disc(r + by, (x + at[0], y + at[1], at[2]))]
        else:
            # A rectangle, moved outwards on every side
            (x0, y0), _, (x1, y1), _ = spots(p.outline)
            corners = lambda g: [(x0 - g, y0 - g), (x1 + g, y0 - g), (x1 + g, y1 + g), (x0 - g, y1 + g)]
            flat = [polygon([[a + s[0], b + s[1], s[2]] for a, b in corners(g)]) for g, s in ((0, first), (by, at))]
        parts.append(through(*flat))
    return parts[0] if len(parts) == 1 else join(*parts)


def given(outline, ends, way=(0, 0, 1), start=0, degrees=(0, 0)):
    return dict(outline=outline, ends=list(ends), way=list(way), start=start, degrees=list(degrees))


PLATE = rim(0, 0, 9, 5)
ANGLE = loop([0, 0], [30, 0], [30, 6], [8, 6], [8, 25], [0, 25])
CIRCLE = [[0, 0, 2, 2, 1, 5, 0, 360]]
ROUNDED = [[0, 0, 1, 3, 0, 7, 0], [0, 0, 2, 7, 3, 3, -90, 0], [0, 0, 1, 10, 3, 10, 5], [0, 0, 2, 7, 5, 3, 0, 90],
           [0, 0, 1, 7, 8, 3, 8], [0, 0, 2, 3, 5, 3, 90, 180], [0, 0, 1, 0, 5, 0, 3], [0, 0, 2, 3, 3, 3, 180, 270]]


def box_leans(p):
    parts = [over(lambda h: (9 + 2 * h * tan(d)) * (5 + 2 * h * tan(d)), [0, l])['volume']
             for l, d in zip(p.ends, p.degrees)]
    return {'volume': sum(parts)}


CASES = [
    Case('symmetric', 'The same length to both sides gives one body without an edge in the middle.',
         given(ANGLE, [6, 6]), occt=straight, scad=SCAD + SKEW + 'straight();',
         formula=lambda p: {'volume': 332 * 12, 'faces': 8}),
    Case('both_sides', 'Different lengths to both sides.', given(ANGLE, [2, 7.5]), occt=straight,
         scad=SCAD + SKEW + 'straight();', formula=lambda p: {'volume': 332 * 9.5, 'faces': 8}),
    Case('aslant', 'Along a direction that is not square: the length counts along it.',
         given(PLATE, [0, 9], way=(1, 2, 2)), occt=straight, scad=SCAD + SKEW + 'straight();',
         formula=lambda p: {'volume': 45 * 6, 'faces': 6}),
    Case('aslant_both', 'The same to both sides, with an inner corner.',
         given(ANGLE, [3, 6], way=(-2, 1, 2)), occt=straight, scad=SCAD + SKEW + 'straight();',
         formula=lambda p: {'volume': 332 * 6, 'faces': 8}),
    Case('nearly_flat', 'The direction leans by 80 degrees.',
         given(PLATE, [0, 12], way=(math.tan(math.radians(80)), 0, 1)), occt=straight,
         scad=SCAD + SKEW + 'straight();'),
    Case('downwards', 'A direction against the normal of the plane.', given(ANGLE, [0, 5], way=(0, 0, -1)),
         occt=straight,
         scad='translate([0, 0, -5]) linear_extrude(5) polygon([[0, 0], [30, 0], [30, 6], [8, 6], [8, 25], [0, 25]]);',
         formula=lambda p: {'volume': 332 * 5}),
    Case('from_a_plane_beside', 'It begins 4 mm above the outline.', given(ANGLE, [0, 5], start=4), occt=straight,
         scad=SCAD + SKEW + 'straight();', formula=lambda p: {'volume': 332 * 5}),
    Case('aslant_from_beside', 'The plane where it begins lies along the direction, so the outline moves aside.',
         given(PLATE, [0, 6], way=(1, 2, 2), start=-3), occt=straight, scad=SCAD + SKEW + 'straight();'),
    Case('round_aslant', 'A rounded rectangle along a slope: its corners become parts of cylinders whose section is an '
         'ellipse.', given(ROUNDED, [2, 6], way=(3, 0, 4)), occt=straight, scad=SCAD + SKEW + 'straight();',
         formula=lambda p: {'volume': (10 * 8 - (4 - math.pi) * 9) * 6.4, 'centre': [6.2, 4, 1.6], 'faces': 10}),
    Case('two_tapers', 'Each side with its own taper; the outline has its own size between them.',
         given(PLATE, [3, 5], degrees=(-12, 20)), occt=leans_both_ways, scad=SCAD + SKEW + 'both();',
         formula=lambda p: {**box_leans(p), 'faces': 10}),
    Case('same_taper', 'The same taper to both sides, as a casting has.',
         given(PLATE, [4, 4], degrees=(-5, -5)), occt=leans_both_ways, scad=SCAD + SKEW + 'both();',
         formula=lambda p: {**box_leans(p), 'faces': 10}),
    Case('one_goes_on', 'Outwards on one side and as much inwards on the other: each wall is one plane.',
         given(PLATE, [2, 3], degrees=(-45, 45)), occt=leans_both_ways, scad=SCAD + SKEW + 'both();',
         formula=lambda p: {**box_leans(p), 'faces': 6}),
    Case('leaning_aslant', 'A taper on the way along a slope.',
         given(PLATE, [0, 6], way=(1, 2, 2), degrees=(0, 15)), occt=leans_both_ways, scad=SCAD + SKEW + 'both();',
         formula=lambda p: over(lambda h: (9 + 2 * h * tan(15)) * (5 + 2 * h * tan(15)), [0, 4])),
    Case('cone_aslant', 'A circle that grows on the way along a slope: every section is a circle.',
         given(CIRCLE, [0, 5], way=(3, 0, 4), degrees=(0, 20)), occt=leans_both_ways,
         scad=SCAD + SKEW + 'round(ends[1] * w[2], degrees[1], 1);',
         formula=lambda p: over(lambda h: math.pi * (5 + h * tan(20))**2, [0, 4])),
    Case('in_its_plane', 'A direction in the plane of the outline gives no body.',
         given(PLATE, [0, 5], way=(1, 0, 0)), occt=straight, refused=True),
]
