# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Repair: the sides of outlines in a wrong order or direction, gaps, missing sides and seams, ways out and back.

The other files ops/healing_*.py take their helpers from here. Our side builds the good body out of `shape`, `way`,
`height`, `holes`, `at`, breaks it as `damage` and `k` say and repairs it with `reach` (and `fill`). Faces of a prism
count 0 bottom, 1 top, 2.. the walls along `way`, then the walls of the holes, then the six of `second`. Loop 0 of
bottom and top is the outline, loop h+1 the hole h. A side is counted as it stands in its loop.

The right answer: where `repairs` says so, OpenCascade is given the broken flat faces and repairs them itself (wire
repair, sewing, solid repair); elsewhere it builds the good body, because it has no exact repair of that damage."""
from math import cos, pi, sin, sqrt

from OCP import gp
from OCP.BRep import BRep_Builder
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_Sewing
from OCP.ShapeFix import ShapeFix_Face, ShapeFix_Shape, ShapeFix_Solid
from OCP.TopAbs import TopAbs_SHELL
from OCP.TopoDS import TopoDS, TopoDS_Wire

from judge import Case
import occt as o


# The good body, as numbers

def area_of(way):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(way, way[1:] + way[:1])) / 2


def middle_of(way):
    n = list(zip(way, way[1:] + way[:1]))
    size = 6 * area_of(way)
    return [sum((a[k] + b[k]) * (a[0] * b[1] - b[0] * a[1]) for a, b in n) / size for k in (0, 1)]


def length_of(way):
    return sum(sqrt((a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2) for a, b in zip(way, way[1:] + way[:1]))


def prism_numbers(way, holes, height, at=(0, 0, 0)):
    flat, mid = area_of(way), middle_of(way)
    cut = sum(pi * h[2] ** 2 for h in holes)
    area = flat - cut
    centre = [(flat * mid[k] - sum(pi * h[2] ** 2 * h[k] for h in holes)) / area for k in (0, 1)] + [height / 2]
    low = [min(p[k] for p in way) for k in (0, 1)] + [0]
    high = [max(p[k] for p in way) for k in (0, 1)] + [height]
    return {'volume': area * height,
            'area': 2 * area + height * (length_of(way) + sum(2 * pi * h[2] for h in holes)),
            'centre': [centre[k] + at[k] for k in range(3)],
            'box': [low[k] + at[k] for k in range(3)] + [high[k] + at[k] for k in range(3)],
            'bodies': 1, 'cavities': 0, 'faces': 2 + len(way) + len(holes), 'edges': 3 * len(way) + 2 * len(holes)}


def prism_occt(way, holes, height, at=(0, 0, 0)):
    body = o.extrude(o.polygon(way), height)
    for x, y, r in holes:
        body = o.cut(body, o.cylinder(r, height + 2, (x, y, -1)))
    return o.moved(body, at)


PRISM = '''translate(at) difference() {
  linear_extrude(height) polygon(way);
  for (h = holes) if (len(h) == 3) translate([h[0], h[1], -1]) cylinder(r = h[2], h = height + 2);
}'''


# The broken faces, for OpenCascade. A side is ('line', a, b) or ('arc', centre, radius, from, to) in radians.

def line(a, b):
    return ('line', tuple(map(float, a)), tuple(map(float, b)))


def ring(points):
    return [line(a, b) for a, b in zip(points, points[1:] + points[:1])]


def circle(centre, r, clockwise):
    return [('arc', tuple(map(float, centre)), float(r), 2 * pi if clockwise else 0.0, 0.0 if clockwise else 2 * pi)]


def point(side, end):
    if side[0] == 'line':
        return side[1 + end]
    _, c, r, *turn = side
    return (c[0] + r * cos(turn[end]), c[1] + r * sin(turn[end]), c[2])


def reverse(side):
    return ('line', side[2], side[1]) if side[0] == 'line' else (*side[:3], side[4], side[3])


def flat_faces(way, holes, height, at=(0, 0, 0)):
    """Bottom, top and walls of a prism whose holes are only drawn into bottom and top (OpenCascade gets no round
    walls here). Each face: (origin, normal, flipped, loops)."""
    def p(q, z):
        return (q[0] + at[0], q[1] + at[1], z + at[2])
    faces = []
    for z, up in ((0.0, False), (height, True)):
        outline = [p(q, z) for q in way]
        loops = [ring(outline if up else outline[::-1])]
        loops += [circle(p((x, y), z), r, up) for x, y, r in holes]
        faces.append([p((0, 0), z), (0, 0, 1.0), not up, loops])
    for a, b in zip(way, way[1:] + way[:1]):
        d = (b[0] - a[0], b[1] - a[1])
        normal = (d[1] / sqrt(d[0] ** 2 + d[1] ** 2), -d[0] / sqrt(d[0] ** 2 + d[1] ** 2), 0.0)
        faces.append([p(a, 0), normal, False, [ring([p(a, 0), p(b, 0), p(b, height), p(a, height)])]])
    return faces


def shorten(side, by):
    if side[0] != 'line':
        return side
    a, b = side[1], side[2]
    d = [b[i] - a[i] for i in range(3)]
    n = sqrt(sum(x * x for x in d))
    return line([a[i] + d[i] / n * by for i in range(3)], [b[i] - d[i] / n * by for i in range(3)])


def turn_ring(loop):
    return [reverse(s) for s in loop[::-1]]


def broken(faces, damage, k):
    """The same damage that our side does."""
    rows = k if isinstance(k[0], list) else [k]
    if damage in ('swap', 'swap_gap'):
        for f, r, i, j in [x for x in rows if len(x) == 4]:
            loop = faces[f][3][r]
            loop[i], loop[j] = loop[j], loop[i]
    if damage in ('gap', 'swap_gap'):
        by = rows[-1][0]
        for face in faces:
            face[3] = [[shorten(s, by) for s in loop] for loop in face[3]]
    if damage == 'reverse':
        for f, r, i in rows:
            faces[f][3][r][i] = reverse(faces[f][3][r][i])
    if damage == 'turnring':
        for f, r in rows:
            faces[f][3][r] = turn_ring(faces[f][3][r])
    if damage in ('turn', 'mark'):
        for (f,) in rows:
            faces[f][2] = not faces[f][2]
            if damage == 'turn':
                faces[f][3] = [turn_ring(loop) for loop in faces[f][3]]
    if damage == 'drop':
        for f, r, i in rows:
            del faces[f][3][r][i]
    if damage == 'tail':
        for f, x, y in rows:
            loop = faces[f][3][0]
            a = point(loop[0], 0)
            tip = (x, y, a[2])
            loop[0:0] = [line(a, tip), line(tip, a)]
    if damage == 'pieces':
        for f, r, i, s, t in rows:
            a, b = faces[f][3][r][i][1:]
            at = [a] + [tuple(a[n] + (b[n] - a[n]) * u for n in range(3)) for u in (s, t)] + [b]
            faces[f][3][r][i:i + 1] = [line(at[n], at[n + 1]) for n in range(3)]
    return faces


def occt_face(origin, normal, flipped, loops):
    """A face as it comes out of a damaged file: its sides stand in the wire as they are."""
    plane = gp.gp_Pln(gp.gp_Pnt(*origin), gp.gp_Dir(*normal))
    wires, builder = [], BRep_Builder()
    for loop in loops:
        wire = TopoDS_Wire()
        builder.MakeWire(wire)
        for side in loop:
            if side[0] == 'line':
                edge = BRepBuilderAPI_MakeEdge(gp.gp_Pnt(*side[1]), gp.gp_Pnt(*side[2])).Edge()
            else:
                _, c, r, a, b = side
                frame = gp.gp_Ax2(gp.gp_Pnt(*c), gp.gp_Dir(0, 0, 1), gp.gp_Dir(1, 0, 0))
                edge = BRepBuilderAPI_MakeEdge(gp.gp_Circ(frame, r), min(a, b), max(a, b)).Edge()
                if a > b:
                    edge = TopoDS.Edge_s(edge.Reversed())
            builder.Add(wire, edge)
        wires.append(wire)
    maker = BRepBuilderAPI_MakeFace(plane, wires[0], True)
    for wire in wires[1:]:
        maker.Add(wire)
    if not maker.IsDone():
        raise o.Refused('OpenCascade makes no face')
    face = maker.Face()
    return TopoDS.Face_s(face.Reversed()) if flipped else face


def fixed_face(face):
    fix = ShapeFix_Face(face)
    fix.Perform()
    return fix.Face()


def sewn(faces, reach, solid):
    """OpenCascade's own repair: each face, then sewing within the reach, then the solid."""
    made = [fixed_face(occt_face(*f)) for f in faces]
    sewing = BRepBuilderAPI_Sewing(reach)
    for face in made:
        sewing.Add(face)
    sewing.Perform()
    shape = sewing.SewedShape()
    if solid:
        shells = o.parts(shape, TopAbs_SHELL)
        if len(shells) != 1:
            raise o.Refused('OpenCascade sews %d shells' % len(shells))
        shape = ShapeFix_Solid().SolidFromShell(shells[0])
    fix = ShapeFix_Shape(shape)
    fix.Perform()
    return fix.Shape()


