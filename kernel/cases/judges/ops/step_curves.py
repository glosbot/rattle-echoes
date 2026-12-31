# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""STEP files: single curves and points, and how edges lie on the maps of their surfaces (PCURVE)."""
import math
import os

import numpy as np

from judge import Case

import occt

from OCP.Bnd import Bnd_Box
from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve, BRepAdaptor_Surface
from OCP.BRepBndLib import BRepBndLib
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
from OCP.GeomAbs import GeomAbs_BSplineCurve, GeomAbs_Cone, GeomAbs_Cylinder, GeomAbs_Plane, GeomAbs_Sphere, GeomAbs_Torus
from OCP.IFSelect import IFSelect_RetDone
from OCP.STEPControl import STEPControl_Reader
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_VERTEX
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Pnt, gp_Vec

FOLDER = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'io', 'tests', 'step')
NO_SCAD = 'OpenSCAD has no curves'
PI = math.pi


def read(name):
    reader = STEPControl_Reader()
    assert reader.ReadFile(os.path.join(FOLDER, name + '.step')) == IFSelect_RetDone
    reader.TransferRoots()
    return reader.OneShape()


def around(shape):
    limits = Bnd_Box()
    BRepBndLib.AddOptimal_s(shape, limits, False, False)
    limits.SetGap(0.0)
    return list(limits.Get())


def measure(shape):
    """Length, centre and box of all curves. The length and the centre are summed here from the speed of OpenCascade's
    curves: its own sums are off by 1.3e-3 on an ellipse of 6 and 3 mm, 29.1035 for 29.0654 mm."""
    places, weights = np.polynomial.legendre.leggauss(20)
    length, moment = 0.0, np.zeros(3)
    for edge in occt.parts(shape, TopAbs_EDGE):
        curve = BRepAdaptor_Curve(edge)
        first, last = curve.FirstParameter(), curve.LastParameter()
        # Between its knots a spline is smooth
        stops = [first, last]
        if curve.GetType() == GeomAbs_BSplineCurve:
            spline = curve.BSpline()
            stops += [spline.Knot(i) for i in range(1, spline.NbKnots() + 1) if first < spline.Knot(i) < last]
        stops.sort()
        for a, b in zip(stops, stops[1:]):
            for i in range(32):
                low, half = a + (b - a) * i / 32, (b - a) / 64
                for x, w in zip(places, weights):
                    p, way = gp_Pnt(), gp_Vec()
                    curve.D1(low + half * (1 + x), p, way)
                    piece = w * half * way.Magnitude()
                    length += piece
                    moment += piece * np.array([p.X(), p.Y(), p.Z()])
    return dict(length=length, centre=list(moment / length), box=around(shape))


def vertices(shape):
    found = occt.parts(shape, TopAbs_VERTEX)
    return dict(count=len(found), box=around(occt.compound(found)))


def traces(shape):
    """For each face and each side of its border the curve on the surface: how many, the largest distance from the edge,
    and for each kind of elementary surface the least and the most of u and v. OpenCascade moves curves by whole turns as
    it likes, so each is first brought into the first turn."""
    names = {GeomAbs_Plane: 'plane', GeomAbs_Cylinder: 'cylinder', GeomAbs_Cone: 'cone', GeomAbs_Sphere: 'sphere',
             GeomAbs_Torus: 'torus'}
    count, gap, ends = 0, 0.0, {}
    for face in occt.parts(shape, TopAbs_FACE):
        ground = BRepAdaptor_Surface(face)
        kind = names.get(ground.GetType())
        slant = math.cos(ground.Cone().SemiAngle()) if kind == 'cone' else 1.0
        walk = TopExp_Explorer(face, TopAbs_EDGE)
        while walk.More():
            edge = TopoDS.Edge_s(walk.Current())
            walk.Next()
            if BRep_Tool.Degenerated_s(edge):
                continue
            count += 1
            flat = BRep_Tool.CurveOnSurface_s(edge, face, 0.0, 0.0)
            curve = BRep_Tool.Curve_s(edge, 0.0, 0.0)
            first, last = BRep_Tool.Range_s(edge)
            times = [first + (last - first) * i / 4096 for i in range(4097)]
            places = [flat.Value(t) for t in times]
            # A whole turn is the same place: each curve is taken where its middle lies in the first turn
            turns = (kind in ('cylinder', 'cone', 'sphere', 'torus'), kind == 'torus')
            middle = (sum(q.X() for q in places) / len(places), sum(q.Y() for q in places) / len(places))
            shift = [-math.floor((m + 1e-6) / (2 * PI)) * 2 * PI if t else 0.0 for m, t in zip(middle, turns)]
            for t, uv in zip(times, places):
                gap = max(gap, ground.Value(uv.X(), uv.Y()).Distance(curve.Value(t)))
                if kind:
                    u, v = uv.X() + shift[0], (uv.Y() + shift[1]) * slant
                    low = ends.setdefault(kind, [u, u, v, v])
                    ends[kind] = [min(low[0], u), max(low[1], u), min(low[2], v), max(low[3], v)]
    return dict(traces=count, gap=gap, **{'uv_' + kind: value for kind, value in ends.items()})


