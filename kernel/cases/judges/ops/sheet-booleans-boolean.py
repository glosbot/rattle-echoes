# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Booleans of surface bodies with each other and with solids: cut, common, join, pieces and crossing curves."""
from math import pi, sqrt, cos, sin, radians, hypot

import numpy as np

from judge import Case
from occt import (Refused, box, centre_of, compound, cone, cylinder, extrude, faces, line, parts, polygon,
                  sphere, surface_of)

try:
    from OCP.Bnd import Bnd_Box
    from OCP.BRepAdaptor import BRepAdaptor_Curve, BRepAdaptor_Surface
    from OCP.BRepAlgoAPI import BRepAlgoAPI_BuilderAlgo, BRepAlgoAPI_Common, BRepAlgoAPI_Cut, BRepAlgoAPI_Section
    from OCP.BRepBndLib import BRepBndLib
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
    from OCP.BRepGProp import BRepGProp
    from OCP.GeomAbs import GeomAbs_Plane
    from OCP.GProp import GProp_GProps
    from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_SOLID
    from OCP.TopExp import TopExp
    from OCP.TopTools import TopTools_IndexedDataMapOfShapeListOfShape, TopTools_ListOfShape
    from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Pnt, gp_Vec
except ImportError:
    pass                            # the judge says itself that OpenCascade is missing


def circle_edge(c, r, a0=0.0, a1=360.0, up=(0, 0, 1), along=(1, 0, 0)):
    ring = gp_Circ(gp_Ax2(gp_Pnt(*map(float, c)), gp_Dir(*map(float, up)), gp_Dir(*map(float, along))), float(r))
    return BRepBuilderAPI_MakeEdge(ring, radians(a0), radians(a1)).Edge()


def round_faces(solid):
    return compound([f for f in faces(solid) if BRepAdaptor_Surface(f).GetType() != GeomAbs_Plane])


def build(kind, v):
    """One body from its word and numbers. Surface bodies are faces and shells, the others solids."""
    if kind == 'plate':             # x0 y0 x1 y1 z
        x0, y0, x1, y1, z = v
        return polygon([(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)])
    if kind == 'aslant':            # cx cy cz tilt half
        x, y, z, t, h = v
        u, w = np.array([cos(radians(t)), 0, sin(radians(t))]), np.array([0.0, 1, 0])
        c = np.array([x, y, z], dtype=float)
        return polygon([c + h * (i * u + j * w) for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))])
    if kind == 'wall':              # x1 y1 x2 y2 z0 z1
        x1, y1, x2, y2, z0, z1 = v
        return extrude(line((x1, y1, z0), (x2, y2, z0)), z1 - z0)
    if kind == 'tube':              # cx cy r z0 z1
        x, y, r, z0, z1 = v
        return round_faces(cylinder(r, z1 - z0, (x, y, z0)))
    if kind == 'xtube':             # x0 cy cz r length
        x, y, z, r, h = v
        return round_faces(cylinder(r, h, (x, y, z), (1, 0, 0)))
    if kind == 'arc':               # cx cy r start end z0 z1
        x, y, r, a0, a1, z0, z1 = v
        return extrude(circle_edge((x, y, z0), r, a0, a1), z1 - z0)
    if kind == 'slot':              # cx cy half r z0 z1
        x, y, h, r, z0, z1 = v
        wire = BRepBuilderAPI_MakeWire()
        for edge in (line((x - h, y - r, z0), (x + h, y - r, z0)), circle_edge((x + h, y, z0), r, -90, 90),
                     line((x + h, y + r, z0), (x - h, y + r, z0)), circle_edge((x - h, y, z0), r, 90, 270)):
            wire.Add(edge)
        return extrude(wire.Wire(), z1 - z0)
    if kind == 'disc':              # cx cy z r
        x, y, z, r = v
        return BRepBuilderAPI_MakeFace(BRepBuilderAPI_MakeWire(circle_edge((x, y, z), r)).Wire(), True).Face()
    if kind == 'cone':              # cx cy z0 r1 r2 h
        x, y, z, r1, r2, h = v
        return round_faces(cone(r1, r2, h, (x, y, z)))
    if kind == 'ball':              # cx cy cz r
        return round_faces(sphere(v[3], v[:3]))
    if kind == 'block':             # x y z a b c
        try:
            return box(v[3:], v[:3])
        except Exception as error:      # a box without width is reported in OpenCascade's own way
            raise Refused('box: %s' % type(error).__name__) from None
    if kind == 'pin':               # cx cy z0 r h
        return cylinder(v[3], v[4], v[:3])
    if kind == 'rod':               # x0 cy cz r length, a pin along x
        return cylinder(v[3], v[4], v[:3], (1, 0, 0))
    if kind == 'yrod':              # cx y0 cz r length, a pin along y
        return cylinder(v[3], v[4], v[:3], (0, 1, 0))
    if kind == 'orb':               # cx cy cz r
        return sphere(v[3], v[:3])
    raise ValueError(kind)


