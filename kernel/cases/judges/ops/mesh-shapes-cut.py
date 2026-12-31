# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Outlines: what a plane shows of a mesh, as lines, areas with holes and curves."""
from math import cos, pi, radians, sin, sqrt

import numpy as np
from OCP import gp
from OCP.BRepAlgoAPI import BRepAlgoAPI_Section
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeSolid, BRepBuilderAPI_Sewing
from OCP.BRepBndLib import BRepBndLib
from OCP.Bnd import Bnd_Box
from OCP.ShapeFix import ShapeFix_Solid
from OCP.BRep import BRep_Tool
from OCP.BRepTools import BRepTools
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_SHELL, TopAbs_VERTEX, TopAbs_WIRE
from OCP.TopExp import TopExp
from OCP.TopTools import TopTools_IndexedMapOfShape

from judge import Case
import occt as o

# Our side reads only the parameters: `points` and `tris` (the mesh), the plane of the cut (`origin`, `normal`, `x`),
# `skin` ('below' or 'above': which side counts where the skin lies in the plane), `heights` of a stack of slices above
# the origin, `mode` ('cut', 'open', 'curves' or 'refused') and `within` for curves. The judges build the body from
# parameters of their own, cut it with a slab on that side and take the faces that lie in the plane.

SIDES = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]]


def box(low, size):
    points = [[float(low[k] + (size[k] if i >> k & 1 else 0)) for k in range(3)] for i in range(8)]
    return points, [t for a, b, c, d in SIDES for t in ([a, b, c], [a, c, d])]


def heap(*meshes):
    points, triangles = [], []
    for p, t in meshes:
        triangles += [[i + len(points) for i in tri] for tri in t]
        points += p
    return points, triangles


def prism(outline, z, h, cap):
    n = len(outline)
    points = [[*map(float, p), float(at)] for at in (z, z + h) for p in outline]
    triangles = []
    for a, b, c in cap:
        triangles += [[a, c, b], [n + a, n + b, n + c]]
    for i in range(n):
        j = (i + 1) % n
        triangles += [[i, j, n + j], [i, n + j, n + i]]
    return points, triangles


def fan(outline, z, h):
    """A prism over a convex outline."""
    return prism(outline, z, h, [[0, i, i + 1] for i in range(1, len(outline) - 1)])


def ring_prism(outer, inner, h):
    """A plate with a square hole, both squares counter-clockwise and their corners beside each other."""
    points = [[*map(float, p), float(z)] for z in (0, h) for p in outer + inner]
    triangles = []
    for i in range(4):
        j = (i + 1) % 4
        triangles += [[i, i + 4, j + 4], [i, j + 4, j], [8 + i, 8 + j, 12 + j], [8 + i, 12 + j, 12 + i]]
        triangles += [[i, j, 8 + j], [i, 8 + j, 8 + i], [4 + i, 12 + j, 4 + j], [4 + i, 12 + i, 12 + j]]
    return points, triangles


def stepped():
    """A block of 40 x 30 x 20 with a boss of 10 x 10 x 5 on its top."""
    outer = [[0, 0], [40, 0], [40, 30], [0, 30]]
    boss = [[5, 5], [15, 5], [15, 15], [5, 15]]
    points = [[float(x), float(y), float(z)] for z, ring in ((0, outer), (20, outer), (20, boss), (25, boss))
              for x, y in ring]
    triangles = [[0, 3, 2], [0, 2, 1], [12, 13, 14], [12, 14, 15]]
    for i in range(4):
        j = (i + 1) % 4
        triangles += [[i, j, 4 + j], [i, 4 + j, 4 + i], [4 + i, 4 + j, 8 + j], [4 + i, 8 + j, 8 + i],
                      [8 + i, 8 + j, 12 + j], [8 + i, 12 + j, 12 + i]]
    return points, triangles


def frustum(low, high, h):
    """From a rectangle at z = 0 to a smaller one at z = h, both around the same axis."""
    points = []
    for (a, b), z in ((low, 0), (high, h)):
        points += [[float(x), float(y), float(z)] for x, y in
                   ((-a / 2, -b / 2), (a / 2, -b / 2), (-a / 2, b / 2), (a / 2, b / 2))]
    return points, [t for a, b, c, d in SIDES for t in ([a, b, c], [a, c, d])]


