# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Body from a mesh: one flat face for each triangle, neighbours in one plane merged."""
from math import sqrt

from OCP import gp

from judge import Case
import occt as o

# Our side reads only `points`, `tris` (triangles looking outwards) and `near`. The judges build the solid from sizes,
# or from the corners of its faces (`corners`, `faces`), which the triangles are cut from here.


def voxels(xs, ys, zs, filled):
    """The skin of the filled cells of a grid: two triangles for each side of a cell that has no filled neighbour."""
    points, numbers, triangles = [], {}, []

    def corner(at):
        if at not in numbers:
            numbers[at] = len(points)
            points.append([float(line[i]) for line, i in zip((xs, ys, zs), at)])
        return numbers[at]
    for cell in sorted(filled):
        for axis in range(3):
            for side in (0, 1):
                beyond = list(cell)
                beyond[axis] += 2 * side - 1
                if tuple(beyond) in filled:
                    continue
                u, v = (axis + 1) % 3, (axis + 2) % 3
                ring = []
                for a, b in ((0, 0), (1, 0), (1, 1), (0, 1)):
                    at = list(cell)
                    at[axis] += side
                    at[u] += a
                    at[v] += b
                    ring.append(corner(tuple(at)))
                if not side:
                    ring.reverse()
                a, b, c, d = ring
                triangles += [[a, b, c], [a, c, d]]
    return points, triangles


def cells(nx, ny, nz, keep=lambda i, j, k: True):
    return {(i, j, k) for i in range(nx) for j in range(ny) for k in range(nz) if keep(i, j, k)}


def cuts(length, n, low=0.0):
    return [low + length * i / n for i in range(n + 1)]


def fans(faces):
    return [[f[0], f[i], f[i + 1]] for f in faces for i in range(1, len(f) - 1)]


def heap(*meshes):
    points, triangles = [], []
    for p, t in meshes:
        triangles += [[i + len(points) for i in tri] for tri in t]
        points += p
    return points, triangles


def mesh(m, near=1e-6, **more):
    return dict(points=m[0], tris=m[1], near=near, **more)


def closed(m):
    """Every side of a triangle is run once each way; this checks the meshes written here."""
    sides = [(t[k], t[(k + 1) % 3]) for t in m[1] for k in range(3)]
    assert len(set(sides)) == len(sides) and all((b, a) in set(sides) for a, b in sides)
    return m


def shell(points, triangles):
    """A shell whose faces share their edges and keep the way their corners run."""
    from OCP.BRep import BRep_Builder
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeVertex,
                                    BRepBuilderAPI_MakeWire)
    from OCP.TopoDS import TopoDS, TopoDS_Shell
    vertices, edges = {}, {}

    def vertex(i):
        if i not in vertices:
            vertices[i] = BRepBuilderAPI_MakeVertex(o.spot(points[i])).Vertex()
        return vertices[i]
    skin, builder = TopoDS_Shell(), BRep_Builder()
    builder.MakeShell(skin)
    for t in triangles:
        t = [int(i) for i in t]
        wire = BRepBuilderAPI_MakeWire()
        for k in range(3):
            a, b = t[k], t[(k + 1) % 3]
            key = (min(a, b), max(a, b))
            if key not in edges:
                edges[key] = BRepBuilderAPI_MakeEdge(vertex(key[0]), vertex(key[1])).Edge()
            wire.Add(edges[key] if a < b else TopoDS.Edge_s(edges[key].Reversed()))
        p = [o.spot(points[i]) for i in t]
        normal = gp.gp_Vec(p[0], p[1]).Crossed(gp.gp_Vec(p[0], p[2]))
        builder.Add(skin, BRepBuilderAPI_MakeFace(gp.gp_Pln(p[0], gp.gp_Dir(normal)), wire.Wire(), True).Face())
    return skin


def fitting(p):
    """OpenCascade's own look at a shell: a side that is run twice the same way, or by three faces, is refused."""
    from OCP.ShapeAnalysis import ShapeAnalysis_Shell
    skin = shell(p.points, p.tris)
    look = ShapeAnalysis_Shell()
    look.LoadShells(skin)
    if look.CheckOrientedShells(skin, True) or look.HasBadEdges():
        raise o.Refused('the triangles do not fit together')
    return skin


