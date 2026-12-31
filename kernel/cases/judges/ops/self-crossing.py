# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Self-crossing: where the faces of one body go through each other. Touching is not crossing.

The only number of a case is `crosses`: 1 where the body crosses itself, 0 where it is sound or only touches itself.
A case names the parts of its body; all of them lie in one mesh of ours.

What OpenCascade counts: each part alone is searched with `BOPAlgo_ArgumentAnalyzer` (self-interference), and of every
two parts the common volume is taken (more than 1e-6 mm3 is crossing). Its search for self-interference alone would not
do for two parts: it also names faces that only touch along an edge, in a corner or over an area.

What OpenSCAD counts: the common volume of the two parts (of two blocks: the volume that one loses when the other is
taken from it), beside a cube of 1 mm3 far away, so that nothing is never the answer. It gets the parts unturned: the
volume does not depend on the place. A single skin that crosses itself cannot be given to it.
"""
import itertools
import math

from judge import Case
from occt import box, common, cylinder, cut, fillet, edges, moved, parts, sphere, torus, turned
import occt as helpers


def self_interference(shape):
    from OCP.BOPAlgo import BOPAlgo_ArgumentAnalyzer, BOPAlgo_CheckStatus
    search = BOPAlgo_ArgumentAnalyzer()
    search.SetShape1(shape)
    search.SelfInterMode = True
    search.Perform()
    found = {result.GetCheckStatus() for result in search.GetCheckResult()}
    if BOPAlgo_CheckStatus.BOPAlgo_OperationAborted in found:
        raise ValueError('OpenCascade gives up its search for crossings')
    return BOPAlgo_CheckStatus.BOPAlgo_SelfIntersect in found


def volume(shape):
    from OCP.BRepGProp import BRepGProp
    from OCP.GProp import GProp_GProps
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, props)
    return props.Mass()


def crosses(*solids):
    found = any(self_interference(s) for s in solids)
    found = found or any(volume(common(a, b)) > 1e-6 for a, b in itertools.combinations(solids, 2))
    return {'crosses': float(found)}


def placed(shape, p):
    """First turned around the axis `turn[:3]` through the origin by `turn[3]` degrees, then moved to `at`."""
    return moved(turned(shape, p.turn[3], p.turn[:3]), p.at)


def both(one, two):
    """The common volume of two parts in OpenSCAD. It does not change with the place, so the parts stay where they are
    made: turned, two that touch would overlap by what rounding does to their corners."""
    return 'union() { translate([900, 900, 900]) cube(1); intersection() { %s %s } }' % (one, two)


def seen(m):
    return {'crosses': float(m.volume > 1 + 1e-3)}


def pair(name, why, given, expected, one, two, scad_one=None, scad_two=None, no_scad=None):
    """Two parts, each made by a function of the parameters."""
    if no_scad is None:
        more = dict(scad=both(scad_one, scad_two), scad_is=seen)
    else:
        more = dict(scad=None, no_scad=no_scad)
    return Case(name, why, given, occt=lambda p: crosses(placed(one(p), p), placed(two(p), p)),
                formula=lambda p: {'crosses': expected}, **more)


def alone(name, why, given, expected, make, no_scad):
    """One part."""
    return Case(name, why, given, occt=lambda p: crosses(placed(make(p), p)), scad=None, no_scad=no_scad,
                formula=lambda p: {'crosses': expected})


def skin(points, triangles):
    """A solid of flat triangles that share their corners and sides, however they run through each other."""
    from OCP.BRep import BRep_Builder
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeVertex,
                                    BRepBuilderAPI_MakeWire)
    from OCP.gp import gp_Pnt
    from OCP.TopoDS import TopoDS, TopoDS_Shell, TopoDS_Solid
    corners = [BRepBuilderAPI_MakeVertex(gp_Pnt(*map(float, q))).Vertex() for q in points]
    sides, builder, shell, solid = {}, BRep_Builder(), TopoDS_Shell(), TopoDS_Solid()
    builder.MakeShell(shell)
    for t in triangles:
        wire = BRepBuilderAPI_MakeWire()
        for a, b in zip(t, t[1:] + t[:1]):
            key = (min(a, b), max(a, b))
            if key not in sides:
                sides[key] = BRepBuilderAPI_MakeEdge(corners[key[0]], corners[key[1]]).Edge()
            wire.Add(sides[key] if a < b else TopoDS.Edge_s(sides[key].Reversed()))
        builder.Add(shell, BRepBuilderAPI_MakeFace(wire.Wire(), True).Face())
    builder.MakeSolid(solid)
    builder.Add(solid, shell)
    return solid


def pulled(p):
    """A block of the side `size` whose corner at (size, size, size) went to `tip`, its faces divided from there."""
    points = [[(i & 1) * p.size, (i >> 1 & 1) * p.size, (i >> 2) * p.size] for i in range(8)]
    points[7] = p.tip
    return skin(points, [[0, 2, 3], [0, 3, 1], [0, 1, 5], [0, 5, 4], [0, 4, 6], [0, 6, 2], [7, 6, 4], [7, 4, 5],
                         [7, 5, 1], [7, 1, 3], [7, 3, 2], [7, 2, 6]])


def eight(p):
    """A prism over the outline 0,0 - s,s - s,0 - 0,s, which crosses itself in the middle."""
    s = p.size
    outline = [(0, 0), (s, s), (s, 0), (0, s)]
    points = [[x, y, z] for z in (0, p.height) for x, y in outline]
    triangles = [[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7]]
    for i in range(4):
        k = (i + 1) % 4
        triangles += [[i, k, k + 4], [i, k + 4, i + 4]]
    return skin(points, triangles)


def pipe(p):
    """A round rod of the radius `tube`, bent by 90 degrees around the axis z with the radius `ring`, with a straight
    piece of the length `straight` at both ends; `around` facets round it and `along` in the bend."""
    n, m = int(p.around), int(p.along)
    circle = [(p.ring + p.tube * math.cos(2 * math.pi * i / n), p.tube * math.sin(2 * math.pi * i / n))
              for i in range(n)]
    sections = [[[rho, -p.straight, z] for rho, z in circle]]
    for j in range(m + 1):
        u = math.pi / 2 * j / m
        sections.append([[rho * math.cos(u), rho * math.sin(u), z] for rho, z in circle])
    sections.append([[-p.straight, rho, z] for rho, z in circle])
    points = [q for section in sections for q in section]
    last, triangles = len(sections) - 1, []
    for k in range(last):
        for i in range(n):
            a, b = k * n + i, k * n + (i + 1) % n
            c, d = b + n, a + n
            triangles += [[a, c, b], [a, d, c]]
    for i in range(1, n - 1):
        triangles += [[0, i, i + 1], [last * n, last * n + i + 1, last * n + i]]
    return skin(points, triangles)


def two_rings(name, why, given, expected):
    return pair(name, why, given, expected,
                lambda p: torus(p.ring[0], p.ring[1]),
                lambda p: torus(p.other[0], p.other[1], p.centre, (0, 1, 0)),
                'rotate_extrude() translate([ring[0], 0]) circle(ring[1]);',
                'translate(centre) rotate([90, 0, 0]) rotate_extrude() translate([other[0], 0]) circle(other[1]);')


def blocks(name, why, given, expected):
    """OpenSCAD takes the second block from the first one and sees whether volume is lost: the common part of two that
    touch is a line or a point, which it cannot write."""
    first = math.prod(given['size'])
    one, two = lambda p: box(p.size), lambda p: box(p.other, p.low)
    return Case(name, why, given, occt=lambda p: crosses(placed(one(p), p), placed(two(p), p)),
                formula=lambda p: {'crosses': expected},
                scad='union() { translate([900, 900, 900]) cube(1); difference() { cube(size); translate(low) cube(other); } }',
                scad_is=lambda m: {'crosses': float(m.volume < 1 + first - 1e-3)})


def holed(p):
    return cut(box(p.plate, (-p.plate[0] / 2, -p.plate[1] / 2, 0)), cylinder(p.hole, p.plate[2] + 2, (0, 0, -1)))


def rounded(p):
    block = box(p.size)
    return fillet(block, p.r, edges(block))


def plate(p):
    return box(p.plate, (-p.plate[0] / 2, -p.plate[1] / 2, 0))


def lying(p):
    """A rod along x whose lowest line lies `depth` below the top of the plate."""
    return cylinder(p.r, p.length, (-p.length / 2, 0, p.plate[2] + p.r - p.depth), (1, 0, 0))


SKIN = 'OpenSCAD takes no skin that goes through itself, and only says whether a body is a manifold'
TOUCH = 'OpenSCAD has facets: whether two round walls touch is not to be seen from them'

CASES = [
    alone('corner_through', 'A corner of a block pulled through the opposite face: the crossing lies between faces that '
          'are no neighbours and between some that share a corner.',
          dict(size=10, tip=[4, 5, -3], turn=[1, 2, 3, 37], at=[21, -8, 13]), 1, pulled, SKIN),
    alone('corner_through_by_a_hair', 'The same corner only 0.01 mm below the bottom: a crossing that is thin.',
          dict(size=10, tip=[4, 5, -0.01], turn=[-2, 1, 1, 71], at=[-30, 4, 9]), 1, pulled, SKIN),
    alone('corner_above_the_bottom', 'The corner stops 0.1 mm above the bottom: thin walls that a coarse test calls '
          'crossing.', dict(size=10, tip=[4, 5, 0.1], turn=[1, 2, 3, 37], at=[21, -8, 13]), 0, pulled, SKIN),
    alone('bend_sharper_than_the_pipe', 'A pipe bent with a radius below its own: the two straight ends run through '
          'each other inside the bend.',
          dict(ring=2, tube=5, around=24, along=6, straight=12, turn=[0, 0, 1, 0], at=[0, 0, 0]), 1, pipe, SKIN),
    alone('bend_gentle', 'The same pipe with a wider bend: the inside is narrow and sound.',
          dict(ring=8, tube=5, around=24, along=6, straight=12, turn=[2, -1, 1, 113], at=[-14, 33, 5]), 0, pipe, SKIN),
    alone('prism_over_an_eight', 'A prism over one outline that crosses itself: two walls go through each other in a '
          'line along their middles.', dict(size=10, height=7, turn=[1, 1, 0, 49], at=[7, 11, -19]), 1, eight, SKIN),
    two_rings('rings_that_cross', 'Two rings in one mesh that go through each other: two faces without any edge.',
              dict(ring=[10, 2], other=[9, 1.5], centre=[18, 0, 0.5], turn=[3, -1, 2, 23], at=[4, 5, 6]), 1),
    two_rings('rings_linked', 'Two rings that hang in each other like a chain: their boxes overlap, they do not.',
              dict(ring=[10, 2], other=[10, 2], centre=[10, 0, 0], turn=[1, 3, -2, 84], at=[-25, 0, 12]), 0),
    blocks('blocks_overlap', 'Two blocks in one body that overlap.',
           dict(size=[10, 10, 10], other=[8, 8, 8], low=[6, 5, 4], turn=[1, -2, 2, 58], at=[12, -30, 7]), 1),
    blocks('blocks_overlap_and_end_flush', 'Two blocks that overlap and end in one plane: no face goes through the '
           'inside of another, they only meet at edges.',
           dict(size=[10, 10, 10], other=[10, 10, 10], low=[5, 0, 0], turn=[0, 0, 1, 0], at=[0, 0, 0]), 1),
    blocks('blocks_overlap_by_0_01', 'An overlap of only 0.01 mm.',
           dict(size=[10, 10, 10], other=[8, 6, 6], low=[9.99, 2, 2], turn=[3, 2, 1, 41], at=[-6, 17, 23]), 1),
    blocks('blocks_touch_along_an_edge', 'Four faces meet in one line: touching, not crossing.',
           dict(size=[10, 10, 10], other=[10, 10, 10], low=[10, 10, 0], turn=[1, 1, 1, 29], at=[15, 2, -11]), 0),
    blocks('blocks_touch_in_a_corner', 'Six faces meet in one point.',
           dict(size=[10, 10, 10], other=[10, 10, 10], low=[10, 10, 10], turn=[-1, 2, 1, 97], at=[3, -14, 8]), 0),
    blocks('blocks_with_a_gap_of_0_0001', 'A gap of 0.0001 mm is a gap, however near the faces are.',
           dict(size=[10, 10, 10], other=[10, 10, 10], low=[10.0001, 0, 0], turn=[2, 1, -3, 66], at=[-9, -9, 31]), 0),
    pair('rod_through_a_ball', 'A rod right through a ball in one body: two closed lines on round faces.',
         dict(r=6, rod=2, length=20, turn=[1, 2, -1, 33], at=[8, -5, 14]), 1,
         lambda p: sphere(p.r), lambda p: cylinder(p.rod, p.length, (0, 0, -p.length / 2)),
         'sphere(r);', 'cylinder(r=rod, h=length, center=true);'),
    pair('rod_0_01_deep_in_a_plate', 'A rod that lies 0.01 mm deep in a plate: less than facets can show at once.',
         dict(plate=[40, 40, 8], r=5, length=30, depth=0.01, turn=[1, -1, 2, 52], at=[-18, 6, 3]), 1, plate, lying,
         no_scad=TOUCH),
    pair('rod_on_a_plate', 'A rod that lies on a plate and touches it along a line.',
         dict(plate=[40, 40, 8], r=5, length=30, depth=0, turn=[1, -1, 2, 52], at=[-18, 6, 3]), 0, plate, lying,
         no_scad=TOUCH),
    pair('ball_on_a_face', 'A ball that touches a flat face from outside in one point.',
         dict(plate=[30, 30, 6], r=5, turn=[2, 3, 1, 44], at=[11, -7, 19]), 0, plate,
         lambda p: sphere(p.r, (2, 3, p.plate[2] + p.r)), no_scad=TOUCH),
    pair('pin_that_fills_its_hole', 'A pin as thick as its hole: two round walls on each other that look against each '
         'other.', dict(plate=[30, 30, 8], hole=5, pin=5, turn=[1, 4, 2, 27], at=[5, 9, -13]), 0, holed,
         lambda p: cylinder(p.pin, p.plate[2] + 6, (0, 0, -3)), no_scad=TOUCH),
    pair('pin_0_01_too_thick', 'A pin whose radius is 0.01 mm larger than that of its hole.',
         dict(plate=[30, 30, 8], hole=5, pin=5.01, turn=[1, 4, 2, 27], at=[5, 9, -13]), 1, holed,
         lambda p: cylinder(p.pin, p.plate[2] + 6, (0, 0, -3)), no_scad=TOUCH),
    alone('hollow_block', 'A block with a closed room inside: two skins, one inside the other.',
          dict(size=[20, 16, 12], wall=1.5, turn=[1, 2, 2, 61], at=[-4, 22, 9]), 0,
          lambda p: cut(box(p.size), box([s - 2 * p.wall for s in p.size], [p.wall] * 3)),
          'OpenSCAD says nothing about one body that does not cross itself'),
    alone('plate_with_a_hole', 'A plate with a round hole: round and flat faces that share circles.',
          dict(plate=[30, 30, 8], hole=5, turn=[3, 1, 1, 78], at=[16, -21, 2]), 0, holed,
          'OpenSCAD says nothing about one body that does not cross itself'),
    alone('ring', 'A ring: one face that comes back to itself on both ways round.',
          dict(ring=10, tube=3, turn=[1, 0, 2, 39], at=[-11, 13, 24]), 0, lambda p: torus(p.ring, p.tube),
          'OpenSCAD says nothing about one body that does not cross itself'),
    alone('rounded_block', 'A block with all edges rounded: many faces that pass smoothly into each other.',
          dict(size=[20, 14, 9], r=2, turn=[2, -2, 1, 55], at=[9, 9, -9]), 0, rounded,
          'OpenSCAD has no roundings'),
]
