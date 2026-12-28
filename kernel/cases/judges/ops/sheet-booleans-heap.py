# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Solids from a heap of faces: shells are sewn, one inside another is a cavity, one in a cavity is a solid again."""
from math import pi

from OCP.BRep import BRep_Builder
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeSolid, BRepBuilderAPI_Sewing
from OCP.BRepClass3d import BRepClass3d_SolidClassifier
from OCP.BRepLib import BRepLib
from OCP.BRepMesh import BRepMesh_IncrementalMesh
from OCP.TopAbs import TopAbs_FACE, TopAbs_IN, TopAbs_SHELL
from OCP.TopoDS import TopoDS_Shell
from OCP.gp import gp_Pnt

from judge import Case
from occt import (Refused, box, compound, cone, cylinder, on_face, parts, solids, sphere, surface_of, torus)

LIMIT = 1e-5


def centre(face):
    c = surface_of(face).CentreOfMass()
    return [c.X(), c.Y(), c.Z()]


def at(face, point):
    return max(abs(a - b) for a, b in zip(centre(face), point)) < 1e-6


def heap(p):
    """All faces of the shells, mixed, some turned, missing or there twice."""
    shapes = [box(r[3:], r[:3]) for r in p.blocks]
    shapes += [sphere(r[3], r[:3]) for r in p.balls]
    shapes += [torus(r[3], r[4], r[:3]) for r in p.tori]
    shapes += [cylinder(r[3], r[4], r[:3]) for r in p.cylinders]
    shapes += [cone(r[3], r[4], r[5], r[:3]) for r in p.cones]
    faces = [f for s in shapes for f in parts(s, TopAbs_FACE)]
    faces = [f for f in faces if not any(at(f, q) for q in p.drop)]
    faces += [f for f in faces if any(at(f, q) for q in p.double)]
    faces = [f.Reversed() if any(at(f, q) for q in p.turn) else f for f in faces]
    return faces[::-2] + faces[-2::-2]


def shells(faces):
    """Sewing, and every shell as a solid that looks outwards."""
    if not faces:
        raise Refused('there are no faces')
    sewing = BRepBuilderAPI_Sewing(LIMIT)
    for f in faces:
        sewing.Add(f)
    sewing.Perform()
    if sewing.NbFreeEdges() or sewing.NbMultipleEdges():
        raise Refused('sewing leaves %d free edges and %d edges with more than two faces'
                      % (sewing.NbFreeEdges(), sewing.NbMultipleEdges()))
    sewn = sewing.SewedShape()
    if len(parts(sewn, TopAbs_FACE)) != len(faces):
        raise Refused('sewing keeps %d of %d faces' % (len(parts(sewn, TopAbs_FACE)), len(faces)))
    found = parts(sewn, TopAbs_SHELL)
    taken = [f for s in found for f in parts(s, TopAbs_FACE)]
    for face in parts(sewn, TopAbs_FACE):       # a face that is closed by itself may come without a shell
        if not any(face.IsSame(t) for t in taken):
            shell, builder = TopoDS_Shell(), BRep_Builder()
            builder.MakeShell(shell)
            builder.Add(shell, face)
            found.append(shell)
    made = []
    for shell in found:
        solid = BRepBuilderAPI_MakeSolid(shell).Solid()
        if not BRepLib.OrientClosedSolid_s(solid):
            raise Refused('a shell is not closed')
        made.append(solid)
    return made


def inside(point, solid):
    search = BRepClass3d_SolidClassifier(solid)
    search.Perform(gp_Pnt(*map(float, point)), 1e-7)
    return search.State() == TopAbs_IN


def made(p):
    """The solids: outer shells at even depth, each with the shells directly inside it as cavities."""
    found = shells(heap(p))
    spots = []
    for solid in found:
        BRepMesh_IncrementalMesh(solid, 0.01)
        spots.append(on_face(parts(solid, TopAbs_FACE)[0], 1)[0][0])
    around = [[j for j, other in enumerate(found) if j != i and inside(spots[i], other)] for i in range(len(found))]
    result = []
    for i, outer in enumerate(found):
        if len(around[i]) % 2:
            continue
        maker = BRepBuilderAPI_MakeSolid(parts(outer, TopAbs_SHELL)[0])
        for j, cavity in enumerate(found):
            if len(around[j]) == len(around[i]) + 1 and i in around[j]:
                maker.Add(TopoDS_Shell_of(cavity))
        result.append(maker.Solid())
    return result


def TopoDS_Shell_of(solid):
    from OCP.TopoDS import TopoDS
    return TopoDS.Shell_s(parts(solid, TopAbs_SHELL)[0].Reversed())


def whole(p):
    return compound(made(p))


def in_order(p):
    """The volumes of the solids, largest first: the order in which they are given."""
    from OCP.BRepGProp import BRepGProp
    from OCP.GProp import GProp_GProps

    def volume(solid):
        props = GProp_GProps()
        BRepGProp.VolumeProperties_s(solid, props, 1e-9, False, False)
        return props.Mass()
    volumes = sorted(map(volume, made(p)), reverse=True)
    return {'solids': len(volumes), **{'volume%d' % (i + 1): v for i, v in enumerate(volumes)}}


