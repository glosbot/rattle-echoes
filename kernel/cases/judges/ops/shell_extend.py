# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Extend: a sheet goes on beyond some of its free edges.

`kind` and `faces` say which faces of a solid the sheet is, as in shell_offset.py. `edges` holds a place on each edge that
goes on by `by`, measured on the new part. `straight` is 1 when it leaves the surface and goes straight on.
"""
from math import cos, degrees, pi, sin

from judge import Case
from occt import extrude, join, line, polygon, revolve
from ops.shell import SIZE, bow
from ops.shell_offset import AREA, BESIDE, WAVE, arc, long


def quarter(p):
    """A quarter of a pipe that goes on by `by` over its end on top."""
    turn = 90 + (0 if p.straight else degrees(p.by / p.r))
    parts = [arc(p.r, [0, 0, 0], 0, turn)]
    if p.straight:
        parts.append(line([0, p.r], [-p.by, p.r]))
    return join(*(extrude(part, p.h) for part in parts)) if len(parts) > 1 else extrude(parts[0], p.h)


def funnel(p):
    """The side of a cone, longer at its wide end."""
    slope = ((p.top - p.r) ** 2 + p.h ** 2) ** 0.5
    far = 1 + p.by / slope
    return revolve(line([p.r, 0, 0], [p.r + (p.top - p.r) * far, 0, p.h * far]))


def bowl(p):
    """Half a ball that goes on by `by` over its rim: on the ball, or as a cylinder that touches it there."""
    if not p.straight:
        return revolve(arc(p.r, [0, 0, 0], -90, degrees(p.by / p.r), (0, -1, 0)))
    return join(revolve(arc(p.r, [0, 0, 0], -90, 0, (0, -1, 0))), revolve(line([p.r, 0, 0], [p.r, 0, p.by])))


def straight_wave(p):
    """A bow that goes on in the direction of its end."""
    (a, b), (c, d) = p.bow[2], p.bow[3]
    long_ = ((c - a) ** 2 + (d - b) ** 2) ** 0.5
    end = [c + (c - a) * p.by / long_, d + (d - b) * p.by / long_]
    return join(extrude(bow(p.bow), p.h), extrude(line(p.bow[3], end), p.h))


ONE = dict(kind='box', size=SIZE, faces=[[0, 0, 20]])

CASES = [
    Case('one_side', 'A rectangle becomes longer at one of its edges.', dict(**ONE, edges=[[20, 0, 20]], by=5, straight=0),
         occt=lambda p: polygon([[-20, -15, 20], [25, -15, 20], [25, 15, 20], [-20, 15, 20]]),
         scad='cube([size[0] + by, size[1], 1]);', formula=lambda p: {'area': 45 * 30, 'faces': 1, 'edges': 4}, **AREA),
    Case('two_sides', 'Two edges that meet: the corner between them is filled.',
         dict(**ONE, edges=[[20, 0, 20], [0, -15, 20]], by=5, straight=0),
         occt=lambda p: polygon([[-20, -20, 20], [25, -20, 20], [25, 15, 20], [-20, 15, 20]]),
         scad='cube([size[0] + by, size[1] + by, 1]);',
         formula=lambda p: {'area': 45 * 35, 'faces': 1, 'edges': 4}, **AREA),
    Case('pipe_around', 'A quarter of a pipe goes on around its axis.',
         dict(kind='quarter', r=16, h=20, faces=[[16 * cos(0.7), 16 * sin(0.7), 10]], edges=[[0, 16, 10]], by=8, straight=0),
         occt=quarter, no_scad='its angle is no whole number of facets',
         formula=lambda p: {'area': (8 * pi + 8) * 20, 'faces': 1, 'edges': 4}),
    Case('pipe_straight', 'A quarter of a pipe goes straight on, and touches the flat part.',
         dict(kind='quarter', r=16, h=20, faces=[[16 * cos(0.7), 16 * sin(0.7), 10]], edges=[[0, 16, 10]], by=8, straight=1),
         occt=quarter, scad='linear_extrude(h) { intersection() { difference() { circle(r + 0.5); circle(r - 0.5); } '
                            'square(99); } translate([-by, r - 0.5]) square([by, 1]); }',
         formula=lambda p: {'area': (8 * pi + 8) * 20, 'faces': 2}, **AREA),
    Case('funnel', 'The side of a cone goes on at its wide end.',
         dict(kind='cone', r=6, top=12, h=8, faces=[[9, 0, 4]], edges=[[12, 0, 8]], by=5, straight=0), occt=funnel,
         scad='s = [top - r, h]; w = s / norm(s); n = [w[1], -w[0]] / 2; a = [r, 0]; b = a + s + by * w; '
              'rotate_extrude() polygon([a - n, a + n, b + n, b - n]);',
         formula=lambda p: {'area': pi * (6 + 15) * 15, 'faces': 1, 'edges': 2}, **AREA),
    Case('ball', 'Half a ball goes on over its rim, on the ball.',
         dict(kind='bowl', r=12, faces=[[0, 0, -12]], edges=[[12, 0, 0]], by=4, straight=0), occt=bowl,
         no_scad='facets around a ball give no thickness that stands for an area',
         formula=lambda p: {'area': 2 * pi * 144 * (1 + sin(1 / 3)), 'faces': 1, 'edges': 1}),
    Case('ball_straight', 'Half a ball goes on as the cylinder that touches it.',
         dict(kind='bowl', r=12, faces=[[0, 0, -12]], edges=[[12, 0, 0]], by=4, straight=1), occt=bowl,
         no_scad='facets around a ball give no thickness that stands for an area',
         formula=lambda p: {'area': 2 * pi * 144 + 2 * pi * 12 * 4, 'faces': 2}),
    Case('wave_up', 'A side that hangs in a bow becomes higher.',
         dict(kind='wave', bow=WAVE, h=20, faces=[[19.25, 25, 10]], edges=[[19.25, 25, 20]], by=6, straight=0),
         occt=lambda p: extrude(bow(p.bow), p.h + p.by),
         scad=BESIDE + 'linear_extrude(h + by) polygon(concat([for (i = [0 : $fn]) at(i / $fn, 0.5)], '
                       '[for (i = [$fn : -1 : 0]) at(i / $fn, -0.5)]));',
         formula=lambda p: {'area': long(p.bow, 0) * 26, 'faces': 1, 'edges': 4}, **AREA),
    Case('wave_straight', 'It goes straight on at the end of the bow.',
         dict(kind='wave', bow=WAVE, h=20, faces=[[19.25, 25, 10]], edges=[[40, 26, 10]], by=6, straight=1),
         occt=straight_wave,
         scad=BESIDE + 'd = bow[3] - bow[2]; w = by * d / norm(d); '
                       'linear_extrude(h) polygon(concat([for (i = [0 : $fn]) at(i / $fn, 0.5)], '
                       '[at(1, 0.5) + w, at(1, -0.5) + w], [for (i = [$fn : -1 : 0]) at(i / $fn, -0.5)]));',
         formula=lambda p: {'area': (long(p.bow, 0) + 6) * 20, 'faces': 2}, **AREA),
]