def made(p):
    return [build(getattr(p, x + '_kind'), getattr(p, x)) for x in 'abcd'[:p.n]]


def run(maker):
    maker.Build()
    if not maker.IsDone():
        raise Refused('OpenCascade does not finish')
    return maker.Shape()


def cut(p):
    body, *tools = made(p)
    for tool in tools:
        body = run(BRepAlgoAPI_Cut(body, tool))
    return body


def common(p):
    a, b = made(p)
    return run(BRepAlgoAPI_Common(a, b))


def general(shapes):
    maker, list_ = BRepAlgoAPI_BuilderAlgo(), TopTools_ListOfShape()
    for s in shapes:
        list_.Append(s)
    maker.SetArguments(list_)
    return maker, run(maker)


def box_of(shape):
    limits = Bnd_Box()
    BRepBndLib.AddOptimal_s(shape, limits, False, False)
    limits.SetGap(0.0)
    return list(limits.Get())


def joined(p):
    """A join that stays one face on each surface, so it is compared as a shape."""
    # Each face once: what both have lies twice in the compound of OpenCascade.
    return compound(parts(general(made(p))[1], TopAbs_FACE))


def separated(p):
    """A join as numbers: faces hang together over an edge only when exactly two faces meet there."""
    whole = general(made(p))[1]
    skin = parts(whole, TopAbs_FACE)
    owners = TopTools_IndexedDataMapOfShapeListOfShape()
    TopExp.MapShapesAndUniqueAncestors_s(whole, TopAbs_EDGE, TopAbs_FACE, owners)
    group = list(range(len(skin)))

    def top(i):
        while group[i] != i:
            i = group[i]
        return i
    for i in range(1, owners.Extent() + 1):
        sides = [next(k for k, f in enumerate(skin) if f.IsSame(s)) for s in owners.FindFromIndex(i)]
        if len(sides) == 2:
            group[top(sides[0])] = top(sides[1])
    areas = {}
    for k, f in enumerate(skin):
        areas[top(k)] = areas.get(top(k), 0.0) + surface_of(f).Mass()
    all_ = compound(skin)
    found = {'area': surface_of(all_).Mass(), 'centre': centre_of(surface_of(all_)), 'box': box_of(all_),
             'parts': len(areas)}
    for k, a in enumerate(sorted(areas.values())):
        found['area%d' % (k + 1)] = a
    return found


def pieces(p):
    """Every piece of the surface bodies and every room of the solids."""
    shapes = made(p)
    maker, whole = general(shapes)
    rooms = parts(whole, TopAbs_SOLID)
    found = []
    for s in shapes:
        if parts(s, TopAbs_SOLID):
            continue
        for f in faces(s):
            for g in list(maker.Modified(f)) or [f]:
                if not any(g.IsSame(h) for h in found):
                    found.append(g)
    result = {'pieces': len(found), 'rooms': len(rooms)}
    for k, a in enumerate(sorted(surface_of(f).Mass() for f in found)):
        result['area%d' % (k + 1)] = a
    volumes = []
    for s in rooms:
        props = GProp_GProps()
        BRepGProp.VolumeProperties_s(s, props)
        volumes.append(props.Mass())
    for k, v in enumerate(sorted(volumes)):
        result['volume%d' % (k + 1)] = v
    return result


def section(p):
    a, b = made(p)
    maker = BRepAlgoAPI_Section(a, b, False)
    maker.Approximation(True)       # without it a curve of the fourth degree is 0.1 um off
    found = parts(run(maker), TopAbs_EDGE)
    if not found:
        return compound([])
    # Length and centre by Gauss's rule over many pieces of each edge: OpenCascade's own measure of an ellipse or
    # of an approximated curve is off by more than 0.001 %.
    places, weights = np.polynomial.legendre.leggauss(8)
    length, first = 0.0, np.zeros(3)
    for edge in found:
        curve = BRepAdaptor_Curve(edge)
        ends = np.linspace(curve.FirstParameter(), curve.LastParameter(), 201)
        for low, high in zip(ends, ends[1:]):
            for x, w in zip(places, weights):
                at, way = gp_Pnt(), gp_Vec()
                curve.D1(float((low + high + x * (high - low)) / 2), at, way)
                step = way.Magnitude() * w * (high - low) / 2
                length += step
                first += step * np.array([at.X(), at.Y(), at.Z()])
    return {'length': length, 'centre': list(first / length), 'box': box_of(compound(found))}


