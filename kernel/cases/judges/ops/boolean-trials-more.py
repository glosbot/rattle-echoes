# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Booleans with more to say: several targets, a nearness of the user's own, which face came from which, wrong input."""
import math

from OCP.BRepAlgoAPI import BRepAlgoAPI_Common, BRepAlgoAPI_Cut, BRepAlgoAPI_Fuse
from OCP.TopTools import TopTools_ListOfShape

from judge import Case, load
from occt import Refused, done, edges, faces, measure, polygon
from occt import solids as solids_of

HELP = load('boolean-trials')[1][0].occt.__globals__     # its helpers
given, solid, block, rod, ball, ring, along_x, value, HERE, FRAME, WINDOW, PI = [HELP[name] for name in (
    'given', 'solid', 'block', 'rod', 'ball', 'ring', 'along_x', 'value', 'HERE', 'FRAME', 'WINDOW', 'PI')]
KINDS = {'join': BRepAlgoAPI_Fuse, 'cut': BRepAlgoAPI_Cut, 'common': BRepAlgoAPI_Common, 'each': BRepAlgoAPI_Cut}


def shape(kind, numbers):
    if kind == 'sheet':
        x, y, z = numbers[:3]
        a, b = numbers[7:]
        return polygon([[x, y, z], [x + a, y, z], [x + a, y + b, z], [x, y + b, z]])
    return solid(kind, numbers)


def operation(work, targets, tools, near=0.0):
    maker, first, second = KINDS[work](), TopTools_ListOfShape(), TopTools_ListOfShape()
    for one in targets:
        first.Append(one)
    for one in tools:
        second.Append(one)
    maker.SetArguments(first)
    maker.SetTools(second)
    maker.SetRunParallel(False)
    if near:
        maker.SetFuzzyValue(near)
    result = done(maker, work)
    return maker, result


def shapes(p):
    return [shape(kind, numbers) for kind, numbers in zip(p.kinds.split('+'), p.solids)] if p.kinds else []


def sizes(*bodies):
    """Volume, area and number of bodies, each measured alone."""
    found = [measure(body) for body in bodies]
    return {'volume': sum(one['volume'] for one in found), 'area': sum(one['area'] for one in found),
            'body_count': sum(one['bodies'] for one in found)}


# Several targets

def each(name, why, targets, *solids, touching=False, **more):
    def occt(p):
        all_ = shapes(p)
        result = operation('each', all_[:targets], all_[targets:])[1]
        # Bodies that touch have one face together there; each is measured alone.
        return sizes(*solids_of(result)) if touching else result
    if 'no_scad' not in more:
        one = ['place(solids[%d]) %s(solids[%d]);' % (i, kind, i) for i, (kind, _) in enumerate(solids)]
        more['scad'] = '%sdifference() { union() { %s } union() { %s } }' % (
            HELP['SCAD'], ' '.join(one[:targets]), ' '.join(one[targets:]))
    return Case(name, why, given('each', solids, targets=targets, numbers='yes' if touching else 'no'), occt=occt, **more)


ALONE = 'the targets touch, and it makes one body of them'

