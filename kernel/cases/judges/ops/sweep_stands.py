# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sweep: how the outline stands along the way, screws, closed paths, guides and parts of a path."""
from math import cos, hypot, pi, sin

from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt

from ops.sweeps.parts import BORDER, pipe, rail, ring, scad, sweep_case, through, upright

SQUARE = [0, -2, -2, 2, -2, 2, 2, -2, 2]
SMALL = [0, -1, -1, 1, -1, 1, 1, -1, 1]
BAR = [0, -1, -0.5, 3, -0.5, 3, 0.5, -1, 0.5]
UP = [1, 0, 0, 0, 0, 0, 20]
D = 50 ** 0.5
BEND = [2, 0, 0, 0, 10 - D, 0, D, 10, 0, 10]
WAVE = [3, 0, 0, 0, 0, 0, 12, 10, 6, 12, 14, 6, 24]


OTHER = 'the corrected frame of BRepOffsetAPI_MakePipeShell lies up to 0.009 mm beside the one that turns least'
CHORDS = 'OpenSCAD measures the box on chords, and its facets miss the farthest points of a twisted wall'


def ring_box(p):
    """The farthest places of the four edges of a square that turns while it goes around a circle of 10 mm."""
    low, high = [1e9] * 3, [-1e9] * 3
    for k in range(4):
        for i in range(200000):
            t = 2 * pi * i / 200000
            w = p.twist / 360 * t + pi / 4 + k * pi / 2
            x, y = 2 ** 0.5 * cos(w), 2 ** 0.5 * sin(w)
            at = [10 - (10 - x) * cos(t), y, (10 - x) * sin(t)]
            low, high = [min(a, b) for a, b in zip(low, at)], [max(a, b) for a, b in zip(high, at)]
    return low + high


def quarter(a, one, two):
    """A quarter of a circle of 10 mm from a, out of the direction one into the direction two."""
    middle = [p + 10 * v for p, v in zip(a, two)]
    half = [m + D * (u - v) for m, u, v in zip(middle, one, two)]
    return [2, *a, *half, *[p + 10 * (u + v) for p, u, v in zip(a, one, two)]]


def loop(ways):
    path, a = [], [0, 0, 0]
    for one, two in zip(ways, ways[1:] + ways[:1]):
        path.append(quarter(a, one, two))
        a = path[-1][7:]
    return path


SPACE = loop([[0, 0, 1], [1, 0, 0], [0, 1, 0], [0, 0, -1], [-1, 0, 0], [0, -1, 0]])


def across(r, pitch):
    """The plane across a screw at its start, with x away from the axis."""
    return [r, 0, 0, 0, 2 * pi * r, pitch, 1, 0, 0]


def screw_volume(area, r, pitch, turns):
    return lambda p: {'volume': area * turns * hypot(2 * pi * r, pitch)}


def screw(name, why, r, pitch, turns, outline, area=None, **rest):
    if area:
        rest['formula'] = screw_volume(area, r, pitch, turns)
    return sweep_case(name, why, [[4, r, pitch, turns]], [outline], place=across(r, pitch), stand='upright',
                      toward=(0, 0, 1), setup=upright((0, 0, 1)), **rest)


def kept(p):
    return pipe(p.path, p.rings, setup=lambda m: m.SetMode(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0))))


def grown(p):
    wide = [0] + [2 * v for v in p.rings[0][1:]]
    return through([ring(p.rings[0], p.place), ring(wide, [0, 0, 10, 0, 0, 1, 1, 0, 0])])