def bodies(*all_):
    given = {'n': len(all_)}
    for letter, (kind, v) in zip('abcd', all_):
        given[letter + '_kind'] = kind
        given[letter] = v
    return given


def case(name, why, all_, occt, scad=None, no_scad=None, **more):
    if scad is None and no_scad is None and not more.get('refused'):
        no_scad = ('OpenSCAD measures no curves' if occt is section else
                   'a plate of 1 mm would not have the area of this result')
    return Case(name, why, bodies(*all_), occt=occt, scad=scad, no_scad=no_scad,
                scad_is=(lambda m: {'area': m.volume}) if scad else None, **more)


# What a body is in OpenSCAD. A surface body is a plate or a ring of 1 mm.

def plate(x='a', down=False):
    z = '%s[4] - 1' % x if down else '%s[4]' % x
    return 'translate([{0}[0], {0}[1], {1}]) cube([{0}[2] - {0}[0], {0}[3] - {0}[1], 1]);'.format(x, z)


def wall(x='a'):
    return ('translate([{0}[0], {0}[1], {0}[4]]) rotate([0, 0, atan2({0}[3] - {0}[1], {0}[2] - {0}[0])]) '
            'translate([0, -0.5, 0]) cube([norm([{0}[2] - {0}[0], {0}[3] - {0}[1]]), 1, {0}[5] - {0}[4]]);').format(x)


def ring(x='a'):
    return ('translate([{0}[0], {0}[1], {0}[3]]) difference() {{ cylinder(r = {0}[2] + 0.5, h = {0}[4] - {0}[3]); '
            'translate([0, 0, -1]) cylinder(r = {0}[2] - 0.5, h = {0}[4] - {0}[3] + 2); }}').format(x)


def slotted(x='a'):
    one = 'hull() {{ for (s = [-1, 1]) translate([{0}[0] + s * {0}[2], {0}[1]]) circle(r = {0}[3] {1} 0.5); }}'
    return ('translate([0, 0, {0}[4]]) linear_extrude({0}[5] - {0}[4]) difference() {{ {1} {2} }}'
            .format(x, one.format(x, '+'), one.format(x, '-')))


def block(x='b'):
    return 'translate([{0}[0], {0}[1], {0}[2]]) cube([{0}[3], {0}[4], {0}[5]]);'.format(x)


def pin(x='b'):
    return 'translate([{0}[0], {0}[1], {0}[2]]) cylinder(r = {0}[3], h = {0}[4]);'.format(x)


def minus(a, *b):
    return 'difference() { %s %s }' % (a, ' '.join(b))


def both(a, b):
    return 'intersection() { %s %s }' % (a, b)


def either(*a):
    return 'union() { %s }' % ' '.join(a)


def ellipse_length(a, b):
    t = np.linspace(0, 2 * pi, 4001)[:-1]
    return float(np.hypot(a * np.sin(t), b * np.cos(t)).mean() * 2 * pi)


def crossing_length(big, small):
    """Of the two curves in which cylinders with these radii cross at a right angle."""
    t = np.linspace(0, 2 * pi, 4001)[:-1]
    along = small * small * np.cos(t) * np.sin(t) / np.sqrt(big * big - (small * np.cos(t)) ** 2)
    return float(2 * np.hypot(along, small).mean() * 2 * pi)


BIG = ('plate', [-20, -20, 20, 20, 3])
BLOCK = ('block', [-5, -5, 0, 10, 10, 10])
SLOT = ('slot', [0, 0, 8, 5, 0, 10])
ROUND = 32 + 10 * pi            # length of that slot