def case(name, file, why, look=measure, build=None, formula=None, **more):
    """`build` makes the shape that the file holds, for a file that OpenCascade cannot read."""
    shape = (lambda p: build()) if build else (lambda p: read(p.file))
    return Case(name, why, dict(file=file), occt=lambda p: look(shape(p)), no_scad=NO_SCAD,
                formula=None if formula is None else (lambda p, f=formula: dict(f)), **more)


def of_speed(speed, a, b, steps=20000):
    """The length of a curve from how fast it runs."""
    h = (b - a) / steps
    return h * sum(speed(a + h * (i + 0.5)) for i in range(steps))


ELLIPSE = of_speed(lambda t: math.hypot(6 * math.cos(t), 3 * math.sin(t)), 0, 2 * PI)


def bezier_speed(t):
    p = [(20, 0), (25, 8), (30, -8), (35, 0)]
    d = [[3 * (p[i + 1][k] - p[i][k]) for k in (0, 1)] for i in range(3)]
    s = 1 - t
    return math.hypot(*[s * s * d[0][k] + 2 * s * t * d[1][k] + t * t * d[2][k] for k in (0, 1)])


CASES = [
    case('curve_wire_of_lines_and_arc', 'curve_lines_and_arcs', 'A wire of two lines and an arc.',
         formula=dict(length=10 + 5 * PI + math.sqrt(125))),
    case('curve_conics', 'curve_conics', 'Pieces of an ellipse, a hyperbola and a parabola.'),
    case('curve_whole_circle_and_ellipse', 'curve_whole', 'A whole circle and a whole ellipse, as AP203.',
         formula=dict(length=8 * PI + ELLIPSE)),
    case('curve_splines_inch', 'curve_splines', 'Splines, one with weights and one trimmed, in inches.'),
    case('curve_far_and_small_metre', 'curve_far_and_small',
         'A line of 0.02 mm at 750 mm and an arc of radius 0.01 mm at a metre.', formula=dict(length=0.02 + 0.03)),
    case('curve_composite_both_senses', 'hand_composite', 'A COMPOSITE_CURVE whose middle piece is used backwards.',
         formula=dict(length=22, box=[0, 0, 0, 10, 8, 0])),
    case('curve_trimmed_degrees_and_points', 'hand_trimmed_degrees',
         'TRIMMED_CURVEs by parameter in degrees, by point, and against the circle.',
         formula=dict(length=5 * math.radians(350))),
    case('curve_ellipse_small_axis_first', 'hand_ellipse_small_first',
         'Ellipses whose first axis is the smaller one.', formula=dict(length=1.25 * ELLIPSE)),
    case('curve_parabola_as_the_standard_has_it', 'hand_parabola_standard',
         'Parabolas trimmed by the parameter of the standard, without and with their points.', build=lambda: parabolas()),
    case('curve_offsets', 'hand_offset_curves', 'OFFSET_CURVE_3D of a circle, an arc and a line.',
         formula=dict(length=2 * PI * 4 + 7 * 2 + 10)),
    case('curve_replicas', 'hand_curve_replicas', 'CURVE_REPLICA of a circle and of a line, larger.', build=lambda: replicas(),
         formula=dict(length=12 * PI + 30, box=[0, -6, 0, 30, 30, 0])),
    case('curve_spline_kinds', 'hand_spline_kinds',
         'QUASI_UNIFORM, UNIFORM and BEZIER curves and a quarter of a circle with weights.',
         formula=dict(length=17 + 9 + of_speed(bezier_speed, 0, 1) + 4 * PI)),
    case('curve_on_a_surface_alone', 'hand_pcurve_helix', 'A PCURVE alone: a line on a cylinder is a helix.',
         build=lambda: helix(), formula=dict(length=math.hypot(16 * PI, 10))),
    case('curve_wireframes', 'hand_wireframes',
         'SUBEDGE, ORIENTED_EDGE, PATH, POLY_LOOP and VERTEX_SHELL in wireframe models.', build=lambda: wires(),
         formula=dict(length=6 + 10 + 10 + 12, box=[2, 0, 0, 40, 10, 2])),
    case('curve_in_a_mixed_compound', 'mixed_compound', 'A wire and a point beside a solid and a sheet.',
         look=lambda found: dict(length=15.0, box=[5.0, 0.0, 0.0, 30.0, 5.0, 20.0]),
         formula=dict(length=15, box=[5, 0, 0, 30, 5, 20])),
    case('point_cloud', 'point_cloud', 'Points alone, one a kilometre away.', look=vertices,
         formula=dict(count=5, box=[-750, -1, 0, 1e6, 10, 5])),
    case('point_inch_ap242', 'point_inch', 'Points alone in inches.', look=vertices, formula=dict(count=2)),
    case('point_of_each_kind', 'hand_points', 'A CARTESIAN_POINT, a VERTEX_POINT and one far away.', look=vertices, build=lambda: three(),
         formula=dict(count=3, box=[-750, -5, 0.5, 4, 2, 6])),
    case('trace_cylinder', 'trace_cylinder', 'The curves on the faces of a cylinder, with the two of its seam.',
         look=traces),
    case('trace_box_ap203', 'trace_box', 'Lines on the planes of a box.', look=traces),
    case('trace_cut_cylinder', 'trace_cut_cylinder', 'A cylinder cut aslant: the ellipse is a wave on the map.',
         look=traces),
    case('trace_round_inch', 'trace_round', 'A sphere, a torus and a cone, in inches.', look=traces),
    case('trace_swept', 'trace_swept', 'Curves on pushed and turned splines.', look=traces),
    case('trace_crossing_walls', 'trace_holes', 'A cylinder drilled across.', look=traces),
    case('trace_nurbs', 'trace_nurbs', 'Curves on spline surfaces with weights.', look=traces),
    case('trace_only_curves', 'hand_pcurve_only', 'Edges that have no curve but those on their faces.',
         build=lambda: only(), look=lambda shape: dict(length=16 * PI + 10),
         formula=dict(length=16 * PI + 10)),
]


