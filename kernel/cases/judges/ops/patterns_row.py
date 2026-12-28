# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Pattern in rows: copies along one, two or three directions, joined to one body."""
from math import pi

import numpy as np

from judge import Case
from occt import Refused, box, cylinder, done, extrude, moved, polygon

# Every row is [dx, dy, dz, count, spacing or total length, symmetric]. `over` says which of the two the fifth is.
# The body is a prism of `outline` with an optional round hole, or a pin; `at` is where it stands. `base` is a plate
# [sx, sy, sz, x, y, z] under it, all zero for none. `skip` are the numbers of the copies that are left out: the list is
# the rows walked one in the other (the last one fastest), with the original moved to the front.


def steps(count, symmetric):
    before = (count - 1) // 2 if symmetric else 0
    return list(range(-before, count - before))


def ways(p):
    """The shift of each copy that stays, the original first. Own arithmetic, from the plain parameters."""
    found, own = [np.zeros(3)], None
    index = [()]
    for dx, dy, dz, count, value, symmetric in p.rows:
        count = int(count)
        unit = np.array([dx, dy, dz]) / np.linalg.norm([dx, dy, dz])
        spacing = value / (count - 1) if p.over else value
        ks = steps(count, symmetric)
        found = [a + unit * spacing * k for a in found for k in ks]
        index = [a + (k,) for a in index for k in ks]
    own = [all(k == 0 for k in i) for i in index].index(True)
    found.insert(0, found.pop(own))
    return [w for number, w in enumerate(found) if number not in p.skip]


def one(p):
    if p.shape == 'pin':
        cx, cy, r = p.hole
        return cylinder(r, p.height, (p.at[0] + cx, p.at[1] + cy, p.at[2]))
    body = moved(extrude(polygon(p.outline), p.height), p.at)
    cx, cy, r = p.hole
    if r:
        from OCP.BRepAlgoAPI import BRepAlgoAPI_Cut
        tool = cylinder(r, p.height + 2, (p.at[0] + cx, p.at[1] + cy, p.at[2] - 1))
        body = done(BRepAlgoAPI_Cut(body, tool), 'hole')
    return body


def union(shapes):
    """All at once, which is much faster than one after the other."""
    if len(shapes) == 1:
        return shapes[0]
    from OCP.BRepAlgoAPI import BRepAlgoAPI_Fuse
    from OCP.TopTools import TopTools_ListOfShape
    first, others = TopTools_ListOfShape(), TopTools_ListOfShape()
    first.Append(shapes[0])
    for s in shapes[1:]:
        others.Append(s)
    maker = BRepAlgoAPI_Fuse()
    maker.SetArguments(first)
    maker.SetTools(others)
    return done(maker, 'join')


def direction(d):
    """OpenCascade's own direction; what it raises for one without a length is its refusal."""
    from OCP.gp import gp_Dir
    try:
        return gp_Dir(*map(float, d))
    except Exception as error:
        raise Refused('gp_Dir: %s' % error) from None


def pattern(p):
    for row in p.rows:
        direction(row[:3])
    body = one(p)
    copies = [moved(body, w) for w in ways(p)]
    if p.base[0]:
        copies.append(box(p.base[:3], p.base[3:]))
    return union(copies)


SCAD = '''
function unit(v) = v / norm(v);
R = concat(rows, len(rows) < 2 ? [[1, 0, 0, 1, 0, 0]] : [], len(rows) < 3 ? [[1, 0, 0, 1, 0, 0]] : []);
function before(r) = r[5] ? floor((r[3] - 1) / 2) : 0;
function gap(r) = over && r[3] > 1 ? r[4] / (r[3] - 1) : r[4];
function way(r, i) = unit([r[0], r[1], r[2]]) * gap(r) * (i - before(r));
own = (before(R[0]) * R[1][3] + before(R[1])) * R[2][3] + before(R[2]);
module one() {
    translate(at) {
        if (shape == "pin") translate([hole[0], hole[1], 0]) cylinder(r = hole[2], h = height);
        else difference() {
            linear_extrude(height) polygon(outline);
            if (hole[2] > 0) translate([hole[0], hole[1], -1]) cylinder(r = hole[2], h = height + 2);
        }
    }
}
for (i = [0 : R[0][3] - 1], j = [0 : R[1][3] - 1], l = [0 : R[2][3] - 1]) {
    k = (i * R[1][3] + j) * R[2][3] + l;
    number = k == own ? 0 : k < own ? k + 1 : k;
    if (len([for (s = skip) if (s == number) 1]) == 0) translate(way(R[0], i) + way(R[1], j) + way(R[2], l)) one();
}
if (base[0] > 0) translate([base[3], base[4], base[5]]) cube([base[0], base[1], base[2]]);
'''


def area_of(outline):
    pts = np.array(outline, dtype=float)
    x, y = pts[:, 0], pts[:, 1]
    cross = x * np.roll(y, -1) - np.roll(x, -1) * y
    twice = cross.sum()
    cx = ((x + np.roll(x, -1)) * cross).sum() / (3 * twice)
    cy = ((y + np.roll(y, -1)) * cross).sum() / (3 * twice)
    around = np.hypot(np.roll(x, -1) - x, np.roll(y, -1) - y).sum()
    return abs(twice) / 2, cx, cy, around


