# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Places: where a body goes when its points, faces or axes are to lie on others; it is only moved and turned.

OpenCascade moves the body with a gp_Trsf made by SetDisplacement between two gp_Ax3, or by a gp_Quaternion with two
vectors (the smallest turn). OpenSCAD gets the matrix `m` as a parameter, which this file computes with its own
formulas (Rodrigues and frames of unit vectors) from the plain points. For half a turn the hinge is the one that the
kernel names: the x axis as far as it is square to the way, or else the y axis.

The bodies have no symmetry but the cone: a block with a smaller block on it, or a cone. The small block reaches 0.02 mm
into the big one in OpenSCAD only.
"""
from math import acos, cos, pi, radians, sin

import numpy as np

import occt
from judge import Case
from OCP.gce import gce_MakePln
from OCP.gp import gp_Ax1, gp_Ax3, gp_Dir, gp_Pnt, gp_Quaternion, gp_Trsf, gp_Vec


def v(p):
    return np.array(p, dtype=float)


def unit(a):
    return a / np.linalg.norm(a)


# The bodies

BLOCKS = [[0.0, 0.0, 0.0, 20.0, 12.0, 6.0], [2.0, 3.0, 6.0, 7.0, 5.0, 4.0]]


def body(p):
    if p.what == 'cone':
        return occt.cone(p.cone[0], p.cone[1], p.cone[2])
    return occt.join(*[occt.box(b[3:], b[:3]) for b in p.parts])


SCAD = """
if (what == "cone") multmatrix(m) cylinder(r1 = cone[0], r2 = cone[1], h = cone[2]);
else multmatrix(m) {
    translate([parts[0][0], parts[0][1], parts[0][2]]) cube([parts[0][3], parts[0][4], parts[0][5]]);
    translate([parts[1][0], parts[1][1], parts[1][2] - 0.02]) cube([parts[1][3], parts[1][4], parts[1][5] + 0.02]);
}
"""


def size_and_centre(p):
    """Volume and centre of the body where it was made."""
    if p.what == 'cone':
        r, s, h = p.cone
        volume = pi * h * (r * r + r * s + s * s) / 3
        height = h * (r * r + 2 * r * s + 3 * s * s) / (4 * (r * r + r * s + s * s))
        return volume, v([0, 0, height])
    volumes = [b[3] * b[4] * b[5] for b in p.parts]
    centres = [v(b[:3]) + v(b[3:]) / 2 for b in p.parts]
    return sum(volumes), sum(w * c for w, c in zip(volumes, centres)) / sum(volumes)


# The matrix by own formulas, as three rows of four

def rodrigues(axis, angle):
    x, y, z = axis
    k = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    return np.eye(3) + sin(angle) * k + (1 - cos(angle)) * k @ k


def hinge(one):
    """The axis of half a turn: x, or y, without its part along the way."""
    seed = v([1, 0, 0]) if abs(one[0]) < 0.9 else v([0, 1, 0])
    return unit(seed - one * np.dot(seed, one))


def smallest_turn(one, other):
    cross = np.cross(one, other)
    if np.linalg.norm(cross) < 1e-12:
        return np.eye(3) if np.dot(one, other) > 0 else rodrigues(hinge(one), pi)
    return rodrigues(unit(cross), np.arctan2(np.linalg.norm(cross), np.dot(one, other)))


def basis(x, z):
    """A right-handed frame as the columns of a matrix: z, and x without its part along z."""
    z = unit(z)
    x = unit(x - z * np.dot(x, z))
    return np.column_stack([x, np.cross(z, x), z])


def matrix(p):
    start = v(p.start)
    goal = v(p.goal)
    if p.move == 'point':
        turn = np.eye(3)
    elif p.move == 'two':
        turn = smallest_turn(unit(v(p.start2) - start), unit(v(p.goal2) - goal))
    elif p.move == 'three':
        frames = [basis(v(b) - v(a), np.cross(v(b) - v(a), v(c) - v(a)))
                  for a, b, c in ((p.start, p.start2, p.start3), (p.goal, p.goal2, p.goal3))]
        turn = frames[1] @ frames[0].T
    elif p.move == 'axes':
        turn = smallest_turn(unit(v(p.way)), unit(v(p.goal_way)) * (1 if p.flush else -1))
    else:
        a = basis(v(p.start_x), v(p.way))
        b = basis(v(p.goal_x), v(p.goal_way))
        x = rodrigues(b[:, 2], radians(p.angle)) @ b[:, 0]
        turn = basis(x, b[:, 2] * (1 if p.flush else -1)) @ a.T
    return turn, goal - turn @ start


# The same by OpenCascade

def pnt(p):
    return gp_Pnt(*map(float, p))


def direction(a):
    return gp_Dir(*map(float, a))


def turn_between(one, other, origin):
    """The smallest turn around `origin` that takes `one` to `other`."""
    change = gp_Trsf()
    a, b = direction(one), direction(other)
    if a.IsOpposite(b, 1e-9):
        change.SetRotation(gp_Ax1(pnt(origin), direction(hinge(unit(v(one))))), pi)
        return change
    spin = gp_Quaternion(gp_Vec(a), gp_Vec(b))
    move = gp_Trsf()
    move.SetRotation(spin)
    back, forth = gp_Trsf(), gp_Trsf()
    back.SetTranslation(gp_Vec(*map(float, -v(origin))))
    forth.SetTranslation(gp_Vec(*map(float, origin)))
    return forth.Multiplied(move).Multiplied(back)


def displacement(a, b):
    change = gp_Trsf()
    change.SetDisplacement(a, b)
    return change


def carried(change, start, goal):
    """`change` turns around `start`; then `start` goes to `goal`."""
    move = gp_Trsf()
    move.SetTranslation(pnt(start), pnt(goal))
    return move.Multiplied(change)


def trsf(p):
    if p.move == 'point':
        return carried(gp_Trsf(), p.start, p.goal)
    if p.move == 'two':
        a, b = v(p.start2) - v(p.start), v(p.goal2) - v(p.goal)
        return carried(turn_between(a, b, p.start), p.start, p.goal)
    if p.move == 'axes':
        b = v(p.goal_way) * (1 if p.flush else -1)
        return carried(turn_between(p.way, b, p.start), p.start, p.goal)
    if p.move == 'three':
        frames = []
        for a, b, c in ((p.start, p.start2, p.start3), (p.goal, p.goal2, p.goal3)):
            plane = gce_MakePln(pnt(a), pnt(b), pnt(c))
            if not plane.IsDone():
                raise occt.Refused('OpenCascade makes no plane through three points on one line')
            normal = np.cross(v(b) - v(a), v(c) - v(a))
            frames.append(gp_Ax3(pnt(a), direction(normal), direction(v(b) - v(a))))
        return displacement(*frames)
    # align: the normals against each other or the same way, the goal x turned about the goal normal
    old = gp_Ax3(pnt(p.start), direction(p.way), direction(p.start_x))
    goal = gp_Ax3(pnt(p.goal), direction(p.goal_way), direction(p.goal_x))
    x = goal.XDirection().Rotated(gp_Ax1(pnt(p.goal), goal.Direction()), radians(p.angle))
    z = goal.Direction() if p.flush else goal.Direction().Reversed()
    return displacement(old, gp_Ax3(pnt(p.goal), z, x))


def moved(p):
    try:
        change = trsf(p)
    except occt.Refused:
        raise
    except Exception as error:      # gp_Dir of a zero vector
        raise occt.Refused('OpenCascade raises %s' % type(error).__name__) from None
    return occt.placed(body(p), change)


def formula(p):
    turn, shift = matrix(p)
    volume, centre = size_and_centre(p)
    return {'volume': volume, 'centre': [float(x) for x in turn @ centre + shift], 'bodies': 1}


def given_of(move, shape, more):
    given = dict(move=move, **more)
    if shape == 'cone':
        given.update(what='cone', cone=[6.0, 2.0, 14.0])
    else:
        given.update(what='blocks', parts=BLOCKS)
    return given


def case(name, why, move, shape='blocks', **more):
    given = given_of(move, shape, more)
    from types import SimpleNamespace
    turn, shift = matrix(SimpleNamespace(**given))
    given['m'] = [[float(x) for x in turn[i]] + [float(shift[i])] for i in range(3)]
    return Case(name, why, given, occt=moved, scad=SCAD, formula=formula)


def refusal(name, why, move, **more):
    return Case(name, why, given_of(move, 'blocks', more), occt=moved, refused=True)


A, B, C = [2.0, 3.0, 10.0], [9.0, 8.0, 10.0], [2.0, 8.0, 6.0]
P, Q, R = [40.0, -10.0, 5.0], [40.0, -1.0, 17.0], [31.0, -3.0, 4.0]
FAR = [5000.0, 3000.0, -4000.0]
UP = [0.0, 0.0, 1.0]

CASES = [
    case('point', 'A corner of the blocks goes onto a point.', 'point', start=A, goal=P),
    case('point_far', 'The same 5 m away.', 'point', start=A, goal=FAR),
    case('point_cone', 'The tip end of a cone goes onto a point.', 'point', 'cone', start=[0.0, 0.0, 14.0], goal=Q),
    case('two_points', 'Two points onto two: the second only lies on the line.', 'two',
         start=A, start2=B, goal=P, goal2=Q),
    case('two_same_way', 'Both ways are the same: no turn at all.', 'two',
         start=[0.0, 0.0, 0.0], start2=[3.0, 0.0, 0.0], goal=P, goal2=[61.0, -10.0, 5.0]),
    case('two_half_turn', 'The ways run against each other: half a turn about y.', 'two',
         start=[0.0, 0.0, 0.0], start2=[4.0, 0.0, 0.0], goal=P, goal2=[30.0, -10.0, 5.0]),
    case('two_half_turn_aslant', 'Half a turn for ways aslant: about x as far as it is square.', 'two',
         start=A, start2=[4.0, 7.0, 14.0], goal=P, goal2=[36.0, -18.0, -3.0]),
    case('two_far', 'Two points 5 m away, the ways almost square.', 'two',
         start=[0.0, 0.0, 6.0], start2=[20.0, 0.0, 6.0], goal=FAR, goal2=[5001.0, 3030.0, -3990.0]),
    case('three_points', 'Three points onto three.', 'three', start=A, start2=B, start3=C, goal=P, goal2=Q, goal3=R),
    case('three_cone', 'A cone by three points.', 'three', 'cone', start=[0.0, 0.0, 0.0], start2=[6.0, 0.0, 0.0],
         start3=[0.0, 6.0, 0.0], goal=[10.0, 20.0, 30.0], goal2=[10.0, 26.0, 38.0], goal3=[0.0, 20.0, 30.0]),
    case('faces_against', 'The top face goes against a leaning face.', 'align', start=[9.0, 6.0, 10.0], way=UP,
         start_x=[1.0, 0.0, 0.0], goal=P, goal_way=[0.0, 0.6, 0.8], goal_x=[1.0, 0.0, 0.0], flush=0, angle=0.0),
    case('faces_flush', 'The top face flush with a leaning face.', 'align', start=[9.0, 6.0, 10.0], way=UP,
         start_x=[1.0, 0.0, 0.0], goal=P, goal_way=[0.0, 0.6, 0.8], goal_x=[1.0, 0.0, 0.0], flush=1, angle=0.0),
    case('faces_against_turned', 'Against a face, then turned about its normal by 35 degrees.', 'align',
         start=[20.0, 6.0, 3.0], way=[1.0, 0.0, 0.0], start_x=[0.0, 1.0, 0.0], goal=Q,
         goal_way=[0.48, 0.6, 0.64], goal_x=[0.8, 0.0, -0.6], flush=0, angle=35.0),
    case('faces_flush_turned', 'Flush and turned by 250 degrees, 5 m away.', 'align', 'blocks',
         start=[0.0, 6.0, 3.0], way=[-1.0, 0.0, 0.0], start_x=[0.0, 0.0, 1.0], goal=FAR,
         goal_way=[0.0, 0.0, -1.0], goal_x=[0.6, 0.8, 0.0], flush=1, angle=250.0),
    case('axes_against', 'An axis into an opposite one, as a screw into a hole.', 'axes', 'cone',
         start=[0.0, 0.0, 14.0], way=UP, goal=[12.0, 4.0, -3.0], goal_way=[2 / 3, -1 / 3, 2 / 3], flush=0),
    case('axes_flush', 'An axis onto one in the same direction.', 'axes', start=[5.0, 5.5, 0.0], way=UP, goal=P,
         goal_way=[2 / 3, 2 / 3, 1 / 3], flush=1),
    case('axes_half_turn', 'The goal points the other way round: half a turn.', 'axes', start=[5.0, 5.5, 0.0], way=UP,
         goal=Q, goal_way=UP, flush=0),
    refusal('two_equal_points', 'Two equal points give no direction.', 'two', start=A, start2=A, goal=P, goal2=Q),
    refusal('equal_goal_points', 'Two equal goal points give no direction.', 'two', start=A, start2=B, goal=P, goal2=P),
    refusal('three_on_a_line', 'Three points on one line give no plane.', 'three',
            start=[0.0, 0.0, 0.0], start2=[5.0, 0.0, 0.0], start3=[10.0, 0.0, 0.0], goal=P, goal2=Q, goal3=R),
]
