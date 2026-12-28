# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: MIT

"""Writes cpython.txt: rows of draws with the numbers that CPython gives.

    python -I make.py

One line: seed|draw;draw;…|result;result;…. A seed is hexadecimal, a float is written as its 64 bits.
"""
import pathlib
import random
import struct
import sys

CASES = random.Random(20261223)     # chooses the cases, never the results


def bits(number):
    return struct.pack('>d', number).hex()


def seed():
    return CASES.choice([
        lambda: CASES.randrange(-200, 200), lambda: CASES.randrange(-2 ** 33, 2 ** 33), lambda: CASES.randrange(-2 ** 63, 2 ** 63),
        lambda: CASES.getrandbits(CASES.randrange(1, 900)), lambda: CASES.getrandbits(32 * CASES.randrange(1, 9)),
        lambda: CASES.choice([0, 1, 2 ** 31, 2 ** 32, 2 ** 63 - 1, -2 ** 63, 2 ** 64, 2 ** 96, 2 ** 32 - 1, 2 ** 64 - 1, 624 ** 700])])()


def number():
    return CASES.choice([lambda: CASES.uniform(-100, 100), lambda: float(CASES.randrange(-50, 50)), lambda: round(CASES.uniform(-9, 9), 1),
                         lambda: CASES.choice([0.0, -0.0, 1e308, -1e308, 5e-324, 45.0])])()


def limit():
    return CASES.choice([lambda: CASES.randrange(1, 100), lambda: 2 ** CASES.randrange(64), lambda: 2 ** CASES.randrange(1, 65) - 1,
                         lambda: CASES.randrange(1, 2 ** 64), lambda: 2 ** CASES.randrange(64) + 1])()


def draw(row):
    """One draw from the row: what to do, and what CPython gives."""
    what = CASES.choice(['random', 'skip', 'uniform', 'bits', 'below', 'below_pieces', 'whole', 'choice', 'shuffle', 'sample', 'sample'])
    if what == 'random':
        return what, bits(row.random())
    if what == 'skip':
        count = CASES.randrange(1, 700)
        for _ in range(count):
            row.random()
        return f'{what} {count}', ''
    if what == 'uniform':
        a, b = number(), number()
        return f'{what} {bits(a)} {bits(b)}', bits(row.uniform(a, b))
    if what == 'bits':
        count = CASES.choice([0, 1, 31, 32, 33, 64, 65, 96, CASES.randrange(300)])
        return f'{what} {count}', f'{row.getrandbits(count):x}'
    if what == 'below':
        most = limit()
        return f'{what} {most}', str(row.randrange(most))
    if what == 'below_pieces':
        most = CASES.getrandbits(CASES.randrange(1, 300)) + 1
        return f'{what} {most:x}', f'{row.randrange(most):x}'
    if what == 'whole':
        first, last = sorted(CASES.choice([CASES.randrange(-9, 9), CASES.randrange(-2 ** 63, 2 ** 63), -2 ** 63, 2 ** 63 - 1]) for _ in range(2))
        return f'{what} {first} {last}', str(row.randint(first, last))
    if what == 'choice':
        count = CASES.randrange(1, 50)
        return f'{what} {count}', str(row.choice(range(count)))
    if what == 'shuffle':
        items = list(range(CASES.choice([0, 1, 2, 5, 17, 33])))
        count = len(items)
        row.shuffle(items)
        return f'{what} {count}', ','.join(map(str, items))
    # The limits between the two ways of drawing a sample: 21, 21 + 64, 21 + 256
    count = CASES.choice([0, 1, 5, 20, 21, 22, 36, 84, 85, 86, 87, 276, 277, 278, 1000, 10 ** 9, 2 ** 63 - 1])
    size = CASES.randrange(min(count, CASES.choice([3, 5, 6, 7, 21, 22, 40])) + 1)
    return f'{what} {count} {size}', ','.join(map(str, row.sample(range(count), size)))


def main():
    lines = []
    for _ in range(1500):
        start = seed()
        row = random.Random(start)
        draws = [draw(row) for _ in range(CASES.randrange(1, 7))] + [('random', bits(row.random()))]
        lines.append(f'{start:x}|' + ';'.join(what for what, _ in draws) + '|' + ';'.join(result for _, result in draws))
    text = f'# CPython {sys.version.split()[0]}\n' + '\n'.join(lines) + '\n'
    pathlib.Path(__file__).with_name('cpython.txt').write_text(text, encoding='utf-8', newline='\n')
    print(len(lines), 'rows,', len(text), 'bytes')


if __name__ == '__main__':
    main()
