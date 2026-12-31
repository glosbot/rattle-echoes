# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Rounding given by the chord: the straight distance between the two contacts is `chord`, not the radius.

At an edge where the faces make the angle t on the ball's side (in the material for an outer edge, outside it for an
inner one) the radius is r = chord / (2 cos(t/2)). Each edge has its own angle and so its own radius.

Every case has `turn` = [ax, ay, az, degrees] and `at` = [x, y, z]: the body as described here is turned about the axis
(ax, ay, az) through the origin, then moved by `at`. The word `kind` says which body and which edges:

wedge: a prism along y, 0 <= y <= l; in (x, z) the trapezoid (0, 0), (w - h*cot t, 0), (w, h), (0, h). The edge along
  y through (x, z) = (w, h), where the angle in the material is t.
several: the polygon `outline` in (x, y), 0 <= z <= height; the upright edges through the corners whose numbers
  (from 0) `corners` lists, all in one step.
inner: a prism along y of the polygon `outline` in (x, z); the inner edge through the corner number `corner`.
rim: a cylinder of radius `radius`, 0 <= z <= h; the upper rim.
cone_rim: a truncated cone, radius `radius` at z = 0 and `top` at z = h; the upper rim.
foot: a plate |x|, |y| <= pw/2, 0 <= z <= th, with a truncated cone about the z axis on it, radius `radius` at z = th and
  `top` at z = th + h (top = radius: a cylinder pin); the inner edge at its foot.
slanted: the cylinder of radius `radius` about the z axis from z = 0 up to the plane z = h + slope*x; the rim along the
  ellipse. There the angle and so the radius change from place to place: the ball at the azimuth f (of its centre) has
  r = chord / |n1 - n2|, n1 the radial direction at f and n2 the normal of the plane, and it touches both faces.
  The rounding is, at each place, the arc of the ball at rest there, from one contact to the other around its centre.
  That is how the kernel describes a radius that changes (`Radius::Along`). The envelope of the rolling ball lies up to
  0.00044 mm further out and leaves 0.028 mm3 more; it is a different, equally sound definition.
wedge with chord too large or 0: refused.

OpenCascade: BRepFilletAPI with the radius from the formula. It has no chord: for slanted its radius law along the
ellipse gives a different body (1.5 mm3, 3e-4 of the volume, because it does not keep the chord), so it does not judge
that case. OpenSCAD: the rounded outline; for slanted the hull() of the arcs. Formula for slanted: the surface of the
arcs integrated numerically (Gauss along the arcs, evenly around).
"""
import math
from math import pi

import numpy as np

from judge import Case
from occt import box, common, cut, cylinder, edges, fillet, join, near
import occt
from ops.roundings_rules_help import (Outline, plain, rounded, place, scad_place, spandrel, along_y, scad_along_y,
                                      turned_body, scad_turned, fillet_radii, refuse, solid_of)


def angle(pts, i):
    """The angle at a corner between its two sides, 0 to pi: on the ball's side."""
    p, a, b = np.array(pts[i], float), np.array(pts[i - 1], float), np.array(pts[(i + 1) % len(pts)], float)
    u, v = a - p, b - p
    return math.acos(float(np.clip(u @ v / np.linalg.norm(u) / np.linalg.norm(v), -1, 1)))


def radius_at(chord, t):
    return chord / (2 * math.cos(t / 2))


def radii(p, pts, corners):
    return {i: radius_at(p.chord, angle(pts, i)) for i in corners}


def convex(pts, i):
    a, p, b = pts[i - 1], pts[i], pts[(i + 1) % len(pts)]
    area = sum(pts[k - 1][0] * pts[k][1] - pts[k][0] * pts[k - 1][1] for k in range(len(pts)))
    return ((p[0] - a[0]) * (b[1] - p[1]) - (p[1] - a[1]) * (b[0] - p[0])) * area > 0


def changed_area(p, pts, corners):
    """The area of the polygon after its corners are rounded."""
    total = abs(sum(pts[k - 1][0] * pts[k][1] - pts[k][0] * pts[k - 1][1] for k in range(len(pts)))) / 2
    for i in corners:
        t = angle(pts, i)
        total += spandrel(radius_at(p.chord, t), t) * (-1 if convex(pts, i) else 1)
    return total


