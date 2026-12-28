# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""A cubic near many points with few points of its own, and a spline without weights in place of a conic."""
import math

from judge import Case
from occt import Refused
from ops.curves import CHORDS, ax2, bar, bar_length, built, pnt, told

try:
    from OCP.Approx import Approx_Curve3d
    from OCP.Geom import Geom_BSplineCurve, Geom_Circle, Geom_Ellipse, Geom_Hyperbola, Geom_Parabola
    from OCP.GeomAbs import GeomAbs_C2
    from OCP.GeomAdaptor import GeomAdaptor_Curve
    from OCP.GeomAPI import GeomAPI_PointsToBSpline, GeomAPI_ProjectPointOnCurve
    from OCP.TColgp import TColgp_Array1OfPnt
    from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
except ImportError:
    pass        # occt.py says that OpenCascade is missing


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def on(shape, t, o, ex, ey, a, b):
    """The known curve from which the points are taken. `geom/tests/judged_curves_fit.rs` has the same."""
    u, v, w = {'ellipse': lambda: (a * math.cos(t), b * math.sin(t), 0.0),
               'sine': lambda: (t, b * math.sin(a * t), 0.0),
               'helix': lambda: (a * math.cos(t), a * math.sin(t), b * t),
               'line': lambda: (t, 0.0, 0.0)}[shape]()
    ez = cross(ex, ey)
    return [o[i] + ex[i] * u + ey[i] * v + ez[i] * w for i in range(3)]


def cloud(p):
    """The points: evenly in t, and for a line ever farther apart. The noise leaves the plane of ex and ey."""
    ez, found = cross(p.ex, p.ey), []
    for i in range(p.count):
        part = i / (p.count if p.closed else p.count - 1)
        t = p.span[0] + (p.span[1] - p.span[0]) * (part * part if p.shape == 'line' else part)
        q = on(p.shape, t, p.o, p.ex, p.ey, p.a, p.b)
        noise = p.noise * math.sin(i * 77.7)
        found.append([q[k] + ez[k] * noise for k in range(3)])
    return found


def through(points, tol, closed=False, degree=8):
    """OpenCascade's curve near the points; a closed one is given the first point once more at the end."""
    points = points + points[:1] if closed else points

    def make():
        array = TColgp_Array1OfPnt(1, len(points))
        for i, point in enumerate(points):
            array.SetValue(i + 1, pnt(point))
        maker = GeomAPI_PointsToBSpline(array, 3, degree, GeomAbs_C2, float(tol))
        if not maker.IsDone():
            raise Refused('OpenCascade: no curve near the points')
        return maker.Curve()
    return built(make)


def farthest(curve, points):
    """How far the farthest point lies from a curve of OpenCascade."""
    ends = [curve.Value(curve.FirstParameter()), curve.Value(curve.LastParameter())]
    worst = 0.0
    for point in points:
        q = pnt(point)
        foot = GeomAPI_ProjectPointOnCurve(q, curve)
        near = min(q.Distance(e) for e in ends)
        worst = max(worst, min(near, foot.LowerDistance()) if foot.NbPoints() else near)
    return worst


# The known curves once more in OpenSCAD's language, with its degrees.
ON = '''
ez = cross(ex, ey); deg = 180 / PI;
function pt(t) = o + (shape == "ellipse" ? ex * (a * cos(t * deg)) + ey * (b * sin(t * deg))
    : shape == "sine" ? ex * t + ey * (b * sin(a * t * deg))
    : shape == "helix" ? ex * (a * cos(t * deg)) + ey * (a * sin(t * deg)) + ez * (b * t)
    : ex * t);
'''
# OpenSCAD cannot make our curve or OpenCascade's. It says whether the known curve keeps the noisy points within the
# tolerance, so that such a curve exists at all: a cube of 1 mm3 if it does, of 2 mm3 if not.
ATTAINABLE = '''
far = [for (i = [0 : count - 1]) abs(noise * sin(i * 77.7 * 180 / PI))];
cube([max(far) <= tol ? 1 : 2, 1, 1]);
'''


