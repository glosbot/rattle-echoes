# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Corners of a sheet: rounded and bevelled ones, and two walls closed at their common corner."""
import math

from judge import Case
from ops.sheet_metal_help_two import (INTO, PLATE as PRISM, Arm, case_of, flat_face, occt_body, rect, scad_body, width)

X, Y = 60.0, 40.0


# Rounded and bevelled corners of the outline

def pieces_of(p):
    """The outline as lines and arcs: ('L', a, b) and ('A', centre, radius, first angle, turn), angles in radians."""
    outline = [tuple(map(float, q)) for q in p['outline']]
    chosen = [tuple(map(float, q)) for q in p['corners']]
    n, ends, arcs = len(outline), [], []
    for i, at in enumerate(outline):
        if at not in chosen:
            ends.append((at, at))
            arcs.append(None)
            continue
        ways = []
        for a, b in ((outline[i - 1], at), (at, outline[(i + 1) % n])):
            size = math.dist(a, b)
            ways.append(((b[0] - a[0]) / size, (b[1] - a[1]) / size))
        before, after = ways
        turn = math.atan2(before[0] * after[1] - before[1] * after[0], before[0] * after[0] + before[1] * after[1])
        if p['how'] == 'round':
            back = [p['size'][0] * math.tan(abs(turn) / 2)] * 2
        else:
            back = p['size']
        start = (at[0] - before[0] * back[0], at[1] - before[1] * back[0])
        stop = (at[0] + after[0] * back[1], at[1] + after[1] * back[1])
        ends.append((start, stop))
        if p['how'] == 'round':
            r, side = p['size'][0], math.copysign(1, turn)
            c = (start[0] - before[1] * r * side, start[1] + before[0] * r * side)
            arcs.append(('A', c, r, math.atan2(start[1] - c[1], start[0] - c[0]), turn))
        else:
            arcs.append(('L', start, stop))
    found = []
    for i in range(n):
        if arcs[i]:
            found.append(arcs[i])
        found.append(('L', ends[i][1], ends[(i + 1) % n][0]))
    return found


def segments(found, turned=False):
    """For `flat_face`; `turned` by a quarter turn to the left, into the frame of a flange."""
    spin = (lambda q: (-q[1], q[0])) if turned else (lambda q: q)
    add = 90 if turned else 0
    out = []
    for piece in found:
        if piece[0] == 'L':
            out.append(('L', spin(piece[1]), spin(piece[2])))
        else:
            _, c, r, a, turn = piece
            out.append(('A', spin(c), r, math.degrees(a) + add, math.degrees(a + turn) + add))
    return out


def scad_outline(outline):
    parts = []
    for piece in outline:
        if piece[0] == 'L':
            parts.append('[[%r, %r]]' % piece[1])
        else:
            _, c, r, a, b = piece
            parts.append('let(n = max(1, round($fn * %r / 360))) [for (k = [0 : n - 1]) let(q = %r + %r * k / n) '
                         '[%r + %r * cos(q), %r + %r * sin(q)]]' % (abs(b - a), a, b - a, c[0], r, c[1], r))
    return 'concat(%s)' % ', '.join(parts)


def plate_case(name, why, outline, corners, how, size, **more):
    given = dict(t=2, outline=[list(q) for q in outline], corners=[list(q) for q in corners], how=how,
                 size=list(size), flange=0)

    def formula(p):
        area = 0.0
        for piece in pieces_of(given):
            if piece[0] == 'L':
                a, b = piece[1], piece[2]
                area += (a[0] * b[1] - a[1] * b[0]) / 2
            else:
                _, c, r, start, turn = piece
                a = (c[0] + r * math.cos(start), c[1] + r * math.sin(start))
                b = (c[0] + r * math.cos(start + turn), c[1] + r * math.sin(start + turn))
                area += (a[0] * b[1] - a[1] * b[0]) / 2 + r * r / 2 * (turn - math.sin(turn))
        return {'volume': area * 2}

    def occt(p):
        from occt import extrude
        return extrude(flat_face(segments(pieces_of(given))), 2)

    def scad():
        return PRISM + 'plate_(%s, 0, 2);' % scad_outline(segments(pieces_of(given)))
    return Case(name, why, given, occt=occt, scad=scad, formula=formula, **more)


