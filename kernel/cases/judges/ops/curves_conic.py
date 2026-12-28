# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Parabola and hyperbola as curves of their own, and conic arcs from their fullness rho."""
import math

from judge import Case
from occt import Refused
from ops.curves import CHORDS, ax2, bar, bar_length, built, pnt, refused, told, value

try:
    from OCP.GC import GC_MakeHyperbola
    from OCP.Geom import Geom_BezierCurve, Geom_Hyperbola, Geom_Parabola
    from OCP.GeomAPI import GeomAPI_ProjectPointOnCurve
    from OCP.TColStd import TColStd_Array1OfReal
    from OCP.TColgp import TColgp_Array1OfPnt
except ImportError:
    pass        # occt.py says that OpenCascade is missing

# The axes of a frame from z and a direction x that need not be at a right angle.
AXES = '''
Z = z / norm(z); q = x - Z * (x * Z); X = q / norm(q); Y = cross(Z, X);
'''


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def spot(p):
    return [p.X(), p.Y(), p.Z()]


def long_parabola(p):
    """In closed form: with u = t / 2f the length from the tip is f (u sqrt(1 + u²) + asinh u)."""
    part = lambda t: p.focal * (t / 2 / p.focal * math.hypot(1, t / 2 / p.focal) + math.asinh(t / 2 / p.focal))
    return {'length': abs(part(p.to) - part(p.at))}


def parabola(name, why, focal, at, to, origin=(0, 0, 0), z=(0, 0, 1), x=(1, 0, 0), size=1, base=(0, 0, 0), n='$fn'):
    def occt(p):
        curve = Geom_Parabola(ax2(p.origin, p.z, p.x), float(p.focal))
        return {**told(curve, p.at, p.to), 'focus': spot(curve.Focus())}
    plain = size == 1 and tuple(base) == (0, 0, 0)
    return Case(name, why, dict(what='parabola', focal=focal, at=at, to=to, origin=list(origin), z=list(z), x=list(x)),
                occt=occt, formula=long_parabola,
                scad=AXES + 'function pt(t) = origin + X * (t * t / 4 / focal) + Y * t;' + CHORDS
                + 'tell(at, to, %s, %s, %s);' % (list(base), size, n),
                scad_is=bar if plain else bar_length(size))


def hyperbola(name, why, major, minor, at, to, origin=(0, 0, 0), z=(0, 0, 1), x=(1, 0, 0), size=1, n='$fn'):
    def occt(p):
        curve = Geom_Hyperbola(ax2(p.origin, p.z, p.x), float(p.major), float(p.minor))
        return {**told(curve, p.at, p.to), 'eccentricity': curve.Eccentricity(), 'focus': spot(curve.Focus1())}
    return Case(name, why, dict(what='hyperbola', major=major, minor=minor, at=at, to=to, origin=list(origin),
                                z=list(z), x=list(x)),
                occt=occt, formula=lambda p: {'eccentricity': math.hypot(p.major, p.minor) / p.major},
                scad=AXES + 'function pt(t) = origin + X * (major * (exp(t) + exp(-t)) / 2)'
                ' + Y * (minor * (exp(t) - exp(-t)) / 2);' + CHORDS + 'tell(at, to, size=%s, n=%s);' % (size, n),
                scad_is=bar if size == 1 else bar_length(size))


def through(name, why, centre, tip, point):
    """OpenCascade takes the distance of its second point from the axis for the second half axis, not a point of the
    curve, and refuses one that is larger than the first. The hyperbola through a point is therefore given to it by that
    half axis."""
    def side(p):
        x, d = ([a - b for a, b in zip(q, p.centre)] for q in (p.tip, p.point))
        q = dot(x, d) / dot(x, x)
        if q <= 1:
            raise Refused('no hyperbola with this tip goes through the point')
        return [c + (b - a * q) / math.sqrt(q * q - 1) for a, b, c in zip(x, d, p.centre)]
    return Case(name, why, dict(what='through', centre=centre, tip=tip, point=point, at=-1, to=1.5),
                occt=lambda p: told(value(GC_MakeHyperbola(pnt(p.tip), pnt(side(p)), pnt(p.centre))), p.at, p.to),
                scad='''x = tip - centre; d = point - centre; q = (d * x) / (x * x); y = (d - x * q) / sqrt(q * q - 1);
function pt(t) = centre + x * ((exp(t) + exp(-t)) / 2) + y * ((exp(t) - exp(-t)) / 2);
''' + CHORDS + 'tell(at, to);', scad_is=bar)


