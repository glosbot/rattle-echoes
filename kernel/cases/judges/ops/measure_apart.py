# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The smallest distance between points, edges, faces, bodies and axes, and the angle between faces, edges and planes.

A thing is a part (see measure_clash.py) and what of it: 0 all of it, 1 the face, 2 the edge nearest to a place x y z,
3 the point x y z alone, 4 the axis through x y z in the direction of the last three numbers. An angle is that between
the normals of two faces or the directions of two edges, between 0 and 90 degrees; between a plane and a line it is
what is left to 90."""
import importlib.util
import math
import os

from judge import Case
from occt import distance, moved, compound

spec = importlib.util.spec_from_file_location('far', os.path.join(os.path.dirname(__file__), 'measure_far.py'))
far = importlib.util.module_from_spec(spec)
spec.loader.exec_module(far)
part, row, box_, rod, ball, ring, picked = (far.part, far.row, far.box_, far.rod, far.ball, far.ring, far.picked)

ALL = [0, 0, 0, 0]


def point(x, y, z):
    return [3, x, y, z]


def axis(origin, way):
    return [4, *origin, *way]


def line(how):
    """The stretch of an axis, long enough for every case."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
    from OCP.gp import gp_Pnt
    o, d = how[1:4], how[4:7]
    size = math.sqrt(sum(x * x for x in d))
    ends = [gp_Pnt(*(o[i] + s * 1000 * d[i] / size for i in range(3))) for s in (-1, 1)]
    return BRepBuilderAPI_MakeEdge(*ends).Edge()


def thing(p, which):
    how, sizes = getattr(p, which), getattr(p, which + '_part')
    return line(how) if how[0] == 4 else picked(part(sizes), how)


def smallest(p):
    return {'distance': distance(thing(p, 'one'), thing(p, 'two'))}


def direction(shape, how):
    """The normal of a plane face or the direction of a straight edge or axis, and whether it is a normal."""
    from OCP.BRepAdaptor import BRepAdaptor_Curve, BRepAdaptor_Surface
    if how[0] == 1:
        surface = BRepAdaptor_Surface(shape)
        d = surface.Plane().Axis().Direction()
        return (d.X(), d.Y(), d.Z()), True
    curve = BRepAdaptor_Curve(shape)
    d = curve.Line().Direction()
    return (d.X(), d.Y(), d.Z()), False


def angle(p):
    (a, normal_a), (b, normal_b) = direction(thing(p, 'one'), p.one), direction(thing(p, 'two'), p.two)
    dot = abs(sum(x * y for x, y in zip(a, b)))
    cross = math.dist((a[1] * b[2], a[2] * b[0], a[0] * b[1]), (a[2] * b[1], a[0] * b[2], a[1] * b[0]))
    found = math.degrees(math.atan2(cross, dot))
    return {'angle': found if normal_a == normal_b else 90 - found}


def case(name, why, one_part, one, two_part, two, formula, occt=smallest, key='distance'):
    given = dict(one_part=one_part, one=one, two_part=two_part, two=two)
    return Case(name, why, given, occt=occt, no_scad='OpenSCAD measures nothing but volumes',
                formula=None if formula is None else lambda p: {key: formula})


def tilt(name, why, one_part, one, two_part, two, formula):
    return case(name, why, one_part, one, two_part, two, formula, occt=angle, key='angle')


BLOCK = box_((10, 10, 10))
BALL = ball(3)
NOTHING = [0, 0, 0, 0]


