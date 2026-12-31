# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Shapes and questions that the cases of `analysis_*.py` share. Each shape is named by a word and a list of numbers, and
`tests/judged_analysis.rs` builds the same from them."""
import math

from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Surface
from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeVertex,
                                BRepBuilderAPI_MakeWire)
from OCP.BRepClass3d import BRepClass3d_SolidClassifier
from OCP.BRepExtrema import BRepExtrema_DistShapeShape
from OCP.BRepGProp import BRepGProp_Face
from OCP.BRepTools import BRepTools
from OCP.GeomAPI import GeomAPI_ProjectPointOnSurf
from OCP.Geom import Geom_Ellipse
from OCP.IntCurvesFace import IntCurvesFace_ShapeIntersector
from OCP.TopAbs import TopAbs_FACE, TopAbs_IN
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Ax2, gp_Dir, gp_Lin, gp_Pnt, gp_Vec

from occt import (box, common, compound, cone, cut, cylinder, disc, done, edges, extrude, fillet, join, moved, parts,
                  polygon, revolve, sphere, torus)


def vec(a):
    return [float(x) for x in a]


def add(a, b, k=1.0):
    return [x + k * y for x, y in zip(a, b)]


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def length(a):
    return math.sqrt(dot(a, a))


def unit(a):
    n = length(a)
    return [x / n for x in a]


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def ellipse_face(a, b, z=0.0):
    curve = Geom_Ellipse(gp_Ax2(gp_Pnt(0, 0, z), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0)), a, b)
    wire = BRepBuilderAPI_MakeWire(BRepBuilderAPI_MakeEdge(curve).Edge()).Wire()
    return BRepBuilderAPI_MakeFace(wire, True).Face()


def spheroid(a, c):
    """An ellipse with the half axes a across and c along z, turned around z."""
    curve = Geom_Ellipse(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, -1, 0), gp_Dir(1, 0, 0)), a, c)
    arc = BRepBuilderAPI_MakeEdge(curve, -math.pi / 2, math.pi / 2).Edge()
    line = BRepBuilderAPI_MakeEdge(gp_Pnt(0, 0, c), gp_Pnt(0, 0, -c)).Edge()
    wire = BRepBuilderAPI_MakeWire(arc, line).Wire()
    return revolve(BRepBuilderAPI_MakeFace(wire, True).Face())


def prism_of(points, h):
    return extrude(polygon([(x, y, 0) for x, y in points]), h)


def shape(word, s):
    """The shape of a case."""
    if word == 'box':
        return box(s)
    if word == 'wedge':                         # length, angle in degrees, height
        long, angle, h = s
        return prism_of([(0, 0), (long, 0), (long, long * math.tan(math.radians(angle)))], h)
    if word == 'tube':                          # outer r, inner r, offset of the hole, height
        big, small, off, h = s
        return cut(cylinder(big, h), cylinder(small, h + 2, (off, 0, -1)))
    if word == 'ellipse':                       # half axes, height
        a, b, h = s
        return extrude(ellipse_face(a, b), h)
    if word == 'rod':
        return cylinder(s[0], s[1])
    if word == 'sphere':
        return sphere(s[0])
    if word == 'torus':
        return torus(s[0], s[1])
    if word == 'cone':                          # r at z = 0, r at z = h, h
        return cone(s[0], s[1], s[2])
    if word == 'cubeball':                      # half side of the cube, radius of the hollow in its middle
        half, r = s
        return cut(box((2 * half,) * 3, (-half,) * 3), sphere(r))
    if word == 'slot':                          # width, depth, height, width of the slot, z of its floor
        w, d, h, wide, floor = s
        return cut(box((w, d, h)), box((wide, d + 2, h), ((w - wide) / 2, -1, floor)))
    if word == 'ledge':                         # a table: a top on a leg
        top, leg = box((30, 30, 5), (0, 0, 20)), box((10, 10, 20.5), (10, 10, 0))
        return join(top, leg)
    if word == 'drilled':                       # size of the plate, centre and radius of the hole
        w, d, h, x, y, r = s
        return cut(box((w, d, h)), cylinder(r, h + 2, (x, y, -1)))
    if word == 'step':                          # a step with its upper edge rounded by r, or sharp for r = 0
        r, = s
        body = join(box((40, 30, 10)), box((20, 30, 25)))
        if r == 0:
            return body
        upper = edges(body, lambda x, y, z: abs(x - 20) < 1e-7 and abs(z - 25) < 1e-7)
        return fillet(body, r, upper)
    if word == 'rodfillet':                     # radius and height of a rod, radius of the rounding of its upper rim
        big, h, r = s
        rod = cylinder(big, h)
        return fillet(rod, r, edges(rod, lambda x, y, z: abs(z - h) < 1e-7))
    if word == 'spheroid':
        return spheroid(s[0], s[1])
    if word == 'lshape':                        # an L of the legs a and b, the width t and the height h
        a, b, t, h = s
        return prism_of([(0, 0), (a, 0), (a, t), (t, t), (t, b), (0, b)], h)
    if word == 'taper':                         # a square frustum: side at the bottom, height, lean of the sides in degrees
        side, h, angle = s
        out = h * math.tan(math.radians(angle))
        from OCP.BRepOffsetAPI import BRepOffsetAPI_ThruSections
        maker = BRepOffsetAPI_ThruSections(True, True)
        for z, by in ((0, 0), (h, out)):
            points = [(by, by), (side - by, by), (side - by, side - by), (by, side - by)]
            maker.AddWire(BRepTools.OuterWire_s(polygon([(x, y, z) for x, y in points])))
        return done(maker, 'taper')
    raise ValueError('no shape %s' % word)


def skin(body):
    return compound(parts(body, TopAbs_FACE))


def away(body_skin, p):
    """How far a point is from the faces."""
    search = BRepExtrema_DistShapeShape(BRepBuilderAPI_MakeVertex(gp_Pnt(*vec(p))).Vertex(), body_skin)
    if not search.IsDone():
        raise ValueError('no distance')
    return search.Value()


def is_inside(body, p):
    return BRepClass3d_SolidClassifier(body, gp_Pnt(*vec(p)), 1e-9).State() == TopAbs_IN


def signed(body, body_skin, p):
    d = away(body_skin, p)
    return -d if is_inside(body, p) else d


class Spot:
    """The place of a face at a point, with the normal out of the body."""

    def __init__(self, body, p, way):
        best = None
        for face in parts(body, TopAbs_FACE):
            face = TopoDS.Face_s(face)
            surface = BRep_Tool.Surface_s(face)
            u1, u2, v1, v2 = BRepTools.UVBounds_s(face)
            near = GeomAPI_ProjectPointOnSurf(gp_Pnt(*vec(p)), surface, u1, u2, v1, v2)
            if near.NbPoints() == 0 or near.LowerDistance() > 1e-6:
                continue
            u, v = near.LowerDistanceParameters()
            point, normal = gp_Pnt(), gp_Vec()
            BRepGProp_Face(face).Normal(u, v, point, normal)
            if normal.Magnitude() < 1e-12:
                continue
            n = unit([normal.X(), normal.Y(), normal.Z()])
            score = dot(n, unit(way))
            if best is None or score > best[0]:
                best = (score, face, u, v, [point.X(), point.Y(), point.Z()], n)
        if best is None or best[0] < 0.99:
            raise ValueError('no face at %s looks along %s' % (p, way))
        _, self.face, self.u, self.v, self.point, self.normal = best


def first_hit(body_skin, p, way, beyond=1e-6):
    """How far the first face lies along a ray, or None."""
    search = IntCurvesFace_ShapeIntersector()
    search.Load(body_skin, 1e-10)
    search.Perform(gp_Lin(gp_Pnt(*vec(p)), gp_Dir(*unit(way))), beyond, 1e9)
    if not search.IsDone():
        raise ValueError('the ray was not followed')
    found = [search.WParameter(i) for i in range(1, search.NbPnt() + 1)]
    return min(found) if found else None


def ball(body_skin, p, way, most):
    """The diameter of the largest ball that touches at p and lies along `way` of it, found by halving with distances to the
    faces. `most` is a radius that does not fit."""
    way = unit(way)
    low, high = 0.0, most
    for _ in range(60):
        r = 0.5 * (low + high)
        if away(body_skin, add(p, way, r)) >= r - 1e-9:
            low = r
        else:
            high = r
    return low + high


def is_free(body_skin, p, n, way, radius):
    """Whether a ball with a bar towards `way` can touch at p: the line of its centres stays away from the faces."""
    way, centre = unit(way), add(p, n, radius)
    edge = BRepBuilderAPI_MakeEdge(gp_Pnt(*vec(centre)), gp_Pnt(*vec(add(centre, way, 1e4)))).Edge()
    search = BRepExtrema_DistShapeShape(edge, body_skin)
    if not search.IsDone():
        raise ValueError('no distance')
    return search.Value() >= radius - 1e-4