def case(name, why, shape, scad, formula, kind, turn=(0, 0, 1, 0), at=(0, 0, 0), **given):
    given = dict(kind=kind, **given, turn=list(turn), at=list(at))
    p = type('P', (), given)
    return Case(name, why, given, occt=lambda p: place(shape(p), p), scad=scad_place(scad(p)), formula=formula)


# ---- a wedge ----

def trapezoid(p):
    return [(0, 0), (p.w - p.h / math.tan(math.radians(p.t)), 0), (p.w, p.h), (0, p.h)]


def wedge_shape(p):
    pts = trapezoid(p)
    r = radius_at(p.chord, angle(pts, 2))
    if r / math.tan(angle(pts, 2) / 2) > min(math.dist(pts[1], pts[2]), p.w):
        refuse('the contacts would lie beside the faces')
    body = along_y(plain(pts), 0, p.l)
    return fillet(body, r, edges(body, lambda x, y, z: near(x, p.w) and near(z, p.h) and not near(y, 0, 1e-3)))


def wedge(name, why, t, chord=4, w=20, h=12, l=30, **more):
    return case(name, why, wedge_shape,
                lambda p: scad_along_y(rounded(trapezoid(p), radii(p, trapezoid(p), [2])), 0, p.l),
                lambda p: {'volume': changed_area(p, trapezoid(p), [2]) * p.l, 'bodies': 1, 'faces': 7, 'edges': 13},
                'wedge', t=t, chord=chord, w=w, h=h, l=l, **more)


# ---- several edges of a prism along z ----

def several_shape(p):
    body = occt.extrude(occt.polygon(p.outline), p.height)
    chosen = []
    for i in p.corners:
        x, y = p.outline[int(i)]
        e, = edges(body, lambda a, b, c: near(a, x) and near(b, y) and near(c, p.height / 2))
        chosen.append((e, radius_at(p.chord, angle(p.outline, int(i)))))
    return fillet_radii(body, chosen)


def several_scad(p):
    cs = [int(i) for i in p.corners]
    return 'linear_extrude(height) %s' % rounded(p.outline, radii(p, p.outline, cs)).polygon()


def several_case():
    corner = 20 / math.tan(math.radians(60))
    return case('several_angles', 'Edges of 60, 90, 90 and 120 degrees in one step: each gets its own radius.',
                several_shape, several_scad,
                lambda p: {'volume': changed_area(p, p.outline, p.corners) * p.height, 'bodies': 1, 'faces': 10},
                'several', outline=[[0, 0], [40, 0], [40, 20], [corner, 20]], corners=[0, 1, 2, 3], height=15, chord=3)


# ---- inner edges ----

def inner_shape(p):
    body = along_y(plain(p.outline), 0, p.l)
    x, z = p.outline[int(p.corner)]
    chosen = edges(body, lambda a, b, c: near(a, x) and near(c, z) and near(b, p.l / 2))
    return fillet(body, radius_at(p.chord, angle(p.outline, int(p.corner))), chosen)


def inner_case(name, why, outline, corner, chord, l):
    return case(name, why, inner_shape,
                lambda p: scad_along_y(rounded(p.outline, radii(p, p.outline, [int(p.corner)])), 0, p.l),
                lambda p: {'volume': changed_area(p, p.outline, [int(p.corner)]) * p.l, 'bodies': 1,
                           'faces': len(p.outline) + 3}, 'inner', outline=outline, corner=corner, chord=chord, l=l)


# ---- rims ----

def rim_outline(p):
    return [(0, 0), (p.radius, 0), (getattr(p, 'top', p.radius), p.h), (0, p.h)]


def rim_shape(p):
    pts = rim_outline(p)
    body = turned_body(plain(pts))
    chosen = edges(body, lambda x, y, z: near(z, p.h) and near(math.hypot(x, y), pts[2][0], 1e-4))
    return fillet(body, radius_at(p.chord, angle(pts, 2)), chosen)


def rim_formula(faces, edges_):
    def formula(p):
        pts = rim_outline(p)
        out = rounded(pts, radii(p, pts, [2]))
        return {'volume': 2 * pi * out.moments()[1], 'bodies': 1, 'faces': faces, 'edges': edges_}
    return formula


def rim_case(name, why, kind, **given):
    return case(name, why, rim_shape, lambda p: scad_turned(rounded(rim_outline(p), radii(p, rim_outline(p), [2]))),
                rim_formula(4, 1), kind, **given)


