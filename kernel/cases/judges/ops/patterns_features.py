# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Patterns of features and faces: steps (join, cut, intersect) done again at places in rows, circles and so on."""
import types
from math import atan2, acos, cos, degrees, pi, radians, sin, sqrt

from judge import Case
from occt import box, common, cone, cut, cylinder, extrude, join, mirrored, moved, placed, polygon, sphere, torus
from occt import turned
from OCP.gp import gp_Pnt, gp_Trsf

# A body is a list of rows, done one after the other: [what, kind, numbers...].
# what: 0 joins, 1 cuts, 2 keeps the common room.
# kind: 0 box (size, low), 1 cylinder (from, to, r), 2 cone (from, to, r1, r2), 3 prism (low, high, x, y, x, y ...),
#       4 ball (centre, r), 5 torus (centre, axis, R, r).
JOIN, CUT, KEEP = 0, 1, 2


def block(size, low, what=JOIN):
    return [what, 0, *size, *low]


def rod(a, b, r, what=JOIN):
    return [what, 1, *a, *b, r]


def taper(a, b, r1, r2, what=JOIN):
    return [what, 2, *a, *b, r1, r2]


def prism(outline, low, high, what=JOIN):
    return [what, 3, low, high, *[x for p in outline for x in p]]


def ball(centre, r, what=JOIN):
    return [what, 4, *centre, r]


def ring(centre, axis, big, small, what=JOIN):
    return [what, 5, *centre, *axis, big, small]


def along(a, b):
    v = [y - x for x, y in zip(a, b)]
    return v, sqrt(sum(x * x for x in v))


def solid(row):
    kind, n = row[1], row[2:]
    if kind == 0:
        return box(n[:3], n[3:6])
    if kind in (1, 2):
        v, h = along(n[:3], n[3:6])
        if kind == 1:
            return cylinder(n[6], h, n[:3], v)
        return cone(n[6], n[7], h, n[:3], v)
    if kind == 3:
        points = [(n[i], n[i + 1], n[0]) for i in range(2, len(n), 2)]
        return extrude(polygon_at(points), n[1] - n[0])
    if kind == 4:
        return sphere(n[3], n[:3])
    return torus(n[6], n[7], n[:3], n[3:6])


def polygon_at(points):
    face = polygon([(x, y) for x, y, _z in points])
    return moved(face, (0, 0, points[0][2]))


def built(rows):
    body = solid(rows[0])
    for row in rows[1:]:
        body = (join, cut, common)[row[0]](body, solid(row))
    return body


def text(row):
    """The same in OpenSCAD."""
    kind, n = row[1], row[2:]
    if kind == 0:
        return 'translate(%s) cube(%s);' % (list(n[3:6]), list(n[:3]))
    if kind in (1, 2):
        v, h = along(n[:3], n[3:6])
        turn = 'rotate([0, %r, %r])' % (degrees(acos(v[2] / h)), degrees(atan2(v[1], v[0])))
        r = 'r = %r' % n[6] if kind == 1 else 'r1 = %r, r2 = %r' % (n[6], n[7])
        return 'translate(%s) %s cylinder(%s, h = %r);' % (list(n[:3]), turn, r, h)
    if kind == 3:
        points = [[n[i], n[i + 1]] for i in range(2, len(n), 2)]
        return 'translate([0, 0, %r]) linear_extrude(%r) polygon(%s);' % (n[0], n[1] - n[0], points)
    if kind == 4:
        return 'translate(%s) sphere(%r);' % (list(n[:3]), n[3])
    assert list(n[3:6]) == [0, 0, 1]
    return 'translate(%s) rotate_extrude() translate([%r, 0]) circle(%r);' % (list(n[:3]), n[6], n[7])


def program(rows):
    code = text(rows[0])
    for row in rows[1:]:
        code = '%s() { %s %s }' % (('union', 'difference', 'intersection')[row[0]], code, text(row))
    return code



