# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""All places where the distance of two curves is stationary, and where they are nearest."""
import math

import numpy as np

from judge import Case
from occt import Refused
from ops.curves import built

try:
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace
    from OCP.BRepExtrema import BRepExtrema_DistShapeShape
    from OCP.Geom import (Geom_BSplineCurve, Geom_BSplineSurface, Geom_Circle, Geom_ConicalSurface,
                          Geom_CylindricalSurface, Geom_Ellipse, Geom_Line, Geom_Plane, Geom_SphericalSurface,
                          Geom_ToroidalSurface)
    from OCP.GeomAPI import (GeomAPI_ExtremaCurveCurve, GeomAPI_ExtremaCurveSurface,
                             GeomAPI_ExtremaSurfaceSurface)
    from OCP.gp import gp_Ax2, gp_Ax3, gp_Dir, gp_Pnt
    from OCP.TColgp import TColgp_Array1OfPnt, TColgp_Array2OfPnt
    from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
except ImportError:
    pass        # occt.py says that OpenCascade is missing

# A shape is a word and a list of numbers, the same for all judges and for our tests:
#   line      from(3) to(3)
#   circle    centre(3) z(3) x(3) radius first last            angles in degrees
#   ellipse   centre(3) z(3) x(3) major minor first last
#   spline    degree count points(3 * count)                   uniform knots over 0 to 1, clamped
#   plane     origin(3) z(3) x(3) u0 u1 v0 v1
#   sphere    centre(3) z(3) x(3) radius                       all of it
#   cylinder  origin(3) z(3) x(3) radius v0 v1                 the whole turn
#   cone      origin(3) z(3) x(3) radius half_angle v0 v1
#   torus     centre(3) z(3) x(3) major minor                  all of it
#   patch     degree_u degree_v count_u count_v points         uniform knots over 0 to 1, clamped
CURVES = ('line', 'circle', 'ellipse', 'spline')
TURN = 2 * math.pi


def line(a, b):
    return ('line', [*a, *b])


def circle(r, c=(0, 0, 0), z=(0, 0, 1), x=(1, 0, 0), first=0, last=360):
    return ('circle', [*c, *z, *x, r, first, last])


def ellipse(major, minor, c=(0, 0, 0), z=(0, 0, 1), x=(1, 0, 0), first=0, last=360):
    return ('ellipse', [*c, *z, *x, major, minor, first, last])


def spline(degree, *points):
    return ('spline', [degree, len(points), *[x for p in points for x in p]])


def plane(w=(-50, 50, -50, 50), o=(0, 0, 0), z=(0, 0, 1), x=(1, 0, 0)):
    return ('plane', [*o, *z, *x, *w])


def sphere(r, c=(0, 0, 0), z=(0, 0, 1), x=(1, 0, 0)):
    return ('sphere', [*c, *z, *x, r])


def cylinder(r, v, o=(0, 0, 0), z=(0, 0, 1), x=(1, 0, 0)):
    return ('cylinder', [*o, *z, *x, r, *v])


def cone(r, half, v, o=(0, 0, 0), z=(0, 0, 1), x=(1, 0, 0)):
    return ('cone', [*o, *z, *x, r, half, *v])


def torus(major, minor, c=(0, 0, 0), z=(0, 0, 1), x=(1, 0, 0)):
    return ('torus', [*c, *z, *x, major, minor])


def patch(du, dv, rows):
    return ('patch', [du, dv, len(rows), len(rows[0]), *[x for row in rows for p in row for x in p]])


# OpenCascade

def clamped(degree, count):
    """Knots and how often they count."""
    spans = count - degree
    knots, mults = TColStd_Array1OfReal(1, spans + 1), TColStd_Array1OfInteger(1, spans + 1)
    for i in range(spans + 1):
        knots.SetValue(i + 1, i / spans)
        mults.SetValue(i + 1, degree + 1 if i in (0, spans) else 1)
    return knots, mults