EACH = [
    each('each_two_plates', 'One hole through two plates that are apart.', 2, block(0, 0, 0, 20, 20, 3),
         block(0, 0, 10, 20, 20, 3), rod(10, 10, -1, 4, 20), formula=value(volume=2400 - 96 * PI, bodies=2)),
    each('each_two_plates_that_touch', 'Plates on each other stay two bodies with the same hole.', 2,
         block(0, 0, 0, 20, 20, 3), block(0, 0, 3, 20, 20, 3), rod(10, 10, -1, 4, 20), no_scad=ALONE, touching=True,
         formula=value(volume=2400 - 96 * PI, area=2 * (800 + 240 - 32 * PI + 24 * PI),
                       body_count=2)),
    each('each_only_one_is_hit', 'The tool misses the second body.', 2, block(0, 0, 0, 20, 20, 3),
         ball(50, 0, 0, 5), rod(10, 10, -1, 4, 20), formula=value(volume=1200 - 48 * PI + 500 / 3 * PI, bodies=2)),
    each('each_one_vanishes', 'The tool holds the second body whole.', 2, block(0, 0, 0, 20, 20, 3),
         ball(10, 10, 12, 2), rod(10, 10, -1, 4, 20), formula=value(volume=1200 - 48 * PI, bodies=1)),
    each('each_all_vanish', 'Nothing is left of any body.', 2, block(0, 0, 0, 2, 2, 3), ball(10, 10, 12, 2),
         block(-5, -5, -5, 50, 50, 50)),
    each('each_touched_only', 'The tool lies between the two and touches both.', 2, block(0, 0, 0, 20, 20, 3),
         block(0, 0, 8, 20, 20, 3), block(8, 8, 3, 4, 5, 5), no_scad=HELP['OUTLINE'], formula=value(volume=2400, area=2 * 1040, faces=12)),
    each('each_three_by_two', 'Three bodies and two tools that cross each other.', 3, block(0, 0, 0, 10, 10, 10),
         block(15, 0, 0, 10, 10, 10), block(30, 0, 0, 10, 10, 10), along_x(-1, 5, 5, 2, 50), block(17, 3, -1, 4, 4, 12),
         formula=value(volume=3000 - 120 * PI - 160 + 4 * 4 * PI, bodies=3)),
    each('each_far', 'Two rods 5 m away, cut by a ring.', 2, rod(5000, 4000, -3000, 3, 20), rod(5010, 4000, -3000, 3, 20),
         ring(5005, 4000, -2990, 5, 2, (0, 0, 1), 90), no_scad=HELP['DIGITS']),
    each('each_tiny_on_huge', 'A hole of 0.1 mm through two plates of a metre.', 2, block(0, 0, 0, 1000, 1000, 1),
         block(0, 0, 5, 1000, 1000, 1), rod(5, 5, -1, 0.05, 9), no_scad=HELP['LONG'], formula=value(volume=2e6 - 0.005 * PI, bodies=2)),
    each('each_tangent', 'A rod that touches one body along a line and goes through the other.', 2,
         block(0, 0, 0, 10, 10, 6), block(-9, 0, 0, 5, 10, 6), rod(-3, 5, -1, 3, 8),
         formula=lambda p: {'volume': 900 - 6 * (9 * math.acos(1 / 3) - math.sqrt(8))}),
]


# A nearness of the user's own

def near(name, why, work, by, *solids, marked=False, **more):
    def occt(p):
        first, *others = shapes(p)
        result = operation(p.work, [first], others, p.near)[1]
        return sizes(result) if marked else result
    return Case(name, why, given(work, solids, near=by, numbers='yes' if marked else 'no'), occt=occt, **more, no_scad='it has no such value')


G = 2e-5     # the gap; it is no larger so that the volume does not say which side of it moved

