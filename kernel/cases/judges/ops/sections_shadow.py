# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Silhouette: the shadow of a body as a flat area."""
import os
import sys
from math import acos, pi, sqrt

sys.path.insert(0, os.path.dirname(__file__))
import numpy as np
import occt
from judge import Case
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.BRepAlgoAPI import BRepAlgoAPI_Splitter
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
from OCP.IntCurvesFace import IntCurvesFace_ShapeIntersector
from OCP.TopAbs import TopAbs_FACE
from OCP.TopTools import TopTools_ListOfShape
from OCP.gp import gp_Dir, gp_Lin, gp_Pln, gp_Pnt
from sections_parts import SCAD, body, faceted, lines, outlines, plate, real, sheets, size, through, upright

X, Z = [1, 0, 0], [0, 0, 1]
FAR = 1e4


def shadow(p):
    """All edges and all outlines of the body divide the plane; a piece of it is in the shadow when the ray
    through a point of it meets the body."""
    whole, place = body(p.parts), occt.frame(p.origin, p.up, p.along)
    at, x, y, z = (np.array([v.X(), v.Y(), v.Z()]) for v in
                   (place.Location(), place.XDirection(), place.YDirection(), place.Direction()))
    eye = at + z * p.eye if p.eye else None
    tools, sheet = TopTools_ListOfShape(), TopTools_ListOfShape()
    for e in real(whole) + lines(outlines(whole, -z, eye)):
        for thrown in flattened(e, at, x, y, z, eye):
            tools.Append(thrown)
    sheet.Append(BRepBuilderAPI_MakeFace(gp_Pln(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1)), -FAR, FAR, -FAR, FAR).Face())
    split = BRepAlgoAPI_Splitter()
    split.SetArguments(sheet)
    split.SetTools(tools)
    split.SetFuzzyValue(1e-5)
    split.Build()
    rays = IntCurvesFace_ShapeIntersector()
    rays.Load(whole, 1e-7)
    dark = []
    for piece in occt.parts(split.Shape(), TopAbs_FACE):
        point = inside(piece)
        at = place.Location().XYZ() + place.XDirection().XYZ() * point.X() + place.YDirection().XYZ() * point.Y()
        way = place.Direction().XYZ()
        if p.eye:
            way = place.Location().XYZ() + way * p.eye - at
        rays.Perform(gp_Lin(gp_Pnt(at), gp_Dir(way)), -1e6, 1e6)
        if rays.NbPnt() > 0:
            dark.append(piece)
    if not dark:
        return occt.compound([])
    whole = dark[0]
    for piece in dark[1:]:
        whole = occt.join(whole, piece)
    return sheets(whole)


def flattened(e, at, x, y, z, eye, count=240):
    """An edge as it falls onto the plane of the picture: nothing where it is seen from its end."""
    curve = BRepAdaptor_Curve(e)

    def thrown(t):
        q = curve.Value(float(t))
        q = np.array([q.X(), q.Y(), q.Z()]) - at
        q = q if eye is None else q * (1.0 / (1.0 - q @ z / ((eye - at) @ z))) \
            - (eye - at) * (q @ z / ((eye - at) @ z) / (1.0 - q @ z / ((eye - at) @ z)))
        return np.array([q @ x, q @ y, 0.0])
    places = [thrown(t) for t in np.linspace(curve.FirstParameter(), curve.LastParameter(), count + 1)]
    ends = [places[0], places[-1]]
    longest = max(np.linalg.norm(p - q) for p in places for q in ends)
    if longest < 1e-7:
        return []
    far = max(places, key=lambda p: np.linalg.norm(p - ends[0]))
    way = (far - ends[0]) / np.linalg.norm(far - ends[0])
    if max(np.linalg.norm(np.cross(p - ends[0], way)) for p in places) < 1e-7:
        low, high = (f(places, key=lambda p: p @ way) for f in (min, max))
        return [occt.line(low, high)]
    return [through(places)]


def inside(face):
    """A point well within a flat piece."""
    from OCP.BRepTopAdaptor import BRepTopAdaptor_FClass2d
    from OCP.BRepTools import BRepTools
    from OCP.TopAbs import TopAbs_IN
    from OCP.BRep import BRep_Tool
    from OCP.gp import gp_Pnt2d
    a, b, c, d = BRepTools.UVBounds_s(face)
    test, surface = BRepTopAdaptor_FClass2d(face, 1e-7), BRep_Tool.Surface_s(face)
    for n in (7, 23, 101):
        for i in range(1, n):
            for j in range(1, n):
                u, v = a + (b - a) * (i + 0.137) / n, c + (d - c) * (j + 0.219) / n
                if test.Perform(gp_Pnt2d(u, v)) == TopAbs_IN:
                    return surface.Value(u, v)
    raise occt.Refused('no point inside a piece of the shadow')


SHADOW = SCAD + '''linear_extrude(1) projection() into(origin, up, along) made(parts);'''


def cone_cut(height, sine, cosine):
    """The ellipse that a plane cuts out of a round cone, `height` below its tip: with the squares of the sine of its half
    angle and of the cosine by which its axis leans."""
    return pi * height ** 2 * sine * sqrt(1 - sine) / (cosine - sine) ** 1.5


def hood(r, far):
    """A circle, and what lies between it and a point outside of it."""
    return r * r * (pi - acos(r / far)) + r * sqrt(far * far - r * r)


