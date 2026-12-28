# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Pipes: a round, square or triangular section, full or hollow, along lines, arcs and curves.

A case gives the path as `ops/sweeps/parts.py` writes it, the word `section`, `size` (diameter or side), `wall` (0 for a
full pipe), `corners` (cut or round) and `part`, the share of the path that is used. The judges build the section
themselves: across the start of the path, x = Z x direction (or X on a path that starts upwards), y = direction x x.
"""
from math import cos, pi, sin, sqrt

import numpy as np

from judge import Case
from ops.sweeps.parts import CUT, ROUND, around, corners_by_hand, pipe, scad, start_of


def direction(piece):
    if piece[0] == 3:
        way = np.array(piece[4:7], dtype=float) - piece[1:4]
        return way / np.linalg.norm(way)
    return start_of(piece)


def place_of(path):
    way = direction(path[0])
    x = np.cross([0, 0, 1], way)
    x = x / np.linalg.norm(x) if np.linalg.norm(x) > 1e-6 else np.array([1.0, 0, 0])
    return [float(v) for v in (*path[0][1:4], *way, *x)]


def outline(section, size):
    if section == 'round':
        return [1, size / 2, 0, 0]
    h = size / 2
    if section == 'square':
        return [0, -h, -h, h, -h, h, h, -h, h]
    low = size / (2 * sqrt(3))
    return [0, -h, -low, h, -low, 0, 2 * low]


def rings(p):
    inner = p.size / (2 * sqrt(3)) if p.section == 'triangle' else p.size / 2
    found = [outline(p.section, p.size)]
    if p.wall:
        found.append(outline(p.section, p.size * (inner - p.wall) / inner))
    return found


def area(section, size, wall=0.0):
    of = {'round': pi / 4, 'square': 1.0, 'triangle': sqrt(3) / 4}[section]
    if not wall:
        return of * size ** 2
    inner = size - 2 * sqrt(3) * wall if section == 'triangle' else size - 2 * wall
    return of * (size ** 2 - inner ** 2)


def shortened(path, part):
    """The pieces of lines up to a share of the length of the path."""
    lengths = [float(np.linalg.norm(np.array(s[4:7]) - s[1:4])) for s in path]
    left, used = part * sum(lengths), []
    for piece, length in zip(path, lengths):
        if left <= 1e-9:
            break
        a, b = np.array(piece[1:4], dtype=float), np.array(piece[4:7], dtype=float)
        share = min(1.0, left / length)
        used.append([1, *map(float, a), *map(float, a + (b - a) * share)])
        left -= length
    return used


def case(name, why, path, section, size, *, wall=0.0, corners='cut', part=1.0, mode=0, closed=False, by_hand=False,
         refused=False, **rest):
    given = dict(path=path, section=section, size=size, wall=wall, corners=corners, part=part)

    def built(p):
        way = shortened(p.path, p.part) if p.part < 1 else p.path
        if by_hand:
            return corners_by_hand(way, rings(p), place_of(way))
        return pipe(way, rings(p), place_of(way), ROUND if p.corners == 'round' else CUT)
    if not refused and 'no_scad' not in rest:
        way = shortened(path, part) if part < 1 else path
        p = type('p', (), given)
        rest['scad'] = scad(way, rings(p), place_of(way), mode=mode, tip=2 if corners == 'round' else 1, closed=closed)
    return Case(name, why, given, occt=built, refused=refused, **rest)


UP = [1, 0, 0, 0, 0, 0, 30]
ELBOW = [[1, 0, 0, 0, 0, 0, 20], [1, 0, 0, 20, 20, 0, 20]]
S = sqrt(50)
QUARTER = [2, 0, 0, 0, 10 - S, 0, S, 10, 0, 10]
ARC = [2, 0, 0, 20, S, 0, 30 - S, 10, 0, 30]        # leaves the end of a path up along x and bends upwards
STADIUM = [[1, 0, 0, 0, 30, 0, 0], [2, 30, 0, 0, 40, 10, 0, 30, 20, 0], [1, 30, 20, 0, 0, 20, 0],
           [2, 0, 20, 0, -10, 10, 0, 0, 0, 0]]
FRAME = [[1, 0, 0, 0, 30, 0, 0], [1, 30, 0, 0, 30, 20, 0], [1, 30, 20, 0, 0, 20, 0], [1, 0, 20, 0, 0, 0, 0]]


def volume(section, size, length, wall=0.0, **more):
    return lambda p: dict(volume=area(section, size, wall) * length, **more)


CASES = [
    case('round_straight', 'A rod.', [UP], 'round', 6, formula=volume('round', 6, 30, faces=3)),
    case('round_hollow', 'A tube.', [UP], 'round', 6, wall=0.5, formula=volume('round', 6, 30, 0.5, faces=4)),
    case('square_hollow', 'A square tube along a level path: two sides are level.', [[1, 0, 0, 0, 25, 0, 0]], 'square',
         5, wall=1, formula=volume('square', 5, 25, 1, faces=10)),
    case('triangle_hollow', 'A triangular tube: the wall is as thick on all three sides.', [[1, 0, 0, 0, 25, 0, 0]],
         'triangle', 8, wall=1, formula=volume('triangle', 8, 25, 1, faces=8)),
    case('elbow_cut', 'A round pipe around a right angle, cut half way.', ELBOW, 'round', 4, mode=1,
         formula=volume('round', 4, 40)),
    case('elbow_round', 'The same with a rounded corner: a piece of a ball on the outer side.', ELBOW, 'round', 4,
         corners='round', mode=2, formula=lambda p: {'volume': area('round', 4) * 40 - (2 - pi / 2) * 16 / 3}),
    case('square_round_corner', 'A square pipe around a rounded corner: the outer quarter turns.', ELBOW, 'square', 4,
         corners='round', mode=2, formula=lambda p: {'volume': 16 * 40 - (2 - pi / 2) * 8}),
    case('triangle_cut', 'A triangle around a corner: the inner and outer side differ.', ELBOW, 'triangle', 4, mode=1,
         formula=volume('triangle', 4, 40)),
    case('triangle_round_corner', 'A hollow triangle around a rounded corner.', ELBOW, 'triangle', 6, wall=0.8,
         corners='round', mode=2),
    case('three_ways', 'Corners in two planes that stand across each other.',
         ELBOW + [[1, 20, 0, 20, 20, 15, 20]], 'square', 3, mode=1,
         formula=volume('square', 3, 55)),
    case('quarter_round', 'A round pipe along a quarter circle: a piece of a torus.', [QUARTER], 'round', 4,
         formula=volume('round', 4, 5 * pi, faces=3)),
    case('quarter_triangle_hollow', 'A hollow triangle along a quarter circle.', [QUARTER], 'triangle', 5, wall=0.6,
         formula=volume('triangle', 5, 5 * pi, 0.6)),
    case('ring_tube', 'A closed path of lines and half circles: a hollow link without ends.', STADIUM, 'round', 4, wall=0.5, closed=True,
         formula=volume('round', 4, 60 + 20 * pi, 0.5, bodies=1)),
    case('frame_square', 'A closed path of four lines: a picture frame of square tube.', FRAME, 'square', 2, wall=0.25,
         mode=1, closed=True, formula=volume('square', 2, 100, 0.25)),
    case('spline_square', 'A square along a curve of degree 3 in a plane.',
         [[3, 0, 0, 0, 0, 0, 10, 8, 0, 14, 20, 0, 24]], 'square', 3),
    case('spline_space', 'A round pipe along a curve that leaves every plane.',
         [[3, 0, 0, 0, 0, 0, 12, 10, 8, 16, 20, 2, 30]], 'round', 3),
    case('line_arc_tangent', 'A line that goes on into an arc without a corner.',
         [[1, 0, 0, -10, 0, 0, 0], QUARTER], 'square', 3, formula=volume('square', 3, 10 + 5 * pi)),
    case('line_arc_corner', 'A corner between a line and an arc.', [[1, 0, 0, 0, 0, 0, 20], ARC], 'square', 4, mode=2,
         by_hand=True),
    case('line_arc_corner_round', 'The same with a hollow round section.', [[1, 0, 0, 0, 0, 0, 20], ARC], 'round', 4,
         wall=0.5, mode=2, by_hand=True),
    case('part_of_path', 'Three quarters of an elbow.', ELBOW, 'square', 4, part=0.75, mode=1,
         formula=volume('square', 4, 30)),
    case('far_away', 'An elbow ten kilometres away.',
         [[1, 1e4, -1e4, 5e3, 1e4, -1e4, 5020], [1, 1e4, -1e4, 5020, 10020, -1e4, 5020]], 'square', 4, mode=1,
         formula=volume('square', 4, 40)),
    case('tiny_on_long', 'A capillary half a metre long with a wall of 0.05 mm.', [[1, 0, 0, 0, 500, 0, 0]],
         'round', 0.5, wall=0.05, formula=volume('round', 0.5, 500, 0.05)),
    case('tight_bend', 'An arc of radius 2 cannot carry a section of radius 3.',
         [[2, 0, 0, 0, 2 - sqrt(2), 0, sqrt(2), 2, 0, 2]], 'round', 6, refused=True),
    case('meets_itself', 'A path that crosses its first leg.',
         [[1, 0, 0, 0, 20, 0, 0], [1, 20, 0, 0, 20, 20, 0], [1, 20, 20, 0, 10, 20, 0], [1, 10, 20, 0, 10, -10, 0]],
         'square', 2, refused=True),
    case('short_piece', 'A piece shorter than the corners on both sides need.',
         [[1, 0, 0, 0, 0, 0, 20], [1, 0, 0, 20, 3, 0, 20], [1, 3, 0, 20, 3, 0, 0]], 'square', 4, refused=True),
    case('no_size', 'A pipe of no width.', [UP], 'round', 0, refused=True),
    case('wall_fills', 'A wall of half the diameter leaves no inside.', [UP], 'round', 6, wall=3.0, refused=True),
]
