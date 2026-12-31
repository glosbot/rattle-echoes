# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Divide: surfaces cut by solids, and solids that divide each other into cells, as they once failed."""
# What body/tests/faults finds in page.rs and parts.rs as far as a judge can build it. The ends of these bodies lie in one
# plane on purpose: the shared faces are what failed. OpenSCAD gets the same shapes with clear overlaps.
import math

from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
from OCP.BRepPrimAPI import BRepPrimAPI_MakePrism, BRepPrimAPI_MakeSphere
from OCP.GC import GC_MakeArcOfCircle
from OCP.gp import gp_Vec

from judge import Case
from occt import common, compound, cut, cylinder, extrude, frame, join, polygon, spot

NO_SHEETS = 'OpenSCAD has no surfaces without thickness, and a plate would not have the area of the cut surface'


# A half cylinder surface of radius r, its axis at the height h along x or y, from -r to r; arched upwards.

def barrel(p, along):
    r, h = p.radius, p.height
    way = (1, 0, 0) if along == 'x' else (0, 1, 0)
    side = (0, 1, 0) if along == 'x' else (-1, 0, 0)

    def place(cos, sin, back):
        return spot([side[i] * r * cos + (0, 0, 1)[i] * r * sin + (0, 0, h)[i] - way[i] * back for i in range(3)])
    arc = BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(place(1, 0, r), place(0, 1, r), place(-1, 0, r)).Value()).Edge()
    return BRepPrimAPI_MakePrism(arc, gp_Vec(*(2 * r * w for w in way))).Shape()


def wedges(p, along):
    """Two upright wedges that open towards both ends of the axis `along`; a surface cut with them keeps the other half."""
    reach = p.radius + p.margin
    way = (1, 0) if along == 'x' else (0, 1)
    across = (-way[1], way[0])
    both = []
    for side in (1, -1):
        ground = [(0.0, 0.0), *[((way[0] + s * across[0]) * side * reach, (way[1] + s * across[1]) * side * reach)
                                 for s in (-1, 1)]]
        both.append(extrude(polygon([(x, y, -1) for x, y in ground]), 90))
    return compound(both)


def opening(p, steps=4000):
    """The area of the barrel over a round hole of radius `hole` seen along z: R/sqrt(R^2 - y^2) over the disc, with
    y = hole sin t."""
    r, a = p.radius, p.hole
    total = 0.0
    for i in range(steps):
        t = math.pi * ((i + 0.5) / steps - 0.5)
        total += 2 * a * a * math.cos(t) ** 2 * r / math.sqrt(r * r - (a * math.sin(t)) ** 2) * math.pi / steps
    return total


def cut_barrel(p):
    return cut(barrel(p, 'x'), cylinder(p.radius, 2 * p.reach, (0, -p.reach, p.height), (0, 1, 0)))


def vault(p):
    return join(cut(barrel(p, 'x'), wedges(p, 'y')), cut(barrel(p, 'y'), wedges(p, 'x')))


def holes(p):
    out = cut(barrel(p, 'x'), wedges(p, 'y'))
    for x in p.at:
        out = cut(out, cylinder(p.hole, 50, (x, 0, p.height)))
    return out


R = 45.0
SHEETS = [
    Case('barrel_cut', 'A half cylinder surface is cut by a solid cylinder of its own radius; the two cross in ellipses '
         'that meet in one point, and the cut was refused.', dict(radius=R, height=40, reach=48), occt=cut_barrel,
         no_scad=NO_SHEETS, formula=lambda p: {'area': 2 * (math.pi - 2) * p.radius ** 2}),
    Case('barrel_vault', 'The four pieces of two crossing half barrels are one surface; small pieces of no area were left '
         'at the corners where the arches start.', dict(radius=R, height=40, margin=3), occt=vault, no_scad=NO_SHEETS,
         formula=lambda p: {'area': (4 * math.pi - 8) * p.radius ** 2}),
    Case('barrel_openings', 'Two upright round rods through a half barrel that ends on wedges; this did not finish.',
         dict(radius=R, height=40, margin=3, hole=9, at=[27, -27]), occt=holes, no_scad=NO_SHEETS,
         formula=lambda p: {'area': (2 * math.pi - 4) * p.radius ** 2 - 2 * opening(p)}),
]


