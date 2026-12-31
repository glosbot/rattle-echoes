# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""How faces bend: the two main curvatures of a face at a point, above 0 where the body is convex."""
import math

from OCP.BRep import BRep_Tool
from OCP.GeomLProp import GeomLProp_SLProps

from judge import Case
from ops.analysis_help import Spot, dot, shape

NO_SCAD = 'OpenSCAD has no exact surfaces and so no curvatures'


def numbers(p):
    body = shape(p.shape, p.size)
    found = {}
    for i, (point, way) in enumerate(zip(p.points, p.ways)):
        spot = Spot(body, point, way)
        props = GeomLProp_SLProps(BRep_Tool.Surface_s(spot.face), spot.u, spot.v, 2, 1e-9)
        if not props.IsCurvatureDefined():
            raise ValueError('no curvature at %s' % point)
        n = props.Normal()
        side = 1.0 if dot([n.X(), n.Y(), n.Z()], spot.normal) > 0 else -1.0
        # OpenCascade counts a bend towards its normal as above 0: the other sign of ours.
        a, b = -side * props.MaxCurvature(), -side * props.MinCurvature()
        found['least%d' % i], found['most%d' % i] = min(a, b), max(a, b)
    return found


def case(name, why, word, size, places, formula=None):
    return Case(name, why, dict(shape=word, size=size, points=[list(map(float, p)) for p, _ in places],
                                ways=[list(map(float, w)) for _, w in places]),
                occt=numbers, no_scad=NO_SCAD, formula=formula)


def around(r, angle, z, cx=0.0, cy=0.0, out=1):
    return ((cx + r * math.cos(angle), cy + r * math.sin(angle), z),
            (out * math.cos(angle), out * math.sin(angle), 0))


def ring(major, minor, phi, around_):
    """A point of a ring surface about z, at the angle phi of its tube from outside."""
    r = major + minor * math.cos(phi)
    point = (r * math.cos(around_), r * math.sin(around_), minor * math.sin(phi))
    way = (math.cos(phi) * math.cos(around_), math.cos(phi) * math.sin(around_), math.sin(phi))
    return point, way


def spheroid_at(a, c, lat, lon):
    point = (a * math.cos(lat) * math.cos(lon), a * math.cos(lat) * math.sin(lon), c * math.sin(lat))
    way = (math.cos(lat) * math.cos(lon) / a, math.cos(lat) * math.sin(lon) / a, math.sin(lat) / c)
    return point, way


CASES = [
    case('plate', 'A flat face bends not at all.', 'box', [10.0, 20.0, 5.0], [((5, 5, 5), (0, 0, 1))],
         formula=lambda p: {'least0': 0.0, 'most0': 0.0}),
    case('rod', 'A round wall bends one way.', 'rod', [4.0, 40.0], [around(4, a, 20) for a in (0.0, 2.0)],
         formula=lambda p: {'most0': 0.25, 'least1': 0.0}),
    case('hole', 'The wall of a hole is hollow: the bend is below 0.', 'drilled', [40.0, 30.0, 10.0, 20.0, 15.0, 5.0],
         [around(5, a, 4, 20, 15, -1) for a in (0.0, 4.0)], formula=lambda p: {'least0': -0.2, 'most0': 0.0}),
    case('cone', 'A cone bends less where it is wider.', 'cone', [10.0, 4.0, 12.0],
         [((10 - z / 2, 0, z), (1, 0, 0.5)) for z in (1.0, 6.0, 11.0)]),
    case('sphere', 'A ball bends alike in all directions, also near its pole.', 'sphere', [7.0],
         [((7, 0, 0), (1, 0, 0)), ((0, 4.2, 5.6), (0, 3, 4))],
         formula=lambda p: {'least0': 1 / 7.0, 'most0': 1 / 7.0}),
    case('ball_in_cube', 'A round hollow bends away from its outside.', 'cubeball', [10.0, 5.0],
         [((5, 0, 0), (-1, 0, 0)), ((0, 3, 4), (0, -3, -4))], formula=lambda p: {'least0': -0.2, 'most0': -0.2}),
    case('ring', 'A ring surface is a dome outside and a saddle inside.', 'torus', [10.0, 3.0],
         [ring(10, 3, phi, 0.7) for phi in (0.0, 0.5, math.pi / 2, 2.5, math.pi)]),
    case('elliptical_rod', 'An elliptical wall bends most at the ends of its long axis.', 'ellipse', [10.0, 4.0, 40.0],
         [((10 * math.cos(t), 4 * math.sin(t), 20), (math.cos(t) / 10, math.sin(t) / 4, 0))
          for t in (0.0, 0.5, 1.2, math.pi / 2)],
         formula=lambda p: {'most0': 0.625}),
    case('spheroid', 'A turned ellipse gives a surface that bends two different ways.', 'spheroid', [8.0, 5.0],
         [spheroid_at(8, 5, lat, lon) for lat, lon in ((0.0, 0.3), (0.5, 1.0), (1.2, 2.0), (-0.9, 4.0))]),
    case('rounded_step', 'A rounding bends as a cylinder with its radius.', 'step', [4.0],
         [((16 + 4 * math.sin(a), 10, 21 + 4 * math.cos(a)), (math.sin(a), 0, math.cos(a))) for a in (0.3, 1.2)],
         formula=lambda p: {'most0': 0.25, 'least0': 0.0}),
    case('rounded_rod', 'A rounded rim of a rod is part of a ring.', 'rodfillet', [8.0, 20.0, 2.0],
         [((6 + 2 * math.cos(a), 0, 18 + 2 * math.sin(a)), (math.cos(a), 0, math.sin(a))) for a in (0.2, 1.1)]),
]