def ball(centre, r, rows, turn=0.3):
    """A polyhedron with its corners on a ball, a pole at each end of the z axis."""
    columns = 2 * rows
    points = [[0.0, 0.0, r]]
    for i in range(1, rows):
        up = pi * i / rows
        points += [[r * sin(up) * cos(2 * pi * j / columns + turn), r * sin(up) * sin(2 * pi * j / columns + turn),
                    r * cos(up)] for j in range(columns)]
    points.append([0.0, 0.0, -r])
    points = [[round(centre[k] + p[k], 6) for k in range(3)] for p in points]

    def at(i, j):
        return 0 if i == 0 else len(points) - 1 if i == rows else 1 + (i - 1) * columns + j % columns
    triangles = []
    for i in range(rows):
        for j in range(columns):
            if i > 0:
                triangles.append([at(i, j), at(i + 1, j), at(i, j + 1)])
            if i + 1 < rows:
                triangles.append([at(i, j + 1), at(i + 1, j), at(i + 1, j + 1)])
    return points, triangles


def cylinder_mesh(r, h, n):
    ring = [[r * cos(2 * pi * i / n), r * sin(2 * pi * i / n)] for i in range(n)]
    return fan(ring, 0, h)


def rounded(w, h, r, steps):
    """A rectangle of w x h with round corners of radius r, counter-clockwise."""
    found = []
    for (cx, cy), start in (((w - r, r), 270), ((w - r, h - r), 0), ((r, h - r), 90), ((r, r), 180)):
        for i in range(steps + 1):
            a = radians(start + 90 * i / steps)
            found.append([cx + r * cos(a), cy + r * sin(a)])
    return found


def sewn(points, triangles):
    sewing = BRepBuilderAPI_Sewing(1e-6)
    for tri in triangles:
        sewing.Add(o.polygon([points[int(i)] for i in tri]))
    sewing.Perform()
    return sewing.SewedShape()


def sewn_solid(points, triangles):
    shell = o.parts(sewn(points, triangles), TopAbs_SHELL)[0]
    return ShapeFix_Solid().SolidFromShell(shell)


def axes(p):
    z = np.array(p.normal, float)
    z /= np.linalg.norm(z)
    x = np.array(p.x, float)
    x -= z * (x @ z)
    x /= np.linalg.norm(x)
    return np.array(p.origin, float), x, np.cross(z, x), z


def placed_frame(origin, x, z):
    change = gp.gp_Trsf()
    change.SetTransformation(gp.gp_Ax3(gp.gp_Pnt(*origin), gp.gp_Dir(*z), gp.gp_Dir(*x)))
    return change.Inverted()


def section(solid, p, height):
    """The faces of the solid in the plane at this height over the origin, seen from the side that counts."""
    origin, x, _y, z = axes(p)
    origin = origin + z * height
    reach = 200000.0
    low = -reach if p.skin == 'below' else 0.0
    slab = o.placed(o.box([2 * reach, 2 * reach, reach], [-reach, -reach, low]), placed_frame(origin, x, z))
    cut = o.merged(o.common(solid, slab))
    found = []
    for face in o.parts(cut, TopAbs_FACE):
        corners = [BRep_Tool.Pnt_s(v) for v in o.parts(face, TopAbs_VERTEX)]
        if all(abs((np.array([c.X(), c.Y(), c.Z()]) - origin) @ z) < 1e-7 for c in corners) and \
                np.linalg.norm(np.cross(o.normal_at(face, middle_of_face(face))[1], z)) < 1e-7:
            found.append(face)
    return found


def middle_of_face(face):
    a, b, c, d = BRepTools.UVBounds_s(face)
    return (a + b) / 2, (c + d) / 2


def wires(face):
    found = TopTools_IndexedMapOfShape()
    TopExp.MapShapes_s(face, TopAbs_WIRE, found)
    return found.Extent()


def totals(faces):
    """Area, length of the borders, how many borders, centre of the area and box of some faces."""
    area = length = 0.0
    chains = 0
    centre = np.zeros(3)
    limits = Bnd_Box()
    for face in faces:
        props = o.surface_of(face)
        area += props.Mass()
        centre += props.Mass() * np.array(o.centre_of(props))
        chains += wires(face)
        for edge in o.parts(face, TopAbs_EDGE):
            length += o.length_of(edge).Mass()
        BRepBndLib.AddOptimal_s(face, limits, False, False)
    found = {'area': area, 'length': length, 'chains': chains, 'regions': len(faces)}
    if faces:
        limits.SetGap(0.0)
        found['centre'] = list(centre / area)
        found['box'] = list(limits.Get())
    return found


