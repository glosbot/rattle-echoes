# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Join, cut and common part of solids in ordinary places and in bad ones: touching, vanishing, tangent, tiny, far."""
# A solid is its kind and its numbers: the origin of its place, the axis of a turn about it, the angle in degrees, then
# its sizes. body/tests/trials/recipe.rs has the table of the kinds and builds the same with our kernel.
import math

from OCP.BRepAlgoAPI import BRepAlgoAPI_Cut, BRepAlgoAPI_Fuse
from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire,
                                BRepBuilderAPI_NurbsConvert)
from OCP.GC import GC_MakeArcOfCircle
from OCP.Geom import Geom_BSplineCurve
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
from OCP.TopTools import TopTools_ListOfShape

from judge import Case
from occt import (box, common, cone, cylinder, done, extrude, faces, line, merged, moved, polygon, spot, sphere, torus,
                  turned)


def given(work, solids, **more):
    """The parameters of a case."""
    return {'work': work, 'kinds': '+'.join(kind for kind, _ in solids), 'solids': [list(n) for _, n in solids], **more}


# OpenCascade

def pairs(numbers):
    return [list(numbers[i:i + 2]) for i in range(0, len(numbers), 2)]


def with_hole(outer, hole):
    maker = BRepBuilderAPI_MakeFace(polygon(outer))
    from OCP.BRepTools import BRepTools
    from OCP.TopoDS import TopoDS
    wire = BRepTools.OuterWire_s(polygon(hole))
    maker.Add(TopoDS.Wire_s(wire.Reversed()))
    return maker.Face()


def slot(r, long):
    def arc(a, b, c):
        return BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(spot(a), spot(b), spot(c)).Value()).Edge()
    wire = BRepBuilderAPI_MakeWire()
    for edge in (line([0, -r], [long, -r]), arc([long, -r], [long + r, 0], [long, r]), line([long, r], [0, r]),
                 arc([0, r], [-r, 0], [0, -r])):
        wire.Add(edge)
    return BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()


def spline(pull):
    """Of degree 3 with knots at 0, 1, 2 ..., back to the first point."""
    pull = pull + pull[:1]
    spans = len(pull) - 3
    points, knots = TColgp_Array1OfPnt(1, len(pull)), TColStd_Array1OfReal(1, spans + 1)
    often = TColStd_Array1OfInteger(1, spans + 1)
    for i, p in enumerate(pull):
        points.SetValue(i + 1, spot(p))
    for i in range(spans + 1):
        knots.SetValue(i + 1, float(i))
        often.SetValue(i + 1, 4 if i in (0, spans) else 1)
    edge = BRepBuilderAPI_MakeEdge(Geom_BSplineCurve(points, knots, often, 3)).Edge()
    return BRepBuilderAPI_MakeFace(BRepBuilderAPI_MakeWire(edge).Wire(), True).Face()


def solid(kind, numbers):
    n = numbers[7:]
    if kind == 'box':
        shape = box(n)
    elif kind == 'rod':
        shape = cylinder(*n)
    elif kind == 'cone':
        shape = cylinder(n[0], n[2]) if n[0] == n[1] else cone(*n)
    elif kind == 'ball':
        shape = sphere(*n)
    elif kind == 'ring':
        shape = torus(*n)
    elif kind == 'prism':
        shape = extrude(polygon(pairs(n[1:])), n[0])
    elif kind == 'letter':
        corners = pairs(n[2:])
        shape = extrude(with_hole(corners[:int(n[1])], corners[int(n[1]):]), n[0])
    elif kind == 'slot':
        shape = extrude(slot(n[1], n[2]), n[0])
    elif kind == 'spline':
        shape = extrude(spline(pairs(n[1:])), n[0])
    else:
        raise ValueError(kind)
    if numbers[6]:
        shape = turned(shape, numbers[6], numbers[3:6])
    return moved(shape, numbers[:3])


def together(kind, name, first, others):
    """One operation with all its tools at once."""
    maker, arguments, tools = kind(), TopTools_ListOfShape(), TopTools_ListOfShape()
    arguments.Append(first)
    for other in others:
        tools.Append(other)
    maker.SetArguments(arguments)
    maker.SetTools(tools)
    maker.SetRunParallel(False)
    return done(maker, name)


