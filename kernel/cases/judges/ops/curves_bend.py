# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""How a curve bends at a place: curvature, twist, tangent, normal, centre of the bend and all derivatives."""
import math

from judge import Case
from occt import Refused

from ops.curves import pnt

try:
    from OCP.BRepAdaptor import BRepAdaptor_Curve
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
    from OCP.BRepLib import BRepLib
    from OCP.BRepLProp import BRepLProp_CLProps
    from OCP.Geom import (Geom_BSplineCurve, Geom_Circle, Geom_CylindricalSurface, Geom_Ellipse, Geom_Hyperbola,
                          Geom_Line, Geom_Parabola)
    from OCP.Geom2d import Geom2d_Line
    from OCP.GeomLProp import GeomLProp_CLProps
    from OCP.gp import gp_Ax2, gp_Ax3, gp_Dir, gp_Dir2d, gp_Pnt, gp_Pnt2d
    from OCP.TColgp import TColgp_Array1OfPnt
    from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
except ImportError:
    pass        # occt.py says that OpenCascade is missing

# Signs, the same on both sides: the tangent runs with the parameter, the normal points to the centre of the bend, the
# curvature is never below 0, the twist is above 0 for a right-handed helix: (d1 x d2).d3 / |d1 x d2|^2.


def real_array(values, kind=None):
    array = (kind or TColStd_Array1OfReal)(1, len(values))
    for i, v in enumerate(values):
        array.SetValue(i + 1, v)
    return array


def knot_lists(knots):
    """The different knots and how often each counts."""
    unique = sorted(set(knots))
    return real_array([float(k) for k in unique]), real_array([knots.count(k) for k in unique], TColStd_Array1OfInteger)


def spline_curve(p):
    poles = TColgp_Array1OfPnt(1, len(p.points))
    for i, q in enumerate(p.points):
        poles.SetValue(i + 1, pnt(q))
    unique, times = knot_lists(p.knots)
    if len(set(p.weights)) == 1:
        return Geom_BSplineCurve(poles, unique, times, p.degree)
    return Geom_BSplineCurve(poles, real_array([float(w) for w in p.weights]), unique, times, p.degree)


def place(p):
    return gp_Ax2(pnt(p.origin), gp_Dir(*map(float, p.z)), gp_Dir(*map(float, p.x)))


def curve_of(p):
    if p.what == 'line':
        return Geom_Line(pnt(p.origin), gp_Dir(*map(float, p.z)))
    if p.what == 'circle':
        return Geom_Circle(place(p), float(p.radius))
    if p.what == 'ellipse':
        return Geom_Ellipse(place(p), float(p.major), float(p.minor))
    if p.what == 'parabola':
        return Geom_Parabola(place(p), float(p.focal))
    if p.what == 'hyperbola':
        return Geom_Hyperbola(place(p), float(p.major), float(p.minor))
    return spline_curve(p)


def helix_edge(p):
    """A straight line on a cylinder, and how much of its parameter makes one radian."""
    wall = Geom_CylindricalSurface(gp_Ax3(place(p)), float(p.radius))
    step = [-2 * math.pi if p.left else 2 * math.pi, float(p.pitch)]
    long = math.hypot(*step)
    line = Geom2d_Line(gp_Pnt2d(0, 0), gp_Dir2d(*step))
    edge = BRepBuilderAPI_MakeEdge(line, wall, 0.0, long * p.turns).Edge()
    BRepLib.BuildCurves3d_s(edge, 1e-12)
    return edge, long / (2 * math.pi)


def xyz(q):
    return [q.X(), q.Y(), q.Z()]