CUT = [
    case('cut_plate_by_block', 'A block takes a square window out of a flat sheet.',
         [BIG, BLOCK], cut, minus(plate(), block()), formula=lambda p: {'area': 1500, 'faces': 1, 'edges': 8}),
    case('cut_plate_by_pin', 'A pin leaves a round hole in a flat sheet.',
         [BIG, ('pin', [1, 2, 0, 6, 10])], cut, minus(plate(), pin()),
         formula=lambda p: {'area': 1600 - 36 * pi, 'faces': 1}),
    case('cut_plate_by_ball', 'A ball leaves a round hole: the circle is where flat and round cross.',
         [('plate', [-20, -20, 20, 20, 6]), ('orb', [0, 0, 0, 10])], cut,
         formula=lambda p: {'area': 1600 - 64 * pi, 'faces': 1}),
    case('cut_plate_on_skin', 'A sheet partly on the top of a block: what lies on the skin is taken away.',
         [('plate', [-5, -5, 15, 5, 10]), ('block', [0, 0, 0, 10, 10, 10])], cut,
         minus(plate(down=True), block()), formula=lambda p: {'area': 150, 'faces': 1}),
    case('cut_wholly_inside', 'A sheet inside a solid: nothing is left.',
         [('plate', [-2, -2, 2, 2, 5]), BLOCK], cut, minus(plate(), block())),
    case('cut_wholly_outside', 'A sheet beside a solid stays as it is.',
         [('plate', [20, 0, 30, 4, 5]), BLOCK], cut, minus(plate(), block()),
         formula=lambda p: {'area': 40, 'faces': 1, 'edges': 4}),
    case('cut_touching_edge', 'A sheet that touches a block only along an edge loses nothing.',
         [('plate', [5, -5, 15, 5, 10]), BLOCK], cut, minus(plate(), block()),
         formula=lambda p: {'area': 100, 'faces': 1, 'edges': 4}),
    case('cut_coplanar', 'Two sheets that overlap in one plane: the overlap is taken away.',
         [('plate', [0, 0, 20, 10, 2]), ('plate', [12, -5, 30, 5, 2])], cut, minus(plate(), plate('b')),
         formula=lambda p: {'area': 160, 'faces': 1, 'edges': 6}),
    case('cut_three_tools', 'A block, a pin and a sheet in the same plane, all taken from one sheet.',
         [BIG, ('block', [-15, -15, 0, 8, 8, 10]), ('pin', [8, 8, 0, 4, 10]), ('plate', [5, -15, 18, -10, 3])], cut,
         minus(plate(), block(), pin('c'), plate('d')),
         formula=lambda p: {'area': 1600 - 64 - 16 * pi - 65, 'faces': 1}),
    # The seam of OpenCascade lies at x > 0; a window over it would count its arcs there as two edges each.
    case('cut_tube_by_block', 'A block takes a half ring out of a round sheet.',
         [('tube', [0, 0, 5, 0, 20]), ('block', [-10, -10, 5, 10, 20, 5])], cut, minus(ring(), block()),
         formula=lambda p: {'area': 200 * pi - 25 * pi, 'faces': 1}),
    case('cut_tube_on_pin_skin', 'A round sheet and a pin of the same radius: the band on its skin is taken away.',
         [('tube', [0, 0, 5, 0, 20]), ('pin', [0, 0, 5, 5, 5])], cut,
         formula=lambda p: {'area': 150 * pi, 'faces': 2}),
    case('cut_cone_by_block', 'A block takes a band out of a cone surface: two pieces.',
         [('cone', [0, 0, 0, 8, 3, 10]), ('block', [-20, -20, 4, 40, 40, 3])], cut,
         formula=lambda p: {'area': pi * sqrt(125) * 11 - pi * 10.5 * 3 * sqrt(1.25), 'faces': 2}),
    case('cut_ball_by_block', 'A block takes the cap off a ball surface.',
         [('ball', [0, 0, 0, 5]), ('block', [-10, -10, 2, 20, 20, 10])], cut,
         formula=lambda p: {'area': 70 * pi, 'faces': 1}),
    case('cut_ball_by_pin', 'A pin takes both caps out of a ball surface: round on round.',
         [('ball', [0, 0, 0, 10]), ('pin', [0, 0, -15, 6, 30])], cut,
         formula=lambda p: {'area': 320 * pi, 'faces': 1}),
    case('cut_tube_by_crossing_pin', 'A pin across a round sheet leaves two holes with curved borders.',
         [('tube', [0, 0, 5, -10, 10]), ('yrod', [0, -10, 0, 2, 20])], cut),
    case('cut_slot_by_block', 'Half of a wall that passes smoothly from lines to arcs is taken away.',
         [SLOT, ('block', [0, -20, -5, 30, 40, 20])], cut, minus(slotted(), block()),
         formula=lambda p: {'area': ROUND * 5}),
    case('cut_far_away', 'A sheet with a round hole 5000 mm from the origin.',
         [('plate', [5000, 5000, 5040, 5040, 5003]), ('pin', [5020, 5018, 5000, 6, 10])], cut,
         no_scad='facets 5000 mm from the origin lie in an STL file with too few digits',
         formula=lambda p: {'area': 1600 - 36 * pi, 'faces': 1}),
    case('cut_tiny_on_huge', 'A hole of 0.05 mm radius in a sheet of 2 m.',
         [('plate', [-1000, -1000, 1000, 1000, 0]), ('pin', [0.3, 0.2, -1, 0.05, 2])], cut,
         formula=lambda p: {'area': 4e6 - pi * 0.0025, 'faces': 1, 'edges': 5}),
    case('cut_tool_without_width', 'A tool without width is no solid: wrong input.',
         [BIG, ('block', [0, 0, 0, 0, 10, 10])], cut, refused=True),
]

