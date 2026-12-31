# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Exact bodies turned back into cages. Each case begins with a net; our side makes its smooth body, takes only the body,
turns it into a cage and that cage into a body again. This has to be the surface of the first net, which the judges build
from the net alone.
"""
from judge import Case
from ops.forms import BLOCK, TIPS, TOP, WAVE, block, cage, given, hollow, refused, star, torus, two
from ops.forms_help import EVER, NONE, case

ALL = [[a, a | 1 << k, EVER] for a in range(8) for k in range(3) if not a >> k & 1]


def back(name, why, points, faces, edges=NONE, corners=NONE, angle=30.0, **more):
    """`angle`: edges of the body become sharp above it."""
    return case(name, why, dict(given(points, faces, edges, corners), steps=1, angle=angle), cage, **more)


def rejected(name, why, steps, angle):
    return Case(name, why, dict(given(block(9, 9, 9), BLOCK), steps=steps, angle=float(angle)), occt=refused, refused=True)


CASES = [
    back('block', 'The smooth body of a block with six faces.', block(30, 20, 12), BLOCK, fn=(16, 32, 64)),
    back('sharp_top', 'Four sharp edges are found by the angle of the faces beside them.', block(30, 20, 12), BLOCK,
         [[*e, EVER] for e in TOP]),
    back('sharp_box', 'All edges sharp: the box itself.', block(30, 20, 12), BLOCK, ALL,
         formula=lambda p: {'volume': 7200, 'area': 2400, 'faces': 6, 'edges': 12}),
    back('ring', 'A ring without special points.', *torus(8, 6, 30, 10)),
    back('thin_ring', 'A ring with a tube of a fiftieth of its radius.', *torus(6, 4, 50, 1)),
    back('star', 'Points with five faces.', *star(5)),
    back('hollow', 'A body with a cavity: two skins.', *hollow()),
    back('two', 'Two parts that lie beside each other.', *two()),
    back('open_wave', 'An open sheet whose rim is round at its corners.', *WAVE, open_=True),
    back('open_wave_tips', 'The same sheet with sharp corners.', *WAVE, corners=TIPS, open_=True),
    back('small', 'A block of 3 mm.', block(3, 2, 1.2), BLOCK, fn=(16, 32, 64)),
    back('far', 'A block a metre from the origin.', block(30, 20, 12, (1e3, -1e3, 5e2)), BLOCK, fn=(16, 32, 64)),
    rejected('no_steps', 'No step on a side.', 0, 30),
    rejected('no_angle', 'Sharp above an angle of 0.', 1, 0),
    rejected('angle_too_large', 'Sharp above 200 degrees.', 1, 200),
]