def near(name, why, shape, span, count, tol, o=(0, 0, 0), ex=(1, 0, 0), ey=(0, 1, 0), a=1.0, b=1.0, noise=0.0,
         closed=False, ends=False, size=1, base=None, witness=True, **more):
    given = dict(what='near', shape=shape, o=list(o), ex=list(ex), ey=list(ey), a=a, b=b, span=list(span),
                 count=count, noise=noise, closed=int(closed), ends=int(ends), tol=tol)
    p = type('P', (), given)
    # The number of points that OpenCascade needs for a curve of the same degree, 3, to hold the tolerance
    given['their_poles'] = 0
    try:
        given['their_poles'] = through(cloud(p), tol, closed, 3).NbPoles()
    except Exception:
        pass
    exact = noise == 0 and tol <= 1e-6
    if exact:
        def occt(p):
            return told(through(cloud(p), p.tol, p.closed))
        seen = dict(scad=ON + CHORDS + 'tell(span[0], span[1], %s, %s, n=4000);' % (list(base or (0, 0, 0)), size),
                    scad_is=bar if base is None and size == 1 else bar_length(size))
    else:
        def occt(p):
            return {'inside': float(farthest(through(cloud(p), p.tol, p.closed), cloud(p)) <= p.tol)}
        seen = dict(scad=ATTAINABLE, scad_is=lambda m: {'inside': 2 - m.volume})
        if not witness:
            seen = dict(no_scad='the known curve itself does not pass the noisy points that closely')
    return Case(name, why, given, occt=occt, **seen, **more)


def nothing(name, why, points, tol):
    return Case(name, why, dict(what='refused', points=points, tol=tol),
                occt=lambda p: through([list(x) for x in p.points], p.tol),
                no_scad='only OpenCascade can refuse', refused=True)


# A conic in the place o with the axes ex and ey, from span[0] to span[1], and the same as a spline without weights.

def conic(p):
    place = ax2(p.o, cross(p.ex, p.ey), p.ex)
    return built(lambda: {'ellipse': lambda: Geom_Ellipse(place, p.a, p.b) if p.a != p.b else Geom_Circle(place, p.a),
                          'hyperbola': lambda: Geom_Hyperbola(place, p.a, p.b),
                          'parabola': lambda: Geom_Parabola(place, p.a)}[p.shape]())


def weighted(p):
    """A spline with weights from its knots, each as often as it counts."""
    def make():
        poles = TColgp_Array1OfPnt(1, len(p.points))
        weights = TColStd_Array1OfReal(1, len(p.points))
        for i, (point, w) in enumerate(zip(p.points, p.weights)):
            poles.SetValue(i + 1, pnt(point))
            weights.SetValue(i + 1, float(w))
        values = sorted(set(p.knots))
        knots, times = TColStd_Array1OfReal(1, len(values)), TColStd_Array1OfInteger(1, len(values))
        for i, k in enumerate(values):
            knots.SetValue(i + 1, float(k))
            times.SetValue(i + 1, p.knots.count(k))
        return Geom_BSplineCurve(poles, weights, knots, times, p.degree)
    return built(make)


def plain_occt(p):
    """OpenCascade's curve without weights, told between the two ends, with its points at parts of the parameters."""
    curve = weighted(p) if p.shape in ('spline', 'line') else conic(p)
    start, end = p.span
    low, high = min(start, end), max(start, end)
    plain = built(lambda: Approx_Curve3d(GeomAdaptor_Curve(curve, low, high), p.limit, GeomAbs_C2, 10000, 8))
    if not plain.HasResult():
        raise Refused('OpenCascade: no curve without weights')
    made = plain.Curve()
    found = told(made, start, end) if p.same else told(made)
    found['rational'] = float(made.IsRational())
    if p.same:
        for i in range(5):
            q = made.Value(start + (end - start) * i / 4)
            found['at%d' % i] = [q.X(), q.Y(), q.Z()]
    return found


def exact_at(p, t):
    """The conic at a parameter, by its formula."""
    u, v = {'ellipse': lambda: (p.a * math.cos(t), p.b * math.sin(t)),
            'hyperbola': lambda: (p.a * math.cosh(t), p.b * math.sinh(t)),
            'parabola': lambda: (t * t / (4 * p.a), t)}[p.shape]()
    return [p.o[i] + p.ex[i] * u + p.ey[i] * v for i in range(3)]


CONIC = '''
deg = 180 / PI;
function ch(t) = (exp(t) + exp(-t)) / 2;
function sh(t) = (exp(t) - exp(-t)) / 2;
function pt(t) = o + (shape == "ellipse" ? ex * (a * cos(t * deg)) + ey * (b * sin(t * deg))
    : shape == "hyperbola" ? ex * (a * ch(t)) + ey * (b * sh(t))
    : ex * (t * t / (4 * a)) + ey * t);
'''
# A spline by the recursion of de Boor on the points times their weights.
SPLINE = '''
function span_of(t, i=degree) = i >= len(points) - 1 || t < knots[i + 1] ? i : span_of(t, i + 1);
function boor(t, s, r, row) = r > degree ? row[degree]
    : boor(t, s, r + 1, [for (j = [0 : degree]) j < r ? row[j] :
        let (i = s - degree + j, al = (t - knots[i]) / (knots[i + degree - r + 1] - knots[i]))
        row[j - 1] * (1 - al) + row[j] * al]);
function pt(t) = let (s = span_of(t),
    h = boor(t, s, 1, [for (j = [s - degree : s]) let (p = points[j], w = weights[j])
        [p[0] * w, p[1] * w, p[2] * w, w]])) [h[0], h[1], h[2]] / h[3];
'''


