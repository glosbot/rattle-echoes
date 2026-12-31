# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The outline of bodies, surface bodies and faces on the plane of a sketch: closed borders with their holes."""
import importlib
import os
import sys
from math import pi, sqrt

sys.path.insert(0, os.path.dirname(__file__))
import occt
from judge import Case
from sections_parts import SCAD, face, faceted, plate, sheets, size
from sections_shadow import hood

help_ = importlib.import_module('sketch-project_help')
X, Y, Z = help_.X, help_.Y, help_.Z
PICK = '''
module fallen(o, u, a) { linear_extrude(1) projection() into(o, u, a) children(); }
'''
# A surface body as a thin skin: a wall of one curve along z, its curve drawn by points
WALLS = '''
function spin(r, at, a) = [at[0] + r * cos(a), at[1] + r * sin(a)];
'''


def dark(p):
    """The pieces of the plane between all lines that a ray of light through a point of them finds dark."""
    from OCP.BRepAlgoAPI import BRepAlgoAPI_Splitter
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
    from OCP.IntCurvesFace import IntCurvesFace_ShapeIntersector
    from OCP.TopAbs import TopAbs_FACE
    from OCP.TopTools import TopTools_ListOfShape
    from OCP.gp import gp_Dir, gp_Lin, gp_Pln, gp_Pnt
    from sections_shadow import FAR, inside
    import numpy as np
    way, eye = help_.look(p)
    at, x, y, z = help_.axes(p)
    shapes, edges = [], []
    for rows in p.parts if isinstance(p.parts[0][0], list) else [p.parts]:
        whole = help_.open_body(rows) if p.open else help_.body(rows)
        round_ = help_.lines(help_.outlines(whole, way if eye is None else -z, eye))
        if p.faces:
            from importlib import import_module
            faces = help_.chosen(whole, p.faces)
            on = import_module('sketch-project_body').on
            shapes += faces
            edges += help_.rims(faces) + [e for e in round_ if on(occt.compound(faces), e)]
        else:
            shapes.append(whole)
            edges += (help_.lines(whole) if p.open else help_.real(whole)) + round_
    tools, sheet = TopTools_ListOfShape(), TopTools_ListOfShape()
    for e in edges:
        for own in help_.thrown(e, p):
            for line in help_.lines(help_.flat(own, p.origin, p.up, p.along)):
                tools.Append(line)
    sheet.Append(BRepBuilderAPI_MakeFace(gp_Pln(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1)), -FAR, FAR, -FAR, FAR).Face())
    split = BRepAlgoAPI_Splitter()
    split.SetArguments(sheet)
    split.SetTools(tools)
    split.SetFuzzyValue(1e-5)
    split.Build()
    rays, kept = IntCurvesFace_ShapeIntersector(), []
    rays.Load(occt.compound(shapes), 1e-7)
    for piece in occt.parts(split.Shape(), TopAbs_FACE):
        q = inside(piece)
        q = at + x * q.X() + y * q.Y()
        on = way if eye is None else q - eye
        rays.Perform(gp_Lin(gp_Pnt(*map(float, q)), gp_Dir(*map(float, on))), -1e6, 1e6)
        if rays.NbPnt() > 0:
            kept.append(piece)
    if not kept:
        return occt.compound([])
    whole = kept[0]
    for piece in kept[1:]:
        whole = occt.join(whole, piece)
    return sheets(whole)


def case(name, why, parts, up=Z, along=X, origin=(0, 0, 0), look=None, eye=None, faces=(), open_=False, **more):
    way = eye or look or [-c for c in up]
    given = dict(parts=parts, faces=[list(f) for f in faces], origin=list(origin), up=up, along=along, look=way,
                 from_point=int(eye is not None), open=int(open_))
    if eye:
        more.update(scad=None, no_scad='projection() knows only light of one direction')
    elif look:
        # What falls aslant falls straight after the body was sheared by as much
        more.setdefault('scad', SCAD + PICK + f'''fallen(origin, up, along)
            multmatrix([[1, 0, {-look[0] / look[2]}], [0, 1, {-look[1] / look[2]}], [0, 0, 1]]) made(parts);''')
    else:
        more.setdefault('scad', SCAD + PICK + 'fallen(origin, up, along) made(parts);')
    is_flat = all(abs(row[0]) in (1, 6) for row in parts)
    means = more.pop('means', plate if is_flat else faceted)
    if more['scad']:
        more['scad_is'] = means
    return Case(name, why, given, occt=dark, **more)


