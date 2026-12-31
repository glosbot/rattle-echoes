# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Twisted extrusion: an area pushed up while it turns and changes its size (OpenSCAD's linear_extrude).

The angle `twist` is in degrees, right-handed around z; OpenSCAD counts it the other way. The size at the top along x
and y is `scale`, applied after the turn, as OpenSCAD does. OpenCascade gets a body of its own: a loft through many
sections that are turned and scaled. The volume of a smooth body does not depend on the twist: it is the area times the
height times the mean of a(t) b(t).
"""
import math

from OCP.BRep import BRep_Tool
from OCP.BRepBuilderAPI import (BRepBuilderAPI_GTransform, BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace,
                                BRepBuilderAPI_MakeVertex, BRepBuilderAPI_MakeWire, BRepBuilderAPI_MakePolygon,
                                BRepBuilderAPI_NurbsConvert)
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepOffsetAPI import BRepOffsetAPI_ThruSections
from OCP.GC import GC_MakeArcOfCircle
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_GTrsf, gp_Mat, gp_Pnt, gp_XYZ

from judge import Case
from occt import Refused, cut, done, join


def place(p, t):
    """The matrix (two rows) and the height of the section at the share t."""
    sx, sy = p.scale
    a, b = 1 + (sx - 1) * t, 1 + (sy - 1) * t
    angle = math.radians(p.twist) * t
    c, s = math.cos(angle), math.sin(angle)
    return (a * c, -a * s), (b * s, b * c), p.height * t


def point(p, t, at):
    r0, r1, z = place(p, t)
    return gp_Pnt(r0[0] * at[0] + r0[1] * at[1], r1[0] * at[0] + r1[1] * at[1], z)


def moved_shape(p, t, shape):
    r0, r1, z = place(p, t)
    trsf = gp_GTrsf()
    trsf.SetVectorialPart(gp_Mat(r0[0], r0[1], 0, r1[0], r1[1], 0, 0, 0, 1))
    trsf.SetTranslationPart(gp_XYZ(0, 0, z))
    return TopoDS.Wire_s(BRepBuilderAPI_GTransform(shape, trsf, True).Shape())


def flat_wire(ring):
    """The wire of one border in the plane: a polygon, a circle or a slot with two half circles."""
    kind, data = ring
    if kind == 'polygon':
        maker = BRepBuilderAPI_MakePolygon()
        for x, y in data:
            maker.Add(gp_Pnt(x, y, 0))
        maker.Close()
        return maker.Wire()
    if kind == 'circle':
        x, y, r = data
        circle = gp_Circ(gp_Ax2(gp_Pnt(x, y, 0), gp_Dir(0, 0, 1)), r)
        return BRepBuilderAPI_MakeWire(BRepBuilderAPI_MakeEdge(circle).Edge()).Wire()
    half, r = data[0] / 2, data[1]
    wire = BRepBuilderAPI_MakeWire()
    corners = [(-half, -r), (half, -r), (half, r), (-half, r)]
    pt = lambda x, y: gp_Pnt(x, y, 0)
    arc = lambda a, m, b: BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(pt(*a), pt(*m), pt(*b)).Value()).Edge()
    wire.Add(BRepBuilderAPI_MakeEdge(pt(*corners[0]), pt(*corners[1])).Edge())
    wire.Add(arc(corners[1], (half + r, 0), corners[2]))
    wire.Add(BRepBuilderAPI_MakeEdge(pt(*corners[2]), pt(*corners[3])).Edge())
    wire.Add(arc(corners[3], (-half - r, 0), corners[0]))
    return wire.Wire()


def quarters(x, y, r):
    circle = gp_Circ(gp_Ax2(gp_Pnt(x, y, 0), gp_Dir(0, 0, 1)), r)
    maker = BRepBuilderAPI_MakeWire()
    for i in range(4):
        maker.Add(BRepBuilderAPI_MakeEdge(circle, i * math.pi / 2, (i + 1) * math.pi / 2).Edge())
    return maker.Wire()


def lofted(p, ring):
    """The body over one border."""
    tip = p.scale[0] == 0 and p.scale[1] == 0
    sections = 2 if p.twist == 0 else max(16, math.ceil(abs(p.twist) / 3))
    maker = BRepOffsetAPI_ThruSections(True, p.twist == 0)
    # All sections are splines with one parameter, so that the loft joins the same places of them
    wire = TopoDS.Wire_s(BRepBuilderAPI_NurbsConvert(flat_wire(ring), True).Shape()) if ring[0] != 'polygon' else flat_wire(ring)
    if getattr(p, 'quartered', 0):
        wire = TopoDS.Wire_s(BRepBuilderAPI_NurbsConvert(quarters(*ring[1]), True).Shape())
    for i in range(sections - 1 + (0 if tip else 1)):
        maker.AddWire(moved_shape(p, i / (sections - 1), wire))
    if tip:
        maker.AddVertex(BRepBuilderAPI_MakeVertex(point(p, 1, (0, 0))).Vertex())
    maker.CheckCompatibility(False)
    shape = done(maker, 'loft')
    if not BRepCheck_Analyzer(shape).IsValid():
        raise Refused('the loft is not a valid body')
    return shape


def rings(p):
    """The borders that the parameters name; the holes come after the outer one."""
    result = []
    for key, kind in (('outline', 'polygon'), ('circle', 'circle'), ('slot', 'slot'), ('hole', 'polygon'),
                      ('inner', 'circle')):
        if hasattr(p, key):
            result.append((kind, getattr(p, key)))
    return result


def solid(p):
    if p.height <= 0:
        raise Refused('a height of 0 is no body')
    borders = rings(p)
    body = lofted(p, borders[0])
    for ring in borders[1:]:
        body = cut(body, lofted(p, ring))
    return body


def area(ring):
    kind, data = ring
    if kind == 'circle':
        return math.pi * data[2] ** 2
    if kind == 'slot':
        return data[0] * 2 * data[1] + math.pi * data[1] ** 2
    return abs(sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(data, data[1:] + data[:1]))) / 2


def volume(p):
    borders = rings(p)
    a = area(borders[0]) - sum(area(r) for r in borders[1:])
    dx, dy = p.scale[0] - 1, p.scale[1] - 1
    return a * p.height * (1 + (dx + dy) / 2 + dx * dy / 3)


# A straight edge of the outline is cut into pieces: OpenSCAD makes two triangles of each piece of a wall, and they
# follow a twisted wall only when the pieces are short.
# OpenSCAD drops points that lie on a line, so they stand 0.00005 mm beside it, in turn to both sides.
SUB = ('function cut_up(P, n) = [for (i = [0:len(P)-1], k = [0:n-1]) let(a = P[i], d = P[(i+1) % len(P)] - a) '
       'a + d * k / n + (k == 0 ? 0 : k % 2 == 1 ? 5e-5 : -5e-5) * [d[1], -d[0]] / norm(d)]; ')
ROUND = {
    'circle': 'translate([%s[0], %s[1]]) circle(r=%s[2]);',
}


# A slot as one polygon: its straight sides are cut up like all others, its ends are half circles of $fn / 2 pieces.
SLOT = ('function half_round(x, r, from, n) = [for (k = [0:n-1]) [x + r * cos(from + 180 * k / n), '
        'r * sin(from + 180 * k / n)]]; '
        'function side(a, b, n) = [for (k = [0:n-1]) a + (b - a) * k / n + (k == 0 ? 0 : k % 2 == 1 ? 5e-5 : -5e-5) '
        '* [(b - a)[1], -(b - a)[0]] / norm(b - a)]; ')
SLOT_AREA = ('polygon(concat(side([-slot[0]/2, -slot[1]], [slot[0]/2, -slot[1]], $fn), '
             'half_round(slot[0]/2, slot[1], -90, $fn/2), side([slot[0]/2, slot[1]], [-slot[0]/2, slot[1]], $fn), '
             'half_round(-slot[0]/2, slot[1], 90, $fn/2)));')


def scad(given):
    if 'outline' in given and 'hole' in given:
        two = ('polygon(concat(cut_up(outline, $fn), cut_up(hole, $fn)), '
               '[[for (i=[0:len(outline)*$fn-1]) i], [for (i=[0:len(hole)*$fn-1]) len(outline)*$fn+i]]);')
    elif 'slot' in given:
        two = SLOT_AREA
    elif 'outline' in given:
        two = 'polygon(cut_up(outline, $fn));'
    else:
        parts = [ROUND[k] % ((key,) * ROUND[k].count('%s')) for key, k in
                 (('circle', 'circle'), ('inner', 'circle')) if key in given]
        two = parts[0] if len(parts) == 1 else 'difference() { %s }' % ' '.join(parts)
    return SUB + SLOT + 'linear_extrude(height, twist=-twist, scale=scale, slices=$fn) ' + two


def case(name, why, given, **more):
    given.setdefault('scale', [1, 1])
    given.setdefault('twist', 0)
    more.setdefault('formula', lambda p: {'volume': volume(p), 'bodies': 1})
    more.setdefault('fn', (24, 48, 96))
    return Case(name, why, given, occt=solid, scad=scad(given), **more)


def square(x, y, at=(0, 0)):
    return [[at[0] - x / 2, at[1] - y / 2], [at[0] + x / 2, at[1] - y / 2], [at[0] + x / 2, at[1] + y / 2],
            [at[0] - x / 2, at[1] + y / 2]]


CASES = [
    case('square', 'A square about the axis, a quarter turn: all walls are alike.',
         dict(outline=square(20, 20), height=30, twist=90)),
    case('clockwise', 'The other way round.', dict(outline=square(20, 8), height=25, twist=-120)),
    case('off_axis', 'An outline beside the axis winds around it.',
         dict(outline=[[12, 0], [24, -3], [18, 8]], height=40, twist=180)),
    case('turns', 'A bar across the axis, two whole turns.', dict(outline=square(24, 4), height=60, twist=720), wider={'box': 0.02},
         wider_why='OpenSCAD has the box of the facet corners, and the three sizes of facets do not run evenly to it: '
                   'the corner (12, 2) goes round at sqrt(148) = 12.1655, as OpenCascade says'),
    case('corner_on_axis', 'A corner on the axis goes straight up.',
         dict(outline=[[0, 0], [18, 0], [12, 10]], height=25, twist=200), wider={'box': 0.005},
         wider_why='OpenSCAD has the box of the facet corners; the corner (18, 0) reaches 18 at half a turn, not 18.0025'),
    case('hole', 'A square tube that narrows while it turns.',
         dict(outline=square(24, 24), hole=square(12, 12), height=30, twist=60, scale=[0.6, 0.6])),
    case('uneven', 'Wider along x, narrower along y: turned first, then scaled.',
         dict(outline=square(16, 10, (3, 2)), height=20, twist=45, scale=[1.5, 0.5])),
    case('circle_off', 'A circle beside the axis: a spring-like rod.',
         dict(circle=[10, 0, 4], height=40, twist=270)),
    case('circle_centred', 'A circle about the axis stays a cylinder.', dict(circle=[0, 0, 8], height=20, twist=130)),
    case('cone_ring', 'Two circles about the axis, evenly scaled: two cones.',
         dict(circle=[0, 0, 12], inner=[0, 0, 7], height=18, twist=90, scale=[0.5, 0.5])),
    case('slot', 'Lines and arcs, the arcs about points beside the axis.',
         dict(slot=[20, 5], height=30, twist=100)),
    case('tip', 'To a point, turning on the way: a twisted pyramid.',
         dict(outline=square(20, 20), height=30, twist=90, scale=[0, 0])),
    case('cone_oblique', 'No twist, a circle beside the axis scaled: an oblique cone.',
         dict(circle=[6, 2, 7], height=20, scale=[0.5, 0.5], quartered=1), pieces='OpenCascade integrates one spline face around this wall wrongly by 0.001 %; it gets four quarters'),
    case('cone_uneven', 'No twist, a circle that becomes an ellipse.',
         dict(circle=[0, 0, 10], height=20, scale=[1.6, 0.7], quartered=1), pieces='OpenCascade integrates one spline face around this wall wrongly by 0.001 %; it gets four quarters'),
    case('slanted_walls', 'No twist, uneven scale: walls of straight pieces that are not flat.',
         dict(outline=[[2, 1], [20, 4], [8, 16]], height=12, scale=[0.5, 1.3])),
    case('far', 'Far from the axis: helices of 300 mm radius.',
         dict(outline=square(10, 6, (300, 40)), height=50, twist=30)),
    Case('tiny', 'A tenth of a millimetre.', dict(outline=square(0.1, 0.1), height=0.2, twist=90, scale=[1, 1]),
         occt=solid, formula=lambda p: {'volume': volume(p), 'bodies': 1},
         no_scad='OpenSCAD drops points on a line, and beside 0.1 mm the offset that keeps them is large'),
    Case('no_height', 'A height of 0 is refused.', dict(outline=square(5, 5), height=0, twist=20, scale=[1, 1]),
         occt=solid, refused=True),
    Case('crossing', 'An outline that crosses itself is refused.',
         dict(outline=[[0, 0], [10, 10], [10, 0], [0, 10]], height=10, twist=20, scale=[1, 1]), occt=solid,
         refused=True),
]

# The borders that each case names, in one word, for who reads the file
for c in CASES:
    c.given['parts'] = '+'.join(k for k in ('outline', 'hole', 'circle', 'slot', 'inner') if k in c.given)