CASES = [
    case('points', 'Two points.', BLOCK, point(1, 1, 1), BLOCK, point(4, 5, 13), 13),
    case('point_to_ball', 'A point and a round face.', BLOCK, point(10, 0, 0), BALL, [1, 3, 0, 0], 7),
    case('point_to_rim', 'A point and a round edge.', rod(5, 4), [2, 5, 0, 4], BLOCK, point(0, 0, 16), 13),
    case('skew_edges', 'Two edges of blocks that cross at a right angle.', box_((10, 2, 2)), [2, 5, 0, 2],
         box_((2, 10, 2), (4, -4, 7)), [2, 4, 0, 7], 5),
    case('edge_to_rim', 'A straight edge above the rim of a rod.', rod(3, 5), [2, 3, 0, 5],
         box_((2, 20, 2), (7, -10, 8)), [2, 7, 0, 8], 5),
    case('parallel_faces', 'The faces of two blocks over each other.', BLOCK, [1, 5, 5, 10],
         box_((10, 10, 2), (3, 0, 14)), [1, 8, 5, 14], 4),
    case('rod_to_face', 'A lying rod over the top of a block.', BLOCK, [1, 5, 5, 10],
         rod(2, 8, (1, 5, 15), axis=1), [1, 5, 5, 13], 3),
    case('ball_to_ring', 'A ball in the hole of a ring.', ball(2, (1, 0, 0)), ALL, ring(10, 3), ALL, 4),
    case('block_to_ball', 'A ball beside an edge of a block.', BLOCK, ALL, ball(1, (13, 14, 5)), ALL, 4),
    case('rods_side_by_side', 'Two parallel rods.', rod(2, 10), ALL, rod(3, 10, (8, 0, 0)), ALL, 3),
    case('touching_bodies', 'A ball on a block.', BLOCK, ALL, ball(2, (5, 5, 12)), ALL, 0),
    case('linked_rings', 'Two rings that hang in each other.', ring(10, 2), ALL,
         ring(10, 2, (10, 0, 0), axis=2), ALL, 6),
    case('axis_to_face', 'An axis beside a face of a block.', BLOCK, axis((13, 0, 0), (0, 0, 1)), BLOCK,
         [1, 10, 5, 5], 3),
    case('axis_to_ball', 'An axis past a ball.', BALL, ALL, BLOCK, axis((0, 7, 0), (1, 0, 1)), 4),
    case('axis_to_edge', 'An axis and a round edge around it.', rod(5, 4), [2, 5, 0, 4], BLOCK,
         axis((0, 0, 0), (0, 0, 1)), 5),
    case('far_off', 'Balls far from the origin.', ball(1, (100000, -100000, 200000)), ALL,
         ball(2, (100012, -100000, 200005)), ALL, 10),
    case('tiny_over_huge', 'A tiny ball over a huge plate.', box_((5000, 5000, 1)), ALL,
         ball(0.05, (100, 200, 1.1)), ALL, 0.05),
    tilt('faces_at_right_angle', 'The top and a side of a block.', BLOCK, [1, 5, 5, 10], BLOCK, [1, 10, 5, 5], 90),
    tilt('parallel_faces_angle', 'Top and bottom have the angle 0, not 180.', BLOCK, [1, 5, 5, 10], BLOCK,
         [1, 5, 5, 0], 0),
    tilt('turned_block_side', 'A side of a block that is turned by 30 degrees.', BLOCK, [1, 10, 5, 5],
         box_((4, 4, 4), (20, 0, 0), turn=30), [1, 20 + 4 * math.cos(math.pi / 6) - 1, 3, 2], 30),
    tilt('edges_of_a_block', 'Two edges that meet at a corner.', BLOCK, [2, 5, 0, 0], BLOCK, [2, 0, 5, 0], 90),
    tilt('plane_and_edge', 'The side of a turned block against an edge of a second one.', BLOCK, [1, 10, 5, 5],
         box_((4, 4, 4), (20, 0, 0), turn=25), [2, 20 + 2 * math.cos(math.radians(25)), 2 * math.sin(
             math.radians(25)), 0], 65),
    tilt('plane_and_axis', 'An axis at 45 degrees to a face.', BLOCK, [1, 5, 5, 10], BLOCK,
         axis((0, 0, 0), (1, 0, 1)), 45),
    Case('empty_part', 'Nothing is measured to a shape without any points.', dict(one_part=box_((1, 1, 1))),
         occt=lambda p: {'distance': distance(part(p.one_part), compound([]))}, refused=True),
]
