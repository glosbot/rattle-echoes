# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Borders between faces: the angle at an edge, whether the body is convex there, and how much the bend jumps."""
import math

from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.BRepExtrema import BRepExtrema_DistShapeShape
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeVertex
from OCP.GeomAPI import GeomAPI_ProjectPointOnSurf
from OCP.GeomLProp import GeomLProp_SLProps
from OCP.BRepGProp import BRepGProp_Face
from OCP.BRepTools import BRepTools
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE
from OCP.TopExp import TopExp
from OCP.TopTools import TopTools_IndexedDataMapOfShapeListOfShape
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Pnt, gp_Vec

from judge import Case
from ops.analysis_help import add, cross, dot, is_inside, length, parts, shape, unit

NO_SCAD = 'OpenSCAD has no edges with faces beside them'


def reach(point, what):
    search = BRepExtrema_DistShapeShape(BRepBuilderAPI_MakeVertex(gp_Pnt(*point)).Vertex(), what)
    if not search.IsDone():
        raise ValueError('no distance')
    return search.Value()


def side(face, point, tangent):
    """The normal out of the body, the direction into the face and the bend across the edge there."""
    surface = BRep_Tool.Surface_s(face)
    u1, u2, v1, v2 = BRepTools.UVBounds_s(face)
    near = GeomAPI_ProjectPointOnSurf(gp_Pnt(*point), surface, u1, u2, v1, v2)
    u, v = near.LowerDistanceParameters()
    at, normal = gp_Pnt(), gp_Vec()
    BRepGProp_Face(face).Normal(u, v, at, normal)
    n = unit([normal.X(), normal.Y(), normal.Z()])
    into = unit(cross(n, tangent))
    if reach(add(point, into, 1e-4), face) > 1e-6:
        into = [-x for x in into]
    if reach(add(point, into, 1e-4), face) > 1e-6:
        raise ValueError('no way into the face at %s' % (point,))
    props = GeomLProp_SLProps(surface, u, v, 2, 1e-9)
    su, sv = ([w.X(), w.Y(), w.Z()] for w in (props.D1U(), props.D1V()))
    across = unit(cross(n, tangent))
    g = [dot(su, su), dot(su, sv), dot(sv, sv)]
    det = g[0] * g[2] - g[1] ** 2
    a = (dot(across, su) * g[2] - dot(across, sv) * g[1]) / det
    b = (dot(across, sv) * g[0] - dot(across, su) * g[1]) / det
    uu, uv, vv = ([w.X(), w.Y(), w.Z()] for w in (props.D2U(), props.DUV(), props.D2V()))
    second = a * a * dot(uu, n) + 2 * a * b * dot(uv, n) + b * b * dot(vv, n)
    long = length(add([a * x for x in su], sv, b))
    return n, into, -second / long ** 2


def numbers(p):
    body = shape(p.shape, p.size)
    ancestors = TopTools_IndexedDataMapOfShapeListOfShape()
    TopExp.MapShapesAndAncestors_s(body, TopAbs_EDGE, TopAbs_FACE, ancestors)
    found = {}
    for i, point in enumerate(p.points):
        hit = None
        for k in range(1, ancestors.Size() + 1):
            edge = TopoDS.Edge_s(ancestors.FindKey(k))
            if reach(point, edge) < 1e-7:
                faces = [TopoDS.Face_s(f) for f in ancestors.FindFromIndex(k)]
                if len(faces) == 2 and not faces[0].IsSame(faces[1]):
                    hit = edge, faces
                    break
        if hit is None:
            raise ValueError('no edge between two faces at %s' % (point,))
        edge, faces = hit
        curve = BRepAdaptor_Curve(edge)
        low, high = curve.FirstParameter(), curve.LastParameter()
        from OCP.GeomAPI import GeomAPI_ProjectPointOnCurve
        line = BRep_Tool.Curve_s(edge, low, high)
        t = GeomAPI_ProjectPointOnCurve(gp_Pnt(*point), line, low, high).LowerDistanceParameter()
        at, way = gp_Pnt(), gp_Vec()
        curve.D1(t, at, way)
        tangent = unit([way.X(), way.Y(), way.Z()])
        (n1, into1, k1), (n2, into2, k2) = (side(f, point, tangent) for f in faces)
        kink = math.atan2(length(cross(n1, n2)), dot(n1, n2))
        fold = 0.0
        if kink > 1e-7:
            between = add(point, add(into1, into2), 1e-4)
            fold = kink if is_inside(body, between) else -kink
        found['kink%d' % i] = kink if kink > 1e-7 else 0.0
        found['fold%d' % i] = fold
        found['jump%d' % i] = abs(k1 - k2)
    return found


