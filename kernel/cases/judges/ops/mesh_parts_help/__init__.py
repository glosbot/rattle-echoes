# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Bodies as rows of eight numbers, for the cases of `mesh-parts-*`."""
from occt import box, cut, cylinder, join, moved, sphere, turned

BLOCK, ROD, BALL = 1, 2, 3


def block(x, y, z, a, b, c):
    """From one corner to another."""
    return [BLOCK, x, y, z, a, b, c, 0]


def rod(x, y, z, a, b, c, r):
    """From one point of its axis to another."""
    return [ROD, x, y, z, a, b, c, r]


def ball(x, y, z, r):
    return [BALL, x, y, z, 0, 0, 0, r]


def less(row):
    """What is cut out of all bodies before it."""
    return [-row[0]] + row[1:]


def one(row):
    kind, low, high, r = abs(row[0]), row[1:4], row[4:7], row[7]
    way = [b - a for a, b in zip(low, high)]
    if kind == BLOCK:
        return box(way, low)
    if kind == ROD:
        return cylinder(r, sum(w * w for w in way) ** 0.5, low, way)
    # With its poles beside the planes that cut it: a piece that ends in a pole gets no triangles from OpenCascade
    return moved(turned(sphere(r), 40, (1, 2, 5)), low)


def built(rows):
    whole = None
    for row in rows:
        body = one(row)
        whole = body if whole is None else join(whole, body) if row[0] > 0 else cut(whole, body)
    return whole


SCAD = '''
function len3(v) = sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
module one(b) {
    low = [b[1], b[2], b[3]];
    way = [b[4], b[5], b[6]] - low;
    if (abs(b[0]) == 1) translate(low) cube(way);
    if (abs(b[0]) == 2) translate(low) rotate([0, acos(way[2] / len3(way)), atan2(way[1], way[0])]) cylinder(r = b[7], h = len3(way));
    if (abs(b[0]) == 3) translate(low) sphere(r = b[7]);
}
module built(rows) {
    difference() {
        union() for (b = rows) if (b[0] > 0) one(b);
        union() for (b = rows) if (b[0] < 0) one(b);
    }
}
'''
