# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Writes what OpenCascade says about random curves and surfaces, for tests/occ.rs.

    python -I occ.py              the 200 cases per kind that lie in git (tests/occ)
    python -I occ.py 10000        the full tables (out/occ), about a minute

One file per kind, rows of 46 numbers (little-endian f64); NaN where OpenCascade has no answer:
frame (origin, x, y, z), two sizes, u, v, p; then of OpenCascade the point at u and v, its derivatives by u, v, uu, uv
and vv, the normal, the point nearest to p; then the nearest point computed with 60 digits, which tells who is right
when the two differ. Curves have t in place of u, and the tangent in place of the normal.
"""
import math
import pathlib
import random
import struct
import sys
from decimal import Decimal as D, localcontext

import numpy
from OCP.ElCLib import ElCLib
from OCP.ElSLib import ElSLib
from OCP.Geom import (Geom_Circle, Geom_ConicalSurface, Geom_CylindricalSurface, Geom_Ellipse, Geom_Line, Geom_Plane,
                      Geom_SphericalSurface, Geom_ToroidalSurface)
from OCP.GeomAPI import GeomAPI_ProjectPointOnCurve, GeomAPI_ProjectPointOnSurf
from OCP.GeomLProp import GeomLProp_SLProps
from OCP.gp import (gp_Ax2, gp_Ax3, gp_Circ, gp_Cone, gp_Cylinder, gp_Dir, gp_Elips, gp_Lin, gp_Pln, gp_Pnt, gp_Sphere,
                    gp_Torus, gp_Vec)

HERE = pathlib.Path(__file__).resolve().parent
NONE = [math.nan] * 3
TURN = 2 * math.pi


def xyz(thing):
    return [thing.X(), thing.Y(), thing.Z()]


def small(rng, low, high):
    """Every power of ten equally often, either sign."""
    return rng.choice((-1, 1)) * 10 ** rng.uniform(low, high)


# Exact answers. A point is given by its coordinates in the frame.

def series(x, term, k):
    total = D(0)
    while abs(term) > D(10) ** -65:
        total += term
        k += 2
        term *= -x * x / (k * (k - 1))
    return total


def sin(x):
    return series(D(x), D(x), 1)


def cos(x):
    return series(D(x), D(1), 0)


def on_circle(x, y, radius):
    out = (x * x + y * y).sqrt()
    return (x * radius / out, y * radius / out) if out else (radius, D(0))


def nearest_line(size, x, y, z):
    return D(0), D(0), z


def nearest_plane(size, x, y, z):
    return x, y, D(0)


def nearest_circle(size, x, y, z):
    return *on_circle(x, y, D(size[0])), D(0)


def nearest_cylinder(size, x, y, z):
    return *on_circle(x, y, D(size[0])), z


def nearest_sphere(size, x, y, z):
    radius, length = D(size[0]), (x * x + y * y + z * z).sqrt()
    return tuple(c * radius / length for c in (x, y, z)) if length else (radius, D(0), D(0))


def nearest_cone(size, x, y, z):
    """The nearer foot on the two lines that the plane through the axis and the point has in common with the cone."""
    radius, s, c = D(size[0]), sin(size[1]), cos(size[1])
    out, feet = (x * x + y * y).sqrt(), []
    for side in (1, -1):
        along = (side * out - radius) * s + z * c
        r, h = radius + along * s, along * c
        feet.append(((side * out - r) ** 2 + (z - h) ** 2, side * r, h))
    _, r, h = min(feet, key=lambda foot: foot[0])
    return *on_circle(x, y, r), h


def nearest_torus(size, x, y, z):
    major, minor = map(D, size)
    out, feet = (x * x + y * y).sqrt(), []
    for side in (1, -1):
        beside, height = on_circle(side * out - major, z, minor)
        r = major + beside
        feet.append(((side * out - r) ** 2 + (z - height) ** 2, side * r, height))
    _, r, h = min(feet, key=lambda foot: foot[0])
    return *on_circle(x, y, r), h


ANGLES = numpy.linspace(0, TURN, 1440, endpoint=False)
UNIT = numpy.cos(ANGLES), numpy.sin(ANGLES)


def nearest_ellipse(size, x, y, z):
    """Newton's method for cos and sin, from every low place among 1440 points."""
    a, b = map(D, size)
    far = (float(a) * UNIT[0] - float(x)) ** 2 + (float(b) * UNIT[1] - float(y)) ** 2
    feet = []
    for i in numpy.flatnonzero((far <= numpy.roll(far, 1)) & (far <= numpy.roll(far, -1))):
        c, s = D(float(UNIT[0][i])), D(float(UNIT[1][i]))
        for _ in range(400):
            f, g = (a * a - b * b) * c * s - a * x * s + b * y * c, c * c + s * s - 1
            fc, fs, gc, gs = (a * a - b * b) * s + b * y, (a * a - b * b) * c - a * x, 2 * c, 2 * s
            det = fc * gs - fs * gc
            if not det:
                break
            dc, ds = (f * gs - fs * g) / det, (fc * g - f * gc) / det
            c, s = c - dc, s - ds
            if abs(dc) + abs(ds) < D(10) ** -40:
                break
        length = (c * c + s * s).sqrt()
        c, s = c / length, s / length
        feet.append(((a * c - x) ** 2 + (b * s - y) ** 2, a * c, b * s))
    _, x, y = min(feet, key=lambda foot: foot[0])
    return x, y, D(0)