def occ(shape):
    """The Geom object of a shape and the range of its parameters."""
    kind, d = shape
    d = [float(x) for x in d]
    if kind == 'line':
        a, b = d[:3], d[3:]
        way = [y - x for x, y in zip(a, b)]
        return built(lambda: Geom_Line(gp_Pnt(*a), gp_Dir(*way))), [0.0, math.dist(a, b)]
    if kind == 'spline':
        degree, count = int(d[0]), int(d[1])
        poles = TColgp_Array1OfPnt(1, count)
        for i in range(count):
            poles.SetValue(i + 1, gp_Pnt(*d[2 + 3 * i:5 + 3 * i]))
        return built(lambda: Geom_BSplineCurve(poles, *clamped(degree, count), degree)), [0.0, 1.0]
    if kind == 'patch':
        du, dv, nu, nv = (int(x) for x in d[:4])
        poles = TColgp_Array2OfPnt(1, nu, 1, nv)
        for i in range(nu):
            for j in range(nv):
                at = 4 + 3 * (i * nv + j)
                poles.SetValue(i + 1, j + 1, gp_Pnt(*d[at:at + 3]))
        u, v = clamped(du, nu), clamped(dv, nv)
        return built(lambda: Geom_BSplineSurface(poles, u[0], v[0], u[1], v[1], du, dv)), [0.0, 1.0, 0.0, 1.0]
    o, z, x = gp_Pnt(*d[:3]), d[3:6], d[6:9]
    ax2 = built(lambda: gp_Ax2(o, gp_Dir(*z), gp_Dir(*x)))
    ax3 = gp_Ax3(ax2)
    rest = d[9:]
    if kind == 'circle':
        return built(lambda: Geom_Circle(ax2, rest[0])), [math.radians(t) for t in rest[1:]]
    if kind == 'ellipse':
        return built(lambda: Geom_Ellipse(ax2, rest[0], rest[1])), [math.radians(t) for t in rest[2:]]
    if kind == 'plane':
        return Geom_Plane(ax3), rest
    if kind == 'sphere':
        return built(lambda: Geom_SphericalSurface(ax3, rest[0])), [0, TURN, -math.pi / 2, math.pi / 2]
    if kind == 'cylinder':
        return built(lambda: Geom_CylindricalSurface(ax3, rest[0])), [0, TURN, rest[1], rest[2]]
    if kind == 'cone':
        half = math.radians(rest[1])
        # OpenCascade's v runs along the wall, ours along the axis.
        return (built(lambda: Geom_ConicalSurface(ax3, half, rest[0])),
                [0, TURN, rest[2] / math.cos(half), rest[3] / math.cos(half)])
    if kind == 'torus':
        return built(lambda: Geom_ToroidalSurface(ax3, rest[0], rest[1])), [0, TURN, 0, TURN]
    raise ValueError(kind)


def solid(shape):
    """The shape as an edge or a face."""
    geometry, window = occ(shape)
    if shape[0] in CURVES:
        maker = BRepBuilderAPI_MakeEdge(geometry, *window)
    else:
        maker = BRepBuilderAPI_MakeFace(geometry, *window, 1e-9)
    if not maker.IsDone():
        raise Refused('OpenCascade makes no shape')
    return maker.Shape()


def nearest(a, b):
    search = BRepExtrema_DistShapeShape(solid(a), solid(b))
    if not search.IsDone():
        raise Refused('OpenCascade finds no distance')
    p, q = search.PointOnShape1(1), search.PointOnShape2(1)
    return search.Value(), [p.X(), p.Y(), p.Z()], [q.X(), q.Y(), q.Z()]


def extrema(a, b):
    """The pairs that OpenCascade's Extrema lists, each once, and the distance where it says `parallel` or `level`."""
    (one, u), (two, v) = occ(a), occ(b)
    if a[0] in CURVES and b[0] in CURVES:
        search = GeomAPI_ExtremaCurveCurve(one, two, u[0], u[1], v[0], v[1])
    elif a[0] in CURVES:
        search = GeomAPI_ExtremaCurveSurface(one, two, u[0], u[1], *v)
    else:
        search = GeomAPI_ExtremaSurfaceSurface(one, two, *u, *v)
    try:
        count = search.NbExtrema()
    except Exception:       # nothing found
        return [], None
    found = []
    for i in range(1, count + 1):
        p, q = gp_Pnt(), gp_Pnt()
        try:
            search.Points(i, p, q)
        except Exception:   # parallel: there are no points, only the distance
            return [], search.Distance(i)
        pair = (search.Distance(i), [p.X(), p.Y(), p.Z()], [q.X(), q.Y(), q.Z()])
        # A touching place is listed twice.
        if all(math.dist(pair[1], o[1]) + math.dist(pair[2], o[2]) > 1e-4 for o in found):
            found.append(pair)
    return sorted(found, key=lambda f: f[0]), None


