# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The lines, touching places and points that two surfaces, or a curve and a surface, have in common.

Shapes are written as in `curves_near.py`. A result is the length of all lines of crossing, their centre weighted by
length and their box, the number of separate chains, and the number of places where the surfaces only touch."""
import math

from judge import Case
from ops.curves_near import circle, cone, cylinder, ellipse, line, occ, patch, plane, sphere, spline, torus
from ops.curves_meet import meet
from ops.validate_rest_shared import ellipse_length, integral, section

PI = math.pi
TAU = 2 * math.pi


def pair(name, why, a, b, formula=None, no_occt=None):
    params = dict(a_kind=a[0], a=a[1], b_kind=b[0], b=b[1])
    occt = None if no_occt else lambda p: section(a, b)
    return Case(name, why, params, occt=occt, formula=formula, no_scad='OpenSCAD has no curved surfaces and no lines',
                **(dict(no_occt=no_occt) if no_occt else {}))


def told(length, chains, centre=None, box=None):
    """What a formula says."""
    out = {'length': length, 'chains': chains}
    if centre is not None:
        out['centre'] = centre
    if box is not None:
        out['box'] = box
    return lambda p: out


def ring(r, c=(0, 0, 0)):
    """A circle around the z axis."""
    return told(TAU * r, 1, list(c), [c[0] - r, c[1] - r, c[2], c[0] + r, c[1] + r, c[2]])


def rings(*found):
    """Several circles around the z axis, each a radius and a height."""
    length = sum(TAU * r for r, _ in found)
    z = sum(TAU * r * h for r, h in found) / length
    r = max(r for r, _ in found)
    low, high = min(h for _, h in found), max(h for _, h in found)
    return told(length, len(found), [0, 0, z], [-r, -r, low, r, r, high])


R2 = math.sqrt(0.5)
S3 = math.sqrt(3)
# A cylinder of radius 3 cut by a plane at 30 degrees to its axis: semi axes 3 and 3 / cos 30
STEEP = ellipse_length(3 / math.cos(math.radians(30)), 3)
# Viviani: a sphere of radius 8 and a cylinder of radius 4 that touches the axis; x = 4 + 4 cos t, y = 4 sin t,
# z = +-8 sin(t/2). One curve over t from 0 to 4 pi
def viviani(f):
    return integral(lambda t: f(t) * math.sqrt(16 + 16 * math.cos(t / 2) ** 2), 0, 2 * TAU)


VIVIANI = viviani(lambda t: 1)
VIVIANI_X = viviani(lambda t: 4 + 4 * math.cos(t)) / VIVIANI


def steinmetz(r):
    """Two cylinders of the same radius whose axes cross at right angles: two ellipses with the half axes r and r√2."""
    return 2 * ellipse_length(r * math.sqrt(2), r)


def skew_tubes(r, s):
    """A cylinder of radius r along z and one of radius s < r along x, axes meeting: two loops, each over the angle of
    the thin one: y = s cos t, z = s sin t, x = +-sqrt(r^2 - y^2)."""
    def speed(t):
        y, dy = s * math.cos(t), -s * math.sin(t)
        return math.hypot(math.hypot(dy, s * math.cos(t)), -y * dy / math.sqrt(r * r - y * y))
    return 2 * integral(speed, 0, TAU)


CUT_PLANE = lambda h: plane(o=(0, 0, h), w=(-60, 60, -60, 60))
SHEET = patch(2, 2, [[[0, 0, 0], [0, 6, 3], [0, 12, 0]], [[6, 0, 3], [6, 6, 8], [6, 12, 3]],
                     [[12, 0, 0], [12, 6, 3], [12, 12, 0]]])
TUBE = cylinder(3, (-10, 10))

CASES = [
    # Two surfaces
    pair('plane_sphere', 'A plane through a ball: a circle.', sphere(5), CUT_PLANE(3), ring(4, (0, 0, 3))),
    pair('plane_ball_far', 'The same 10000 mm from the origin.', sphere(5, c=(10000, -20000, 30000)),
         plane(o=(10000, -20000, 30003), w=(-60, 60, -60, 60)), ring(4, (10000, -20000, 30003))),
    pair('small_ball', 'A ball of 0.05 mm.', sphere(0.05), CUT_PLANE(0.03), ring(0.04, (0, 0, 0.03))),
    pair('plane_cylinder_square', 'A plane square to a cylinder: a circle.', TUBE, CUT_PLANE(2), ring(3, (0, 0, 2))),
    pair('plane_cylinder_tilted', 'A plane at 30 degrees to the level: an ellipse.', TUBE,
         plane(o=(0, 0, 1), z=(0, -0.5, S3 / 2), x=(1, 0, 0), w=(-60, 60, -60, 60)),
         told(STEEP, 1, [0, 0, 1])),
    pair('plane_along_cylinder', 'A plane beside the axis: two straight lines.', TUBE,
         plane(o=(1, 0, 0), z=(1, 0, 0), x=(0, 1, 0), w=(-60, 60, -60, 60)), told(40, 2, [1, 0, 0])),
    pair('plane_misses_cylinder', 'A plane beside a cylinder that does not reach it.', TUBE,
         plane(o=(3.5, 0, 0), z=(1, 0, 0), x=(0, 1, 0)), told(0, 0)),
    pair('plane_cone_circle', 'A plane square to a cone.', cone(5, 30, (-3, 5)), CUT_PLANE(1),
         ring(5 + math.tan(math.radians(30)), (0, 0, 1))),
    pair('plane_cone_tilted', 'A tilted plane through a cone: an ellipse.', cone(6, -20, (-2, 8)),
         plane(o=(0, 0, 3), z=(0.3, 0, 1), x=(0, 1, 0), w=(-60, 60, -60, 60))),
    pair('plane_cone_along', 'A plane along the axis of a cone: two straight lines.', cone(4, 45, (0, 6)),
         plane(z=(1, 0, 0), x=(0, 1, 0)), told(2 * 6 * math.sqrt(2), 2, [0, 0, 3], [0, -10, 0, 0, 10, 6])),
    pair('plane_cone_hyperbola', 'A plane beside the axis of a cone: a hyperbola on both sides.', cone(4, 45, (0, 6)),
         plane(o=(2, 0, 0), z=(1, 0, 0), x=(0, 1, 0))),
    pair('plane_torus_level', 'A plane square to the axis of a ring: two circles.', torus(8, 3), CUT_PLANE(1),
         rings((8 + math.sqrt(8), 1), (8 - math.sqrt(8), 1))),
    pair('plane_torus_axis', 'A plane through the axis of a ring: two circles of the tube.', torus(8, 3),
         plane(z=(0, 1, 0), x=(1, 0, 0), w=(-60, 60, -60, 60)), told(2 * TAU * 3, 2, [0, 0, 0])),
    pair('villarceau', 'A plane that leans by asin(r/R) through the middle of a ring: two circles that cross twice.',
         torus(8, 3), plane(z=(0, -3 / 8, math.sqrt(1 - 9 / 64)), x=(1, 0, 0), w=(-60, 60, -60, 60)),
         told(2 * TAU * 8, 1, [0, 0, 0])),
    pair('plane_torus_beside', 'A plane parallel to the axis of a ring, through its hole: one chain or two.',
         torus(8, 3), plane(o=(0, 4, 0), z=(0, 1, 0), x=(1, 0, 0), w=(-60, 60, -60, 60))),
    pair('equal_cylinders', 'Two cylinders of one radius square to each other: two ellipses that cross.',
         cylinder(4, (-12, 12)), cylinder(4, (-12, 12), z=(1, 0, 0), x=(0, 1, 0)), told(steinmetz(4), 1, [0, 0, 0])),
    pair('thin_through_thick', 'A thin cylinder through a thick one: two loops.', cylinder(5, (-12, 12)),
         cylinder(3, (-12, 12), z=(1, 0, 0), x=(0, 1, 0)), told(skew_tubes(5, 3), 2, [0, 0, 0])),
    pair('parallel_cylinders', 'Two parallel cylinders: two straight lines.', cylinder(5, (0, 10)),
         cylinder(5, (0, 10), o=(6, 0, 0)), told(20, 2, [3, 0, 5], [3, -4, 0, 3, 4, 10])),
    pair('skew_cylinders_apart', 'Cylinders that pass each other.', cylinder(2, (-10, 10)),
         cylinder(2, (-10, 10), o=(0, 4.5, 0), z=(1, 0, 0), x=(0, 1, 0)), told(0, 0)),
    pair('cylinder_in_sphere', 'A cylinder through a ball around its axis: two circles.', sphere(5),
         cylinder(3, (-10, 10)), rings((3, 4), (3, -4))),
    pair('viviani', 'A cylinder through the middle of a ball of twice its radius: the window of Viviani, which crosses '
         'itself.', sphere(8), cylinder(4, (-12, 12), o=(4, 0, 0)), told(VIVIANI, 1, [VIVIANI_X, 0, 0], [0, -4, -8, 8, 4, 8])),
    pair('two_balls', 'Two balls that overlap: a circle.', sphere(5), sphere(5, c=(6, 0, 0)),
         told(TAU * 4, 1, [3, 0, 0], [3, -4, -4, 3, 4, 4])),
    pair('balls_apart', 'Two balls 0.001 mm apart.', sphere(5), sphere(5, c=(10.001, 0, 0)), told(0, 0)),
    pair('ball_inside_ball', 'A small ball wholly inside.', sphere(5), sphere(2, c=(1, 0, 0)), told(0, 0)),
    pair('cone_cylinder', 'A cylinder through a cone on one axis: a circle.', cone(6, -30, (0, 8)),
         cylinder(4, (-2, 10)), ring(4, (0, 0, 2 / math.tan(math.radians(30))))),
    pair('cone_sphere', 'A ball around the tip half of a cone: one circle.', cone(4, -45, (0, 4)), sphere(3),
         rings((4 - (8 - math.sqrt(8)) / 4, (8 - math.sqrt(8)) / 4), (4 - (8 + math.sqrt(8)) / 4, (8 + math.sqrt(8)) / 4))),
    pair('cylinder_torus', 'A cylinder on the axis of a ring through its tube: two circles.', torus(8, 3),
         cylinder(9, (-10, 10)), rings((9, math.sqrt(8)), (9, -math.sqrt(8)))),
    pair('ball_torus', 'A ball at the middle of a ring that cuts its tube.', torus(8, 3), sphere(8),
         rings((8 - 9 / 16, 3 * math.sqrt(1 - 9 / 256)), (8 - 9 / 16, -3 * math.sqrt(1 - 9 / 256)))),
    pair('torus_torus', 'Two rings that run through each other.', torus(8, 2),
         torus(8, 2, c=(14, 0, 0), z=(0, 1, 0), x=(1, 0, 0))),
    pair('cone_cone', 'Two cones on one axis that point against each other: a circle.', cone(6, -30, (0, 8)),
         cone(2, 30, (0, 8)), ring(4, (0, 0, 2 / math.tan(math.radians(30))))),
    pair('cylinder_cone_aslant', 'A cylinder beside the axis of a cone.', cone(5, -20, (0, 10)),
         cylinder(2, (-1, 11), o=(3, 0, 0))),
    pair('spline_plane', 'A bent sheet cut by a level plane: a closed line.', SHEET, CUT_PLANE(2.5)),
    pair('spline_plane_tilted', 'A bent sheet cut by a tilted plane.', SHEET,
         plane(o=(6, 6, 2), z=(0.3, 0.2, 1), x=(1, 0, 0), w=(-30, 30, -30, 30))),
    pair('spline_cylinder', 'A bent sheet around a post.', SHEET, cylinder(3, (-5, 10), o=(6, 6, 0))),
    pair('spline_misses', 'A plane above the sheet.', SHEET, CUT_PLANE(6), told(0, 0)),

    # Touching: OpenCascade's section says nothing sure, the formulas do
    pair('plane_touches_cylinder', 'A plane against a cylinder: they touch in a straight line.', TUBE,
         plane(o=(3, 0, 0), z=(1, 0, 0), x=(0, 1, 0), w=(-20, 20, -20, 20)), told(20, 1, [3, 0, 0], [3, 0, -10, 3, 0, 10])),
    pair('plane_touches_ball', 'A ball on a plane: one point.', sphere(4), CUT_PLANE(-4),
         lambda p: {'length': 0, 'chains': 0}),
    pair('plane_touches_ring', 'A ring on a plane: they touch in a circle.', torus(8, 3), CUT_PLANE(-3),
         ring(8, (0, 0, -3))),
    pair('balls_touch', 'Two balls in one point.', sphere(5), sphere(3, c=(8, 0, 0)),
         lambda p: {'length': 0, 'chains': 0}),
    pair('cylinder_in_ball', 'A cylinder in a ball of its radius: they touch in a circle.', sphere(5),
         cylinder(5, (-8, 8)), ring(5)),
]


def cm(name, why, a, b, n, formula=None):
    """A curve with a curve or a surface, the places as in `curves_meet.py`."""
    params = dict(a_kind=a[0], a=a[1], b_kind=b[0], b=b[1])
    return Case(name, why, params, occt=lambda p: meet(a, b), formula=formula,
                no_scad='OpenSCAD has no search here')


def at(*points, along=0):
    return lambda p: {'n': len(points), 'along': along, **{'%s%d' % (c, i): q[k] for i, q in enumerate(points)
                                                            for k, c in enumerate('xyz')}}


def cubic(t):
    """The first of the two mirrored curves, by the formula of Bernstein."""
    w = [(1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t * t, t ** 3]
    return [sum(k * p[i] for k, p in zip(w, ([0, 0, 0], [3, 5, 2], [7, -3, 4], [10, 1, 1]))) for i in range(3)]


WAVE = spline(3, [0, -6, 0], [6, 14, 0], [12, -16, 0], [18, 15, 0], [24, -5, 0])
CASES += [
    # A curve and a surface
    cm('ray_far_ball', 'A ball 10000 mm away, pierced.', line([9990, 0, 0], [10010, 3, 0]),
       sphere(5, c=(10000, 2, 0)), 2),
    cm('spline_and_ball', 'A wave through a ball.', WAVE, sphere(4, c=(12, 0, 0)), 2),
    cm('spline_and_cylinder', 'A wave through a post.', WAVE, cylinder(3, (-5, 5), o=(12, 0, 0)), 2),
    cm('arc_and_cone', 'An arc through a cone.', circle(5, z=(1, 0, 0), x=(0, 1, 0), first=-60, last=240),
       cone(3, 20, (-6, 6)), 2),
    cm('circle_and_torus', 'A circle of the ring radius through the tube: no places, it lies inside.',
       circle(8), torus(8, 2), 0, formula=at()),
    cm('line_and_ellipse_flat', 'A line through an ellipse in a tilted plane.',
       line([-12, 0, 0], [12, 0, 0]), ellipse(10, 4, z=(0, 0, 1)), 2, formula=at([-10, 0, 0], [10, 0, 0])),
    cm('splines_in_space', 'Two curves in space, mirror images, with one end in common and two more places.',
       spline(3, [0, 0, 0], [3, 5, 2], [7, -3, 4], [10, 1, 1]),
       spline(3, [0, 0, 0], [3, -5, 2], [7, 3, 4], [10, -1, 1]), 3,
       formula=at([0, 0, 0], *[cubic(t) for t in ((39 - math.sqrt(21)) / 50, (39 + math.sqrt(21)) / 50)])),
    cm('far_splines', 'Two arches crossing, 10000 mm away.',
       spline(3, [10000, 0, 0], [10004, 8, 0], [10008, 8, 0], [10012, 0, 0]),
       spline(3, [10000, 6, 0], [10004, -1, 0], [10008, -1, 0], [10012, 6, 0]), 2,
       formula=at(*[[10000 + 12 * t, 3.2, 0] for t in ((1 - math.sqrt(7 / 15)) / 2, (1 + math.sqrt(7 / 15)) / 2)])),
]
