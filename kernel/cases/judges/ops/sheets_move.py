# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Move: a surface body moved, turned, mirrored, scaled and repeated, then measured like a solid.

The steps of `moves` are rows: 0 = move by x y z; 1 = turn about the axis (point, direction) by degrees; 2 = mirror at
the plane (point, normal); 3 = scale about a point by a factor. `row` lists up to two rows of a pattern (direction, count,
spacing, symmetric), `around` a pattern about an axis (point, direction, count, degrees, symmetric). The first word 0
stands for none. `looks` names points of the result and where the front of the sheet looks there: the side that looked
along n before looks along the moved n afterwards. OpenCascade has a rule of its own for the sides of a lone sheet, so
it is not asked about that; our test is.
"""
from math import cos, pi, radians, sin, sqrt

import numpy as np

import occt
from judge import Case
from ops.sheets_help import holed, pairs, scad_parts, sheet, side_of_tube
from OCP.gp import gp_Pnt, gp_Trsf


def whole(kind, s):
    if kind == 'holed':
        x, y, a, b, r = s
        return holed(0, 0, x, y, a, b, r, 0)
    if kind == 'outline':
        return occt.polygon(pairs(s))
    if kind == 'tube_part':
        return side_of_tube(s[0], 0, s[1], 0, s[2])
    return sheet(kind, s)


def matrix(step):
    """The same move as a matrix of numpy."""
    code, m = step[0], np.identity(4)
    if code == 0:
        m[:3, 3] = step[1:4]
        return m
    o = np.array(step[1:4], dtype=float)
    if code == 1:
        d = np.array(step[4:7], dtype=float)
        d /= np.linalg.norm(d)
        a = radians(step[7])
        k = np.array([[0, -d[2], d[1]], [d[2], 0, -d[0]], [-d[1], d[0], 0]])
        linear = np.identity(3) + sin(a) * k + (1 - cos(a)) * k @ k
    elif code == 2:
        n = np.array(step[4:7], dtype=float)
        n /= np.linalg.norm(n)
        linear = np.identity(3) - 2 * np.outer(n, n)
    else:
        linear = step[4] * np.identity(3)
    m[:3, :3], m[:3, 3] = linear, o - linear @ o
    return m


def occt_step(shape, step):
    code = step[0]
    if code == 0:
        return occt.moved(shape, step[1:4])
    if code == 1:
        return occt.turned(shape, step[7], step[4:7], step[1:4])
    if code == 2:
        return occt.mirrored(shape, step[4:7], step[1:4])
    change = gp_Trsf()
    change.SetScale(gp_Pnt(*map(float, step[1:4])), float(step[4]))
    return occt.placed(shape, change)


def copies(row, around):
    """Where the copies stand, as matrices, by the rules of a pattern and not by our code."""
    result = [np.identity(4)]
    for r in row:
        if len(r) == 1:
            continue
        d = np.array(r[:3], dtype=float)
        d /= np.linalg.norm(d)
        count, spacing, symmetric = r[3:]
        first = -(count // 2) if symmetric else 0
        offsets = [matrix([0, *(d * spacing * (first + k))]) for k in range(count)]
        result = [o @ m for m in result for o in offsets]
    for r in around:
        if len(r) == 1:
            continue
        count, total, symmetric = r[6:]
        full = abs(abs(total) - 360) < 1e-9
        share = count if full else max(count - 1, 1)
        first = -(count // 2) if symmetric and not full else 0
        turns = [matrix([1, *r[:6], total * (first + k) / share]) for k in range(count)]
        result = [t @ m for m in result for t in turns]
    return result


def steps_of(moves):
    return [m for m in moves if len(m) > 1]


def together(moves):
    total = np.identity(4)
    for step in steps_of(moves):
        total = matrix(step) @ total
    return total


def built(p):
    shape = whole(p.sheet, p.s)
    for step in steps_of(p.moves):
        shape = occt_step(shape, step)
    out = []
    for c in copies(p.row, p.around):
        change = gp_Trsf()
        change.SetValues(*map(float, c[:3].ravel()))
        out.append(occt.placed(shape, change))
    return out[0] if len(out) == 1 else occt.compound(out)


def scad_step(step, text):
    code = step[0]
    if code == 0:
        return f'translate({step[1:4]}) {text}'
    o, back = step[1:4], [-x for x in step[1:4]]
    if code == 1:
        word = f'rotate(a = {step[7]!r}, v = {step[4:7]})'
    elif code == 2:
        word = f'mirror({step[4:7]})'
    else:
        word = f'scale({[step[4]] * 3})'
    return f'translate({o}) {word} translate({back}) {text}'


def scad_moved(kind, s, moves, row, around, apart):
    """OpenSCAD moves the solids itself. A face of its answer is taken back through each move and asked whether it is
    the sheet's there. The faces of a sheet of several stand `apart` millimetres away from each other meanwhile."""
    parts = scad_parts(kind, s)
    at = copies(row, around)
    shift = apart if len(parts) > 1 else 0
    box = np.array(occt.measure(whole(kind, s))['box']).reshape(2, 3)
    texts = []
    for c in at:
        for j, (text, _) in enumerate(parts):
            for step in steps_of(moves):
                text = scad_step(step, text)
            texts.append(f'translate([{shift * j}, 0, 0]) multmatrix({c.tolist()}) {{ {text} }}')
    places = [c @ together(moves) for c in at]

    def own(loops):
        """The corners of a face and its normal, if it is one of the sheet's."""
        for j, (_, on_face) in enumerate(parts):
            there = [loop - (shift * j, 0, 0) for loop in loops]
            pieces = np.concatenate([np.stack([np.broadcast_to(there[0][0], a.shape), a, np.roll(a, -1, axis=0)],
                                              axis=1) for a in there])
            turns = np.cross(pieces[:, 1] - pieces[:, 0], pieces[:, 2] - pieces[:, 0]) / 2
            size = np.linalg.norm(turns.sum(axis=0))
            if size == 0:
                return None
            n = turns.sum(axis=0) / size
            for place in places:
                linear = place[:3, :3]
                local = (np.concatenate(there) - place[:3, 3]) @ np.linalg.inv(linear).T
                # Its files and its grid round turned corners more coarsely than the questions below allow
                local = np.where(np.abs(local) < 5e-5, 0.0, local)
                if (local < box[0] - 1e-3).any() or (local > box[1] + 1e-3).any():
                    continue
                normal = linear.T @ n
                normal /= np.linalg.norm(normal)
                if on_face(local, np.broadcast_to(normal, local.shape)).all():
                    return pieces, turns @ n
        return None

    def measure(m):
        total, first = 0.0, np.zeros(3)
        for loops in m.mesh.faces:
            found = own(loops)
            if found:
                pieces, share = found
                total += share.sum()
                first += (share[:, None] * pieces.mean(axis=1)).sum(axis=0)
        return {'area': total, 'centre': first / total if total else first}
    return '\n'.join(texts), measure


