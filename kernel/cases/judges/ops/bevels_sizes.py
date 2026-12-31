# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Bevels of different sizes on edges that go on into each other, at corners, and sizes that use a face up."""
import math

from judge import Case
from occt import box, compound, cut, extrude, moved, polygon, revolve

from ops.bevels_help import (ARC, BEZIER, ELLIPSE, LINE, area_of, chamfered, fine, function, number, place, polygons,
                               prism, rect, scad, smooth, span, taken)


# ---- OpenCascade: each piece is cut with an exact tool of its own, since MakeChamfer goes on along smooth edges ----

def section(a, b, at, way, height, round_=False):
    """The cross-section of the tool at a place, square to the way. Its side through the two contacts is exact; the rest
    lies outside of the body. Beside an arc it ends at the contact on top, so that it does not reach beyond the axis."""
    length = math.hypot(*way)
    inward = (-way[1] / length, way[0] / length)
    e = max(0.02, 0.03 / min(a, b))
    if round_:
        flat = [(a, 0), (a, e * b), (-e * a, e * b), (-e * a, -(1 + e) * b)]
    else:
        flat = [((1 + e) * a, e * b), (-e * a, -(1 + e) * b), (-e * a, e * b)]
    return polygon([(at[0] + u * inward[0], at[1] + u * inward[1], height + z) for u, z in flat])


def piece_tool(p, index):
    row, (a, b) = p.pieces[index], p.sizes[index]
    kind, n = row[1], row[2:]
    if kind == LINE:
        (x, y), way = place(row, 0)
        length = math.hypot(*way)
        way = (way[0] / length, way[1] / length)
        # Beyond a corner the tool goes on out of the body; beside a smooth piece it ends exactly there.
        own = [i for i, other in enumerate(p.pieces) if other[0] == row[0]]
        at = own.index(index)
        over = 1.5 * max(a, b) + 0.5
        back = 0 if smooth(p, own[at - 1], index) else over
        on = 0 if smooth(p, index, own[(at + 1) % len(own)]) else over
        start = (x - back * way[0], y - back * way[1])
        side = section(a, b, start, way, p.height)
        return extrude(side, (way[0] * (length + back + on), way[1] * (length + back + on), 0))
    if kind == ARC:
        first, last = span(row)
        side = section(a, b, *place(row, first), p.height, round_=True)
        return revolve(side, math.degrees(abs(last - first)), (n[0], n[1], 0), (0, 0, 1 if last > first else -1))
    # A curve that stands square on its chord at both ends: what MakeChamfer takes from the prism over the two.
    (x0, y0), (x1, y1) = place(row, span(row)[1])[0], place(row, span(row)[0])[0]
    half = [row[:], [row[0], LINE, x0, y0, x1, y1]]
    q = type('Q', (), dict(pieces=half, sizes=[[a, b], [0, 0]], height=p.height, mode='equal' if a == b else 'two',
                           body='rim'))
    return cut(prism(half, p.height), chamfered(q))


def judged(p):
    body = prism(p.pieces, p.height)
    tools = [piece_tool(p, i) for i, (a, _b) in enumerate(p.sizes) if a > 0]
    return fine(cut(body, *tools))


# ---- formulas ----

def overlaps(p):
    """Where two bevels meet at a square corner they take the same piece twice: the two heights run down from the top,
    and at the depth d the common part is a1 (1 - d/b1) by a2 (1 - d/b2)."""
    total = 0.0
    for border in sorted({row[0] for row in p.pieces}):
        own = [i for i, row in enumerate(p.pieces) if row[0] == border]
        for one, two in zip(own, own[1:] + own[:1]):
            (a1, b1), (a2, b2) = p.sizes[one], p.sizes[two]
            if a1 and a2 and not smooth(p, one, two):
                m = min(b1, b2)
                total += a1 * a2 * (m - m * m / 2 * (1 / b1 + 1 / b2) + m ** 3 / (3 * b1 * b2))
    return total


def volume(p):
    return {'volume': area_of(p) * p.height - taken(p) + overlaps(p), 'bodies': 1}


# ---- the cases ----

