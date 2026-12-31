# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""OpenCascade as a judge: builds shapes, checks them and measures them.

It is used as a finished program through its Python package. Do not read or copy its source code: this kernel gets its
own licence. What a helper here does not offer is written with the package OCP directly in `ops/NAME.py`.

Lengths are in millimetres and angles in degrees. Every helper returns a new shape or raises `Refused`.
"""
import math

import numpy as np

try:
    from OCP.Bnd import Bnd_Box
    from OCP.BOPAlgo import BOPAlgo_ArgumentAnalyzer, BOPAlgo_OperationAborted
    from OCP.BRep import BRep_Builder, BRep_Tool
    from OCP.BRepAdaptor import BRepAdaptor_Curve, BRepAdaptor_Surface
    from OCP.BRepAlgoAPI import BRepAlgoAPI_Common, BRepAlgoAPI_Cut, BRepAlgoAPI_Fuse
    from OCP.BRepBndLib import BRepBndLib
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon,
                                    BRepBuilderAPI_MakeVertex, BRepBuilderAPI_MakeWire, BRepBuilderAPI_Transform)
    from OCP.BRepCheck import BRepCheck_Analyzer
    from OCP.BRepClass import BRepClass_FaceClassifier
    from OCP.BRepClass3d import BRepClass3d_SolidClassifier
    from OCP.BRepExtrema import BRepExtrema_DistShapeShape
    from OCP.BRepFilletAPI import BRepFilletAPI_MakeChamfer, BRepFilletAPI_MakeFillet
    from OCP.BRepGProp import BRepGProp, BRepGProp_Face
    from OCP.BRepMesh import BRepMesh_IncrementalMesh
    from OCP.BRepPrimAPI import (BRepPrimAPI_MakeBox, BRepPrimAPI_MakeCone, BRepPrimAPI_MakeCylinder,
                                 BRepPrimAPI_MakePrism, BRepPrimAPI_MakeRevol, BRepPrimAPI_MakeSphere,
                                 BRepPrimAPI_MakeTorus)
    from OCP.GeomAbs import (GeomAbs_Cone, GeomAbs_Cylinder, GeomAbs_Line, GeomAbs_Plane, GeomAbs_Sphere,
                             GeomAbs_Torus)
    from OCP.GProp import GProp_GProps
    from OCP.ShapeUpgrade import ShapeUpgrade_UnifySameDomain
    from OCP.Standard import Standard_Failure
    from OCP.TopAbs import (TopAbs_EDGE, TopAbs_FACE, TopAbs_IN, TopAbs_ON, TopAbs_OUT, TopAbs_SHELL, TopAbs_SOLID,
                            TopAbs_VERTEX)
    from OCP.TopExp import TopExp, TopExp_Explorer
    from OCP.TopLoc import TopLoc_Location
    from OCP.TopoDS import TopoDS, TopoDS_Compound
    from OCP.TopTools import TopTools_IndexedDataMapOfShapeListOfShape, TopTools_IndexedMapOfShape
    from OCP.gp import gp_Ax1, gp_Ax2, gp_Circ, gp_Dir, gp_Pnt, gp_Pnt2d, gp_Trsf, gp_Vec
    MISSING = None
except ImportError as error:
    # The cases can still be read, and OpenSCAD can judge alone.
    MISSING = 'OpenCascade is not on this computer (%s)' % error

    class Standard_Failure(Exception):
        """Stands in for the one of OpenCascade."""

SHARP = math.radians(1)     # two faces that meet with a smaller angle pass smoothly into each other
CAST = {} if MISSING else {
        TopAbs_EDGE: TopoDS.Edge_s, TopAbs_FACE: TopoDS.Face_s, TopAbs_SOLID: TopoDS.Solid_s,
        TopAbs_SHELL: TopoDS.Shell_s, TopAbs_VERTEX: TopoDS.Vertex_s}


class Refused(Exception):
    """OpenCascade could not do it, or its answer is not a proper shape."""


def version():
    from importlib.metadata import version as installed
    return installed('cadquery-ocp')


# Shapes

def box(size, at=(0, 0, 0)):
    """From the corner `at` to `at + size`, as `cube(size)` in OpenSCAD."""
    return BRepPrimAPI_MakeBox(gp_Pnt(*map(float, at)), *map(float, size)).Shape()


def frame(origin=(0, 0, 0), up=(0, 0, 1), along=None):
    """A place for a round shape: its axis runs through `origin` in the direction `up`."""
    o, z = gp_Pnt(*map(float, origin)), gp_Dir(*map(float, up))
    return gp_Ax2(o, z) if along is None else gp_Ax2(o, z, gp_Dir(*map(float, along)))


def cylinder(r, h, origin=(0, 0, 0), up=(0, 0, 1)):
    return BRepPrimAPI_MakeCylinder(frame(origin, up), float(r), float(h)).Shape()


def cone(r1, r2, h, origin=(0, 0, 0), up=(0, 0, 1)):
    return BRepPrimAPI_MakeCone(frame(origin, up), float(r1), float(r2), float(h)).Shape()


def sphere(r, origin=(0, 0, 0)):
    return BRepPrimAPI_MakeSphere(frame(origin), float(r)).Shape()


def torus(ring, tube, origin=(0, 0, 0), up=(0, 0, 1)):
    return BRepPrimAPI_MakeTorus(frame(origin, up), float(ring), float(tube)).Shape()


def spot(p):
    """A point from two or three numbers; two lie in the plane z = 0."""
    x, y, z = (*map(float, p), 0.0)[:3]
    return gp_Pnt(x, y, z)


def polygon(points):
    """A flat face with straight sides."""
    maker = BRepBuilderAPI_MakePolygon()
    for p in points:
        maker.Add(spot(p))
    maker.Close()
    return BRepBuilderAPI_MakeFace(maker.Wire(), True).Face()


def disc(r, origin=(0, 0, 0), up=(0, 0, 1)):
    edge = BRepBuilderAPI_MakeEdge(gp_Circ(frame(origin, up), float(r))).Edge()
    return BRepBuilderAPI_MakeFace(BRepBuilderAPI_MakeWire(edge).Wire(), True).Face()


def line(a, b):
    return BRepBuilderAPI_MakeEdge(spot(a), spot(b)).Edge()


def extrude(shape, by):
    """A face becomes a solid, an edge a sheet. `by` is a vector, or a height along z."""
    by = (0, 0, by) if isinstance(by, (int, float)) else by
    return done(BRepPrimAPI_MakePrism(shape, gp_Vec(*map(float, by))), 'extrude')


def revolve(shape, angle=360, origin=(0, 0, 0), axis=(0, 0, 1)):
    turn = gp_Ax1(gp_Pnt(*map(float, origin)), gp_Dir(*map(float, axis)))
    return done(BRepPrimAPI_MakeRevol(shape, turn, math.radians(angle)) if angle < 360 else
                BRepPrimAPI_MakeRevol(shape, turn), 'revolve')


def compound(shapes):
    whole, builder = TopoDS_Compound(), BRep_Builder()
    builder.MakeCompound(whole)
    for s in shapes:
        builder.Add(whole, s)
    return whole


# Placing

def placed(shape, change):
    return BRepBuilderAPI_Transform(shape, change, True).Shape()


def moved(shape, by):
    change = gp_Trsf()
    change.SetTranslation(gp_Vec(*map(float, by)))
    return placed(shape, change)


def turned(shape, angle, axis=(0, 0, 1), origin=(0, 0, 0)):
    change = gp_Trsf()
    change.SetRotation(gp_Ax1(gp_Pnt(*map(float, origin)), gp_Dir(*map(float, axis))), math.radians(angle))
    return placed(shape, change)


def mirrored(shape, normal, origin=(0, 0, 0)):
    change = gp_Trsf()
    change.SetMirror(frame(origin, normal))
    return placed(shape, change)


# Operations

def done(maker, name):
    """The shape of a finished OCP operation; one that failed is `Refused`."""
    try:
        maker.Build()
    except Exception as error:      # OpenCascade reports a failure in many ways, and all of them mean "refused"
        raise Refused('%s: %s' % (name, error)) from None
    if not maker.IsDone() or maker.Shape() is None or maker.Shape().IsNull():
        raise Refused('%s: OpenCascade does not finish' % name)
    return maker.Shape()


def chain(kind, name, first, others):
    for other in others:
        first = done(kind(first, other), name)
    return first


def cut(body, *others):
    return chain(BRepAlgoAPI_Cut, 'cut', body, others)


def join(body, *others):
    return chain(BRepAlgoAPI_Fuse, 'join', body, others)


def common(body, *others):
    return chain(BRepAlgoAPI_Common, 'common', body, others)


def fillet(body, r, chosen):
    maker = BRepFilletAPI_MakeFillet(body)
    for edge in some(chosen):
        maker.Add(float(r), edge)
    return done(maker, 'fillet')


def chamfer(body, width, chosen):
    maker = BRepFilletAPI_MakeChamfer(body)
    for edge in some(chosen):
        maker.Add(float(width), edge)
    return done(maker, 'chamfer')


def some(chosen):
    chosen = list(chosen)
    if not chosen:
        raise ValueError('no edge was chosen')
    return chosen


# Parts of a shape

def parts(shape, kind):
    found = TopTools_IndexedMapOfShape()
    TopExp.MapShapes_s(shape, kind, found)
    return [CAST[kind](found.FindKey(i)) for i in range(1, found.Extent() + 1)]


def edges(shape, where=None):
    """The edges whose middle fulfils `where(x, y, z)`; all of them without it."""
    return [e for e in parts(shape, TopAbs_EDGE) if not BRep_Tool.Degenerated_s(e) and
            (where is None or where(*middle_of_edge(e)))]


def faces(shape, where=None):
    """The faces whose centre of area fulfils `where(x, y, z)`; all of them without it."""
    return [f for f in parts(shape, TopAbs_FACE) if where is None or where(*centre_of(surface_of(f)))]


def solids(shape):
    return parts(shape, TopAbs_SOLID)


def near(a, b=0.0, by=1e-6):
    """For `where`: `lambda x, y, z: near(z, 10)`."""
    return abs(a - b) <= by


def middle_of_edge(edge):
    curve = BRepAdaptor_Curve(edge)
    p = curve.Value((curve.FirstParameter() + curve.LastParameter()) / 2)
    return p.X(), p.Y(), p.Z()


# Measuring

def centre_of(props):
    p = props.CentreOfMass()
    return [p.X(), p.Y(), p.Z()]


def surface_of(shape):
    props = GProp_GProps()
    BRepGProp.SurfaceProperties_s(shape, props, 1e-9, False)
    return props


def length_of(shape):
    props = GProp_GProps()
    BRepGProp.LinearProperties_s(shape, props, False, False)
    return props


def distance(a, b):
    """The smallest distance between two shapes."""
    search = BRepExtrema_DistShapeShape(a, b)
    if not search.IsDone():
        raise Refused('OpenCascade finds no distance')
    return search.Value()


def distances(shape, points):
    """How far points lie from the border of a shape."""
    skin = compound(parts(shape, TopAbs_FACE) or parts(shape, TopAbs_EDGE))
    # On a body of 0.01 mm the search for the nearest point misses by up to half its size, so a small one is measured
    # in a larger copy.
    limits, larger = Bnd_Box(), 1.0
    BRepBndLib.AddOptimal_s(skin, limits, False, False)
    if not limits.IsVoid() and 0 < limits.SquareExtent() < 1:
        larger = 10 / math.sqrt(limits.SquareExtent())
        change = gp_Trsf()
        change.SetScale(gp_Pnt(0, 0, 0), larger)
        skin = placed(skin, change)
    return [distance(BRepBuilderAPI_MakeVertex(gp_Pnt(*(float(x) * larger for x in p))).Vertex(), skin) / larger
            for p in points]


def check(shape, deep=False):
    """Refuses what is not a proper shape. `deep` also looks for faces that cross each other; that takes longer. This search
    gives up at some spline faces: then nobody knows, which is neither a refusal nor a proper shape."""
    if shape is None or shape.IsNull():
        raise Refused('OpenCascade gives no shape')
    if not BRepCheck_Analyzer(shape).IsValid():
        raise Refused('the shape of OpenCascade is not valid')
    if deep:
        search = BOPAlgo_ArgumentAnalyzer()
        search.SetShape1(shape)
        search.SelfInterMode = True
        search.Perform()
        found = {result.GetCheckStatus() for result in search.GetCheckResult()}
        if found - {BOPAlgo_OperationAborted}:
            raise Refused('the shape of OpenCascade crosses itself')
        if found:
            raise ValueError('OpenCascade gives up its search for crossings')
    for solid in solids(shape):
        props = GProp_GProps()
        BRepGProp.VolumeProperties_s(solid, props)
        if props.Mass() <= 0:
            raise Refused('a solid of OpenCascade is inside out')


def merged(shape):
    """The same shape after neighbours on one surface have become one face."""
    work = ShapeUpgrade_UnifySameDomain(shape, True, True, False)
    work.Build()
    return work.Shape()


def one_face(shape):
    """The faces of a merged shape, those together that a person counts as one face.

    Where a round wall is touched by another one along a line, OpenCascade does not merge the two halves on both sides of its
    own seam: the wall would then be cut by that line alone. The seam is no edge, so they are one face all the same. Two
    faces belong together when they are alone at an edge, on one surface, and pass smoothly into each other there."""
    owners = TopTools_IndexedDataMapOfShapeListOfShape()
    TopExp.MapShapesAndUniqueAncestors_s(shape, TopAbs_EDGE, TopAbs_FACE, owners)
    known = parts(shape, TopAbs_FACE)
    group = list(range(len(known)))
    touched = [k for k in range(1, owners.Extent() + 1) if owners.FindFromIndex(k).Extent() > 2]
    if touched:
        beside = {k for i in touched for f in owners.FindFromIndex(i) for k, g in enumerate(known) if g.IsSame(f)}
        for i in range(1, owners.Extent() + 1):
            edge, sides = TopoDS.Edge_s(owners.FindKey(i)), [TopoDS.Face_s(f) for f in owners.FindFromIndex(i)]
            if len(sides) != 2 or BRep_Tool.Degenerated_s(edge):
                continue
            a, b = (next(k for k, f in enumerate(known) if f.IsSame(s)) for s in sides)
            if {a, b} <= beside and same_cylinder(*sides) and is_smooth(edge, sides, 0.5):
                old, new = max(group[a], group[b]), min(group[a], group[b])
                group = [new if g == old else g for g in group]
    return [[f for f, g in zip(known, group) if g == number] for number in sorted(set(group))]


def same_cylinder(one, two):
    """Whether two faces lie on one and the same cylinder."""
    a, b = BRepAdaptor_Surface(one), BRepAdaptor_Surface(two)
    if a.GetType() != GeomAbs_Cylinder or b.GetType() != GeomAbs_Cylinder:
        return False
    a, b = a.Cylinder(), b.Cylinder()
    return abs(a.Radius() - b.Radius()) < 1e-9 and a.Axis().IsCoaxial(b.Axis(), 1e-9, 1e-9)


def is_flat(shape):
    return all(BRepAdaptor_Surface(f).GetType() == GeomAbs_Plane for f in parts(shape, TopAbs_FACE)) and all(
        BRepAdaptor_Curve(e).GetType() == GeomAbs_Line for e in edges(shape))


def normal_at(face, uv):
    """Where a face is at (u, v), and which way out of the body is."""
    p, n = gp_Pnt(), gp_Vec()
    BRepGProp_Face(face).Normal(*uv, p, n)
    size = n.Magnitude()
    return np.array([p.X(), p.Y(), p.Z()]), np.array([n.X(), n.Y(), n.Z()]) / size if size > 1e-12 else None


def sharp_edges(shape):
    """How many edges a person counts, and how long they are together.

    Left out are seams, edges without a length and those where two faces pass smoothly into each other, in the middle and
    beside both ends: ruled faces that are twisted meet smoothly in one place and sharply in another. `is_sharp` in
    `ours.rs` looks at the same places. Pieces of one line between the same two faces count once. The free border of a
    sheet counts as sharp.
    """
    owners = TopTools_IndexedDataMapOfShapeListOfShape()
    TopExp.MapShapesAndUniqueAncestors_s(shape, TopAbs_EDGE, TopAbs_FACE, owners)
    known, found, length = one_face(shape), [], 0.0
    for i in range(1, owners.Extent() + 1):
        edge, sides = TopoDS.Edge_s(owners.FindKey(i)), [TopoDS.Face_s(f) for f in owners.FindFromIndex(i)]
        if BRep_Tool.Degenerated_s(edge) or (len(sides) == 1 and BRep_Tool.IsClosed_s(edge, sides[0])):
            continue
        if len(sides) == 2 and all(is_smooth(edge, sides, share) for share in (0.5, 0.0625, 0.9375)):
            continue
        pair = frozenset(next(k for k, faces in enumerate(known) if any(f.IsSame(s) for f in faces)) for s in sides)
        ends = [v for v in (TopExp.FirstVertex_s(edge), TopExp.LastVertex_s(edge)) if not v.IsNull()]
        found.append((pair, ends))
        length += length_of(edge).Mass()
    return len(found) - joints(found), length


def is_smooth(edge, sides, share):
    a, b = (normal_at(face, middle_on_face(edge, face, share))[1] for face in sides)
    return a is not None and b is not None and math.atan2(np.linalg.norm(np.cross(a, b)), a @ b) < SHARP


def middle_on_face(edge, face, share=0.5):
    """Where on the face the middle of its edge is, or another part of its way."""
    curve = BRepAdaptor_Curve(edge)
    start, end = curve.FirstParameter(), curve.LastParameter()
    p = BRep_Tool.CurveOnSurface_s(edge, face, 0.0, 0.0).Value(start + (end - start) * share)
    return p.X(), p.Y()


def joints(found):
    """At how many corners two pieces of one line meet and nothing else."""
    corners = []
    for number, (_pair, ends) in enumerate(found):
        for v in ends:
            place = next((c for c in corners if c[0].IsSame(v)), None)
            if place is None:
                place = (v, [])
                corners.append(place)
            place[1].append(number)
    links, group = 0, list(range(len(found)))

    def top(i):
        while group[i] != i:
            i = group[i]
        return i
    for _v, at in corners:
        # Along a free border every piece counts: it may turn at the corner.
        if len(at) == 2 and len(found[at[0]][0]) == 2 and found[at[0]][0] == found[at[1]][0]:
            one, two = map(top, at)
            links += one != two
            group[one] = two
    return links


def highest(shape, box):
    """The box, made larger where a curved face goes on beyond it.

    `AddOptimal` looks for the highest place of a face from a few places, and on a face with several tops it can end at a
    lower one: one body got a box of 18.187 mm on one computer and the right 18.198 mm on another. So each side is looked
    for a second time, from the highest places of a grid on all faces, and uphill from there in smaller and smaller steps.
    Three different places of a face are tried: the tip of a lemon is about one place for all u, and no small step from
    there leads to a top that lies beside it on the other side.
    Every place lies on the shape, so the box never gets larger than the shape is."""
    simple = (GeomAbs_Plane, GeomAbs_Cylinder, GeomAbs_Cone, GeomAbs_Sphere, GeomAbs_Torus)
    skins = [s for s in map(BRepAdaptor_Surface, parts(shape, TopAbs_FACE)) if s.GetType() not in simple]
    ranges = [(s.FirstUParameter(), s.LastUParameter(), s.FirstVParameter(), s.LastVParameter()) for s in skins]
    grid = [(i, *(a + (b - a) * k / 12 for a, b, k in ((r[0], r[1], j), (r[2], r[3], l))))
            for i, r in enumerate(ranges) if max(map(abs, r)) < 1e9 for j in range(13) for l in range(13)]
    if not grid:
        return box
    places = np.array([skins[i].Value(u, v).Coord() for i, u, v in grid])

    def there(i, u, v):
        return BRepClass_FaceClassifier(skins[i].Face(), gp_Pnt2d(u, v), 1e-9).State() != TopAbs_OUT

    box = list(box)
    # Of places as close together as those around a tip one is enough
    close = 1e-3 * float((places.max(axis=0) - places.min(axis=0)).max())
    for side in range(6):
        axis, sign = side % 3, 1 if side > 2 else -1
        begun = {}
        for k in np.argsort(-sign * places[:, axis])[:120]:
            i, u, v = grid[k]
            own = begun.get(i, [])
            if len(own) == 3 or (not own and len(begun) == 4) or not there(i, u, v):
                continue
            if any(np.abs(places[k] - places[other]).max() < close for other in own):
                continue
            begun[i] = own + [k]
            low, high = ranges[i][::2], ranges[i][1::2]
            here, step = sign * places[k, axis], 1 / 12
            for _ in range(400):
                if step < 1e-7:
                    break
                near = [(min(max(u + a * step * (high[0] - low[0]), low[0]), high[0]),
                         min(max(v + b * step * (high[1] - low[1]), low[1]), high[1]))
                        for a, b in ((0, -1), (0, 1), (-1, 0), (1, 0), (-1, -1), (-1, 1), (1, -1), (1, 1))]
                # Of equal ones the first, so that the way into a tip keeps its u: the top beside it lies on that side
                value, at = max(((sign * skins[i].Value(*q).Coord()[axis], q) for q in near), key=lambda x: round(x[0], 9))
                # Last digits lead nowhere: in a tip they would lead around it
                if value > here + 1e-9 and there(i, *at):
                    here, (u, v) = value, at
                else:
                    step /= 2
            # Differences of the last digits are left as `AddOptimal` has them.
            if here > sign * box[side] + 1e-6:
                box[side] = float(sign * here)
    return box


def extent(shape):
    """The box around a shape, void when there is nothing.

    For a piece of a ball `AddOptimal` takes the whole range of its angles, so the corner of a ball that planes cut off
    gets a box that is up to a radius too large. Such a face reaches as far as its edges, or as the highest and lowest
    points of the ball where they belong to it."""
    whole = Bnd_Box()
    faces = parts(shape, TopAbs_FACE)
    if not any(BRepAdaptor_Surface(f).GetType() == GeomAbs_Sphere for f in faces):
        BRepBndLib.AddOptimal_s(shape, whole, False, False)
        return whole
    for face in faces:
        skin = BRepAdaptor_Surface(face)
        if skin.GetType() != GeomAbs_Sphere:
            BRepBndLib.AddOptimal_s(face, whole, False, False)
            continue
        for edge in parts(face, TopAbs_EDGE):
            if not BRep_Tool.Degenerated_s(edge):
                BRepBndLib.AddOptimal_s(edge, whole, False, False)
        middle, r = skin.Sphere().Location().Coord(), skin.Sphere().Radius()
        for axis in range(3):
            for sign in (-1, 1):
                top = gp_Pnt(*(m + sign * r * (k == axis) for k, m in enumerate(middle)))
                if distance(BRepBuilderAPI_MakeVertex(top).Vertex(), face) < 1e-7:
                    whole.Add(top)
    whole.SetGap(0.0)
    return whole


def measure(shape):
    """Everything that is compared, as a dictionary; see the README for what the quantities mean."""
    shape = merged(shape)
    bodies, skin = solids(shape), parts(shape, TopAbs_FACE)
    limits = extent(shape)
    if limits.IsVoid():
        return {'kind': 'nothing'}
    limits.SetGap(0.0)
    m = {'box': highest(shape, list(limits.Get()))}
    if not skin:
        props = length_of(shape)
        return {'kind': 'curve', 'length': props.Mass(), 'centre': centre_of(props), **m}
    m['area'] = surface_of(shape).Mass()
    m['edges'], m['sharp'] = sharp_edges(shape)
    m['faces'] = len(one_face(shape))
    if not bodies:
        return {'kind': 'sheet', 'centre': centre_of(surface_of(shape)), **m}
    loose = len(skin) - sum(len(parts(b, TopAbs_FACE)) for b in bodies)
    if loose:
        raise Refused('%d faces of the shape belong to no solid' % loose)
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, props, 1e-9, False, False)
    about = props.MatrixOfInertia()
    m['volume'], m['centre'] = props.Mass(), centre_of(props)
    m['inertia'] = [about.Value(*at) for at in ((1, 1), (2, 2), (3, 3), (1, 2), (2, 3), (3, 1))]
    m['bodies'] = len(bodies)
    m['cavities'] = sum(len(parts(b, TopAbs_SHELL)) - 1 for b in bodies)
    return {'kind': 'solid', **m}


def each_face(shape):
    """Area and centre of every face after merging, largest first."""
    found = [surface_of(compound(faces) if len(faces) > 1 else faces[0]) for faces in one_face(merged(shape))]
    return sorted(([p.Mass(), *centre_of(p)] for p in found), key=lambda f: [-round(f[0], 6), *f[1:]])


def points(shape, count=240, least=8):
    """Points spread over all faces by their area, `least` or more on each, with the normals out of the body."""
    shape = merged(shape)
    skin = parts(shape, TopAbs_FACE)
    whole = surface_of(shape).Mass()
    if len(skin) > 60:
        least = 4
    BRepMesh_IncrementalMesh(shape, max(1e-3, 2e-4 * math.sqrt(whole)), False, 0.2)
    found, solid = [], [BRepClass3d_SolidClassifier(s) for s in solids(shape)]
    for face in skin:
        here = on_face(face, max(least, math.ceil(count * surface_of(face).Mass() / whole)))
        if not here:
            raise Refused('no points on a face of OpenCascade with an area of %g mm2' % surface_of(face).Mass())
        if solid and not looks_out(solid, *here[0]):
            raise Refused('a face of OpenCascade looks into the body')
        found += here
    return found


def looks_out(solids_, p, n):
    def inside(q):
        for s in solids_:
            s.Perform(gp_Pnt(*map(float, q)), 1e-7)
            if s.State() in (TopAbs_IN, TopAbs_ON):
                return True
        return False
    return inside(p - 1e-4 * n) or not inside(p + 1e-4 * n)


def on_face(face, count):
    """Points inside a face, spread evenly: through its triangles in u and v onto the exact surface."""
    net = BRep_Tool.Triangulation_s(face, TopLoc_Location())
    if net is None or not net.HasUVNodes():
        raise Refused('OpenCascade makes no triangles for a face')
    uv = np.array([[net.UVNode(i).X(), net.UVNode(i).Y()] for i in range(1, net.NbNodes() + 1)])
    xyz = np.array([[net.Node(i).X(), net.Node(i).Y(), net.Node(i).Z()] for i in range(1, net.NbNodes() + 1)])
    corners = np.array([net.Triangle(i).Get() for i in range(1, net.NbTriangles() + 1)]) - 1
    a, b, c = xyz[corners[:, 0]], xyz[corners[:, 1]], xyz[corners[:, 2]]
    share = np.cumsum(np.linalg.norm(np.cross(b - a, c - a), axis=1))
    found = []
    for k in range(1, 6 * count):
        if len(found) == count:
            break
        # Three irrational steps spread any number of points evenly.
        x, y, z = ((0.5 + k * step) % 1 for step in (0.8191725134, 0.6710436067, 0.5497004779))
        t = corners[min(np.searchsorted(share, x * share[-1]), len(corners) - 1)]
        y, z = (1 - y, 1 - z) if y + z > 1 else (y, z)
        y, z = 0.02 + 0.94 * y, 0.02 + 0.94 * z
        at = uv[t[0]] * (1 - y - z) + uv[t[1]] * y + uv[t[2]] * z
        if BRepClass_FaceClassifier(face, gp_Pnt2d(*map(float, at)), 1e-7).State() != TopAbs_IN:
            continue
        p, n = normal_at(face, map(float, at))
        if n is not None:
            found.append((p, n))
    return found