# OpenSCAD: a search of its own for all places where the way between the two shapes is square to both.
# A parameter vector is [u, v, s, t]; `box` holds [first, last, whole turn] for each, and a curve has only u or s.
SEARCH = '''
PI_ = 3.14159265358979323846;
function sum_(v, i = 0) = i >= len(v) ? 0 : v[i] + sum_(v, i + 1);
function unit_(v) = v / norm(v);
function x_(d) = unit_([d[6], d[7], d[8]] - z_(d) * ([d[6], d[7], d[8]] * z_(d)));
function z_(d) = unit_([d[3], d[4], d[5]]);
function o_(d) = [d[0], d[1], d[2]];
function cs_(a) = cos(a * 180 / PI_);
function sn_(a) = sin(a * 180 / PI_);
function turned_(d, u, r, h) = o_(d) + x_(d) * (r * cs_(u)) + cross(z_(d), x_(d)) * (r * sn_(u)) + z_(d) * h;
function knot_(i, p, n) = i <= p ? 0 : i >= n ? 1 : (i - p) / (n - p);
// de Boor's rule: `q` are the p + 1 points of the span k, mixed level by level.
function boor_(q, p, n, k, t, r = 1) = r > p ? q[0]
  : boor_([for (j = [0 : p - r])
        let (low = knot_(k - p + r + j, p, n), w = (t - low) / (knot_(k + 1 + j, p, n) - low))
        q[j] * (1 - w) + q[j + 1] * w], p, n, k, t, r + 1);
function span_(p, n, t) = min(n - 1, max(p, p + floor(t * (n - p))));
function point3_(d, at) = [d[at], d[at + 1], d[at + 2]];
function row_(d, i, q, n, t) = let (k = span_(q, n, t))
    boor_([for (j = [0 : q]) point3_(d, 4 + 3 * (i * n + k - q + j))], q, n, k, t);
function pt_(k, d, u, v) =
    k == "line" ? o_(d) + unit_(point3_(d, 3) - o_(d)) * u
  : k == "spline" ? let (s = span_(d[0], d[1], u))
        boor_([for (j = [0 : d[0]]) point3_(d, 2 + 3 * (s - d[0] + j))], d[0], d[1], s, u)
  : k == "patch" ? let (s = span_(d[0], d[2], u))
        boor_([for (i = [0 : d[0]]) row_(d, s - d[0] + i, d[1], d[3], v)], d[0], d[2], s, u)
  : k == "circle" ? turned_(d, u, d[9], 0)
  : k == "ellipse" ? o_(d) + x_(d) * (d[9] * cs_(u)) + cross(z_(d), x_(d)) * (d[10] * sn_(u))
  : k == "plane" ? o_(d) + x_(d) * u + cross(z_(d), x_(d)) * v
  : k == "sphere" ? turned_(d, u, d[9] * cs_(v), d[9] * sn_(v))
  : k == "cylinder" ? turned_(d, u, d[9], v)
  : k == "cone" ? turned_(d, u, d[9] + v * tan(d[10]), v)
  : turned_(d, u, d[9] + d[10] * cs_(v), d[10] * sn_(v));
function range_(k, d) =
    k == "line" ? [[0, norm(point3_(d, 3) - o_(d)), 0], []]
  : k == "spline" ? [[0, 1, 0], []]
  : k == "patch" ? [[0, 1, 0], [0, 1, 0]]
  : k == "circle" ? [[d[10] * PI_ / 180, d[11] * PI_ / 180, d[11] - d[10] >= 360 ? 1 : 0], []]
  : k == "ellipse" ? [[d[11] * PI_ / 180, d[12] * PI_ / 180, d[12] - d[11] >= 360 ? 1 : 0], []]
  : k == "plane" ? [[d[9], d[10], 0], [d[11], d[12], 0]]
  : k == "sphere" ? [[0, 2 * PI_, 1], [-PI_ / 2, PI_ / 2, 0]]
  : k == "cylinder" ? [[0, 2 * PI_, 1], [d[10], d[11], 0]]
  : k == "cone" ? [[0, 2 * PI_, 1], [d[11], d[12], 0]]
  : [[0, 2 * PI_, 1], [0, 2 * PI_, 1]];

box = concat(range_(a_kind, a), range_(b_kind, b));
used = [for (i = [0 : 3]) if (len(box[i]) > 0) i];
function one_(p) = pt_(a_kind, a, p[0], p[1]);
function two_(p) = pt_(b_kind, b, p[2], p[3]);
function way_(p) = one_(p) - two_(p);
function moved_(p, i, h) = [for (j = [0 : 3]) j == i ? p[j] + h : p[j]];
function along_(p, i) = i < 2 ? (one_(moved_(p, i, 1e-5)) - one_(moved_(p, i, -1e-5))) / 2e-5
                              : (two_(moved_(p, i, -1e-5)) - two_(moved_(p, i, 1e-5))) / 2e-5;
function grad_(p, f) = let (w = way_(p)) [for (i = f) w * along_(p, i)];
function solve_(m, v) = len(v) == 1 ? [v[0] / m[0][0]]
  : let (n = len(v), q = m[0][0],
         rest = solve_([for (i = [1 : n - 1]) [for (j = [1 : n - 1]) m[i][j] - m[i][0] * m[0][j] / q]],
                       [for (i = [1 : n - 1]) v[i] - m[i][0] * v[0] / q]))
    concat([(v[0] - sum_([for (j = [1 : n - 1]) m[0][j] * rest[j - 1]])) / q], rest);
// One damped step of Newton's method on the parameters f
function step_(p, f) =
    let (n = len(f), g = grad_(p, f),
         cols = [for (j = f) (grad_(moved_(p, j, 1e-4), f) - grad_(moved_(p, j, -1e-4), f)) / 2e-4],
         m = [for (i = [0 : n - 1]) [for (j = [0 : n - 1])
                 sum_([for (k = [0 : n - 1]) cols[i][k] * cols[j][k]]) + (i == j ? 1e-14 * sum_([for (k = [0 : n - 1])
                     cols[i][k] * cols[i][k]]) + 1e-30 : 0)]],
         s = solve_(m, [for (i = [0 : n - 1]) cols[i] * g]),
         d = [for (k = [0 : n - 1]) let (i = f[k], most = 0.2 * (box[i][1] - box[i][0]))
                  min(most, max(-most, s[k]))])
    [for (i = [0 : 3])
        let (k = [for (j = [0 : n - 1]) if (f[j] == i) j], x = len(k) == 0 ? p[i] : p[i] - d[k[0]])
        len(k) == 0 || box[i][2] == 1 ? x : min(box[i][1], max(box[i][0], x))];
// It ends when the steps are tiny, or when they no longer get smaller and are small: then only rounding is left.
function newton_(p, f, left = len(used) == 4 ? 30 : 60, last = 1e9) = left == 0 ? p
  : let (q = step_(p, f), d = norm(q - p))
    d < 1e-8 || (d < 1e-5 && d > 0.9 * last) ? q : newton_(q, f, left - 1, d);
// At a pole of a sphere one tangent vanishes: there the way has to run through the centre.
function through_(p, at, o) = norm(cross(way_(p), at - o)) <= 1e-4 * (1 + norm(way_(p)));
function free_(f, i) = len([for (j = f) if (j == i) 1]) > 0;
function radial_(p, f) = (a_kind != "sphere" || !free_(f, 1) || through_(p, one_(p), o_(a)))
    && (b_kind != "sphere" || !free_(f, 3) || through_(p, two_(p), o_(b)));
function square_(p, f) = let (w = norm(way_(p)))
    len([for (i = f) if (abs(way_(p) * along_(p, i)) > 1e-9 * (1 + w) * norm(along_(p, i)) + 1e-9) 1]) == 0
    && radial_(p, f);
// So many starts for each parameter: fewer for two surfaces, whose boxes have 81 borders and insides.
function seeds_(i, f) = let (m = len(used) == 4 ? (len(f) == 1 ? 6 : 4) : len(f) <= 2 ? (len(f) == 1 ? 24 : 9) : 6)
    [for (k = [0 : m - 1]) box[i][0] + (box[i][1] - box[i][0]) * (k + 0.37) / m];
function grid_(f, p, k = 0) = k == len(f) ? [p]
  : [for (x = seeds_(f[k], f), q = grid_(f, [for (j = [0 : 3]) j == f[k] ? x : p[j]], k + 1)) q];
function roots_(f, p) = len(f) == 0 ? [p]
  : [for (s = grid_(f, p)) let (q = newton_(s, f)) if (square_(q, f)) q];
// At a touching place Newton's method comes only to some thousandths.
function same_(p, q) = norm(one_(p) - one_(q)) < 5e-3 && norm(two_(p) - two_(q)) < 5e-3;
function once_(l, i = 0, got = []) = i == len(l) ? got
  : once_(l, i + 1, len([for (q = got) if (same_(q, l[i])) 1]) > 0 ? got : concat(got, [l[i]]));
function sorted_(l) = len(l) <= 1 ? l
  : let (m = l[floor(len(l) / 2)][0])
    concat(sorted_([for (x = l) if (x[0] < m) x]), [for (x = l) if (x[0] == m) x],
           sorted_([for (x = l) if (x[0] > m) x]));
// All square places: [distance, parameters], the nearest first
function places_() = sorted_([for (p = once_(roots_(used, [0, 0, 0, 0]))) [norm(way_(p)), p]]);
// The smallest distance, borders and corners included: every choice of parameters that stay at an end
function choices_(k = 0, f = [], p = [0, 0, 0, 0]) = k == len(used) ? [[f, p]]
  : let (i = used[k]) concat(
        choices_(k + 1, concat(f, [i]), p),
        box[i][2] == 1 ? [] : [for (e = [0, 1], c = choices_(k + 1, f, [for (j = [0 : 3]) j == i ? box[i][e] : p[j]])) c]);
function lowest_() = sorted_([for (c = choices_(), q = roots_(c[0], c[1])) [norm(way_(q)), q]])[0];
// Numbers are drawn as bars: bar number i lies at y = 2 i and is 1000 longer than its number. Each has a width of
// its own: OpenSCAD takes two cubes for one when their sizes agree in six digits.
module bars_(v) for (i = [0 : len(v) - 1]) translate([0, 2 * i, 0]) cube([v[i] + 1000, 1 + i / 100, 1]);
'''