NONE = [0]


def case(name, why, kind, s, area, middle, looks, moves=(NONE,), row=(NONE,), around=(NONE,), apart=1024, **more):
    """`area`, `middle` and `looks` are those of the sheet before it is moved."""
    moves, row, around = list(moves), list(row), list(around)
    at = [c @ together(moves) for c in copies(row, around)]
    seen = []
    for place in at:
        linear = place[:3, :3]
        for x, y, z, a, b, c in looks:
            n = np.linalg.inv(linear).T @ (a, b, c)
            p = linear @ (x, y, z) + place[:3, 3]
            seen.append([round(float(v), 9) + 0.0 for v in (*p, *(n / np.linalg.norm(n)))])
    size = abs(np.linalg.det(at[0][:3, :3])) ** (2 / 3)
    centre = np.mean([place[:3, :3] @ middle + place[:3, 3] for place in at], axis=0)
    given = dict(sheet=kind, s=s, moves=moves, row=row, around=around, looks=seen)
    if 'no_scad' not in more:
        more['scad'], more['scad_is'] = scad_moved(kind, s, moves, row, around, apart)
    return Case(name, why, given, occt=built,
                formula=lambda p: {'area': area * size * len(at), 'centre': centre.tolist()}, **more)


PLATE = ('plate', [-10, -8, 10, 8], 320, (0, 0, 0), [(1, 2, 0, 0, 0, 1)])
# An L, which is no mirror image of itself
ELL = ('outline', [0, 0, 12, 0, 12, 4, 4, 4, 4, 10, 0, 10], 72, (14 / 3, 11 / 3, 0), [(1, 1, 0, 0, 0, 1)])
HOLED = ('holed', [20, 12, 5, 4, 2], 240 - 4 * pi,
         ((2400 - 20 * pi) / (240 - 4 * pi), (1440 - 16 * pi) / (240 - 4 * pi), 0), [(12, 8, 0, 0, 0, 1)])
DISC = ('disc', [6], 36 * pi, (0, 0, 0), [(1, 2, 0, 0, 0, 1)])
TUBE = ('tube', [5, 20], 200 * pi, (0, 0, 10), [(0, 5, 7, 0, 1, 0)])
THIRD = 2 * pi / 3
ARC = ('tube_part', [5, 10, 120], 100 * pi / 3, (5 * sin(THIRD) / THIRD, 5 * (1 - cos(THIRD)) / THIRD, 5),
       [(2.5, 5 * sqrt(3) / 2, 4, 0.5, sqrt(3) / 2, 0)])
WALLS = ('walls', [10, 0, 6, 0, 0, 8, 0, 8, 6], 200, (4, 1.8, 5),
         [(0, 3, 5, -1, 0, 0), (4, 0, 5, 0, -1, 0), (8, 3, 5, 1, 0, 0)])
BALL = ('ball', [5], 100 * pi, (0, 0, 0), [(0, 5, 0, 0, 1, 0)])