# ---- the foot of a pin or cone on a plate ----

def foot_profile(p, low):
    """(radius, z) of the pin, down into the plate, with the flare of its foot beside it."""
    return [(0, low), (p.radius + 8, low), (p.radius + 8, p.th), (p.radius, p.th), (p.top, p.th + p.h), (0, p.th + p.h)]


def foot_shape(p):
    pin = turned_body(plain([(0, p.th), (p.radius, p.th), (p.top, p.th + p.h), (0, p.th + p.h)]))
    body = join(box((p.pw, p.pw, p.th), (-p.pw / 2, -p.pw / 2, 0)), pin)
    t = angle(foot_profile(p, 0), 3)
    chosen = edges(body, lambda x, y, z: near(z, p.th) and near(math.hypot(x, y), p.radius, 1e-4))
    return fillet(body, radius_at(p.chord, t), chosen)


def foot_round(p):
    """The profile of the pin with its foot rounded; it goes 0.02 into the plate, as far out as the ball touches."""
    t = angle(foot_profile(p, 0), 3)
    r = radius_at(p.chord, t)
    reach = r / math.tan(t / 2)
    pts = [(0, p.th - 0.02), (p.radius + reach, p.th - 0.02), (p.radius + reach, p.th), (p.radius, p.th),
           (p.top, p.th + p.h), (0, p.th + p.h)]
    u = ((p.top - p.radius), p.h)
    size = math.hypot(*u)
    touch = (p.radius + reach * u[0] / size, p.th + reach * u[1] / size)
    centre = (p.radius + reach, p.th + r)
    out = Outline(pts[0]).line(pts[1]).line(pts[2]).arc(centre, touch, False).line(pts[4]).line(pts[5])
    return out


def foot_formula(p):
    t = angle(foot_profile(p, 0), 3)
    reach = radius_at(p.chord, t) / math.tan(t / 2)
    # The plate, and the turned profile without the 0.02 that lie in the plate.
    low = 0.02 * pi * (p.radius + reach) ** 2
    return {'volume': p.pw ** 2 * p.th + 2 * pi * foot_round(p).moments()[1] - low, 'bodies': 1, 'faces': 9,
            'edges': 13}


def foot_case(name, why, **given):
    return case(name, why, foot_shape,
                lambda p: 'union() {\ntranslate([-pw / 2, -pw / 2, 0]) cube([pw, pw, th]);\n%s\n}' %
                scad_turned(foot_round(p)), foot_formula, 'foot', **given)


# ---- a cylinder cut by a slanted plane ----

def arcs(R, h, k, w, N=256, M=32):
    """Volume and area of the cylinder whose rim is rounded by the arcs of the balls at rest."""
    m = math.hypot(1, k)
    phi = 2 * np.pi * np.arange(N) / N
    n1 = np.stack([np.cos(phi), np.sin(phi), 0 * phi], 1)
    n2 = np.array([-k, 0, 1]) / m
    r = w / np.sqrt(2 + 2 * k * np.cos(phi) / m)
    c = (R - r)[:, None] * n1
    c[:, 2] = h + k * c[:, 0] - r * m

    def slope(a):
        """The derivative around, of a function that is known evenly around."""
        waves = 1j * np.fft.fftfreq(N, 1 / N).reshape((-1,) + (1,) * (a.ndim - 1))
        return np.real(np.fft.ifft(waves * np.fft.fft(a, axis=0), axis=0))

    psi = np.arccos(n1 @ n2)[:, None]
    t, weight = np.polynomial.legendre.leggauss(M)
    s, weight = (t[None, :] + 1) / 2, weight / 2
    a, b = n1[:, None, :], n2[None, None, :]
    e = (np.sin((1 - s) * psi)[..., None] * a + np.sin(s * psi)[..., None] * b) / np.sin(psi)[..., None]
    along = psi[..., None] * (np.cos(s * psi)[..., None] * b - np.cos((1 - s) * psi)[..., None] * a)
    along = r[:, None, None] * along / np.sin(psi)[..., None]
    x = c[:, None, :] + r[:, None, None] * e
    normal = np.cross(slope(x), along)
    step = 2 * np.pi / N
    volume = (x[..., 2] * normal[..., 2] * weight).sum() * step
    area = (np.linalg.norm(normal, axis=2) * weight).sum() * step
    top = c + r[:, None] * n2
    rise = slope(top[:, 1])
    volume += ((h * top[:, 0] + k * top[:, 0]**2 / 2) * rise).sum() * step
    area += m * (top[:, 0] * rise).sum() * step + R * c[:, 2].sum() * step + math.pi * R * R
    return float(volume), float(area)


