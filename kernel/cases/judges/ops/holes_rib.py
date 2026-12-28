# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Ribs from an open line to the body, and grooves of the same shape."""

from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeWire
from OCP.BRepFeat import BRepFeat_MakeLinearForm
from OCP.Geom import Geom_Plane
from OCP.gp import gp_Dir, gp_Pln, gp_Pnt, gp_Vec
from judge import Case
from occt import Refused, box, common, cut, cylinder, extrude, join, line, moved, polygon

# The body that a part is added to: `blocks` and `posts` joined, `gone` and `bores` taken away. A block is the corner and
# the size, a post is the middle of its lower end, radius and height. The files of the other housing parts use it too.
BODY = dict(blocks=[], posts=[], gone=[], bores=[])


def scene(p):
    whole = [box(b[3:], b[:3]) for b in p.blocks] + [cylinder(c[3], c[4], c[:3]) for c in p.posts]
    body = join(*whole)
    away = [box(b[3:], b[:3]) for b in p.gone] + [cylinder(c[3], c[4], c[:3]) for c in p.bores]
    return cut(body, *away)


SCENE = '''
module block(b) translate([b[0], b[1], b[2]]) cube([b[3], b[4], b[5]]);
module round(c) translate([c[0], c[1], c[2]]) cylinder(r = c[3], h = c[4]);
module scene() difference() {
  union() { for (b = blocks) block(b); for (c = posts) round(c); }
  union() { for (b = gone) block(b); for (c = bores) round(c); }
}
'''
# A plate upright along x: `shape` holds its corners in x and z and leads far into the body, `hollow` a circle in x and z
# that is taken out of it, `bulge` one that is added inside of the window `within`; `y` is the plane, and `sides` tells how
# thick it is against y and along y.
PLATE = '''
module plate() translate([0, y + sides[1], 0]) rotate([90, 0, 0]) linear_extrude(sides[0] + sides[1])
  union() {
    if (len(shape) > 0) difference() {
      polygon(shape); if (len(hollow) > 0) translate([hollow[0], hollow[1]]) circle(r = hollow[2]); }
    if (len(bulge) > 0) intersection() {
      translate([bulge[0], bulge[1]]) circle(r = bulge[2]); translate([within[0], within[1]]) square([within[2], within[3]]); }
  }
'''


def plate(p):
    low, thick, parts = p.y - p.sides[0], sum(p.sides), []
    if p.shape:
        parts.append(extrude(polygon([(x, low, z) for x, z in p.shape]), (0, thick, 0)))
    if p.hollow:
        x, z, r = p.hollow
        parts[0] = cut(parts[0], cylinder(r, thick + 2, (x, low - 1, z), (0, 1, 0)))
    if p.bulge:
        (x, z, r), (a, c, dx, dz) = p.bulge, p.within
        parts.append(common(cylinder(r, thick, (x, low, z), (0, 1, 0)), box((dx, thick, dz), (a, low, c))))
    return join(*parts)


ADDED = SCENE + PLATE + 'union() { scene(); plate(); }'
TAKEN = SCENE + PLATE + 'difference() { scene(); plate(); }'
# A floor of 5 mm and a wall of 5 mm.
CORNER = dict(blocks=[[0, 0, 0, 60, 40, 5], [0, 0, 0, 5, 40, 40]])
LINE = dict(line=[], hollow=[], bulge=[], within=[], arc=[], towards=[0, -1], depth=0, extend=0, y=20, sides=[1.5, 1.5])


def rib(name, why, formula=None, no_scad=None, occt=None, slot=False, **given):
    given = {**BODY, **CORNER, **LINE, **given, 'slot': int(slot)}
    build = occt or (lambda p: (cut if slot else join)(scene(p), plate(p)))
    if no_scad:
        return Case(name, why, given, occt=build, no_scad=no_scad, formula=formula)
    return Case(name, why, given, occt=build, scad=TAKEN if slot else ADDED, formula=formula)