def apart(p):
    """For copies that do not touch: every one counts as it is."""
    n = len(ways(p))
    if p.shape == 'pin':
        r = p.hole[2]
        return {'volume': n * pi * r * r * p.height, 'bodies': n, 'faces': 3 * n, 'edges': 2 * n,
                'area': n * (2 * pi * r * r + 2 * pi * r * p.height)}
    size, cx, cy, around = area_of(p.outline)
    r = p.hole[2]
    ring = 2 * pi * r
    mid = np.array([cx, cy])
    if r:
        mid = (mid * size - np.array(p.hole[:2]) * pi * r * r) / (size - pi * r * r)
    centre = np.array([*(mid + p.at[:2]), p.at[2] + p.height / 2]) + np.mean(ways(p), axis=0)
    corners = len(p.outline)
    low = np.array([*np.min(p.outline, axis=0), 0.0]) + p.at + np.min(ways(p), axis=0)
    high = np.array([*np.max(p.outline, axis=0), p.height]) + p.at + np.max(ways(p), axis=0)
    cut = pi * r * r
    return {'volume': n * (size - cut) * p.height, 'bodies': n, 'centre': list(centre), 'box': [*low, *high],
            'area': n * (2 * (size - cut) + (around + ring) * p.height),
            'faces': n * (corners + 2 + (1 if r else 0)), 'edges': n * (3 * corners + (2 if r else 0))}


def total(volume, bodies, **more):
    return lambda p: {'volume': volume, 'bodies': bodies, **more}


L = [[0, 0], [6, 0], [6, 2], [2, 2], [2, 5], [0, 5]]
WEDGE = [[0, 0], [7, 0], [0, 4]]
ARROW = [[0, 0], [4, 0], [4, -1], [7, 1], [4, 3], [4, 2], [0, 2]]
BRICK = [[0, 0], [6, 0], [6, 4], [0, 4]]
SQUARE = [[0, 0], [3, 0], [3, 3], [0, 3]]
TINY = [[0, 0], [0.3, 0], [0, 0.2]]


def case(name, why, rows, outline=L, height=3, at=(0, 0, 0), hole=(0, 0, 0), shape='prism', base=(0, 0, 0, 0, 0, 0),
         skip=(), over=0, **more):
    given = dict(rows=rows, over=over, shape=shape, outline=outline, height=height, at=list(at), hole=list(hole),
                 base=list(base), skip=list(skip))
    return Case(name, why, given, occt=pattern, scad=SCAD, **more)


