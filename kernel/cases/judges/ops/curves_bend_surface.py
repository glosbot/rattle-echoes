# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""How a surface bends at a place: both main curvatures, their directions, the mean, the Gaussian one and the normal."""
import math

from judge import Case
from occt import Refused

from ops.curves import pnt
from ops.curves_bend import BASIS, FRAME, TURN, flat, knot_lists, place, said, say, xyz

try:
    from OCP.BRepAdaptor import BRepAdaptor_Surface
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
    from OCP.BRepLProp import BRepLProp_SLProps
    from OCP.Geom import (Geom_BSplineSurface, Geom_ConicalSurface, Geom_CylindricalSurface, Geom_Plane,
                          Geom_SphericalSurface, Geom_ToroidalSurface)
    from OCP.GeomLProp import GeomLProp_SLProps
    from OCP.gp import gp_Ax3, gp_Dir
    from OCP.TColgp import TColgp_Array2OfPnt
    from OCP.TColStd import TColStd_Array2OfReal
except ImportError:
    pass        # occt.py says that OpenCascade is missing

# Signs: a curvature is above 0 where the surface bends towards its normal. OpenCascade's normal is Du x Dv, and so is
# ours, also behind the tip of a cone, where both point away from the axis. A direction has none: its outer product is
# told.
# Parameters: u and v as ours. On a cone our v is the height, OpenCascade's the way along the wall.


def spline_surface(p):
    count_u, count_v = len(p.knots_u) - p.degree_u - 1, len(p.knots_v) - p.degree_v - 1
    poles, weights = TColgp_Array2OfPnt(1, count_u, 1, count_v), TColStd_Array2OfReal(1, count_u, 1, count_v)
    for i in range(count_u):
        for j in range(count_v):
            poles.SetValue(i + 1, j + 1, pnt(p.points[i * count_v + j]))
            weights.SetValue(i + 1, j + 1, float(p.weights[i * count_v + j]))
    (ku, mu), (kv, mv) = knot_lists(p.knots_u), knot_lists(p.knots_v)
    if len(set(p.weights)) == 1:
        return Geom_BSplineSurface(poles, ku, kv, mu, mv, p.degree_u, p.degree_v)
    return Geom_BSplineSurface(poles, weights, ku, kv, mu, mv, p.degree_u, p.degree_v)


def surface_of(p):
    """The surface and the parameters of the place on it."""
    if p.what == 'spline':
        return spline_surface(p), p.u, p.v
    at = gp_Ax3(place(p))
    if p.what == 'plane':
        return Geom_Plane(at), p.u, p.v
    if p.what == 'cylinder':
        return Geom_CylindricalSurface(at, float(p.radius)), p.u, p.v
    if p.what == 'cone':
        return Geom_ConicalSurface(at, float(p.angle), float(p.radius)), p.u, p.v / math.cos(p.angle)
    if p.what == 'sphere':
        return Geom_SphericalSurface(at, float(p.radius)), p.u, p.v
    return Geom_ToroidalSurface(at, float(p.major), float(p.minor)), p.u, p.v


def outer(d):
    return [d[0] * d[0], d[1] * d[1], d[2] * d[2], d[0] * d[1], d[1] * d[2], d[2] * d[0]]


def bend(p):
    """With GeomLProp_SLProps; a spline surface as a face with BRepLProp_SLProps."""
    surface, u, v = surface_of(p)
    if p.what == 'spline':
        face = BRepBuilderAPI_MakeFace(surface, 1e-9).Face()
        walk = BRepAdaptor_Surface(face)
        props = BRepLProp_SLProps(walk, float(u), float(v), 2, 1e-9)
    else:
        props = GeomLProp_SLProps(surface, float(u), float(v), 2, 1e-9)
    if not props.IsNormalDefined() or not props.IsCurvatureDefined():
        raise Refused('OpenCascade: no curvature here')
    normal = xyz(props.Normal())
    ends = [(props.MinCurvature(), 1), (props.MaxCurvature(), 0)]
    most, least = gp_Dir(), gp_Dir()
    even = props.IsUmbilic() or abs(ends[1][0] - ends[0][0]) <= 1e-7 * max(abs(ends[0][0]), abs(ends[1][0]))
    if not even:
        props.CurvatureDirections(most, least)
    ends = sorted(ends)
    found = {'point': xyz(props.Value()), 'normal': normal, 'curvatures': [k for k, _ in ends],
             'mean': props.MeanCurvature(), 'gauss': props.GaussianCurvature(), 'even': 1.0 if even else 0.0}
    if not even:
        directions = [outer(xyz((most, least)[which])) for _, which in ends]
        found['least_way'], found['most_way'] = directions
        # The curvature of the cut along the part of `way` that lies in the surface (Euler)
        a, b = (sum(x * y for x, y in zip(p.way, xyz((most, least)[which]))) for _, which in ends)
        found['along'] = (ends[0][0] * a * a + ends[1][0] * b * b) / (a * a + b * b)
    return found


