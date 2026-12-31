# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Flanges: flat sheet with flanges at its edges, alone and as trays with closed corners.

Everything is built from the numbers of the case: the plate as a prism from which the strips that the bends take and the
relief cuts are taken away, each bend as a prism of a ring sector along the edge, each leg as a flat piece behind it. For
trays the corners come from their description: both bends end half a gap before the point where their bend lines cross,
and the sides of the walls are cut square to the sheet, so far from the line where the inner faces cross that the gap
between their inner edges is the one asked for.
"""
import math

from judge import Case
from occt import box, cut, cylinder, extrude, join, moved, polygon

from ops.sheet_metal_help import (EPS, SCAD_LIB, SIDE, add, edge_place, fuse, mul, numbers, occ, prism_occ, prism_scad, scad,
                                  unit, walk)

K = 0.44


def tan(a):
    return math.tan(math.radians(a))


def setback(p):
    a, r, t = abs(p['angle']), p['r'], p['t']
    return {'Adjacent': 0.0, 'Inside': (r + t) * tan(a / 2) if a < 180 else 0.0,
            'Outside': r * tan(a / 2) if a < 180 else 0.0,
            'Tangent': r + t if a >= 90 else (r + t) * math.sin(math.radians(a))}[p['position']]


def leg_length(p):
    a, r, t = abs(p['angle']), p['r'], p['t']
    less = {'Leg': 0.0, 'Inner': r, 'Outer': r + t}[p['datum']]
    return p['height'] - (less * tan(a / 2) if less else 0.0)


def span(p, length):
    """From where to where along the edge, counted from its end."""
    kind, by = p['extent'], p['by']
    if kind == 'Full':
        return 0.0, length
    if kind == 'Middle':
        return (length - by[0]) / 2, (length + by[0]) / 2
    return by[1], length - by[0]


def reliefs(p, place, range_, back):
    """The cuts beside the bend, in the flat plate, a little over its border: lists of corners, and the circles of round ones."""
    shape, (width, depth) = p['relief'], p['relief_size']
    polys, discs = [], []
    deep = -back - depth
    for u, side in ((range_[0], -1), (range_[1], 1)):
        far, mid = u + side * width, u + side * width / 2
        at = lambda uu, v: list(place.at(uu, v + back, 0)[:2])     # v counts from the edge
        if shape == 'Straight':
            polys.append([at(u, deep), at(far, deep), at(far, 1), at(u, 1)])
        elif shape == 'Pointed':
            polys.append([at(u, 1), at(u, -back), at(mid, deep), at(far, -back), at(far, 1)])
        elif shape == 'Round':
            ground = deep + width / 2
            polys.append([at(u, ground), at(far, ground), at(far, 1), at(u, 1)])
            discs.append([*at(mid, ground), width / 2])
    return polys, discs


def plate_of(p):
    """The flat plate with its holes, its corners rounded with the radius `round`."""
    corners, rad, t = p['outline'], p.get('round', 0), p['t']
    if not rad:
        return extrude(polygon(corners), t)
    # Of a rectangle with rounded corners: two boxes and four cylinders
    xs, ys = [c[0] for c in corners], [c[1] for c in corners]
    x0, x1, y0, y1 = min(xs), max(xs), min(ys), max(ys)
    parts = [box((x1 - x0 - 2 * rad, y1 - y0, t), (x0 + rad, y0, 0)),
             box((x1 - x0, y1 - y0 - 2 * rad, t), (x0, y0 + rad, 0))]
    parts += [cylinder(rad, t, (x, y, 0)) for x in (x0 + rad, x1 - rad) for y in (y0 + rad, y1 - rad)]
    return fuse(parts)


def plate_scad(p):
    corners, rad = p['outline'], p.get('round', 0)
    if not rad:
        return 'linear_extrude(t) polygon(outline);'
    xs, ys = [c[0] for c in corners], [c[1] for c in corners]
    centres = [[x, y] for x in (min(xs) + rad, max(xs) - rad) for y in (min(ys) + rad, max(ys) - rad)]
    return 'linear_extrude(t) hull() for (c = %s) translate(c) circle(round);' % numbers(centres)


def one(p):
    """The plate, the cuts that are made in it, and the flange as (pieces, place, u0, u1)."""
    edge = p['edge']
    start, end = edge[:2], edge[2:]
    back = setback(p)
    place = edge_place(start, end, back)
    u0, u1 = span(p, math.dist(start, end))
    polys, discs = reliefs(p, place, (u0, u1), back)
    if back > 0:        # over the border of the plate, and beside it into the reliefs
        aside = p['relief_size'][0] / 2 if polys else 0.0
        polys.append([list(place.at(u, v, 0)[:2])
                      for u, v in ((u0 - aside, 0), (u1 + aside, 0), (u1 + aside, back + 1), (u0 - aside, back + 1))])
    pieces = walk(p['t'], [[p['angle'], p['r'], leg_length(p)]])
    return polys, discs, (pieces, place, u0, u1)


def occt_one(p):
    p = dict(vars(p))
    polys, discs, (pieces, place, u0, u1) = one(p)
    t = p['t']
    body = plate_of(p)
    tools = [moved(extrude(polygon(q), t + 2), (0, 0, -1)) for q in polys]
    tools += [cylinder(r, t + 2, (x, y, -1)) for x, y, r in discs + p.get('holes', [])]
    if 'window' in p:
        x0, y0, x1, y1 = p['window']
        tools.append(box((x1 - x0, y1 - y0, t + 2), (x0, y0, -1)))
    for tool in tools:
        body = cut(body, tool)
    return fuse([body, occ(t, pieces, place, u0, u1, p.get('lean', (0, 0)))])


def scad_one(p):
    polys, discs, (pieces, place, u0, u1) = one(p)
    text = SCAD_LIB + 'union() {\ndifference() {\n' + plate_scad(p) + '\n'
    text += ''.join('translate([0, 0, -1]) linear_extrude(t + 2) polygon(%s);\n' % numbers(q) for q in polys)
    text += ''.join('translate([%r, %r, -1]) cylinder(r = %r, h = t + 2);\n' % (x, y, r)
                    for x, y, r in discs + p.get('holes', []))
    if 'window' in p:
        x0, y0, x1, y1 = p['window']
        text += 'translate([%r, %r, -1]) cube([%r, %r, t + 2]);\n' % (x0, y0, x1 - x0, y1 - y0)
    return text + '}\n' + scad(p['t'], pieces, place, u0, u1, p.get('lean', (0, 0))) + '\n}'


def area(corners):
    return abs(sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(corners, corners[1:] + corners[:1]))) / 2


def by_hand(p):
    """Plate, sector and leg, for a flange whose cuts lie within the plate and do not overlap anything."""
    p = dict(vars(p))
    t, r, a = p['t'], p['r'], math.radians(abs(p['angle']))
    start, end = p['edge'][:2], p['edge'][2:]
    u0, u1 = span(p, math.dist(start, end))
    width, back, length = u1 - u0, setback(p), leg_length(p)
    volume = area(p['outline']) * t - width * back * t
    volume -= sum(math.pi * h[2] ** 2 for h in p.get('holes', [])) * t
    volume += width * a * (r + t / 2) * t
    lean = p.get('lean', (0, 0))
    volume += t * length * (width - length * (tan(lean[0]) + tan(lean[1])) / 2)
    return {'volume': volume, 'bodies': 1}


RECT = [[0, 0], [60, 0], [60, 40], [0, 40]]
RIGHT = [60, 0, 60, 40]


def flange(name, why, formula=True, **given):
    p = dict(t=2.0, r=3.0, outline=RECT, edge=RIGHT, angle=90, height=20.0, datum='Outer', position='Inside',
             extent='Full', by=[0, 0], relief='Straight', relief_size=[2.0, 1.0])
    p.update(given)
    text = lambda: scad_one(p)
    return Case(name, why, p, occt=occt_one, scad=text(), formula=by_hand if formula else None)


# The flat sheet alone

def occt_flat(p):
    p = dict(vars(p))
    body = plate_of(p)
    for x, y, r in p.get('holes', []):
        body = cut(body, cylinder(r, p['t'] + 2, (x, y, -1)))
    if 'window' in p:
        x0, y0, x1, y1 = p['window']
        body = cut(body, box((x1 - x0, y1 - y0, p['t'] + 2), (x0, y0, -1)))
    return fuse([body])


def scad_flat(p):
    text = 'difference() {\n' + plate_scad(p) + '\n'
    text += ''.join('translate([%r, %r, -1]) cylinder(r = %r, h = t + 2);\n' % tuple(h) for h in p.get('holes', []))
    if 'window' in p:
        x0, y0, x1, y1 = p['window']
        text += 'translate([%r, %r, -1]) cube([%r, %r, t + 2]);\n' % (x0, y0, x1 - x0, y1 - y0)
    return text + '}'


def flat(name, why, formula=None, **given):
    p = dict(t=2.0, outline=RECT)
    p.update(given)
    return Case(name, why, p, occt=occt_flat, scad=scad_flat(p), formula=formula)


def flat_by_hand(p):
    holes = sum(math.pi * h[2] ** 2 for h in getattr(p, 'holes', []))
    x0, y0, x1, y1 = getattr(p, 'window', [0, 0, 0, 0])
    rad = getattr(p, 'round', 0)
    return {'volume': (area(p.outline) - (4 - math.pi) * rad ** 2 - holes - (x1 - x0) * (y1 - y0)) * p.t, 'bodies': 1}


# Trays: a convex plate with a flange at every side

def inward(a, b):
    """The unit vector to the left of the way from a to b."""
    u = unit((b[0] - a[0], b[1] - a[1]))
    return (-u[1], u[0])


def tray_parts(p):
    """The flat plate (a polygon and the holes of the corner reliefs), and for each wall its bend and its leg."""
    corners, t, r, angle, gap = p['outline'], p['t'], p['r'], p['angle'], p['gap']
    n = len(corners)
    back, length, clear = setback(p), leg_length(p), gap / 2
    half = []       # half of the inner angle at each corner
    for i in range(n):
        a = unit((corners[i - 1][0] - corners[i][0], corners[i - 1][1] - corners[i][1]))
        b = unit((corners[(i + 1) % n][0] - corners[i][0], corners[(i + 1) % n][1] - corners[i][1]))
        half.append(math.acos(a[0] * b[0] + a[1] * b[1]) / 2)
    at = []         # where the bend lines of the two sides of a corner cross
    for i in range(n):
        to = unit(add(inward(corners[i - 1], corners[i]), inward(corners[i], corners[(i + 1) % n])))
        at.append([corners[i][k] + to[k] * back / math.sin(half[i]) for k in (0, 1)])
    walls = []
    for i in range(n):
        start, end = corners[i], corners[(i + 1) % n]
        place = edge_place(start, end, back)
        size = math.dist(start, end)
        d_end, d_start = back / math.tan(half[(i + 1) % n]), back / math.tan(half[i])
        pieces = walk(t, [[angle, r, length]])
        walls.append(dict(place=place, u0=d_end + clear, u1=size - d_start - clear, bend=pieces[0], leg=pieces[1]))
    # The inner plane of each leg: a point and a normal. Up, the inner side is the upper one; down, the underside
    for w in walls:
        _, q, d, up, _ = w['leg']
        inner = add(q, mul(up, t)) if angle > 0 else q
        w['point'] = w['place'].at(0, *inner)
        w['along'] = add(mul(w['place'].v, d[0]), mul(w['place'].w, d[1]))
        w['normal'] = add(mul(w['place'].v, up[0]), mul(w['place'].w, up[1]))
        w['centre'] = add(w['place'].at((w['u0'] + w['u1']) / 2, *inner), mul(w['along'], length / 2))
        w['ends'] = {}
    for i in range(n):
        first, second = walls[i - 1], walls[i]      # the wall that ends at corner i, and the one that begins there
        if p['corner'] == 'None':
            continue
        line = unit(cross(first['normal'], second['normal']))
        across = cross(line, first['normal'])
        k = dot(sub(second['point'], first['point']), second['normal']) / dot(across, second['normal'])
        q = add(first['point'], mul(across, k))
        ways = []
        for w in (first, second):
            way = unit(cross(line, w['normal']))
            ways.append(way if dot(sub(w['centre'], q), way) > 0 else mul(way, -1))
        if p['corner'] == 'Meet':
            theta = math.acos(max(-1, min(1, dot(*ways))))
            fronts = [gap / (2 * math.sin(theta / 2))] * 2
        else:                                       # walls at right angles: the first goes on over the second
            fronts = [-p['share'] * t, gap]
        for w, way, from_, key in ((first, ways[0], fronts[0], 'low'), (second, ways[1], fronts[1], 'high')):
            w['ends'][key] = (add(q, mul(way, from_)), line)
    holes = []
    for i in range(n):
        if p['relief_corner'] == 'Square':
            s = p['size'] / 2
            u = unit((corners[i][0] - corners[i - 1][0], corners[i][1] - corners[i - 1][1]))
            v = (u[1], -u[0])
            holes.append(('square', [[at[i][k] + x * u[k] + y * v[k] for k in (0, 1)]
                                     for x, y in ((-s, -s), (s, -s), (s, s), (-s, s))]))
        elif p['relief_corner'] == 'Round':
            holes.append(('round', [*at[i], p['size'] / 2]))
    if back == 0:
        # Each bend ends within its edge, short of the corner: the relief of the rule beside it, as wide as the sheet is
        # thick and half as deep
        for w in walls:
            for u, far in ((w['u0'], w['u0'] - t), (w['u1'], w['u1'] + t)):
                holes.append(('square', [list(w['place'].at(uu, v, 0)[:2])
                                         for uu, v in ((u, 1), (far, 1), (far, -t / 2), (u, -t / 2))]))
    return at, holes, walls, back, length


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def sub(a, b):
    return tuple(x - y for x, y in zip(a, b))


def wall_corners(p, w, length, tongue=False):
    """The outline of the flat leg of a wall on its underside, and its thickness as a vector. The tongue is for OpenSCAD."""
    _, q, d, up, _ = w['leg']
    place = w['place']

    def u_at(key, s, plain):
        """Where the side line lies along the edge, at the distance s from the end of the bend."""
        if key not in w['ends']:
            return plain
        point, line = w['ends'][key]
        k = (s - dot(sub(point, w['point']), w['along'])) / dot(line, w['along'])
        return dot(sub(add(point, mul(line, k)), place.origin), place.u)

    def ends(s):
        return u_at('low', s, w['u0']), u_at('high', s, w['u1'])

    (low, high), (far_low, far_high) = ends(0), ends(length)
    # A tongue back into the end of the bend, and a hair beside it where the leg is wider: both only touch nowhere
    u0, u1 = max(low, w['u0'] - SIDE), min(high, w['u1'] + SIDE)
    foot = [(u0, 0), (u0, -EPS), (u1, -EPS), (u1, 0)] if tongue else []
    outline = [(low, 0), *foot, (high, 0), (far_high, length), (far_low, length)]
    outline = [q for i, q in enumerate(outline) if math.dist(q, outline[i - 1]) > 1e-9]
    return [place.at(u, *add(q, mul(d, s))) for u, s in outline], add(mul(place.v, up[0] * p['t']),
                                                                       mul(place.w, up[1] * p['t']))


def bend_scraps(p, walls):
    """For a square corner relief that reaches into the bends: what it takes from them, as (wall, angle, u0, u1)."""
    if p['relief_corner'] != 'Square' or p['size'] / 2 <= p['gap'] / 2:
        return []
    s, a = p['size'] / 2, abs(p['angle'])
    width = math.radians(a) * (p['r'] + K * p['t'])
    by = a * s / width
    assert s < width
    back = setback(p)
    scraps = []
    for w in walls:
        size = w['u1'] + back + p['gap'] / 2            # for right angles
        d = back
        scraps.append((w, by, d + p['gap'] / 2 - 1e-3, d + s))
        scraps.append((w, by, size - d - s, size - d - p['gap'] / 2 + 1e-3))
    return scraps


def scrap_pieces(p, w, by):
    """The first part of the bend of a wall, a little wider than its ring on both sides."""
    _, centre, r_in, r_out, first, angle = w['bend']
    sign = 1 if angle > 0 else -1
    return [('bend', centre, r_in - 0.01, r_out + 0.01, first - 0.01 * sign, sign * by + 0.01 * sign)]


def occt_tray(p):
    p = dict(vars(p))
    at, holes, walls, _back, length = tray_parts(p)
    t = p['t']
    plate = extrude(polygon(at), t)
    for kind, q in holes:
        tool = moved(extrude(polygon(q), t + 2), (0, 0, -1)) if kind == 'square' else cylinder(q[2], t + 2, (q[0], q[1], -1))
        plate = cut(plate, tool)
    bends = [occ(t, [w['bend']], w['place'], w['u0'], w['u1']) for w in walls]
    for w, by, u0, u1 in bend_scraps(p, walls):
        i = walls.index(w)
        bends[i] = cut(bends[i], occ(t, scrap_pieces(p, w, by), w['place'], u0, u1))
    return fuse([plate, *bends, *[prism_occ(*wall_corners(p, w, length)) for w in walls]])


def scad_tray(p):
    at, holes, walls, _back, length = tray_parts(p)
    t = p['t']
    text = SCAD_LIB + 'union() {\ndifference() {\nlinear_extrude(t) polygon(%s);\n' % numbers(at)
    for kind, q in holes:
        if kind == 'square':
            text += 'translate([0, 0, -1]) linear_extrude(t + 2) polygon(%s);\n' % numbers(q)
        else:
            text += 'translate([%r, %r, -1]) cylinder(r = %r, h = t + 2);\n' % tuple(q)
    text += '}\n'
    scraps = bend_scraps(p, walls)
    for w in walls:
        bend = scad(t, [w['bend']], w['place'], w['u0'], w['u1'])
        away = ''.join(scad(t, scrap_pieces(p, w, by), w['place'], u0, u1) + '\n'
                       for other, by, u0, u1 in scraps if other is w)
        text += 'difference() {\n%s\n%s}\n' % (bend, away) if away else bend + '\n'
        text += prism_scad(*wall_corners(p, w, length, True)) + '\n'
    return text + '}'


def tray(name, why, formula=None, **given):
    p = dict(t=1.0, r=1.0, outline=[[0, 0], [60, 0], [60, 40], [0, 40]], angle=90, height=12.0, datum='Outer',
             position='Inside', gap=1.0, corner='Meet', share=1.0, relief_corner='Plain', size=0.0)
    p.update(given)
    return Case(name, why, p, occt=occt_tray, scad=scad_tray(p), formula=formula)


def open_tray(p):
    """Walls that stay as wide as their bends: nothing is closed at the corners."""
    p = dict(vars(p))
    t, r, a = p['t'], p['r'], math.radians(p['angle'])
    back, length = setback(p), leg_length(p)
    widths = [60 - 2 * back - p['gap'], 40 - 2 * back - p['gap']] * 2
    return {'volume': (60 - 2 * back) * (40 - 2 * back) * t + sum(w * (a * (r + t / 2) * t + t * length) for w in widths),
            'bodies': 1}


def hexagon(size):
    return [[size * math.cos(math.radians(60 * i)), size * math.sin(math.radians(60 * i))] for i in range(6)]


HOLES = [[18.0, 12.0, 4.0], [30.0, 27.0, 6.0]]

CASES = [
    flange('quarter_up', 'A quarter bend up that keeps the size of the plate, measured outside.'),
    flange('thirty_down', 'A shallow bend down that begins in the edge: the sheet must turn to its underside.',
           angle=-30, position='Adjacent', datum='Leg'),
    flange('past_quarter_tangent', 'A bend by 135 degrees whose outermost place lies above the edge.',
           angle=135, position='Tangent', datum='Leg'),
    flange('outside_inner_datum', 'The inner corner lies in the edge and the height is measured inside.',
           position='Outside', datum='Inner'),
    flange('down_135_inner', 'Down by 135 degrees, measured from the corner of the inner sides, far beyond the sheet.',
           angle=-135, position='Adjacent', datum='Inner', height=30.0),
    flange('middle_straight', 'A flange on the middle of the edge: rectangular reliefs beside the bend.',
           formula=False, extent='Middle', by=[20.0, 0], relief_size=[3.0, 2.0]),
    flange('offsets_round', 'A flange between two offsets with reliefs that end in half circles.',
           formula=False, extent='Offsets', by=[8.0, 14.0], relief='Round', relief_size=[3.0, 3.0]),
    flange('offsets_pointed_down', 'Down, with pointed reliefs, and the inner corner in the edge.',
           formula=False, angle=-90, position='Outside', extent='Offsets', by=[10.0, 6.0], relief='Pointed',
           relief_size=[3.0, 2.0]),
    flange('adjacent_reliefs', 'A bend in the edge of part of the sheet: its reliefs are cut all the same.',
           formula=False, position='Adjacent', datum='Leg', extent='Middle', by=[18.0, 0]),
    flange('sharp_fold', 'An inner radius of 0: the ring of the bend is a quarter of a disc.',
           r=0.0, angle=90, position='Adjacent', datum='Leg', height=10.0),
    flange('leaning_sides', 'The two sides of the leg lean, by different angles.',
           position='Adjacent', datum='Leg', height=15.0, lean=[10.0, 25.0]),
    flange('holes_and_round_corners', 'A flange on a plate with holes and round corners: the edge is what is straight.',
           formula=False, round=6.0, holes=HOLES, edge=[60, 6, 60, 34], angle=60, position='Adjacent', datum='Leg',
           extent='Offsets', by=[4.0, 4.0]),
    flange('hole_edge', 'A flange at the edge of a rectangular hole, bent into the hole.', formula=False,
           outline=[[0, 0], [80, 0], [80, 60], [0, 60]], window=[20, 15, 50, 45], edge=[20, 15, 20, 45],
           position='Adjacent',
           datum='Leg', height=8.0, angle=75, extent='Middle', by=[14.0, 0]),
    flange('far_from_origin', 'The same sheet far from the origin: nothing may depend on where it lies.',
           outline=[[1000, -2000], [1060, -2000], [1060, -1960], [1000, -1960]],
           edge=[1060, -2000, 1060, -1960], holes=[[1020.0, -1980.0, 5.0]], angle=-45, position='Adjacent',
           datum='Leg'),
    flange('small_on_large', 'A tab of a few millimetres on a large plate.', formula=False,
           t=1.0, r=3.0, outline=[[0, 0], [200, 0], [200, 150], [0, 150]], edge=[200, 0, 200, 150],
           height=3.0, datum='Leg', extent='Middle', by=[4.0, 0], relief_size=[1.0, 0.5]),
    tray('tray_open', 'Four flanges whose corners are not closed: each bend ends half a gap before the corner.',
         formula=open_tray, corner='None'),
    tray('tray_meet', 'A tray whose walls meet at the corners with a gap between their inner edges.'),
    tray('tray_meet_square', 'Meeting walls and a square cut at each corner that reaches into the bends.',
         relief_corner='Square', size=3.0, gap=1.0),
    tray('tray_overlap_round', 'The first wall of each corner covers the second one; a round hole in the plate.',
         corner='Overlap', share=1.0, gap=0.6, relief_corner='Round', size=0.6),
    tray('tray_overlap_half', 'Overlap by half a thickness, downwards.', corner='Overlap', share=0.5, gap=0.4,
         angle=-90),
    tray('tray_sixty', 'Walls at 60 degrees: the sides of the walls lean.', angle=60, datum='Leg', height=10.0,
         position='Adjacent', gap=1.2),
    tray('hexagon', 'Six walls round a hexagon, meeting with a gap.', outline=hexagon(30.0), datum='Leg',
         height=10.0, gap=0.8),
    flat('flat_slanted_holes', 'A sheet with a slanted outline and two holes.', flat_by_hand,
         outline=[[0, 0], [70, 0], [55, 45], [10, 35]], holes=[[20.0, 12.0, 4.0], [42.0, 20.0, 6.0]]),
    flat('flat_round_corners', 'Round corners and a rectangular hole.', flat_by_hand, round=8.0,
         window=[15.0, 10.0, 40.0, 25.0]),
    flat('flat_far', 'A thin sheet far from the origin.', flat_by_hand, t=0.5,
         outline=[[10000, -20000], [10060, -20000], [10060, -19960], [10000, -19960]],
         window=[10010.0, -19990.0, 10030.0, -19975.0]),
    flat('flat_tiny_on_huge', 'A window of a tenth of a millimetre in a plate of two metres.', flat_by_hand, t=1.0,
         outline=[[0, 0], [2000, 0], [2000, 1500], [0, 1500]], window=[1000.0, 700.0, 1000.125, 700.125]),
]