def read_bars(names):
    """What the bars of `bars_` mean."""
    def means(answer):
        found = {}
        for i, name in enumerate(names):
            ends = [float(p[0]) for f in answer.mesh.faces for loop in f for p in loop if 2 * i <= p[1] < 2 * i + 2]
            if not ends:
                raise Refused('OpenSCAD draws no bar %d' % i)
            found[name] = max(ends) - 1000
        return found
    return means


def names_of(n, listed, point, level, only_min=False):
    """The quantities of a case, in the order of the bars of OpenSCAD."""
    if only_min:
        return ['min'] + (['ax', 'ay', 'az', 'bx', 'by', 'bz'] if point else [])
    wanted = range(n) if listed is None else listed
    names = ([] if listed is not None else ['n']) + ['d%d' % i for i in wanted]
    if level is not None:
        names.append('level')
    names.append('min')
    if point:
        names += ['ax', 'ay', 'az', 'bx', 'by', 'bz']
    return names


def near_scad(names, listed, n, crossing=False):
    wanted = []
    for name in names:
        if name == 'n':
            wanted.append('len(all)')
        elif name == 'min':
            wanted.append('low[0]')
        elif name == 'level':
            wanted.append('all[0][0]')
        elif name[0] == 'd':
            wanted.append('all[%s][0]' % name[1:])
        else:
            wanted.append('%s_(low[1])[%d]' % ('one' if name[0] == 'a' else 'two', 'xyz'.index(name[1])))
    found = '[for (x = places_()) if (x[0] > 1e-6) x]' if crossing else 'places_()'
    square = 'all = %s; ' % found if set(names) - {'min', 'ax', 'ay', 'az', 'bx', 'by', 'bz'} else ''
    return SEARCH + square + 'low = lowest_();\nbars_([%s]);' % ', '.join(wanted)