NEAR = [
    near('near_join_over_a_gap', 'A gap of 0.00002 mm is closed.', 'join', 1e-4,
         block(0, 0, 0, 10, 8, 6), block(10 + G, 0, 0, 5, 8, 6), formula=value(volume=720, bodies=1)),
    near('near_join_gap_stays', 'The same gap with a smaller value stays.', 'join', 5e-6,
         block(0, 0, 0, 10, 8, 6), block(10 + G, 0, 0, 5, 8, 6), formula=value(volume=720, bodies=2)),
    near('near_join_rod_over_a_plate', 'A rod that hangs just above a plate.', 'join', 1e-4,
         block(0, 0, 0, 20, 20, 5), rod(10, 10, 5 + G, 4, 9), formula=value(volume=2000 + 144 * PI, bodies=1, faces=8)),
    near('near_join_overlap', 'Two boxes that overlap by less than the value.', 'join', 1e-4,
         block(0, 0, 0, 10, 8, 6), block(10 - G, 0, 0, 5, 8, 6), formula=value(volume=720, bodies=1)),
    near('near_join_far', 'The gap 5 m away from the origin.', 'join', 1e-4,
         block(5000, 0, -4000, 10, 8, 6), block(5010 + G, 0, -4000, 5, 8, 6), formula=value(volume=720, bodies=1)),
    near('near_cut_leaves_no_skin', 'A pocket that ends 0.00002 mm before the bottom goes through.', 'cut', 1e-4,
         block(0, 0, 0, 10, 10, 2), block(3, 3, G, 4, 4, 5), formula=value(volume=200 - 32, faces=10)),
    near('near_cut_leaves_a_skin', 'With a smaller value the bottom stays.', 'cut', 5e-6,
         block(0, 0, 0, 10, 10, 2), block(3, 3, G, 4, 4, 5), formula=value(volume=200 - 32 + 16 * G, faces=11)),
    near('near_cut_scratch', 'A tool that goes 0.00002 mm deep takes nothing. OpenCascade keeps its outline on the face, we do not.', 'cut', 1e-4,
         block(0, 0, 0, 10, 10, 2), block(4, 4, 2 - G, 3, 2, 4),
         marked=True, formula=value(volume=200, area=280, body_count=1)),
    near('near_cut_round_hole', 'A round hole that ends just before the bottom.', 'cut', 1e-4,
         block(0, 0, 0, 10, 10, 2), rod(5, 5, G, 3, 4), formula=value(volume=200 - 18 * PI, faces=7)),
    near('near_common_foil', 'A common part thinner than the value is none.', 'common', 1e-4,
         block(0, 0, 0, 10, 8, 6), block(10 - G, 0, 0, 5, 8, 6)),
    near('near_common_nearly_equal', 'Two boxes that are almost the same.', 'common', 1e-4,
         block(0, 0, 0, 10, 8, 6), block(G, 0, 0, 10, 8, 6), formula=value(volume=480, faces=6)),
]


# Which face came from which

def sources(p):
    first, *others = all_ = shapes(p)
    maker, result = operation(p.work, [first], others)
    out = {}
    for i, one in enumerate(all_):
        gone = whole = parts = 0
        for face in faces(one):
            images = maker.Modified(face).Size()
            gone += maker.IsDeleted(face)
            whole += images == 0 and not maker.IsDeleted(face)
            parts += images or (0 if maker.IsDeleted(face) else 1)
        out.update({'gone%d' % i: gone, 'whole%d' % i: whole, 'parts%d' % i: parts})
    new = list(maker.SectionEdges())
    out['crossings'] = sum(any(edge.IsSame(other) for other in new) for edge in edges(result))
    return out


def origin(name, why, work, *solids, **more):
    return Case(name, why, given(work, solids, origins='yes'), occt=sources, **more, no_scad='it knows no faces')


def told(crossings, *each_):
    """For each body: how many faces are gone, how many are as before, and how many there are of it in the result."""
    out = {'crossings': crossings}
    for i, (gone, whole, parts) in enumerate(each_):
        out.update({'gone%d' % i: gone, 'whole%d' % i: whole, 'parts%d' % i: parts})
    return lambda p: out


