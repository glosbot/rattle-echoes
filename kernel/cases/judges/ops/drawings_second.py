# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""A second way to the lines of a view, for the cases in which the outlines of OpenCascade are too rough or its answer is
wrong; no cases of its own.

Balls, rings, blocks and round bars have outlines that can be written down. Each curve is cut into many pieces; a place is
hidden when its line of sight runs through the inside of a solid, which is a question about the roots of a polynomial.
Where the answer changes between two places, halving finds the place."""
from math import pi, sqrt

import numpy as np

COUNT = 3000


def unit(v):
    return np.array(v, dtype=float) / np.linalg.norm(v)


class Ball:
    def __init__(self, r, at):
        self.r, self.at = r, np.array(at, dtype=float)

    def inside(self, p, d):
        """The stretches of the way p + s d inside of the solid."""
        q = p - self.at
        b, c = q @ d, q @ q - self.r ** 2
        root = b * b - c
        return [(-b - sqrt(root), -b + sqrt(root))] if root > 0 else []

    def curves(self, d):
        x = unit(np.cross(d, [0.3, 0.5, 0.8]))
        y = np.cross(d, x)
        return [(lambda t: self.at + self.r * (x * np.cos(t) + y * np.sin(t)), 0, 2 * pi)]


class Block:
    def __init__(self, size, at):
        self.low = np.array(at, dtype=float)
        self.high = self.low + np.array(size)

    def inside(self, p, d):
        first, last = -np.inf, np.inf
        for k in range(3):
            if abs(d[k]) < 1e-12:
                if not self.low[k] + 1e-9 < p[k] < self.high[k] - 1e-9:
                    return []
                continue
            a, b = sorted(((self.low[k] - p[k]) / d[k], (self.high[k] - p[k]) / d[k]))
            first, last = max(first, a), min(last, b)
        return [(first, last)] if last - first > 1e-7 else []

    def curves(self, d):
        found, ends = [], (self.low, self.high)
        for k in range(3):
            for i in (0, 1):
                for j in (0, 1):
                    a = np.empty(3)
                    a[k], a[(k + 1) % 3], a[(k + 2) % 3] = self.low[k], ends[i][(k + 1) % 3], ends[j][(k + 2) % 3]
                    b = a.copy()
                    b[k] = self.high[k]
                    found.append((lambda t, a=a, b=b: a + (b - a) * t, 0, 1))
        return found


class Ring:
    """Around the z axis."""

    def __init__(self, major, minor):
        self.major, self.minor = major, minor

    def inside(self, p, d):
        # (|q|^2 + R^2 - r^2)^2 = 4 R^2 (x^2 + y^2)
        one = np.polynomial.Polynomial([p @ p + self.major ** 2 - self.minor ** 2, 2 * p @ d, d @ d])
        flat = np.polynomial.Polynomial([p[:2] @ p[:2], 2 * p[:2] @ d[:2], d[:2] @ d[:2]])
        both = one * one - 4 * self.major ** 2 * flat
        s = np.sort([r.real for r in both.roots() if abs(r.imag) < 1e-5 * (1 + abs(r))])
        return [(a, b) for a, b in zip(s, s[1:]) if both((a + b) / 2) < -1e-7]

    def curves(self, d):
        # The normal (cos u cos v, sin u cos v, sin v) is square to the look
        def at(u, side):
            v = np.arctan2(-(np.cos(u) * d[0] + np.sin(u) * d[1]), d[2]) + side
            out = self.major + self.minor * np.cos(v)
            return np.array([out * np.cos(u), out * np.sin(u), self.minor * np.sin(v)])
        return [(lambda u, side=side: at(u, side), 0.1234, 0.1234 + 2 * pi) for side in (0, pi)]


def view(solids, up, along):
    """The lengths of what is visible and hidden, and the box and centre of what is visible."""
    d = unit(up)
    x = unit(np.array(along) - d * (np.array(along) @ d))
    y = np.cross(d, x)
    plane = np.stack([x, y])

    def hidden(p, own):
        # The outline of a ball never lies behind the ball itself; a rounding error must not say so
        others = (solid for solid in solids if solid is not own or not isinstance(own, Ball))
        least = 1e-7 if not any(isinstance(solid, Ring) for solid in solids) else 1e-4
        return any(b > least and b - max(a, 0) > least for solid in others for a, b in solid.inside(p, d))
    sums, moment, places = {True: 0.0, False: 0.0}, np.zeros(2), []
    for solid in solids:
        for at, low, high in solid.curves(d):
            t = np.linspace(low, high, COUNT + 1)
            states = [hidden(at(s), solid) for s in t]
            stops, own = [low], []
            for i in range(COUNT):
                if states[i] != states[i + 1]:
                    a, b = t[i], t[i + 1]
                    for _ in range(45):
                        m = (a + b) / 2
                        a, b = (m, b) if hidden(at(m), solid) == states[i] else (a, m)
                    own.append(states[i])
                    stops.append((a + b) / 2)
            own.append(states[-1])
            stops.append(high)
            for a, b, state in zip(stops, stops[1:], own):
                length, about, some = way(lambda s: plane @ at(s), a, b)
                sums[state] += length
                if not state:
                    moment += about
                    places.append(some)
    places = np.concatenate(places)
    (x0, y0), (x1, y1) = places.min(axis=0), places.max(axis=0)
    centre = moment / sums[False]
    behind = {'hidden': sums[True]} if sums[True] > 0 else {}
    return {'visible': sums[False], **behind, 'box': [x0, y0, 0, x1, y1, 0], 'centre': [*centre.tolist(), 0]}


def way(at, a, b, count=8000):
    """Length and moment from chords, each twice as fine as the one before, and the error of the square taken away."""
    p = np.array([at(s) for s in np.linspace(a, b, count + 1)])
    found = []
    for q in (p[::2], p):
        size = np.linalg.norm(np.diff(q, axis=0), axis=1)
        found.append((size.sum(), ((q[1:] + q[:-1]) / 2 * size[:, None]).sum(axis=0)))
    return (4 * found[1][0] - found[0][0]) / 3, (4 * found[1][1] - found[0][1]) / 3, p


def round_bar(r, low, high, up, eye):
    """A bar around z in perspective, seen by an eye this far from the origin along `up`, itself on the plane through it."""
    d = unit(up)
    x = unit([-d[1], d[0], 0])
    y = np.cross(d, x)

    def flat(p):
        share = eye / (eye - p @ d)
        return np.array([p @ x, p @ y]) * share
    e = d * eye
    # The normal (cos u, sin u) is square to the look: cos(u - middle) = r / (how far the eye is from the axis)
    middle, aside = np.arctan2(e[1], e[0]), np.arccos(r / np.hypot(e[0], e[1]))
    sides = (middle - aside, middle + aside)

    def rim(z, a, b):
        return way(lambda u: flat(np.array([r * np.cos(u), r * np.sin(u), z])), a, b)

    def line(u):
        foot = [flat(np.array([r * np.cos(u), r * np.sin(u), z])) for z in (low, high)]
        return np.linalg.norm(foot[1] - foot[0])
    visible = rim(high, 0, 2 * pi)[0] + rim(low, *sides)[0] + line(sides[0]) + line(sides[1])
    return {'visible': visible, 'hidden': rim(low, sides[1], sides[0] + 2 * pi)[0]}
