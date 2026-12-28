# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Writes arguments and the right values of sine and the like, computed with 420 digits, for tests/functions.rs.

    python -I functions.py             200 cases for each function (tests/functions), about a minute

Rows of little-endian f64: two arguments (the second is 0 where there is only one), then the value as the sum of two numbers.
"""
import decimal
import math
import pathlib
import random
import struct
from decimal import Decimal

HERE = pathlib.Path(__file__).resolve().parent
decimal.getcontext().prec = 420     # the largest arguments have 309 digits before the point
END = Decimal(10) ** -410


def series(first, factor):
    """first + first * factor(1) + first * factor(1) * factor(2) + ... until nothing is left."""
    total, term, n = Decimal(0), first, 0
    while abs(term) > END * max(abs(total), Decimal(10) ** -340):
        total += term
        n += 1
        term *= factor(n)
    return total


def arctan(x):
    """Halves the angle until the series is quick."""
    halvings = 0
    while abs(x) > Decimal('0.05'):
        x = x / (1 + (1 + x * x).sqrt())
        halvings += 1
    total, power, n, square = Decimal(0), x, 1, x * x
    while abs(power) > END * abs(x):
        total += power / n
        power *= -square
        n += 2
    return total * 2 ** halvings


PI = 4 * arctan(Decimal(1))


def sine(x):
    x = x % (2 * PI)
    if abs(x) > PI:
        x -= 2 * PI if x > 0 else -2 * PI
    return series(x, lambda n: -x * x / ((2 * n) * (2 * n + 1)))


def cosine(x):
    x = x % (2 * PI)
    return series(Decimal(1), lambda n: -x * x / ((2 * n - 1) * (2 * n)))


def angle(y, x):
    if x == 0 and y == 0:
        return Decimal(0)
    if abs(y) > abs(x):
        return (PI / 2).copy_sign(y) - arctan(x / y)
    return arctan(y / x) + (0 if x > 0 else PI.copy_sign(y))


def cube_root(x):
    if x == 0:
        return x
    size = abs(x)
    root = Decimal(float(size) ** (1 / 3)) if 1e-300 < size else Decimal(10) ** (size.adjusted() // 3)
    for _ in range(40):
        root = (2 * root + size / (root * root)) / 3
    return root.copy_sign(x)


def exponential(x):
    """Halves the exponent until the series is quick."""
    halvings = max(0, x.adjusted() + 2) * 4
    value = series(Decimal(1), lambda n: x / 2 ** halvings / n)
    for _ in range(halvings):
        value *= value
    return value


FUNCTIONS = {
    'sin': lambda x, _: sine(x),
    'cos': lambda x, _: cosine(x),
    'tan': lambda x, _: sine(x) / cosine(x),
    'asin': lambda x, _: angle(x, (1 - x * x).sqrt()),
    'acos': lambda x, _: angle((1 - x * x).sqrt(), x),
    'atan': lambda x, _: angle(x, Decimal(1)),
    'atan2': angle,
    'cbrt': lambda x, _: cube_root(x),
    'hypot': lambda x, y: (x * x + y * y).sqrt(),
    'exp': lambda x, _: exponential(x),
    'ln': lambda x, _: x.ln(),
    'sinh': lambda x, _: (exponential(x) - exponential(-x)) / 2,
    'cosh': lambda x, _: (exponential(x) + exponential(-x)) / 2,
}


def near(rng, x):
    """The number or one of its neighbours."""
    for _ in range(rng.choice((0, 0, 1, 2))):
        x = math.nextafter(x, rng.choice((-math.inf, math.inf)))
    return x


def any_size(rng, most=1020):
    return math.ldexp(rng.uniform(-2, 2), rng.randint(-most, most))


def arguments(name, rng):
    kind = rng.randrange(4)
    if name in ('sin', 'cos', 'tan'):
        # Near multiples of pi / 64, where the table has its marks, and angles of all sizes.
        x = [rng.uniform(-7, 7), near(rng, rng.randint(-300, 300) * math.pi / 64),
             near(rng, rng.randint(-10 ** 9, 10 ** 9) * math.pi / 2), any_size(rng)][kind]
        return x, 0.0
    if name in ('asin', 'acos'):
        x = [rng.uniform(-1, 1), near(rng, rng.choice((-0.5, 0.5))), 1 - abs(math.ldexp(rng.random(), -rng.randint(1, 52))),
             math.ldexp(rng.uniform(-1, 1), -rng.randint(1, 60))][kind]
        return x, 0.0
    if name in ('atan', 'cbrt'):
        return [rng.uniform(-20, 20), near(rng, rng.randint(-30, 30) / 2), rng.uniform(-1e4, 1e4), any_size(rng)][kind], 0.0
    if name == 'ln':
        return abs([rng.uniform(0, 20), near(rng, 1.0), 1 + rng.uniform(-0.01, 0.01), any_size(rng)][kind]), 0.0
    if name in ('exp', 'sinh', 'cosh'):
        # The third ones are near half steps of ln(2) / 128, where the series is longest.
        return [rng.uniform(-3, 3), rng.uniform(-700, 700), near(rng, (rng.randint(-9999, 9999) + 0.5) * math.log(2) / 128),
                math.ldexp(rng.uniform(-1, 1), -rng.randint(1, 60))][kind], 0.0
    x, y = rng.uniform(-1000, 1000), rng.uniform(-1000, 1000)
    if kind == 1:
        y = near(rng, rng.choice((-x, x)))
    elif kind == 2:
        y *= 2.0 ** -rng.randint(1, 60)
        x, y = rng.choice(((x, y), (y, x)))
    elif kind == 3:
        x, y = any_size(rng, 300), any_size(rng, 300)
    return x, y


def main():
    rng = random.Random(23)
    folder = HERE / 'functions'
    folder.mkdir(exist_ok=True)
    for name, function in FUNCTIONS.items():
        rows = bytearray()
        for _ in range(200):
            x, y = arguments(name, rng)
            value = function(Decimal(x), Decimal(y))
            high = float(value)
            rows += struct.pack('<4d', x, y, high, float(value - Decimal(high)))
        (folder / f'{name}.bin').write_bytes(rows)


if __name__ == '__main__':
    main()