def flange_case(name, why, how, size, angle=90, height=20):
    """A plate with a flange at x = 60 whose two far corners are changed."""
    t, r, k = 2, 3, 0.44
    given = dict(t=t, r=r, k=k, how=how, size=list(size), flange=[angle, height])
    back = (r + t) * math.tan(math.radians(angle) / 2)
    start, w = X - back, width(angle, r, t, k)
    end = start + w + height - back

    def leg(low):
        outline = [(start + w, 0.0), (end, 0.0), (end, Y), (start + w, Y)]
        found = pieces_of(dict(how=how, size=list(size), outline=outline, corners=[outline[1], outline[2]]))
        move = lambda q: (low, q[1]) if q[0] == start + w else q
        return [(piece[0], move(piece[1]), move(piece[2])) if piece[0] == 'L' else piece for piece in found]

    def arms():
        base = Arm([rect(-Y, 0, 0, start)], [], (0, 0, -90))
        bend = Arm([rect(-Y, start, 0, start + w), flat_face(segments(leg(start + w), True))],
                   [(start, w, angle, r)], (0, 0, -90))
        return [base, bend]

    def formula(p):
        cut_off = (1 - math.pi / 4) * size[0] ** 2 if how == 'round' else size[0] * size[1] / 2
        strip = w * Y * t * (r + t / 2) * math.radians(angle) / w
        return {'volume': (start + height - back) * Y * t + strip - 2 * cut_off * t}

    def scad():
        axis = t + r
        move = 'translate([0, %r, %r]) rotate([%r, 0, 0]) translate([0, %r, %r]) ' % (start, axis, angle,
                                                                                    -start - w, -axis)
        bent = scad_body([arms()[0], Arm([rect(-Y, start, 0, start + w + INTO)], [(start, w, angle, r)], (0, 0, -90))], t)
        return bent[:-1] + '  rotate([0, 0, -90]) %splate_(%s, 0, %r);\n}' % (
            move, scad_outline(segments(leg(start + w), True)), t)
    return Case(name, why, given, occt=lambda p: occt_body(arms(), t), scad=scad, formula=formula)


# Two walls closed at their common corner

def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def unit(a):
    size = math.sqrt(dot(a, a))
    return tuple(x / size for x in a)


def walls(g):
    """Both walls from their planes: the plate of 60 x 40 has flanges at x = 60 and at y = 0, closed at (60, 0)."""
    t, r, k, angle, height = g['t'], g['r'], g['k'], g['angle'], g['height']
    a = math.radians(angle)
    back = (r + t) * math.tan(a / 2)
    clear = max(t / 2, 0.02)
    w, leg = width(angle, r, t, k), height - back
    out, up = (r + t) * math.sin(a), (r + t) * (1 - math.cos(a))
    # for each wall: the way along it, the normal of its inner side, where its leg begins on the inner side
    ways = [(math.cos(a), 0, math.sin(a)), (0, -math.cos(a), math.sin(a))]
    normals = [(-math.sin(a), 0, math.cos(a)), (0, math.sin(a), math.cos(a))]
    feet = [(X - back + out, 0, up), (0, back - out, up)]
    starts = [tuple(f + t * n for f, n in zip(foot, normal)) for foot, normal in zip(feet, normals)]
    along = unit(cross(*normals))
    along = along if along[2] > 0 else tuple(-x for x in along)
    # a point of the line where both inner sides cross, at the height of the first leg's start
    height0 = starts[0][2] + t
    s = (height0 - starts[0][2]) / ways[0][2]
    x = starts[0][0] + s * ways[0][0]
    s2 = (height0 - starts[1][2]) / ways[1][2]
    point = (x, starts[1][1] + s2 * ways[1][1], height0)
    into = []
    for normal, wanted in zip(normals, [(0, 1, 0), (-1, 0, 0)]):
        way = unit(cross(along, normal))
        into.append(way if dot(way, wanted) > 0 else tuple(-v for v in way))
    theta = math.acos(dot(*into))
    lean = t * max(0.0, dot(*normals))
    if g['kind'] == 'meet':
        froms = [g['gap'] / (2 * math.sin(theta / 2))] * 2
    else:
        froms = [-g['share'] * (t - lean) / math.sin(theta), (g['gap'] + lean) / math.sin(theta)]
        if g['order']:
            froms.reverse()
    sides = []
    for i, axis in ((0, 1), (1, 0)):
        def at(v, i=i, axis=axis):
            """Where the end line of wall i is, v along the leg from its start."""
            p = [q + froms[i] * e for q, e in zip(point, into[i])]
            q = [u + e for u, e in zip(p, along)]
            vp, vq = [dot([c - f for c, f in zip(z, starts[i])], ways[i]) for z in (p, q)]
            return p[axis] + (q[axis] - p[axis]) * (v - vp) / (vq - vp)
        sides.append((at(0.0), at(leg)))
    return back, clear, w, leg, sides


