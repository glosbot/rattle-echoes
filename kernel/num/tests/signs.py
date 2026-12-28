# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Writes points and the side they are on, computed with exact fractions, for tests/signs.rs.

    python -I signs.py             the 1000 cases each that lie in git (tests/signs)
    python -I signs.py 100000      the full tables (out/signs), about half a minute

Rows of little-endian f64: the coordinates of three points in the plane or four in space, then the sign.
"""
import math
import pathlib
import random
import struct
import sys
from fractions import Fraction

HERE = pathlib.Path(__file__).resolve().parent


def side(points):
    first, *others = [[Fraction(c) for c in point] for point in points]
    rows = [[a - b for a, b in zip(point, first)] for point in others]
    if len(rows) == 2:
        (a, b), (c, d) = rows
        value = a * d - b * c
    else:
        (a, b, c), (d, e, f), (g, h, i) = rows
        value = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)
    return (value > 0) - (value < 0)


def near(rng, c):
    """The number or one of its neighbours."""
    for _ in range(rng.choice((0, 0, 1, 2))):
        c = math.nextafter(c, rng.choice((-math.inf, math.inf)))
    return c


def flat(rng, size, spread):
    """Points on one line or plane, as well as rounded numbers allow."""
    base, *steps = [[rng.uniform(-spread, spread) for _ in range(size)] for _ in range(size)]
    points = []
    for _ in range(size + 1):
        amounts = [rng.uniform(-1, 1) for _ in steps]
        points.append([b + sum(f * step[i] for f, step in zip(amounts, steps)) for i, b in enumerate(base)])
    return points


def case(rng, number, size):
    way = number % 10
    if way == 0:            # anywhere
        return [[rng.uniform(-3000, 3000) for _ in range(size)] for _ in range(size + 1)]
    if way < 4:             # nearly on one line or plane, up to 3 m away
        return [[near(rng, c) for c in point] for point in flat(rng, size, rng.choice((1, 100, 3000)))]
    if way == 4:            # a small part far away
        middle = [rng.uniform(-3000, 3000) for _ in range(size)]
        return [[near(rng, m + c) for m, c in zip(middle, point)] for point in flat(rng, size, 1e-3)]
    if way == 5:            # whole numbers, often exactly on it
        return [[float(rng.randint(-3, 3)) for _ in range(size)] for _ in range(size + 1)]
    if way == 6:            # halves on a plane along the axes, now and then one digit beside it
        points = [[rng.randint(-9, 9) / 2 for _ in range(size)] for _ in range(size + 1)]
        axis, height = rng.randrange(size), rng.uniform(-100, 100)
        for point in points:
            point[axis] = height if rng.random() < 0.8 else near(rng, height)
        return points
    if way == 7:            # one point twice, or almost
        points = [[rng.uniform(-10, 10) for _ in range(size)] for _ in range(size + 1)]
        one, other = rng.sample(range(size + 1), 2)
        points[one] = [near(rng, c) for c in points[other]]
        return points
    if way == 8:            # every size of number that there is
        return [[rng.choice((-1, 1)) * math.ldexp(rng.random(), rng.randint(-1074, 1024)) for _ in range(size)]
                for _ in range(size + 1)]
    # Powers of two that nearly cancel, from the smallest to the largest
    scale = rng.choice((-1074, -600, -350, 0, 300, 1000))
    return [[near(rng, math.ldexp(rng.randint(-2, 2), scale + rng.randint(0, 20))) for _ in range(size)]
            for _ in range(size + 1)]


def main(count=1000):
    folder = HERE / 'signs' if count == 1000 else HERE.parent / 'out' / 'signs'
    folder.mkdir(parents=True, exist_ok=True)
    for name, size in (('line', 2), ('plane', 3)):
        rng = random.Random(name)
        rows = bytearray()
        signs = {-1: 0, 0: 0, 1: 0}
        for number in range(count):
            points = case(rng, number, size)
            sign = side(points)
            signs[sign] += 1
            rows += struct.pack(f'<{size * size + size + 1}d', *(c for point in points for c in point), sign)
        (folder / f'{name}.bin').write_bytes(rows)
        print(f'{name}: {count} cases, {signs[0]} exactly on it', flush=True)


if __name__ == '__main__':
    main(*map(int, sys.argv[1:]))