def plain(name, why, shape, span, limit, o=(0, 0, 0), ex=(1, 0, 0), ey=(0, 1, 0), a=1.0, b=1.0, size=1, base=None,
          spline=None, **more):
    """`same` says that the parameters of the result are those of the curve, so points at parameters are compared."""
    rough = limit > 1e-6
    given = dict(what='plain', shape=shape, o=list(o), ex=list(ex), ey=list(ey), a=a, b=b, span=list(span),
                 limit=limit, rough=int(rough), same=int(shape != 'hyperbola'), **(spline or {}))
    drawn = SPLINE if spline else CONIC
    scad = drawn + CHORDS + 'tell(span[0], span[1], %s, %s, n=4000);' % (list(base or (0, 0, 0)), size)
    scad_is = bar if base is None and size == 1 else bar_length(size)
    if rough:
        # For a rough limit only the promise is judged: no weights, and no point of the conic farther than the limit
        def occt(p):
            made = built(lambda: Approx_Curve3d(GeomAdaptor_Curve(conic(p), *p.span), p.limit, GeomAbs_C2, 1000, 8))
            curve = made.Curve()
            far = farthest(curve, [exact_at(p, p.span[0] + (p.span[1] - p.span[0]) * i / 500) for i in range(501)])
            return {'inside': float(far <= p.limit), 'rational': float(curve.IsRational())}
        return Case(name, why, given, occt=occt, no_scad='OpenSCAD has no spline near a curve to look at',
                    formula=lambda p: {'inside': 1, 'rational': 0}, **more)

    def formula(p):
        found = {'rational': 0}
        if p.same and not spline:
            for i in range(5):
                found['at%d' % i] = exact_at(p, p.span[0] + (p.span[1] - p.span[0]) * i / 4)
        return found
    return Case(name, why, given, occt=plain_occt, scad=scad, scad_is=scad_is, formula=formula, **more)


TILT = dict(ex=[2 / 3, 2 / 3, 1 / 3], ey=[-2 / 3, 1 / 3, 2 / 3])
TURN = 2 * math.pi
# A rational cubic in space, and the same with all weights 1.
RATIONAL = dict(degree=3, knots=[0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 3.0, 3.0, 3.0],
                points=[[0, 0, 0], [4, 8, 1], [10, 9, 3], [15, 2, 2], [21, 3, -1], [24, 10, 0]],
                weights=[1, 0.5, 2, 1.5, 0.7, 1])
UNWEIGHTED = dict(RATIONAL, weights=[1, 1, 1, 1, 1, 1])