def form(p):
    """The rib of OpenCascade itself, from the same line."""
    body = scene(p)
    wire = BRepBuilderAPI_MakeWire()
    points = [(x, p.y, z) for x, z in p.line]
    for a, b in zip(points, points[1:]):
        wire.Add(line(a, b))
    maker = BRepFeat_MakeLinearForm(body, wire.Wire(), Geom_Plane(gp_Pln(gp_Pnt(0, p.y, 0), gp_Dir(0, 1, 0))),
                                    gp_Vec(0, p.sides[1], 0), gp_Vec(0, -p.sides[0], 0), 1, True)
    maker.Perform()
    if not maker.IsDone():
        raise Refused('BRepFeat_MakeLinearForm: %s' % maker.CurrentStatusError())
    return maker.Shape()


def area(corners):
    return abs(sum(a * d - b * c for (a, b), (c, d) in zip(corners, corners[1:] + corners[:1]))) / 2


FLOOR = 60 * 40 * 5 + 5 * 40 * 35       # the volume of the corner
ARC = [50, 50, 48]                      # touches neither the wall nor the floor, but crosses both

CASES = [
    rib('corner', 'From wall to floor: the simplest rib.', line=[[5, 30], [45, 5]],
        shape=[[5, 30], [45, 5], [45, 3], [3, 3], [3, 30]], formula=lambda p: {'volume': FLOOR + 3 * 500, 'faces': 11}),
    rib('corner_by_form', 'The same between two other places, made by the rib of OpenCascade itself.',
        line=[[5, 25], [35, 5]], shape=[[5, 25], [35, 5], [35, 3], [3, 3], [3, 25]], occt=form,
        formula=lambda p: {'volume': FLOOR + 3 * 300}),
    rib('extended', 'A line that ends in the air on both sides: it goes on straight to the wall and to the floor.',
        line=[[15, 25], [30, 15]], extend=1, shape=[[2, 101 / 3], [48, 3], [2, 3]],
        formula=lambda p: {'volume': FLOOR + 3 * (80 / 3) * 40 / 2}),
    rib('one_side', 'All its thickness on one side of the plane.', line=[[5, 30], [45, 5]], sides=[0, 3],
        shape=[[5, 30], [45, 5], [45, 3], [3, 3], [3, 30]], formula=lambda p: {'volume': FLOOR + 3 * 500}),
    rib('two_sides', 'More on one side than on the other, flush with the side of the body.', line=[[5, 30], [45, 5]], y=36,
        sides=[1, 4], shape=[[5, 30], [45, 5], [45, 3], [3, 3], [3, 30]],
        formula=lambda p: {'volume': FLOOR + 5 * 500}),
    rib('steps', 'A line with corners, level and upright pieces.', line=[[5, 32], [20, 32], [30, 14], [50, 14], [50, 5]],
        shape=[[5, 32], [20, 32], [30, 14], [50, 14], [50, 3], [3, 3], [3, 32]],
        formula=lambda p: {'volume': FLOOR + 3 * (15 * 27 + 10 * 18 + 20 * 9)}),
    rib('bent', 'An arc whose ends lie in the wall and in the floor.', line=[], arc=[*ARC, 200, 250],
        shape=[[3, 40], [3, 3], [40, 3], [40, 40]], hollow=ARC),
    rib('bent_and_straight', 'An arc that goes on into a line without a corner, between two walls.', line=[[25, 35], [42, 35]],
        arc=[25, 5, 30, 140, 90], blocks=[[0, 0, 0, 60, 40, 5], [0, 0, 0, 5, 40, 40], [40, 0, 0, 5, 40, 40]],
        sides=[2, 2], shape=[[25, 35], [42, 35], [42, 3], [25, 3]], bulge=[25, 5, 30], within=[3, 3, 22, 33]),
    rib('strut', 'A depth: a bar from wall to floor with air below it.', line=[[5, 30], [45, 5]], depth=6,
        shape=[[5, 30], [45, 5], [45, 3], [38.6, 3], [5, 24], [4, 24], [4, 30]],
        formula=lambda p: {'volume': FLOOR + 3 * (40 * 6 - 6 * 9.6 / 2)}),
    rib('slanted_way', 'The way to the body runs aslant.', line=[[20, 30], [40, 20]], towards=[-1, -1],
        shape=[[20, 30], [40, 20], [23, 3], [3, 3], [3, 13]],
        formula=lambda p: {'volume': FLOOR + 3 * area([(20, 30), (40, 20), (25, 5), (5, 5), (5, 15)])}),
    rib('over_steps', 'The floor below the line has a block and a pit: the rib fills down to both.',
        line=[[5, 30], [50, 30], [50, 5]], blocks=[[0, 0, 0, 60, 40, 5], [0, 0, 0, 5, 40, 40], [15, 0, 5, 10, 40, 8]],
        gone=[[32, 10, 2, 8, 20, 10]], shape=[[3, 30], [50, 30], [50, 4], [41, 4], [41, 1], [31, 1], [31, 4], [3, 4]],
        formula=lambda p: {'volume': FLOOR + 10 * 40 * 8 - 8 * 20 * 3 + 3 * (45 * 25 - 80 + 24)}),
    rib('at_a_post', 'Between a round post and the floor: one end is bent.', blocks=[[0, 0, 0, 60, 40, 5]],
        posts=[[15, 20, 0, 8, 35]], line=[[15, 30], [50, 5]], shape=[[15, 30], [50, 5], [50, 3], [15, 3]]),
    rib('hair', 'Two hundredths of a millimetre thick.', line=[[5, 30], [45, 5]], sides=[0.01, 0.01],
        shape=[[5, 30], [45, 5], [45, 3], [3, 3], [3, 30]], formula=lambda p: {'volume': FLOOR + 0.02 * 500}),
    rib('touches_the_edge', 'The line ends in the upper edge of the wall and in the lower one of the floor.',
        line=[[5, 40], [60, 5]], shape=[[5, 40], [60, 5], [60, 3], [3, 3], [3, 40]],
        formula=lambda p: {'volume': FLOOR + 3 * 55 * 35 / 2}),
    rib('far_away', 'Ten metres from the origin.', blocks=[[10000, 0, 5000, 60, 40, 5], [10000, 0, 5000, 5, 40, 40]],
        line=[[10005, 5030], [10045, 5005]], shape=[[10005, 5030], [10045, 5005], [10045, 5003], [10003, 5003], [10003, 5030]],
        no_scad='its numbers have 24 bits: 0.001 mm at ten metres', formula=lambda p: {'volume': FLOOR + 1500}),
    rib('slot', 'A groove of three straight sides behind an open line.', slot=True, blocks=[[0, 0, 0, 60, 40, 30]],
        line=[[10, 40], [12, 20], [30, 12], [50, 40]], towards=[0, 1], sides=[3, 2],
        shape=[[10, 40], [12, 20], [30, 12], [50, 40]]),
    rib('slot_strip', 'A groove of equal depth into a slanted line across the block.', slot=True,
        blocks=[[0, 0, 0, 60, 40, 30]], line=[[-5, 20], [65, 26]], depth=5, sides=[3, 3],
        shape=[[-5, 20], [65, 26], [65, 21], [-5, 15]], formula=lambda p: {'volume': 72000 - 60 * 5 * 6}),
    rib('slot_through', 'A groove through all behind the line, longer than given.', slot=True, extend=1,
        blocks=[[0, 0, 0, 60, 40, 30]], line=[[20, 20], [40, 24]], sides=[3, 3],
        shape=[[-10, 14], [70, 30], [70, -10], [-10, -10]], formula=lambda p: {'volume': 72000 - 6 * 60 * 22}),
    rib('slot_bent', 'A groove behind an arc.', slot=True, blocks=[[0, 0, 0, 60, 40, 30]], line=[], arc=[30, 45, 25, 180, 360],
        towards=[0, 1], depth=30, sides=[4, 4], shape=[], bulge=[30, 45, 25], within=[0, 0, 60, 50]),
]
