# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The curve between two ends that bends least, or whose bend changes least."""
import importlib
import math

import numpy as np

from judge import Case
from occt import Refused
from ops.curves import bar, bar_length, built, pnt, told
from ops.curves_joined import CHORDS

try:
    from OCP.FairCurve import FairCurve_AnalysisCode, FairCurve_Batten, FairCurve_MinimalVariation
    from OCP.GeomAPI import GeomAPI, GeomAPI_Interpolate
    from OCP.TColgp import TColgp_HArray1OfPnt
    from OCP.Precision import Precision
    from OCP.gp import gp_Ax3, gp_Dir, gp_Pln, gp_Pnt, gp_Pnt2d, gp_Vec
except ImportError:
    pass        # occt.py says that OpenCascade is missing

way = importlib.import_module('ops.curves-2_blend').way

# OpenCascade: FairCurve_Batten and FairCurve_MinimalVariation with a height of 1, a slope of 0 and no gravity, solved to
# 1e-9. Its answer is one polynomial of degree 9 at most, so on lively curves it lies beside the best one. How far, the
# second way shows. Its first angle counts like ours, its second one the other way round, and so does the bend there.
#
# The second way: the angle a of the curve over its length s follows from the calculus of variations. With the pulls p, q
# of the two ends (Lagrange's factors of x and y):
#   least bend (the elastica):    2 a''   = -p sin a + q cos a,   a'^2 - p cos a - q sin a = 0 for a free length
#   least change of the bend:     2 a'''' =  p sin a - q cos a,   -2 a' a''' + a''^2 - p cos a - q sin a = 0
# At an end without a given bend a'' = 0 for the second one, and at an end without a direction the bend is 0 for the first.
# The unknown values at the start, the pulls and the length are found by shooting: Runge and Kutta's rule of order 4 and
# Newton's method, from curves that hardly bend on to the wanted one. The distance of the ends is 1 meanwhile.

ROUNDS = 60          # on the way; the last round takes 400 steps


def run(kind, start, p, q, length, steps=ROUNDS, all_=False):
    """The state at the end: a, its derivatives, x, y and the integral."""
    order = 2 if kind == 'bend' else 4

    def f(s):
        a, c, w = s[0], math.cos(s[0]), math.sin(s[0])
        top = (-p * w + q * c) / 2 if order == 2 else (p * w - q * c) / 2
        return np.array([*s[1:order], top, c, w, s[1]**2 if order == 2 else s[2]**2])
    s, h = np.array([*start, 0.0, 0.0, 0.0]), length / steps
    kept = [s]
    for _ in range(steps):
        k1 = f(s)
        k2 = f(s + h / 2 * k1)
        k3 = f(s + h / 2 * k2)
        k4 = f(s + h * k3)
        s = s + h / 6 * (k1 + 2 * k2 + 2 * k3 + k4)
        kept.append(s)
    return kept if all_ else s


def misses(kind, x, want, steps=ROUNDS):
    """What is wrong at both ends with the unknowns x: the start, the two pulls and the length."""
    order = 2 if kind == 'bend' else 4
    a, p, q, length = x[:order], x[order], x[order + 1], x[order + 2]
    end = run(kind, a, p, q, length, steps)
    missing = [end[order] - 1, end[order + 1]]
    for state, angle, bend in ((a, want['angles'][0], want['bends'][0]), (end, want['angles'][1], want['bends'][1])):
        if order == 2:
            missing.append(state[1] if angle is None else state[0] - angle)
        else:
            missing.append(state[3] if angle is None else state[0] - angle)
            missing.append(state[2] if bend is None else state[1] - bend)
    pull = p * math.cos(a[0]) + q * math.sin(a[0])
    if want['length'] is None:
        missing.append((a[1]**2 if order == 2 else a[2]**2 - 2 * a[1] * a[3]) - pull)
    else:
        missing.append(length - want['length'])
    return np.array(missing)


def newton(kind, x, want, steps=ROUNDS):
    def off(x):
        return misses(kind, x, want, steps)
    for _ in range(30):
        e = off(x)
        size = np.abs(e).max()
        if size < 1e-12:
            return x
        slope = np.array([(off(x + d) - off(x - d)) / (2 * d.max())
                          for d in np.eye(len(x)) * 1e-6]).T
        step = np.linalg.lstsq(slope, -e, rcond=1e-13)[0]
        share = min(1.0, 2.0 / max(1.0, np.abs(step).max()))
        while share > 1e-4 and np.abs(off(x + share * step)).max() > size:
            share /= 2
        x = x + share * step
        if share <= 1e-4 or (size < 1e-10 and np.abs(step).max() < 1e-11):
            break
    return x if np.abs(off(x)).max() < 1e-9 else None