def case(name, why, pieces, sizes, height=6.0, formula=volume, occt=judged, scad_text=None):
    pieces = number(pieces)
    given = dict(pieces=pieces, sizes=[[float(a), float(b)] for a, b in sizes], height=float(height), mode='two',
                 body='rim')
    data = type('P', (), given)
    return Case(name, why, given, occt=occt, scad=scad_text or (lambda: scad(data)), formula=formula)


def refused_case(name, why, pieces, sizes, height=6.0):
    pieces = number(pieces)
    given = dict(pieces=pieces, sizes=[[float(a), float(b)] for a, b in sizes], height=float(height), mode='two',
                 body='rim')
    return Case(name, why, given, occt=chamfered, refused=True)


def rounded(x, y, r):
    """A rectangle with four round corners: line, arc, line, arc and so on, from the line at -y."""
    a, b = x / 2 - r, y / 2 - r
    return [[0, LINE, -a, -y / 2, a, -y / 2], [0, ARC, a, -b, r, 270, 360], [0, LINE, x / 2, -b, x / 2, b],
            [0, ARC, a, b, r, 0, 90], [0, LINE, a, y / 2, -a, y / 2], [0, ARC, -a, b, r, 90, 180],
            [0, LINE, -x / 2, b, -x / 2, -b], [0, ARC, -a, -b, r, 180, 270]]


def turns(line, arc):
    """One size for the lines of `rounded` and one for its arcs."""
    return [line, arc] * 4


def slot(length, r, border=0, clockwise=False):
    h = length / 2
    if clockwise:
        return [[border, LINE, -h, r, h, r], [border, ARC, h, 0, r, 90, -90], [border, LINE, h, -r, -h, -r],
                [border, ARC, -h, 0, r, 270, 90]]
    return [[border, LINE, -h, -r, h, -r], [border, ARC, h, 0, r, -90, 90], [border, LINE, h, r, -h, r],
            [border, ARC, -h, 0, r, 90, 270]]


def stadium(curve):
    """Three straight sides and a curve on top that goes on smoothly from the upright ones."""
    return [[0, LINE, -16, -10, 16, -10], [0, LINE, 16, -10, 16, 0], curve, [0, LINE, -16, 0, -16, -10]]


PLATE = rounded(40, 30, 5)
NONE = [0, 0]
BLOCK = rect(20, 10)


def arc_uses_up(p):
    """The arcs of the plate have the size of their radius: around each the bevel is a cone up to a tip."""
    text = [function(k, row) for k, row in enumerate(p.pieces)]
    a = p.sizes[1][0]
    parts_ = []
    for k, row in enumerate(p.pieces):
        if row[1] == ARC:
            cx, cy, r, first = row[2], row[3], row[4], row[5]
            parts_.append('translate([%r, %r, 0]) rotate([0, 0, %r]) rotate_extrude(angle = 90) '
                          'polygon([[0, %r], [%r, %r], [%r, %r], [%r, %r], [0, %r]]);'
                          % (cx, cy, first, p.height, r, p.height - a, r + 0.1, p.height - a - 0.1, r + 0.1,
                             p.height + 0.1, p.height + 0.1))
        else:
            (x0, y0), way = place(row, 0)
            length = math.hypot(*way)
            x, y = way[0] / length, way[1] / length
            b1, b2 = p.sizes[k]
            # A prism along the line, 0.03 mm into the cones beside it.
            u, z = -y, x
            parts_.append('multmatrix([[%r, 0, %r, %r], [%r, 0, %r, %r], [0, 1, 0, %r]]) linear_extrude(%r) '
                          'polygon([[%r, %r], [%r, %r], [%r, %r]]);'
                          % (u, x, x0 - 0.03 * x, z, y, y0 - 0.03 * y, p.height, length + 0.06,
                             1.05 * b1, 0.05 * b2, -0.05 * b1, -1.05 * b2, -0.05 * b1, 0.05 * b2))
    return '\n'.join(text + ['difference() {\n linear_extrude(%r) %s\n %s\n}'
                             % (p.height, polygons(p.pieces), '\n '.join(parts_))])


