# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Lofted flanges built from numbers alone. Shared by `ops/sheet-metal-loft.py` and `ops/sheet-metal-loft-flat.py`.

An outline is a row of numbers: [0, cx, cy, r] a circle, [1, a, b, rho, cx, cy] a rectangle with the half sizes a, b and
corner radius rho (0 sharp) that begins in the middle of its lower side, [2, x0, y0, x1, y1, ...] an open line of straight
sides, [3, b, a, rho] an open U from (0, a) over (0, 0) and (b, 0) to (b, a) with round corners.

The surface between two outlines is a list of parts, matched by the direction of their outward normals:
('flat', theta, (p0, p1), (q0, q1)) between two sides, ('round', theta0, theta1, p, q) with functions of the angle.
"""
import math

import numpy as np

QUADRANTS = ((1, -1), (1, 1), (-1, 1), (-1, -1))       # signs of x and y, from the direction -90 degrees on


def unit(theta):
    return np.array([math.cos(theta), math.sin(theta)])


def closed_numbers(row):
    """(a, b, rho, centre) of a closed outline: the side lengths are 2(a - rho) and 2(b - rho)."""
    if row[0] == 0:
        return 0.0, 0.0, row[3], np.array(row[1:3], float)
    _, a, b, rho, cx, cy = row
    return a - rho, b - rho, rho, np.array([cx, cy], float)


def closed_point(row, q):
    """The point of a closed outline on the arc of the quadrant q at an angle."""
    a, b, rho, c = closed_numbers(row)
    corner = c + np.array([QUADRANTS[q][0] * a, QUADRANTS[q][1] * b])
    return lambda theta: corner + rho * unit(theta)


def chain(lower, upper):
    """The parts between two outlines, and whether they close."""
    if lower[0] >= 2:
        return open_chain(lower, upper), False
    parts = []
    for q in range(4):
        theta = math.radians(-90 + 90 * q)
        before, here = (q - 1) % 4, q
        sides = [(closed_point(r, before)(theta), closed_point(r, here)(theta)) for r in (lower, upper)]
        if any(np.linalg.norm(b - a) > 1e-9 for a, b in sides):
            if q == 0:          # the seam lies in the middle of this side
                middle = [(a + b) / 2 for a, b in sides]
                parts.append(('flat', theta, (middle[0], sides[0][1]), (middle[1], sides[1][1])))
            else:
                parts.append(('flat', theta, *sides))
        parts.append(('round', theta, theta + math.pi / 2, closed_point(lower, q), closed_point(upper, q)))
    if parts[0][0] == 'flat':
        _, theta, p, q_ = parts[0]
        a = [closed_point(r, 3)(math.radians(270)) for r in (lower, upper)]
        parts.append(('flat', theta + 2 * math.pi, (a[0], p[0]), (a[1], q_[0])))
    else:                       # two circles: one arc all the way round
        parts = [('round', math.radians(-90), math.radians(270), closed_point(lower, 0), closed_point(upper, 0))]
    return parts, True


def open_outline(row):
    """Sides and corners of an open outline: ('flat', theta, p0, p1) and ('round', theta0, theta1, centre, radius)."""
    if row[0] == 3:
        _, b, a, rho = row
        sides = [(math.pi, (0, a), (0, rho)), (1.5 * math.pi, (rho, 0), (b - rho, 0)), (2 * math.pi, (b, rho), (b, a))]
        corners = [(rho, rho), (b - rho, rho)]
    else:
        points = [np.array(row[1 + 2 * i:3 + 2 * i], float) for i in range((len(row) - 1) // 2)]
        sides, corners, rho = [], points[1:-1], 0.0
        for p, q in zip(points, points[1:]):
            way = q - p
            theta = math.atan2(-way[0], way[1])
            while sides and theta < sides[-1][0] - 1e-9:
                theta += 2 * math.pi
            sides.append((theta, p, q))
    found = []
    for i, (theta, p, q) in enumerate(sides):
        found.append(('flat', theta, np.array(p, float), np.array(q, float)))
        if i + 1 < len(sides):
            found.append(('round', theta, sides[i + 1][0], np.array(corners[i], float), rho))
    return found


def open_chain(lower, upper):
    parts = []
    for a, b in zip(open_outline(lower), open_outline(upper)):
        if a[0] == 'flat':
            parts.append(('flat', a[1], (a[2], a[3]), (b[2], b[3])))
        else:
            fp, fq = [lambda th, c=x[3], r=x[4]: c + r * unit(th) for x in (a, b)]
            parts.append(('round', a[1], a[2], fp, fq))
    return parts


def faceted(parts, angle):
    """Chords in place of the arcs: equal steps, none larger than `angle`."""
    found = []
    for part in parts:
        if part[0] == 'flat':
            found.append(part)
            continue
        _, a, b, fp, fq = part
        if all(np.linalg.norm(f((a + b) / 2) - f(a)) < 1e-9 for f in (fp, fq)):
            continue
        steps = max(1, math.ceil((b - a) / angle - 1e-9))
        for k in range(steps):
            x, y = a + (b - a) * k / steps, a + (b - a) * (k + 1) / steps
            found.append(('flat', (x + y) / 2, (fp(x), fp(y)), (fq(x), fq(y))))
    return found


def shortened(parts, gap):
    """A closed chain without gap/2 at each side of the seam, measured on the longer outline."""
    parts = list(parts)
    for index, first in ((0, True), (len(parts) - 1, False)):
        part = parts[index]
        if part[0] == 'flat':
            _, theta, p, q = part
            share = gap / 2 / max(np.linalg.norm(p[1] - p[0]), np.linalg.norm(q[1] - q[0]))
            cut = lambda e: (e[0] + (e[1] - e[0]) * share, e[1]) if first else (e[0], e[1] + (e[0] - e[1]) * share)
            parts[index] = ('flat', theta, cut(p), cut(q))
        else:
            _, a, b, fp, fq = part
            radius = max(np.linalg.norm(f(a) - f(a + math.pi)) / 2 for f in (fp, fq))
            x = 2 * math.asin(gap / 2 / (2 * radius))
            parts[index] = ('round', a + x if first else a, b if first else b - x, fp, fq)
    return parts


def layout(p):
    """The parts of a case, cut at the seam and folded into facets as its parameters say, and whether they close."""
    parts, closed = chain(p['lower'], p['upper'])
    if p['facets'] > 0:
        parts = faceted(parts, math.radians(p['facets']))
    if closed and p['gap'] > 0:
        parts = shortened(parts, p['gap'])
    return parts, closed


def over_of(p, share=1.0):
    """How far a layer lies outside of the outlines; `share` of the thickness."""
    return share * p['t'] if p['outside'] else (share - 1) * p['t']


def normal(p, q, theta, height):
    """The unit normal out of the outlines of the surface through the line from p (z = 0) to q (z = height)."""
    u = unit(theta)
    n = np.array([u[0], u[1], -float(u @ (q - p)) / height])
    return n / np.linalg.norm(n)


def ruling(p, q, theta, height, over):
    """The line of a layer beside the line from p to q, ending in the two planes."""
    low, high = np.array([p[0], p[1], 0.0]), np.array([q[0], q[1], height])
    n = normal(p, q, theta, height)
    shift = n * over - (high - low) * (over * n[2] / height)
    return low + shift, high + shift


# Facets: the layers are polyhedra between planes

def planes(parts, height):
    """(normal, distance) of each facet of the inner layer, neighbours in one plane once."""
    found = []
    for part in parts:
        _, theta, p, q = part
        n = normal(p[0], q[0], theta, height)
        d = float(n @ np.array([p[0][0], p[0][1], 0.0]))
        if not found or np.linalg.norm(found[-1][0] - n) + abs(found[-1][1] - d) > 1e-9:
            found.append((n, d))
    return found


def end_planes(parts, height):
    """The two planes in which an open chain ends, as (normal out, distance)."""
    found = []
    for part, end in ((parts[0], 0), (parts[-1], 1)):
        _, theta, p, q = part
        low = np.array([p[end][0], p[end][1], 0.0])
        along = np.array([q[end][0], q[end][1], height]) - low
        n = np.cross(normal(p[end], q[end], theta, height), along)
        n /= np.linalg.norm(n)
        way = unit(theta)
        outward = np.array([-way[1], way[0]]) * (1 if end else -1)       # the way of the outline
        if n[:2] @ outward < 0:
            n = -n
        found.append((n, float(n @ low)))
    return found


def seam_corners(parts, p):
    """Eight corners of the wedge that opens the seam: the two end planes, well beyond both sides and planes."""
    h, d = p['height'], 3 * p['t'] + 1.0
    found, ends = [], []
    for part, end in ((parts[0], 0), (parts[-1], 1)):
        if part[0] == 'flat':
            ends.append((part[2][end], part[3][end]))
        else:
            theta = part[2] if end else part[1]
            ends.append((part[3](theta), part[4](theta)))
    widths = [float(np.linalg.norm(ends[0][k] - ends[1][k])) for k in (0, 1)]
    for part, end in ((parts[0], 0), (parts[-1], 1)):
        if part[0] == 'flat':
            _, theta, a, b = part
            a, b = a[end], b[end]
        else:
            _, x, y, fa, fb = part
            theta = y if end else x
            a, b = fa(theta), fb(theta)
        low, high = np.array([a[0], a[1], 0.0]), np.array([b[0], b[1], h])
        n = normal(a, b, theta, h)
        # where an outline does not open, the two ends meet on it: the wedge stops there
        for s in (-0.2 if widths[0] > 1e-9 else 0.0, 1.2 if widths[1] > 1e-9 else 1.0):
            for side in (-d, d):
                found.append(low + (high - low) * s + n * side)
    return found


def hull_faces(points):
    """The faces of the convex hull of a few points, each a list of numbers, counter-clockwise from outside."""
    points = [np.array(x, float) for x in points]
    middle = sum(points) / len(points)
    faces = {}
    for i in range(len(points)):
        for j in range(i + 1, len(points)):
            for k in range(j + 1, len(points)):
                n = np.cross(points[j] - points[i], points[k] - points[i])
                size = np.linalg.norm(n)
                if size < 1e-9:
                    continue
                n /= size
                if n @ (points[i] - middle) < 0:
                    n = -n
                side = [float(n @ (x - points[i])) for x in points]
                if max(side) > 1e-7:
                    continue
                on = tuple(m for m, s in enumerate(side) if s > -1e-7)
                if on in faces:
                    continue
                centre = sum(points[m] for m in on) / len(on)
                first = points[on[0]] - centre
                other = np.cross(n, first)
                faces[on] = sorted(on, key=lambda m: math.atan2((points[m] - centre) @ other, (points[m] - centre) @ first))
    return points, list(faces.values())


def matrix(p):
    """The place of a case as rows of a 3 x 4 matrix."""
    x, y = np.array(p['x'], float), np.array(p['y'], float)
    z = np.cross(x, y)
    return [[float(x[i]), float(y[i]), float(z[i]), float(p['origin'][i])] for i in range(3)]