ORIGIN = [
    origin('origin_corner', 'A box takes the corner of another one.', 'cut',
           block(0, 0, 0, 10, 8, 6), block(6, 5, 3, 10, 8, 6), formula=told(6, (0, 3, 6), (3, 0, 3))),
    origin('origin_hole', 'A hole: the ends of the tool are gone.', 'cut',
           block(0, 0, 0, 20, 20, 5), rod(10, 10, -1, 3, 9), formula=told(2, (0, 4, 6), (2, 0, 1))),
    origin('origin_slot_divides', 'A slot right through divides four faces.', 'cut',
           block(0, 0, 0, 20, 10, 5), block(8, -1, -1, 4, 12, 7), formula=told(8, (0, 2, 10), (4, 0, 2))),
    origin('origin_pocket', 'A pocket with a bottom.', 'cut',
           block(0, 0, 0, 20, 10, 5), block(8, 3, 2, 4, 4, 9), formula=told(4, (0, 5, 6), (1, 1, 5))),
    origin('origin_join', 'A rod through a plate, joined.', 'join',
           block(0, 0, 0, 20, 20, 5), rod(10, 10, -4, 3, 15), formula=told(2, (0, 4, 6), (0, 2, 4))),
    origin('origin_join_apart', 'Bodies that are apart keep all their faces.', 'join',
           block(0, 0, 0, 5, 5, 5), rod(10, 10, 0, 3, 5), formula=told(0, (0, 6, 6), (0, 3, 3))),
    origin('origin_cut_misses', 'A tool that misses is gone, and the body is as before.', 'cut',
           block(0, 0, 0, 5, 5, 5), rod(10, 10, 0, 3, 5), formula=told(0, (0, 6, 6), (3, 0, 0))),
    origin('origin_inside', 'What lies inside gives the wall of a cavity.', 'cut',
           block(0, 0, 0, 20, 20, 20), block(5, 5, 5, 4, 4, 4), formula=told(0, (0, 6, 6), (0, 6, 6))),
    origin('origin_common', 'The common corner has three faces of each.', 'common',
           block(0, 0, 0, 10, 8, 6), block(6, 5, 3, 10, 8, 6), formula=told(6, (3, 0, 3), (3, 0, 3))),
    origin('origin_two_tools', 'Two holes from two tools.', 'cut', block(0, 0, 0, 20, 10, 5), rod(5, 5, -1, 3, 9),
           rod(15, 5, -1, 2, 9), formula=told(4, (0, 4, 6), (2, 0, 1), (2, 0, 1))),
    origin('origin_far', 'The corner 5 m away from the origin.', 'cut', block(5000, -4000, 0, 10, 8, 6),
           block(5006, -3995, 3, 10, 8, 6), formula=told(6, (0, 3, 6), (3, 0, 3))),
    origin('origin_tiny_on_huge', 'A tiny pocket in a block of a metre.', 'cut', block(0, 0, 0, 1000, 1000, 500),
           block(500, 500, 499.9, 0.1, 0.1, 1), formula=told(4, (0, 5, 6), (1, 1, 5))),
]


# Bodies that touch, or parts of one body: along a line or in a point there is no wall and no gap. OpenCascade divides the
# faces along such a line and keeps one edge for both bodies; here every body has its own. So the counts differ by design.

def touch(name, why, work, *solids, no_scad=HELP['LINE'], **more):
    def occt(p):
        first, *others = shapes(p)
        return sizes(operation(p.work, [first], others)[1])
    return Case(name, why, given(work, solids, numbers='yes'), occt=occt, no_scad=no_scad, **more)


TOUCH = [
    touch('touch_edge', 'Two boxes that touch in one edge stay two bodies.', 'join',
          block(0, 0, 0, 10, 8, 6), block(10, 8, 0, 5, 8, 6), formula=value(volume=720, area=376 + 236, body_count=2)),
    touch('touch_rods', 'Two rods side by side that touch along a line.', 'join', rod(0, 0, 0, 3, 10),
          rod(7, 0, 0, 4, 10), formula=value(volume=250 * PI, area=(18 + 60 + 32 + 80) * PI, body_count=2)),
    touch('touch_ring_around_a_rod', 'A ring touches the rod in it along a circle all around.', 'join',
          rod(0, 0, -10, 4, 20), ring(0, 0, 0, 6, 2),
          formula=value(volume=320 * PI + 48 * PI ** 2, area=192 * PI + 48 * PI ** 2, body_count=2)),
    touch('touch_hole_and_side', 'A hole that touches the side of the block from inside, along a line.', 'cut',
          block(0, 0, 0, 10, 10, 6), rod(5, 3, -1, 3, 8),
          formula=value(volume=600 - 54 * PI, area=440 + 18 * PI, body_count=1)),
    touch('touch_ring_cuts_a_plate', 'Half of a ring is as deep as the plate and cuts it in two.', 'cut',
          block(-9, -9, 0, 18, 18, 2), ring(0, 0, 2, 4, 2), formula=lambda p: {'volume': 648 - 16 * PI ** 2,
                                                                              'body_count': 2}),
    touch('touch_ball_cuts_its_rod', 'A ball of the same radius cuts a rod in two.', 'cut', rod(0, 0, 0, 1, 18),
          ball(0, 0, 9, 1), formula=value(volume=18 * PI - 4 / 3 * PI, area=(2 + 32 + 8 - 0) * PI, body_count=2)),
    touch('touch_crossing_rods', 'A rod without another one of the same size at a slant: four edges in two points.',
          'cut', rod(0, 0, -10, 3, 20), rod(-10, 0, 0, 3, 20, (0, 1, 0), 90),
          formula=value(volume=180 * PI - 144, body_count=2)),
    touch('touch_ball_inside_a_ball', 'A hollow that touches the outside in a point.', 'cut', ball(0, 0, 0, 5),
          ball(2, 0, 0, 3), formula=value(volume=4 / 3 * PI * (125 - 27), area=4 * PI * (25 + 9), body_count=1)),
    touch('touch_far', 'The two rods 5 m away from the origin.', 'join', rod(5000, 4000, 0, 3, 10),
          rod(5007, 4000, 0, 4, 10), formula=value(volume=250 * PI, area=190 * PI, body_count=2)),
    touch('touch_tiny_on_huge', 'A tiny block that stands on the edge of one of a metre, edge on edge.', 'join',
          block(0, 0, 0, 1000, 1000, 500), block(1000, 500, 500, 0.1, 0.1, 0.1),
          formula=value(volume=5e8 + 0.001, area=4e6 + 0.06, body_count=2)),
]


