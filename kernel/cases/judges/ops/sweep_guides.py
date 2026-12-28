# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sweep: outlines that follow one or two other curves and are stretched or grow on the way."""
from math import pi

from ops.sweeps.parts import BORDER, pipe, rail, ring, sweep_case, through

UP = [1, 0, 0, 0, 0, 0, 20]
BAR = [0, 0, -1, 4, -1, 4, 1, 0, 1]
MID = [0, -4, -1, 4, -1, 4, 1, -4, 1]
OUT = [[1, 4, 0, 0, 10, 0, 20]]
BOW = [[3, 4, 0, 0, 10, 0, 5, 12, 0, 12, 6, 0, 20]]
SKEW = [[3, 4, 0, 0, 6, 3, 5, 8, 6, 12, 5, 6, 20]]
D = 50 ** 0.5
BEND = [2, 0, 0, 0, 10 - D, 0, D, 10, 0, 10]
ONLY_EVEN = 'BRepOffsetAPI_MakePipeShell only lets an outline grow evenly'
SHARE = 'with a guide that is not straight BRepOffsetAPI_MakePipeShell scales by a rule of its own, not by equal shares of the lengths'
PLANE = 'a guide that is met in the plane across the path makes BRepOffsetAPI_MakePipeShell fail when the outline grows'
ONE = 'BRepOffsetAPI_MakePipeShell takes one guide'


def ends(*pairs):
    """A straight body between two outlines."""
    return lambda p: through([ring(outline, place) for outline, place in pairs])


def floor(z):
    return [0, 0, z, 0, 0, 1, 1, 0, 0]


def bow(power):
    """The integral of the distance of BOW to the power, along the path."""
    n, total = 4000, 0
    for i in range(n + 1):
        t = i / n
        s = 1 - t
        x = 4 * s ** 3 + 30 * s * s * t + 36 * s * t * t + 6 * t ** 3
        z = 3 * (5 * s * s + 2 * 7 * s * t + 8 * t * t)
        total += x ** power * z * (1 if i in (0, n) else 4 if i % 2 else 2)
    return total / 3 / n


CASES = [
    sweep_case('guide_stretch', 'A straight guide that leads away: only the side towards it gets longer.', [UP], [BAR],
               stand='guide', fit='stretch', flat=True, guide=OUT, occt=ends((BAR, floor(0)), ([0, 0, -1, 10, -1, 10, 1, 0, 1], floor(20))),
               formula=lambda p: {'volume': 2 * 7 * 20}),
    sweep_case('guide_stretch_bow', 'A bent guide in one plane: the wall under it has its shape.', [UP], [BAR], stand='guide',
               fit='stretch', guide=BOW, no_occt=ONLY_EVEN, formula=lambda p: {'volume': 2 * bow(1)}),
    sweep_case('guide_scale_bow', 'The same guide, and the outline grows evenly.', [UP], [BAR], stand='guide', fit='scale',
               guide=BOW, no_occt=PLANE, formula=lambda p: {'volume': 8 * bow(2) / 16}),
    sweep_case('guide_stretch_skew', 'A guide that also goes around the path.', [UP], [BAR], stand='guide', fit='stretch',
               guide=SKEW, no_occt=ONLY_EVEN),
    sweep_case('guide_scale_skew', 'The same, growing evenly.', [UP], [BAR], stand='guide', fit='scale', guide=SKEW,
               no_occt=PLANE),
    sweep_case('guide_even_bow', 'The bent guide with equal shares of both lengths.', [UP], [BAR], stand='even', fit='scale',
               guide=BOW, no_occt=SHARE),
    sweep_case('guide_even_skew', 'The one around the path with equal shares.', [UP], [BAR], stand='even', fit='scale',
               guide=SKEW, no_occt=SHARE),
    sweep_case('guide_turn_skew', 'The same, only turning.', [UP], [BAR], stand='guide', guide=SKEW, setup=rail(SKEW)),
    sweep_case('guide_shrink', 'A guide that comes nearer until a quarter is left.', [UP], [BAR], stand='guide', fit='scale',
               guide=[[1, 4, 0, 0, 1, 0, 20]],
               occt=ends((BAR, floor(0)), ([0, 0, -0.25, 1, -0.25, 1, 0.25, 0, 0.25], floor(20))), flat=True,
               formula=lambda p: {'volume': 8 * 20 * (1 + 0.25 + 0.0625) / 3}),
    sweep_case('guide_bend', 'A bent path with a guide in its plane at a distance that grows.', [BEND], [[0, -4, -1, 0, -1, 0, 1, -4, 1]],
               stand='guide', fit='stretch', guide=[[3, -4, 0, 0, -4, 0, 8, 0, 0, 16, 10, 0, 16]], no_occt=ONLY_EVEN),
    sweep_case('guide_hole', 'An outline with a hole grows as a whole.', [UP], [BAR, [1, 0.5, 2, 0]], stand='guide', fit='scale',
               guide=OUT, no_occt='the ring of the hole does not touch the guide by itself',
               formula=lambda p: {'volume': (8 - pi / 4) * 20 * (1 + 2.5 + 6.25) / 3}, fn=(48, 96, 192)),
    sweep_case('guide_even_scale', 'The point at the same share of both lengths counts.', [UP], [BAR], stand='even', fit='scale',
               guide=[[1, 4, 0, 0, 10, 0, 40]], no_occt='with equal shares BRepOffsetAPI_MakePipeShell does not let the outline touch the guide',
               formula=lambda p: {'volume': 8 * 20 * (1 + 2.5 + 6.25) / 3}),
    sweep_case('guides_stretch', 'Two guides that part: the outline reaches from one to the other.', [UP], [MID], stand='guides',
               fit='stretch', flat=True, guide=[[1, -4, 0, 0, -4, 0, 20], [1, 4, 0, 0, 10, 0, 20]],
               occt=ends((MID, floor(0)), ([0, -4, -1, 10, -1, 10, 1, -4, 1], floor(20))),
               formula=lambda p: {'volume': 2 * 11 * 20}),
    sweep_case('guides_scale', 'The same, growing evenly: its middle leaves the path.', [UP], [MID], stand='guides', fit='scale',
               flat=True, guide=[[1, -4, 0, 0, -4, 0, 20], [1, 4, 0, 0, 12, 0, 20]],
               occt=ends((MID, floor(0)), ([0, -4, -2, 12, -2, 12, 2, -4, 2], floor(20))),
               formula=lambda p: {'volume': 16 * 20 * (1 + 2 + 4) / 3}),
    sweep_case('guides_skew', 'Two bent guides that also go around the path.', [UP], [MID], stand='guides', fit='stretch',
               guide=[[3, -4, 0, 0, -6, 0, 6, -5, -4, 12, -5, -4, 20], SKEW[0]], no_occt=ONE),
    sweep_case('guides_parallel', 'Two guides along the path change nothing.', [UP], [MID], stand='guides', fit='scale',
               guide=[[1, -4, 0, 0, -4, 0, 20], [1, 4, 0, 0, 4, 0, 20]], setup=None, formula=lambda p: {'volume': 320, 'faces': 6}),
    sweep_case('guide_far', 'A guide that ends before the path does.', [BEND], [BAR], stand='guide',
               guide=[[1, 4, 0, 0, 4, 0, 1]], refused=True, setup=rail([[1, 4, 0, 0, 4, 0, 1]])),
]