def guess(kind, one, two):
    """The cubic, or the curve of degree 5, over x whose slopes at 0 and 1 are the angles."""
    if kind == 'bend':
        slope = 6 * (one + two)
        first = -4 * one - 2 * two
        q = 2 * slope
        return np.array([one, first, first**2 - q * one, q, 1 + (one * one + two * two) / 15 - one * two / 30])
    d = -2.5 * (one + two)
    first = two - one + d
    q = -48 * d
    return np.array([one, first, 0.0, -12 * d, 24 * first * d - q * one, q, 1 + (one * one + two * two) / 15 - one * two / 30])


def shot(kind, angles, bends, length, detour=0):
    """The unknowns for the ends that are wanted, by steps from ends that hardly turn.

    An S that is longer than it wants to be has three shapes without a pull to any side: an even S, which is a saddle and
    not the least, and an arch to either side. Longer with the last angle at `detour` first, the arch is found."""
    if detour:
        x = shot(kind, [angles[0], detour], bends, length)
        for i in range(1, 41):
            x = newton(kind, x, dict(angles=[angles[0], detour + (angles[1] - detour) * i / 40], bends=bends, length=length),
                       400)
            if x is None:
                raise RuntimeError('the second way does not get back')
        return x
    known = [0.0 if a is None else a for a in angles]
    if kind == 'bend':              # a free end of a batten: the bend is 0 there
        if angles[1] is None:
            known[1] = -known[0] / 2
        if angles[0] is None:
            known[0] = -known[1] / 2
    elif None in angles:            # a circle fits
        known = [k if a is not None else -known[1 - i] for i, (k, a) in enumerate(zip(known, angles))]
    if max(map(abs, known)) == 0:
        raise ValueError('a straight line needs no second way')
    at, step = min(1.0, 0.2 / max(map(abs, known))), 0.1
    scaled = lambda share: [None if a is None else a * share for a in angles]
    x = newton(kind, guess(kind, known[0] * at, known[1] * at), dict(angles=scaled(at), bends=(None, None), length=None))
    if x is None:
        raise RuntimeError('the second way finds no beginning')

    def lead(x, want):
        """From the share 0 to 1 of a change of what is wanted, in steps that get smaller where it is difficult."""
        done, step, before = 0.0, 0.25, None
        while done < 1:
            step = min(step, 1 - done)
            start = x if before is None else x + (x - before[1]) * step / before[0]
            found = newton(kind, start, want(done + step))
            if found is None:
                step /= 2
                if step < 1e-4:
                    raise RuntimeError('the second way does not get there')
                continue
            before, x, done, step = (step, x), found, done + step, step * 1.5
        return x
    x = lead(x, lambda t: dict(angles=scaled(at + (1 - at) * t), bends=(None, None), length=None))
    order = 2 if kind == 'bend' else 4
    if any(b is not None for b in bends):
        own = [x[1], run(kind, x[:order], *x[order:])[1]]
        x = lead(x, lambda t: dict(angles=angles, length=None,
                                   bends=[None if b is None else o + (b - o) * t for b, o in zip(bends, own)]))
    if length is not None:
        x = lead(x, lambda t, first=x[-1]: dict(angles=angles, bends=bends, length=first + (length - first) * t))
    return newton(kind, x, dict(angles=angles, bends=bends, length=length), 400)


def flat(p):
    """The plane of the case as an origin and two unit directions, the distance, and the ends as angles and bends."""
    a, b = (np.array(q, float) for q in p.points)
    far = np.linalg.norm(b - a)
    x = (b - a) / far
    z = np.array(p.up, float)
    y = np.cross(z, x)
    angles, bends = [], []
    for ways, bend in zip(p.ways, p.bends):
        d = np.array(ways[1:], float)
        angles.append(math.atan2(d @ y, d @ x) if ways[0] else None)
        left = None if angles[-1] is None else -math.sin(angles[-1]) * x + math.cos(angles[-1]) * y
        bends.append(float(np.array(bend[1:], float) @ left) if bend[0] else None)
    return a, x, y, z, far, angles, bends


