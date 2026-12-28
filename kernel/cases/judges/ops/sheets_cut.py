# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Cut: a surface body cut by solids and surface bodies, several at once or one after another.

A row of `tools` is a kind and its numbers: 0 = a block (corner, size), 1 = a drill (foot, direction, radius, height),
2 = a ball (middle, radius), 3 = a flat surface body (middle, normal, half its width), 4 = the skin of a drill, a surface
body. A row of `keeps` says what each tool leaves: 0 = outside, 1 = inside, 2 = in front, 3 = behind. With `mode`
`together` all tools cut in one step, as solids: outside of all, or inside of one of them.
"""
from math import acos, pi, sqrt

import occt
from judge import Case
from ops.sheets_help import (FAR, pairs, scad_parts, seam_at, sheet, skin_of, beside, to_frame, turn, windows)
from OCP.BRepPrimAPI import BRepPrimAPI_MakeCylinder

OUT, IN, FRONT, BACK = 0, 1, 2, 3
BLOCK, DRILL, BALL, WALL, SKIN = 0, 1, 2, 3, 4


def occt_tool(t, seam):
    kind, n = t[0], t[1:]
    if kind == BLOCK:
        return occt.box(n[3:6], n[:3])
    if kind in (DRILL, SKIN):
        x, y, z, a, b, c, r, h = n
        return BRepPrimAPI_MakeCylinder(seam_at(seam, (a, b, c), (x, y, z)), float(r), float(h)).Shape()
    if kind == BALL:
        return occt.sphere(n[3], n[:3])
    x, y, z, a, b, c = n[:6]
    size = sqrt(a * a + b * b + c * c)
    big = occt.moved(occt.box((2 * FAR, 2 * FAR, FAR)), (-FAR, -FAR, -FAR))
    return occt.placed(big, to_frame((x, y, z), (a / size, b / size, c / size)))


def scad_tool(t):
    kind, n = t[0], t[1:]
    if kind == BLOCK:
        return f'translate({n[:3]}) cube({n[3:6]});'
    if kind in (DRILL, SKIN):
        x, y, z, a, b, c, r, h = n
        return f'translate([{x}, {y}, {z}]) {turn(a, b, c)} cylinder(r = {r}, h = {h});'
    if kind == BALL:
        return f'translate({n[:3]}) sphere(r = {n[3]});'
    x, y, z, a, b, c = n[:6]
    return f'translate([{x}, {y}, {z}]) {turn(a, b, c)} translate([{-FAR}, {-FAR}, {-FAR}]) ' \
           f'cube([{2 * FAR}, {2 * FAR}, {FAR}]);'


def occt_cut(p, seams):
    result = sheet(p.sheet, p.s, seams[0])
    tools = [occt_tool(t, seams[1]) for t in p.tools]
    if p.mode == 'together':
        if p.keeps[0] == OUT:
            return occt.cut(result, *tools)
        return occt.common(result, occt.join(*tools) if len(tools) > 1 else tools[0])
    for t, keep in zip(tools, p.keeps):
        result = (occt.common if keep in (IN, BACK) else occt.cut)(result, t)
    return result


def scad_cut(given):
    parts = scad_parts(given['sheet'], given['s'])
    tools = [scad_tool(t) for t in given['tools']]
    texts = []
    for text, _ in parts:
        if given['mode'] == 'together':
            if given['keeps'][0] == OUT:
                text = f'difference() {{ {text} {" ".join(tools)} }}'
            else:
                text = f'intersection() {{ {text} union() {{ {" ".join(tools)} }} }}'
        else:
            for tool, keep in zip(tools, given['keeps']):
                word = 'intersection' if keep in (IN, BACK) else 'difference'
                text = f'{word}() {{ {text} {tool} }}'
        texts.append(text)
    return beside(texts), skin_of(parts)


def case(name, why, kind, s, tools, keeps, area=None, mode='in_turn', seams=(0, 0), **more):
    given = dict(sheet=kind, s=s, tools=tools, keeps=keeps, mode=mode)
    if 'no_scad' not in more:
        more['scad'], more['scad_is'] = scad_cut(given)
    formula = area if area is None else (lambda p: {'area': area})
    return Case(name, why, given, occt=lambda p: occt_cut(p, seams), formula=formula, **more)


PLATE = ('plate', [-10, -8, 10, 8])


def drill(x, y, r):
    return [DRILL, x, y, -3, 0, 0, 1, r, 6]


def block(x, y, z, a, b, c):
    return [BLOCK, x, y, z, a, b, c]


def lens(r, d):
    return 2 * r * r * acos(d / (2 * r)) - d / 2 * sqrt(4 * r * r - d * d)


WALLS = ('walls', [10, 0, 6, 0, 0, 8, 0, 8, 6])
TUBE = ('tube', [5, 20])

CASES = [
    case('two_holes_together', 'Two drills in one step.', *PLATE, [drill(-5, 0, 2), drill(5, 1, 2)], [OUT, OUT],
         320 - 8 * pi, 'together'),
    case('three_holes_in_turn', 'Three drills one after another: the third cuts a sheet that has two holes.', *PLATE,
         [drill(-6, 0, 2), drill(0, 2, 2), drill(6, -2, 2)], [OUT] * 3, 320 - 12 * pi),
    case('holes_that_overlap', 'Two drills that overlap: one hole of the shape of an eight.', *PLATE,
         [drill(-2, 0, 3), drill(2, 0, 3)], [OUT, OUT], 320 - (18 * pi - lens(3, 4)), 'together'),
    case('holes_that_overlap_in_turn', 'The same two, one after another: the second cuts the border of the first.',
         *PLATE, [drill(-2, 0, 3), drill(2, 0, 3)], [OUT, OUT], 320 - (18 * pi - lens(3, 4))),
    case('inside_two_blocks', 'What is in one block or the other: two pieces.', *PLATE,
         [block(-9, -6, -1, 6, 5, 2), block(2, 1, -1, 5, 4, 2)], [IN, IN], 50, 'together'),
    case('frame', 'Inside one drill, then outside a thinner one: a flat ring.', *PLATE,
         [drill(0, 0, 7), drill(0, 0, 3)], [IN, OUT], 40 * pi),
    case('block_then_ball', 'Kept in a block, then a ball cut out of it.', *PLATE,
         [block(-6, -6, -1, 12, 12, 2), [BALL, 0, 0, 0, 3]], [IN, OUT], 144 - 9 * pi),
    case('strips', 'Two slots across: three strips stay.', *PLATE,
         [block(-6, -9, -1, 3, 18, 2), block(2, -9, -1, 3, 18, 2)], [OUT, OUT], 224, 'together'),
    case('drill_touches_the_border', 'A drill that touches the side of the plate from outside: nothing is cut.', *PLATE,
         [drill(14, 0, 4)], [OUT], 320),
    case('drill_touches_a_tube', 'A drill beside a tube that touches it along a line: nothing is cut.', *TUBE,
         [[DRILL, 8, 0, -2, 0, 0, 1, 3, 24]], [OUT], 200 * pi, seams=(90, 0)),
    case('ball_touches_the_plate', 'A ball that rests on the plate: nothing is cut.', *PLATE, [[BALL, 1, 1, 3, 3]], [OUT],
         320),
    case('block_stands_on_the_plate', 'A block whose foot lies in the sheet: that part counts as inside.', *PLATE,
         [block(0, 0, 0, 5, 4, 3)], [OUT], 300, no_scad=
         'a sheet is the top of a slab there, and a block that stands on it takes nothing from the slab'),
    case('block_beside', 'A block that misses the sheet, outside of it is all.', *PLATE, [block(30, 30, -1, 4, 4, 2)],
         [OUT], 320),
    case('block_beside_inside', 'The same, inside of it is nothing.', *PLATE, [block(30, 30, -1, 4, 4, 2)], [IN]),
    case('block_covers_all', 'A block that holds the whole sheet: outside of it nothing is left.', *PLATE,
         [block(-20, -20, -5, 40, 40, 10)], [OUT]),
    case('covered_in_two_steps', 'Kept in a block and then cut by a larger one: nothing is left.', *PLATE,
         [block(-6, -6, -1, 12, 12, 2), [BALL, 0, 0, 0, 10]], [IN, OUT]),
    case('walls_by_two_blocks', 'A slot around three walls, then one of them cut off.', *WALLS,
         [block(-1, -1, 4, 10, 8, 2), block(6, -1, -1, 3, 8, 12)], [OUT, OUT], 96),
    case('tube_by_a_slab_and_a_drill', 'A tube loses a belt, then gets two windows.', *TUBE,
         [block(-6, -6, 8, 12, 12, 4), [DRILL, -20, 0, 4, 1, 0, 0, 2, 40]], [OUT, OUT], 160 * pi - windows(5, 2),
         seams=(90, 20)),
    case('ball_by_two_blocks', 'The belt of a ball between two planes, then its upper half.', 'ball', [5],
         [block(-3, -6, -6, 6, 12, 12), block(-6, -6, 0, 12, 12, 6)], [IN, IN], 30 * pi,
         seams=(((1, 0, 0), (0, 0, -1)), 0)),
    case('ring_by_two_blocks', 'The upper half of a ring, then one side of it.', 'ring', [8, 2],
         [block(-12, -12, 0, 24, 24, 5), block(0, -12, -5, 12, 24, 10)], [IN, IN], 16 * pi ** 2, seams=(45, 0)),
    case('cone_by_a_slab', 'The middle belt of a cone.', 'cone', [6, 3, 4], [block(-8, -8, 1, 16, 16, 2)], [IN],
         22.5 * pi),
    case('plate_by_a_sheet', 'A flat surface body as the tool: what is behind it stays.', *PLATE,
         [[WALL, 3, 0, 0, 1, 0, 0, 20]], [BACK], 208),
    case('plate_by_two_sheets', 'Two surface bodies one after another.', *PLATE,
         [[WALL, 3, 0, 0, 1, 0, 0, 20], [WALL, 0, 2, 0, 0, 1, 0, 20]], [BACK, BACK], 130),
    case('tube_by_the_skin_of_a_drill', 'The skin of a drill cuts two windows out of a tube.', *TUBE,
         [[SKIN, -20, 0, 10, 1, 0, 0, 3, 40]], [FRONT], 200 * pi - windows(5, 3), seams=(90, 20)),
]