def case(name, why, a, b, n=None, *, listed=None, point=False, level=False, formula=None, scad=True,
         no_scad=None, no_occt=None, wider=None, wider_why=None,
         only_min=False, crossing=False):
    """`n` is the number of isolated square places, only needed for OpenSCAD and to know the names. `listed` are the
    numbers of those that OpenCascade lists, when it does not list all. `point` compares the points of the nearest
    place, which has to be the only one. `level` is for shapes that run side by side. `only_min`
    compares only the smallest distance. `crossing` is for surfaces that cross: the places on the line in which they do
    are left out of the square places."""
    names = names_of(0 if level else n, [] if level else listed, point, True if level else None, only_min)
    if level:
        listed = None

    def judged(p):
        found = {}
        pairs, parallel = extrema(a, b)
        d, on_a, on_b = nearest(a, b)
        if level:
            if parallel is None:
                raise Refused('OpenCascade does not say that the two run side by side')
            found['level'] = parallel
        elif not only_min:
            if crossing:
                pairs = [x for x in pairs if x[0] > 1e-6]     # places on the line in which the surfaces cross
            if listed is None:
                found['n'] = len(pairs)
                found.update({'d%d' % i: x[0] for i, x in enumerate(pairs)})
            else:
                if len(pairs) != len(listed):
                    raise Refused('OpenCascade lists %d places: %s' % (len(pairs), [x[0] for x in pairs]))
                found.update({'d%d' % i: x[0] for i, x in zip(listed, pairs)})
        found['min'] = d
        if point:
            found.update(dict(zip(['ax', 'ay', 'az', 'bx', 'by', 'bz'], on_a + on_b)))
        return found

    given = dict(a_kind=a[0], a=a[1], b_kind=b[0], b=b[1])
    if listed is not None:
        given['listed'] = listed
    if point:
        given['point'] = 1
    if only_min:
        given['only_min'] = 1
    if a[0] not in CURVES and b[0] not in CURVES:
        given['crossing'] = int(crossing)
    if scad and no_scad is None:
        more = dict(scad=near_scad(names, listed, n, crossing), scad_is=read_bars(names))
    else:
        more = dict(no_scad=no_scad or 'no search')
    occt = dict(no_occt=no_occt) if no_occt else dict(occt=judged)
    return Case(name, why, given, formula=formula, wider=wider, wider_why=wider_why, **occt, **more)