def given(mode='body', **shells_):
    """The parameters of a case: every kind of shell is there, empty where a case has none.

    `turn`, `drop` and `double` name faces by their centres.
    """
    empty = {k: [] for k in ('blocks', 'balls', 'tori', 'cylinders', 'cones', 'turn', 'drop', 'double')}
    return dict(mode=mode, **{**empty, **shells_})


# A ball as a turned half circle whose ends are exact, so that the facets run evenly towards the value.
BALL = '''module ball(c, r) translate(c) rotate_extrude()
    polygon([for (i = [0 : $fn]) let (a = -90 + i * 180 / $fn) [i == 0 || i == $fn ? 0 : r * cos(a), r * sin(a)]]);
'''
CUBE = 'module block(b) translate([b[0], b[1], b[2]]) cube([b[3], b[4], b[5]]);\n'
NEST = CUBE + '''difference() { block(blocks[0]); block(blocks[1]); }
block(blocks[2]);'''
THREE = dict(blocks=[[0, 0, 0, 20, 20, 20], [3, 3, 3, 14, 14, 14], [6, 7, 8, 5, 4, 3]])

CASES = [
    Case('one_shell', 'The six faces of one block in any order: one solid.',
         given(blocks=[[0, 0, 0, 3, 4, 5]]), occt=whole, scad='cube([3, 4, 5]);',
         formula=lambda p: {'volume': 60, 'area': 94, 'faces': 6, 'edges': 12, 'bodies': 1, 'cavities': 0}),
    Case('two_beside', 'The faces of two blocks beside each other: two solids.',
         given(blocks=[[0, 0, 0, 3, 4, 5], [7, 1, 0, 2, 2, 2]]), occt=whole,
         scad=CUBE + 'block(blocks[0]); block(blocks[1]);',
         formula=lambda p: {'volume': 68, 'faces': 12, 'bodies': 2, 'cavities': 0}),
    Case('cavity', 'A block right inside another: its shell becomes a cavity.',
         given(blocks=[[0, 0, 0, 20, 20, 20], [3, 4, 5, 6, 7, 8]]), occt=whole,
         scad=CUBE + 'difference() { block(blocks[0]); block(blocks[1]); }',
         formula=lambda p: {'volume': 8000 - 336, 'faces': 12, 'edges': 24, 'bodies': 1, 'cavities': 1}),
    Case('solid_in_cavity', 'Three shells inside each other: a solid stands free in the cavity of another.',
         given(**THREE), occt=whole, scad=NEST,
         formula=lambda p: {'volume': 8000 - 14 ** 3 + 60, 'faces': 18, 'bodies': 2, 'cavities': 1}),
    Case('largest_first', 'The same three shells: the solids come by their size, the largest first.',
         given('order', **THREE), occt=in_order, no_scad='OpenSCAD has no order of bodies',
         formula=lambda p: {'solids': 2, 'volume1': 8000 - 14 ** 3, 'volume2': 60}),
    Case('two_cavities', 'Two shells beside each other inside a third: two cavities.',
         given(blocks=[[0, 0, 0, 30, 20, 20], [3, 4, 5, 6, 7, 8], [15, 3, 3, 10, 10, 10]]), occt=whole,
         scad=CUBE + 'difference() { block(blocks[0]); block(blocks[1]); block(blocks[2]); }',
         formula=lambda p: {'volume': 12000 - 336 - 1000, 'faces': 18, 'bodies': 1, 'cavities': 2}),
    Case('ball_in_ball', 'Two balls off each other\'s centres: a thick hollow ball, shells without any border.',
         given(balls=[[0, 0, 0, 10], [1, 2, 3, 4]]), occt=whole,
         scad=BALL + 'difference() { ball([0, 0, 0], 10); ball([1, 2, 3], 4); }',
         formula=lambda p: {'volume': 4 * pi / 3 * 936, 'area': 4 * pi * 116, 'faces': 2, 'bodies': 1, 'cavities': 1}),
    Case('pipe_ring', 'A torus inside a torus with a thinner tube: a hollow ring.',
         given(tori=[[0, 0, 0, 10, 3], [0, 0, 0, 10, 2]]), occt=whole,
         scad='''rotate_extrude() difference() { translate([10, 0]) circle(r = 3); translate([10, 0]) circle(r = 2); }''',
         formula=lambda p: {'volume': 2 * pi * pi * 10 * 5, 'area': 4 * pi * pi * 10 * 5, 'bodies': 1, 'cavities': 1}),
    Case('ring_and_ball', 'A torus with a ball in its hole: two solids, the ball lies in the box of the ring alone.',
         given(tori=[[0, 0, 0, 10, 3]], balls=[[0, 0, 0, 5]]), occt=whole,
         scad=BALL + 'rotate_extrude() translate([10, 0]) circle(r = 3); ball([0, 0, 0], 5);',
         formula=lambda p: {'volume': 2 * pi * pi * 10 * 9 + 500 * pi / 3, 'bodies': 2, 'cavities': 0}),
    Case('round_tube', 'A round bar with a shorter and thinner one inside: a round cavity with flat ends.',
         given(cylinders=[[0, 0, 0, 8, 20], [0, 0, 2, 5, 16]]), occt=whole,
         scad='''difference() { cylinder(r = 8, h = 20); translate([0, 0, 2]) cylinder(r = 5, h = 16); }''',
         formula=lambda p: {'volume': pi * (64 * 20 - 25 * 16), 'faces': 6, 'edges': 4, 'bodies': 1, 'cavities': 1}),
    Case('cone_with_ball', 'A pointed cone with a ball inside, and a block beside it.',
         given(cones=[[0, 0, 0, 10, 0, 20]], balls=[[0, 0, 5, 3]], blocks=[[15, 0, 0, 4, 4, 4]]), occt=whole,
         scad=BALL + CUBE + '''difference() { cylinder(r1 = 10, r2 = 0, h = 20); ball([0, 0, 5], 3); }
              block(blocks[0]);''',
         formula=lambda p: {'volume': pi * 100 * 20 / 3 - 36 * pi + 64, 'bodies': 2, 'cavities': 1}),
    Case('pointed_cone_beside_block', 'A pointed cone and a block beside it: the two shells must be told apart.',
         given(cones=[[0, 0, 0, 10, 0, 20]], blocks=[[15, 0, 0, 4, 4, 4]]), occt=whole,
         scad=CUBE + 'cylinder(r1 = 10, r2 = 0, h = 20); block(blocks[0]);',
         formula=lambda p: {'volume': pi * 100 * 20 / 3 + 64, 'bodies': 2, 'cavities': 0}),
    Case('faces_turned', 'Some faces of a block and of its cavity face the other way: the result is the same.',
         given(blocks=[[0, 0, 0, 20, 20, 20], [3, 4, 5, 6, 7, 8]],
               turn=[[0, 10, 10], [10, 10, 20], [6, 4, 9], [6, 7.5, 5]]),
         occt=whole, scad=CUBE + 'difference() { block(blocks[0]); block(blocks[1]); }',
         formula=lambda p: {'volume': 8000 - 336, 'faces': 12, 'bodies': 1, 'cavities': 1}),
    Case('tiny_in_huge', 'A cavity of 1/64 mm in a block of 2 m.',
         given(blocks=[[0, 0, 0, 2000, 2000, 2000], [1000, 1000, 1000, 0.015625, 0.015625, 0.015625]]), occt=whole,
         scad=CUBE + 'difference() { block(blocks[0]); block(blocks[1]); }',
         formula=lambda p: {'volume': 8e9 - 0.015625 ** 3, 'faces': 12, 'bodies': 1, 'cavities': 1}),
    Case('far_away', 'A solid in a cavity 5 m from the origin.',
         given(blocks=[[5000, -5000, 5000, 20, 20, 20], [5003, -4997, 5003, 14, 14, 14], [5006, -4993, 5008, 5, 4, 3]]),
         occt=whole, scad=NEST,
         formula=lambda p: {'volume': 8000 - 14 ** 3 + 60, 'faces': 18, 'bodies': 2, 'cavities': 1}),
    Case('ball_touches_wall', 'A ball inside a block that touches one side in a point: a cavity that reaches the skin.',
         given(blocks=[[0, 0, 0, 10, 10, 10]], balls=[[3, 5, 5, 3]]), occt=whole,
         no_scad='facets of a ball that touches a flat side do not extrapolate',
         formula=lambda p: {'volume': 1000 - 36 * pi, 'area': 600 + 36 * pi, 'bodies': 1, 'cavities': 1}),
    Case('missing_face', 'A block without one face: the shell is open and has to be refused.',
         given(blocks=[[0, 0, 0, 3, 4, 5]], drop=[[1.5, 2, 5]]), occt=whole, refused=True),
    Case('missing_face_in_cavity', 'The cavity lacks a face: the closed outer shell must not be given alone.',
         given(blocks=[[0, 0, 0, 20, 20, 20], [3, 4, 5, 6, 7, 8]], drop=[[6, 7.5, 13]]), occt=whole, refused=True),
    Case('crossing_shells', 'Two blocks that run through each other.',
         given(blocks=[[0, 0, 0, 10, 10, 10], [5, 6, 7, 10, 10, 10]]), occt=whole, refused=True),
    Case('crossing_balls', 'Two balls that run through each other: shells that cross without any edge.',
         given(balls=[[0, 0, 0, 5], [6, 0, 0, 4]]), occt=whole, refused=True),
    Case('doubled_face', 'One face of a block is there twice.',
         given(blocks=[[0, 0, 0, 3, 4, 5]], double=[[1.5, 2, 5]]), occt=whole, refused=True),
    Case('same_shell_twice', 'The same ball twice.',
         given(balls=[[1, 2, 3, 4], [1, 2, 3, 4]]), occt=whole, refused=True),
    Case('touching_faces', 'A small block in a large one, flush with one side: the shells touch in a face.',
         given(blocks=[[0, 0, 0, 10, 10, 10], [0, 3, 3, 4, 4, 4]]), occt=whole, refused=True),
    Case('no_faces', 'An empty heap.', given(), occt=whole, refused=True),
]