CASES = [
    # Screws
    screw('helix_square', 'A square wire around a screw line, one turn and a quarter.', 8, 6, 1.2, SMALL, 4,
          scad_is=lambda m: {'volume': m.volume}),
    screw('helix_round', 'A spring of round wire: its section across the wire stays a circle.', 8, 6, 2, [1, 1, 0, 0], pi),
    screw('helix_steep', 'A screw that climbs more steeply than it turns.', 5, 50, 0.7, SMALL, 4, fn=(12, 24, 48),
          scad_is=lambda m: {'volume': m.volume}),
    screw('helix_flat', 'Turns that lie closely above each other.', 10, 2.5, 1.1, SMALL, 4),
    screw('helix_blade', 'A thread: a triangle that points away from the axis.', 8, 6, 1,
          [0, 0, -2, 3, 0, 0, 2]),
    screw('helix_hole', 'A screw outline around the axis at a small radius.', 2.5, 20, 1, [2, 2, 1.4, 0.4],
          fn=(48, 96, 192), scad_is=lambda m: {'volume': m.volume}),
    # Other ways to stand
    sweep_case('upright_wave', 'A curve in space with an outline that turns around z only.',
               [[3, 0, 0, 0, 12, 0, 0, 12, 14, 8, 24, 14, 8]], [SMALL], place=[0, 0, 0, 1, 0, 0, 0, 1, 0], stand='upright',
               toward=(0, 0, 1), setup=upright((0, 0, 1)), fn=(48, 96, 192)),
    sweep_case('bent_wave', 'The outline follows the bend of a curve, as the frame after Frenet does.',
               [[3, 0, 0, 0, 0, 0, 12, 10, 4, 14, 20, 14, 10]], [SMALL], stand='bent', setup=lambda m: m.SetMode(True)),
    sweep_case('across_wave', 'A curve in space with an outline that turns as little as it can.', [WAVE], [SMALL],
               no_occt=OTHER, fn=(48, 96, 192)),
    sweep_case('kept_wave', 'The outline keeps its direction in space: every level cut is the same.', [WAVE], [SQUARE],
               stand='kept', occt=kept, formula=lambda p: {'volume': 16 * 24}),
    # Guides
    sweep_case('even_turn', 'A guide that turns by a quarter on a straight way.', [UP], [BAR], stand='even',
               guide=[[1, 4, 0, 0, 0, 4, 20]], setup=rail([[1, 4, 0, 0, 0, 4, 20]])),
    sweep_case('guide_screw', 'A screw around a straight path as the guide: the outline turns evenly.', [UP], [SMALL],
               stand='guide', guide=[[4, 5, 40, 0.5]], setup=rail([[4, 5, 40, 0.5]]), formula=lambda p: {'volume': 80}),
    sweep_case('guide_grow', 'The outline touches a guide that leads away and grows with it.', [UP], [BAR], stand='guide',
               fit='scale', guide=[[1, 3, 0, 0, 6, 0, 20]], scad_=scad([UP], [BAR], scale=2.0),
               setup=rail([[1, 3, 0, 0, 6, 0, 20]], BORDER, True),
               formula=lambda p: {'volume': 4 * 20 * (1 + 2 + 4) / 3}),
    sweep_case('guide_arc', 'A guide beside a bend, outside its plane.', [BEND], [SMALL], stand='guide',
               guide=[[2, 0, 4, 0, 10 - D, 5, D, 10, 7, 10]], setup=rail([[2, 0, 4, 0, 10 - D, 5, D, 10, 7, 10]])),
    # Closed paths
    sweep_case('closed_race', 'A race track: a closed path without corners.',
               [[1, 0, 0, 0, 0, 0, 20], [2, 0, 0, 20, 10, 0, 30, 20, 0, 20], [1, 20, 0, 20, 20, 0, 0],
                [2, 20, 0, 0, 10, 0, -10, 0, 0, 0]], [SQUARE], closed=True,
               formula=lambda p: {'volume': 16 * (40 + 20 * pi)}),
    sweep_case('closed_twist', 'A ring whose outline turns once around on the way.',
               [[2, 0, 0, 0, 10, 0, 10, 20, 0, 0], [2, 20, 0, 0, 10, 0, -10, 0, 0, 0]], [SMALL], twist=360, closed=True,
               no_occt='BRepOffsetAPI_MakePipeShell cannot turn an outline evenly around a bent path',
               formula=lambda p: {'volume': 4 * 20 * pi, 'box': ring_box(p)}, wider={'box': 6e-3}, wider_why=CHORDS),
    sweep_case('closed_quarter', 'A ring whose square comes back turned by a quarter: its walls go on into each other.',
               [[2, 0, 0, 0, 10, 0, 10, 20, 0, 0], [2, 20, 0, 0, 10, 0, -10, 0, 0, 0]], [SMALL], twist=90, closed=True, shift=0.25,
               no_occt='BRepOffsetAPI_MakePipeShell cannot turn an outline evenly around a bent path',
               formula=lambda p: {'volume': 4 * 20 * pi, 'faces': 8, 'box': ring_box(p)}, wider={'box': 6e-3},
               wider_why=CHORDS),
    sweep_case('closed_space', 'A closed path of arcs that leaves its plane and brings the outline back turned.',
               SPACE, [SMALL], closed=True,
               settled=True, no_occt='BRepOffsetAPI_MakePipeShell leaves the ends of such a path apart'),
    # Parts
    sweep_case('part_line', 'Three quarters of a line.', [UP], [SQUARE], part=(1.0, 0.75), used=[[1, 0, 0, 0, 0, 0, 15]],
               formula=lambda p: {'volume': 16 * 15}),
    sweep_case('part_arc', 'Half of a bend.', [BEND], [SQUARE], part=(1.0, 0.5),
               used=[[2, 0, 0, 0, 10 - 10 * cos(pi / 8), 0, 10 * sin(pi / 8), 10 - D, 0, D]],
               formula=lambda p: {'volume': 16 * 2.5 * pi}),
    sweep_case('part_corner', 'The part ends behind a corner.', [UP, [1, 0, 0, 20, 20, 0, 20]], [SQUARE], part=(1.0, 0.75),
               used=[[1, 0, 0, 0, 0, 0, 20], [1, 0, 0, 20, 10, 0, 20]], mode=1, formula=lambda p: {'volume': 16 * 30}),
    sweep_case('part_both', 'The outline stands in the middle of a line, and the path is used on both sides in part.',
               [[1, 0, 0, -20, 0, 0, 20]], [SQUARE], part=(0.25, 0.5), used=[[1, 0, 0, -5, 0, 0, 10]],
               begin=[0, 0, -5, 0, 0, 1, 1, 0, 0], formula=lambda p: {'volume': 16 * 15}),
    sweep_case('part_behind', 'Only the part behind the outline is used.', [[1, 0, 0, -20, 0, 0, 20]], [SQUARE],
               part=(0.5, 0.0), used=[[1, 0, 0, -10, 0, 0, 0]], begin=[0, 0, -10, 0, 0, 1, 1, 0, 0],
               formula=lambda p: {'volume': 160}),
    sweep_case('part_grow', 'The outline has its full growth at the end of the part.', [UP], [SQUARE], part=(1.0, 0.5),
               scale=2.0, used=[[1, 0, 0, 0, 0, 0, 10]], occt=grown, formula=lambda p: {'volume': 16 * 10 * 7 / 3}),
    sweep_case('part_hair', 'A thousandth of a long path.', [[1, 0, 0, 0, 0, 0, 2000]], [SQUARE], part=(1.0, 0.001),
               used=[[1, 0, 0, 0, 0, 0, 2]], formula=lambda p: {'volume': 32}),
    # Wrong input
    sweep_case('guide_short', 'A guide that ends before the path does.', [UP], [SQUARE], stand='guide',
               guide=[[1, 4, 0, 0, 4, 0, 10]], refused=True, setup=rail([[1, 4, 0, 0, 4, 0, 10]])),
]