def cross(a, b):
    return [a[1]*b[2] - a[2]*b[1], a[2]*b[0] - a[0]*b[2], a[0]*b[1] - a[1]*b[0]]


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def bend(p):
    """With GeomLProp_CLProps, for a helix with BRepLProp_CLProps. The twist from the derivatives of OpenCascade."""
    if p.what == 'helix':
        edge, unit = helix_edge(p)
        walk = BRepAdaptor_Curve(edge)
        t = p.t * unit
        props = BRepLProp_CLProps(walk, t, 3, 1e-12)
        derived = [[x * unit ** k for x in xyz(walk.DN(t, k))] for k in range(1, 4)]
    else:
        curve = curve_of(p)
        t, unit = float(p.t), 1.0
        props = GeomLProp_CLProps(curve, t, 3, 1e-12)
        derived = [xyz(curve.DN(t, k)) for k in range(1, max(3, p.order) + 1)]
    if not props.IsTangentDefined() or dot(derived[0], derived[0]) == 0:
        raise Refused('OpenCascade: no tangent here')
    tangent = gp_Dir()
    props.Tangent(tangent)
    curvature = props.Curvature()
    found = {'point': xyz(props.Value()), 'tangent': xyz(tangent), 'curvature': curvature,
             'bent': 1.0 if curvature > 1e-12 else 0.0}
    for k in range(1, p.order + 1):
        found['d%d' % k] = derived[k - 1]
    if curvature > 1e-12:
        normal, centre = gp_Dir(), gp_Pnt()
        props.Normal(normal)
        props.CentreOfCurvature(centre)
        across = cross(derived[0], derived[1])
        found.update(normal=xyz(normal), bend_centre=xyz(centre), radius=1 / curvature,
                     twist=dot(across, derived[2]) / dot(across, across))
    return found


# For OpenSCAD: every number is the y of a cube of 1 mm, times a scale; the cubes stand 3 mm apart along x.
SAY = '''
module say(v) for (i = [0 : len(v) - 1]) translate([3 * i, v[i], 0]) cube(1);
'''


def said(layout):
    """`scad_is` for `say`: a list of (name, how many numbers, scale)."""
    def read(m):
        spots, found, i = m.mesh.starts, {}, 0
        for name, count, scale in layout:
            values = []
            for _ in range(count):
                here = spots[(spots[:, 0] > 3 * i - 0.5) & (spots[:, 0] < 3 * i + 1.5)]
                values.append(float(here[:, 1].min()) / scale)
                i += 1
            found[name] = values
        return found
    return read


def say(layout):
    """The text that draws the numbers: each name of the layout is a list in OpenSCAD."""
    return SAY + 'say(concat(%s, []));' % ', '.join('%s * %r' % (name, scale) for name, _count, scale in layout)


# A spline by the recursion of Cox and de Boor. The span is chosen once, so that differences stay on one polynomial.
BASIS = '''
function span(U, p, n, t) = max([for (i = [p : n - 1]) if (U[i] <= t && U[i] < U[i + 1]) i]);
function B(U, k, i, p, t) = p == 0 ? (i == k ? 1 : 0) :
    (U[i + p] > U[i] ? (t - U[i]) / (U[i + p] - U[i]) * B(U, k, i, p - 1, t) : 0)
    + (U[i + p + 1] > U[i + 1] ? (U[i + p + 1] - t) / (U[i + p + 1] - U[i + 1]) * B(U, k, i + 1, p - 1, t) : 0);
function add(v, i = 0) = i == len(v) - 1 ? v[i] : v[i] + add(v, i + 1);
'''

TURN = 'PI = 3.141592653589793; function deg(a) = a * 180 / PI;\n'
FRAME = '''Z = z / norm(z); X = (x - Z * (x * Z)) / norm(x - Z * (x * Z)); Y = cross(Z, X);
'''
# `pt(t)` is the curve without `base`, so that a curve far away keeps its digits.
CURVES = {
    'line': FRAME + 'base = origin; function pt(t) = Z * t;',
    'circle': FRAME + 'base = origin; function pt(t) = X * (radius * cos(deg(t))) + Y * (radius * sin(deg(t)));',
    'ellipse': FRAME + 'base = origin; function pt(t) = X * (major * cos(deg(t))) + Y * (minor * sin(deg(t)));',
    'parabola': FRAME + 'base = origin; function pt(t) = X * (t * t / 4 / focal) + Y * t;',
    'hyperbola': FRAME + '''function ch(t) = (exp(t) + exp(-t)) / 2; function sh(t) = (exp(t) - exp(-t)) / 2;
base = origin; function pt(t) = X * (major * ch(t)) + Y * (minor * sh(t));''',
    'helix': FRAME + '''base = origin;
function pt(a) = X * (radius * cos(deg(a))) + Y * ((left ? -1 : 1) * radius * sin(deg(a)))
    + Z * (pitch * a / 2 / PI);''',
    'spline': BASIS + '''base = points[0]; n = len(points); k = span(knots, degree, n, t);
function N(i, u) = B(knots, k, i, degree, u) * weights[i];
function pt(u) = add([for (i = [k - degree : k]) (points[i] - base) * N(i, u)])
    / add([for (i = [k - degree : k]) N(i, u)]);''',
}
# Differences with two step widths, the second twice the first: their mean without the square of the step.
DERIVED = '''
function D1(h) = (pt(t + h) - pt(t - h)) / (2 * h);
function D2(h) = (pt(t + h) - 2 * pt(t) + pt(t - h)) / (h * h);
function D3(h) = (pt(t + 2 * h) - 2 * pt(t + h) + 2 * pt(t - h) - pt(t - 2 * h)) / (2 * h * h * h);
d1 = (4 * D1(0.0005) - D1(0.001)) / 3;
d2 = (4 * D2(0.001) - D2(0.002)) / 3;
d3 = (4 * D3(0.004) - D3(0.008)) / 3;
a = cross(d1, d2);
point = base + pt(t);
tangent = d1 / norm(d1);
curvature = [norm(a) / (norm(d1) * norm(d1) * norm(d1))];
'''
BENT = '''normal = cross(a / norm(a), tangent);
bend_centre = point + normal / curvature[0];
twist = [(a * d3) / (a * a)];
'''