def rational(p, w):
    poles, weights = TColgp_Array1OfPnt(1, 3), TColStd_Array1OfReal(1, 3)
    for i, (q, share) in enumerate(((p.start, 1), (p.apex, w), (p.end, 1)), 1):
        poles.SetValue(i, pnt(q))
        weights.SetValue(i, float(share))
    return Geom_BezierCurve(poles, weights)


def conic(name, why, start, apex, end, rho, formula=None, **more):
    """OpenCascade has no maker for it. The fullness is by definition where the arc cuts the line from the middle of the
    chord to the apex; the rational curve of degree 2 with the weight rho / (1 - rho) does so."""
    def occt(p):
        found = told(rational(p, p.rho / (1 - p.rho)))
        middle = [(a + b) / 2 for a, b in zip(p.start, p.end)]
        return {**found, 'shoulder': [m + (a - m) * p.rho for m, a in zip(middle, p.apex)]}
    return Case(name, why, dict(what='conic', start=start, apex=apex, end=end, rho=rho), occt=occt,
                scad='''w = rho / (1 - rho);
function pt(t) = let (a = (1 - t) * (1 - t), b = 2 * w * t * (1 - t), c = t * t)
    (start * a + apex * b + end * c) / (a + b + c);
''' + CHORDS + 'tell(0, 1);', scad_is=bar, formula=formula, **more)


def nearest(name, why, what, sizes, to, scad):
    """The nearest point of a whole parabola or hyperbola (one branch) in the plane of x and y."""
    def occt(p):
        place = ax2([0, 0, 0], [0, 0, 1], [1, 0, 0])
        curve = Geom_Parabola(place, p.sizes[0]) if p.what == 'near_parabola' else Geom_Hyperbola(place, *p.sizes)
        search = GeomAPI_ProjectPointOnCurve(pnt(p.to), curve, -20.0, 20.0)
        return {'distance': search.LowerDistance()}
    # A coarse search, then 60 halvings of the step around the best place
    return Case(name, why, dict(what=what, sizes=[float(s) for s in sizes], to=to), occt=occt,
                scad=scad + '''
function off(t) = norm(pt(t) - to);
function go(t, h, n) = n == 0 ? t : off(t + h) < off(t) ? go(t + h, h, n - 1)
    : off(t - h) < off(t) ? go(t - h, h, n - 1) : go(t, h / 2, n - 1);
all = [for (i = [-2000 : 2000]) off(i / 100)];
first = search(min(all), all)[0] / 100 - 20;
cube([off(go(first, 0.01, 200)), 1, 1]);''', scad_is=lambda m: {'distance': m.volume})


PARABOLA = 'function pt(t) = [t * t / 4 / sizes[0], t, 0];'
HYPERBOLA = 'function pt(t) = [sizes[0] * (exp(t) + exp(-t)) / 2, sizes[1] * (exp(t) - exp(-t)) / 2, 0];'