COMMON = [
    case('common_plate_block', 'What a sheet has inside a block.',
         [BIG, BLOCK], common, both(plate(), block()), formula=lambda p: {'area': 100, 'faces': 1, 'edges': 4}),
    case('common_plate_pin', 'A disc out of a flat sheet.',
         [BIG, ('pin', [1, 2, 0, 6, 10])], common, both(plate(), pin()),
         formula=lambda p: {'area': 36 * pi, 'faces': 1, 'edges': 1}),
    case('common_plate_ball', 'A disc where a ball goes through a sheet.',
         [('plate', [-20, -20, 20, 20, 6]), ('orb', [0, 0, 0, 10])], common,
         formula=lambda p: {'area': 64 * pi, 'faces': 1, 'edges': 1}),
    case('common_on_skin', 'A sheet partly on the top of a block: what lies on the skin belongs to both.',
         [('plate', [-5, -5, 15, 5, 10]), ('block', [0, 0, 0, 10, 10, 10])], common,
         both(plate(down=True), block()), formula=lambda p: {'area': 50, 'faces': 1, 'edges': 4}),
    case('common_wholly_inside', 'A sheet inside a solid is kept as it is.',
         [('plate', [-2, -2, 2, 2, 5]), BLOCK], common, both(plate(), block()),
         formula=lambda p: {'area': 16, 'faces': 1}),
    case('common_wholly_outside', 'A sheet beside a solid: nothing.',
         [('plate', [20, 0, 30, 4, 5]), BLOCK], common, both(plate(), block())),
    case('common_coplanar', 'Two sheets that overlap in one plane.',
         [('plate', [0, 0, 20, 10, 2]), ('plate', [12, -5, 30, 5, 2])], common, both(plate(), plate('b')),
         formula=lambda p: {'area': 40, 'faces': 1, 'edges': 4}),
    case('common_crossing_walls', 'Two sheets that only cross have no face in common.',
         [('wall', [-10, 0, 10, 0, 0, 5]), ('wall', [0, -10, 0, 10, 0, 5])], common,
         no_scad='plates of 1 mm would have a volume in common where sheets have only a line'),
    case('common_touching_at_an_edge', 'Two sheets that share only an edge have no face in common.',
         [('plate', [0, 0, 10, 10, 0]), ('plate', [10, 0, 20, 10, 0])], common,
         no_scad='plates of 1 mm that share a side have no volume in common, which OpenSCAD does not write'),
    case('common_tube_block', 'A quarter band of a round sheet.',
         [('tube', [0, 0, 5, 0, 20]), ('block', [0, -10, 5, 10, 20, 5])], common, both(ring(), block()),
         formula=lambda p: {'area': 25 * pi, 'faces': 1, 'edges': 4}),
    case('common_coaxial_tubes', 'Two round sheets on one cylinder that overlap in a band.',
         [('tube', [0, 0, 5, 0, 10]), ('tube', [0, 0, 5, 6, 20])], common, both(ring(), ring('b')),
         formula=lambda p: {'area': 40 * pi, 'faces': 1, 'edges': 2}),
    case('common_tube_on_pin_skin', 'A round sheet on the skin of a pin of the same radius.',
         [('tube', [0, 0, 5, 0, 20]), ('pin', [0, 0, 5, 5, 5])], common,
         formula=lambda p: {'area': 50 * pi, 'faces': 1, 'edges': 2}),
    case('common_ball_cap', 'The cap of a ball surface inside a block.',
         [('ball', [0, 0, 0, 5]), ('block', [-10, -10, 2, 20, 20, 10])], common,
         formula=lambda p: {'area': 30 * pi, 'faces': 1}),
    case('common_ball_by_pin', 'Both caps of a ball surface inside a pin: round on round.',
         [('ball', [0, 0, 0, 10]), ('pin', [0, 0, -15, 6, 30])], common,
         formula=lambda p: {'area': 80 * pi, 'faces': 2}),
    case('common_cone_by_block', 'A band of a cone surface between two planes of a block.',
         [('cone', [0, 0, 0, 8, 3, 10]), ('block', [-20, -20, 4, 40, 40, 3])], common,
         formula=lambda p: {'area': pi * 10.5 * 3 * sqrt(1.25), 'faces': 1}),
    case('common_slot_block', 'Half of a wall of lines and arcs, between two heights.',
         [SLOT, ('block', [0, -20, 2, 30, 40, 6])], common, both(slotted(), block()),
         formula=lambda p: {'area': ROUND * 3}),
    case('common_far_away', 'A disc 5000 mm from the origin.',
         [('plate', [4980, 4980, 5020, 5020, 5006]), ('orb', [5000, 5000, 5000, 10])], common,
         formula=lambda p: {'area': 64 * pi, 'faces': 1}),
    case('common_tiny_on_huge', 'A disc of 0.01 mm radius out of a sheet of 2 m.',
         [('plate', [-1000, -1000, 1000, 1000, 0]), ('pin', [0.3, 0.2, -1, 0.01, 2])], common,
         formula=lambda p: {'area': pi * 1e-4, 'faces': 1, 'edges': 1}),
    case('common_tool_without_width', 'A tool without width is no solid: wrong input.',
         [BIG, ('block', [0, 0, 0, 0, 10, 10])], common, refused=True),
]