# Three discs

def discs(p):
    q = p.side / math.sqrt(3)
    return [cylinder(p.radius, p.height, (q * math.cos(math.radians(a)), q * math.sin(math.radians(a)), 0))
            for a in (90, 210, 330)]


def lens(r, d):
    """What two discs of radius r share, their middles d apart."""
    return 2 * r * r * math.acos(d / (2 * r)) - d / 2 * math.sqrt(4 * r * r - d * d)


def middle(r, d):
    """What three discs share whose middles make a triangle of side d: a triangle and three slices of the circles."""
    inner = math.sqrt(r * r - d * d / 4) - d / (2 * math.sqrt(3))       # from the middle of the three to a corner
    chord = inner * math.sqrt(3)
    angle = 2 * math.asin(chord / (2 * r))
    return math.sqrt(3) / 4 * chord ** 2 + 1.5 * r * r * (angle - math.sin(angle))


def disc_volume(p, which):
    r, d, h = p.radius, p.side, p.height
    one, two, three = math.pi * r * r, lens(r, d), middle(r, d)
    areas = {'join': 3 * one - 3 * two + three, 'all': three, 'one': one - 2 * two + three, 'two': two - three,
             'pair': two}
    return {'volume': areas[which] * h}


DISCS = dict(radius=36, height=10, side=38)
CORNERS = 'c = side / sqrt(3); module d(a, z, h) translate([c*cos(a), c*sin(a), z]) cylinder(r = radius, h = h);\n'


def disc_case(name, why, which, work, scad, faces):
    return Case(name, why, dict(DISCS), occt=work, scad=CORNERS + scad,
                formula=lambda p: {**disc_volume(p, which), 'faces': faces}, fn=(384, 768, 1536))


CELLS = [
    disc_case('discs_join', 'The join of three discs whose flat ends lie in the same two planes.', 'join',
              lambda p: join(*discs(p)), 'union() { d(90, 0, height); d(210, 0, height); d(330, 0, height); }', 5),
    disc_case('discs_all', 'The part that all three discs share: three curved walls between two flat ends.', 'all',
              lambda p: common(*discs(p)),
              'intersection() { d(90, 0, height); d(210, -1, height + 2); d(330, -2, height + 4); }', 5),
    disc_case('discs_one', 'The cell of one disc alone, cut off by the two others in the planes of its own ends.', 'one',
              lambda p: cut(discs(p)[0], *discs(p)[1:]),
              'difference() { d(90, 0, height); d(210, -1, height + 2); d(330, -2, height + 4); }', 5),
    disc_case('discs_two', 'The cell that two discs share and the third one does not reach.', 'two',
              lambda p: cut(common(*discs(p)[:2]), discs(p)[2]),
              'difference() { intersection() { d(90, 0, height); d(210, -1, height + 2); } d(330, -2, height + 4); }',
              5),
]


# Seven bars along x that begin and end in the same planes: a thick one, and in it three tubes around three cores.

def bars(p):
    big = cylinder(p.big, p.long, (0, 0, 0), (1, 0, 0))
    rods = []
    for radius in (p.tube, p.core):
        for a in (90, 210, 330):
            at = (0, p.out * math.cos(math.radians(a)), p.out * math.sin(math.radians(a)))
            rods.append(cylinder(radius, p.long, at, (1, 0, 0)))
    return big, rods[:3], rods[3:]


BARS = ('module b(a, r, out, z, h) translate([z, out*cos(a), out*sin(a)]) rotate([0, 90, 0]) cylinder(r = r, h = h);\n'
        'module main(z, h) translate([z, 0, 0]) rotate([0, 90, 0]) cylinder(r = big, h = h);\n')