def layout(bent, scales):
    scale = dict(point=100.0, tangent=1000.0, curvature=10000.0, normal=1000.0, bend_centre=100.0, twist=10000.0)
    scale.update(scales)
    names = ['point', 'tangent', 'curvature'] + (['normal', 'bend_centre', 'twist'] if bent else [])
    return [(n, 1 if n in ('curvature', 'twist') else 3, scale[n]) for n in names]


def at(name, why, what, t, order=2, bent=True, scales={}, formula=None, **given):
    parts = layout(bent, scales)
    parts += [('d%d' % k, 3, scales.get('d', 10.0)) for k in range(1, min(order, 3) + 1)]
    # Differences of a straight curve are only rounding: no normal and no twist there.
    scad = TURN + CURVES[what] + DERIVED + (BENT if bent else '') + say(parts)
    return Case(name, why, dict(what=what, t=t, order=order, **given), occt=bend, scad=scad, scad_is=said(parts),
                formula=formula)


def flat(origin=(0, 0, 0), z=(0, 0, 1), x=(1, 0, 0)):
    return dict(origin=list(origin), z=list(z), x=list(x))


TILTED = flat([1, 2, 3], [1, 2, 2], [2, 1, -2])


def spline(degree, knots, points, weights=None):
    return dict(degree=degree, knots=knots, points=points, weights=weights or [1] * len(points))


def helix_formula(p):
    c = p.pitch / (2 * math.pi)
    square = p.radius ** 2 + c ** 2
    return {'curvature': p.radius / square, 'twist': (-c if p.left else c) / square}


CUBIC = [[0, 0, 0], [10, 20, 0], [30, 25, 10], [40, 0, 15], [55, -5, 0]]

