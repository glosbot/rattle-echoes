# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Ribs and grooves around an axis, from an open line to the body."""
from math import pi

from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
from OCP.gp import gp_Circ
from judge import Case
from occt import cut, frame, join, line, polygon, revolve, turned
from ops.holes_rib import BODY, SCENE, scene

# The axis is that of z through the origin. `shape` holds the corners of what is turned as distance and height, and leads
# into the body; `ring` is a tube of a torus that is added to it. `angles` are the begin and the end of the turn.
RING = SCENE + '''
module ring() rotate([0, 0, angles[0]]) rotate_extrude(angle = angles[1] - angles[0]) polygon(shape);
'''
LINE = dict(line=[], arc=[], extend=0, depth=0, inwards=1, angles=[0, 360])


def ring(p):
    face = polygon([(r, 0, z) for r, z in p.shape])
    return turned(revolve(face, p.angles[1] - p.angles[0]), p.angles[0])


def bead(p):
    """Half a disc turned around the axis: its arc is the outer half of the tube of a torus."""
    r, z, tube = p.arc[:3]
    half = BRepBuilderAPI_MakeEdge(gp_Circ(frame((r, 0, z), (0, -1, 0), (1, 0, 0)), float(tube)), -pi / 2, pi / 2).Edge()
    wire = BRepBuilderAPI_MakeWire(half, line((r, 0, z - tube), (r, 0, z + tube))).Wire()
    return revolve(BRepBuilderAPI_MakeFace(wire, True).Face())


def around(name, why, slot=False, occt=None, no_scad=None, formula=None, **given):
    given = {**BODY, **LINE, **given, 'slot': int(slot)}
    occt = occt or (lambda p: (cut if slot else join)(scene(p), ring(p)))
    if no_scad:
        return Case(name, why, given, occt=occt, no_scad=no_scad, formula=formula)
    return Case(name, why, given, occt=occt, formula=formula,
                scad=RING + ('difference' if slot else 'union') + '() { scene(); ring(); }')


SHAFT = dict(posts=[[0, 0, 0, 10, 40]])
TUBE = dict(posts=[[0, 0, 0, 20, 40]], bores=[[0, 0, -1, 14, 42]])


def cones(*parts):
    """The volume of rings between two heights, each with the radii at its lower and at its upper end."""
    return sum(pi / 3 * h * (a * a + a * b + b * b) for a, b, h in parts)


CASES = [
    around('collar', 'A square collar on a shaft, from a line with three sides.', **SHAFT,
           line=[[10, 12], [16, 12], [16, 20], [10, 20]], shape=[[8, 12], [16, 12], [16, 20], [8, 20]],
           formula=lambda p: {'volume': 4000 * pi + 8 * pi * 156}),
    around('cone', 'A line aslant: a cone on a shaft with a step.', posts=[[0, 0, 0, 10, 40], [0, 0, 0, 18, 6]],
           line=[[18, 6], [10, 30]], shape=[[18, 6], [10, 30], [8, 30], [8, 4], [18, 4]],
           formula=lambda p: {'volume': pi * (324 * 6 + 100 * 10) + cones((18, 10, 24))}),
    around('extended', 'A line that ends in the air: it goes on to the flange and to the shaft.', extend=1,
           posts=[[0, 0, 0, 10, 40], [0, 0, 0, 30, 6]], line=[[20, 16], [14, 24]],
           shape=[[10, 88 / 3], [27.5, 6], [27.5, 4], [8, 4], [8, 88 / 3]],
           formula=lambda p: {'volume': pi * (900 * 6 + 100 * (34 - 70 / 3)) + cones((27.5, 10, 70 / 3))}),
    around('in_a_bore', 'A ring in a tube: the body lies outside of the line.', inwards=0, **TUBE,
           line=[[14, 12], [9, 15], [9, 20], [14, 26]], shape=[[15, 12], [14, 12], [9, 15], [9, 20], [14, 26], [15, 26]],
           formula=lambda p: {'volume': pi * 204 * 40 + pi * 196 * 14 - cones((14, 9, 3), (9, 9, 5), (9, 14, 6))}),
    around('half', 'Half a turn, with two flat ends.', **SHAFT, angles=[30, 210],
           line=[[10, 12], [16, 12], [16, 20], [10, 20]], shape=[[8, 12], [16, 12], [16, 20], [8, 20]],
           formula=lambda p: {'volume': 4000 * pi + 4 * pi * 156}),
    around('bead', 'An arc: a bead of half a circle on a shaft.', **SHAFT, arc=[10, 20, 5, -90, 90], shape=[],
           occt=lambda p: join(scene(p), bead(p)),
           no_scad="its rings of rings need more facets than it can cut",
           formula=lambda p: {'volume': 4000 * pi + 2 * pi * (10 + 20 / (3 * pi)) * 12.5 * pi, 'faces': 5}),
    around('on_a_square', 'A collar on a square bar: the bar is not round.', blocks=[[-8, -8, 0, 16, 16, 40]],
           line=[[4, 12], [15, 12], [15, 18], [4, 18]], shape=[[0, 12], [15, 12], [15, 18], [0, 18]],
           formula=lambda p: {'volume': 256 * 34 + 225 * pi * 6}),
    around('hair', 'A collar two hundredths of a millimetre high above the shaft.', **SHAFT,
           line=[[10, 12], [10.02, 12], [10.02, 20], [10, 20]], shape=[[8, 12], [10.02, 12], [10.02, 20], [8, 20]],
           formula=lambda p: {'volume': 4000 * pi + 8 * pi * (10.02 ** 2 - 100)}),
    around('depth', 'A depth: a sleeve around the shaft at a flange, with air between it and the shaft.', depth=3,
           posts=[[0, 0, 0, 10, 40], [0, 0, 0, 30, 6]], line=[[20, 5], [20, 18]],
           shape=[[17, 5], [20, 5], [20, 18], [17, 18]],
           formula=lambda p: {'volume': pi * (900 * 6 + 100 * 34 + (400 - 289) * 12)}),
    around('slot', 'A square groove around a shaft.', slot=True, **SHAFT, depth=3, line=[[10, 15], [10, 19]],
           shape=[[7, 15], [12, 15], [12, 19], [7, 19]], formula=lambda p: {'volume': 4000 * pi - 4 * pi * 51}),
    around('slot_leaning', 'A groove with a leaning side, made from the axis outwards.', slot=True, inwards=0, **SHAFT,
           line=[[6, 15], [6, 18], [11, 23]], extend=0, shape=[[6, 15], [6, 18], [11, 23], [11, 15]],
           formula=lambda p: {'volume': 4000 * pi - pi * 64 * 3 - (400 * pi - cones((6, 10, 4)))}),
    around('slot_in_a_bore', 'A groove for a ring in a tube, a quarter of a turn.', slot=True, inwards=0, **TUBE, depth=2,
           angles=[0, 90], line=[[14, 10], [14, 13]], shape=[[13, 10], [16, 10], [16, 13], [13, 13]],
           formula=lambda p: {'volume': pi * 204 * 40 - pi * 60 * 3 / 4}),
]