SPOTS = {
    'plane': 'base = origin; function pt(u, v) = X * u + Y * v;',
    'cylinder': 'base = origin; function pt(u, v) = (X * cos(deg(u)) + Y * sin(deg(u))) * radius + Z * v;',
    'cone': '''base = origin; function pt(u, v) = (X * cos(deg(u)) + Y * sin(deg(u)))
    * (radius + v * sin(deg(angle)) / cos(deg(angle))) + Z * v;''',
    'sphere': '''base = origin; function pt(u, v) =
    ((X * cos(deg(u)) + Y * sin(deg(u))) * cos(deg(v)) + Z * sin(deg(v))) * radius;''',
    'torus': '''base = origin; function pt(u, v) =
    (X * cos(deg(u)) + Y * sin(deg(u))) * (major + minor * cos(deg(v))) + Z * (minor * sin(deg(v)));''',
    'spline': BASIS + '''base = points[0];
nu = len(knots_u) - degree_u - 1; nv = len(knots_v) - degree_v - 1;
ku = span(knots_u, degree_u, nu, u); kv = span(knots_v, degree_v, nv, v);
function top(s, t) = add([for (i = [ku - degree_u : ku]) add([for (j = [kv - degree_v : kv])
    (points[i * nv + j] - base) * weights[i * nv + j]
    * B(knots_u, ku, i, degree_u, s) * B(knots_v, kv, j, degree_v, t)])]);
function low(s, t) = add([for (i = [ku - degree_u : ku]) add([for (j = [kv - degree_v : kv])
    weights[i * nv + j] * B(knots_u, ku, i, degree_u, s) * B(knots_v, kv, j, degree_v, t)])]);
function pt(s, t) = top(s, t) / low(s, t);''',
}
# Differences with two step widths, then the two fundamental forms in axes along the u direction and across it.
FORMS = '''
function U1(h) = (pt(u + h, v) - pt(u - h, v)) / (2 * h);
function V1(h) = (pt(u, v + h) - pt(u, v - h)) / (2 * h);
function U2(h) = (pt(u + h, v) - 2 * pt(u, v) + pt(u - h, v)) / (h * h);
function V2(h) = (pt(u, v + h) - 2 * pt(u, v) + pt(u, v - h)) / (h * h);
function UV(h) = (pt(u + h * hu, v + h * hv) - pt(u + h * hu, v - h * hv) - pt(u - h * hu, v + h * hv)
    + pt(u - h * hu, v - h * hv)) / (4 * h * h * hu * hv);
// hu and hv are the lengths of the parameters' units
su = (4 * U1(0.0005 * hu) - U1(0.001 * hu)) / 3; sv = (4 * V1(0.0005 * hv) - V1(0.001 * hv)) / 3;
suu = (4 * U2(0.001 * hu) - U2(0.002 * hu)) / 3; svv = (4 * V2(0.001 * hv) - V2(0.002 * hv)) / 3;
suv = (4 * UV(0.001) - UV(0.002)) / 3;
normal = cross(su, sv) / norm(cross(su, sv));
point = base + pt(u, v);
e1 = su / norm(su); p = sv * e1; e2 = (sv - e1 * p) / norm(sv - e1 * p); q = sv * e2;
// su = |su| e1 and sv = p e1 + q e2: the second form carried over to e1 and e2
A = (suu * normal) / (su * su);
B2 = ((suv * normal) / norm(su) - p * A) / q;
C = ((svv * normal) - 2 * p * q * B2 - p * p * A) / (q * q);
mean = [(A + C) / 2];
half = norm([(A - C) / 2, B2]);
curvatures = [mean[0] - half, mean[0] + half];
gauss = [A * C - B2 * B2];
'''
WAYS = '''turn = atan2(2 * B2, A - C) / 2;
big = e1 * cos(turn) + e2 * sin(turn); small = e2 * cos(turn) - e1 * sin(turn);
function outer(d) = [d[0] * d[0], d[1] * d[1], d[2] * d[2], d[0] * d[1], d[1] * d[2], d[2] * d[0]];
most_way = outer(big); least_way = outer(small);
al = way * e1; ac = way * e2;
along = [(A * al * al + 2 * B2 * al * ac + C * ac * ac) / (al * al + ac * ac)];
'''