# A dense search of our own, for places that OpenCascade loses: a fine grid over both curves, then Newton's method from
# every cell in which both slopes of the distance change their sign or nearly vanish.

def curve_at(shape):
    """The points and first and second derivatives of a curve over an array of parameters, and its range."""
    kind, d = shape
    d = np.array(d, dtype=float)
    if kind == 'line':
        a, b = d[:3], d[3:]
        long = np.linalg.norm(b - a)
        e = (b - a) / long
        return (lambda t: (a + e * t[..., None], e + 0 * t[..., None], 0 * e + 0 * t[..., None])), (0.0, long)
    if kind == 'spline':
        degree, count = int(d[0]), int(d[1])
        poles = d[2:].reshape(count, 3)
        spans = count - degree
        knots = np.array([0] * degree + [i / spans for i in range(spans + 1)] + [1] * degree, dtype=float)

        def value(t, poles, knots, q):
            """de Boor's rule."""
            k = np.clip(np.searchsorted(knots, t, 'right') - 1, q, len(poles) - 1)
            at = [poles[k - q + j] for j in range(q + 1)]
            for r in range(1, q + 1):
                for j in range(q, r - 1, -1):
                    low, high = knots[k - q + j], knots[k + j + 1 - r]
                    w = ((t - low) / (high - low))[..., None]
                    at[j] = (1 - w) * at[j - 1] + w * at[j]
            return at[q]

        def slope(poles, knots, q):
            return q * (poles[1:] - poles[:-1]) / (knots[q + 1:len(poles) + q] - knots[1:len(poles)])[:, None], \
                knots[1:-1], q - 1
        one = slope(poles, knots, degree)
        two = slope(*one)
        return (lambda t: (value(t, poles, knots, degree), value(t, *one), value(t, *two))), (0.0, 1.0)
    o, z, x, rest = d[:3], d[3:6], d[6:9], d[9:]
    z = z / np.linalg.norm(z)
    x = x - z * (x @ z)
    x = x / np.linalg.norm(x)
    y = np.cross(z, x)
    a, b = (rest[0], rest[0]) if kind == 'circle' else rest[:2]
    first, last = np.radians(rest[-2:])

    def turn(t):
        c, s = np.cos(t)[..., None], np.sin(t)[..., None]
        return o + a * c * x + b * s * y, -a * s * x + b * c * y, -a * c * x - b * s * y
    return turn, (first, last)


