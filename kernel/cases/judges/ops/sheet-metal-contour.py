# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Contour flanges: a sheet along an open line of lines and arcs.

The judges build the section themselves: the line is one face of the sheet, a corner of two lines is rounded with the
inner radius on the side that lies inside, the other face runs beside it at the thickness, and the section is extruded
across. Each piece of the line is [0, x0, y0, x1, y1] for a straight one and [1, cx, cy, radius, from, to] for an arc.
"""
import math

from judge import Case
from occt import extrude, moved

from ops.sheet_metal_help import SCAD_LIB, add, mul, numbers, unit


def left(d):
    return (-d[1], d[0])


def polar(c, r, a):
    return (c[0] + r * math.cos(math.radians(a)), c[1] + r * math.sin(math.radians(a)))


def path_of(p):
    """The face of the sheet that the line is, as ('line', from, to) and ('arc', centre, radius, from, sweep)."""
    t, side = p['t'], 1 if p['left'] else -1
    out, last = [], None            # last: direction at the end of the piece before, and whether it was straight
    for row in p['line']:
        if row[0] == 1:
            _, cx, cy, R, a0, a1 = row
            out.append(('arc', (cx, cy), R, a0, a1 - a0))
            turn = 1 if a1 > a0 else -1
            last = (mul(left((math.cos(math.radians(a1)), math.sin(math.radians(a1)))), turn), False)
            continue
        a, b = tuple(row[1:3]), tuple(row[3:5])
        d = unit((b[0] - a[0], b[1] - a[1]))
        if last and last[1]:
            before = last[0]
            corner = math.degrees(math.atan2(before[0] * d[1] - before[1] * d[0], before[0] * d[0] + before[1] * d[1]))
            if abs(corner) > 1e-6:
                rho = p['radius'] + (t if corner * side > 0 else 0)
                back = rho * math.tan(math.radians(abs(corner)) / 2)
                kind, start, end = out.pop()
                one = add(end, mul(before, -back))
                two = add(a, mul(d, back))
                out.append(('line', start, one))
                turn = math.copysign(1, corner)
                centre = add(one, mul(left(before), rho * turn))
                first = math.degrees(math.atan2(one[1] - centre[1], one[0] - centre[0])) if rho else \
                    math.degrees(math.atan2(-left(before)[1] * turn, -left(before)[0] * turn))
                out.append(('arc', centre, rho, first, corner))
                a = two
            else:
                kind, a, _ = out.pop()
        out.append(('line', a, b))
        last = (d, True)
    return out


def other_face(p, path):
    """The face at the thickness beside it, in the same order."""
    t, side = p['t'], 1 if p['left'] else -1
    out = []
    for q in path:
        if q[0] == 'line':
            d = unit((q[2][0] - q[1][0], q[2][1] - q[1][1]))
            n = mul(left(d), side * t)
            out.append(('line', add(q[1], n), add(q[2], n)))
        else:
            _, centre, rho, first, sweep = q
            r = rho - t if sweep * side > 0 else rho + t
            assert r > -1e-9
            out.append(('arc', centre, max(r, 0.0), first, sweep))
    return out


def ends(q):
    if q[0] == 'line':
        return q[1], q[2]
    _, c, r, first, sweep = q
    return polar(c, r, first), polar(c, r, first + sweep)


def section(p):
    """The closed outline of the section, piece after piece."""
    one = path_of(p)
    two = other_face(p, one)
    back = [('line', q[2], q[1]) if q[0] == 'line' else ('arc', q[1], q[2], q[3] + q[4], -q[4]) for q in two[::-1]]
    cap = lambda a, b: ('line', ends(a)[1], ends(b)[0])
    return one + [cap(one[-1], back[0])] + back + [cap(back[-1], one[0])]


def occ_shape(p):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
    from OCP.GC import GC_MakeArcOfCircle
    from OCP.gp import gp_Pnt
    p = dict(vars(p))
    point = lambda q: gp_Pnt(q[0], q[1], 0)
    wire, pieces = BRepBuilderAPI_MakeWire(), section(p)
    # Ends that two pieces share are taken from one of them, so that the wire closes exactly
    for i, q in enumerate(pieces):
        a, b = ends(q)
        if math.dist(a, b) < 1e-9:
            continue
        if q[0] == 'line':
            wire.Add(BRepBuilderAPI_MakeEdge(point(a), point(b)).Edge())
        else:
            _, c, r, first, sweep = q
            arc = GC_MakeArcOfCircle(point(a), point(polar(c, r, first + sweep / 2)), point(b)).Value()
            wire.Add(BRepBuilderAPI_MakeEdge(arc).Edge())
    face = BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()
    low, high = p['reach']
    return moved(extrude(face, high - low), (0, 0, low))


def scad_text(p):
    """One solid of triangles between the two faces, which have the same number of points."""
    one = path_of(p)
    faces = []
    for face in (one, other_face(p, one)):
        rows = [numbers(q[1:]) if q[0] == 'line' else 'bow(%s, %r, %r, %r)' % (numbers(q[1]), *map(float, q[2:]))
                for q in face]
        faces.append('concat(%s)' % ', '.join(rows))
    under, upper = faces if p['left'] else faces[::-1]
    low, high = map(float, p['reach'])
    return SCAD_LIB + 'chain([[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, %r]], %r, %s, %s);' % (low, high - low, under, upper)


def by_hand(p):
    p = dict(vars(p))
    t, side, area = p['t'], 1 if p['left'] else -1, 0.0
    for q in path_of(p):
        if q[0] == 'line':
            area += math.dist(q[1], q[2]) * t
        else:
            _, _, rho, _, sweep = q
            inner = rho - t if sweep * side > 0 else rho
            area += math.radians(abs(sweep)) * (inner + t / 2) * t
    return {'volume': area * (p['reach'][1] - p['reach'][0]), 'bodies': 1}


def L(*points):
    """Straight pieces through these points."""
    return [[0, *a, *b] for a, b in zip(points, points[1:])]


def contour(name, why, line, **given):
    p = dict(t=2.0, r=3.0, radius=3.0, left=True, reach=[-5.0, 20.0], line=line)
    p.update(given)
    return Case(name, why, p, occt=occ_shape, scad=scad_text(p), formula=by_hand)


Z = L((0, 0), (40, 0), (40, 30), (80, 30))

CASES = [
    contour('z_left', 'A Z of straight pieces, the sheet to the left: one corner bends each way.', Z),
    contour('z_right', 'The same with the sheet to the right of the line.', Z, left=False),
    contour('sharp_corners', 'A radius of 0 at the corners: the inner face has no arc.',
            L((0, 0), (30, 0), (30, 20), (60, 20)), r=0.0, radius=0.0),
    contour('sharp_turns', 'Corners of 135 and 45 degrees, which the radius cuts back by different lengths.',
            L((0, 0), (50, 0), (20, 30), (20, 60), (50, 90)), reach=[0.0, 15.0]),
    contour('own_radius', 'A radius of the contour that is not the one of the rule.', Z, radius=8.0),
    contour('quarter_arc', 'An arc between two straight pieces, given as part of the line.',
            [*L((0, 0), (30, 0)), [1, 30, 12, 12.0, -90, 0], *L((42, 12), (42, 40))]),
    contour('half_round', 'A channel with an arc of 180 degrees.',
            [*L((40, 0), (0, 0)), [1, 0, 10, 10.0, 270, 90], *L((0, 20), (40, 20))], left=False),
    contour('arc_at_end', 'The line ends in an arc: the sheet ends in the bend.',
            [*L((0, 0), (40, 0)), [1, 40, 10, 10.0, -90, 30]]),
    contour('arc_at_start', 'The line begins with an arc, outside of the panel that stands still.',
            [[1, 0, 8, 8.0, 180, 270], *L((0, 0), (35, 0), (35, 20))]),
    contour('s_shape', 'Two arcs that turn opposite ways, with a straight piece between them.',
            [*L((0, 0), (20, 0)), [1, 20, 10, 10.0, -90, 0], *L((30, 10), (30, 25)), [1, 40, 25, 10.0, 180, 90],
             *L((40, 35), (60, 35))]),
    contour('arc_at_thickness', 'An arc on the outer side whose radius is the thickness: the inner radius is 0.',
            [*L((0, 0), (20, 0)), [1, 20, 2, 2.0, -90, 0], *L((22, 2), (22, 30))]),
    contour('thin', 'A foil of half a millimetre.', Z, t=0.5, r=0.5, radius=0.5),
    contour('thick', 'A plate of a centimetre with a small radius.', Z, t=10.0, r=1.0, radius=1.0, reach=[0.0, 40.0]),
    contour('slanted_far', 'A slanted line away from the origin, and a reach that does not hold the plane of the line.',
            L((500, 300), (530, 320), (520, 350), (560, 370)), reach=[10.0, 25.0]),
    contour('straight_on', 'Two straight pieces that go on in one direction: no bend between them.',
            L((0, 0), (20, 0), (45, 0), (45, 25)), left=False),
]