SLANTED = """m = sqrt(1 + slope * slope);
n = $fn; nt = $fn / 2;
function rad(f) = chord / sqrt(2 + 2 * slope * cos(f) / m);
function centre(f) = [(radius - rad(f)) * cos(f), (radius - rad(f)) * sin(f),
    h + slope * (radius - rad(f)) * cos(f) - rad(f) * m];
// Directions from the radial one at the azimuth f to the normal of the plane.
function toward(f, t) = let (a = [cos(f), sin(f), 0], b = [-slope / m, 0, 1 / m], w = acos(a * b))
    (sin((1 - t) * w) * a + sin(t * w) * b) / sin(w);
pts = concat([for (i = [0 : 2 * n - 1]) [radius * cos(180 * i / n), radius * sin(180 * i / n), 0]],
    [for (i = [0 : 2 * n - 1], l = [0 : nt]) let (f = 180 * i / n)
        centre(f) + rad(f) * toward(f, l / nt)]);
// The hull takes the corners only; the faces given here mean nothing.
hull() polyhedron(pts, [for (i = [0 : 3 : len(pts) - 3]) [i, i + 1, i + 2]]);"""


def slanted_formula(p):
    volume, area = arcs(p.radius, p.h, p.slope, p.chord)
    return {'volume': volume, 'area': area, 'bodies': 1}


def slanted_case():
    given = dict(kind='slanted', radius=10, h=18, slope=0.5, chord=3, turn=[0, 0, 1, 0], at=[0, 0, 0])
    return Case('slanted', 'A rim along an ellipse: the angle and the radius change from place to place.', given,
                no_occt='its radius law along an ellipse does not keep the chord; the volume is 1.5 mm3 (3e-4) off',
                scad='module slanted_() {\n%s\n}\n%s' % (SLANTED, scad_place('slanted_();')), formula=slanted_formula)


def refused(name, why, **given):
    return Case(name, why, dict(kind='wedge', **given, turn=[0, 0, 1, 0], at=[0, 0, 0]), occt=wedge_shape,
                refused=True)


CORNER120 = [[0, 0], [40, 0], [40, 8], [20, 8], [14, 8 + 6 * math.sqrt(3)], [0, 8 + 6 * math.sqrt(3)]]

CASES = [
    wedge('edge_90', 'A right angle: r = chord / sqrt 2.', 90),
    wedge('edge_60', 'A sharp edge of 60 degrees: r = chord / (2 cos 30).', 60),
    wedge('edge_120', 'A blunt edge of 120 degrees: r = chord.', 120),
    wedge('turned', 'An edge of 75 degrees on a body turned in space.', 75, chord=2.5, turn=(1, 2, -1, 65),
          at=(-4, 6, 1)),
    several_case(),
    inner_case('inner_90', 'An inner right edge.', [[0, 0], [30, 0], [30, 8], [8, 8], [8, 25], [0, 25]], 3, 5, 20),
    inner_case('inner_120', 'An inner edge with 120 degrees outside the material.', CORNER120, 3, 4, 20),
    rim_case('cylinder_rim', 'The rim of a cylinder.', 'rim', radius=10, h=14, chord=3),
    rim_case('cone_rim', 'The upper rim of a truncated cone, where the angle is not a right one.', 'cone_rim',
             radius=14, top=9, h=10, chord=3),
    foot_case('pin_foot', 'The foot of a pin on a plate.', pw=40, th=6, radius=8, top=8, h=10, chord=4),
    foot_case('cone_foot', 'The foot of a cone on a plate: more than 90 degrees outside the material.', pw=40, th=6,
              radius=10, top=6, h=10, chord=3),
    slanted_case(),
    refused('chord_zero', 'A chord of 0.', t=90, chord=0, w=20, h=12, l=30),
    refused('chord_too_wide', 'A chord of 30 on faces of 20 and 12.', t=90, chord=30, w=20, h=12, l=30),
]