def corner_arms(g):
    t, r, angle = g['t'], g['r'], g['angle']
    back, clear, w, leg, sides = walls(g)
    start = X - back
    base = Arm([rect(-Y, 0, -back, start)], [], (0, 0, -90))
    (y0, y1), (x0, x1) = sides
    one = [rect(-Y, start, -(back + clear), start + w),
           [(-Y, start + w), (-y0, start + w), (-y1, start + w + leg), (-Y, start + w + leg)]]
    begin = -back
    two = [rect(-(start - clear), begin, 0, begin + w),
           [(-x0, begin + w), (0, begin + w), (0, begin + w + leg), (-x1, begin + w + leg)]]
    return [base, Arm(one, [(start, w, angle, r)], (0, 0, -90)), Arm(two, [(begin, w, angle, r)], (0, 0, 180))]


def corner(name, why, kind, gap, share=0, order=0, angle=90, height=20, r=3, t=2, **more):
    given = dict(t=t, r=r, k=0.44, angle=angle, height=height, kind=kind, gap=gap, share=share, order=order)
    return case_of(name, why, given, corner_arms, **more)


PLATE = [(0, 0), (60, 0), (60, 40), (0, 40)]
ELL = [(0, 0), (60, 0), (60, 20), (30, 20), (30, 40), (0, 40)]
DENT = [(0, 0), (60, 0), (60, 40), (40, 40), (30, 25), (20, 40), (0, 40)]

CASES = [
    plate_case('rounded', 'All four corners of a plate rounded.', PLATE, PLATE, 'round', [6]),
    plate_case('rounded_inward', 'An inward corner and two outward ones.', ELL, [(30, 20), (60, 20), (30, 40)],
               'round', [5]),
    plate_case('rounded_dent', 'Corners beside a notch that are not square.', DENT, [(40, 40), (30, 25), (20, 40)],
               'round', [3]),
    plate_case('bevelled', 'Two corners bevelled, with different lengths on both sides.', PLATE, [(60, 0), (0, 40)],
               'bevel', [10, 4]),
    plate_case('bevelled_inward', 'A bevel in an inward corner adds material.', ELL, [(30, 20), (60, 0)], 'bevel',
               [6, 6]),
    plate_case('bevelled_dent', 'Bevels on slanted sides.', DENT, [(40, 40), (30, 25)], 'bevel', [5, 3]),
    flange_case('flange_rounded', 'The far corners of a flange rounded: the folded leg has two arcs.', 'round', [5]),
    flange_case('flange_bevelled', 'The far corners of a leaning flange bevelled.', 'bevel', [6, 6], angle=60),
    corner('meet', 'Two upright walls with a gap between their inner edges.', 'meet', 1.0),
    corner('meet_narrow', 'A narrow gap of 0.1 mm.', 'meet', 0.1),
    corner('overlap_full', 'The first wall covers the whole end of the second.', 'overlap', 0.5, share=1),
    corner('overlap_part', 'It covers 0.4 of it.', 'overlap', 0.3, share=0.4),
    corner('overlap_none', 'It ends at the inner side of the second.', 'overlap', 1.5, share=0),
    corner('overlap_swapped', 'The other wall covers.', 'overlap', 0.5, share=1, order=1),
    corner('meet_leaning', 'Walls that lean outwards at 60 degrees: the sides lean too.', 'meet', 0.8, angle=60),
    corner('overlap_leaning', 'Leaning walls, one covering the other.', 'overlap', 0.5, share=1, angle=60),
    corner('overlap_leaning_part', 'The same with a share of 0.3, the other one covering.', 'overlap', 0.4,
           share=0.3, order=1, angle=60),
    corner('meet_inward', 'Walls at 120 degrees, leaning back over the plate.', 'meet', 1.0, angle=120, height=24),
]