# Surface bodies: the height, then the curve; for OpenSCAD the area that they cover, as a sheet of 1 mm
ROOF = [[30, 3, -20, 0, 0, -6, 22, 0, 6, 22, 0, 20, 0, 0]]
CASES = [
    case('block', 'A block from above.', [[1, 40, 30, 20, 0, 0, 0]],
         formula=lambda p: {'area': 1200, 'border': 140, 'centre': [20, 15, 0], 'holes': 0}),
    case('drilled', 'A drilled block: an outline and a hole.',
         [[1, 40, 30, 20, 0, 0, 0], [-2, 6, 6, 30, 20, 15, -5, *Z]],
         formula=lambda p: {'area': 1200 - 36 * pi, 'border': 140 + 12 * pi, 'holes': 1}),
    case('steps', 'Two blocks one over the other: no line between them.',
         [[1, 40, 30, 10, 0, 0, 0], [1, 20, 50, 10, 10, -10, 10]],
         formula=lambda p: {'area': 1200 + 400, 'border': 140 + 40, 'areas': 1}),
    case('two_parts', 'Parts beside each other on a plane that lies far away.',
         [[1, 10, 10, 5, 1500, 0, 0], [1, 10, 10, 9, 1520, 0, 3]], origin=[1500, 0, -800],
         formula=lambda p: {'area': 200, 'areas': 2}),
    case('hexagon', 'A cube along its diagonal.', [[1, 10, 10, 10, 0, 0, 0]], [1, 1, 1], [1, -1, 0],
         formula=lambda p: {'area': 100 * sqrt(3), 'border': 60 * sqrt(2 / 3)}),
    case('ball', 'A ball.', [[3, 10, 4, 5, 6]], formula=lambda p: {'area': 100 * pi, 'border': 20 * pi}),
    case('ball_on_block', 'A ball over the edge of a block.', [[1, 30, 30, 10, 0, 0, 0], [3, 10, 30, 15, 12]],
         formula=lambda p: {'area': 900 + 50 * pi}),
    case('ring', 'A ring from above.', [[4, 20, 5, 0, 0, 0, *Z]],
         formula=lambda p: {'area': 400 * pi, 'border': 80 * pi, 'holes': 1}),
    case('cylinder_aslant', 'A cylinder from aslant.', [[2, 5, 5, 20, 0, 0, 0, *Z]], [3, 0, 4], Y,
         formula=lambda p: {'area': 25 * pi * 0.8 + 200 * 0.6}),
    case('cone_with_tip', 'A cone whose tip stands out of its bottom.', [[2, 8, 0, 12, 0, 0, 0, *Z]], [4, 0, 3], Y, means=size,
         formula=lambda p: {'area': 0.6 * hood(8, 16)}),
    case('vase', 'A body turned from a free curve, from its side.', [[8, 3, 10, 0, 22, 8, 4, 16, 9, 30]], Y, X, means=size),
    case('light_aslant', 'A block in light that falls aslant: a hexagon.', [[1, 20, 10, 12, 0, 0, 3]], look=[1, 2, -4],
         formula=lambda p: {'area': 200 + 20 * 6 + 10 * 3}),
    case('from_point', 'A block in light from a point: as large as its top leaves it.', [[1, 20, 20, 10, -10, -10, 10]],
         eye=[0, 0, 40], formula=lambda p: {'area': 1600, 'border': 160}),
    case('face', 'The top of a step alone.', [[1, 40, 30, 10, 0, 0, 0], [1, 20, 30, 10, 0, 0, 10]], faces=[[10, 15, 20]],
         scad='cube([20, 30, 1]);', formula=lambda p: {'area': 600, 'border': 100}),
    case('faces_two', 'Two sides of a block that share an edge: one outline around both.', [[1, 40, 30, 20, 0, 0, 0]],
         [0, 1, 1], X, faces=[[20, 15, 20], [20, 30, 10]], scad=None, no_scad='it has no faces of a body',
         formula=lambda p: {'area': 40 * 50 / sqrt(2), 'border': 80 + 100 / sqrt(2), 'areas': 1}),
    case('faces_apart', 'The top of a post and the round side of it from aslant.', [[2, 5, 5, 20, 0, 0, 0, *Z]],
         [3, 0, 4], Y, faces=[[0, 0, 20], [0, 0, 10]], scad=SCAD + PICK + 'fallen(origin, up, along) made(parts);',
         formula=lambda p: {'area': 25 * pi * 0.8 + 200 * 0.6}),
    case('face_round_side', 'The round side of a cylinder without its ends, from steeply above: a hole stays open.',
         [[2, 10, 10, 6, 0, 0, 0, *Z]], [1, 0, 4], Y, faces=[[0, 0, 3]], scad=None, no_scad='it has no faces of a body'),
    case('surface_flat_wall', 'An upright wall seen from its front.', [[12, 1, 0, 0, 0, 30, 0, 0]], [0, -1, 0], X, open_=True,
         scad='cube([30, 12, 1]);', formula=lambda p: {'area': 360, 'border': 84}),
    case('surface_bow', 'A wall over a free curve, from above and in front: it covers itself in part.', ROOF, [0, -1, 1], X,
         open_=True, scad=None, no_scad='it has no surfaces without a thickness'),
    case('surface_round', 'Half a tube without ends, from in front: the outline of a rectangle.',
         [[15, 2, 8, 0, 0, 0, *Z, *X, 0, 180]], Y, X, open_=True, scad='translate([-8, -15, 0]) cube([16, 15, 1]);',
         formula=lambda p: {'area': 240, 'border': 62}),
    case('surfaces_two', 'Two walls behind each other that overlap in the view.',
         [[12, 1, 0, 0, 0, 30, 0, 0], [20, 1, 20, 9, 0, 45, 9, 0]], [0, -1, 0], X, open_=True,
         scad='cube([30, 12, 1]); translate([20, 0, 0]) cube([25, 20, 1]);',
         formula=lambda p: {'area': 360 + 500 - 120, 'areas': 1}),
]
