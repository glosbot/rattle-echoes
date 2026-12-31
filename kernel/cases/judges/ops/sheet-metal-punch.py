# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Punches: holes of common shapes in a plate, one by one and in rows, turned to any direction.

The outline of each hole is laid out here from its sizes as lines and arcs around its middle, then turned and moved to its
places, which are counted out here too. OpenCascade cuts prisms from a box, OpenSCAD polygons from a square.
"""
import math

from judge import Case
from occt import box, cut, moved

from ops.sheet_metal_help import numbers
from ops.sheet_metal_help_two import PLATE

WIDE, DEEP = 100.0, 60.0


def outline(p):
    """('L', from, to) and ('A', middle, radius, from, sweep) in degrees, counter-clockwise, x along the tool."""
    kind, v = p['punch'], p['sizes']
    if kind == 'Round':
        return [('A', (0, 0), v[0], 0, 360)]
    if kind == 'Regular':
        n, r = int(v[0]), v[1] / math.cos(math.pi / v[0])
        at = [(r * math.cos(math.pi * (2 * i + 1) / n), r * math.sin(math.pi * (2 * i + 1) / n)) for i in range(n)]
        return [('L', at[i], at[(i + 1) % n]) for i in range(n)]
    if kind == 'Flattened':
        a, h = math.degrees(math.acos(v[1] / v[0])), math.sqrt(v[0] ** 2 - v[1] ** 2)
        return [('A', (0, 0), v[0], a, 360 - 2 * a), ('L', (v[1], -h), (v[1], h))]
    long, wide = v[0] / 2, v[1] / 2
    r = wide if kind == 'Slot' else v[2]
    found = []
    for i, (sx, sy) in enumerate([(1, 1), (-1, 1), (-1, -1), (1, -1)]):
        middle = (sx * (long - r), sy * (wide - r))
        if r:
            found.append(('A', middle, r, 90 * i, 90))
        end = (middle[0], sy * wide) if i % 2 == 0 else (sx * long, middle[1])
        far = (-end[0], end[1]) if i % 2 == 0 else (end[0], -end[1])
        if math.dist(end, far) > 1e-9:
            found.append(('L', end, far))
    return found


def places(p):
    """Rows along the direction of the rows; every other one half a step further when they are shifted."""
    a = math.radians(p['rows_way'])
    (sx, sy), (nx, ny) = p['steps'], [int(n) for n in p['counts']]
    found = []
    for j in range(ny):
        for i in range(nx):
            u, v = (i + (0.5 if p['shifted'] and j % 2 else 0.0)) * sx, j * sy
            found.append([p['at'][0] + u * math.cos(a) - v * math.sin(a), p['at'][1] + u * math.sin(a) + v * math.cos(a)])
    return found


def ends(q):
    if q[0] == 'L':
        return q[1], q[2]
    _, (x, y), r, a, by = q
    return [(x + r * math.cos(math.radians(b)), y + r * math.sin(math.radians(b))) for b in (a, a + by)]


def occt(p):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
    from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Pnt
    from occt import extrude, turned
    p = dict(vars(p))
    wire = BRepBuilderAPI_MakeWire()
    for q in outline(p):
        if q[0] == 'L':
            edge = BRepBuilderAPI_MakeEdge(*[gp_Pnt(x, y, 0) for x, y in ends(q)])
        else:
            circle = gp_Circ(gp_Ax2(gp_Pnt(*q[1], 0), gp_Dir(0, 0, 1)), q[2])
            edge = BRepBuilderAPI_MakeEdge(circle, math.radians(q[3]), math.radians(q[3] + q[4]))
        wire.Add(edge.Edge())
    tool = extrude(BRepBuilderAPI_MakeFace(wire.Wire(), True).Face(), p['t'] + 2)
    tool = turned(tool, p['way'])
    plate = box((WIDE, DEEP, p['t']))
    return cut(plate, *[moved(tool, (x, y, -1)) for x, y in places(p)])


def scad(p):
    points = []
    for q in outline(p):
        points.append(numbers([ends(q)[0]]) if q[0] == 'L' else
                      'arc(%s, %r, %r, %r)' % (numbers(q[1]), float(q[2]), float(q[3]), float(q[4])))
    return PLATE + '''function arc(c, r, a, by) = let(n = ceil(by * 48 / 360 - 1e-9) * $fn / 48)
    [for (i = [0 : n - (by == 360 ? 1 : 0)]) c + r * [cos(a + by * i / n), sin(a + by * i / n)]];
difference() {
    cube([%r, %r, t]);
    for (c = %s) translate([c[0], c[1], -1]) rotate(way) plate_(concat(%s), 0, t + 2);
}''' % (WIDE, DEEP, numbers(places(p)), ', '.join(points))


def hole(p):
    """The area of one hole by its own formula."""
    kind, v = p['punch'], p['sizes']
    if kind == 'Round':
        return math.pi * v[0] ** 2
    if kind == 'Slot':
        return (v[0] - v[1]) * v[1] + math.pi * v[1] ** 2 / 4
    if kind == 'Rectangle':
        return v[0] * v[1] - (4 - math.pi) * v[2] ** 2
    if kind == 'Regular':
        return v[0] * v[1] ** 2 * math.tan(math.pi / v[0])
    a = math.acos(v[1] / v[0])
    return math.pi * v[0] ** 2 - (a * v[0] ** 2 - v[1] * math.sqrt(v[0] ** 2 - v[1] ** 2))


def by_hand(p):
    p = dict(vars(p))
    count = int(p['counts'][0] * p['counts'][1])
    return {'volume': (WIDE * DEEP - count * hole(p)) * p['t'], 'bodies': 1}


def punch(name, why, kind, sizes, formula=by_hand, **given):
    p = dict(t=2.0, punch=kind, sizes=sizes, way=0.0, at=[20.0, 15.0], rows_way=0.0, steps=[20.0, 15.0], counts=[1, 1],
             shifted=0)
    p.update(given)
    return Case(name, why, p, occt=occt, scad=scad(p), formula=formula)


CASES = [
    punch('round_one', 'One round hole.', 'Round', [6.0]),
    punch('round_rows', 'Four by three holes in straight rows.', 'Round', [4.0], counts=[4, 3]),
    punch('round_shifted', 'Rows that are shifted by half a step, as in a perforated plate.', 'Round', [2.5],
          steps=[8.0, 7.0], counts=[7, 5], shifted=1),
    punch('rows_aslant', 'The rows run aslant to the plate, and the second row lies to the left of the first.', 'Round',
          [2.0], at=[25.0, 8.0], rows_way=25.0, steps=[9.0, 10.0], counts=[6, 3], shifted=1),
    punch('slot', 'A slot lengthwise.', 'Slot', [30.0, 8.0], at=[50.0, 30.0]),
    punch('slot_rows_aslant', 'Slots turned by 30 degrees in straight rows.', 'Slot', [14.0, 4.0], way=30.0,
          counts=[4, 3]),
    punch('rectangle', 'A sharp rectangle, turned.', 'Rectangle', [25.0, 10.0, 0.0], way=-20.0, at=[50.0, 30.0]),
    punch('rectangle_round', 'A rectangle with round corners.', 'Rectangle', [30.0, 16.0, 3.0], at=[50.0, 30.0]),
    punch('rectangle_full', 'Corners as round as they can be: no straight side is left at the ends.', 'Rectangle',
          [24.0, 10.0, 5.0], way=90.0, at=[50.0, 30.0]),
    punch('hexagon', 'Hexagons, measured across their sides, one of them square to the direction.', 'Regular', [6, 5.0],
          counts=[4, 3]),
    punch('triangle', 'The fewest sides, turned.', 'Regular', [3, 4.0], way=40.0, at=[50.0, 30.0]),
    punch('flattened', 'A round hole with a flat side, against turning.', 'Flattened', [8.0, 5.0], way=15.0,
          at=[50.0, 30.0]),
    punch('flattened_far', 'The flat side lies beyond the middle: less than half of the disc.', 'Flattened', [9.0, -3.0],
          way=200.0, at=[50.0, 30.0]),
    punch('nibbled', 'A row of holes that overlap makes one long opening with a wavy border.', 'Round', [5.0],
          steps=[6.0, 1.0], counts=[8, 1], at=[25.0, 30.0], formula=None),
    punch('at_border', 'Tools over the border of the plate cut notches.', 'Rectangle', [10.0, 8.0, 2.0],
          steps=[20.0, 1.0], counts=[4, 1], at=[20.0, 0.0], formula=None),
    punch('small', 'Holes of a millimetre in foil.', 'Round', [0.5], t=0.5, steps=[2.0, 2.0], counts=[3, 2],
          at=[50.0, 30.0]),
]
