# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: MIT

"""Writes numpy.txt: what numpy's `default_rng(seed)` gives.

    python -I make_numpy.py

One line: seed|low high result;low high result;… The seed is hexadecimal, a float is written as its 64 bits. Without
low and high it is `random()`.
"""
import pathlib
import random
import struct

import numpy

CASES = random.Random(20261223)     # chooses the cases, never the results
# A seed is cut into words of 32 bits; four of them fill the pool, more are mixed in one by one
SEEDS = [0, 1, 2 ** 32 - 1, 2 ** 32, 2 ** 64 - 1, 2 ** 64, 2 ** 64 + 1, 2 ** 96, 2 ** 128 - 1, 2 ** 128, 2 ** 128 + 1, 624 ** 70]


def bits(number):
    return struct.pack('>d', number).hex()


def draw(row):
    if CASES.random() < 0.3:
        return bits(row.random())
    low, high = sorted(CASES.uniform(-100, 100) for _ in range(2))
    return f'{bits(low)} {bits(high)} {bits(row.uniform(low, high))}'


def main():
    seeds = SEEDS + [CASES.getrandbits(CASES.randrange(1, 300)) for _ in range(488)]
    lines = [f'# numpy {numpy.__version__}']
    for seed in seeds:
        row = numpy.random.default_rng(seed)
        lines.append(f'{seed:x}|' + ';'.join(draw(row) for _ in range(CASES.randrange(1, 9))))
    text = '\n'.join(lines) + '\n'
    pathlib.Path(__file__).with_name('numpy.txt').write_text(text, encoding='utf-8', newline='\n')
    print(len(lines) - 1, 'rows,', len(text), 'bytes')


if __name__ == '__main__':
    main()
