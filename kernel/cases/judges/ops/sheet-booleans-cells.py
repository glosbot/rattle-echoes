# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Cells: every cell between solids, some cells joined to one body, and cells sorted into materials.

Parameters: `n` bodies, each a word `k0` (block, ball, pin, cone) with its numbers `b0`: block size and lowest corner,
ball radius and centre, pin radius, height, foot and direction, cone two radii, height, foot and direction. A choice is
a word `take-avoid` with the numbers of the bodies, several with commas; `base` is a place near the bodies.
"""
import itertools

import numpy as np
from OCP.BOPAlgo import BOPAlgo_CellsBuilder
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.TopTools import TopTools_ListOfShape

import occt
from judge import Case


# For OpenSCAD the cells stand apart in a small grid about the origin, so that each is measured alone. It stays small
# because OpenSCAD writes six digits of a corner. A ball is turned from half a circle, so that it has its equator.
BALL_SCAD = ('rotate_extrude() polygon([for (i = [0 : floor($fn / 2)]) '
             '[{r} * cos(360 * i / $fn - 90), {r} * sin(360 * i / $fn - 90)]]);')
GRID = [(i, j, k) for k in (0, -1, 1) for j in (0, -1, 1) for i in (0, -1, 1)]


def reach(kind, v):
    """A box around a body, generous for pins and cones."""
    if kind == 'block':
        low = np.array(v[3:6], dtype=float)
        return low, low + v[:3]
    at, r = (v[1:4], v[0]) if kind == 'ball' else (v[2:5], v[0] + v[1]) if kind == 'pin' else (v[3:6], max(v[:2]) + v[2])
    return np.array(at, dtype=float) - r, np.array(at, dtype=float) + r


def places(given):
    """The middle of the model and the step of the grid."""
    boxes = [reach(given['k%d' % i], given['b%d' % i]) for i in range(given['n'])]
    low, high = np.min([b[0] for b in boxes], axis=0), np.max([b[1] for b in boxes], axis=0)
    return np.round((low + high) / 2), float(np.ceil((high - low).max()) + 2)


def moved(slot, given, inner):
    middle, step = places(given)
    at = np.array(GRID[slot]) * step - middle
    return 'translate([%r, %r, %r]) %s' % (*map(float, at), inner)


# Bodies

def shape_of(kind, v):
    if kind == 'block':
        return occt.box(v[:3], v[3:6])
    if kind == 'ball':
        return occt.sphere(v[0], v[1:4])
    if kind == 'pin':
        return occt.cylinder(v[0], v[1], v[2:5], v[5:8])
    return occt.cone(v[0], v[1], v[2], v[3:6], v[6:9])


def scad_of(kind, i):
    v = 'b%d' % i
    if kind == 'block':
        return 'translate([{v}[3], {v}[4], {v}[5]]) cube([{v}[0], {v}[1], {v}[2]]);'.format(v=v)
    if kind == 'ball':
        return 'translate([{v}[1], {v}[2], {v}[3]]) '.format(v=v) + BALL_SCAD.format(r=v + '[0]')
    if kind == 'pin':
        at, radii, h = 2, 'r = {v}[0]', '{v}[1]'
    else:
        at, radii, h = 3, 'r1 = {v}[0], r2 = {v}[1]', '{v}[2]'
    way = ['%s[%d]' % (v, at + 3 + k) for k in range(3)]
    turn = 'rotate([0, acos({z} / norm([{x}, {y}, {z}])), atan2({y}, {x})])'.format(x=way[0], y=way[1], z=way[2])
    return 'translate([{v}[{a}], {v}[{b}], {v}[{c}]]) {turn} cylinder({radii}, h = {h});'.format(
        v=v, a=at, b=at + 1, c=at + 2, turn=turn, radii=radii.format(v=v), h=h.format(v=v))


def arguments(p):
    return [shape_of(getattr(p, 'k%d' % i), getattr(p, 'b%d' % i)) for i in range(p.n)]


def listed(shapes):
    out = TopTools_ListOfShape()
    for s in shapes:
        out.Append(s)
    return out


def builder(shapes):
    work = BOPAlgo_CellsBuilder()
    work.SetArguments(listed(shapes))
    work.Perform()
    if work.HasErrors():
        raise occt.Refused('OpenCascade cannot divide these bodies')
    return work


def chosen(work, shapes, choices):
    """The cells of some choices `take-avoid` as one body without walls between them."""
    work.RemoveAllFromResult()
    for word in choices.split(','):
        take, avoid = word.split('-')
        takes = [[int(c) for c in take]] if take else [[i] for i in range(len(shapes))]
        for t in takes:
            work.AddToResult(listed(shapes[i] for i in t), listed(shapes[int(c)] for c in avoid), 1, False)
    work.RemoveInternalBoundaries()
    work.MakeContainers()
    return work.Shape()


def volume_of(shape):
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, props, 1e-9, False, False)
    return props.Mass(), np.array(occt.centre_of(props))


# All cells

def table(p, found):
    """The numbers of all cells from (set of bodies, volume, area, centre) of each."""
    out = {'cells': len(found)}
    for i, v in enumerate(sorted(f[1] for f in found)):
        out['volume%d' % (i + 1)] = v
    for i, a in enumerate(sorted(f[2] for f in found)):
        out['area%d' % (i + 1)] = a
    base = np.array(getattr(p, 'base', (0, 0, 0)), dtype=float)
    for name in sorted({f[0] for f in found}):
        own = [f for f in found if f[0] == name]
        volume = sum(f[1] for f in own)
        centre = sum(f[1] * f[3] for f in own) / volume - base
        out['in_' + name] = volume
        out.update({'%s_%s' % (axis, name): float(c) for axis, c in zip('xyz', centre)})
    return out


def sets(n):
    return [c for k in range(1, n + 1) for c in itertools.combinations(range(n), k)]


def all_cells(p):
    shapes = arguments(p)
    work, found = builder(shapes), []
    for own in sets(p.n):
        work.RemoveAllFromResult()
        work.AddToResult(listed(shapes[i] for i in own), listed(shapes[i] for i in range(p.n) if i not in own), 0, False)
        for solid in occt.solids(work.Shape()):
            volume, centre = volume_of(solid)
            found.append((''.join(map(str, own)), volume, occt.surface_of(solid).Mass(), centre))
    return table(p, found)


def cells_scad(given, empty):
    """Each cell by its own. `empty` are cells that touching bodies leave flat: OpenSCAD cannot write those."""
    kinds = [given['k%d' % i] for i in range(given['n'])]
    n, text = len(kinds), []
    for k, own in enumerate(sets(n)):
        if ''.join(map(str, own)) in empty:
            continue
        inner = scad_of(kinds[own[0]], own[0])
        for i in own[1:]:
            inner = 'intersection() { %s %s }' % (inner, scad_of(kinds[i], i))
        others = ''.join(scad_of(kinds[i], i) for i in range(n) if i not in own)
        if others:
            inner = 'difference() { %s %s }' % (inner, others)
        text.append(moved(k, given, inner))
    return '\n'.join(text)


def pieces_of(m, given):
    """The pieces of OpenSCAD's answer by their cell of the grid: volume, area and moment of those that hang together
    by edges."""
    middle, step = places(given)
    group = list(range(len(m.mesh.faces)))

    def top(i):
        while group[i] != i:
            group[i] = group[group[i]]
            i = group[i]
        return i
    sides = {}
    for number, face in enumerate(m.mesh.faces):
        for loop in face:
            corners = [point.tobytes() for point in loop]
            for a, b in zip(corners, corners[1:] + corners[:1]):
                group[top(number)] = top(sides.setdefault(frozenset((a, b)), number))
    pieces = {}
    for number, face in enumerate(m.mesh.faces):
        cell = tuple(int(x) for x in np.round(face[0][0] / step))
        origin = np.array(cell) * step
        own = pieces.setdefault((GRID.index(cell), top(number)), [0.0, 0.0, np.zeros(3)])
        turn = np.zeros(3)
        for loop in face:
            q = loop - origin
            a, b, c = q[0], q[1:-1], q[2:]
            turn += np.cross(b - a, c - a).sum(axis=0)
            d = np.einsum('j,ij->i', a, np.cross(b, c))
            own[0] += d.sum() / 6
            own[2] += (d[:, None] * (a + b + c)).sum(axis=0) / 24
        own[1] += np.linalg.norm(turn) / 2
    slots = {}
    for (slot, _), own in pieces.items():
        slots.setdefault(slot, []).append(own)
    return slots


def cells_read(given):
    """Takes the answer of OpenSCAD apart again: the cells by their place, the pieces of one place by shared edges."""
    base = np.array(given.get('base', (0, 0, 0)), dtype=float)
    names = [''.join(map(str, own)) for own in sets(given['n'])]

    def means(m):
        found, middle = [], places(given)[0]
        for slot, here in sorted(pieces_of(m, given).items()):
            outer = [v for v in here if v[0] > 0]
            for hollow in (v for v in here if v[0] <= 0):    # a cavity belongs to the piece around it
                assert len(outer) == 1
                outer[0] = [outer[0][k] + hollow[k] for k in range(3)]
            found += [(names[slot], v, a, moment / v + middle) for v, a, moment in outer]
        return table(type('P', (), {'base': base}), found)
    return means


def given_of(bodies, **more):
    given = dict(n=len(bodies), **more)
    for i, (kind, numbers) in enumerate(bodies):
        given.update({'k%d' % i: kind, 'b%d' % i: numbers})
    return given


def facets(bodies, more):
    """A ball takes OpenSCAD long, so it gets half as many facets."""
    if any(kind == 'ball' for kind, _ in bodies):
        more.setdefault('fn', (24, 48, 96))
    return more


def cells(name, why, bodies, formula=None, base=None, empty=(), **more):
    given = given_of(bodies, **({'base': base} if base else {}))
    scad = None if 'no_scad' in more else cells_scad(given, empty)
    return Case('cells_' + name, why, given, occt=all_cells, scad=scad, scad_is=cells_read(given), formula=formula,
                **facets(bodies, more))


# Some cells as one body

def pick_scad(kinds, choices):
    n, parts = len(kinds), []
    for word in choices.split(','):
        take, avoid = word.split('-')
        if take:
            inner = scad_of(kinds[int(take[0])], int(take[0]))
            for c in take[1:]:
                inner = 'intersection() { %s %s }' % (inner, scad_of(kinds[int(c)], int(c)))
        else:
            inner = 'union() { %s }' % ' '.join(scad_of(kinds[i], i) for i in range(n))
        if avoid:
            inner = 'difference() { %s %s }' % (inner, ' '.join(scad_of(kinds[int(c)], int(c)) for c in avoid))
        parts.append(inner)
    return 'union() {\n%s\n}' % '\n'.join(parts)


def picked(p):
    shapes = arguments(p)
    return chosen(builder(shapes), shapes, p.choices)


def picked_numbers(p):
    """Where the pieces of a choice share edges, only sizes and the number of pieces are compared."""
    shape = picked(p)
    volume, centre = volume_of(shape)
    return {'volume': volume, 'area': occt.surface_of(shape).Mass(), 'pieces': len(occt.solids(shape)),
            'x': float(centre[0]), 'y': float(centre[1]), 'z': float(centre[2])}


def pick(name, why, bodies, choices, formula=None, occt=picked, **more):
    kinds = [k for k, _ in bodies]
    scad = None if 'no_scad' in more else pick_scad(kinds, choices)
    return Case('pick_' + name, why, given_of(bodies, choices=choices), occt=occt, scad=scad, formula=formula,
                **facets(bodies, more))


# Materials

def material_numbers(p):
    """Volume, area, pieces and centre of each material, the area of the wall between two, and of the outside."""
    shapes = arguments(p)
    work, out, areas = builder(shapes), {}, []
    words = [getattr(p, 'm%d' % i) for i in range(p.materials)]
    for i, word in enumerate(words):
        shape = chosen(work, shapes, word)
        volume, centre = volume_of(shape)
        areas.append(occt.surface_of(shape).Mass())
        base = getattr(p, 'base', (0, 0, 0))
        out.update({'volume%d' % (i + 1): volume, 'area%d' % (i + 1): areas[-1],
                    'pieces%d' % (i + 1): len(occt.solids(shape))})
        out.update({'%s%d' % (a, i + 1): float(c - o) for a, c, o in zip('xyz', centre, base)})
    for i, j in itertools.combinations(range(p.materials), 2):
        both = occt.surface_of(chosen(work, shapes, words[i] + ',' + words[j])).Mass()
        out['wall%d%d' % (i + 1, j + 1)] = (areas[i] + areas[j] - both) / 2
    out['outside'] = occt.surface_of(chosen(work, shapes, ','.join(words))).Mass()
    return out


def materials_scad(given, words):
    """Each material by its own, then every two and all of them together."""
    kinds = [given['k%d' % i] for i in range(given['n'])]
    text = [moved(i, given, pick_scad(kinds, w)) for i, w in enumerate(words)]
    k = len(words)
    for i, j in itertools.combinations(range(len(words)), 2):
        text.append(moved(k, given, pick_scad(kinds, words[i] + ',' + words[j])))
        k += 1
    text.append(moved(k, given, pick_scad(kinds, ','.join(words))))
    return '\n'.join(text)


def materials_read(given):
    base = np.array(given.get('base', (0, 0, 0)), dtype=float)
    count = given['materials']
    pairs = list(itertools.combinations(range(count), 2))

    def means(m):
        slots, middle = pieces_of(m, given), places(given)[0]

        def area(slot):
            return sum(v[1] for v in slots[slot])
        out = {}
        for i in range(count):
            volume, surface, moment = (sum(v[k] for v in slots[i]) for k in range(3))
            out.update({'volume%d' % (i + 1): volume, 'area%d' % (i + 1): surface,
                        'pieces%d' % (i + 1): sum(v[0] > 0 for v in slots[i])})
            out.update({'%s%d' % (a, i + 1): float(c) for a, c in zip('xyz', moment / volume + middle - base)})
        for k, (i, j) in enumerate(pairs):
            out['wall%d%d' % (i + 1, j + 1)] = (area(i) + area(j) - area(count + k)) / 2
        out['outside'] = area(count + len(pairs))
        return out
    return means


def materials(name, why, bodies, words, formula=None, base=None, **more):
    given = given_of(bodies, materials=len(words), **{'m%d' % i: w for i, w in enumerate(words)},
                     **({'base': base} if base else {}))
    return Case('materials_' + name, why, given, occt=material_numbers,
                scad=None if 'no_scad' in more else materials_scad(given, words),
                scad_is=materials_read(given), formula=formula, **facets(bodies, more))


def block(size, at=(0, 0, 0)):
    return ('block', [*size, *at])


def ball(r, at=(0, 0, 0)):
    return ('ball', [r, *at])


def pin(r, h, at, way=(0, 0, 1)):
    return ('pin', [r, h, *at, *way])


def cone(r1, r2, h, at, way=(0, 0, 1)):
    return ('cone', [r1, r2, h, *at, *way])


TEN = block((10, 10, 10))
PINS = [pin(5, 40, (-20, 0, 0), (1, 0, 0)), pin(5, 40, (0, -20, 0), (0, 1, 0))]
STEINMETZ = 16 / 3 * 125
PIN = np.pi * 25 * 40
CONE = np.pi * 2.5 ** 2 * 6 / 3     # the tip of the cone that is in the block: radius 2.5, height 6
CAP = lambda r, h: np.pi * h * h * (3 * r - h) / 3
BALL = lambda r: 4 / 3 * np.pi * r ** 3

CASES = [
    cells('two_blocks', 'Two blocks that overlap at a corner; the rest of each is one cell with notches.',
          [TEN, block((10, 10, 10), (6, 6, 6))],
          formula=lambda p: {'cells': 3, 'volume1': 64, 'volume2': 936, 'volume3': 936, 'in_01': 64}),
    cells('three_blocks', 'Three blocks that all overlap; seven cells.',
          [TEN, block((10, 10, 10), (5, 3, 2)), block((10, 10, 10), (2, 6, 4))]),
    cells('block_and_ball', 'A ball sunk by half into a face of a block.',
          [block((20, 20, 10), (-10, -10, -10)), ball(6)],
          formula=lambda p: {'cells': 3, 'in_01': BALL(6) / 2, 'in_1': BALL(6) / 2, 'in_0': 4000 - BALL(6) / 2}),
    cells('equal_pins', 'Two equal pins cross at right angles; their surfaces touch in two points.', PINS,
          formula=lambda p: {'in_01': STEINMETZ, 'in_0': PIN - STEINMETZ, 'in_1': PIN - STEINMETZ},
          no_scad='what only one pin has meets itself in points, which OpenSCAD cannot write'),
    cells('pins_and_ball', 'Two crossing pins and a ball around the crossing: round on round.',
          [pin(8, 40, (-20, 0, 0), (1, 0, 0)), pin(8, 40, (0, -20, 0), (0, 1, 0)), ball(11)],
          no_scad='what only one pin has meets itself in points, which OpenSCAD cannot write'),
    cells('inside', 'A block inside a block: a cell with a cavity.', [block((20, 20, 20)), block((5, 6, 7), (4, 5, 6))],
          formula=lambda p: {'cells': 2, 'in_01': 210, 'in_0': 8000 - 210, 'area1': 214, 'area2': 2400 + 214}),
    cells('touching', 'Two blocks that touch in a part of a face.', [TEN, block((5, 5, 5), (10, 2, 3))], empty=['01'],
          formula=lambda p: {'cells': 2, 'volume1': 125, 'volume2': 1000, 'area1': 150, 'area2': 600}),
    cells('edge_to_edge', 'Two blocks that touch only along a line.', [TEN, block((10, 10, 10), (10, 10, 0))], empty=['01'],
          formula=lambda p: {'cells': 2, 'volume1': 1000, 'volume2': 1000, 'area1': 600}),
    cells('same_twice', 'The same block twice: one cell that belongs to both.', [TEN, TEN],
          formula=lambda p: {'cells': 1, 'volume1': 1000, 'in_01': 1000, 'area1': 600}),
    cells('tiny_on_huge', 'A block of half a millimetre half sunk into one of a metre.',
          [block((1000, 1000, 100)), block((0.5, 0.5, 0.5), (500, 500, 99.75))],
          formula=lambda p: {'cells': 3, 'in_01': 0.0625, 'in_1': 0.0625, 'in_0': 1e8 - 0.0625}),
    cells('far_away', 'Two blocks and a pin five metres from the origin.',
          [block((10, 10, 10), (5000, 5000, 5000)), block((10, 10, 10), (5006, 5006, 5006)),
           pin(2, 20, (5003, 5003, 4995))], base=[5000, 5000, 5000]),
    cells('cone_tip', 'The tip of a cone ends inside a block.', [block((20, 20, 10)), cone(5, 0, 12, (10, 10, -6))],
          formula=lambda p: {'in_01': np.pi * 25 * 12 / 3 / 8, 'in_1': np.pi * 25 * 12 / 3 * 7 / 8}),
    cells('ball_on_face', 'A ball touches a face of a block from outside in one point.',
          [TEN, ball(4, (5, 5, 14))], empty=['01'], formula=lambda p: {'cells': 2, 'volume1': BALL(4), 'volume2': 1000}),
    cells('pin_in_side', 'A pin through a block touches its side face from inside along a line.',
          [block((20, 10, 10)), pin(3, 14, (8, 3, -2))], no_scad='the rest of the block touches itself along a line',
          formula=lambda p: {'in_01': np.pi * 90, 'in_1': np.pi * 36, 'in_0': 2000 - np.pi * 90}),

    pick('xor', 'What only one of two overlapping blocks has: two pieces of one body that meet along lines.',
         [block((10, 10, 10)), block((10, 10, 20), (6, 6, -5))], '0-1,1-0',
         formula=lambda p: {'volume': 1000 + 2000 - 2 * 160, 'pieces': 2}, occt=picked_numbers,
         no_scad='what only one of the two has touches itself along lines; OpenSCAD counts pieces there otherwise'),
    pick('common', 'Only what all three have.',
         [TEN, block((10, 10, 10), (5, 3, 2)), block((10, 10, 10), (2, 6, 4))], '012-',
         formula=lambda p: {'volume': 5 * 4 * 6, 'faces': 6, 'edges': 12}),
    pick('without_others', 'One block without the two others.',
         [TEN, block((10, 10, 10), (5, 3, 2)), block((10, 10, 10), (2, 6, 4))], '0-12'),
    pick('union_of_three', 'All cells of three blocks, without any wall left inside.',
         [TEN, block((10, 10, 10), (5, 3, 2)), block((10, 10, 10), (2, 6, 4))], '-'),
    pick('two_of_three', 'What at least two of three blocks have.',
         [TEN, block((10, 10, 10), (5, 3, 2)), block((10, 10, 10), (2, 6, 4))], '01-,02-,12-'),
    pick('block_ball_common', 'The half of a ball that is in a block.',
         [block((20, 20, 10), (-10, -10, -10)), ball(6)], '01-',
         formula=lambda p: {'volume': BALL(6) / 2, 'faces': 2, 'edges': 1, 'area': 3 * np.pi * 36}),
    pick('ball_dimple', 'A block without a ball: a hollow in a face.',
         [block((20, 20, 10), (-10, -10, -10)), ball(6)], '0-1', formula=lambda p: {'volume': 4000 - BALL(6) / 2}),
    pick('steinmetz', 'The common part of two equal crossing pins.', PINS, '01-',
         formula=lambda p: {'volume': STEINMETZ, 'area': 16 * 25, 'faces': 4}),
    pick('pins_union', 'Two equal crossing pins joined; the walls inside fall away.', PINS, '-',
         formula=lambda p: {'volume': 2 * PIN - STEINMETZ}),
    pick('pin_without_pin', 'One of two equal crossing pins without the other: two pieces that meet in two points.',
         PINS, '0-1', formula=lambda p: {'volume': PIN - STEINMETZ}, no_scad='two pieces that meet in points'),
    pick('pins_ball', 'The part of a ball that neither of two crossing pins has, joined with what both pins have.',
         [pin(8, 40, (-20, 0, 0), (1, 0, 0)), pin(8, 40, (0, -20, 0), (0, 1, 0)), ball(11)], '2-01,01-',
         no_scad='the parts meet in points, which OpenSCAD cannot write'),
    pick('touching_joined', 'Two blocks that touch in a whole face become one block.',
         [TEN, block((5, 10, 10), (10, 0, 0))], '-',
         formula=lambda p: {'volume': 1500, 'faces': 6, 'edges': 12, 'bodies': 1}),
    pick('same_twice', 'The same pin twice, joined: one pin.', [pin(4, 10, (0, 0, 0)), pin(4, 10, (0, 0, 0))], '-',
         formula=lambda p: {'volume': np.pi * 160, 'faces': 3, 'edges': 2}),
    pick('cavity', 'A ball without a smaller one inside it: a cavity.', [ball(10), ball(4, (2, 1, 0))], '0-1',
         formula=lambda p: {'volume': BALL(10) - BALL(4), 'cavities': 1, 'bodies': 1, 'faces': 2}),
    pick('nothing_left', 'What two blocks apart have in common is nothing.', [TEN, block((5, 5, 5), (20, 0, 0))],
         '01-'),
    pick('far_away', 'A block without a pin, five metres from the origin.',
         [block((20, 20, 10), (5000, -5000, 5000)), pin(4, 20, (5010, -4990, 4995))], '0-1',
         formula=lambda p: {'volume': 4000 - np.pi * 160, 'faces': 7},
         no_scad='OpenSCAD writes six digits of a corner, which is 0.05 mm five metres from the origin'),
    pick('tiny_rest', 'What is left of a block that a larger one takes all but a hundredth of a millimetre from.',
         [TEN, block((12, 12, 12), (0.01, -1, -1))], '0-1', formula=lambda p: {'volume': 1.0, 'faces': 6}),
    pick('cone_tip', 'The part of a cone, with its tip, that is in a block.',
         [block((20, 20, 10)), cone(5, 0, 12, (10, 10, -6))], '01-',
         formula=lambda p: {'volume': CONE, 'faces': 2,
                            'inertia': [CONE * (0.15 * 2.5 ** 2 + 0.0375 * 36)] * 2 + [CONE * 0.3 * 2.5 ** 2, 0, 0, 0]}),

    materials('two_blocks', 'A block and what another one has more: a wall with a step.',
              [TEN, block((10, 10, 10), (6, 6, 6))], ['0-', '1-0'],
              formula=lambda p: {'volume1': 1000, 'volume2': 936, 'wall12': 48}),
    materials('block_and_ball', 'A ball as one material in a block as the other.',
              [block((20, 20, 10), (-10, -10, -10)), ball(6)], ['1-', '0-1'],
              formula=lambda p: {'volume1': BALL(6), 'volume2': 4000 - BALL(6) / 2, 'wall12': 2 * np.pi * 36}),
    materials('three_blocks', 'Three blocks in a row of rank: each takes what the ones before have left.',
              [TEN, block((10, 10, 10), (5, 3, 2)), block((10, 10, 10), (2, 6, 4))], ['0-', '1-0', '2-01']),
    materials('core', 'A core wholly inside a shell.', [block((20, 20, 20)), block((5, 6, 7), (4, 5, 6))],
              ['1-', '0-1'], formula=lambda p: {'volume1': 210, 'volume2': 7790, 'wall12': 214, 'outside': 2400}),
    materials('touching', 'Two blocks that touch in a part of a face keep the wall.',
              [TEN, block((5, 5, 5), (10, 2, 3))], ['0-', '1-'],
              formula=lambda p: {'volume1': 1000, 'volume2': 125, 'wall12': 25, 'outside': 700}),
    materials('pin_in_plate', 'A pin that stands through a plate, and the plate around it.',
              [block((30, 30, 6)), pin(4, 16, (15, 15, -5))], ['1-', '0-1'],
              formula=lambda p: {'volume1': np.pi * 256, 'volume2': 5400 - np.pi * 96, 'wall12': np.pi * 48}),
    materials('pins', 'What two equal pins have in common is one material, the rest of both the other.', PINS,
              ['01-', '0-1,1-0'],
              formula=lambda p: {'volume1': STEINMETZ, 'volume2': 2 * (PIN - STEINMETZ), 'wall12': 400},
              no_scad='what only one of the pins has meets itself in points'),
    materials('pins_and_ball', 'Three round materials: a ball, and the pins outside of it.',
              [pin(8, 40, (-20, 0, 0), (1, 0, 0)), pin(8, 40, (0, -20, 0), (0, 1, 0)), ball(11)],
              ['2-', '0-2', '1-02'], base=[-10, -10, -10],
              no_scad='with 96 facets OpenSCAD is too rough here, with 192 it needs more than 300 s'),
    materials('far_away', 'Two materials five metres from the origin, divided by a round wall.',
              [block((20, 20, 10), (5000, 5000, 5000)), pin(4, 10, (5010, 5010, 5000))], ['1-', '0-1'],
              base=[5000, 5000, 5000],
              formula=lambda p: {'volume1': np.pi * 160, 'volume2': 4000 - np.pi * 160, 'wall12': np.pi * 80}),
    materials('tiny_on_huge', 'A drop of half a millimetre on a plate of a metre.',
              [block((1000, 1000, 100)), block((0.5, 0.5, 0.5), (500, 500, 99.75))], ['1-0', '0-'],
              formula=lambda p: {'volume1': 0.0625, 'volume2': 1e8, 'wall12': 0.25}),
    materials('cone_tip', 'A cone in a block, its tip inside: the wall ends in a point.',
              [block((20, 20, 10)), cone(5, 0, 12, (10, 10, -4))], ['01-', '0-1'], exact=True,
              formula=lambda p: {'volume1': np.pi * (10 / 3) ** 2 * 8 / 3,
                                 'wall12': np.pi * 10 / 3 * np.hypot(10 / 3, 8)}),
    materials('two_pieces', 'A slab divides a block: one material in two pieces.',
              [block((10, 10, 30)), block((20, 20, 5), (-5, -5, 12))], ['01-', '0-1'],
              formula=lambda p: {'volume1': 500, 'volume2': 2500, 'pieces2': 2, 'wall12': 200}),
]