CASES = [
    near('ellipse_part', '600 points on an ellipse to 1e-7: the cubic is the ellipse.', 'ellipse', [0, 5.2], 600,
         1e-7, a=10, b=6),
    near('ellipse_closed', '800 points once around an ellipse, closed.', 'ellipse', [0, TURN], 800, 1e-7, a=12, b=5,
         closed=True, formula=lambda p: {'centre': [0, 0, 0], 'box': [-12, -5, 0, 12, 5, 0]}),
    near('tilted_far_circle', 'A whole circle in a tilted plane, a kilometre away.', 'ellipse', [0, TURN], 600, 1e-7,
         o=[1e6, -2e6, 5e5], a=20, b=20, closed=True, base=[1e6, -2e6, 5e5],
         formula=lambda p: {'length': 40 * math.pi, 'centre': [1e6, -2e6, 5e5]}, **TILT),
    near('tiny_circle', 'A circle of 0.02 mm radius.', 'ellipse', [0, 4], 400, 1e-9, a=0.02, b=0.02, size=0.001,
         formula=lambda p: {'length': 0.08}),
    near('large_arc', 'A quarter of a circle of 10 m radius.', 'ellipse', [0, math.pi / 2], 700, 1e-6, a=1e4, b=1e4,
         size=100, formula=lambda p: {'length': 5000 * math.pi}),
    near('sine', 'Three waves of a sine.', 'sine', [0, 30], 1500, 1e-7, a=math.pi / 5, b=2),
    near('helix', 'Two turns of a helix, a curve in space.', 'helix', [0, 2 * TURN], 1500, 1e-7, a=5, b=1,
         formula=lambda p: {'length': 2 * TURN * math.sqrt(26)}),
    near('uneven_line', 'Points on a slanted line, ever farther apart.', 'line', [0, 40], 50, 1e-7, o=[1, 2, 3],
         formula=lambda p: {'length': 40, 'centre': [1 + 40 / 3, 2 + 40 / 3, 3 + 20 / 3]}, **TILT),
    near('two_points', 'Only two points: the straight piece between them.', 'line', [0, 7], 2, 1e-7,
         formula=lambda p: {'length': 7, 'centre': [3.5, 0, 0]}),
    near('arc_with_directions', 'With the directions at both ends given.', 'ellipse', [0.3, 4.0], 600, 1e-7, a=8, b=3,
         ends=True, **TILT),
    near('noisy_circle', '500 points with a noise of 0.01 around a plane circle, within 0.02.', 'ellipse',
         [0, TURN], 500, 0.02, a=20, b=20, noise=0.01),
    near('noisy_ellipse_closed', 'A closed curve near noisy points.', 'ellipse', [0, TURN], 400, 0.08, a=15, b=8,
         noise=0.05, closed=True),
    near('noisy_sine_with_directions', 'Noise on a sine, with directions at both ends.', 'sine', [0, 20], 600, 0.01,
         a=0.6, b=3, noise=0.004, ends=True),
    near('noisy_helix', 'Noise on a helix in a tilted place.', 'helix', [0, 3 * TURN], 900, 0.03, o=[5, 5, 5], a=6,
         b=1.5, noise=0.01, **TILT),
    near('many_noisy_points', '5000 points: the curve has very few points of its own.', 'ellipse', [0, 4], 5000,
         0.01, a=30, b=10, noise=0.003),
    near('tighter_than_the_noise', 'A tolerance far below the noise: the curve has to pass nearly all 60 points.',
         'ellipse', [0, 3], 60, 1e-6, a=10, b=10, noise=0.01, witness=False),
    near('wider_than_the_shape', 'A tolerance larger than the whole shape.', 'ellipse', [0, 5], 100, 5, a=1, b=1,
         noise=0.001),
    nothing('one_point', 'One point gives no curve.', [[1, 2, 3]], 0.1),
    plain('quarter_circle', 'A quarter circle, exact only with weights.', 'ellipse', [0, math.pi / 2], 1e-8,
          a=30, b=30),
    plain('tilted_circle', 'A whole circle in a tilted plane.', 'ellipse', [0, TURN], 1e-8, o=[4, -5, 6], a=7, b=7,
          **TILT),
    plain('ellipse_backwards', 'An arc of an ellipse, walked against its direction.', 'ellipse', [4.5, 1.0], 1e-8,
          a=20, b=9),
    plain('thin_ellipse', 'A whole ellipse fifty times as long as wide.', 'ellipse', [0, TURN], 1e-8, a=50, b=1),
    plain('small_far_arc', 'A small arc a kilometre away.', 'ellipse', [1, 2.5], 1e-8, o=[1e6, 1e6, 0], a=0.5,
          b=0.5, base=[1e6, 1e6, 0], size=0.01),
    plain('hyperbola', 'A piece of a hyperbola, whose parameters as a spline are others.', 'hyperbola',
          [-1.2, 1.5], 1e-8, o=[1, 2, 3], a=5, b=3, **TILT),
    plain('rough_circle', 'A circle within 0.01 only.', 'ellipse', [0, TURN], 0.01, a=30, b=30),
    plain('rough_ellipse', 'An ellipse within 0.1 only.', 'ellipse', [0.5, 5.5], 0.1, a=100, b=30),
    plain('rational_spline', 'A cubic with unlike weights.', 'spline', [0.0, 3.0], 1e-8, spline=RATIONAL),
    plain('part_of_a_rational', 'A part of the same, from inside one step to inside another.', 'spline', [0.4, 2.3],
          1e-8, spline=RATIONAL),
    plain('parabola_piece', 'A parabola is a spline without weights already.', 'parabola', [-6.0, 9.0], 1e-8, a=4),
    plain('line_backwards', 'A spline without weights, walked against its direction.', 'spline', [3.0, 0.0], 1e-8,
          spline=UNWEIGHTED),
    plain('straight_backwards', 'A straight piece, walked against its direction.', 'line', [5.0, 0.0], 1e-8,
          spline=dict(degree=1, knots=[0.0, 0.0, 5.0, 5.0], points=[[1, 2, 3], [4, 6, 3]], weights=[1, 1])),
    plain('parabola_backwards', 'A piece of a parabola, walked against its direction.', 'parabola', [9.0, -6.0], 1e-8,
          a=4),
]