# Slivers: results that are thinner than 0.00001 mm in places. Measured as numbers, because a face of 0.00003 mm2 has no
# room for the points of the other cases.

D = 2.0 ** -18          # 0.0000038 mm. OpenSCAD keeps corners in steps of 2^-20 mm, so it has this one exactly.


def named(found):
    return {'volume': found['volume'], 'area': found['area'], 'face_count': found['faces'], 'body_count': found['bodies']}


def sliver(name, why, work, *solids, formula, **more):
    def occt(p):
        first, *others = shapes(p)
        found = measure(operation(p.work, [first], others)[1])
        return named(found)
    more.setdefault('no_scad', 'it writes places with six digits, too few for the volume of a sliver')
    return Case(name, why, given(work, solids), occt=occt,
                formula=lambda p: named(formula(p)), **more)


SLIVER = [
    sliver('sliver_step', 'A second plate that stands over the first by 0.0000038 mm: the step stays.', 'join',
           block(0, 0, 0, 10, 8, 6), block(10, 0, 0, 5, 8, 6 + D),
           formula=value(volume=720 + 40 * D, area=516 + 36 * D, bodies=1, faces=8)),
    sliver('sliver_skin', 'A pocket that leaves a floor of 0.0000038 mm.', 'cut',
           block(0, 0, 0, 10, 10, 1), block(2, 2, D, 6, 6, 2),
           formula=value(volume=64 + 36 * D, area=240 + 24 * (1 - D), faces=11, bodies=1)),
    sliver('sliver_skin_round', 'A round pocket that leaves a floor of 0.0000038 mm.', 'cut',
           block(0, 0, 0, 10, 10, 1), rod(5, 5, D, 3, 4),
           formula=value(volume=100 - 9 * PI * (1 - D), area=240 + 6 * PI * (1 - D), faces=8, bodies=1)),
    sliver('sliver_foil', 'Two boxes that overlap by 0.0000038 mm.', 'common',
           block(0, 0, 0, 10, 8, 6), block(10 - D, 0, 0, 5, 8, 6),
           formula=value(volume=48 * D, area=96 + 28 * D, faces=6, bodies=1)),
    sliver('sliver_foil_all_cut', 'What is left beside a tool is a foil.', 'cut',
           block(0, 0, 0, 10, 8, 6), block(D, -1, -1, 12, 10, 8),
           formula=value(volume=48 * D, area=96 + 28 * D, faces=6, bodies=1)),
    sliver('sliver_disc', 'A disc of 0.0000038 mm between a block and a rod.', 'common',
           block(0, 0, 0, 10, 10, 6), rod(5, 5, 6 - D, 3, 4),
           formula=value(volume=9 * PI * D, area=18 * PI + 6 * PI * D, faces=3, bodies=1)),
    sliver('sliver_wall_beside_a_hole', 'A hole that leaves a wall of 0.0000038 mm where it comes next to the side.',
           'cut', block(0, 0, 0, 10, 10, 6), rod(5, 3 + D, -1, 3, 8),
           formula=value(volume=600 - 54 * PI, area=440 - 18 * PI + 36 * PI, faces=7, bodies=1)),
    sliver('sliver_wedge', 'A slanted cut that leaves a wedge as thin as nothing at its end.', 'cut',
           ('prism', HELP['at'](0, 0, 0, (1, 0, 0), 90) + [10, 0, 0, 10, 0, 10, 4, 0, 4]),
           ('prism', HELP['at'](0, 1, 0, (1, 0, 0), 90) + [12, 0, 0, 12, 12 * D, 12, 5, 0, 5]),
           formula=value(volume=500 * D, area=200 + 100 * D, faces=5, bodies=1)),
    sliver('sliver_lens', 'A lens of 0.002 mm between two balls.', 'common', ball(0, 0, 0, 5), ball(0, 0, 9.998, 5),
           formula=value(volume=2 * HELP['cap'](5, 0.001), area=0.02 * PI, faces=2, bodies=1)),
    sliver('sliver_ring_of_a_step', 'A rod on a rod that is wider by 0.0000038 mm: a ledge as wide as that.', 'join',
           rod(0, 0, 0, 3, 5), rod(0, 0, 5, 3 + D, 5),
           formula=value(volume=45 * PI + 5 * PI * (3 + D) ** 2, area=18 * PI + 60 * PI + 22 * PI * D, faces=5, bodies=1)),
    sliver('sliver_tiny_on_huge', 'A block of a metre with a step of 0.0000038 mm.', 'join',
           block(0, 0, 0, 1000, 1000, 500), block(1000, 0, 0, 1, 1000, 500 + D),
           formula=value(volume=500500000 + 1000 * D, area=2 * (1001000 + 500500 + 500000), faces=8, bodies=1)),
    sliver('sliver_far', 'The foil 5 m away from the origin.', 'common',
           block(5000, 4000, 0, 10, 8, 6), block(5010 - D, 4000, 0, 5, 8, 6),
           formula=value(volume=48 * D, area=96 + 28 * D, faces=6, bodies=1)),
]


