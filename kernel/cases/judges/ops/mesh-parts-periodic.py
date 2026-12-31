# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Periodic: a body cut so that copies one step away fit to it without a gap and without overlapping."""
from math import asin, floor, pi, sqrt

from judge import Case
from occt import Refused, box, common, extrude, join, merged, moved, polygon, solids
from ops.mesh_parts_help import SCAD, ball, block, built, less, rod

try:
    from OCP.BOPAlgo import BOPAlgo_MakePeriodic
except ImportError:
    pass                            # the judge says itself that OpenCascade is missing

X, Y, Z = [10, 0, 0], [0, 10, 0], [0, 0, 10]


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def along(low, steps, far):
    """The corner of the cell and its three edges; those without a step reach over everything."""
    if any(dot(s, s) < 1e-4 for s in steps) or not 0 < len(steps) < 4:
        raise Refused('one, two or three steps, each longer than 0.01 mm')
    unit = lambda v: [x / sqrt(dot(v, v)) for x in v]
    all_ = [unit(s) for s in steps]
    if len(all_) == 1:
        a = all_[0]
        all_.append(unit(cross(a, [0, 0, 1] if abs(a[2]) < 0.9 else [1, 0, 0])))
    if len(all_) == 2:
        all_.append(cross(*all_))
    if abs(dot(all_[0], cross(all_[1], all_[2]))) < 1e-6:
        raise Refused('the steps lie in one plane')
    edges = [list(map(float, s)) for s in steps] + [[2 * far * x for x in v] for v in all_[len(steps):]]
    corner = [low[k] - sum(far * v[k] for v in all_[len(steps):]) for k in range(3)]
    return corner, edges


def cell(corner, edges):
    a, b, c = edges
    if all(sum(x != 0 for x in e) == 1 and max(e) > 0 for e in edges) and a[0] and b[1] and c[2]:
        return box((a[0], b[1], c[2]), corner)
    at = lambda *ways: [corner[k] + sum(w[k] for w in ways) for k in range(3)]
    return extrude(polygon([at(), at(a), at(a, b), at(b)]), c)


def shifts(rows, corner, edges, count, back):
    """All cells into which the body can reach."""
    if not back:
        return [[0, 0, 0]]
    size = dot(edges[0], cross(edges[1], edges[2]))
    across = [[x / size for x in cross(edges[(i + 1) % 3], edges[(i + 2) % 3])] for i in range(3)]
    spans = []
    for i in range(3):
        if i >= count:
            spans.append([0])
            continue
        n = sqrt(dot(across[i], across[i]))
        places = []
        for row in rows:
            for p in ([row[1:4]] if abs(row[0]) == 3 else [row[1:4], row[4:7]]):
                p = [p[k] - corner[k] for k in range(3)]
                if abs(row[0]) == 1:
                    mid = [(row[1 + k] + row[4 + k]) / 2 - corner[k] for k in range(3)]
                    half = sum(abs(row[4 + k] - row[1 + k]) / 2 * abs(across[i][k]) for k in range(3))
                    places += [dot(across[i], mid) - half, dot(across[i], mid) + half]
                else:
                    places += [dot(across[i], p) - row[7] * n, dot(across[i], p) + row[7] * n]
        first = floor(min(places) + 1e-9)
        spans.append(range(first, max(first, -floor(-max(places) + 1e-9) - 1) + 1))
    return [[i, j, k] for i in spans[0] for j in spans[1] for k in spans[2]]


def way(edges, shift):
    return [-sum(n * e[k] for n, e in zip(shift, edges)) for k in range(3)]


def made(p):
    """What sticks out comes back: the parts in all cells, moved into the first one and joined."""
    corner, edges = along(p.low, p.steps, p.far)
    whole = built(p.rows)
    if not p.back and all(sum(x != 0 for x in s) == 1 and max(s) > 0 for s in p.steps):
        return made_by_periodic(p, whole)
    room, body = cell(corner, edges), None
    for shift in shifts(p.rows, corner, edges, len(p.steps), p.back):
        part = common(moved(whole, way(edges, shift)), room)
        if solids(part):
            body = part if body is None else join(body, part)
    if body is None:
        raise Refused('nothing lies in the cell')
    return merged(body)


