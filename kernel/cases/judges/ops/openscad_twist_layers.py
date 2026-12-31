# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Twisted extrusion in layers: OpenSCAD's `slices`, straight layers between outlines that are turned and scaled.

Between two levels a wall of a straight piece is flat without a twist and even scale, and otherwise two flat triangles:
OpenSCAD 2021.01 takes the shorter diagonal, and where both are equally long the one that goes with the twist (see
`diagonal`). OpenCascade gets the same triangles, sewn here. A circle gives ruled strips; there OpenSCAD's facets come
to the surface only as fast as their number grows and its judgement is not used.
"""
import math

from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon,
                                BRepBuilderAPI_MakeSolid, BRepBuilderAPI_MakeWire, BRepBuilderAPI_Sewing)
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepLib import BRepLib
from OCP.BRepOffsetAPI import BRepOffsetAPI_ThruSections
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Pnt
from OCP.TopAbs import TopAbs_SHELL
from OCP.TopoDS import TopoDS

from judge import Case
from occt import Refused, done, parts


def level(p, k, at):
    t = k / p.steps
    sx, sy = p.scale
    a, b = 1 + (sx - 1) * t, 1 + (sy - 1) * t
    angle = math.radians(p.twist) * t
    c, s = math.cos(angle), math.sin(angle)
    return (a * (c * at[0] - s * at[1]), b * (s * at[0] + c * at[1]), p.height * t)


def diagonal(p, a, b, c, d):
    """Whether a wall with a, b below and c, d above is cut along a-c."""
    one, two = math.dist(a, c), math.dist(b, d)
    if abs(one - two) > 1e-9 * max(one, two):
        return one < two
    turn = 1 if p.twist < 0 else -1
    cross = a[0] * b[1] - a[1] * b[0]
    if abs(cross) > 1e-9:
        return cross * turn > 0
    return turn > 0


def face(points):
    maker = BRepBuilderAPI_MakePolygon()
    for q in points:
        maker.Add(gp_Pnt(*q))
    maker.Close()
    return BRepBuilderAPI_MakeFace(maker.Wire(), True).Face()


def walls(p, ring):
    """The triangles around one polygon, counter-clockwise for the outer one and clockwise for a hole."""
    result = []
    n = len(ring)
    for k in range(p.steps):
        for i in range(n):
            a, b = level(p, k, ring[i]), level(p, k, ring[(i + 1) % n])
            d, c = level(p, k + 1, ring[i]), level(p, k + 1, ring[(i + 1) % n])
            cut = [(a, b, c), (a, c, d)] if diagonal(p, a, b, c, d) else [(a, b, d), (b, c, d)]
            for t in cut:
                if len({tuple(round(x, 9) for x in q) for q in t}) == 3:
                    result.append(face(t))
    return result


def turned_ccw(ring, ccw):
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(ring, ring[1:] + ring[:1]))
    return ring if (area > 0) == ccw else ring[::-1]


def polygons(p):
    result = [turned_ccw(p.outline, True)]
    if hasattr(p, 'hole'):
        result.append(turned_ccw(p.hole, False))
    return result


def solid(p):
    if p.steps < 1 or p.height <= 0:
        raise Refused('no layers')
    sewing = BRepBuilderAPI_Sewing(1e-7)
    if hasattr(p, 'circle'):
        x, y, r = p.circle
        loft = BRepOffsetAPI_ThruSections(True, True)
        for k in range(p.steps + 1):
            centre = level(p, k, (x, y))
            a = 1 + (p.scale[0] - 1) * k / p.steps
            angle = math.radians(p.twist) * k / p.steps
            axes = gp_Ax2(gp_Pnt(*centre), gp_Dir(0, 0, 1), gp_Dir(math.cos(angle), math.sin(angle), 0))
            edge = BRepBuilderAPI_MakeEdge(gp_Circ(axes, r * a)).Edge()
            loft.AddWire(BRepBuilderAPI_MakeWire(edge).Wire())
        loft.CheckCompatibility(False)
        return done(loft, 'loft')
    rings = polygons(p)
    for ring in rings:
        for f in walls(p, ring):
            sewing.Add(f)
    for k in (0, p.steps):
        if k == p.steps and p.scale == [0, 0]:
            continue
        maker = BRepBuilderAPI_MakeFace(wire([level(p, k, q) for q in rings[0]]), True)
        for hole in rings[1:]:
            maker.Add(wire([level(p, k, q) for q in hole]))
        sewing.Add(maker.Face())
    sewing.Perform()
    shells = parts(sewing.SewedShape(), TopAbs_SHELL)
    if len(shells) != 1:
        raise Refused('the faces do not make one skin')
    made = BRepBuilderAPI_MakeSolid(TopoDS.Shell_s(shells[0])).Solid()
    BRepLib.OrientClosedSolid_s(made)
    if not BRepCheck_Analyzer(made).IsValid():
        raise Refused('the body is not valid')
    return made


def wire(points):
    maker = BRepBuilderAPI_MakePolygon()
    for q in points:
        maker.Add(gp_Pnt(*q))
    maker.Close()
    return maker.Wire()


# OpenSCAD of 2025 divides long sides as well, unless it is told not to; that of 2021 does not know the word.
SCAD = '''module layers() {
    if (version_num() > 20220000)
        linear_extrude(height, twist=-twist, scale=scale, slices=steps, segments=0) children();
    else linear_extrude(height, twist=-twist, scale=scale, slices=steps) children();
}
layers() '''


def case(name, why, given, **more):
    given.setdefault('scale', [1, 1])
    given.setdefault('twist', 0)
    if 'circle' in given:
        scad, more['no_scad'] = None, "OpenSCAD's triangles come to ruled strips only as fast as their number grows"
    elif 'hole' in given:
        scad = SCAD + ('polygon(concat(outline, hole), [[for (i = [0:len(outline)-1]) i], '
                       '[for (i = [0:len(hole)-1]) len(outline) + i]]);')
    else:
        scad = SCAD + 'polygon(outline);'
    return Case(name, why, given, occt=solid, scad=scad, **more)


def square(x, y, at=(0, 0)):
    return [[at[0] - x / 2, at[1] - y / 2], [at[0] + x / 2, at[1] - y / 2], [at[0] + x / 2, at[1] + y / 2],
            [at[0] - x / 2, at[1] + y / 2]]


CASES = [
    case('one_layer', 'One layer of a square: which diagonal where both are equally long.',
         dict(outline=square(20, 20), height=10, twist=40, steps=1)),
    case('one_layer_back', 'The same turned the other way.',
         dict(outline=square(20, 20), height=10, twist=-40, steps=1)),
    case('tower', 'A square tower of eight layers, a quarter turn.',
         dict(outline=square(20, 20), height=60, twist=90, steps=8)),
    Case('beside', 'A triangle beside the axis, half a turn in five layers.',
         dict(outline=[[12, 0], [24, -3], [18, 8]], height=40, twist=180, scale=[1, 1], steps=5), occt=solid,
         no_scad='OpenSCAD counts the diagonal of a wall that folds by less than 1 degree as an edge; the other judges do not'),
    case('corner', 'An L with a corner inward, more turn than one layer can take in one piece.',
         dict(outline=[[0, 0], [20, 0], [20, 6], [6, 6], [6, 16], [0, 16]], height=25, twist=-100, steps=4)),
    case('tube', 'A square tube that narrows while it turns.',
         dict(outline=square(24, 24), hole=square(12, 12), height=30, twist=60, scale=[0.6, 0.6], steps=6)),
    case('uneven', 'Uneven scale and twist: the order of the two.',
         dict(outline=square(16, 10, (3, 2)), height=20, twist=45, scale=[1.5, 0.5], steps=3)),
    case('slices_no_twist', 'No twist, uneven scale: layers of walls that are not flat.',
         dict(outline=[[2, 1], [20, 4], [8, 16]], height=12, scale=[0.5, 1.3], steps=3)),
    case('straight', 'No twist, even scale: layers of one flat wall, which are one face.',
         dict(outline=square(14, 9, (2, 1)), height=20, scale=[0.5, 0.5], steps=4)),
    case('tip', 'Layers that end in a point.',
         dict(outline=square(20, 20), height=30, twist=90, scale=[0, 0], steps=5)),
    Case('far', 'Far from the axis.',
         dict(outline=square(10, 6, (300, 40)), height=50, twist=30, scale=[1, 1], steps=4), occt=solid,
         no_scad='OpenSCAD counts the diagonal of a wall that folds by less than 1 degree as an edge; the other judges do not'),
    Case('tiny', 'A tenth of a millimetre.', dict(outline=square(0.1, 0.1), height=0.2, twist=90, scale=[1, 1], steps=2),
         occt=solid, no_scad='OpenSCAD rounds points to 0.0001 mm and less, which is large beside 0.1 mm'),
    case('circle_layers', 'A circle beside the axis in layers: ruled strips.',
         dict(circle=[10, 0, 4], height=40, twist=120, steps=4)),
    case('cone_layers', 'A circle about the axis, narrower and turned in every layer: a waist in each.',
         dict(circle=[0, 0, 10], height=20, twist=80, scale=[0.5, 0.5], steps=4)),
    Case('no_layers', 'No layers is refused.', dict(outline=square(5, 5), height=10, twist=20, scale=[1, 1], steps=0),
         occt=solid, refused=True),
]

# The borders that each case names, in one word, for who reads the file
for c in CASES:
    c.given['parts'] = '+'.join(k for k in ('outline', 'hole', 'circle', 'slot', 'inner') if k in c.given)
