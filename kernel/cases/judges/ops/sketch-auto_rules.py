# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Rules and sizes that a drawn sketch gets by itself: the plate that was meant, from a drawing that is a little off.

The judges build the figure as it was meant. We get every point and every radius moved by up to `by` millimetres, with the
numbers of a fixed list from the entry `first` on, let our kernel propose rules and sizes, solve, and raise the same plate.

`points` holds x and y. `curves` are rows of numbers, the outer border first, in order and counter-clockwise, then each hole:
  1 a b 0     a line from point to point
  2 c a b     an arc around c, counter-clockwise from a to b
  3 c a b     the same arc, walked from b to a: the border bends inwards
  5 c r 0     a circle
`loose` are pairs of points that lie on each other in the figure and are two points in the drawing.
"""
from math import atan2, cos, hypot, pi, radians, sin

from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir

from judge import Case
from occt import Refused, cut, extrude, line, spot

H = 4       # the height of all plates


def edge(p, row):
    kind, a, b, c = row
    at = lambda i: p.points[int(i)]
    if kind == 1:
        return line(at(a), at(b))
    if kind == 5:
        return BRepBuilderAPI_MakeEdge(gp_Circ(gp_Ax2(spot(at(a)), gp_Dir(0, 0, 1)), float(b))).Edge()
    radius = hypot(at(b)[0] - at(a)[0], at(b)[1] - at(a)[1])
    return BRepBuilderAPI_MakeEdge(gp_Circ(gp_Ax2(spot(at(a)), gp_Dir(0, 0, 1)), radius), spot(at(b)), spot(at(c))).Edge()


def ends(row):
    kind, a, b, c = map(int, row)
    return {1: (a, b), 2: (b, c), 3: (c, b)}[kind]


def loops(p):
    """The curves of each border."""
    twin = {int(b): int(a) for a, b in getattr(p, 'loose', []) or []}
    same = lambda i: twin.get(i, i)
    found, run = [], []
    for row in p.curves:
        if row[0] == 5:
            found.append([row])
            continue
        run.append(row)
        if same(ends(row)[1]) == same(ends(run[0])[0]):
            found.append(run)
            run = []
    if run:
        raise ValueError('a border stays open')
    return found


def plate(p):
    bodies = []
    for rows in loops(p):
        wire = BRepBuilderAPI_MakeWire()
        for row in rows:
            wire.Add(edge(p, row))
        if not wire.IsDone():
            raise Refused('the edges make no wire')
        flat = BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()
        bodies.append(extrude(flat, H))
    return cut(bodies[0], *bodies[1:]) if len(bodies) > 1 else bodies[0]


def scad(p):
    """Each border as one polygon, the holes a little higher and lower than the plate."""
    def corners(rows):
        parts = []
        for kind, a, b, c in rows:
            at = lambda i: '[%r, %r]' % tuple(map(float, p.points[int(i)]))
            if kind == 1:
                parts.append('[%s]' % at(a))
            elif kind == 5:
                parts.append('round(%s, %r)' % (at(a), float(b)))
            else:
                parts.append('%s(%s, %s, %s)' % ('bow' if kind == 2 else 'back', at(a), at(b), at(c)))
        return 'concat(%s)' % ', '.join(parts)
    whole, *holes = [corners(rows) for rows in loops(p)]
    text = '''
  function bow(m, a, b) = let (r = norm(a - m), f = atan2(a.y - m.y, a.x - m.x),
      e = ((atan2(b.y - m.y, b.x - m.x) - f) % 360 + 360) % 360)
    [for (i = [0 : $fn - 1]) m + r * [cos(f + e * i / $fn), sin(f + e * i / $fn)]];
  function back(m, a, b) = let (r = norm(a - m), f = atan2(a.y - m.y, a.x - m.x),
      e = ((atan2(b.y - m.y, b.x - m.x) - f) % 360 + 360) % 360)
    [for (i = [$fn : -1 : 1]) m + r * [cos(f + e * i / $fn), sin(f + e * i / $fn)]];
  function round(m, r) = [for (i = [0 : 2 * $fn - 1]) m + r * [cos(180 * i / $fn), sin(180 * i / $fn)]];
  difference() {
    linear_extrude(4) polygon(%s);
'''.replace('% 360', '%% 360') % whole
    for hole in holes:
        text += '    translate([0, 0, -1]) linear_extrude(6) polygon(%s);\n' % hole
    return text + '  }\n'


def area(p):
    """The area of the figure by the formula of the trapezoids, with the segments of its arcs."""
    whole = 0.0
    for number, rows in enumerate(loops(p)):
        size = 0.0
        for row in rows:
            if row[0] == 5:
                size += pi * row[2] ** 2
                continue
            (x0, y0), (x1, y1) = (p.points[i] for i in ends(row))
            size += (x0 * y1 - x1 * y0) / 2
            if row[0] != 1:
                (cx, cy), a, b = (p.points[int(i)] for i in row[1:])
                turn = (atan2(b[1] - cy, b[0] - cx) - atan2(a[1] - cy, a[0] - cx)) % (2 * pi)
                part = hypot(a[0] - cx, a[1] - cy) ** 2 * (turn - sin(turn)) / 2
                size += part if row[0] == 2 else -part
        whole += abs(size) if number == 0 else -abs(size)
    return whole


def ring(*places, first=0):
    """Lines around through the points first, first + 1 ..."""
    n = len(places)
    return [list(q) for q in places], [[1, first + i, first + (i + 1) % n, 0] for i in range(n)]


def case(name, why, points, curves, by=0.05, first=0, limit=0.1, loose=None, away=(0, 0), small=False, **more):
    points = [[x + away[0], y + away[1]] for x, y in points]
    given = dict(points=points, curves=curves, by=by, first=first, limit=limit)
    if loose:
        given['loose'] = loose
    class P:
        pass
    shape = P()
    shape.__dict__.update(given)
    big = max(abs(x) for q in points for x in q) > 20000
    no = 'OpenSCAD moves the corners of a flat drawing to a grid of 1/65536 mm, which is much here' if big or small else None
    # Every place of `scad` is written out, so the text is the same however it is called
    return Case(name, why, given, occt=plate, scad=None if no else scad(shape), no_scad=no,
                formula=lambda p: {'volume': area(p) * H, 'faces': 2 + len(p.curves)}, **more)


def hexagon(radius, turn=0):
    return [[radius * cos(radians(60 * i + turn)), radius * sin(radians(60 * i + turn))] for i in range(6)]


def cases():
    p, c = ring((0, 0), (40, 0), (40, 25), (0, 25))
    yield case('rectangle', 'Four lines that run nearly along x and y.', p, c)
    p, c = ring((0, 0), (50, 0), (50, 8), (8, 8), (8, 35), (0, 35))
    yield case('angle_piece', 'Two legs of one width.', p, c, first=3)
    p, c = ring((0, 0), (60, 0), (60, 40), (0, 40))
    yield case('four_holes', 'Four equal holes at one distance from the border.',
               p + [[10, 10], [50, 10], [50, 30], [10, 30]], c + [[5, i, 3, 0] for i in range(4, 8)], first=6)
    yield case('slot', 'Two lines that touch two arcs.',
               [[0, 0], [30, 0], [0, -6], [30, -6], [30, 6], [0, 6]],
               [[1, 2, 3, 0], [2, 1, 3, 4], [1, 4, 5, 0], [2, 0, 5, 2]], first=9)
    yield case('rounded_plate', 'Four corners with equal arcs and a hole in the middle.',
               [[5, 0], [45, 0], [50, 5], [50, 25], [45, 30], [5, 30], [0, 25], [0, 5],
                [45, 5], [45, 25], [5, 25], [5, 5], [25, 15]],
               [[1, 0, 1, 0], [2, 8, 1, 2], [1, 2, 3, 0], [2, 9, 3, 4], [1, 4, 5, 0], [2, 10, 5, 6], [1, 6, 7, 0],
                [2, 11, 7, 0], [5, 12, 7, 0]], first=12)
    p, c = ring(*hexagon(20))
    yield case('hexagon', 'Six equal sides, two of them level.', p + [[0, 0]], c + [[5, 6, 8, 0]], first=2)
    p, c = ring((0, 0), (40, 0), (30, 20), (10, 20))
    yield case('trapezium', 'Two slanted sides of one length.', p, c, first=15)
    p, c = ring((0, 0), (30, 0), (30, 20), (0, 20))
    q, d = ring((5, 5), (25, 5), (25, 15), (5, 15), first=4)
    yield case('window', 'A rectangle in a rectangle.', p + q, c + d, first=18)
    yield case('washer', 'Two circles whose centres were drawn a little apart.',
               [[10, 10], [10, 10]], [[5, 0, 12, 0], [5, 1, 5, 0]], first=4)
    yield case('half_disc', 'An arc and the line between its ends, with the centre on the line.',
               [[0, 0], [-15, 0], [15, 0]], [[1, 1, 2, 0], [2, 0, 2, 1]], first=21)
    yield case('notch', 'An arc that bends into the plate.',
               [[0, 0], [12, 0], [28, 0], [40, 0], [40, 30], [0, 30], [20, 0]],
               [[1, 0, 1, 0], [3, 6, 2, 1], [1, 2, 3, 0], [1, 3, 4, 0], [1, 4, 5, 0], [1, 5, 0, 0]], first=8)
    p = [[0, 0], [40, 0], [40, 0], [40, 25], [40, 25], [0, 25], [0, 25], [0, 0]]
    yield case('open_corners', 'The lines do not reach each other in the corners: every corner is two points.',
               p, [[1, 0, 1, 0], [1, 2, 3, 0], [1, 4, 5, 0], [1, 6, 7, 0]], first=5,
               loose=[[1, 2], [3, 4], [5, 6], [0, 7]])
    p, c = ring((0, 0), (40, 0), (40, 25), (0, 25))
    yield case('exact', 'A drawing that is right already keeps its places.', p, c, by=0)
    yield case('far_away', 'The angle piece 100 m away from the origin.',
               *ring((0, 0), (50, 0), (50, 8), (8, 8), (8, 35), (0, 35)), away=(100000, -50000), first=3)
    p, c = ring((0, 0), (1200, 0), (1200, 800), (0, 800))
    yield case('tiny_on_huge', 'A hole of 0.5 mm in a plate of 1200 mm.', p + [[600, 400]], c + [[5, 4, 0.25, 0]],
               first=1, by=0.02, limit=0.04, small=True)
    p, c = ring((0, 0), (0.4, 0), (0.4, 0.25), (0, 0.25))
    yield case('small', 'A plate of 0.4 mm, drawn a hundred times finer.', p, c, by=0.0005, limit=0.001, small=True)
    for name, why, limit in [('limit_nothing', 'A limit of 0 leaves no room for any number.', 0),
                             ('limit_below', 'A limit below 0.', -0.1)]:
        yield Case(name, why, dict(points=p, curves=c, by=0, first=0, limit=limit), occt=no_room, refused=True)
    contradiction = dict(points=p, curves=c, by=0, first=0, limit=0.1, lengths=[[0, 0.4], [0, 0.5]])
    yield Case('contradiction', 'The drawing says two lengths for one line.', contradiction, occt=two_lengths, refused=True)


def no_room(p):
    if p.limit <= 0:
        raise Refused('a tolerance is above 0')


def two_lengths(p):
    (a, first), (b, second) = p.lengths
    if a == b and first != second:
        raise Refused('one line has one length')


CASES = list(cases())