def built(p):
    first, *others = [solid(kind, numbers) for kind, numbers in zip(p.kinds.split('+'), p.solids)]
    if p.work == 'common':
        shape = common(first, *others)
    else:
        shape = together(BRepAlgoAPI_Fuse if p.work == 'join' else BRepAlgoAPI_Cut, p.work, first, others)
    if 'spline' in p.kinds and faces(shape):
        # Along an extruded spline OpenCascade adds up volumes and areas wrongly: 421.193 mm3 for a prism over
        # 84.21597 mm2 with a height of 5 mm. As a spline surface the same face is measured right.
        shape = done(BRepBuilderAPI_NurbsConvert(merged(shape)), 'convert')
    return shape


# OpenSCAD

SCAD = '''
function pair(n, i) = [n[i], n[i + 1]];
function pairs(n, from, to) = [for (i = [from : 2 : to - 1]) pair(n, i)];
function knot(i, spans) = min(max(i - 3, 0), spans);
function part(a, b) = b == 0 ? 0 : a / b;
function pull(i, p, t, s) = p == 0 ? (knot(i, s) <= t && t < knot(i + 1, s) ? 1 : 0) :
    part((t - knot(i, s)) * pull(i, p - 1, t, s), knot(i + p, s) - knot(i, s)) +
    part((knot(i + p + 1, s) - t) * pull(i + 1, p - 1, t, s), knot(i + p + 1, s) - knot(i + 1, s));
function sum(v, i = 0) = i == len(v) - 1 ? v[i] : v[i] + sum(v, i + 1);
module place(n) { translate(pair3(n, 0)) rotate(a = n[6], v = pair3(n, 3)) children(); }
function pair3(n, i) = [n[i], n[i + 1], n[i + 2]];
module box(n) { cube(pair3(n, 7)); }
module rod(n) { cylinder(r = n[7], h = n[8]); }
module cone(n) { cylinder(r1 = n[7], r2 = n[8], h = n[9]); }
module ball(n) { sphere(r = n[7]); }
module ring(n) { rotate_extrude() translate([n[7], 0]) circle(r = n[8]); }
module prism(n) { linear_extrude(n[7]) polygon(pairs(n, 8, len(n))); }
module letter(n) { linear_extrude(n[7]) difference() {
    polygon(pairs(n, 9, 9 + 2 * n[8])); polygon(pairs(n, 9 + 2 * n[8], len(n))); } }
module slot(n) { linear_extrude(n[7]) polygon([
    for (i = [0 : $fn / 2]) [n[9] + n[8] * sin(360 * i / $fn), -n[8] * cos(360 * i / $fn)],
    for (i = [0 : $fn / 2]) [-n[8] * sin(360 * i / $fn), n[8] * cos(360 * i / $fn)]]); }
module spline(n) {
    points = concat(pairs(n, 8, len(n)), [pair(n, 8)]);
    spans = len(points) - 3;
    steps = $fn / 8;
    linear_extrude(n[7]) polygon([for (k = [0 : spans * steps - 1])
        sum([for (i = [0 : len(points) - 1]) points[i] * pull(i, 3, k / steps, spans)])]);
}
'''


def text(work, solids):
    each = ['place(solids[%d]) %s(solids[%d]);' % (i, kind, i) for i, (kind, _) in enumerate(solids)]
    if work == 'cut' and len(each) > 1:
        each[1:] = ['union() { %s }' % ' '.join(each[1:])]
    name = {'join': 'union', 'cut': 'difference', 'common': 'intersection'}[work]
    return '%s%s() { %s }' % (SCAD, name, ' '.join(each))


def flat(solids):
    return all(kind in ('box', 'prism', 'letter') for kind, _ in solids)


def case(name, why, work, *solids, **more):
    solids = [(kind, list(numbers)) for kind, numbers in solids]
    if 'no_scad' not in more and not more.get('refused'):
        more['scad'] = text(work, solids)
    return Case(name, why, given(work, solids), occt=built, **more)


HERE = [0, 0, 0, 0, 0, 1, 0]


def at(x, y, z, axis=(0, 0, 1), angle=0):
    return [x, y, z, *axis, angle]