WALL_W, WALL_E = ('wall', [-10, 0, 0, 0, 0, 5]), ('wall', [0, 0, 10, 0, 0, 5])
CROSS = [('wall', [-10, 0, 10, 0, 0, 5]), ('wall', [0, -10, 0, 10, 0, 5])]

JOIN = [
    case('join_coplanar_overlap', 'Two sheets that overlap in one plane become one face.',
         [('plate', [0, 0, 20, 10, 0]), ('plate', [10, 5, 30, 15, 0])], joined, either(plate(), plate('b')),
         formula=lambda p: {'area': 350, 'faces': 1, 'edges': 8}),
    case('join_end_to_end', 'Two walls in one plane that share an edge become one face.',
         [WALL_W, WALL_E], joined, either(wall(), wall('b')),
         formula=lambda p: {'area': 100, 'faces': 1, 'edges': 4}),
    case('join_at_a_corner', 'Two walls at a right angle that share an edge.',
         [('wall', [0, 0, 10, 0, 0, 5]), ('wall', [10, 0, 10, 10, 0, 5])], joined,
         either('cube([10, 1, 5]);', 'translate([10, 0, 0]) cube([1, 10, 5]);'),
         formula=lambda p: {'area': 100, 'faces': 2, 'edges': 7}),
    case('join_crossing_walls', 'Two walls that cross end at the line: four parts.',
         CROSS, separated, formula=lambda p: {'area': 200, 'parts': 4, 'area1': 50, 'area4': 50}),
    case('join_three_at_one_edge', 'Three walls that share one edge: all of them end there.',
         [('wall', [0, 0, 10, 0, 0, 5]), ('wall', [0, 0, -5, 8, 0, 5]), ('wall', [0, 0, -5, -8, 0, 5])], separated,
         formula=lambda p: {'parts': 3, 'area': 50 + 10 * hypot(5, 8)}),
    case('join_t_shape', 'A wall that ends in the middle of another: three parts.',
         [('wall', [-10, 0, 10, 0, 0, 5]), ('wall', [0, 0, 0, 10, 0, 5])], separated,
         formula=lambda p: {'parts': 3, 'area': 150, 'area1': 50}),
    case('join_apart', 'Two sheets that do not meet stay two.',
         [('plate', [0, 0, 10, 10, 0]), ('plate', [20, 0, 25, 10, 0])], separated, either(plate(), plate('b')),
         formula=lambda p: {'parts': 2, 'area': 150}),
    case('join_at_a_point', 'Two sheets that touch only at a corner stay two.',
         [('plate', [0, 0, 10, 10, 0]), ('plate', [10, 10, 15, 15, 0])], separated,
         no_scad='plates that touch along a line are no proper body for OpenSCAD',
         formula=lambda p: {'parts': 2, 'area': 125}),
    case('join_stacked_tubes', 'Two round sheets on one cylinder, end to end.',
         [('tube', [0, 0, 5, 0, 5]), ('tube', [0, 0, 5, 5, 12])], joined, either(ring(), ring('b')),
         formula=lambda p: {'area': 120 * pi, 'faces': 1, 'edges': 2}),
    case('join_overlapping_tubes', 'Two round sheets on one cylinder that overlap.',
         [('tube', [0, 0, 5, 0, 8]), ('tube', [0, 0, 5, 5, 12])], joined, either(ring(), ring('b')),
         formula=lambda p: {'area': 120 * pi, 'faces': 1, 'edges': 2}),
    case('join_slot_of_four', 'Lines and arcs as four sheets become one closed wall.',
         [('wall', [-8, -5, 8, -5, 0, 10]), ('arc', [8, 0, 5, -90, 90, 0, 10]), ('wall', [8, 5, -8, 5, 0, 10]),
          ('arc', [-8, 0, 5, 90, 270, 0, 10])], joined, formula=lambda p: {'area': ROUND * 10, 'faces': 4}),
    case('join_tube_with_lid', 'A round sheet and a disc on its end: one body with a sharp edge.',
         [('tube', [0, 0, 5, 0, 10]), ('disc', [0, 0, 10, 5])], joined,
         formula=lambda p: {'area': 125 * pi, 'faces': 2, 'edges': 2}),
    case('join_cone_on_tube', 'A cone surface that goes on from a round sheet.',
         [('tube', [0, 0, 8, 0, 5]), ('cone', [0, 0, 5, 8, 3, 10])], joined,
         formula=lambda p: {'area': 80 * pi + 11 * pi * sqrt(125), 'faces': 2}),
    case('join_ball_and_plate', 'A sheet through the middle of a ball surface: four parts meet at the circle.',
         [('ball', [0, 0, 0, 5]), ('plate', [-10, -10, 10, 10, 0])], separated,
         formula=lambda p: {'parts': 4, 'area': 400 + 100 * pi}),
    case('join_three_coplanar', 'Three sheets in one plane, each over the next one.',
         [('plate', [0, 0, 10, 10, 1]), ('plate', [5, 2, 18, 8, 1]), ('plate', [15, 4, 25, 14, 1])], joined,
         either(plate(), plate('b'), plate('c'))),
    case('join_far_away', 'Two sheets in one plane 5000 mm from the origin.',
         [('plate', [5000, 5000, 5020, 5010, 5000]), ('plate', [5010, 5005, 5030, 5015, 5000])], joined,
         either(plate(), plate('b')), formula=lambda p: {'area': 350, 'faces': 1, 'edges': 8}),
    case('join_tiny_on_huge', 'A sheet of 0.02 mm on the border of one of 1 m.',
         [('plate', [0, 0, 1000, 1000, 0]), ('plate', [999.99, 500, 1000.01, 500.02, 0])], joined,
         either(plate(), plate('b')), formula=lambda p: {'faces': 1, 'edges': 8}),
    case('join_pieces_of_walls', 'Two crossing walls divided: four pieces.',
         CROSS, pieces, formula=lambda p: {'pieces': 4, 'rooms': 0, 'area1': 50, 'area4': 50}),
    case('join_pieces_coplanar', 'Two overlapping sheets divided: the common part once.',
         [('plate', [0, 0, 20, 10, 0]), ('plate', [10, 5, 30, 15, 0])], pieces,
         formula=lambda p: {'pieces': 3, 'area1': 50, 'area2': 150, 'area3': 150}),
    case('join_pieces_ball_and_plate', 'A sheet through a solid ball divides both.',
         [('plate', [-10, -10, 10, 10, 3]), ('orb', [0, 0, 0, 5])], pieces,
         formula=lambda p: {'pieces': 2, 'rooms': 2, 'area1': 16 * pi, 'area2': 400 - 16 * pi,
                            'volume1': 52 * pi / 3}),
]