def brute(one, two, cells=1500):
    """All square places of two curves as sorted distances."""
    (f, u), (g, v) = curve_at(one), curve_at(two)
    closed = [math.isclose(w[1] - w[0], TURN) for w in (u, v)]
    s, t = np.linspace(*u, cells + 1), np.linspace(*v, cells + 1)
    p, dp, _ = f(s)
    q, dq, _ = g(t)
    way = p[:, None, :] - q[None, :, :]
    slopes = np.einsum('ijk,ik->ij', way, dp), np.einsum('ijk,jk->ij', way, dq)
    changes = True
    for m in slopes:
        four = np.stack([m[:-1, :-1], m[1:, :-1], m[:-1, 1:], m[1:, 1:]])
        span = four.max(0) - four.min(0)
        changes = changes & (four.min(0) <= 0.05 * span) & (four.max(0) >= -0.05 * span)
    i, j = np.nonzero(changes)
    a, b = (s[i] + s[i + 1]) / 2, (t[j] + t[j + 1]) / 2
    for _ in range(60):
        p, dp, ddp = f(a)
        q, dq, ddq = g(b)
        w = p - q
        g1, g2 = (w * dp).sum(1), -(w * dq).sum(1)
        h11, h22 = (dp * dp).sum(1) + (w * ddp).sum(1), (dq * dq).sum(1) - (w * ddq).sum(1)
        h12 = -(dp * dq).sum(1)
        det = h11 * h22 - h12 * h12
        det = np.where(np.abs(det) < 1e-300, 1e-300, det)
        move_a, move_b = (g1 * h22 - g2 * h12) / det, (g2 * h11 - g1 * h12) / det
        a = a - np.clip(move_a, -(u[1] - u[0]) / 50, (u[1] - u[0]) / 50)
        b = b - np.clip(move_b, -(v[1] - v[0]) / 50, (v[1] - v[0]) / 50)
        a, b = (x if c else np.clip(x, *w_) for x, c, w_ in zip((a, b), closed, (u, v)))
    p, dp, _ = f(a)
    q, dq, _ = g(b)
    w = p - q
    size = np.linalg.norm(w, axis=1)
    good = np.ones(len(a), bool)
    for d in (dp, dq):
        good &= np.abs((w * d).sum(1)) <= (1e-7 * size + 1e-9) * np.linalg.norm(d, axis=1)
    found = []
    for k in np.nonzero(good)[0]:
        if all(np.linalg.norm(p[k] - o[1]) + np.linalg.norm(q[k] - o[2]) > 1e-3 for o in found):
            found.append((size[k], p[k], q[k]))
    return sorted(float(x[0]) for x in found)


def searched(one, two, **more):
    """The formula of a case that OpenCascade's search does not see the whole of."""
    def formula(p):
        d = brute(one, two)
        return {'n': len(d), **{'d%d' % i: x for i, x in enumerate(d)}, **more}
    return formula


def known(*distances, **more):
    """A formula: all square distances."""
    d = sorted(distances)
    return lambda p: {'n': len(d), **{'d%d' % i: x for i, x in enumerate(d)}, **more}


def refused(name, why, a, b):
    return Case(name, why, dict(a_kind=a[0], a=a[1], b_kind=b[0], b=b[1]), occt=lambda p: nearest(a, b),
                no_scad='only OpenCascade can refuse', refused=True)