CASES = [
    parabola('parabola', 'From one side of the tip to the other.', 2.5, -7, 12),
    parabola('parabola_turned', 'In a tilted plane, walked backwards.', 2.5, 12, -7, [3, -2, 7], [1, 2, 2], [2, 1, -2]),
    parabola('parabola_sharp', 'A focal length of 0.01 mm: nearly a needle.', 0.01, -3, 3),
    parabola('parabola_flat', 'A focal length of 10 m: nearly a line.', 10000, -50, 80, n=4000),
    parabola('parabola_beside_the_tip', 'A short piece far out.', 1, 200, 201),
    parabola('parabola_far_away', 'A kilometre from the origin.', 2, -5, 5, origin=[1e6, -1e6, 0], base=[1e6, -1e6, 0]),
    hyperbola('hyperbola', 'Around the tip.', 3, 4, -1, 1.5),
    hyperbola('hyperbola_turned', 'In a tilted plane, walked backwards.', 3, 4, 1.5, -1,
              [3, -2, 7], [1, 2, 2], [2, 1, -2]),
    hyperbola('hyperbola_right_angle', 'Equal half axes: its asymptotes are at right angles.', 5, 5, -2, 2),
    hyperbola('hyperbola_narrow', 'The branch hardly opens.', 10, 0.1, -2, 2),
    hyperbola('hyperbola_wide', 'The branch is nearly a line.', 0.1, 10, -2, 2, n=4000),
    hyperbola('hyperbola_long', 'Far out along both asymptotes, a hundred metres and more.', 3, 4, -11, 11, size=1000),
    through('hyperbola_through', 'From its centre, its tip and a point.', [0, 0, 0], [3, 0, 0], [6, 5, 0]),
    through('hyperbola_through_in_space', 'The same in a tilted plane.', [1, 2, 3], [4, 3, 1], [8, 3, -1]),
    conic('rho_ellipse', 'Below one half it is a piece of an ellipse.', [0, 0, 0], [10, 0, 0], [10, 8, 0], 0.3),
    conic('rho_parabola', 'At one half it is a parabola.', [0, 0, 0], [10, 0, 0], [10, 8, 0], 0.5),
    conic('rho_hyperbola', 'Above one half it is a hyperbola.', [0, 0, 0], [10, 0, 0], [10, 8, 0], 0.75),
    conic('rho_circle', 'With the root of 2 less 1 and equal sides at a right angle it is a quarter of a circle.',
          [0, 0, 0], [10, 0, 0], [10, 10, 0], math.sqrt(2) - 1, formula=lambda p: {'length': 5 * math.pi}),
    conic('rho_in_space', 'No side along an axis.', [1, 2, 3], [9, 4, 1], [6, 11, 2], 0.6),
    conic('rho_nearly_flat', 'It hardly leaves the chord.', [0, 0, 0], [5, 5, 0], [10, 0, 0], 0.001),
    conic('rho_nearly_sharp', 'It nearly reaches the apex.', [0, 0, 0], [5, 5, 0], [10, 0, 0], 0.95),
    nearest('near_parabola', 'From inside, where three normals meet.', 'near_parabola', [1.5], [5, 1, 0], PARABOLA),
    nearest('near_parabola_on_the_axis', 'On the axis inside: two places are nearest.', 'near_parabola', [1.5],
            [5, 0, 0], PARABOLA),
    nearest('near_hyperbola', 'Beside the branch.', 'near_hyperbola', [3, 1], [5, 3, 0], HYPERBOLA),
    nearest('near_hyperbola_behind', 'From the side of the other branch.', 'near_hyperbola', [3, 1], [-4, 2, 0.5],
            HYPERBOLA),
    refused('negative_focal', 'A focal length below 0.',
            lambda p: built(lambda: Geom_Parabola(ax2(p.origin, p.z, p.x), p.focal)),
            what='parabola', focal=-1.0, at=0, to=1, origin=[0, 0, 0], z=[0, 0, 1], x=[1, 0, 0]),
    refused('negative_axis', 'A half axis below 0.',
            lambda p: built(lambda: Geom_Hyperbola(ax2(p.origin, p.z, p.x), p.major, p.minor)),
            what='hyperbola', major=3.0, minor=-1.0, at=0, to=1, origin=[0, 0, 0], z=[0, 0, 1], x=[1, 0, 0]),
    refused('nothing_of_it', 'A piece without a length.',
            lambda p: built(lambda: told(Geom_Parabola(ax2(p.origin, p.z, p.x), p.focal), p.at, p.to)),
            what='parabola', focal=2.0, at=1, to=1, origin=[0, 0, 0], z=[0, 0, 1], x=[1, 0, 0]),
]