def at(name, why, what, u, v, even=False, scales={}, formula=None, way=(1, 2, 3), **given):
    scale = dict(point=100.0, normal=1000.0, curvatures=10000.0, mean=10000.0, gauss=10000.0, along=10000.0,
                 least_way=10000.0, most_way=10000.0)
    scale.update(scales)
    parts = [('point', 3, scale['point']), ('normal', 3, scale['normal']), ('curvatures', 2, scale['curvatures']),
             ('mean', 1, scale['mean']), ('gauss', 1, scale['gauss'])]
    if not even:
        parts += [('least_way', 6, scale['least_way']), ('most_way', 6, scale['most_way']),
                  ('along', 1, scale['along'])]
    given = dict(what=what, u=u, v=v, way=list(way), **given)
    scad = (TURN + (FRAME if what != 'spline' else '') + SPOTS[what] + '\n'
            + ('hu = knots_u[len(knots_u) - 1] > 1000 ? 1e6 : 1; hv = knots_v[len(knots_v) - 1] > 1000 ? 1e6 : 1;\n'
               if what == 'spline' else 'hu = 1; hv = 1;\n') + FORMS + ('' if even else WAYS) + say(parts))
    return Case(name, why, given, occt=bend, scad=scad, scad_is=said(parts), formula=formula)


def net(degree_u, degree_v, knots_u, knots_v, points, weights=None):
    return dict(degree_u=degree_u, degree_v=degree_v, knots_u=knots_u, knots_v=knots_v, points=points,
                weights=weights or [1] * len(points))


def both(low, high):
    """The formula values of two curvatures."""
    return {'curvatures': [low, high], 'mean': (low + high) / 2, 'gauss': low * high}


def torus_formula(p):
    around = math.cos(p.v) / (p.major + p.minor * math.cos(p.v))
    return both(*sorted([-1 / p.minor, -around]))


def cone_formula(p):
    out = p.radius + p.v * math.tan(p.angle)
    return both(*sorted([0, -math.cos(p.angle) / abs(out)]))


TILTED = flat([1, 2, 3], [1, 2, 2], [2, 1, -2])
BEZIER = [0, 0, 0, 1, 1, 1]
LINE = [0, 0, 1, 1]
QUARTER = math.sqrt(0.5)
# A cubic by quadratic sheet with all points at unlike heights
WAVY = [[10 * i, 8 * j, z] for i, row in enumerate([[0, 3, 1], [4, 9, 2], [-2, 1, 6], [3, -4, 0], [1, 2, 5]])
        for j, z in enumerate(row)]
# A quarter of a cylinder of radius 6 along z, as a surface with weights
PIPE = [[6, 0, 0], [6, 0, 10], [6, 6, 0], [6, 6, 10], [0, 6, 0], [0, 6, 10]]