def made_by_periodic(p, whole):
    maker = BOPAlgo_MakePeriodic()
    maker.SetShape(whole)
    for step in p.steps:
        k = [abs(x) > 0 for x in step].index(True)
        maker.MakePeriodic(k, True, float(step[k]))
        maker.SetTrimmed(k, False, float(p.low[k]))
    maker.Perform()
    if maker.HasErrors() or not solids(maker.Shape()):
        raise Refused('OpenCascade makes nothing of it')
    return merged(maker.Shape())


CELL = '''
module cell() multmatrix([[edges[0][0], edges[1][0], edges[2][0], corner[0]], [edges[0][1], edges[1][1], edges[2][1], corner[1]],
    [edges[0][2], edges[1][2], edges[2][2], corner[2]], [0, 0, 0, 1]]) cube(1);
module all() for (s = shifts) translate(-s[0] * edges[0] - s[1] * edges[1] - s[2] * edges[2]) built(rows);
'''


def case(name, why, rows, low, steps, back=1, formula=None, far=200.0, **more):
    given = dict(rows=rows, low=low, steps=steps, back=back, far=far)
    if more.get('refused'):
        return Case(name, why, given, occt=made, **more)
    corner, edges = along(low, steps, far)
    # A block that is turned inside out by a left-handed cell stays a block
    given.update(corner=corner, edges=edges, shifts=shifts(rows, corner, edges, len(steps), back))
    if more.get('no_scad'):
        return Case(name, why, given, occt=made, formula=formula, **more)
    return Case(name, why, given, occt=made, scad=SCAD + CELL + 'intersection() { cell(); all(); }', formula=formula, **more)


def mushroom(_p):
    """A ball of radius 4 with a rod of radius 1.5 upwards from its middle, cut 1 mm beside the axis."""
    r, q, high, beside = 4, 1.5, 28, 1
    foot = sqrt(r * r - q * q)
    skin = 4 * pi * r * r - 2 * pi * r * (r - foot) + 2 * pi * q * (high - foot) + pi * q * q
    wide, round_ = sqrt(q * q - beside ** 2), r * r - beside ** 2
    strip = 2 * wide * high - wide * sqrt(round_ - wide ** 2) - round_ * asin(wide / sqrt(round_))
    cap = pi * (r - foot) ** 2 * (2 * r + foot) / 3
    return {'area': skin + 2 * (pi * round_ + strip), 'volume': 4 / 3 * pi * r ** 3 - cap + pi * q * q * (high - foot),
            'bodies': 2}