def measured(make, heights=False, keys=None):
    def occt(p):
        solid = make(p)
        levels = p.heights if heights else [0.0]
        each = [section(solid, p, h) for h in levels]
        found = totals([f for faces in each for f in faces])
        if heights:
            found = {k: found[k] for k in ('area', 'length', 'chains', 'regions')}
            for i, faces in enumerate(each):
                one = totals(faces)
                found['area_%d' % i], found['length_%d' % i] = one['area'], one['length']
        return {k: found[k] for k in keys} if keys else found
    return occt


def means(m):
    return {'area': m.volume, 'length': m.area - 2 * m.volume, 'regions': m.bodies}


# The section as a plate of 1 mm. `lift` moves the plane a little to the side that counts, where the skin lies in it.
PLATE = '''n = normal / norm(normal);
u = (x - (x * n) * n) / norm(x - (x * n) * n);
v = cross(n, u);
module section(h) linear_extrude(1) projection(cut = true) translate([0, 0, -h - (skin == "below" ? -lift : lift)])
  multmatrix([[u[0], u[1], u[2], -(u * origin)], [v[0], v[1], v[2], -(v * origin)],
              [n[0], n[1], n[2], -(n * origin)]]) part();
'''


def plate_text(part, heights=False):
    body = 'for (i = [0 : len(heights) - 1]) translate([1000 * i, 0, 0]) section(heights[i]);' if heights else 'section(0);'
    return part + PLATE + body


def given(mesh, origin, normal, x=(1, 0, 0), skin='below', heights=(0.0,), mode='cut', within=0.001, lift=0.0,
          **more):
    normal, x = list(map(float, normal)), list(map(float, x))
    if abs(np.dot(normal, x)) > 0.99 * np.linalg.norm(normal) * np.linalg.norm(x):
        x = [0.0, 1.0, 0.0]
    return dict(points=mesh[0], tris=mesh[1], origin=list(map(float, origin)), normal=normal, x=x, skin=skin,
                heights=list(map(float, heights)), mode=mode, within=within, lift=lift, **more)


def cut_case(name, why, mesh, origin, normal, make, part, formula=None, scad=True, heights=None, **more):
    """`part` is OpenSCAD's module `part()`."""
    data = given(mesh, origin, normal, heights=heights or (0.0,), **more)
    extra = {}
    if scad is True:
        extra = dict(scad=plate_text(part, bool(heights)), scad_is=means)
    else:
        extra = dict(no_scad=scad)
    if formula:
        extra['formula'] = formula
    return Case(name, why, data, occt=measured(make, bool(heights)), **extra)


BLOCK = box([0, 0, 0], [40, 30, 20])
BLOCK_SCAD = 'module part() cube([40, 30, 20]);\n'


def block(p):
    return o.box([40, 30, 20])


HOLED = ring_prism([[0, 0], [40, 0], [40, 30], [0, 30]], [[8, 8], [18, 8], [18, 16], [8, 16]], 10)
L = [[0, 0], [30, 0], [30, 10], [10, 10], [10, 25], [0, 25]]
L_MESH = prism(L, 0, 10, [[3, 4, 5], [3, 5, 0], [3, 0, 1], [3, 1, 2]])
L_SCAD = 'module part() linear_extrude(10) polygon([[0, 0], [30, 0], [30, 10], [10, 10], [10, 25], [0, 25]]);\n'


def l_solid(p):
    return o.extrude(o.polygon(L), 10)


CUBE = box([0, 0, 0], [20, 20, 20])
CUBE_SCAD = 'module part() cube(20);\n'


def cube(p):
    return o.box([20, 20, 20])


STEP_SCAD = 'module part() { cube([40, 30, 20]); translate([5, 5, 19]) cube([10, 10, 6]); }\n'


def step(p):
    return o.join(o.box([40, 30, 20]), o.box([10, 10, 5], [5, 5, 20]))


HOUSE = fan([[0, 0], [24, 0], [12, 18]], 0, 10)
HOUSE_SCAD = 'module part() linear_extrude(10) polygon([[0, 0], [24, 0], [12, 18]]);\n'


def house(p):
    return o.extrude(o.polygon([[0, 0], [24, 0], [12, 18]]), 10)