ROOT = math.sqrt
PAIR = ellipse(10, 4), ellipse(6, 3, c=(30, 0, 0))
LINKS = ellipse(10, 6), ellipse(8, 3, c=(9, 1, 1), z=(0, 1, 0.3), x=(1, 0, 0))
BENDS = spline(3, (0, 0, 2), (4, 8, 3), (8, -8, 4), (12, 0, 2)), line([-1, 0, 0], [13, 1, 0])
WAVES = spline(3, (-8, -2, 1), (-4, 9, 2), (0, -7, 3), (4, 9, 2), (8, -2, 1)), circle(4, z=(0, 0.2, 1))
CASES = [
    case('line_circle', 'A line beside and above a circle: four places, two of them equal.',
         line([2, -20, 3], [2, 20, 3]), circle(5), 4, formula=known(3, 3, ROOT(18), ROOT(58), min=3)),
    case('line_crosses_circle', 'A line through a circle: two crossings, a nearest and a farthest place.',
         line([3, -20, 0], [3, 20, 0]), circle(5), 4, formula=known(0, 0, 2, 8, min=0)),
    case('line_touches_circle', 'A tangent: the touching place counts once.',
         line([5, -20, 0], [5, 20, 0]), circle(5), 2, formula=known(0, 10, min=0)),
    case('circles_apart', 'Two circles in one plane, apart.', circle(5), circle(3, c=(20, 0, 0)), 4, point=True,
         formula=known(12, 18, 22, 28, min=12)),
    case('circles_cross', 'Two circles that cross: two places at 0 beside four others.', circle(5),
         circle(3, c=(6, 0, 0)), 6, formula=known(0, 0, 2, 4, 8, 14, min=0)),
    case('circles_touch', 'Two circles that touch from outside.', circle(5), circle(3, c=(8, 0, 0)), 4,
         formula=known(0, 6, 10, 16, min=0)),
    case('ellipses_apart', 'Two ellipses on one axis. OpenCascade lists only the nearest place of the four.', *PAIR, 4,
         listed=[0], point=True, formula=lambda p: {'min': 14, 'd0': 14}),
    case('ellipses_apart_all', 'All four places on the axis of the same two ellipses.', *PAIR, 4,
         no_occt='OpenCascade lists 1 of the 4 places', formula=known(14, 26, 34, 46, min=14)),
    case('ellipses_in_space', 'Two ellipses in tilted planes, one through the other like two links. OpenCascade lists '
         'only the nearest place of the eight.', *LINKS, 8, listed=[0], point=True),
    case('ellipses_in_space_all', 'All eight places of the same two ellipses, which OpenCascade does not list.', *LINKS, 8,
         no_occt='OpenCascade lists 1 of the 8 places', formula=searched(*LINKS)),
    case('skew_lines', 'Two lines that cross at a distance: one place.', line([-5, 0, 0], [5, 0, 0]),
         line([0, -5, 4], [0, 5, 4]), 1, point=True, formula=known(4, min=4)),
    case('lines_cut_off', 'The square place lies outside of the pieces: none, and the ends are nearest.',
         line([-5, 0, 0], [5, 0, 0]), line([10, -5, 4], [10, 5, 4]), 0, point=True,
         formula=known(min=ROOT(41))),
    case('parallel_lines', 'Two parallel lines: the same distance everywhere.', line([-5, 0, 0], [5, 0, 0]),
         line([-3, 3, 4], [7, 3, 4]), level=True, formula=lambda p: {'level': 5, 'min': 5}),
    case('concentric_circles', 'Two circles around one centre in one plane: level all around.', circle(5), circle(3),
         level=True, formula=lambda p: {'level': 2, 'min': 2}),
    case('arc_ends', 'Arcs cut so that only one square place is left and the nearest is at two ends.',
         circle(5, first=30, last=150), circle(3, c=(0, -10, 0), first=20, last=80), 0, point=True),
    case('tiny_beside_large', 'A circle of 0.01 mm radius beside one of 1000 mm.', circle(1000),
         circle(0.01, c=(1000.5, 0, 0)), 4, formula=known(0.49, 0.51, 2000.49, 2000.51, min=0.49)),
    case('spline_line', 'A cubic with two bends over a line, nearest at its end. OpenCascade lists one place at 2.0042 '
         'where the way is 6 degrees from square to the spline: no square place, so its list is left out.',
         *BENDS, only_min=True, point=True),
    case('spline_line_all', 'The three square places of the same pair.', *BENDS, 3,
         no_occt='OpenCascade lists none of the 3 square places', formula=searched(*BENDS)),
    case('spline_circle', 'A spline of several spans around a circle in another plane. OpenCascade lists the two nearest '
         'places of the eight.', *WAVES, 8, listed=[0, 1]),
    case('spline_circle_all', 'All eight places of the same pair.', *WAVES, 8,
         no_occt='OpenCascade lists 2 of the 8 places', formula=searched(*WAVES)),
    refused('line_without_length', 'Both ends of a line are one point.', line([1, 2, 3], [1, 2, 3]), circle(5)),
]