def arcs_used_up():
    pieces = number(rounded(40, 30, 3))
    sizes = [[float(a), float(b)] for a, b in turns([1, 1], [3, 3])]
    given = dict(pieces=pieces, sizes=sizes, height=6.0, mode='two', body='rim')
    data = type('P', (), given)
    return Case('arcs_use_up_the_corner', 'The size on the arcs is their radius: the face on top gets a sharp corner '
                'and the bevel around it is a cone up to its tip.', given, occt=judged,
                scad=lambda: arc_uses_up(data), formula=volume)


CASES = [
    case('lines_wide_arcs_narrow', 'A plate with round corners, 2 mm along its lines and 1 mm around its arcs: a flat '
         'step at each of the eight joints.', PLATE, turns([2, 2], [1, 1])),
    case('arcs_wide_lines_narrow', 'The other way round, 2 mm around the arcs and 1 mm along the lines.', PLATE,
         turns([1, 1], [2, 2])),
    case('only_the_arcs', 'Only the four arcs: each bevel ends in a step before the straight edges.', PLATE,
         turns(NONE, [1.5, 1.5])),
    case('one_line', 'Only one straight edge of the chain: the arcs beside it stay as they are.', PLATE,
         [[1.5, 1.5]] + [NONE] * 7),
    case('one_arc', 'Only one arc of the chain.', PLATE, [NONE, [2, 1.5]] + [NONE] * 6),
    case('two_distances_each', 'Two distances on the lines and two others on the arcs.', PLATE,
         turns([2, 1.5], [1, 0.8])),
    case('slot', 'A slot: two lines and two half circles with other sizes.', slot(20, 8), [[1.5, 1.2], [0.8, 0.6]] * 2),
    case('hole_with_lines_and_arcs', 'A slot-shaped hole in a plate, the arcs wider than the lines.',
         rect(50, 30) + slot(16, 6, 1, clockwise=True), [NONE] * 4 + [[0.8, 0.8], [2, 2]] * 2),
    case('ellipse_and_lines', 'Half an ellipse goes on smoothly from two straight sides, with another size.',
         stadium([0, ELLIPSE, 0, 0, 16, 9, 0, 180]), [[1, 1], [1, 1], [2, 1.5], [1, 1]]),
    case('spline_and_lines', 'A Bezier spline that goes on smoothly from two straight sides, with another size.',
         stadium([0, BEZIER, 16, 0, 16, 12, -16, 12, -16, 0]), [[1, 1], [1, 1], [2, 1.5], [1, 1]]),
    case('corner_two_sizes', 'Two edges of a block that meet at a corner, with different sizes: no step, the two '
         'bevels cut each other.', BLOCK, [[2, 2], [1, 1], NONE, NONE]),
    case('corner_two_distances', 'At a corner where the heights on the walls differ too.', BLOCK,
         [[3, 1], [1, 2.5], NONE, NONE]),
    case('four_edges_two_sizes', 'All four edges on top, two sizes in turn.', BLOCK, [[2, 1.5], [1, 1]] * 2),
    case('top_used_up', 'Two bevels of 5 mm on a face 10 mm wide meet in a ridge: nothing of the face stays.', BLOCK,
         [[5, 4], NONE, [5, 4], NONE]),
    case('top_nearly_used_up', '0.00001 mm less than the whole face: a strip of 0.00002 mm stays.', BLOCK,
         [[4.99999, 4], NONE, [4.99999, 4], NONE]),
    case('wall_used_up', 'A bevel as high as the wall ends in the lower edge.', BLOCK, [[3, 6], NONE, NONE, NONE]),
    case('wall_nearly_used_up', '0.00001 mm less than the wall is high: a strip of that width stays.', BLOCK,
         [[3, 5.99999], NONE, NONE, NONE]),
    arcs_used_up(),
    refused_case('size_zero_on_one', 'One of the sizes is 0.', BLOCK, [[2, 0], NONE, NONE, NONE]),
    refused_case('beyond_the_wall_by_a_hair', 'A distance 0.00001 mm larger than the wall is high.', BLOCK,
                 [[3, 6.00001], NONE, NONE, NONE]),
    refused_case('beyond_the_top', 'A distance larger than the face on top is wide.', BLOCK,
                 [[11, 2], NONE, NONE, NONE]),
]