CASES = [
    at('plane_tilted', 'A plane bends nowhere.', 'plane', 3.0, -4.0, even=True,
       formula=lambda p: both(0, 0), **TILTED),
    at('cylinder', 'Curvature -1/r around and 0 along the axis.', 'cylinder', 0.7, 4.0, radius=5,
       formula=lambda p: both(-0.2, 0), **flat()),
    at('cylinder_tilted', 'Tilted, with the cut along a slanting direction.', 'cylinder', 4.2, -3.0, radius=0.25,
       way=(3, -1, 2), scales=dict(curvatures=1000.0, mean=1000.0, gauss=1000.0, along=1000.0),
       formula=lambda p: both(-4, 0), **TILTED),
    at('cylinder_of_100_km', 'A wall of 100 km radius: nearly flat, but still a cylinder.', 'cylinder', 0.7, 4.0,
       radius=1e8, scales=dict(point=0.0001), formula=lambda p: both(-1e-8, 0), **flat()),
    at('cone_wall', 'The curvature across a cone is cos(angle) / distance from the axis.', 'cone', 1.1, 3.0, radius=4,
       angle=0.5, formula=cone_formula, **TILTED),
    at('cone_narrowing', 'A cone that narrows upwards.', 'cone', -2.0, 1.0, radius=4, angle=-0.9, formula=cone_formula,
       **flat()),
    at('cone_behind_its_tip', 'Behind the tip our normal still points away from the axis.', 'cone', 0.4, -20.0,
       radius=4, angle=0.5, formula=cone_formula, **flat()),
    at('sphere', 'All directions of a ball bend the same: -1/r.', 'sphere', 0.5, 0.4, even=True, radius=8,
       formula=lambda p: both(-0.125, -0.125), **TILTED),
    at('sphere_near_the_pole', 'A thousandth of a radian from the pole.', 'sphere', 2.0, math.pi / 2 - 1e-3, even=True,
       radius=3, formula=lambda p: both(-1 / 3, -1 / 3), **flat()),
    at('torus_outside', 'Outside of the ring both curvatures are below 0.', 'torus', 0.9, 0.3, major=10, minor=3,
       formula=torus_formula, **TILTED),
    at('torus_inside', 'Inside it bends like a saddle.', 'torus', 2.5, math.pi - 0.2, major=10, minor=3,
       formula=torus_formula, **flat()),
    at('torus_on_top', 'On top the Gaussian curvature is 0.', 'torus', 1.0, math.pi / 2, major=10, minor=3,
       formula=torus_formula, **flat()),
    at('saddle_spline', 'The saddle z = x y / 10 as a spline of degree 1.', 'spline', 0.5, 0.5,
       formula=lambda p: both(-0.1, 0.1),
       **net(1, 1, LINE, LINE, [[-5, -5, 2.5], [-5, 5, -2.5], [5, -5, -2.5], [5, 5, 2.5]])),
    at('wavy_spline', 'A cubic by quadratic spline, between the knots.', 'spline', 0.6, 0.3,
       **net(3, 2, [0, 0, 0, 0, 1, 2, 2, 2, 2], BEZIER, WAVY)),
    at('wavy_spline_with_weights', 'The same with unlike weights.', 'spline', 1.4, 0.8,
       **net(3, 2, [0, 0, 0, 0, 1, 2, 2, 2, 2], BEZIER, WAVY, [1, 2, 1, 0.5, 3, 1, 1, 0.7, 1, 2, 1, 1, 1, 1.5, 1])),
    at('pipe_with_weights', 'A quarter cylinder of radius 6 as a spline with weights.', 'spline', 0.3, 0.6,
       formula=lambda p: both(*sorted([0, -1 / 6])),
       **net(2, 1, BEZIER, LINE, PIPE, [1, 1, QUARTER, QUARTER, 1, 1])),
    at('umbilic_of_a_bowl', 'The bottom of z = (x^2 + y^2) / 10: both curvatures are 1/5.', 'spline', 0.5, 0.5,
       even=True, formula=lambda p: both(0.2, 0.2),
       **net(2, 2, BEZIER, BEZIER, [[x, y, (a + b) / 10] for x, a in ((-5, 25), (0, -25), (5, 25))
                                    for y, b in ((-5, 25), (0, -25), (5, 25))])),
    at('bowl_off_the_middle', 'Away from the bottom of the same bowl the directions are along and across.', 'spline',
       0.8, 0.6, **net(2, 2, BEZIER, BEZIER, [[x, y, (a + b) / 10] for x, a in ((-5, 25), (0, -25), (5, 25))
                                          for y, b in ((-5, 25), (0, -25), (5, 25))])),
    at('long_and_narrow_spline', 'A strip of the bowl whose u runs over 1 and v over 100 million.', 'spline',
       0.8, 0.6e8, scales=dict(point=100.0),
       **net(2, 2, BEZIER, [0, 0, 0, 1e8, 1e8, 1e8], [[x, y, (a + b) / 10] for x, a in ((-5, 25), (0, -25), (5, 25))
                                                     for y, b in ((-5, 25), (0, -25), (5, 25))])),
    Case('tip_of_a_cone', 'The tip has no normal.',
         dict(what='cone', u=1.0, v=0.0, way=[1, 2, 3], radius=0.0, angle=0.6, **flat()), occt=bend,
         no_scad='only OpenCascade can refuse', refused=True),
]