def exact(nearest, frame, size, p):
    with localcontext() as context:
        context.prec = 60
        origin, *axes = ([D(c) for c in frame[i:i + 3]] for i in (0, 3, 6, 9))
        away = [D(a) - b for a, b in zip(p, origin)]
        local = nearest(size, *(sum(a * b for a, b in zip(away, axis)) for axis in axes))
        return [float(origin[i] + sum(c * axis[i] for c, axis in zip(local, axes))) for i in range(3)]


# Random cases

def random_frame(rng):
    reach = rng.choice((0, 10, 300, 3000))
    origin = gp_Pnt(*(rng.uniform(-reach, reach) for _ in range(3)))
    if rng.random() < 0.3:
        axes = [(1, 0, 0), (0, 1, 0), (0, 0, 1)]
        rng.shuffle(axes)
        z, x = (gp_Dir(*(c * rng.choice((-1, 1)) for c in axis)) for axis in axes[:2])
    else:
        z, x = (gp_Dir(*(rng.gauss(0, 1) for _ in range(3))) for _ in range(2))
    return gp_Ax3(origin, z, x)


def length(rng):
    return 10 ** rng.uniform(math.log10(0.2), math.log10(1500))


def random_size(rng, kind):
    if kind == 'ellipse':
        major = length(rng)
        return [major, major * rng.choice((1, 0.999, rng.uniform(0.3, 1), rng.uniform(0.01, 0.3)))]
    if kind == 'cone':
        degrees = rng.choice((45, 30, 59, rng.uniform(1, 89), rng.uniform(0.01, 1)))
        return [rng.choice((0, length(rng), length(rng))), math.radians(degrees) * rng.choice((-1, 1))]
    if kind == 'torus':
        major = length(rng)
        return [major, major * rng.choice((rng.uniform(0.01, 0.9), rng.uniform(0.9, 0.999), rng.uniform(1.001, 5)))]
    return [length(rng), 0] if kind in ('circle', 'cylinder', 'sphere') else [0, 0]


def random_place(rng, kind, size):
    """Parameters u and v; now and then a quarter turn, a pole or the tip."""
    special = rng.random() < 0.2
    turn = rng.randrange(-4, 5) * math.pi / 2 if special else rng.uniform(-TURN, TURN)
    height = small(rng, -3, 3.4)
    if kind == 'line':
        return height, 0
    if kind == 'plane':
        return height, small(rng, -3, 3.4)
    if kind == 'sphere':
        return turn, rng.choice((-1, 0, 1)) * math.pi / 2 if special else rng.uniform(-math.pi / 2, math.pi / 2)
    if kind == 'torus':
        return turn, rng.randrange(-4, 5) * math.pi / 2 if special else rng.uniform(-TURN, TURN)
    if kind == 'cone':
        tip = -size[0] / math.tan(size[1])
        return turn, rng.choice((tip, tip + small(rng, -9, 0), 0)) if special else rng.choice((tip, 0)) + height
    return turn, height


def random_point(rng, number, kind, size, frame, place):
    """The point whose nearest one is asked for. `place` is a point of the shape."""
    origin, x, y, z = (numpy.array(frame[i:i + 3]) for i in (0, 3, 6, 9))
    span = max(size[0], size[1] if kind == 'torus' else 0, 1)
    shift = numpy.array([rng.gauss(0, 1) for _ in range(3)])
    shift /= numpy.linalg.norm(shift)
    way = number % 10
    if way < 3:         # near the shape
        p = place + shift * small(rng, -9, 1)
    elif way == 3:      # around it
        p = origin + shift * rng.uniform(0, 3 * span)
    elif way == 4:      # in the cabinet
        p = numpy.array([rng.uniform(-3000, 3000) for _ in range(3)])
    elif way == 5:      # next to the axis
        p = origin + z * rng.uniform(-3 * span, 3 * span) + shift * small(rng, -12, -2)
    elif way == 6:      # on the axis, as far as numbers allow
        p = origin + z * (rng.choice((0, 1, rng.uniform(-3 * span, 3 * span))))
    elif way == 7:      # next to the place where the nearest point jumps
        turn, tiny = rng.uniform(0, TURN), small(rng, -12, -1) * shift
        if kind == 'cone':
            p = origin - z * (size[0] / math.tan(size[1])) + tiny
        elif kind == 'torus':
            p = origin + (x * math.cos(turn) + y * math.sin(turn)) * size[0] + tiny
        elif kind == 'ellipse':
            focus = size[0] ** 2 - size[1] ** 2
            p = origin + x * (focus / size[0] * math.cos(turn) ** 3) + y * (focus / size[1] * math.sin(turn) ** 3) + tiny
        else:
            p = origin + tiny
    elif way == 8:      # on the shape
        p = place
    else:               # inside, or on the other side of the tip
        p = origin + (place - origin) * rng.uniform(-1, 1)
    return [float(c) for c in p]


