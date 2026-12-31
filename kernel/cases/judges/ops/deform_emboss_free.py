# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Emboss on a free face: outlines and reliefs raised from and sunk into spline faces, along their geodesics.

`base`, `size` and `at` say the body: `hill` is a cubic in the plane x, z drawn out along y (size: its four points,
the height of the bottom, half the width), `vase` a cubic (r, z) turned around z, `saddle` straight lines between two
cubics in the planes y = 0 and y = length (size: both, the bottom, the length). `seat` is the point of the face where
the origin of the stamp lands, `dir` where its x leads. `areas`, `height`, `slope` (degrees) and `relief` say the
stamp, see `ops/deform_wrap_help`.

OpenCascade: spline faces through the mapped places. OpenSCAD: polyhedra of the mapped grid. A hill is developable, so
a rectangle along it has a volume by hand.
"""
import math

import numpy as np

from ops.deform_wrap_help import bezier, disc, emboss_case, on_surface, rect

HILL = [-20.0, 6.0, -7.0, 16.0, 7.0, 8.0, 20.0, 10.0, 0.0, 12.0]
VASE = [10.0, 0.0, 18.0, 8.0, 6.0, 16.0, 12.0, 24.0]
SADDLE = [-18.0, 10.0, -6.0, 14.0, 6.0, 14.0, 18.0, 10.0, -18.0, 10.0, -6.0, 6.0, 6.0, 8.0, 18.0, 12.0, 0.0, 30.0]


def seat(base, size, u, v=0.0, **more):
    return dict(base=base, size=size, seat=on_surface(base, size, [0, 0, 0], u=u, v=v), **more)


ON_HILL = seat('hill', HILL, 0.5, 0.5, dir=[1.0, 0.0, 0.0])
ON_VASE = seat('vase', VASE, 0.5, math.pi / 2, dir=[-1.0, 0.0, 0.0])
ON_SADDLE = seat('saddle', SADDLE, 0.5, 0.5, dir=[1.0, 0.0, 0.0])


def given(base, areas, height, **more):
    return dict(base, areas=areas, height=height, **more)


def turning(p):
    """A rectangle x0..x1, y0..y1 along a drawn-out curve: the flat area times h, and h^2/2 times the width along y
    times the
    angle by which the tangent turns under it."""
    net = np.array(p.size[:8]).reshape(4, 2)
    t = np.linspace(0, 1, 400001)
    slope = bezier(net, t)[1]
    speed = np.hypot(slope[:, 0], slope[:, 1])
    arc = np.r_[0, np.cumsum((speed[1:] + speed[:-1]) / 2 * np.diff(t))]
    angle = np.arctan2(slope[:, 1], slope[:, 0])
    points = np.array(p.areas[0][2:]).reshape(-1, 2)
    (x0, y0), (x1, y1) = points.min(axis=0), points.max(axis=0)
    middle = np.interp(0.5, t, arc)
    turned = np.interp(middle + x0, arc, angle) - np.interp(middle + x1, arc, angle)
    h, sign = p.height, -1 if p.relief == 'cut' else 1
    return sign * (x1 - x0) * (y1 - y0) * h + h * h / 2 * (y1 - y0) * turned


def drawn_out(p):
    net = np.array(p.size[:8]).reshape(4, 2)
    t = np.linspace(0, 1, 2001)
    at, slope, _ = bezier(net, t)
    bottom, width = p.size[8], 2 * p.size[9]
    area = (at[:, 1] - bottom) * slope[:, 0]
    area = float(np.sum((area[:-2:2] + 4 * area[1:-1:2] + area[2::2])) / 6 * 2 * (t[1] - t[0]))
    return {'volume': area * width + turning(p), 'bodies': 1}


def case(name, why, params, **more):
    return emboss_case(name, why, params, **more)


L = [0, 0, -6, -5, 6, -5, 6, -1, -2, -1, -2, 5, -6, 5]

CASES = [
    case('hill_raised', 'A rectangle up a hill that bends both ways under it.', given(ON_HILL, [rect(-9, -5, 9, 5)],
        1.5),
         formula=drawn_out, n1=16),
    case('hill_sunk', 'The same sunk.', given(ON_HILL, [rect(-9, -5, 9, 5)], 1.5, relief='cut'), formula=drawn_out),
    case('hill_disc', 'A disc on a face of one bend.', given(ON_HILL, [disc(1, 0, 6)], 1.0)),
    case('hill_leaning_hole', 'A frame with leaning walls on the hill.',
         given(ON_HILL, [rect(-8, -7, 8, 7), rect(-3, -3, 3, 3, 1)], 1.2, slope=12)),
    case('hill_near_the_border', 'The stamp ends 0.1 mm inside the side of the face.',
         given(ON_HILL, [rect(-6, -11.9, 6, 11.9)], 1.0), formula=drawn_out),
    case('vase_raised', 'A rectangle on a turned cubic, where the face curves both ways.',
         given(ON_VASE, [rect(-6, -5, 6, 5)], 1.0)),
    case('vase_sunk_disc', 'A disc sunk into the belly of the vase.',
         dict(given(seat('vase', VASE, 0.5, math.pi / 2, dir=[-1.0, 0.0, 0.0]), [disc(0, 0, 4)], 1.0), relief='cut')),
    case('vase_turned_l', 'An L turned by 35 degrees on the vase.',
         dict(given(ON_VASE, [L], 0.8), dir=[-math.cos(0.6109), 0.0, math.sin(0.6109)]), n1=14),
    case('saddle_raised', 'A rectangle on a twisted ruled face, which curves like a saddle.',
         given(ON_SADDLE, [rect(-9, -8, 9, 8)], 1.5)),
    case('saddle_sunk_leaning', 'A disc with leaning walls sunk into the saddle.',
         given(ON_SADDLE, [disc(-2, 1, 7)], 1.5, slope=20, relief='cut')),
    case('saddle_several', 'Three areas at once on the saddle.',
         given(ON_SADDLE, [rect(-12, -10, -5, -3), disc(6, 6, 4), [0, 0, 2, -10, 10, -10, 6, -3]], 1.0)),
    case('saddle_frustum', 'A relief of revolution laid on the saddle.', dict(ON_SADDLE, frustum=[1, 0, 6, 3, 2])),
    case('saddle_far', 'Ten metres from the origin.',
         dict(given(ON_SADDLE, [rect(-6, -5, 6, 5)], 1.0), at=[10000, -8000, 6000],
              seat=on_surface('saddle', SADDLE, [10000, -8000, 6000], u=0.5, v=0.5)),
         no_scad='OpenSCAD moves corners to a grid and writes them with 24 bits, which leaves too little there'),
    case('tiny_on_the_hill', 'A stamp of 0.4 mm on a face of 40 mm.', given(ON_HILL, [rect(-0.2, -0.2, 0.2, 0.2)], 0.2),
         formula=drawn_out),

    case('over_the_border', 'The stamp reaches over the side of the face.', given(ON_HILL, [rect(-5, 4, 5, 16)], 1.0),
         refused=True),
    case('over_a_hole', 'A bore lies wholly inside the stamp.',
         dict(given(ON_HILL, [rect(-7, -7, 7, 7)], 1.0), drill=[[2, 2, -1, 0, 0, 1, 1.5, 30]]), refused=True),
    case('height_zero', 'Nothing to raise.', given(ON_HILL, [rect(-4, -4, 4, 4)], 0.0), refused=True),
    case('beyond_the_end', 'The stamp is longer than the face: it reaches beyond the end of its surface.',
         given(ON_SADDLE, [rect(-30, -5, 30, 5)], 1.0), refused=True),
]