def places(p):
    """Every place as a list of moves, the original first without any. A move is ('move', by), ('turn', degrees, axis,
    origin), ('mirror', normal, at) or ('grow', factor, centre)."""
    kind, n = p.how, p.spread
    if kind in ('row', 'grid'):
        ways = [(0.0, 0.0, 0.0)]
        for i in range(0, len(n), 6):
            direction, count, spacing, symmetric = n[i:i + 3], int(n[i + 3]), n[i + 4], n[i + 5]
            size = sqrt(sum(x * x for x in direction))
            before = (count - 1) // 2 if symmetric else 0
            ways = [tuple(w + x / size * spacing * k for w, x in zip(way, direction))
                    for way in ways for k in range(-before, count - before)]
        ways.sort(key=lambda w: any(w))
        found = [[('move', w)] if any(w) else [] for w in ways]
    elif kind == 'circle':
        origin, axis, count, total, symmetric = n[0:3], n[3:6], int(n[6]), n[7], n[8]
        full = abs(total) == 360
        before = (count - 1) // 2 if symmetric and not full else 0
        share = count if full else max(count - 1, 1)
        angles = sorted([total * k / share for k in range(-before, count - before)], key=lambda a: a != 0)
        found = [[('turn', a, axis, origin)] if a else [] for a in angles]
    elif kind == 'mirror':
        found = [[], [('mirror', n[3:6], n[0:3])]]
    elif kind == 'arc':
        # A circle around `centre` in a plane z = const, from the angle `start`; the original at its begin.
        centre, radius, start, count, step, turns = n[0:3], n[3], n[4], int(n[6]), n[7], n[8]
        angles = [degrees(k * step / radius) for k in range(count)]
        at = [(cos(radians(start + a)), sin(radians(start + a))) for a in angles]
        if turns:
            found = [[('turn', a, (0, 0, 1), centre)] if a else [] for a in angles]
        else:
            way = [(radius * (x - at[0][0]), radius * (y - at[0][1]), 0.0) for x, y in at]
            found = [[('move', w)] if any(w) else [] for w in way]
    else:
        # A polyline in the plane z = 0; the original at its begin.
        count, step, turns = int(n[0]), n[1], n[2]
        corners = [n[i:i + 2] for i in range(3, len(n), 2)]
        found = []
        for k in range(count):
            left, i = k * step, 0
            while True:
                a, b = corners[i], corners[i + 1]
                long = sqrt((b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2)
                # A copy at a corner already has the direction of the piece that begins there.
                if left < long - 1e-9 or i == len(corners) - 2:
                    break
                left, i = left - long, i + 1
            spot = (a[0] + (b[0] - a[0]) * left / long, a[1] + (b[1] - a[1]) * left / long)
            first = corners[0]
            turn = degrees(atan2(b[1] - a[1], b[0] - a[0]) -
                           atan2(corners[1][1] - first[1], corners[1][0] - first[0]))
            moves = []
            if turns and abs(turn) > 1e-9:
                moves.append(('turn', turn, (0, 0, 1), (*first, 0.0)))
            if k:
                moves.append(('move', (spot[0] - first[0], spot[1] - first[1], 0.0)))
            found.append(moves)
    if p.vary:
        growth, angle, centre, axis = p.vary[0], p.vary[1], p.vary[2:5], p.vary[5:8]
        found = [([('grow', 1 + growth * k, centre), ('turn', angle * k, axis, centre)] if k else []) + moves
                 for k, moves in enumerate(found)]
    return [moves for k, moves in enumerate(found) if k not in p.skip]


def moved_to(shape, moves):
    for move in moves:
        if move[0] == 'move':
            shape = moved(shape, move[1])
        elif move[0] == 'turn':
            shape = turned(shape, move[1], move[2], move[3])
        elif move[0] == 'mirror':
            shape = mirrored(shape, move[1], move[2])
        else:
            change = gp_Trsf()
            change.SetScale(gp_Pnt(*map(float, move[2])), float(move[1]))
            shape = placed(shape, change)
    return shape


def scad_moved(code, moves):
    for move in moves:
        if move[0] == 'move':
            code = 'translate(%s) %s' % (list(move[1]), code)
            continue
        at = list(move[-1])
        back = [-x for x in at]
        if move[0] == 'turn':
            what = 'rotate(%r, %s)' % (move[1], list(move[2]))
        elif move[0] == 'mirror':
            what = 'mirror(%s)' % list(move[1])
        else:
            what = 'scale(%r)' % move[1]
        code = 'translate(%s) %s translate(%s) %s' % (at, what, back, code)
    return code


def shape_of(p):
    body = built(p.base)
    for moves in places(p):
        for tool in p.tools:
            body = (join, cut, common)[tool[0]](body, moved_to(solid(tool), moves))
    return body


def code_of(p):
    code, last, more = program(p.base), None, []
    wrap = ('union', 'difference', 'intersection')
    for moves in places(p):
        for tool in p.tools:
            if tool[0] != last and more:
                code, more = '%s() { %s %s }' % (wrap[last], code, ' '.join(more)), []
            last = tool[0]
            more.append(scad_moved(text(tool), moves))
    return '%s() { %s %s }' % (wrap[last], code, ' '.join(more))


def case(name, why, base, tools, how, spread, by='tools', formula=None, skip=(), vary=(), whole=None, **more):
    """`by`: the steps are repeated with their tools, or from the faces that they have made."""
    given = dict(base=base, tools=tools, how=how, spread=list(spread), skip=list(skip), vary=list(vary), by=by)
    code = code_of(types.SimpleNamespace(**given))
    return Case(name, why, given, occt=shape_of if whole is None else lambda p: built(whole),
                scad=None if 'no_scad' in more else code, formula=formula, **more)


def row(direction, count, spacing, symmetric=0):
    return [*direction, count, spacing, symmetric]


def circle(origin, axis, count, total, symmetric=0):
    return [*origin, *axis, count, total, symmetric]


def hole(x, y, r, low=-1, high=9, what=CUT):
    return rod([x, y, low], [x, y, high], r, what)


def pocket(x, y, w, d, low, high=9, what=CUT):
    return block([w, d, high - low], [x, y, low], what)


def volume_is(volume, **more):
    return lambda p: dict(volume=volume, **more)


# A flat so far from the axis of a shaft of radius 10 ends at facets of OpenSCAD: at 7.5 degrees to both sides.
FLAT = 10 * cos(radians(7.5))
TOUCH = 'OpenSCAD warns when it writes the STL file of round walls that touch in a line'
ELL = [[0, 0], [90, 0], [90, 30], [40, 30], [40, 70], [0, 70]]
PLATE = [prism(ELL, 0, 8)]
V = 8 * (90 * 30 + 40 * 40)
SHAFT = [rod([0, 0, 0], [0, 0, 40], 10)]
DISC = [rod([0, 0, 0], [0, 0, 6], 40)]


def lens(r, apart):
    """The area that two circles of radius r have in common when their middles are `apart`."""
    return 2 * r * r * acos(apart / (2 * r)) - apart / 2 * sqrt(4 * r * r - apart * apart)


def segment(r, depth):
    """The area of a circle beyond a line at distance r - depth from its middle."""
    h = r - depth
    return r * r * acos(h / r) - h * sqrt(r * r - h * h)


CASES = [
    # Rows.
    case('row_holes_slanted', 'Round holes through an L in a slanted row.', PLATE, [hole(8, 8, 3)], 'row',
         row((5, 1, 0), 5, 15), formula=volume_is(V - 5 * pi * 9 * 8, bodies=1, faces=13)),
    case('row_blind_holes', 'Blind holes known by their faces: the cap closes each one at the top.',
         PLATE, [hole(8, 10, 3, 3)], 'row', row((1, 1, 0), 3, 14), 'faces',
         volume_is(V - 3 * pi * 9 * 5, bodies=1, faces=14)),
    case('row_pockets', 'Pockets known by their faces, along y in the upright of the L.',
         PLATE, [pocket(6, 6, 11, 7, 5)], 'row', row((0, 1, 0), 4, 15), 'faces',
         volume_is(V - 4 * 11 * 7 * 3, bodies=1, faces=28)),
    case('row_slots_open', 'Slots that are open at the side of the plate: their caps lie in two faces of it.',
         PLATE, [pocket(6, -2, 5, 14, 4)], 'row', row((1, 0, 0), 5, 17), 'faces',
         volume_is(V - 5 * 5 * 12 * 4, bodies=1)),
    case('row_countersunk', 'A countersunk hole is two tools, one after the other.',
         PLATE, [hole(10, 12, 2.5), taper([10, 12, 5], [10, 12, 9], 2.5, 6.5, CUT)], 'row', row((1, 0, 0), 5, 17),
         formula=volume_is(V - 5 * (pi * 6.25 * 8 + pi * (30.25 + 13.75 + 6.25) - pi * 6.25 * 3), bodies=1, faces=18)),
    case('row_countersunk_faces', 'The same from the faces of the countersunk hole.',
         PLATE, [hole(10, 12, 2.5), taper([10, 12, 5], [10, 12, 9], 2.5, 6.5, CUT)], 'row', row((1, 0, 0), 4, 19),
         'faces'),
    case('row_boss_with_hole', 'A boss, then a hole through boss and plate: the order of the steps matters.',
         PLATE, [hole(10, 12, 5, 8, 12, JOIN), hole(10, 12, 2, -1, 13)], 'row', row((1, 0, 0), 4, 19),
         formula=volume_is(V + 4 * (pi * 25 * 4 - pi * 4 * 12), bodies=1, faces=20)),
    case('row_bosses_overlap', 'Bosses with holes closer than their width: a later boss fills part of an earlier hole.',
         PLATE, [hole(10, 12, 5, 8, 12, JOIN), hole(10, 12, 3, -1, 13)], 'row', row((1, 0, 0), 3, 5)),
    case('row_holes_overlap', 'Holes that run into each other make one long hole with waists.',
         PLATE, [hole(10, 12, 4)], 'row', row((1, 0, 0), 4, 6),
         formula=volume_is(V - 8 * (4 * pi * 16 - 3 * lens(4, 6)), bodies=1, faces=14)),
    case('row_holes_over_border', 'The last holes of the row reach over the side of the plate.',
         PLATE, [hole(72, 12, 4)], 'row', row((1, 0, 0), 3, 10),
         formula=volume_is(V - 8 * (2 * pi * 16 + segment(4, 2)), bodies=1)),
    case('row_pockets_both_sides', 'Four pockets with the original in the middle: one more lies ahead.',
         PLATE, [pocket(30, 8, 6, 9, 5)], 'row', row((1, 0, 0), 4, 11, 1), 'faces',
         volume_is(V - 4 * 6 * 9 * 3, bodies=1, faces=28)),
    case('grid_square_holes', 'Two rows of which neither runs along an axis.',
         PLATE, [pocket(5, 4, 4, 3, -1)], 'grid', row((4, 1, 0), 3, 13) + row((1, 5, 0), 3, 14),
         formula=volume_is(V - 9 * 4 * 3 * 8, bodies=1, faces=8 + 36)),
    case('row_left_out', 'Two copies of a row are left out.',
         PLATE, [hole(8, 10, 3, 4)], 'row', row((1, 0, 0), 6, 14), skip=[2, 4],
         formula=volume_is(V - 4 * pi * 9 * 4, bodies=1, faces=16)),
    case('row_growing', 'Pockets that grow by a quarter and turn by 15 degrees from one to the next.',
         PLATE, [pocket(7, 9, 6, 4, 5)], 'row', row((1, 0, 0), 4, 20), vary=[0.25, 15, 10, 11, 8, 0, 0, 1],
         formula=volume_is(V - sum(6 * 4 * 3 * s ** 3 for s in (1, 1.25, 1.5, 1.75)), bodies=1)),
    case('grid_many_holes', 'A hundred and twenty square holes in one plate.',
         [block([250, 200, 5], [0, 0, 0])], [block([6, 4, 7], [5, 5, -1], CUT)], 'grid',
         row((1, 0, 0), 12, 20) + row((0, 1, 0), 10, 19),
         formula=volume_is(250000 - 120 * 24 * 5, bodies=1, faces=6 + 480)),
    case('row_tiny_on_huge', 'Holes of 0.4 mm in a plate of a metre.',
         [block([1000, 600, 2], [0, 0, 0])], [block([0.4, 0.4, 4], [10, 10, -1], CUT)], 'row',
         row((3, 2, 0), 20, 45), formula=volume_is(1200000 - 20 * 0.16 * 2, bodies=1, faces=86)),
    case('row_far_from_origin', 'Round blind holes more than a metre from the origin.',
         [block([80, 20, 8], [900, -700, 500])], [rod([910, -690, 503], [910, -690, 510], 4, CUT)], 'row',
         row((1, 0, 0), 4, 20), 'faces', volume_is(80 * 20 * 8 - 4 * pi * 16 * 5, bodies=1, faces=14)),
    # Around an axis.
    case('circle_bolt_holes', 'Eight holes on a circle.', DISC, [hole(30, 0, 3, -1, 7)], 'circle',
         circle((0, 0, 0), (0, 0, 1), 8, 360),
         formula=volume_is(pi * 1600 * 6 - 8 * pi * 9 * 6, bodies=1, faces=11)),
    case('circle_part_both_sides', 'Four pockets over 100 degrees with the original in the middle, turned about a '
         'point beside the middle of the disc.',
         DISC, [pocket(20, -3, 9, 6, 2, 7)], 'circle', circle((-2, 1, 0), (0, 0, 1), 4, 100, 1), 'faces'),
    case('circle_gear_gaps', 'Gaps in the rim of a disc, from their faces: each cap lies in the round side.',
         [rod([0, 0, 0], [0, 0, 8], 30)], [pocket(24, -2, 16, 4, -1, 9)], 'circle',
         circle((0, 0, 0), (0, 0, 1), 16, 360), 'faces'),
    case('circle_shaft_blind_holes', 'Blind holes into the side of a shaft: the cap is a piece of the round face.',
         SHAFT, [rod([5, 0, 20], [12, 0, 20], 3, CUT)], 'circle', circle((0, 0, 0), (0, 0, 1), 5, 360), 'faces'),
    case('circle_pins_on_shaft', 'Three pins that stand out of a shaft, each ending in its round face.',
         SHAFT, [rod([5, 0, 20], [16, 0, 20], 3, JOIN)], 'circle', circle((0, 0, 0), (0, 0, 1), 3, 360), 'faces'),
    case('circle_around_x', 'Square holes through a shaft along x, around its own axis.',
         [rod([0, 0, 0], [40, 0, 0], 10)], [block([6, 4, 14], [8, -2, 2], CUT)], 'circle',
         circle((0, 0, 0), (1, 0, 0), 3, 360)),
    case('circle_around_slanted', 'Balls scooped out around a slanted axis.',
         [ball([0, 0, 0], 20)], [ball([20, 0, 0], 4, CUT)], 'circle', circle((0, 0, 0), (1, 1, 1), 3, 360)),
    case('circle_polygon_end', 'Six flats from one slab that is intersected again and again.',
         [rod([0, 0, 0], [0, 0, 15], 10)], [block([20 + FLAT, 40, 17], [-20, -20, -1], KEEP)], 'circle',
         circle((0, 0, 0), (0, 0, 1), 6, 360),
         formula=volume_is(15 * (pi * 100 - 6 * segment(10, 10 - FLAT)), bodies=1, faces=14)),
    case('circle_growing', 'Holes on a circle that grow from one to the next.', DISC, [hole(28, 0, 2, -1, 7)],
         'circle', circle((0, 0, 0), (0, 0, 1), 7, 360), vary=[0.2, 0, 28, 0, 3, 0, 0, 1],
         formula=volume_is(pi * 1600 * 6 - sum(pi * 4 * (1 + 0.2 * k) ** 2 * 6 for k in range(7)), bodies=1,
                           faces=10)),
    # Mirrored.
    case('mirror_holes_slanted', 'A hole and a pocket of one arm of the L, mirrored to the other at 45 degrees.',
         [prism([[0, 0], [70, 0], [70, 30], [30, 30], [30, 70], [0, 70]], 0, 8)],
         [hole(55, 12, 4), pocket(40, 18, 12, 6, 5)], 'mirror', [0, 0, 0, 1, -1, 0],
         formula=volume_is(8 * (70 * 30 + 30 * 40) - 2 * (pi * 16 * 8 + 12 * 6 * 3), bodies=1, faces=20)),
    case('mirror_faces_slanted', 'The same from their faces.',
         [prism([[0, 0], [70, 0], [70, 30], [30, 30], [30, 70], [0, 70]], 0, 8)],
         [hole(55, 12, 4, 4), pocket(40, 18, 12, 6, 5)], 'mirror', [0, 0, 0, 1, -1, 0], 'faces',
         volume_is(8 * (70 * 30 + 30 * 40) - 2 * (pi * 16 * 4 + 12 * 6 * 3), bodies=1, faces=22)),
    case('mirror_boss_hole', 'A boss with a hole, mirrored.', [block([60, 24, 6], [0, 0, 0])],
         [hole(12, 12, 6, 6, 11, JOIN), hole(12, 12, 3, -1, 12)], 'mirror', [30, 0, 0, 1, 0, 0],
         formula=volume_is(60 * 24 * 6 + 2 * (pi * 36 * 5 - pi * 9 * 11), bodies=1, faces=12)),
    case('mirror_slot_over_plane', 'A slot that reaches over the plane runs into its own image.',
         [block([60, 24, 6], [0, 0, 0])], [pocket(18, 8, 16, 7, 3)], 'mirror', [30, 0, 0, 1, 0, 0], 'faces',
         volume_is(60 * 24 * 6 - 24 * 7 * 3, bodies=1, faces=11)),
    case('mirror_sloped_end', 'A slab that slopes one end off, intersected once more on the other side.',
         [block([60, 24, 10], [0, 0, 0])],
         [[KEEP, 3, -1, 11, -5, -1, 75, -1, 75, 25, -5, 25]], 'mirror', [30, 0, 0, 1, 0, 0],
         formula=volume_is(60 * 24 * 10, bodies=1, faces=6)),
    case('mirror_bevels', 'A wedge cut from one end of a plate, repeated at the other end.',
         [block([60, 24, 10], [0, 0, 0])], [[CUT, 3, -1, 11, -3, -1, 4, -1, -3, 6]], 'mirror', [30, 0, 0, 1, 0, 0],
         formula=None),
    # Along a path.
    case('along_arc_turning', 'Pockets that turn with an arc.', DISC, [pocket(26, -3, 5, 8, 3, 7)], 'arc',
         [0, 0, 0, 28, 0, 180, 5, 17, 1], 'faces'),
    case('along_arc_level', 'Pockets along an arc that keep their direction.', DISC, [pocket(26, -2, 6, 3, 3, 7)],
         'arc', [0, 0, 0, 28, 0, 180, 4, 19, 0],
         formula=volume_is(pi * 1600 * 6 - 4 * 6 * 3 * 3, bodies=1, faces=23)),
    case('along_lines_turning', 'Posts along a polyline with a corner, turning with it.',
         [block([100, 70, 4], [0, 0, 0])], [block([8, 3, 9], [8, 8.5, 3], JOIN)], 'lines',
         [6, 17, 1, 10, 10, 60, 10, 60, 60]),
]