def case(name, why, parts, up, along=None, origin=(0, 0, 0), eye=0, **more):
    if along is None:
        along = [float(x) for x in upright(up)]
    if eye:
        more.update(scad=None, no_scad='projection() knows only light of one direction')
    more.setdefault('scad', SHADOW)
    means = more.pop('means', plate if all(abs(part[0]) in (1, 6) for part in parts) else faceted)
    given = dict(parts=parts, origin=list(origin), up=up, along=along, eye=eye)
    return Case(name, why, given, occt=shadow, scad_is=means, **more)


CASES = [
    case('block', 'A block from above: its bottom.', [[1, 40, 30, 20, 0, 0, 0]], Z, X,
         formula=lambda p: {'area': 1200, 'border': 140, 'centre': [20, 15, 0]}),
    case('cube_along_diagonal', 'A cube along its long diagonal: a regular hexagon.', [[1, 10, 10, 10, 0, 0, 0]],
         [1, 1, 1], [1, -1, 0], formula=lambda p: {'area': 100 * sqrt(3), 'border': 60 * sqrt(2 / 3)}),
    case('drilled_block', 'A block with a bore: the hole stays.',
         [[1, 40, 30, 20, 0, 0, 0], [-2, 6, 6, 30, 20, 15, -5, *Z]], Z, X,
         formula=lambda p: {'area': 1200 - 36 * pi, 'holes': 1}),
    case('drilled_block_aslant', 'The same from aslant: only a lens of the hole is left.',
         [[1, 40, 30, 20, 0, 0, 0], [-2, 6, 6, 30, 20, 15, -5, *Z]], [1, 0, 4], X, means=size),
    case('two_blocks', 'Two blocks one above the other, apart: their shadows are one area.',
         [[1, 20, 20, 5, 0, 0, 0], [1, 20, 20, 5, 10, 12, 20]], Z, X,
         formula=lambda p: {'area': 800 - 80, 'areas': 1}),
    case('two_areas', 'Two blocks side by side: two areas.', [[1, 10, 10, 5, 0, 0, 0], [1, 10, 10, 9, 20, 0, 3]], Z, X,
         formula=lambda p: {'area': 200, 'areas': 2, 'holes': 0}),
    case('ball', 'A ball: a circle.', [[3, 10, 4, 5, 6]], Z, X,
         formula=lambda p: {'area': 100 * pi, 'border': 20 * pi, 'centre': [4, 5, 0]}),
    case('cylinder_aslant', 'A cylinder from aslant: two half ellipses and two lines.', [[2, 5, 5, 20, 0, 0, 0, *Z]],
         [3, 0, 4], [0, 1, 0], formula=lambda p: {'area': 25 * pi * 0.8 + 200 * 0.6}),
    case('cone_aslant', 'A cone whose tip stands out of its bottom.', [[2, 8, 0, 12, 0, 0, 0, *Z]], [4, 0, 3],
         [0, 1, 0], means=size,
         # Seen square to the ellipse of the bottom, a circle and the two lines to a point outside
         formula=lambda p: {'area': 0.6 * hood(8, 12 * 0.8 / 0.6)}),
    case('ring', 'A ring from above: a round area with a round hole.', [[4, 20, 5, 0, 0, 0, *Z]], Z, X,
         formula=lambda p: {'area': pi * (625 - 225), 'border': 80 * pi, 'holes': 1}),
    case('ring_side', 'A ring from its side: no hole is left.', [[4, 20, 5, 0, 0, 0, *Z]], [1, 0, 0], [0, 1, 0],
         formula=lambda p: {'area': 400 + 25 * pi, 'border': 80 + 10 * pi, 'holes': 0}),
    case('ring_aslant', 'A ring from aslant: beside its curve a circle runs as a spline.', [[4, 20, 5, 0, 0, 0, *Z]],
         [2, 0, 5], [0, 1, 0]),
    case('oval_level', 'A cylinder over an ellipse from the side.', [[5, 12, 8, 20, 0, 0, 0]], [0, 1, 0], X,
         formula=lambda p: {'area': 480, 'border': 88}),
    case('vase', 'A body turned from a free curve, from its side.', [[8, 3, 10, 0, 22, 8, 4, 16, 9, 30]], [0, 1, 0], X),
    case('block_from_point', 'A block in the light of a lamp above its middle: its top throws the border.',
         [[1, 20, 16, 10, -10, -8, 0]], Z, X, eye=50,
         formula=lambda p: {'area': 320 * 1.25 ** 2, 'border': 72 * 1.25, 'centre': [0, 0, 0]}),
    case('ball_from_point', 'A ball in the light of a lamp straight above: a larger circle.', [[3, 10, 0, 0, 12]], Z, X,
         eye=38, formula=lambda p: {'area': pi * (38 * 10 / 24) ** 2, 'border': 2 * pi * 38 * 10 / 24}),
    case('ball_from_aside', 'A ball in the light of a lamp that stands aside: an ellipse.', [[3, 6, 10, 0, 8]], Z, X,
         eye=40, formula=lambda p: {'area': cone_cut(40, 36 / 1124, 1024 / 1124), 'areas': 1, 'holes': 0}),
    case('far_away', 'A block ten metres away.', [[1, 40, 30, 20, 10000, -5000, 100]], Z, X, (10000, -5000, 0),
         formula=lambda p: {'area': 1200, 'centre': [20, 15, 0]}),
]