TWO = heap(box([0, 0, 0], [10, 10, 10]), box([15, 2, -3], [6, 14, 16]))
TWO_SCAD = 'module part() { cube(10); translate([15, 2, -3]) cube([6, 14, 16]); }\n'


def two(p):
    return o.compound([o.box([10, 10, 10]), o.box([6, 14, 16], [15, 2, -3])])


FRUSTUM = frustum((40, 30), (20, 10), 12)
FRUSTUM_SCAD = ('module part() polyhedron([[-20, -15, 0], [20, -15, 0], [-20, 15, 0], [20, 15, 0], [-10, -5, 12], '
                '[10, -5, 12], [-10, 5, 12], [10, 5, 12]], [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], '
                '[0, 2, 6, 4], [1, 5, 7, 3]]);\n')


def frustum_solid(p):
    return sewn_solid(*FRUSTUM)


HEIGHTS = [1, 4, 7, 10]


def stack_formula(p):
    sizes = [(40 - 20 * h / 12, 30 - 20 * h / 12) for h in HEIGHTS]
    return dict({'area': sum(a * b for a, b in sizes), 'length': sum(2 * (a + b) for a, b in sizes), 'regions': 4},
                **{'area_%d' % i: a * b for i, (a, b) in enumerate(sizes)})


BALL = ball((1, 2, 3), 10, 16)
BALL_SCAD = ('module part() polyhedron(points, [for (t = tris) [t[0], t[2], t[1]]]);\n')

TINY = box([0, 0, 0], [1 / 8] * 3)
FAR = box([10000, -20000, 30000], [40, 30, 20])


def open_u():
    """A box without its top and without the side at y = 0."""
    points, triangles = BLOCK
    return points, triangles[:2] + triangles[6:]


def open_occt(p):
    """The border of the cut through the loose faces of an open skin."""
    origin, x, _y, z = axes(p)
    plane = gp.gp_Pln(gp.gp_Pnt(*origin), gp.gp_Dir(*z))
    search = BRepAlgoAPI_Section(sewn(p.points, p.tris), plane, False)
    search.Build()
    shape = o.done(search, 'section')
    edges = o.parts(shape, TopAbs_EDGE)
    corners = []
    group = list(range(len(edges)))

    def top(i):
        while group[i] != i:
            i = group[i]
        return i
    for number, edge in enumerate(edges):
        for v in (TopExp.FirstVertex_s(edge), TopExp.LastVertex_s(edge)):
            at = BRep_Tool.Pnt_s(v)
            for where, other in corners:
                if at.Distance(where) < 1e-6:
                    group[top(number)] = top(other)
            corners.append((at, number))
    return {'length': sum(o.length_of(e).Mass() for e in edges), 'chains': len({top(i) for i in range(len(edges))})}


CYLINDER = cylinder_mesh(10, 20, 720)
ROUNDED = fan(rounded(40, 30, 6, 90), 0, 10)


def rounded_solid(p):
    w, h, r = 40, 30, 6
    faces = o.join(o.box([w - 2 * r, h, 10], [r, 0, 0]), o.box([w, h - 2 * r, 10], [0, r, 0]))
    for cx, cy in ((r, r), (w - r, r), (w - r, h - r), (r, h - r)):
        faces = o.join(faces, o.cylinder(r, 10, (cx, cy, 0)))
    return o.merged(faces)


ROUNDED_SCAD = ('module part() linear_extrude(10) hull() for (at = [[6, 6], [34, 6], [34, 24], [6, 24]]) '
                'translate(at) circle(6);\n')


def refuse_zero(p):
    try:
        gp.gp_Dir(*p.normal)
    except Exception as error:
        raise o.Refused('a plane without a normal: %s' % error) from None
    raise AssertionError('OpenCascade takes a normal of length 0')


def refuse_open(p):
    shape = BRepBuilderAPI_MakeSolid(o.parts(sewn(p.points, p.tris), TopAbs_SHELL)[0]).Solid()
    o.check(shape)
    return shape


def refuse_turned(p):
    """The signed volume of the shell of an inside-out mesh is below 0: no solid."""
    shell = o.parts(sewn(p.points, p.tris), TopAbs_SHELL)[0]
    shape = BRepBuilderAPI_MakeSolid(shell).Solid()
    o.check(shape)
    return shape


def inside_out(mesh):
    return mesh[0], [[a, c, b] for a, b, c in mesh[1]]