def second(p, all_=False):
    """Length, integral and 200 points at even lengths, by shooting."""
    a, x, y, _z, far, angles, bends = flat(p)
    found = shot(p.kind, angles, [None if b is None else b * far for b in bends], p.length / far if p.length else None,
                 p.detour)
    order = 2 if p.kind == 'bend' else 4
    states = run(p.kind, found[:order], *found[order:], steps=199 * 4, all_=True)
    points = [(a + far * (s[order] * x + s[order + 1] * y)).tolist() for s in states]
    energy = states[-1][order + 2]        # as if the ends stood 1 mm apart
    if all_:
        return points
    result = {'length': found[-1] * far, 'energy': energy, 'way': [c for q in points[::4] for c in q]}
    # The middle of the curve, by Simpson's rule over 796 steps
    shares = np.array([1] + [4, 2] * 397 + [4, 1]) / (3 * 796)
    result['centre'] = (shares @ np.array(points)).tolist()
    return result


def integral(kind, curve):
    """Of the square of the bend, or of its change along the curve, with OpenCascade's derivatives."""
    a, b = curve.FirstParameter(), curve.LastParameter()
    places, shares = np.polynomial.legendre.leggauss(10)
    total, parts = 0.0, 100
    for i in range(parts):
        for t, w in zip(places, shares):
            q, *d = gp_Pnt(), gp_Vec(), gp_Vec(), gp_Vec()
            curve.D3(a + (b - a) * (2 * i + 1 + t) / (2 * parts), q, *d)
            one, two, three = (np.array([v.X(), v.Y(), v.Z()]) for v in d)
            speed, n, m = np.linalg.norm(one), np.cross(one, two), np.cross(one, three)
            if kind == 'bend':
                value = n @ n / speed**6
            else:
                change = m / speed**3 - 3 * n * (one @ two) / speed**5
                value = change @ change / speed**2
            total += w * (b - a) / (2 * parts) * speed * value
    return total


def fair(p):
    if pnt(p.points[0]).IsEqual(pnt(p.points[1]), Precision.Confusion_s()):
        raise Refused('for OpenCascade the two ends are the same point')
    a, x, y, z, far, angles, bends = flat(p)
    # OpenCascade solves with fixed limits in millimetres: the ends stand 10 mm apart meanwhile
    one, two = gp_Pnt2d(0, 0), gp_Pnt2d(10, 0)
    make = FairCurve_Batten if p.kind == 'bend' else FairCurve_MinimalVariation
    batten = built(lambda: make(one, two, 1.0, 0.0))
    for end, (angle, bend) in enumerate(zip(angles, bends)):
        sign = 1 if end == 0 else -1
        order = 0 if angle is None else 1 if bend is None else 2
        getattr(batten, 'SetConstraintOrder%d' % (end + 1))(order)
        if angle is not None:
            getattr(batten, 'SetAngle%d' % (end + 1))(sign * angle)
        if bend is not None:
            getattr(batten, 'SetCurvature%d' % (end + 1))(bend * far / 10)
    batten.SetFreeSliding(p.length == 0)

    def solve():
        code = FairCurve_AnalysisCode.FairCurve_OK
        if not batten.Compute(code, 1000, 1e-9):
            raise Refused('OpenCascade finds no curve')
        plane = gp_Pln(gp_Ax3(gp_Pnt(*a.tolist()), gp_Dir(*z.tolist()), gp_Dir(*x.tolist())))
        curve = GeomAPI.To3d_s(batten.Curve(), plane)
        curve.Scale(gp_Pnt(*a.tolist()), far / 10)
        return curve
    if p.length:
        # The length is set as a share of a length of its own: the secant method finds the right share
        def miss(share):
            batten.SetSlidingFactor(share)
            return told(solve())['length'] / p.length - 1
        old, now = 1.0, 1.01
        before, here = miss(old), miss(now)
        for _ in range(20):
            if abs(here) < 1e-9 or here == before:
                break
            old, now, before = now, now - here * (now - old) / (here - before), here
            here = miss(now)
        if abs(here) > 1e-7:
            raise Refused('OpenCascade does not reach the length')
    curve = solve()
    return dict(told(curve), way=way(curve), energy=integral(p.kind, curve) * far**(1 if p.kind == 'bend' else 3))


NAMES = ['centre', 'box', 'p0', 'p1', 'p2', 'p3', 'p4', 'way']
WHY = 'one polynomial of degree 9 lies beside the smoothest curve; NAME_exact holds ours to the second way'


