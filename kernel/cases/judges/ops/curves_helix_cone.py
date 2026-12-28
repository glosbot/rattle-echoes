# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""A helix on a cone, outwards and inwards, up to the tip, with an even or a changing pitch."""
from ops.curves_helix import helix, refused


def cone(name, why, radius, half, pitch, turns, **more):
    pitch = pitch if isinstance(pitch, list) else [pitch, pitch]
    return helix(name, why, 'cone', radius, turns, half=half, pitch=pitch, **more)


def no(name, why, radius, half, turns):
    return refused(name, why, radius, turns, what='cone', half=half)


CASES = [
    cone('outwards', 'The radius grows on the way up.', 5, 20, 4, 3),
    cone('inwards', 'A wall that leans in: the radius falls.', 20, -20, 4, 3),
    cone('tip_on_axis', 'It ends at the tip of the cone, on the axis.', 10, -45, 5, 2),
    cone('from_the_tip', 'It starts at the tip, with a radius of zero.', 0, 30, 5, 2),
    cone('widening_pitch', 'The pitch grows from 2 to 8.', 10, 15, [2, 8], 3),
    cone('closing_pitch', 'The pitch falls from 9 to 1, inwards.', 30, -30, [9, 1], 4),
    cone('pitch_from_zero', 'The pitch starts at zero: it leaves the start flat.', 8, 25, [0, 10], 2),
    cone('pitch_to_zero', 'The pitch ends at zero.', 8, 25, [10, 0], 2.5),
    cone('down', 'Down the cone with a changing pitch.', 10, 15, [-3, -7], 2),
    cone('left_handed', 'Left handed on a cone.', 6, 35, 3, 2.5, left=True),
    cone('changing_on_cylinder', 'No lean: a changing pitch on a cylinder.', 7, 0, [1, 6], 3),
    cone('nearly_cylinder', 'A lean of a hundredth of a degree.', 15, 0.01, 4, 2),
    cone('nearly_flat', 'A wall that leans by 85 degrees.', 4, 85, 0.5, 3),
    cone('part_turn', 'Less than a turn.', 9, -40, [2, 5], 0.4),
    cone('tilted', 'An oblique axis, left handed, with a changing pitch.', 6, 20, [3, 5], 2, left=True,
         origin=[4, 5, -6], axis=[2, -1, 2], along=[1, 2, 0]),
    cone('far_away', 'A kilometre away.', 3, 30, [1, 2], 2, origin=[1e6, 1e6, -1e6]),
    cone('many_turns', 'Twenty turns that wind in to a small radius.', 25, -10, [6, 4], 20, size=4),
    no('wall_square_to_the_axis', 'A wall that leans by a right angle is no cone.', 5, 90, 2),
    no('negative_radius', 'A radius below zero.', -1, 20, 2),
]
