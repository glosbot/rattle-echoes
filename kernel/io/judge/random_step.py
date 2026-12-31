# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Random trials of the STEP reader: bodies that OpenCascade makes and writes in random settings, with what it measures.

    ~/judges/bin/python random_step.py FOLDER FIRST LAST     files of the seeds FIRST to LAST - 1, and FOLDER/trials.txt
    STEP_RANDOM=FOLDER x test io --release --test random_step -- --ignored --nocapture > LOG
    ~/judges/bin/python random_step.py --settle LOG FOLDER    a third opinion where volume or area differ

A seed gives the same body everywhere. `trials.txt` has a line for each file: its name, `solid` or `sheet`, volume and
area in mm (two integrations each: OpenCascade's sums over turned and swept surfaces can be off by a thousandth), the
number of solids and of faces after neighbours on one surface have become one, and what was done. With
`--one SEED FOLDER` it writes one seed and prints the sizes of each face, with a mesh as a third opinion.

OpenCascade is used as a finished program.
"""
import math
import os
import pathlib
import random
import re
import signal
import subprocess
import sys
import traceback

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / 'cases' / 'judges'))

import occt  # noqa: E402

from OCP.BRep import BRep_Builder, BRep_Tool  # noqa: E402
from OCP.BRepAdaptor import BRepAdaptor_Surface  # noqa: E402
from OCP.BRepTools import BRepTools  # noqa: E402
from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire,  # noqa: E402
                                BRepBuilderAPI_NurbsConvert, BRepBuilderAPI_Transform)
from OCP.BRepCheck import BRepCheck_Analyzer  # noqa: E402
from OCP.BRepFilletAPI import BRepFilletAPI_MakeChamfer, BRepFilletAPI_MakeFillet  # noqa: E402
from OCP.BRepGProp import BRepGProp  # noqa: E402
from OCP.BRepLib import BRepLib  # noqa: E402
from OCP.BRepMesh import BRepMesh_IncrementalMesh  # noqa: E402
from OCP.BRepOffsetAPI import (BRepOffsetAPI_MakeOffsetShape, BRepOffsetAPI_MakePipe,  # noqa: E402
                               BRepOffsetAPI_MakePipeShell, BRepOffsetAPI_MakeThickSolid, BRepOffsetAPI_ThruSections)
from OCP.BRepPrimAPI import (BRepPrimAPI_MakeBox, BRepPrimAPI_MakeCone, BRepPrimAPI_MakeCylinder,  # noqa: E402
                             BRepPrimAPI_MakePrism, BRepPrimAPI_MakeRevol, BRepPrimAPI_MakeSphere,
                             BRepPrimAPI_MakeTorus, BRepPrimAPI_MakeWedge)
from OCP.Geom import Geom_CylindricalSurface  # noqa: E402
from OCP.Geom2d import Geom2d_Line  # noqa: E402
from OCP.GeomAPI import GeomAPI_PointsToBSpline, GeomAPI_PointsToBSplineSurface  # noqa: E402
from OCP.GProp import GProp_GProps  # noqa: E402
from OCP.IFSelect import IFSelect_RetDone  # noqa: E402
from OCP.Interface import Interface_Static  # noqa: E402
from OCP.ShapeUpgrade import ShapeUpgrade_ShapeDivideClosed  # noqa: E402
from OCP.STEPControl import STEPControl_AsIs, STEPControl_Controller, STEPControl_Reader, STEPControl_Writer  # noqa: E402
from OCP.TColgp import TColgp_Array1OfPnt, TColgp_Array2OfPnt  # noqa: E402
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_REVERSED, TopAbs_SOLID  # noqa: E402
from OCP.TopExp import TopExp, TopExp_Explorer  # noqa: E402
from OCP.TopoDS import TopoDS  # noqa: E402
from OCP.TopLoc import TopLoc_Location  # noqa: E402
from OCP.TopTools import TopTools_IndexedDataMapOfShapeListOfShape, TopTools_ListOfShape  # noqa: E402
from OCP.gp import gp_Ax1, gp_Ax2, gp_Ax3, gp_Circ, gp_Dir, gp_Dir2d, gp_Elips, gp_Pnt, gp_Pnt2d, gp_Trsf, gp_Vec  # noqa: E402


class Skip(Exception):
    """This seed gives no proper shape."""


def done(maker):
    maker.Build()
    if not maker.IsDone():
        raise Skip('not done')
    return maker.Shape()


def p(x, y, z):
    return gp_Pnt(x, y, z)


def direction(r):
    while True:
        v = [r.uniform(-1, 1) for _ in range(3)]
        size = math.sqrt(sum(x * x for x in v))
        if 0.2 < size < 1:
            return gp_Dir(*v)


def nice(r, low, high):
    """Mostly round numbers, which make faces and edges that lie on each other."""
    return float(r.randint(math.ceil(low), math.floor(high))) if r.random() < 0.6 else r.uniform(low, high)


def place(r, spread=6.0):
    origin = p(*[nice(r, -spread, spread) for _ in range(3)])
    if r.random() < 0.6:
        return gp_Ax2(origin, r.choice([gp_Dir(0, 0, 1), gp_Dir(1, 0, 0), gp_Dir(0, 1, 0), gp_Dir(0, 0, -1)]))
    return gp_Ax2(origin, direction(r))


def part_of_turn(r):
    return None if r.random() < 0.6 else math.radians(r.choice([90, 180, 270, r.uniform(20, 340)]))


def primitive(r):
    kind = r.choice(['box', 'box', 'cylinder', 'cylinder', 'cone', 'sphere', 'torus', 'wedge'])
    at, turn = place(r), part_of_turn(r)
    more = () if turn is None else (turn,)
    if kind == 'box':
        return kind, BRepPrimAPI_MakeBox(at, nice(r, 2, 12), nice(r, 2, 12), nice(r, 2, 12)).Shape()
    if kind == 'cylinder':
        return kind, BRepPrimAPI_MakeCylinder(at, nice(r, 1, 6), nice(r, 2, 14), *more).Shape()
    if kind == 'cone':
        low, high = nice(r, 1, 6), r.choice([0.0, nice(r, 1, 6)])
        if abs(low - high) < 0.1:
            high = low + 1
        return kind, BRepPrimAPI_MakeCone(at, low, high, nice(r, 2, 10), *more).Shape()
    if kind == 'sphere':
        radius = nice(r, 2, 7)
        if r.random() < 0.3:
            low, high = r.uniform(-80, 10), r.uniform(20, 85)
            return kind, BRepPrimAPI_MakeSphere(at, radius, math.radians(low), math.radians(high), *more).Shape()
        return kind, BRepPrimAPI_MakeSphere(at, radius, *more).Shape()
    if kind == 'torus':
        ring = nice(r, 3, 8)
        return kind, BRepPrimAPI_MakeTorus(at, ring, r.uniform(0.5, ring - 0.5), *more).Shape()
    x, y, z = nice(r, 3, 10), nice(r, 3, 10), nice(r, 3, 10)
    return kind, BRepPrimAPI_MakeWedge(at, x, y, z, r.choice([0.0, x / 2, x / 3])).Shape()


def combined(r):
    name, shape = primitive(r)
    for _ in range(r.choice([1, 1, 2, 3])):
        other_name, other = primitive(r)
        op = r.choice([occt.cut, occt.cut, occt.join, occt.common])
        shape = op(shape, other)
        name += '_%s_%s' % (op.__name__, other_name)
        if not occt.solids(shape):
            raise Skip('nothing left')
    return name, shape


def rounded(r):
    name, shape = combined(r) if r.random() < 0.5 else primitive(r)
    edges = occt.edges(shape)
    if not edges:
        raise Skip('no edges')
    flat = r.random() < 0.35
    maker = (BRepFilletAPI_MakeChamfer if flat else BRepFilletAPI_MakeFillet)(shape)
    size = r.uniform(0.2, 1.0)
    for edge in r.sample(edges, min(len(edges), r.choice([1, 2, 4, 12]))):
        maker.Add(size, edge)
    return ('chamfered_' if flat else 'rounded_') + name, done(maker)


def shelled(r):
    name, shape = primitive(r) if r.random() < 0.7 else combined(r)
    open_ = TopTools_ListOfShape()
    faces = occt.parts(shape, TopAbs_FACE)
    open_.Append(r.choice(faces))
    maker = BRepOffsetAPI_MakeThickSolid()
    maker.MakeThickSolidByJoin(shape, open_, -r.uniform(0.3, 0.9), 1e-4)
    return 'shelled_' + name, done(maker)


def offset(r):
    name, shape = primitive(r) if r.random() < 0.6 else combined(r)
    maker = BRepOffsetAPI_MakeOffsetShape()
    maker.PerformByJoin(shape, r.choice([-1, 1]) * r.uniform(0.3, 1.2), 1e-4)
    shape = done(maker)
    if not occt.solids(shape):
        from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeSolid
        from OCP.TopAbs import TopAbs_SHELL
        shells = occt.parts(shape, TopAbs_SHELL)
        if len(shells) != 1:
            raise Skip('no solid')
        shape = BRepBuilderAPI_MakeSolid(shells[0]).Shape()
    return 'offset_' + name, shape


def spline_through(points):
    array = TColgp_Array1OfPnt(1, len(points))
    for i, q in enumerate(points):
        array.SetValue(i + 1, p(*q))
    return GeomAPI_PointsToBSpline(array).Curve()


def face_of(*edges, plane=True):
    wire = BRepBuilderAPI_MakeWire()
    for edge in edges:
        wire.Add(edge)
    if not wire.IsDone():
        raise Skip('open wire')
    return BRepBuilderAPI_MakeFace(wire.Wire(), plane).Face()


def circle_wire(centre, normal, radius):
    edge = BRepBuilderAPI_MakeEdge(gp_Circ(gp_Ax2(centre, normal), radius)).Edge()
    return BRepBuilderAPI_MakeWire(edge).Wire()


def profile(r, centre, normal):
    """A face in the plane through `centre` across `normal`: a circle, an ellipse or a rectangle."""
    axes = gp_Ax2(centre, normal)
    kind = r.choice(['circle', 'ellipse', 'square'])
    if kind == 'circle':
        return face_of(BRepBuilderAPI_MakeEdge(gp_Circ(axes, r.uniform(0.5, 1.8))).Edge())
    if kind == 'ellipse':
        big = r.uniform(1.0, 2.0)
        return face_of(BRepBuilderAPI_MakeEdge(gp_Elips(axes, big, big * r.uniform(0.4, 0.9))).Edge())
    x, y = axes.XDirection(), axes.YDirection()
    a, b = r.uniform(0.6, 1.5), r.uniform(0.6, 1.5)
    corners = [gp_Pnt(centre.XYZ() + x.XYZ() * (i * a) + y.XYZ() * (j * b))
               for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    return face_of(*[BRepBuilderAPI_MakeEdge(corners[i], corners[(i + 1) % 4]).Edge() for i in range(4)])


def swept(r):
    points = [(0, 0, 0)]
    for i in range(1, r.choice([3, 4, 5])):
        points.append((i * 8 + r.uniform(-2, 2), r.uniform(-5, 5), r.uniform(-5, 5)))
    curve = spline_through(points)
    start, way = gp_Pnt(), gp_Vec()
    curve.D1(curve.FirstParameter(), start, way)
    spine = BRepBuilderAPI_MakeWire(BRepBuilderAPI_MakeEdge(curve).Edge()).Wire()
    return 'swept', done(BRepOffsetAPI_MakePipe(spine, profile(r, start, gp_Dir(way))))


def lofted(r):
    solid = r.random() < 0.7
    maker = BRepOffsetAPI_ThruSections(solid, r.random() < 0.3)
    z = 0.0
    for i in range(r.choice([2, 3, 4])):
        centre = p(r.uniform(-2, 2), r.uniform(-2, 2), z)
        if r.random() < 0.6:
            maker.AddWire(circle_wire(centre, gp_Dir(0, 0, 1), r.uniform(1, 5)))
        else:
            a, b = r.uniform(1, 4), r.uniform(1, 4)
            x, y = centre.X(), centre.Y()
            corners = [p(x - a, y - b, z), p(x + a, y - b, z), p(x + a, y + b, z), p(x - a, y + b, z)]
            wire = BRepBuilderAPI_MakeWire()
            for k in range(4):
                wire.Add(BRepBuilderAPI_MakeEdge(corners[k], corners[(k + 1) % 4]).Edge())
            maker.AddWire(wire.Wire())
        z += r.uniform(2, 6)
    return ('lofted' if solid else 'lofted_sheet'), done(maker)


def turned(r):
    """A profile in the plane y = 0 turned around z: it can touch the axis in a side, a corner or not at all."""
    gap = r.choice([0.0, 0.0, r.uniform(0.5, 4)])
    top = nice(r, 4, 12)
    kind = r.choice(['spline', 'arc', 'lines', 'tip', 'slant'])
    if kind == 'spline':
        points = [(gap + r.uniform(2, 6), 0, top * i / 4) for i in range(5)]
        outer = [BRepBuilderAPI_MakeEdge(spline_through(points)).Edge()]
        low, high = points[0], points[-1]
    elif kind == 'arc':
        from OCP.GC import GC_MakeArcOfCircle
        low, high = (gap + 3, 0, 0), (gap + 3, 0, top)
        middle = (gap + 3 + r.uniform(-2, 3), 0, top * r.uniform(0.3, 0.7))
        outer = [BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(p(*low), p(*middle), p(*high)).Value()).Edge()]
    elif kind == 'tip':
        # From the axis to the axis, through one corner
        gap = 0.0
        low, high = (0, 0, 0), (0, 0, top)
        middle = (nice(r, 2, 8), 0, nice(r, 1, 3))
        outer = [BRepBuilderAPI_MakeEdge(p(*low), p(*middle)).Edge(),
                 BRepBuilderAPI_MakeEdge(p(*middle), p(*high)).Edge()]
    else:
        low, high = (gap + nice(r, 2, 7), 0, 0), (gap + (0 if kind == 'slant' and gap == 0 else nice(r, 1, 7)), 0, top)
        outer = [BRepBuilderAPI_MakeEdge(p(*low), p(*high)).Edge()]
    inner_low, inner_high = (gap, 0, low[2]), (gap, 0, high[2])
    edges = list(outer)
    if math.dist(high, inner_high) > 1e-9:
        edges.append(BRepBuilderAPI_MakeEdge(p(*high), p(*inner_high)).Edge())
    edges.append(BRepBuilderAPI_MakeEdge(p(*inner_high), p(*inner_low)).Edge())
    if math.dist(low, inner_low) > 1e-9:
        edges.append(BRepBuilderAPI_MakeEdge(p(*inner_low), p(*low)).Edge())
    face = face_of(*edges)
    axis = gp_Ax1(p(0, 0, 0), gp_Dir(0, 0, 1))
    turn = part_of_turn(r)
    maker = BRepPrimAPI_MakeRevol(face, axis) if turn is None else BRepPrimAPI_MakeRevol(face, axis, turn)
    return 'turned_%s%s' % (kind, '_axis' if gap == 0 else ''), done(maker)


def threaded(r):
    """A circle swept along a helix."""
    radius, pitch, turns = r.uniform(3, 8), r.uniform(2, 4), r.choice([0.75, 1.0, 1.5, 2.25])
    cylinder = Geom_CylindricalSurface(gp_Ax3(), radius)
    size = math.hypot(2 * math.pi, pitch)
    line = Geom2d_Line(gp_Pnt2d(0, 0), gp_Dir2d(2 * math.pi / size, pitch / size))
    edge = BRepBuilderAPI_MakeEdge(line, cylinder, 0, turns * size).Edge()
    BRepLib.BuildCurves3d_s(edge)
    spine = BRepBuilderAPI_MakeWire(edge).Wire()
    way = gp_Dir(0, radius * 2 * math.pi / size, pitch / size)
    maker = BRepOffsetAPI_MakePipeShell(spine)
    maker.SetMode(True)
    maker.Add(circle_wire(p(radius, 0, 0), way, r.uniform(0.4, pitch * 0.4)))
    done(maker)
    if not maker.MakeSolid():
        raise Skip('no solid')
    return 'thread', maker.Shape()


def splines(r):
    """A spline face, or the solid that it sweeps."""
    nu, nv = r.choice([3, 4, 5]), r.choice([3, 4, 5])
    grid = TColgp_Array2OfPnt(1, nu, 1, nv)
    for i in range(nu):
        for j in range(nv):
            grid.SetValue(i + 1, j + 1, p(i * 4, j * 4, r.uniform(-2, 2)))
    surface = GeomAPI_PointsToBSplineSurface(grid).Surface()
    face = BRepBuilderAPI_MakeFace(surface, 1e-7).Face()
    if r.random() < 0.4:
        return 'spline_sheet', face
    shape = done(BRepPrimAPI_MakePrism(face, gp_Vec(r.uniform(-2, 2), r.uniform(-2, 2), nice(r, 3, 9))))
    if r.random() < 0.4:
        name, other = primitive(r)
        other = occt.moved(other, (nu * 2, nv * 2, 3))
        shape = occt.cut(shape, other)
        return 'spline_solid_cut_' + name, shape
    return 'spline_solid', shape


MAKERS = [primitive, combined, combined, combined, rounded, rounded, shelled, offset, swept, lofted, turned, turned,
          turned, threaded, splines]


def moved_about(r, shape):
    """Turned in space and moved up to 5 m away, some mirrored."""
    said = []
    change = gp_Trsf()
    if r.random() < 0.5:
        change.SetRotation(gp_Ax1(p(0, 0, 0), direction(r)), r.uniform(-math.pi, math.pi))
        said.append('turned')
    if r.random() < 0.4:
        shift = gp_Trsf()
        far = r.choice([30.0, 300.0, 5000.0])
        shift.SetTranslation(gp_Vec(*[r.uniform(-far, far) for _ in range(3)]))
        change = shift.Multiplied(change)
        said.append('far%d' % far)
    if r.random() < 0.15:
        mirror = gp_Trsf()
        mirror.SetMirror(gp_Ax2(p(0, 0, 0), direction(r)))
        change = mirror.Multiplied(change)
        said.append('mirrored')
    if not said:
        return said, shape
    return said, BRepBuilderAPI_Transform(shape, change, True).Shape()


def assembly(r, shape):
    """The shape several times, as places of one part."""
    result, builder = occt.compound([]), BRep_Builder()
    for i in range(r.choice([2, 3])):
        change = gp_Trsf()
        change.SetRotation(gp_Ax1(p(0, 0, 0), direction(r)), r.uniform(-1, 1))
        shift = gp_Trsf()
        shift.SetTranslation(gp_Vec(60.0 * i + 60, r.uniform(-5, 5), 0))
        builder.Add(result, shape.Moved(TopLoc_Location(shift.Multiplied(change))))
    builder.Add(result, shape)
    return result


def body(seed):
    """The shape of a seed, whether it is a solid, and what was done."""
    r = random.Random(seed)
    make = r.choice(MAKERS)
    name, shape = make(r)
    check(shape)
    said, shape = moved_about(r, shape)
    said = [name] + said
    solid = bool(occt.solids(shape))
    if solid and r.random() < 0.08:
        faces = occt.parts(shape, TopAbs_FACE)
        if len(faces) > 2:
            from OCP.BRepBuilderAPI import BRepBuilderAPI_Sewing
            work = BRepBuilderAPI_Sewing(1e-6)
            for face in r.sample(faces, len(faces) - 1):
                work.Add(face)
            work.Perform()
            shape, solid = work.SewedShape(), False
            said.append('sheet')
    if r.random() < 0.1:
        shape = assembly(r, shape)
        said.append('assembly')
    if r.random() < 0.12:
        shape = BRepBuilderAPI_NurbsConvert(shape, True).Shape()
        said.append('nurbs')
    if r.random() < 0.12:
        work = ShapeUpgrade_ShapeDivideClosed(shape)
        work.SetNbSplitPoints(r.choice([1, 2]))
        work.Perform()
        shape = work.Result()
        said.append('split')
    check(shape)
    setting = dict(schema=r.choice(['AP203', 'AP214IS', 'AP242DIS']), unit=r.choice(['MM', 'MM', 'INCH', 'M']),
                   mode=r.choice([0, 1]), precision=r.choice([-1, 0, 1]))
    said += ['%s=%s' % item for item in setting.items()]
    return shape, solid, said, setting


def check(shape):
    if shape is None or shape.IsNull() or not BRepCheck_Analyzer(shape).IsValid():
        raise Skip('invalid')
    for solid in occt.solids(shape):
        # A solid that touches itself along an edge is not a body of ours
        owners = TopTools_IndexedDataMapOfShapeListOfShape()
        TopExp.MapShapesAndAncestors_s(solid, TopAbs_EDGE, TopAbs_FACE, owners)
        if any(owners.FindFromIndex(i).Size() > 2 for i in range(1, owners.Extent() + 1)):
            raise Skip('touches itself')
        props = GProp_GProps()
        BRepGProp.VolumeProperties_s(solid, props)
        if props.Mass() <= 0:
            raise Skip('inside out')


def sizes(shape, solid):
    """Volume and area, each by two integrations."""
    def area(*more):
        props = GProp_GProps()
        BRepGProp.SurfaceProperties_s(shape, props, *more)
        return props.Mass()

    def volume(*more):
        props = GProp_GProps()
        BRepGProp.VolumeProperties_s(shape, props, *more)
        return props.Mass()
    areas = [area(), area(1e-9, False)]
    volumes = [volume(), volume(1e-9, False, False)] if solid else [0.0, 0.0]
    return volumes, areas


def write_file(path, shape, setting):
    k = {'MM': 1.0, 'INCH': 25.4, 'M': 1000.0}[setting['unit']]
    if k != 1.0:
        # OpenCascade writes the numbers as they are and declares the unit: they have to be in it
        change = gp_Trsf()
        change.SetScale(p(0, 0, 0), 1 / k)
        shape = BRepBuilderAPI_Transform(shape, change, True).Shape()
    STEPControl_Controller.Init_s()
    Interface_Static.SetCVal_s('write.step.schema', setting['schema'])
    Interface_Static.SetCVal_s('write.step.unit', setting['unit'])
    Interface_Static.SetIVal_s('write.surfacecurve.mode', setting['mode'])
    Interface_Static.SetIVal_s('write.precision.mode', setting['precision'])
    writer = STEPControl_Writer()
    writer.Model(True)
    if writer.Transfer(shape, STEPControl_AsIs) != IFSelect_RetDone or writer.Write(str(path)) != IFSelect_RetDone:
        raise Skip('not written')


def trial(folder, seed):
    shape, solid, said, setting = body(seed)
    volumes, areas = sizes(shape, solid)
    merged = occt.merged(shape)
    path = folder / ('r%05d.step' % seed)
    write_file(path, shape, setting)
    solids = len(occt.solids(shape)) if solid else 0
    # A part that stands several times is in the list of solids once for each place
    return '%s %s %.12g %.12g %.12g %.12g %d %d %s' % (
        path.name, 'solid' if solid else 'sheet', *volumes, *areas, count_solids(shape) if solid else 0,
        count_faces(merged), ' '.join(said))


def count_solids(shape):
    walk, n = TopExp_Explorer(shape, TopAbs_SOLID), 0
    while walk.More():
        n += 1
        walk.Next()
    return n


def count_faces(shape):
    walk, n = TopExp_Explorer(shape, TopAbs_FACE), 0
    while walk.More():
        n += 1
        walk.Next()
    return n


def one(folder, seed):
    print(trial(folder, seed))
    shape = body(seed)[0]
    for i, face in enumerate(occt.parts(occt.merged(shape), TopAbs_FACE)):
        a, b = GProp_GProps(), GProp_GProps()
        BRepGProp.SurfaceProperties_s(face, a)
        BRepGProp.SurfaceProperties_s(face, b, 1e-9, False)
        kind = str(BRepAdaptor_Surface(face).GetType()).split('_')[-1]
        print('face %d %s area %.10g %.10g centre %s' % (i, kind, a.Mass(), b.Mass(),
                                                       ' '.join('%.4f' % x for x in occt.centre_of(a))))


def meshed(shape):
    """Volume and area from triangles, taken to where finer ones lead: a third opinion."""
    found = []
    for deflection in (4e-3, 1e-3, 2.5e-4):
        BRepTools.Clean_s(shape)
        BRepMesh_IncrementalMesh(shape, deflection, False, 0.3)
        volume = area = 0.0
        for face in all_faces(shape):
            where = TopLoc_Location()
            net = BRep_Tool.Triangulation_s(face, where)
            change = where.Transformation()
            points = np.array([net.Node(i).Transformed(change).Coord() for i in range(1, net.NbNodes() + 1)])
            corners = np.array([net.Triangle(i).Get() for i in range(1, net.NbTriangles() + 1)]) - 1
            a, b, c = (points[corners[:, i]] for i in range(3))
            area += np.linalg.norm(np.cross(b - a, c - a), axis=1).sum() / 2
            sign = -1 if face.Orientation() == TopAbs_REVERSED else 1
            volume += sign * np.einsum('ij,ij->', a, np.cross(b, c)) / 6
        found.append(np.array([volume, area]))
    return found[2] + (found[2] - found[1]) / 3


def all_faces(shape):
    walk = TopExp_Explorer(shape, TopAbs_FACE)
    while walk.More():
        yield TopoDS.Face_s(walk.Current())
        walk.Next()


def read_back(path):
    """The shape as OpenCascade reads it from the file: what the file says, where writing it was not exact."""
    reader = STEPControl_Reader()
    assert reader.ReadFile(str(path)) == IFSelect_RetDone
    reader.TransferRoots()
    return reader.OneShape()


def settle(log, folder):
    """For each trial whose volume or area differs: who is right, after a third opinion on the file."""
    for line in open(log):
        found = re.match(r'TRIAL r(\d+)\.step FAIL .*?:: (.*)', line)
        if not found:
            continue
        seed, said = int(found[1]), found[2]
        numbers = {name: float(value) for name, value in re.findall(r'(volume|area) ([-0-9.e]+) and not', said)}
        if not numbers:
            continue
        # In a process of its own: OpenCascade can end it on a shape that is too large for it
        asked = subprocess.run([sys.executable, __file__, '--mesh', str(pathlib.Path(folder) / ('r%05d.step' % seed))], capture_output=True, text=True)
        if asked.returncode:
            print('r%05d OPEN no third opinion' % seed, flush=True)
            continue
        third = dict(zip(('volume', 'area'), map(float, asked.stdout.split()[-2:])))
        off = {name: abs(value - third[name]) / abs(third[name]) for name, value in numbers.items()}
        right = all(x <= 1e-5 for x in off.values())
        print('r%05d %s %s' % (seed, 'ours' if right else 'OPEN',
                               ' '.join('%s third=%.12g off=%.1e' % (n, third[n], off[n]) for n in off)), flush=True)


def main(words):
    if words[0] == '--settle':
        settle(words[1], words[2])
        return
    if words[0] == '--mesh':
        print(*meshed(read_back(words[1])))
        return
    if words[0] == '--one':
        one(pathlib.Path(words[2]), int(words[1]))
        return
    folder, first, last = pathlib.Path(words[0]), int(words[1]), int(words[2])
    folder.mkdir(parents=True, exist_ok=True)
    for seed in range(first, last):
        # Each in a process of its own: OpenCascade can loop without end, or end the process
        child = os.fork()
        if child == 0:
            signal.alarm(60)
            try:
                line = trial(folder, seed)
                with open(folder / 'trials.txt', 'a') as list_:
                    list_.write(line + '\n')
            except (Skip, occt.Refused, occt.Standard_Failure) as error:
                print('seed %d skipped: %s' % (seed, str(error)[:80]), file=sys.stderr)
            except Exception:
                print('seed %d: %s' % (seed, traceback.format_exc()[-300:]), file=sys.stderr)
            sys.stderr.flush()
            os._exit(0)
        status = os.waitpid(child, 0)[1]
        if status:
            print('seed %d skipped: OpenCascade did not come to an end' % seed, file=sys.stderr)


if __name__ == '__main__':
    main(sys.argv[1:])