CASES = [
    cut_case('box', 'A level plane through a box.', BLOCK, [0, 0, 7], [0, 0, 1], block, BLOCK_SCAD,
             formula=lambda p: {'area': 1200, 'length': 140, 'chains': 1, 'regions': 1, 'centre': [20, 15, 7],
                                'box': [0, 0, 7, 40, 30, 7]}),
    cut_case('box_with_hole', 'A plate with a square hole: one area with a hole, two lines.', HOLED, [0, 0, 4],
             [0, 0, 1], lambda p: o.cut(o.box([40, 30, 10]), o.box([10, 8, 12], [8, 8, -1])),
             'module part() difference() { cube([40, 30, 10]); translate([8, 8, -1]) cube([10, 8, 12]); }\n',
             formula=lambda p: {'area': 1200 - 80, 'length': 140 + 36, 'chains': 2, 'regions': 1}),
    cut_case('l_inner_edge_below', 'An L cut upright through its inner edge, taking the side before the plane.', L_MESH,
             [10, 0, 0], [1, 0, 0], l_solid, L_SCAD, x=(0, 1, 0), lift=1 / 1024,
             formula=lambda p: {'area': 250, 'length': 70, 'chains': 1, 'regions': 1}),
    cut_case('l_inner_edge_above', 'The same plane, taking the side behind it: only the short arm.', L_MESH, [10, 0, 0],
             [1, 0, 0], l_solid, L_SCAD, x=(0, 1, 0), skin='above', lift=1 / 1024,
             formula=lambda p: {'area': 100, 'length': 40, 'chains': 1, 'regions': 1}),
    cut_case('l_diagonal', 'A plane along the diagonal of an L through its outer and its inner corner.', L_MESH,
             [0, 0, 0], [1, -1, 0], l_solid, L_SCAD, x=(1, 1, 0),
             formula=lambda p: {'area': 10 * 10 * sqrt(2), 'length': 2 * (10 * sqrt(2) + 10), 'chains': 1,
                                'regions': 1, 'centre': [5, 5, 5]}),
    cut_case('cube_hexagon', 'A slanted plane through the middle of a cube: a regular hexagon.', CUBE, [10, 10, 10],
             [1, 1, 1], cube, CUBE_SCAD,
             formula=lambda p: {'area': 300 * sqrt(3), 'length': 60 * sqrt(2), 'chains': 1, 'regions': 1,
                                'centre': [10, 10, 10]}),
    cut_case('cube_corners', 'A plane through four corners of a cube: its diagonal rectangle.', CUBE, [0, 0, 0],
             [1, -1, 0], cube, CUBE_SCAD, x=(1, 1, 0),
             formula=lambda p: {'area': 400 * sqrt(2), 'length': 40 * sqrt(2) + 40, 'chains': 1, 'regions': 1}),
    cut_case('shoulder_below', 'A plane in the top of a block with a boss: below it lies the whole block.', stepped(),
             [0, 0, 20], [0, 0, 1], step, STEP_SCAD, lift=1 / 1024,
             formula=lambda p: {'area': 1200, 'length': 140, 'chains': 1, 'regions': 1}),
    cut_case('shoulder_above', 'The same plane, taking what lies above it: the boss.', stepped(), [0, 0, 20],
             [0, 0, 1], step, STEP_SCAD, skin='above', lift=1 / 1024,
             formula=lambda p: {'area': 100, 'length': 40, 'chains': 1, 'regions': 1, 'centre': [10, 10, 20]}),
    cut_case('face_above_top', 'A plane in the top face, taking what lies above it: nothing.', BLOCK, [0, 0, 20],
             [0, 0, 1], block, BLOCK_SCAD, skin='above', scad='OpenSCAD gives nothing at all, and nothing is no number',
             formula=lambda p: {'area': 0, 'length': 0, 'chains': 0, 'regions': 0}),
    cut_case('edge_only', 'A plane that only touches one upright edge of a prism: nothing.', HOUSE, [0, 18, 0],
             [0, 1, 0], house, HOUSE_SCAD, skin='above', scad='OpenSCAD gives nothing at all, and nothing is no number',
             formula=lambda p: {'area': 0, 'length': 0, 'chains': 0, 'regions': 0}),
    cut_case('corner_only', 'A plane that only touches one corner of a cube: nothing.', CUBE, [20, 20, 20], [1, 1, 1],
             cube, CUBE_SCAD, skin='above', scad='OpenSCAD gives nothing at all, and nothing is no number',
             formula=lambda p: {'area': 0, 'length': 0, 'chains': 0, 'regions': 0}),
    cut_case('ball_touching', 'A plane that touches the pole of a ball of facets: nothing.', BALL, [1, 2, 13],
             [0, 0, 1], lambda p: sewn_solid(*BALL), BALL_SCAD, skin='above',
             scad='OpenSCAD gives nothing at all, and nothing is no number',
             formula=lambda p: {'area': 0, 'length': 0, 'chains': 0, 'regions': 0}),
    cut_case('two_parts', 'One plane through two separate boxes: two areas.', TWO, [0, 0, 5], [0, 0, 1], two, TWO_SCAD,
             formula=lambda p: {'area': 100 + 84, 'length': 40 + 40, 'chains': 2, 'regions': 2}),
    cut_case('stack', 'Four slices through a truncated pyramid.', FRUSTUM, [0, 0, 0], [0, 0, 1], frustum_solid,
             FRUSTUM_SCAD, heights=HEIGHTS, formula=stack_formula),
    cut_case('ball', 'A level plane through a ball of facets, between its rows of corners.', BALL, [0, 0, 6.2],
             [0, 0, 1], lambda p: sewn_solid(*BALL), BALL_SCAD),
    cut_case('ball_slanted', 'A slanted plane through the same ball.', BALL, [1, 2, 4], [1, 2, 3],
             lambda p: sewn_solid(*BALL), BALL_SCAD),
    cut_case('tiny', 'A cube of 1/8 mm, where an absolute tolerance would swallow the lines.', TINY,
             [0, 0, 1 / 16], [0, 0, 1], lambda p: o.box([1 / 8] * 3), 'module part() cube(1 / 8);\n',
             formula=lambda p: {'area': 1 / 64, 'length': 1 / 2, 'chains': 1, 'regions': 1}),
    cut_case('far_away', 'A box far from the origin, cut through its middle.', FAR, [10000, -20000, 30010], [0, 0, 1],
             lambda p: o.box([40, 30, 20], [10000, -20000, 30000]),
             'module part() translate([10000, -20000, 30000]) cube([40, 30, 20]);\n',
             formula=lambda p: {'area': 1200, 'length': 140, 'chains': 1, 'regions': 1,
                                'centre': [10020, -19985, 30010]}),
    Case('open_skin', 'An open box without top and one side: a U of three sides stays open.',
         given(open_u(), [0, 0, 7], [0, 0, 1], mode='open'), occt=open_occt, no_scad='OpenSCAD takes closed meshes only',
         formula=lambda p: {'length': 40 + 30 + 30, 'chains': 1}),
    Case('cylinder_arcs', 'A circle found again on a cylinder of 720 facets.',
         given(CYLINDER, [0, 0, 7], [0, 0, 1], mode='curves', within=0.001),
         occt=measured(lambda p: o.cylinder(10, 20), keys=['length', 'chains', 'centre']),
         scad=plate_text('module part() cylinder(r = 10, h = 20);\n'),
         scad_is=lambda m: {'length': m.area - 2 * m.volume},
         formula=lambda p: {'length': 20 * pi, 'chains': 1, 'centre': [0, 0, 7]}),
    Case('rounded_rectangle', 'Four lines and four arcs found again in the cut of a plate with round corners.',
         given(ROUNDED, [0, 0, 4], [0, 0, 1], mode='curves', within=0.001),
         occt=measured(rounded_solid, keys=['length', 'chains', 'centre']),
         scad=plate_text(ROUNDED_SCAD), scad_is=lambda m: {'length': m.area - 2 * m.volume},
         formula=lambda p: {'length': 2 * (28 + 18) + 12 * pi, 'chains': 1, 'centre': [20, 15, 4]}),
    Case('no_normal', 'A plane without a normal.', given(BLOCK, [0, 0, 1], [0, 0, 0], mode='refused'), refused=True,
         occt=refuse_zero),
    Case('open_regions', 'Areas of the cut through an open skin: the line is open and encloses nothing.',
         given(open_u(), [0, 0, 7], [0, 0, 1], mode='refused'), refused=True, occt=refuse_open),
    Case('inside_out_regions', 'Areas of a mesh that is inside out: a hole outside of every area.',
         given(inside_out(BLOCK), [0, 0, 7], [0, 0, 1], mode='refused'), refused=True, occt=refuse_turned),
]