def case(name, why, word, size, points, formula=None):
    return Case(name, why, dict(shape=word, size=size, points=[list(map(float, p)) for p in points]),
                occt=numbers, no_scad=NO_SCAD, formula=formula)


ON_RING = [(8 * math.cos(a), 8 * math.sin(a), 18) for a in (0.4, 3.0)]
ON_TOP = [(6 * math.cos(a), 6 * math.sin(a), 20) for a in (0.4, 3.0)]

CASES = [
    case('cube', 'The edges of a block are right angles.', 'box', [10.0, 20.0, 30.0], [(10, 20, 10), (10, 7, 30)],
         formula=lambda p: {'kink0': math.pi / 2, 'fold1': math.pi / 2, 'jump0': 0.0}),
    case('knife', 'A sharp blade: the normals of its faces nearly look away from each other.', 'wedge',
         [20.0, 10.0, 5.0], [(0, 0, 2)], formula=lambda p: {'kink0': math.pi - math.radians(10)}),
    case('cone_rim', 'The rim of the base of a cone.', 'cone', [6.0, 0.0, 8.0],
         [(6 * math.cos(a), 6 * math.sin(a), 0) for a in (0.0, 2.0)],
         formula=lambda p: {'kink0': math.pi / 2 + math.atan(0.75)}),
    case('hole_rim', 'The rim of a hole through a plate is convex.', 'drilled', [40.0, 30.0, 10.0, 20.0, 15.0, 5.0],
         [(25, 15, 10), (20, 20, 0)], formula=lambda p: {'kink0': math.pi / 2, 'jump0': 0.0}),
    case('slot_floor', 'The edges of a floor of a slot are hollow.', 'slot', [40.0, 20.0, 20.0, 10.0, 5.0],
         [(15, 10, 5), (25, 10, 5), (15, 10, 20)],
         formula=lambda p: {'fold0': -math.pi / 2, 'fold2': math.pi / 2}),
    case('leg_of_l', 'The inner and the outer edge of an L.', 'lshape', [40.0, 30.0, 5.0, 20.0],
         [(5, 5, 10), (40, 0, 10)], formula=lambda p: {'fold0': -math.pi / 2, 'fold1': math.pi / 2}),
    case('rounded_step', 'A rounding goes on in one direction with a jump of the bend of 1/4.', 'step', [4.0],
         [(20, 10, 21), (16, 10, 25)], formula=lambda p: {'kink0': 0.0, 'jump0': 0.25, 'jump1': 0.25}),
    case('sharp_step', 'The step before it is rounded.', 'step', [0.0], [(20, 10, 25), (20, 10, 10)],
         formula=lambda p: {'fold0': math.pi / 2, 'fold1': -math.pi / 2}),
    case('rounded_rod', 'The rounded rim of a rod goes on into its wall and top.', 'rodfillet', [8.0, 20.0, 2.0],
         ON_RING + ON_TOP, formula=lambda p: {'kink0': 0.0, 'jump0': 0.5, 'jump3': 0.5}),
    case('elliptical_rim', 'The rim of an elliptical rod.', 'ellipse', [10.0, 4.0, 10.0],
         [(10 * math.cos(t), 4 * math.sin(t), 10) for t in (0.0, 0.8, 2.0)],
         formula=lambda p: {'kink1': math.pi / 2}),
    case('under_a_ledge', 'A hollow edge where a leg meets its top.', 'ledge', [0.0], [(10, 15, 20), (15, 10, 20)],
         formula=lambda p: {'fold0': -math.pi / 2}),
]