def repaired(p, holes=()):
    """The prism broken as the case says and repaired by OpenCascade."""
    faces = flat_faces(p.way, holes, p.height, p.at)
    return sewn(broken(faces, p.damage, p.k), p.reach, True)


# The numbers of OpenSCAD without its faces and edges, which are facets on a round wall.
def MEASURES(m):
    return {k: getattr(m, k) for k in ('volume', 'area', 'centre', 'box', 'inertia')}


def case(name, why, way, height, damage, k, reach, holes=(), at=(0, 0, 0), repairs=False, fill=0, facets=None):
    """A prism that is broken. `repairs`: OpenCascade repairs the broken faces itself; only for prisms without holes.
    `facets`: a hole so small that 48, 96 and 192 facets change nothing is made with this many, and counted exactly."""
    holes = [list(map(float, h)) for h in holes]
    way = [list(map(float, q)) for q in way]
    at = list(map(float, at))
    occt = repaired if repairs else lambda p: prism_occt(way, holes, height, at)
    return Case(name, why, dict(shape='prism', way=way, height=float(height), holes=holes, at=at, damage=damage, k=k,
                                reach=float(reach), fill=fill),
                occt=occt, scad=PRISM.replace('height + 2)', 'height + 2, $fn = %d)' % facets) if facets else PRISM,
                formula=lambda p: prism_numbers(way, holes, height, at), scad_is=MEASURES if facets else None)