# Wrong input

def wrong(name, why, work, *solids):
    def occt(p):
        first, *others = shapes(p) or [None]
        return operation(p.work, [first] if first is not None else [], others)[1]
    return Case(name, why, given(work, solids, origins='no'), occt=occt, refused=True)


SHEET = 'sheet', HERE + [10, 10]

# OpenCascade also cuts open sheets where that has a sense. We refuse all of them, see `wrong_input_is_refused` in
# `body/tests/trials/against.rs`.
REFUSED = [
    wrong('refused_join_with_a_sheet', 'A solid and a surface body cannot be joined.', 'join', block(2, 2, -3, 5, 5, 5), SHEET),
    wrong('refused_cut_by_a_sheet', 'A surface body takes nothing out of a solid.', 'cut', block(2, 2, -3, 5, 5, 5), SHEET),
    wrong('refused_join_third_is_a_sheet', 'The third of three is a surface body.', 'join',
          block(0, 0, 0, 5, 5, 5), block(4, 0, 0, 5, 5, 5), SHEET),
    wrong('refused_cut_second_tool_is_a_sheet', 'The second tool is a surface body.', 'cut',
          block(0, 0, -2, 10, 10, 5), rod(5, 5, -3, 1, 9), SHEET),
    wrong('refused_sheet_apart', 'A surface body far away from the solid is refused, too.', 'join',
          block(100, 100, 100, 5, 5, 5), SHEET),
]

CASES = EACH + NEAR + ORIGIN + TOUCH + SLIVER + REFUSED