CASES = [
    # one direction
    case('row_apart', 'Five brackets along x with gaps: five bodies.',
         [[1, 0, 0, 5, 10, 0]], formula=apart),
    case('row_touching', 'Bricks that touch face to face become one bar with six faces.',
         [[2, 0, 0, 6, 6, 0]], outline=BRICK, formula=total(6 * 6 * 4 * 3, 1, faces=6, edges=12)),
    case('row_overlapping', 'Brackets that run into each other: the shared room counts once.',
         [[1, 0, 0, 5, 4, 0]]),
    case('row_backwards', 'A negative spacing goes against the direction.',
         [[0, 1, 0, 4, -9, 0]], outline=ARROW, formula=apart),
    case('row_slanted', 'Arrows along a slanted direction in space, not along any axis.',
         [[1, 2, 3, 5, 12, 0]], outline=ARROW, height=2, formula=apart),
    case('row_slanted_overlap', 'Wedges along a slanted direction that overlap in space.',
         [[3, -1, 1, 6, 2.5, 0]], outline=WEDGE),
    case('row_single', 'A row of one is just the original.',
         [[1, 1, 0, 1, 7, 0]], outline=ARROW, formula=apart),
    case('row_holes', 'Plates with a round hole in a row.',
         [[1, 1, 0, 4, 14, 0]], outline=BRICK, hole=(2, 2, 1.2), formula=apart),
    case('row_pins', 'Round pins that overlap, each with the next one.',
         [[2, 1, 0, 5, 3, 0]], outline=[], height=6, hole=(0, 0, 2), shape='pin', fn=(96, 192, 384)),
    case('row_hundred', 'A hundred and fifty small wedges in one row.',
         [[2, 3, 6, 150, 1.75, 0]], outline=[[0, 0], [0.5, 0], [0, 0.375]], height=0.5),
    case('row_far', 'Far from the origin, with copies 5 m apart.',
         [[1, -1, 0, 3, 5000, 0]], outline=ARROW, at=(12000, -9000, 4000), formula=apart),
    case('row_no_length', 'A direction of length 0 has to be refused.',
         [[0, 0, 0, 3, 10, 0]], refused=True),
    # two directions
    case('two_at_sixty', 'Two directions at 60 degrees, not at right angles.',
         [[1, 0, 0, 3, 11, 0], [0.5, 0.8660254037844386, 0, 4, 9, 0]], formula=apart),
    case('two_slanted', 'Two slanted directions in space, the second walked first.',
         [[1, 1, 0, 3, 13, 0], [-1, 2, 2, 2, 9, 0]], outline=ARROW, formula=apart),
    case('two_tiles', 'Bricks that fill a rectangle without gaps: one plate with six faces.',
         [[1, 0, 0, 4, 6, 0], [0, 1, 0, 3, 4, 0]], outline=BRICK, formula=total(24 * 12 * 3, 1, faces=6, edges=12)),
    case('two_tiny_on_plate', 'A hundred and twenty tiny wedges on a huge plate, copies far apart.',
         [[1, 0, 0, 12, 80, 0], [0, 1, 0, 10, 55, 0]], outline=TINY, height=0.4, at=(5, 5, 2),
         base=(1000, 600, 2, 0, 0, 0), formula=total(1000 * 600 * 2 + 120 * 0.03 * 0.4, 1)),
    # three directions
    case('three_block', 'Twelve plates with a hole in three directions.',
         [[1, 0, 0, 3, 9, 0], [0, 1, 0, 2, 7, 0], [0, 0, 1, 2, 8, 0]], outline=BRICK, hole=(2, 2, 1),
         formula=apart),
    case('three_skew', 'Three directions that are not at right angles to each other.',
         [[1, 0, 0, 2, 12, 0], [1, 1, 0, 2, 11, 0], [1, 1, 1, 3, 13, 0]], outline=WEDGE, formula=apart),
    case('three_cubes', 'Cubes that fill a larger cube: one body, six faces.',
         [[1, 0, 0, 3, 3, 0], [0, 1, 0, 3, 3, 0], [0, 0, 1, 3, 3, 0]], outline=SQUARE,
         formula=total(9 ** 3, 1, faces=6, edges=12, box=[0, 0, 0, 9, 9, 9])),
    case('three_overlap', 'Brackets in three directions that overlap each other.',
         [[1, 0, 0, 3, 4, 0], [0, 1, 0, 2, 3.5, 0], [0.2, 0, 1, 2, 2, 0]]),
    # by total length
    case('over_one', 'Five copies over 48 mm: 12 mm from one to the next.',
         [[3, 4, 0, 5, 48, 0]], over=1, formula=apart),
    case('over_two', 'Two rows by total length, one of them negative.',
         [[1, 0, 0, 4, -36, 0], [0, 0, 1, 3, 17, 0]], outline=ARROW, over=1, formula=apart),
    case('over_far_slanted', 'A slanted row by total length, far from the origin.',
         [[2, 3, 6, 4, 2100, 0]], outline=WEDGE, at=(-10000, 3000, 9000), over=1, formula=apart),
    case('over_symmetric_even', 'Four copies over 30 mm to both sides: one more lies ahead.',
         [[1, 0, 0, 4, 30, 1]], outline=WEDGE, over=1, formula=apart),
    # symmetric, odd and even
    case('symmetric_odd', 'Five arrows with the original in the middle.',
         [[1, 0, 0, 5, 10, 1]], outline=ARROW, formula=apart),
    case('symmetric_odd_two', 'Three by five, both rows with the original in the middle.',
         [[1, 0, 0, 3, 9, 1], [0, 1, 0, 5, 8, 1]], outline=WEDGE, formula=apart),
    case('symmetric_even', 'Four copies: two lie ahead of the original and one behind.',
         [[1, 1, 0, 4, 12, 1]], outline=ARROW, formula=apart),
    case('symmetric_even_back', 'Two copies with a negative spacing: the other one goes backwards.',
         [[1, 0, 0, 2, -11, 1]], outline=WEDGE, formula=apart),
    case('symmetric_even_overlap', 'Six copies to both sides in a slanted row that overlap.',
         [[2, 1, 2, 6, -3, 1]], outline=BRICK),
    # left out
    case('left_out', 'Two of six in a row are left out.',
         [[1, 0, 0, 6, 10, 0]], outline=ARROW, skip=(2, 4), formula=apart),
    case('left_out_grid', 'Left out of a grid: the numbers run along the second row first.',
         [[1, 0, 0, 3, 11, 0], [0, 1, 0, 4, 8, 0]], outline=WEDGE, skip=(1, 6, 11), formula=apart),
    case('left_out_symmetric', 'Left out of a symmetric grid, where the original is moved to the front.',
         [[1, 0, 0, 3, 9, 1], [0, 1, 0, 4, 8, 1]], outline=ARROW, skip=(1, 5, 6), formula=apart),
    case('left_out_touching', 'Bricks in a row with a gap where two are left out.',
         [[1, 0, 0, 7, 6, 0]], outline=BRICK, skip=(3, 5), formula=total(5 * 72, 3)),
    case('left_out_all', 'All copies but the original are left out.',
         [[0, 1, 1, 4, 20, 0]], skip=(1, 2, 3), formula=apart),
]
