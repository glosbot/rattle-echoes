# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Writes random outlines with short sides and what OpenSCAD's offset makes of them, for offset_table.rs to compare with.

    python -I sketch/tests/offset_table.py OPENSCAD [COUNT [SEED]]

OPENSCAD is its program, version 2025 or newer. The table is data/offsets.txt; with another count or seed it goes to the
output. A line of the table is one outline, in millimetres:

    DISTANCE; X Y X Y ...; X Y X Y ... | X Y X Y ...

The distance is positive to the outside. The corners of the outline come next, then the outlines that OpenSCAD made: one, or
none where nothing is left, or several. In most cases a side is gone, in the last twenty none.
"""
import collections
import json
import math
import os
import random
import struct
import subprocess
import sys
import tempfile

COUNT, SEED = 150, 1


def turn(a, b, c):
    """Twice the area of a triangle, positive counter-clockwise."""
    return (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])


def outline(r):
    """Corners around the origin, many of them cut off by one short side or by two. None if it is not a clean outline."""
    count = r.randint(4, 9)
    angles = sorted(r.uniform(0, 2 * math.pi) for _ in range(count))
    if any(not 0.12 < (angles[i] - angles[i - 1]) % (2 * math.pi) < 2.8 for i in range(count)):
        return None
    corners = [(r.uniform(6, 20) * math.cos(a), r.uniform(6, 20) * math.sin(a)) for a in angles]
    found = []
    for i, b in enumerate(corners):
        if r.random() >= 0.55:
            found.append(b)
            continue
        towards = lambda p, part: (b[0] + part * (p[0] - b[0]), b[1] + part * (p[1] - b[1]))
        first, last = towards(corners[i - 1], r.uniform(0.02, 0.25)), towards(corners[(i + 1) % count], r.uniform(0.02, 0.25))
        found.append(first)
        if r.random() < 0.4:
            along, out = r.uniform(0.2, 0.8), r.uniform(-0.1, 0.4)
            found.append(tuple(first[k] + along * (last[k] - first[k]) + out * (b[k] - first[k]) for k in (0, 1)))
        found.append(last)
    p = [(round(x, 3), round(y, 3)) for x, y in found]
    n = len(p)
    if len(set(p)) < n or sum(turn((0, 0), p[i - 1], p[i]) for i in range(n)) < 40:
        return None
    for i in range(n):
        a, b, c = p[i - 1], p[i], p[(i + 1) % n]
        cosine = ((b[0] - a[0]) * (c[0] - b[0]) + (b[1] - a[1]) * (c[1] - b[1])) / math.dist(a, b) / math.dist(b, c)
        if cosine < -0.9:
            return None
        for j in range(i + 2, n - (i == 0)):
            c, d = p[j - 1], p[j]
            if turn(a, b, c) * turn(a, b, d) <= 0 and turn(c, d, a) * turn(c, d, b) <= 0:
                return None
    return p


def tidy(loop):
    """Without corners in a straight line, which come from the triangles."""
    for i, b in enumerate(loop):
        a, c = loop[i - 1], loop[(i + 1) % len(loop)]
        if math.dist(a, b) < 1e-5 or abs(turn(a, b, c)) < 4e-6 * math.dist(a, c):
            return tidy(loop[:i] + loop[i + 1:])
    return loop


def loops(edges):
    """The borders of triangles, from their directed edges. None where two corners have become one in the file."""
    border = [edge for edge in edges if edge[::-1] not in edges]
    following, found = dict(border), []
    if len(following) < len(border) or set(following) != set(following.values()):
        return None
    while following:
        p, loop = next(iter(following)), []
        while p in following:
            loop.append(p)
            p = following.pop(p)
        found.append(tidy(loop))
    return found


def offsets(openscad, cases):
    """OpenSCAD's outlines for each case. It makes plates of them, 1 mm high and one every 4 mm, because a binary STL file
    keeps more digits than its flat formats."""
    with tempfile.TemporaryDirectory() as folder:
        source, result = os.path.join(folder, 'cases.scad'), os.path.join(folder, 'cases.stl')
        with open(source, 'w', encoding='ascii') as f:
            for i, (distance, corners) in enumerate(cases):
                f.write('translate([0, 0, %d]) linear_extrude(1) offset(delta = %r) polygon(%s);\n'
                        % (4 * i, distance, json.dumps(corners)))
        subprocess.run([openscad, '--backend=manifold', '--export-format', 'binstl', '-o', result, source],
                       check=True, capture_output=True)
        with open(result, 'rb') as f:
            data = f.read()
    edges = collections.defaultdict(set)
    for i in range(struct.unpack('<I', data[80:84])[0]):
        v = struct.unpack('<12f', data[84 + 50 * i:132 + 50 * i])
        if v[2] > 0.5:                          # it looks up
            corners = [v[k:k + 2] for k in (3, 6, 9)]
            edges[round((v[5] - 1) / 4)] |= {(corners[k - 1], corners[k]) for k in range(3)}
    return [loops(edges[i]) for i in range(len(cases))]


def main(openscad, count=COUNT, seed=SEED):
    r, cases = random.Random(int(seed)), []
    while len(cases) < 3 * int(count):
        corners = outline(r)
        if corners:
            cases.append((round(r.choice((1, -1)) * r.uniform(0.1, 1) ** 2 * 7, 3), corners))
    found = [case for case in zip(cases, offsets(openscad, cases)) if case[1] is not None]
    found.sort(key=lambda case: len(case[1]) == 1 and len(case[1][0]) == len(case[0][1]))
    del found[int(count) - 20:-20]
    lines = ['# Written by offset_table.py: distance; outline; what OpenSCAD makes of it']
    for (distance, corners), answer in found:
        loops = (' '.join('%.6f' % c for p in loop for c in p) for loop in answer)
        lines.append('%r; %s; %s' % (distance, ' '.join('%r' % c for p in corners for c in p), ' | '.join(loops)))
    text = '\n'.join(lines) + '\n'
    if (int(count), int(seed)) != (COUNT, SEED):
        sys.stdout.write(text)
        return
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'data', 'offsets.txt'), 'w', encoding='ascii', newline='\n') as f:
        f.write(text)


if __name__ == '__main__':
    main(*sys.argv[1:])