PI = math.pi
OUTLINE = 'it keeps the outline of the tool as lines on the face, and counts one face more'
LONG = 'a point of the other judge lies 0.0038 mm beside its triangles, which run from the hole to corners a metre away'
LINE = 'two parts touch along a line, which it meets with corners, and its body is open there'
DIGITS = 'it writes places with six digits, which is 0.005 mm at 5 m'
D = 2.0 ** -18          # 0.0000038 mm. OpenSCAD keeps corners in steps of 2^-20 mm, so it has this one exactly.


def rod(x, y, z, r, h, axis=(0, 0, 1), angle=0):
    return 'rod', at(x, y, z, axis, angle) + [r, h]


def along_x(x, y, z, r, h):
    return rod(x, y, z, r, h, (0, 1, 0), 90)


def block(x, y, z, a, b, c, axis=(0, 0, 1), angle=0):
    return 'box', at(x, y, z, axis, angle) + [a, b, c]


def ball(x, y, z, r):
    return 'ball', at(x, y, z) + [r]


def ring(x, y, z, big, tube, axis=(0, 0, 1), angle=0):
    return 'ring', at(x, y, z, axis, angle) + [big, tube]


def value(**known):
    return lambda p: known


def cap(r, h):
    """Volume of the cap of a ball."""
    return PI * h * h * (3 * r - h) / 3


FRAME = [0, 0, 20, 0, 20, 16, 0, 16]
WINDOW = [4, 4, 16, 4, 16, 12, 4, 12]
L_FORM = [0, 0, 12, 0, 12, 4, 4, 4, 4, 10, 0, 10]
WAVE = [0, 0, 8, -3, 12, 4, 7, 9, 1, 6]

JOIN = [
    case('join_two_boxes', 'Two boxes that share a corner of each other.', 'join',
         block(0, 0, 0, 10, 8, 6), block(6, 5, 3, 10, 8, 6), formula=value(volume=2 * 480 - 36, bodies=1)),
    case('join_rod_through_plate', 'A rod that sticks out on both sides of a plate.', 'join',
         block(0, 0, 0, 20, 20, 5), rod(10, 10, -4, 3, 15), formula=value(volume=2000 + 90 * PI, bodies=1)),
    case('join_side_by_side', 'Two boxes with a whole face in common: no wall may stay, and their sides are one face.',
         'join', block(0, 0, 0, 10, 8, 6), block(10, 0, 0, 5, 8, 6),
         formula=value(volume=720, area=2 * (15 * 8 + 15 * 6 + 48), faces=6, edges=12, bodies=1)),
    case('join_ball_on_a_plate', 'A ball touches a plate in one point.', 'join',
         block(0, 0, 0, 20, 20, 5), ball(10, 10, 9, 4), formula=value(volume=2000 + 4 / 3 * PI * 64, bodies=2)),
    case('join_equal', 'The same body twice.', 'join',
         rod(1, 2, 3, 3, 10), rod(1, 2, 3, 3, 10), formula=value(volume=90 * PI, bodies=1, faces=3)),
    case('join_hidden', 'A ball that lies inside of a box vanishes in it.', 'join',
         block(0, 0, 0, 20, 20, 20), ball(10, 10, 10, 4), formula=value(volume=8000, faces=6)),
    case('join_tiny_on_huge', 'A pin of 0.1 mm on a block of a metre.', 'join',
         block(0, 0, 0, 1000, 1000, 500), block(500, 500, 500, 0.1, 0.1, 0.2),
         formula=value(volume=5e8 + 0.002, area=4e6 + 0.08, faces=11, bodies=1)),
    case('join_far', 'Two rods across each other 5 m away from the origin.', 'join',
         rod(5000, 4000, -3000, 3, 20), along_x(4990, 4000, -2990, 3, 20),
         formula=value(volume=360 * PI - 144, bodies=1), no_scad=DIGITS),
    case('join_many', 'Six rods stand on a ring around a disc, all at once.', 'join',
         rod(0, 0, 0, 20, 3), *[rod(14 * math.cos(i * PI / 3), 14 * math.sin(i * PI / 3), 0, 3, 10) for i in range(6)],
         formula=value(volume=1200 * PI + 6 * 63 * PI, bodies=1)),
    case('join_with_a_gap', 'A gap of a thousandth of a millimetre is a gap.', 'join',
         block(0, 0, 0, 10, 8, 6), block(10.001, 0, 0, 5, 8, 6), formula=value(volume=720, bodies=2)),
    case('join_letter_and_slot', 'A slot that closes the window of a frame.', 'join',
         ('letter', HERE + [5, 4] + FRAME + WINDOW), ('slot', at(8, 8, 1) + [3, 2, 4])),
]