def bar_cases(name, tube):
    given = dict(big=14, long=70, tube=tube, core=3, out=6.6)
    return [
        Case('bars_%s_rest' % name, 'The thick bar without the three thinner ones that begin in the plane of its end.',
             given, occt=lambda p: cut(bars(p)[0], *bars(p)[1]),
             scad=BARS + 'difference() { main(0, long); for (a = [90, 210, 330]) b(a, tube, out, -1, long + 2); }',
             formula=lambda p: {'volume': math.pi * p.long * (p.big ** 2 - 3 * p.tube ** 2)}),
        Case('bars_%s_tube' % name, 'A tube between a thin bar and its core, all ends in one plane.', given,
             occt=lambda p: cut(bars(p)[1][0], bars(p)[2][0]),
             scad=BARS + 'difference() { b(90, tube, out, 0, long); b(90, core, out, -1, long + 2); }',
             formula=lambda p: {'volume': math.pi * p.long * (p.tube ** 2 - p.core ** 2), 'faces': 4}),
    ]


BAR_CASES = [c for name, tube in (('5', 5.0), ('525', 5.25), ('55', 5.5)) for c in bar_cases(name, tube)] + [
    Case('bars_core', 'A core inside a tube: its ends lie in the planes of both.',
         dict(big=14, long=70, tube=5.5, core=3, out=6.6), occt=lambda p: bars(p)[2][0],
         scad=BARS + 'b(90, core, out, 0, long);', formula=lambda p: {'volume': math.pi * p.long * p.core ** 2}),
    Case('bars_join', 'All seven bars joined are the thick one alone.',
         dict(big=14, long=70, tube=5.5, core=3, out=6.6), occt=lambda p: join(bars(p)[0], *bars(p)[1], *bars(p)[2]),
         scad=BARS + 'main(0, long);', formula=lambda p: {'volume': math.pi * p.long * p.big ** 2, 'faces': 3}),
]


# Three balls

def balls(p):
    # The poles lie along y: with them along z OpenCascade gave the cell of one ball a box that reaches to y = -12.9,
    # though nothing of it lies below y = 0, where the three spheres cross.
    q = p.side / math.sqrt(3)
    return [BRepPrimAPI_MakeSphere(frame((q * math.cos(math.radians(a)), q * math.sin(math.radians(a)), 0), (0, 1, 0)),
                                   float(p.radius)).Shape() for a in (90, 210, 330)]


BALLS = ('c = side / sqrt(3); module ball(a) translate([c*cos(a), c*sin(a), 0]) sphere(r = radius);\n')


def ball_case(name, why, work, scad, formula=None):
    return Case(name, why, dict(radius=36, side=40), occt=work, scad=BALLS + scad, formula=formula)


BALL_CASES = [
    ball_case('balls_join', 'The join of three balls that go into each other; dividing them took ten seconds.',
              lambda p: join(*balls(p)), 'union() { ball(90); ball(210); ball(330); }'),
    ball_case('balls_all', 'The part that three balls share.', lambda p: common(*balls(p)),
              'intersection() { ball(90); ball(210); ball(330); }'),
    ball_case('balls_one', 'The cell of one ball alone.', lambda p: cut(balls(p)[0], *balls(p)[1:]),
              'difference() { ball(90); ball(210); ball(330); }'),
    ball_case('balls_two', 'The cell that two balls share and the third one does not reach.',
              lambda p: cut(common(*balls(p)[:2]), balls(p)[2]),
              'difference() { intersection() { ball(90); ball(210); } ball(330); }'),
    ball_case('balls_pair', 'What two of three balls share, the third one aside: a lens with a closed formula.',
              lambda p: common(*balls(p)[:2]), 'intersection() { ball(90); ball(210); }',
              lambda p: {'volume': math.pi * (4 * p.radius + p.side) * (2 * p.radius - p.side) ** 2 / 12}),
]

CASES = SHEETS + CELLS + BAR_CASES + BALL_CASES