def solid(corners, faces):
    """The solid sewn from flat faces."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_Sewing
    from OCP.ShapeFix import ShapeFix_Solid
    from OCP.TopAbs import TopAbs_SHELL
    sewing = BRepBuilderAPI_Sewing(1e-7)
    for f in faces:
        sewing.Add(o.polygon([corners[int(i)] for i in f]))
    sewing.Perform()
    found, = o.parts(sewing.SewedShape(), TopAbs_SHELL)
    return ShapeFix_Solid().SolidFromShell(found)


POLY = 'polyhedron(corners, [for (f = faces) [for (i = [len(f) - 1 : -1 : 0]) f[i]]]);'


def poly_case(name, why, corners, faces, m=None, formula=None, near=1e-6, **more):
    corners = [[float(x) for x in c] for c in corners]
    return Case(name, why, mesh(closed(m or (corners, fans(faces))), near, corners=corners, faces=faces),
                occt=lambda p: solid(p.corners, p.faces), scad=POLY, formula=formula, **more)


# A gem: a table of eight corners, a girdle of eight and the point below.
def gem():
    r = [[1, 0], [0.75, 0.75], [0, 1], [-0.75, 0.75], [-1, 0], [-0.75, -0.75], [0, -1], [0.75, -0.75]]
    corners = [[12 * x, 12 * y, 0] for x, y in r] + [[6 * x, 6 * y, 4] for x, y in r] + [[0, 0, -9]]
    faces = [list(range(8, 16))]
    for i in range(8):
        j = (i + 1) % 8
        faces += [[i, j, 8 + j, 8 + i], [16, j, i]]
    return corners, faces


F = (1 + sqrt(5)) / 2
ICO = [[-1, F, 0], [1, F, 0], [-1, -F, 0], [1, -F, 0], [0, -1, F], [0, 1, F], [0, -1, -F], [0, 1, -F],
       [F, 0, -1], [F, 0, 1], [-F, 0, -1], [-F, 0, 1]]
ICO_FACES = [[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2],
             [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11],
             [6, 2, 10], [8, 6, 7], [9, 8, 1]]
BOX = [[0, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]]


def corners_of_box(w, d, h):
    return [[0, 0, 0], [w, 0, 0], [w, d, 0], [0, d, 0], [0, 0, h], [w, 0, h], [w, d, h], [0, d, h]]


def roof(w, d, h, rise):
    """A box whose top is four triangles about a middle point that lies `rise` higher."""
    corners = corners_of_box(w, d, h) + [[w / 2, d / 2, h + rise]]
    return corners, BOX[:1] + BOX[2:] + [[4, 5, 8], [5, 6, 8], [6, 7, 8], [7, 4, 8]]


def jitter(m, by):
    """Each point a little beside its place, no farther than `by`, the same on every run."""
    moved = [[x + by / 2 * (((7 * i + 3 * k) % 5 - 2) / 2) for k, x in enumerate(p)] for i, p in enumerate(m[0])]
    return moved, m[1]


def f32(x):
    import struct
    return struct.unpack('<f', struct.pack('<f', x))[0]


def boxes_case(name, why, m, blocks, holes=(), near=1e-6, formula=None):
    """Blocks of [size, place] joined, less the holes."""
    def occt(p):
        shape = o.join(*[o.box(r[:3], r[3:]) for r in p.blocks]) if len(p.blocks) > 1 else \
            o.box(p.blocks[0][:3], p.blocks[0][3:])
        for r in getattr(p, 'holes', []):
            shape = o.cut(shape, o.box(r[:3], r[3:]))
        return shape
    given = mesh(closed(m), near, blocks=blocks)
    scad = 'union() { for (b = blocks) translate([b[3], b[4], b[5]]) cube([b[0], b[1], b[2]]); }'
    if holes:
        given['holes'] = [list(h) for h in holes]
        scad = 'difference() { %s for (b = holes) translate([b[3], b[4], b[5]]) cube([b[0], b[1], b[2]]); }' % scad
    return Case(name, why, given, occt=occt, scad=scad, formula=formula)


L_BLOCKS = [[24, 8, 6, 0, 0, 0], [10, 20, 6, 0, 0, 0]]
L = voxels([0, 3, 6, 10, 15, 24], [0, 3, 6, 8, 14, 20], [0, 6],
           cells(5, 5, 1, lambda i, j, k: (j < 3 or i < 3) and (i, j) != (1, 1)))
T = voxels([0, 4, 9, 11, 16, 20], [0, 4, 9, 14], [0, 2, 5],
           cells(5, 3, 2, lambda i, j, k: j == 2 or i == 2))
CUBE = voxels(cuts(10, 8), cuts(10, 8), cuts(10, 8), cells(8, 8, 8))
FAR = [12345.0, -9876.0, 5432.0]
STL = voxels([0, f32(5.05), f32(10.1)], [0, f32(10.15), f32(20.3)], [0, f32(30.7)], cells(2, 2, 1))
OPEN = corners_of_box(16, 12, 9)


def turned_over(m, numbers):
    return m[0], [[a, c, b] if i in numbers else [a, b, c] for i, (a, b, c) in enumerate(m[1])]


CASES = [
    boxes_case('cube_many', 'A cube with 128 triangles on each side: six faces, not one corner in them.', CUBE,
               [[10, 10, 10, 0, 0, 0]], formula=lambda p: {'volume': 1000, 'area': 600, 'faces': 6, 'edges': 12}),
    boxes_case('l_with_hole', 'An L with a square hole through it, many cells: the holes of faces are kept.', L,
               L_BLOCKS, holes=[[3, 3, 8, 3, 3, -1]],
               formula=lambda p: {'volume': (24 * 8 + 10 * 12 - 9) * 6, 'bodies': 1, 'faces': 12}),
    boxes_case('t_faces', 'A T whose top, bottom and back are faces with a T shape or with many cells.', T,
               [[20, 5, 5, 0, 9, 0], [2, 14, 5, 9, 0, 0]],
               formula=lambda p: {'volume': (20 * 5 + 2 * 9) * 5, 'bodies': 1, 'faces': 10}),
    poly_case('gem', 'A cut stone: a table of eight corners, sides of four and facets to a point.', *gem()),
    poly_case('tetrahedron', 'The smallest closed body: four faces.',
              [[0, 0, 0], [10, 0, 0], [0, 12, 0], [0, 0, 14]], [[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]],
              formula=lambda p: {'volume': 10 * 12 * 14 / 6, 'faces': 4, 'edges': 6}),
    poly_case('icosahedron', 'Twenty faces whose corners are no round numbers.', [[5 * x for x in c] for c in ICO],
              ICO_FACES, formula=lambda p: {'volume': 5 / 12 * (3 + sqrt(5)) * 10 ** 3, 'faces': 20, 'edges': 30}),
    boxes_case('two_solids', 'Two boxes apart: two bodies of one mesh.',
               heap(voxels(cuts(8, 3), cuts(6, 2), cuts(4, 2), cells(3, 2, 2)),
                    voxels(cuts(5, 2, 20), cuts(9, 3), cuts(7, 2), cells(2, 3, 2))),
               [[8, 6, 4, 0, 0, 0], [5, 9, 7, 20, 0, 0]],
               formula=lambda p: {'volume': 8 * 6 * 4 + 5 * 9 * 7, 'bodies': 2, 'faces': 12}),
    boxes_case('hollow', 'A box with a hollow inside: a second skin that looks inwards.',
               voxels([0, 4, 8, 16], [0, 4, 8, 12], [0, 3, 6, 9],
                      cells(3, 3, 3, lambda i, j, k: (i, j, k) != (1, 1, 1))),
               [[16, 12, 9, 0, 0, 0]], holes=[[4, 4, 3, 4, 4, 3]],
               formula=lambda p: {'volume': 16 * 12 * 9 - 48, 'bodies': 1, 'cavities': 1, 'faces': 12}),
    boxes_case('beside_the_plane', 'Points up to 1e-6 mm beside their planes, within `near`: still six faces.',
               jitter(voxels(cuts(16, 4), cuts(12, 3), cuts(9, 3), cells(4, 3, 3)), 1e-6),
               [[16, 12, 9, 0, 0, 0]], near=1e-5, formula=lambda p: {'volume': 16 * 12 * 9, 'faces': 6}),
    poly_case('very_flat_roof', 'A top of four triangles that rises 0.1 mm, about 1 degree: they are four faces, not one.',
              *roof(10, 10, 4, 0.1),
              formula=lambda p: {'volume': 400 + 100 * 0.1 / 3, 'faces': 9, 'edges': 16}),
    boxes_case('far_away', 'A box 17 m from the origin with many triangles.',
               voxels(cuts(16, 4, FAR[0]), cuts(12, 3, FAR[1]), cuts(9, 3, FAR[2]), cells(4, 3, 3)),
               [[16, 12, 9, *FAR]], formula=lambda p: {'volume': 16 * 12 * 9, 'faces': 6}),
    boxes_case('stl_numbers', 'Corners stored with 24 bits, as in an STL file: 10.1 comes back.', STL,
               [[10.1, 20.3, 30.7, 0, 0, 0]], formula=lambda p: {'volume': 10.1 * 20.3 * 30.7, 'faces': 6}),
    Case('open_box', 'A box without its top stays a surface of five faces.',
         mesh((OPEN, fans(BOX[:1] + BOX[2:])), corners=OPEN, faces=BOX[:1] + BOX[2:]),
         occt=lambda p: fitting_sheet(p), no_scad='OpenSCAD has no open surfaces',
         formula=lambda p: {'area': 16 * 12 + 2 * 9 * (16 + 12), 'faces': 5}),
    Case('three_at_a_side', 'A third triangle stands on one side of a box: no skin.',
         mesh((corners_of_box(16, 12, 9) + [[8, -5, 4]], fans(BOX) + [[0, 1, 8]])), occt=fitting,
         no_scad='only OpenCascade can refuse', refused=True),
    Case('one_turned', 'One triangle of a box runs the other way round.',
         mesh(turned_over((corners_of_box(16, 12, 9), fans(BOX)), {3})), occt=fitting,
         no_scad='only OpenCascade can refuse', refused=True),
]


def fitting_sheet(p):
    """The faces of a surface, sewn."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_Sewing
    sewing = BRepBuilderAPI_Sewing(1e-7)
    for f in p.faces:
        sewing.Add(o.polygon([p.corners[int(i)] for i in f]))
    sewing.Perform()
    return sewing.SewedShape()