def open_sheet(name, why, way, gap, reach):
    """A sheet with one side ending `gap` before its corner: nothing closes the outline."""
    def occt(p):
        loop = ring([(x, y, 0.0) for x, y in p.way])
        loop[0] = ('line', loop[0][1], tuple(loop[0][2][i] - (p.gap if i == 0 else 0) for i in range(3)))
        return occt_face((0, 0, 0), (0, 0, 1), False, [loop])
    way = [list(map(float, q)) for q in way]
    return Case(name, why, dict(shape='sheet', way=way, holes=[], damage='short', k=[float(gap)], gap=float(gap),
                                reach=float(reach), fill=0), occt=occt, refused=True)


BOX = [[0, 0], [40, 0], [40, 30], [0, 30]]
ELL = [[0, 0], [40, 0], [40, 12], [15, 12], [15, 30], [0, 30]]
HEX = [[10, 0], [30, 0], [40, 17], [30, 34], [10, 34], [0, 17]]
HOLES = [[10, 10, 4], [28, 18, 5]]

CASES = [
    case('order_top', 'Two sides of the outline of an L prism stand in each other\'s places.', ELL, 10, 'swap',
         [1, 0, 0, 2], 0.01, repairs=True),
    case('order_every_face', 'Sides of the lids and of three walls of a hexagon prism in a wrong order.', HEX, 12, 'swap',
         [[0, 0, 1, 3], [1, 0, 0, 4], [2, 0, 0, 1], [4, 0, 1, 2], [6, 0, 2, 3]], 0.01, repairs=True),
    case('side_reversed', 'Single sides run backwards in two faces.', ELL, 10, 'reverse', [[1, 0, 2], [4, 0, 0]], 0.01,
         repairs=True),
    case('outline_reversed', 'The whole outline of the top runs the wrong way.', BOX, 10, 'turnring', [1, 0], 0.01,
         repairs=True),
    case('hole_reversed', 'The outline of a hole in the top of a plate runs the wrong way.', BOX, 8, 'turnring', [1, 1],
         0.01, holes=HOLES),
    case('every_outline_reversed', 'All outlines of bottom and top of a plate with two holes run the wrong way.', BOX, 8,
         'turnring', [[0, 0], [0, 1], [0, 2], [1, 0], [1, 1], [1, 2]], 0.01, holes=HOLES),
    # OpenCascade joins the two ends of a gap in their middle and cuts the corner off (area 2893.2 for 2900), so the
    # gap cases are built.
    case('gaps', 'Every side of an L prism ends 0.02 mm before its corners.', ELL, 10, 'gap', [0.02], 0.05),
    case('gaps_inside_limit', 'Every side ends 0.003 mm before its corners, less than a fault.', HEX, 12, 'gap', [0.003],
         0.01),
    case('side_lacking', 'A side is missing on the top and only the wall beside it has it.', ELL, 10, 'drop', [1, 0, 2],
         0.01),
    case('side_lacking_wall', 'A side is missing on a wall of a hexagon prism.', HEX, 12, 'drop', [3, 0, 1], 0.01),
    case('way_out_and_back', 'The outline of the top goes to a point in the face and comes back.', BOX, 10, 'tail',
         [1, 7.0, 11.0], 0.01),
    case('far_away', 'Ten metres away, with sides in a wrong order and gaps of 0.02 mm.', ELL, 10, 'swap_gap',
         [[1, 0, 0, 3], [0.02]], 0.05, at=(7000, -6000, 4000)),
    case('tiny_on_huge', 'A hole of 0.4 mm in a plate of half a metre, its outline and another one reversed.',
         [[0, 0], [500, 0], [500, 300], [0, 300]], 10, 'turnring', [[1, 1], [0, 0]], 0.01,
         holes=[[300, 200, 0.2]], facets=720),
    open_sheet('open_wider_than_reach', 'A side ends 1 mm before its corner and nothing else closes the outline.', BOX,
               1, 0.05),
    open_sheet('open_just_above_reach', 'A side ends 0.06 mm before its corner with a reach of 0.05 mm.', BOX, 0.06,
               0.05),
]