def ring():
    return ('ring', [8, 2], 64 * pi ** 2, (0, 0, 0), [(0, 10, 0, 0, 1, 0)])


SLANT = sqrt(4 ** 2 + 3 ** 2)
# The middle of the side of a cone from radius 6 at the foot to 3 at the height 4
CONE = ('cone', [6, 3, 4], pi * 9 * SLANT, (0, 0, 4 * (6 + 2 * 3) / (3 * 9)), [(0, 4.5, 2, 0, 0.8, 0.6)])
FAR = 'its triangles are rounded to 24 bits, too rough so far from the origin'

CASES = [
    case('plate_moved', 'A plate moved: the plainest move.', *PLATE, moves=[[0, 3, -4, 5]]),
    case('disc_turned', 'A disc turned about a slanted axis.', *DISC, moves=[[1, 1, 2, 3, 1, 1, 1, 37]]),
    case('tube_quarter_turn', 'A tube turned a quarter: its axis lies along y.', *TUBE, moves=[[1, 0, 0, 0, 1, 0, 0, 90]]),
    case('plate_mirrored', 'A plate mirrored in its own plane direction: the front stays up.', *PLATE,
         moves=[[2, 12, 0, 0, 1, 0, 0]]),
    case('plate_upside_down', 'A plate mirrored in a plane under it: the front looks down now.', *PLATE,
         moves=[[2, 0, 0, -3, 0, 0, 1]]),
    case('ell_mirrored_aslant', 'An L, which has a hand, in a slanted mirror: the front must be the mirrored one.', *ELL,
         moves=[[2, 1, 2, 3, 1, 1, 1]]),
    case('holed_mirrored_twice', 'Two mirrors are a turn: the front is turned, not flipped.', *HOLED,
         moves=[[2, 25, 0, 0, 1, 0, 0], [2, 0, 0, 4, 0, 1, 1]]),
    case('arc_mirrored', 'A part of a tube mirrored: its front must stay outside.', *ARC, moves=[[2, -1, 0, 0, 1, 1, 0]]),
    case('walls_mirrored', 'Three walls mirrored: each front must stay outside.', *WALLS, moves=[[2, 0, -2, 0, 0, 1, 0]]),
    case('cone_mirrored', 'A cone side in a mirror that turns it upside down.', *CONE, moves=[[2, 0, 0, 7, 0, 0, 1]]),
    case('ball_shrunk', 'A ball made half as large about a point beside it.', *BALL, moves=[[3, 4, 4, 4, 0.5]]),
    case('plate_grown', 'A plate made fifty times as large: flat faces may grow.', *PLATE, moves=[[3, 1, 1, 0, 50]]),
    case('plate_tiny', 'A plate made 256 times as small, a few hundredths of a millimetre.', *PLATE,
         moves=[[3, 0, 0, 0, 1 / 256]]),
    case('disc_tiny', 'A disc of 6 micrometres.', *DISC, moves=[[3, 0, 0, 0, 1 / 1024]], no_scad=
         'its facets of so small a disc fall together on its grid'),
    case('ring_small', 'A ring made 16 times as small.', *ring(), moves=[[3, 1, 2, 3, 1 / 16]]),
    case('plate_far', 'A plate 20 metres away, where seven digits are not enough.', *PLATE,
         moves=[[0, 20000, -15000, 9000]]),
    case('tube_very_far', 'A tube a kilometre away, turned.', *TUBE,
         moves=[[1, 0, 0, 0, 1, 2, 2, 50], [0, 1000000, -2000000, 500000]], no_scad=FAR),
    case('ell_moved_in_steps', 'Turned, mirrored, scaled and moved one after another.', *ELL,
         moves=[[1, 0, 0, 0, 0, 0, 1, 90], [2, 2, 0, 0, 1, 0, 1], [3, 0, 0, 0, 2], [0, 5, 6, 7]]),
    case('plates_in_a_row', 'Five plates in a slanted row.', *PLATE, row=[[1, 1, 0, 5, 40, 0]]),
    case('discs_in_two_rows', 'Three by two discs, in two rows that are not square to each other.', *DISC,
         row=[[1, 0, 0, 3, 15, 0], [1, 2, 0, 2, 20, 0]]),
    case('arcs_in_a_symmetric_row', 'A part of a tube with two copies on each side.', *ARC, row=[[0, 0, -1, 5, 14, 1]]),
    case('walls_around', 'Six walls about an axis: a whole turn is shared evenly.', *WALLS,
         around=[[-15, 0, 0, 0, 0, 1, 6, 360, 0]]),
    case('arcs_around_part', 'Parts of a tube about a slanted axis over 200 degrees, the last one at its end.', *ARC,
         around=[[20, 0, 0, 0, 1, 1, 4, 200, 0]]),
    case('holed_mirrored_around', 'A mirrored sheet repeated about an axis, symmetrically.', *HOLED,
         moves=[[2, 0, 0, 0, 1, 0, 0]], around=[[0, -30, 0, 0, 0, 1, 3, 100, 1]]),
]