def given(kind, points, ways, bends, length, up, detour=0):
    row = lambda v: [0, 0, 0, 0] if v is None else [1, *v]
    return dict(kind=kind, points=points, ways=[row(v) for v in ways], bends=[row(v) for v in bends], length=length,
                up=up, detour=detour)


def measured(p):
    """The second way, laid through its 797 points as a spline and measured by OpenCascade."""
    rows, found = second(p, all_=True), second(p)
    places = TColgp_HArray1OfPnt(1, len(rows))
    for i, q in enumerate(rows):
        places.SetValue(i + 1, pnt(q))
    maker = GeomAPI_Interpolate(places, False, 1e-9)
    maker.Perform()
    curve = maker.Curve()
    return dict(told(curve), way=way(curve), energy=found['energy'])


def drawn(points, base, size):
    """The way through points of the second way, drawn as a bar."""
    return CHORDS + 'bar([for (q = %r) (q - %r) / %r]);' % (points, list(base), size)


def cases(name, why, kind, points, ways, bends=(None, None), length=0, up=(0, 0, 1), wide=None, formula=None,
          refuses=None, base=(0, 0, 0), size=1, detour=0):
    """One case, or two where OpenCascade's polynomial does not reach the smoothest curve: then `wide` says by how much,
    as a share of the length, in millimetres for places, and for the integral."""
    numbers = given(kind, points, ways, bends, length, list(up), detour)
    plain = tuple(base) == (0, 0, 0) and size == 1
    p = type('Given', (), numbers)
    found = (formula or second)(p)
    second_way = dict(formula=lambda _p: found)
    if 'way' in found and not formula:
        rows = second(p, all_=True)
        second_way.update(scad=drawn(rows, base, size), scad_is=bar if plain else bar_length(size))
    else:
        second_way.update(no_scad='it finds no smoothest curve')
    if refuses:
        return [Case(name, why + ' (%s; it measures the second way)' % refuses, numbers, occt=measured, **second_way)]
    if not wide:
        return [Case(name, why, numbers, occt=fair, **second_way)]
    wider = dict({n: wide[1] for n in NAMES}, length=wide[0], energy=wide[2])
    return [Case(name, why, numbers, occt=fair, no_scad='see %s_exact' % name, wider=wider,
                 wider_why=WHY.replace('NAME', name)),
            Case(name + '_exact', why + '; the second way, which OpenCascade only measures', numbers, occt=measured, **second_way)]


def refused(name, why, kind, points, ways, bends=(None, None), length=0, up=(0, 0, 1)):
    return [Case(name, why, given(kind, points, ways, bends, length, list(up)), occt=fair,
                 no_scad='only OpenCascade can refuse', refused=True)]


def turned(a):
    return [math.cos(a), math.sin(a), 0]


def bent(a, k):
    """A bend of k, to the left when above 0, at an end with the direction a."""
    return [-math.sin(a) * k, math.cos(a) * k, 0]


A, B = [0, 0, 0], [10, 0, 0]
AB = [A, B]


def circle(angle, radius_of=10):
    """The arc over the chord 10 that begins at an angle to it, in closed form."""
    r = radius_of / 2 / math.sin(angle)
    n = 200
    spots = [angle - 2 * angle * i / (n - 1) for i in range(n)]
    way_ = [x for a in spots for x in (r * (math.sin(angle) - math.sin(a)), r * (math.cos(a) - math.cos(angle)), 0.0)]
    return lambda p: {'length': 2 * r * angle, 'energy': 0.0, 'way': way_}


def straight(p):
    return {'length': 10.0, 'energy': 0.0, 'way': [x for i in range(200) for x in (10 * i / 199, 0.0, 0.0)]}


# A plane that stands askew in space, with two directions in it
U, V = [2 / 3, 2 / 3, 1 / 3], [-2 / 3, 1 / 3, 2 / 3]
W = [1 / 3, -2 / 3, 2 / 3]


def askew(q, far=(5, -3, 8)):
    return [q[0] * u + q[1] * v + f for u, v, f in zip(U, V, far)]


def way_askew(a):
    return askew(turned(a), (0, 0, 0))