CUT = [
    case('cut_four_holes', 'Four holes in a plate at once.', 'cut', block(0, 0, 0, 30, 20, 5),
         *[rod(x, y, -1, 2, 7) for x in (6, 24) for y in (5, 15)],
         formula=value(volume=3000 - 80 * PI, faces=10, bodies=1)),
    case('cut_ball_out_of_a_corner', 'A ball around a corner takes an eighth of itself.', 'cut',
         block(0, 0, 0, 10, 10, 10), ball(0, 0, 0, 6), formula=value(volume=1000 - 36 * PI, faces=7)),
    case('cut_ends_in_a_face', 'A pocket whose tool ends in the faces of the block: no skin may stay.', 'cut',
         block(0, 0, 0, 10, 10, 10), block(0, 3, 0, 5, 4, 10), formula=value(volume=800, area=600 + 2 * 50 - 2 * 20)),
    case('cut_by_itself', 'A body without itself is nothing.', 'cut', rod(1, 2, 3, 3, 10), rod(1, 2, 3, 3, 10)),
    case('cut_all_away', 'The tool holds the whole body.', 'cut', ball(5, 5, 5, 4), block(0, 0, 0, 10, 10, 10)),
    case('cut_only_touches', 'A tool that lies on the block takes nothing.', 'cut',
         block(0, 0, 0, 10, 10, 10), block(5, 5, 10, 3, 2, 4), formula=value(volume=1000, area=600, faces=6, edges=12),
         no_scad=OUTLINE),
    case('cut_hollow', 'A ball inside of a block leaves a cavity.', 'cut',
         block(0, 0, 0, 10, 10, 10), ball(5, 5, 5, 4), formula=value(volume=1000 - 256 / 3 * PI, cavities=1)),
    case('cut_tiny_hole', 'A hole of 0.1 mm in a block of a metre.', 'cut',
         block(0, 0, 0, 1000, 1000, 1), rod(5, 5, -1, 0.05, 3), no_scad=LONG,
         formula=value(volume=1e6 - 0.0025 * PI, faces=7)),
    case('cut_far', 'A hole at a slant, 5 m away from the origin.', 'cut',
         block(5000, -4000, 3000, 20, 20, 5), rod(5010, -3990, 2990, 3, 30, (1, 0, 0), 20),
         formula=value(volume=2000 - 45 * PI / math.cos(math.radians(20)), faces=7), no_scad=DIGITS),
    case('cut_crossing_rods', 'A rod without another one of the same size: four edges meet in two points.', 'cut',
         rod(0, 0, -8, 3, 16), along_x(-8, 0, 0, 3, 16),
         formula=value(volume=144 * PI - 144, bodies=2), no_scad=LINE),
    case('cut_countersink', 'A cone that ends in the bottom of a plate.', 'cut',
         block(0, 0, 0, 20, 20, 4), ('cone', at(10, 10, 0) + [2, 6, 4]),
         formula=value(volume=1600 - PI * 4 * (4 + 12 + 36) / 3)),
    case('cut_many_holes', 'Twenty-five holes that touch the next ones.', 'cut', block(0, 0, 0, 22, 22, 2),
         *[rod(3 + 4 * i, 3 + 4 * j, -1, 1.5, 4) for i in range(5) for j in range(5)],
         formula=value(volume=968 - 25 * 4.5 * PI, faces=31)),
    case('cut_frame_out_of_a_block', 'A letter with a hole leaves an island in its groove.', 'cut',
         block(-2, -2, 0, 24, 20, 8), ('letter', at(0, 0, 5) + [3, 4] + FRAME + WINDOW),
         formula=value(volume=24 * 20 * 8 - 3 * (320 - 96), bodies=1)),
    case('cut_leaves_a_skin', 'A pocket that leaves a floor of 0.0000038 mm.', 'cut',
         block(0, 0, 0, 10, 10, 1), block(2, 2, D, 6, 6, 2),
         formula=value(volume=100 - 36 + 36 * D, area=240 + 24 * (1 - D), faces=11, bodies=1)),
]