SLANTED = [[10, 0, 0], [5, 5 * sqrt(3), 0], [2, 1, 9]]
BIG = block(-13, -14, -15, 21, 24, 19)
CASES = [
    case('large_block', 'A block larger than the cell in all directions fills it, whatever comes back from 27 sides.',
         [BIG], [0, 0, 0], [X, Y, Z], formula=lambda p: {'volume': 1000, 'faces': 6, 'edges': 12}),
    case('large_block_cut_off', 'The same with everything outside cut off.', [BIG], [0, 0, 0], [X, Y, Z], back=0,
         formula=lambda p: {'volume': 1000, 'faces': 6}),
    case('ball_in_the_corner', 'A ball in the corner of the cell comes in at all eight corners.', [ball(0, 0, 0, 3)],
         [0, 0, 0], [X, Y, Z], formula=lambda p: {'volume': 36 * pi, 'bodies': 8, 'faces': 32}),
    case('ball_cut_off', 'Only its part in the cell is left.', [ball(0, 0, 0, 3)], [0, 0, 0], [X, Y, Z], back=0,
         formula=lambda p: {'volume': 4.5 * pi, 'bodies': 1, 'faces': 4}),
    case('ball_beside_the_corner', 'Eight parts of different sizes, far from the planes through the middle of the ball.',
         [ball(0.7, -1.1, 9.4, 3)], [0, 0, 0], [X, Y, Z], formula=lambda p: {
             'volume': 36 * pi, 'area': 36 * pi + 2 * pi * (3 * 9 - 0.7 ** 2 - 1.1 ** 2 - 0.6 ** 2), 'bodies': 8}),
    case('one_step', 'With one step the cell has no end sideways.', [ball(9, 3, 2, 4), rod(9, 3, 2, 9, 3, 30, 1.5)],
         [0, 0, 0], [X], formula=mushroom, no_scad='the area of its facets jumps with their number where a plane '
         'cuts beside their corners, and is 0.02 mm2 off with 192 of them'),
    case('two_steps', 'With two steps it has no end upwards: a post with a foot on the edge of its cell.',
         [block(6, 6, -2, 13, 13, 3), block(8, 8, 3, 11, 11, 30)], [0, 0, 0], [X, Y],
         formula=lambda p: {'volume': 7 * 7 * 5 + 3 * 3 * 27, 'bodies': 4}),
    case('slanted_rod', 'A slanted rod leaves at one side and comes in at the other, several times.',
         [rod(2, 3, 4, 27, 19, 9, 1)], [0, 0, 0], [X, Y, Z],
         formula=lambda p: {'volume': pi * sqrt(25 ** 2 + 16 ** 2 + 5 ** 2)}),
    case('slanted_steps', 'A large block in a cell whose steps are not square to each other.', [BIG], [1, 2, 3], SLANTED,
         formula=lambda p: {'volume': 450 * sqrt(3), 'faces': 6}),
    case('slanted_steps_ball', 'A ball in the corner of a slanted cell: eight wedges of different angles.',
         [ball(1, 2, 3, 3.5)], [1, 2, 3], SLANTED, formula=lambda p: {'volume': 4 / 3 * pi * 3.5 ** 3, 'bodies': 8}),
    case('slanted_steps_cut_off', 'The same ball cut off in the slanted cell.', [ball(3, 4, 5, 3.5)], [1, 2, 3], SLANTED,
         back=0),
    case('hexagonal', 'Two steps with 60 degrees between them: rings that overlap make a sheet with staggered holes.',
         [rod(0, 0, 0, 0, 0, 2, 6), less(rod(0, 0, -1, 0, 0, 3, 3))], [-7.5, -2.5 * sqrt(3), 0], SLANTED[:2],
         formula=lambda p: {'volume': 100 * sqrt(3) - 18 * pi, 'area': 100 * sqrt(3) - 18 * pi + 12 * pi + 80}),
    case('fits', 'A body inside of its cell stays as it is.', [block(1, 1, 1, 4, 5, 6), ball(4, 5, 6, 2)], [0, 0, 0],
         [X, Y, Z]),
    case('fits_exactly', 'A body as large as the cell touches all sides and is not divided.',
         [block(0, 0, 0, 10, 10, 10), less(ball(5, 5, 5, 4))], [0, 0, 0], [X, Y, Z],
         formula=lambda p: {'volume': 1000 - 256 / 3 * pi, 'cavities': 1}),
    case('copies_overlap', 'Copies of the body would overlap in a lens, which counts once.', [ball(1, 0, 0, 3)], [0, 0, 0],
         [[4, 0, 0]], formula=lambda p: {'volume': 36 * pi - pi * 16 * 4 / 12}),
    case('other_outlines', 'What the two sides have in common is only a part of each.',
         [block(0, 0, 0, 5, 6, 4), block(4, 2, 0, 10, 9, 4)], [0, 0, 0], [X]),
    case('tiny_overhang', 'Only 0.02 mm stick out and come back as a thin plate at the other side.',
         [block(3, 1, 1, 10.02, 8, 8)], [0, 0, 0], [X, Y, Z], formula=lambda p: {'volume': 7.02 * 49, 'bodies': 2}),
    case('far_from_the_origin', 'The cell stands 4 m from the origin.',
         [block(4003, 4001, 1, 4014, 4008, 8)], [4000, 4000, 0], [X, Y, Z], formula=lambda p: {'volume': 10 * 49}),
    case('steps_in_one_plane', 'Three steps in one plane have no cell.', [BIG], [0, 0, 0], [X, Y, [10, 10, 0]],
         refused=True),
    case('no_step', 'A step without a length.', [BIG], [0, 0, 0], [X, [0, 0, 0]], refused=True),
    case('beside_the_cell', 'Nothing of the body lies in the cell when the rest is cut off.', [ball(50, 0, 0, 3)],
         [0, 0, 0], [X, Y, Z], back=0, refused=True),
]