CASES = [
    at('line_tilted', 'A straight line has no normal and no twist.', 'line', 7.5, bent=False,
       formula=lambda p: {'curvature': 0, 'bent': 0}, **flat([1, -2, 3], [2, 3, 6], [3, -2, 0])),
    at('circle_tilted', 'A circle out of the planes of the axes.', 'circle', 2.3, order=3, radius=7,
       formula=lambda p: {'curvature': 1 / 7, 'twist': 0, 'bend_centre': p.origin}, **TILTED),
    at('tiny_circle_far_away', 'A circle of 0.02 mm, 100 m away: the differences of the places are small.', 'circle',
       -1.1, radius=0.02, scales=dict(curvature=100.0, point=0.01, bend_centre=0.01),
       formula=lambda p: {'curvature': 50, 'bend_centre': p.origin}, **flat([1e5, -2e5, 5e4], [0, 1, 1], [1, 0, 0])),
    at('circle_of_a_kilometre', 'So large that it is nearly straight.', 'circle', 0.4, radius=1e6,
       scales=dict(curvature=1e9, point=0.01, bend_centre=0.01, d=0.01),
       formula=lambda p: {'curvature': 1e-6, 'radius': 1e6, 'bent': 1}, **flat()),
    at('ellipse_at_the_long_end', 'Where an ellipse bends most: major / minor^2.', 'ellipse', 0.0, order=3, major=10,
       minor=4, formula=lambda p: {'curvature': 10 / 16, 'bend_centre': [10 - 16 / 10, 0, 0]}, **flat()),
    at('thin_ellipse_oblique', 'A hundred times as long as wide, between the axes.', 'ellipse', 1.4, order=4, major=100,
       minor=1, scales=dict(bend_centre=1.0), **TILTED),
    at('parabola_vertex', 'At the vertex the radius is twice the focal length.', 'parabola', 0.0, focal=3,
       formula=lambda p: {'curvature': 1 / 6, 'bend_centre': [6, 0, 0]}, **flat()),
    at('parabola_arm', 'Far out on an arm, in a tilted plane.', 'parabola', -17.0, order=3, focal=2.5, **TILTED),
    at('hyperbola_tip', 'At the tip the curvature is major / minor^2.', 'hyperbola', 0.0, major=4, minor=3, order=0,
       formula=lambda p: {'curvature': 4 / 9}, **flat()),
    at('hyperbola_arm', 'On the lower arm, in a tilted plane.', 'hyperbola', -1.3, major=5, minor=2, order=0, **TILTED),
    at('helix_right', 'A right-handed helix: curvature r/(r^2+c^2), twist c/(r^2+c^2).', 'helix', 4.0,
       order=3, radius=5, pitch=12, turns=2, left=False, formula=helix_formula, **flat()),
    at('helix_left_tilted', 'A left-handed one in a tilted place: the twist is below 0.', 'helix', 7.7,
       radius=3, pitch=2, turns=3, left=True, formula=helix_formula, **TILTED),
    at('spline_cubic', 'A cubic spline in space, between its knots.', 'spline', 0.6, order=4,
       **spline(3, [0, 0, 0, 0, 1, 2, 2, 2, 2], CUBIC)),
    at('spline_with_weights', 'Unlike weights: the derivatives of a quotient.', 'spline', 1.3, order=4,
       **spline(3, [0, 0, 0, 0, 1, 2, 2, 2, 2], CUBIC, [1, 0.4, 2.5, 0.8, 1])),
    at('spline_quarter_circle', 'A quarter circle of radius 8 as a spline with weights.', 'spline', 0.3, order=3,
       formula=lambda p: {'curvature': 1 / 8, 'bend_centre': [0, 0, 0], 'twist': 0},
       **spline(2, [0, 0, 0, 1, 1, 1], [[8, 0, 0], [8, 8, 0], [0, 8, 0]], [1, math.sqrt(0.5), 1])),
    at('spline_quintic_derivatives', 'All derivatives up to the sixth of a curve of degree 5: the sixth is 0.',
       'spline', 0.35, order=6, **spline(5, [0] * 6 + [1] * 6, CUBIC + [[60, 10, 5]])),
    at('spline_at_its_end', 'At the last parameter.', 'spline', 2.0, order=2,
       **spline(3, [0, 0, 0, 0, 1, 2, 2, 2, 2], CUBIC)),
    at('point_without_curvature', 'Where an S-shaped spline turns over: curvature 0, no normal.', 'spline', 0.5,
       bent=False, formula=lambda p: {'curvature': 0, 'bent': 0},
       **spline(3, [0, 0, 0, 0, 1, 1, 1, 1], [[0, 0, 0], [10, 10, 0], [20, -10, 0], [30, 0, 0]])),
    at('spline_that_is_straight', 'A cubic with all points on a tilted line, unevenly spaced.', 'spline', 0.3,
       bent=False, formula=lambda p: {'curvature': 0, 'bent': 0},
       **spline(3, [0, 0, 0, 0, 1, 1, 1, 1], [[1, 1, 1], [3, 5, 7], [4, 7, 10], [13, 25, 37]])),
    at('kink_of_a_spline', 'At a knot with a corner: the piece behind it.', 'spline', 1.0, order=2,
       **spline(2, [0, 0, 0, 1, 1, 2, 2, 2], [[0, 0, 0], [5, 8, 0], [10, 0, 0], [12, 6, 3], [20, 4, 0]])),
    Case('stands_still', 'All points are one: there is no direction.',
         dict(what='spline', t=0.5, order=1, **spline(2, [0, 0, 0, 1, 1, 1], [[1, 2, 3]] * 3)), occt=bend,
         no_scad='only OpenCascade can refuse', refused=True),
]