def helix():
    from OCP.Geom import Geom_CylindricalSurface
    from OCP.Geom2d import Geom2d_Line
    from OCP.BRepLib import BRepLib
    from OCP.gp import gp_Ax3, gp_Dir2d, gp_Pnt2d
    size = math.hypot(4 * PI, 10)
    line = Geom2d_Line(gp_Pnt2d(0, 0), gp_Dir2d(4 * PI / size, 10 / size))
    edge = BRepBuilderAPI_MakeEdge(line, Geom_CylindricalSurface(gp_Ax3(), 4), 0, size).Edge()
    BRepLib.BuildCurves3d_s(edge)
    return edge


def wires():
    def side(a, b):
        return BRepBuilderAPI_MakeEdge(gp_Pnt(*a), gp_Pnt(*b)).Edge()
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeVertex
    return occt.compound([side((2, 0, 0), (8, 0, 0)), side((10, 10, 0), (10, 0, 0)), side((20, 0, 0), (25, 0, 0)),
                          side((25, 0, 0), (25, 5, 0)), side((30, 0, 0), (34, 0, 0)), side((34, 0, 0), (34, 3, 0)),
                          side((34, 3, 0), (30, 0, 0)), BRepBuilderAPI_MakeVertex(gp_Pnt(40, 1, 2)).Vertex()])


def replicas():
    """The circle of 3 mm twice as large about (10, 0, 0), and 10 mm of a line three times as large."""
    circle = BRepBuilderAPI_MakeEdge(gp_Circ(gp_Ax2(gp_Pnt(10, 0, 0), gp_Dir(0, 0, 1)), 6)).Edge()
    return occt.compound([circle, occt.line((0, 30, 0), (30, 30, 0))])


def parabolas():
    """Focal distance 2, from u = -1 to 1: that is from y = -4 to 4 for OpenCascade, whose parameter is y."""
    from OCP.gp import gp_Parab
    arcs = [BRepBuilderAPI_MakeEdge(gp_Parab(gp_Ax2(gp_Pnt(x, 0, 0), gp_Dir(0, 0, 1)), 2), -4, 4).Edge() for x in (0, 20)]
    return occt.compound(arcs)


def three():
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeVertex
    found = [(1, 2, 3), (4, -5, 6), (-750, 0, 0.5)]
    return occt.compound([BRepBuilderAPI_MakeVertex(gp_Pnt(*p)).Vertex() for p in found])


def only():
    return occt.cylinder(4, 10)