COMMON = [
    case('common_two_boxes', 'Two boxes that share a corner of each other.', 'common',
         block(0, 0, 0, 10, 8, 6), block(6, 5, 3, 10, 8, 6), formula=value(volume=36, faces=6)),
    case('common_two_rods', 'Two rods across each other: 16 r^3 / 3.', 'common',
         rod(0, 0, -8, 3, 16), along_x(-8, 0, 0, 3, 16), formula=value(volume=144, area=144, faces=4)),
    case('common_lens', 'Two balls.', 'common', ball(0, 0, 0, 5), ball(0, 7, 0, 5),
         formula=value(volume=2 * cap(5, 1.5), area=2 * 2 * PI * 5 * 1.5, faces=2)),
    case('common_touching', 'Bodies that only touch in a face have nothing in common.', 'common',
         block(0, 0, 0, 10, 8, 6), block(10, 0, 0, 5, 8, 6),
         no_scad='it gives a flat body without a volume'),
    case('common_tangent', 'A ball that touches a rod in a point has nothing in common with it.', 'common',
         rod(0, 0, 0, 3, 10), ball(7, 0, 5, 4)),
    case('common_apart', 'Bodies far from each other.', 'common', ball(0, 0, 0, 5), ball(60, 0, 0, 5)),
    case('common_inside', 'The smaller body lies in the larger one.', 'common',
         block(0, 0, 0, 20, 20, 20), ball(10, 10, 10, 4), formula=value(volume=256 / 3 * PI, area=64 * PI)),
    case('common_three_boxes', 'Three boxes at once.', 'common', block(0, 0, 0, 10, 10, 10), block(4, 3, 2, 10, 10, 10),
         block(-3, 5, 4, 10, 10, 10), formula=value(volume=3 * 5 * 6)),
    case('common_three_rods', 'Three rods along the three axes at once: 8 (2 - sqrt 2) r^3.', 'common',
         rod(0, 0, -8, 3, 16), along_x(-8, 0, 0, 3, 16), rod(0, 8, 0, 3, 16, (1, 0, 0), 90),
         formula=value(volume=8 * (2 - math.sqrt(2)) * 27, faces=12)),
    case('common_five', 'A block, a ball, a rod, a second block and a frame at once.', 'common', block(-8, -8, -3, 16, 16, 6),
         ball(0, 0, 0, 9), rod(1, 0, -9, 7, 18), block(-6, -9, -2.5, 13, 20, 5), ('letter', at(-9.7, -8.2, -2.1) + [4, 4] + FRAME + WINDOW), fn=(192, 384, 768)),
    case('common_one_is_apart', 'Three bodies, and the third is apart from the others.', 'common',
         block(0, 0, 0, 10, 10, 10), block(4, 3, 2, 10, 10, 10), ball(40, 0, 0, 3)),
    case('common_tiny_in_huge', 'The corner of a small box in a block of a metre.', 'common',
         block(0, 0, 0, 1000, 1000, 1000), block(999.9, 999.9, 999.95, 1, 1, 1), formula=value(volume=0.0005)),
    case('common_far', 'A ball and a rod 5 m away from the origin.', 'common',
         ball(5000, 4000, -3000, 5), rod(5000, 4000, -3010, 3, 20),
         formula=value(volume=4 / 3 * PI * (125 - 64), faces=3), no_scad=DIGITS),
    case('common_half_ring', 'A block that ends in the axis of a ring.', 'common',
         ring(0, 0, 0, 6, 2), block(-10, -10, -5, 10, 20, 10), formula=value(volume=24 * PI ** 2, area=24 * PI ** 2 + 8 * PI)),
    case('common_wave', 'A body with a curve of degree 3 as its border, and a box.', 'common',
         ('spline', HERE + [5] + WAVE), block(3, -3, 1, 12, 7, 3), fn=(192, 384, 768)),
]

CASES = JOIN + CUT + COMMON