CURVES = [
    case('curves_crossing_walls', 'Two walls cross in a line.',
         CROSS, section, formula=lambda p: {'length': 5, 'centre': [0, 0, 2.5]}),
    case('curves_wall_on_plate', 'A wall that stands on a sheet touches it in the line of its edge.',
         [('plate', [-10, -10, 10, 10, 0]), ('wall', [-5, 1, 5, 1, 0, 8])], section,
         formula=lambda p: {'length': 10, 'centre': [0, 1, 0]}),
    case('curves_plate_and_block', 'The square in which a sheet goes through a block.',
         [BIG, BLOCK], section, formula=lambda p: {'length': 40, 'centre': [0, 0, 3]}),
    case('curves_plate_and_ball', 'A circle on a ball surface.',
         [('plate', [-10, -10, 10, 10, 3]), ('ball', [0, 0, 0, 5])], section,
         formula=lambda p: {'length': 8 * pi, 'centre': [0, 0, 3]}),
    case('curves_ball_and_plate_at_equator', 'A sheet through the centre of a ball surface, the ball given first.',
         [('ball', [0, 0, 0, 3]), ('plate', [-10, -10, 10, 10, 0])], section,
         formula=lambda p: {'length': 6 * pi, 'centre': [0, 0, 0]}),
    case('curves_plate_and_ball_at_equator', 'The same with the sheet given first.',
         [('plate', [-10, -10, 10, 10, 0]), ('ball', [0, 0, 0, 3])], section,
         formula=lambda p: {'length': 6 * pi, 'centre': [0, 0, 0]}),
    case('curves_plate_and_tube', 'A circle on a round sheet.',
         [('plate', [-10, -10, 10, 10, 3]), ('tube', [1, 2, 5, 0, 10])], section,
         formula=lambda p: {'length': 10 * pi, 'centre': [1, 2, 3]}),
    case('curves_aslant_plate_and_tube', 'An ellipse: a sheet aslant through a round sheet.',
         [('aslant', [0, 0, 10, 45, 12]), ('tube', [0, 0, 5, 0, 20])], section,
         formula=lambda p: {'length': ellipse_length(5 * sqrt(2), 5), 'centre': [0, 0, 10]}),
    case('curves_plate_and_cone', 'A circle on a cone surface.',
         [('plate', [-10, -10, 10, 10, 4]), ('cone', [0, 0, 0, 8, 3, 10])], section,
         formula=lambda p: {'length': 12 * pi, 'centre': [0, 0, 4]}),
    case('curves_ball_and_tube', 'A round sheet along the axis of a ball surface: two circles.',
         [('ball', [0, 0, 0, 5]), ('tube', [0, 0, 3, -8, 8])], section,
         formula=lambda p: {'length': 12 * pi, 'centre': [0, 0, 0]}),
    case('curves_two_balls', 'Two ball surfaces cross in a circle.',
         [('ball', [0, 0, 0, 5]), ('ball', [6, 0, 0, 5])], section,
         formula=lambda p: {'length': 8 * pi, 'centre': [3, 0, 0]}),
    case('curves_crossing_tubes', 'Two round sheets at a right angle cross in two curves of the fourth degree.',
         [('tube', [0, 0, 5, -10, 10]), ('xtube', [-10, 0, 0, 3, 20])], section,
         formula=lambda p: {'length': crossing_length(5, 3), 'centre': [0, 0, 0]}),
    case('curves_ball_on_a_corner', 'A ball surface around a corner of a block: three quarter circles.',
         [('ball', [5, 5, 10, 3]), BLOCK], section, formula=lambda p: {'length': 4.5 * pi}),
    case('curves_slot_and_plate', 'A sheet through a wall of lines and arcs.',
         [SLOT, ('plate', [-20, -20, 20, 20, 4])], section,
         formula=lambda p: {'length': ROUND, 'centre': [0, 0, 4]}),
    case('curves_apart', 'Two sheets that do not meet.',
         [('plate', [0, 0, 10, 10, 0]), ('ball', [0, 0, 20, 5])], section),
    case('curves_wall_tangent_to_tube', 'A wall that touches a round sheet along a line, without crossing it.',
         [('wall', [-10, 5, 10, 5, 0, 10]), ('tube', [0, 0, 5, 0, 10])], section,
         formula=lambda p: {'length': 10, 'centre': [0, 5, 5]}),
    case('curves_far_away', 'Two ball surfaces cross 5000 mm from the origin.',
         [('ball', [5000, 5000, 5000, 5]), ('ball', [5006, 5000, 5000, 5])], section,
         formula=lambda p: {'length': 8 * pi, 'centre': [5003, 5000, 5000]}),
    case('curves_tiny_on_huge', 'A round sheet of 0.01 mm radius through a sheet of 2 m.',
         [('plate', [-1000, -1000, 1000, 1000, 0]), ('tube', [0.3, 0.2, 0.01, -1, 1])], section,
         formula=lambda p: {'length': 0.02 * pi, 'centre': [0.3, 0.2, 0]}),
]

CASES = CUT + COMMON + JOIN + CURVES
