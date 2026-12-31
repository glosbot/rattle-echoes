# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The part between two heights along the z axis of a frame made `factor` times as long; what lies beyond moves along.

OpenCascade takes the piece between the two planes (`common`), stretches it with `BRepBuilderAPI_GTransform` and joins it
to the ends; OpenSCAD does the same with `intersection` and `scale`. The lists of the part are those of `deform_help`; they
count in the frame.
"""
import math

import numpy as np

from judge import Case
from occt import Refused, box, common, done, join, merged, moved, solids
from ops.deform_help import finer, mapped, part_module, placing, solid
from ops.deform_help.course import FAR, FAR_WHY, SLANTED, case, heights, refused

pi = math.pi
BIG = 2000


def the_map(p):
    start, end, f = p.start, p.end, p.factor

    def at(q, k):
        found = q.copy()
        if k == 1:
            found[..., 2] = start + f * (q[..., 2] - start)
        if k == 2:
            found[..., 2] = q[..., 2] + (f - 1) * (end - start)
        return found
    return mapped.Map(at, [start, end])


def build(p):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_GTransform
    from OCP.gp import gp_GTrsf, gp_Mat, gp_XYZ
    heights(p)
    if not 0 < p.factor < 1e300:
        raise Refused('a part cannot be made so many times as long')
    whole, f, found = solid(p), float(p.factor), []

    def between(low, high):
        piece = common(whole, box([2 * BIG, 2 * BIG, high - low], [-BIG, -BIG, low]))
        # One face on each surface again, where the common part has cut one at its seam
        return merged(piece) if solids(piece) else None
    low, middle, high = between(-BIG, p.start), between(p.start, p.end), between(p.end, BIG)
    if low is not None:
        found.append(low)
    if middle is not None:
        change = gp_GTrsf(gp_Mat(1, 0, 0, 0, 1, 0, 0, 0, f), gp_XYZ(0, 0, p.start * (1 - f)))
        found.append(finer(done(BRepBuilderAPI_GTransform(middle, change, True), 'stretch')))
    if high is not None:
        found.append(moved(high, [0, 0, (f - 1) * (p.end - p.start)]))
    return join(*found)


def scad(given):
    text = part_module(given) + '''big = %d;
module slab(low, high) { translate([-big, -big, low]) cube([2 * big, 2 * big, high - low]); }
''' % BIG
    return text + placing(given) + '''union() {
  intersection() { part(); slab(-big, start); }
  translate([0, 0, start * (1 - factor)]) scale([1, 1, factor]) intersection() { part(); slab(start, end); }
  translate([0, 0, (factor - 1) * (end - start)]) intersection() { part(); slab(end, big); }
}'''


def stretch(name, why, part, start, end, factor, volume=None, **more):
    if 'pieces' in more:
        more['counts'] = {'faces': 4, 'edges': 4}
    return case(name, why, part, start, end, dict(factor=factor), build, scad,
                volume or (lambda p: mapped.volume(p, the_map(p))), **more)


def ball_halves(p):
    """Half of the ball stays and half is made `factor` times as long."""
    return 2 / 3 * pi * 6 ** 3 * (1 + p.factor)


def ring_volume(p):
    """A ring with the radii 10 and 2 around the x axis; its part within 5 mm of its middle is stretched. At the distance
    `out` from its axis, the angles that are so near have the sum 4 asin(5 / out)."""
    s, ws = mapped.gauss(0, 2, 24)
    w = np.arange(96) * 2 * pi / 96
    out = 10 + s[:, None] * np.cos(w)[None, :]
    near = float(np.einsum('ij,i,i->', out * 4 * np.arcsin(5 / out), s, ws)) * 2 * pi / 96
    return 2 * pi * pi * 10 * 4 + (p.factor - 1) * near


def prism_volume(p):
    return 450 * (8 + (p.factor - 1) * (p.end - p.start))


HOLES = [[-9, 0, z, 1, 0, 0, 2, 2, 18] for z in (5, 25, 45)]
BAR = dict(boxes=[[-6, -4, 0, 12, 8, 50]], no_cones=HOLES)
PLAIN = dict(boxes=[[-6, -4, 0, 12, 8, 50]])
STEP = dict(boxes=[[-6, -4, 0, 12, 8, 10], [-2, -2, 10, 4, 4, 30]])
CASES = [
    stretch('longer', 'Half as long again: only the hole in the middle becomes oval.', BAR, 10, 40, 1.5),
    stretch('shorter', 'Half as long.', BAR, 10, 40, 0.5),
    stretch('ten_times', 'A large factor.', BAR, 20, 30, 10.0),
    stretch('almost_away', 'A factor of 1 / 1024: what was 30 mm is under 0.03 mm.', PLAIN, 10, 40, 0.0009765625),
    stretch('a_hair', 'One part in a hundred thousand.', BAR, 10, 40, 1.00001, exact=True),
    stretch('whole_length', 'Both heights lie on the end faces.', PLAIN, 0, 50, 2.0),
    stretch('at_a_step', 'A height lies exactly on a face of the part.', STEP, 10, 25, 2.0),
    stretch('below_the_body', 'Beside the body: all of it moves up.', BAR, -20, -10, 3.0),
    stretch('above_the_body', 'Beside the body on the other side: nothing changes.', BAR, 60, 70, 3.0),
    stretch('half_a_ball', 'The plane cuts a ball in the middle: half stays, half becomes a half ellipsoid.',
            dict(balls=[[0, 0, 10, 6]]), 10, 20, 2.0, volume=ball_halves, fn=(48, 96, 192)),
    stretch('cone_across', 'A cone whose middle gets another angle.', dict(cones=[[0, 0, 0, 0, 0, 1, 8, 2, 40]]), 10, 30,
            1.5),
    stretch('ring_across', 'A ring that stands upright, pulled apart in its middle.',
            dict(rings=[[0, 0, 25, 1, 0, 0, 10, 2]]), 20, 30, 2.0, volume=ring_volume,
            pieces='OpenCascade cuts the band at one end at the seam of the ring: by hand it is two bands, above and below, '
                   'and two arms, with four ovals between them'),
    stretch('outline', 'An outline with a notch, made taller.',
            dict(outline=[[0, 0], [30, 0], [30, 10], [10, 10], [10, 25], [0, 25]], height=8), 2, 6, 2.5,
            volume=prism_volume),
    stretch('slanted', 'Along an axis that is aslant.', BAR, 10, 40, 1.5, frame=SLANTED),
    stretch('far_away', 'Ten metres from the origin.', BAR, 10, 40, 1.5, frame=FAR, no_scad=FAR_WHY),
    stretch('tiny_on_long', 'A hole of 0.5 mm in a bar of 900 mm.',
            dict(boxes=[[-2, -2, 0, 4, 4, 900]], no_cones=[[-3, 0, 450, 1, 0, 0, 0.25, 0.25, 6]]), 100, 800, 1.5,
            no_scad='the facets of the small hole change so little that the body is taken for flat'),
    refused('factor_zero', 'A factor of 0.', PLAIN, 10, 40, dict(factor=0.0), build),
    refused('factor_below_zero', 'A factor below 0.', PLAIN, 10, 40, dict(factor=-1.0), build),
    refused('heights_reversed', 'The end below the start.', PLAIN, 40, 10, dict(factor=1.5), build),
]