CASES = [case for some in [
    cases('bend_arch', 'a thin batten that is held at even angles', 'bend', AB, (turned(0.5), turned(-0.5))),
    cases('bend_s', 'the same direction at both ends: an S', 'bend', AB, (turned(0.5), turned(0.5))),
    cases('bend_uneven', 'a steep and a flat end', 'bend', AB, (turned(1), turned(-0.2))),
    cases('bend_high', 'ends that stand nearly upright', 'bend', AB, (turned(1.5), turned(-1.5)), wide=(0.0007, 0.012, 0.0003)),
    cases('bend_high_s', 'a high S', 'bend', AB, (turned(1.5), turned(1.5)), wide=(2e-05, 0.0003, 0.0002)),
    cases('bend_free_end', 'the last end chooses its direction and does not bend there', 'bend', AB, (turned(0.5), None)),
    cases('bend_line', 'both directions along the line', 'bend', AB, (turned(0), turned(0)), formula=straight),
    cases('bend_longer', 'a batten that is longer than it wants to be', 'bend', AB, (turned(0.5), turned(-0.5)),
          length=12, wide=(1e-05, 0.006, 0.005)),
    cases('bend_little_longer', 'only a little longer', 'bend', AB, (turned(0.5), turned(-0.5)), length=10.6),
    cases('bend_s_longer', 'an S that is longer than it wants to be', 'bend', AB, (turned(0.5), turned(0.5)), length=12,
          detour=0.9,
          refuses='FairCurve_Batten finds no curve of this length'),
    cases('bend_askew', 'in a plane that stands askew', 'bend', [askew(A), askew(B)], (way_askew(0.5), way_askew(-0.4)),
          up=W),
    cases('bend_tiny', 'the ends 0.01 mm apart', 'bend', [A, [0.01, 0, 0]], (turned(0.5), turned(-0.5)), size=1e-3),
    cases('bend_huge', 'the ends 10 m apart', 'bend', [A, [1e4, 0, 0]], (turned(0.5), turned(-0.5)), size=1e3),
    cases('bend_far_away', 'ten metres away from the origin', 'bend', [[1e4, -1e4, 5e3], [10010, -1e4, 5e3]],
          (turned(0.5), turned(-0.5)), base=(1e4, -1e4, 5e3)),
    cases('change_circle', 'even angles give a circle', 'change', AB, (turned(0.5), turned(-0.5)), formula=circle(0.5)),
    cases('change_circle_high', 'nearly a half circle', 'change', AB, (turned(1.5), turned(-1.5)), formula=circle(1.5)),
    cases('change_s', 'the same direction at both ends', 'change', AB, (turned(0.5), turned(0.5)), wide=(0.00013, 0.002, 0.004)),
    cases('change_uneven', 'a steep and a flat end', 'change', AB, (turned(1), turned(-0.2)), wide=(0.0011, 0.02, 0.02)),
    cases('change_free_end', 'one direction alone: a circle fits', 'change', AB, (turned(0.5), None),
          formula=circle(0.5)),
    cases('change_line', 'both directions along the line', 'change', AB, (turned(0), turned(0)), formula=straight),
    cases('change_bend', 'a given bend at the first end', 'change', AB, (turned(0.5), turned(0.3)),
          (bent(0.5, -0.2), None), wide=(5e-05, 0.0025, 0.002)),
    cases('change_bends', 'given bends at both ends', 'change', AB, (turned(0.5), turned(0.3)),
          (bent(0.5, -0.2), bent(0.3, 0.1)), wide=(7e-05, 0.0025, 0.01)),
    cases('change_bends_zero', 'an arch whose ends run out straight', 'change', AB, (turned(0.5), turned(-0.3)),
          (bent(0.5, 0), bent(-0.3, 0)), wide=(0.0008, 0.017, 0.06)),
    cases('change_longer', 'a little longer than the circle', 'change', AB, (turned(0.5), turned(-0.5)), length=10.5),
    cases('change_askew', 'in a plane that stands askew', 'change', [askew(A), askew(B)],
          (way_askew(0.5), way_askew(-0.4)), up=W, wide=(1e-05, 0.0002, 1e-05)),
    cases('change_tiny', 'the ends 0.01 mm apart', 'change', [A, [0.01, 0, 0]], (turned(0.5), turned(-0.4)), size=1e-3),
    cases('change_huge', 'the ends 10 m apart', 'change', [A, [1e4, 0, 0]], (turned(0.5), turned(-0.4)), size=1e3,
          wide=(1e-05, 0.25, 1e-05)),
    refused('one_place', 'both ends in one place', 'bend', [A, A], (turned(0.5), turned(-0.5))),
    refused('one_place_change', 'both ends in one place', 'change', [A, A], (turned(0.5), turned(-0.5))),
    refused('turned_back', 'both directions turn far away: longer is always better', 'bend', AB,
            (turned(2.5), turned(-2.5))),
] for case in some]