# OpenCascade's answers

def curve(kind, axes, size):
    if kind == 'line':
        thing = gp_Lin(axes.Location(), axes.Direction())
        return thing, Geom_Line(thing)
    axes = axes.Ax2()
    if kind == 'circle':
        thing = gp_Circ(axes, size[0])
        return thing, Geom_Circle(thing)
    thing = gp_Elips(axes, *size)
    return thing, Geom_Ellipse(thing)


def surface(kind, axes, size):
    if kind == 'plane':
        thing = gp_Pln(axes)
        return thing, Geom_Plane(thing)
    if kind == 'cone':
        thing = gp_Cone(axes, size[1], size[0])
        return thing, Geom_ConicalSurface(thing)
    simple, whole = {'cylinder': (gp_Cylinder, Geom_CylindricalSurface), 'sphere': (gp_Sphere, Geom_SphericalSurface),
                     'torus': (gp_Torus, Geom_ToroidalSurface)}[kind]
    thing = simple(axes, *size) if kind == 'torus' else simple(axes, size[0])
    return thing, whole(thing)


def answers(kind, axes, size, u, v, choose):
    """The numbers of OpenCascade; `choose` makes the point p from the one at u and v."""
    at = gp_Pnt()
    a, b, c, d, e = (gp_Vec() for _ in range(5))
    if kind in ('line', 'circle', 'ellipse'):
        thing, whole = curve(kind, axes, size)
        whole.D2(u, at, a, c)
        steps, normal = [a, b, c, d, e], xyz(gp_Dir(a))
        p = choose(xyz(at))
        search = GeomAPI_ProjectPointOnCurve(gp_Pnt(*p), whole)
        direct = ElCLib.Value_s(ElCLib.Parameter_s(thing, gp_Pnt(*p)), thing) if kind != 'ellipse' else None
    else:
        thing, whole = surface(kind, axes, size)
        slant = math.cos(size[1]) if kind == 'cone' else 1       # its v runs along the slope, ours along the axis
        whole.D2(u, v / slant, at, a, b, c, e, d)
        steps = [a, b / slant, c, d / slant, e / slant ** 2]
        look = GeomLProp_SLProps(whole, u, v / slant, 1, 1e-9)
        normal = xyz(look.Normal()) if look.IsNormalDefined() else NONE
        p = choose(xyz(at))
        search = GeomAPI_ProjectPointOnSurf(gp_Pnt(*p), whole)
        direct = ElSLib.Value_s(*ElSLib.Parameters_s(thing, gp_Pnt(*p)), thing)
    found = [direct] if direct else []
    if search.NbPoints():
        found.append(search.NearestPoint())
    nearest = min((xyz(q) for q in found), key=lambda q: math.dist(p, q), default=NONE)
    return [*p, *xyz(at), *(c for step in steps for c in xyz(step)), *normal, *nearest]


KINDS = {'line': nearest_line, 'circle': nearest_circle, 'ellipse': nearest_ellipse, 'plane': nearest_plane,
         'cylinder': nearest_cylinder, 'cone': nearest_cone, 'sphere': nearest_sphere, 'torus': nearest_torus}


def main(count=200):
    folder = HERE / 'occ' if count == 200 else HERE.parent / 'out' / 'occ'
    folder.mkdir(parents=True, exist_ok=True)
    for kind, nearest in KINDS.items():
        rng = random.Random(f'{kind} 1')
        rows = bytearray()
        for number in range(count):
            axes = random_frame(rng)
            frame = [c for part in (axes.Location(), axes.XDirection(), axes.YDirection(), axes.Direction()) for c in xyz(part)]
            size = random_size(rng, kind)
            u, v = random_place(rng, kind, size)
            told = answers(kind, axes, size, u, v,
                           lambda place: random_point(rng, number, kind, size, frame, numpy.array(place)))
            row = [*frame, *size, u, v, *told, *exact(nearest, frame, size, told[:3])]
            rows += struct.pack('<46d', *row)
        (folder / f'{kind}.bin').write_bytes(rows)
        print(f'{kind}: {count} cases', flush=True)


if __name__ == '__main__':
    main(*map(int, sys.argv[1:]))
