# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Pattern around an axis: a circle, copies that keep their direction, and a staircase."""
from math import cos, pi, radians, sin

import numpy as np

from judge import Case
from occt import Refused, box, cylinder, done, extrude, moved, polygon, turned

# `how` is circle, level or screw. For circle and level `angle` is the angle over all copies, for screw from one copy to
# the next, both in degrees. `centre` is the point that goes round for level. The body is a prism of `outline` with an
# optional round hole, or a pin, at `at`. `base` is a plate [sx, sy, sz, x, y, z] and `disc` a round plate
# [r, h, x, y, z] joined with the copies, all zero for none.


def steps(count, symmetric):
    before = (count - 1) // 2 if symmetric else 0
    return list(range(-before, count - before))


def angles(p):
    """The number and the angle of every copy, the original first."""
    full = p.how != 'screw' and abs(abs(p.angle) - 360) < 1e-9
    ks = steps(p.count, p.symmetric and not full)
    share = p.count if full else max(p.count - 1, 1)
    ks.insert(0, ks.pop(ks.index(0)))
    return [(k, p.angle * k if p.how == 'screw' else p.angle * k / share) for k in ks]


def unit(p):
    return np.array(p.axis, dtype=float) / np.linalg.norm(p.axis)


def rotation(u, degrees):
    """Right-handed around u, by Rodrigues."""
    a = radians(degrees)
    cross = np.array([[0, -u[2], u[1]], [u[2], 0, -u[0]], [-u[1], u[0], 0]])
    return np.eye(3) * cos(a) + cross * sin(a) + np.outer(u, u) * (1 - cos(a))


def placing(p, k, a):
    """The matrix and the shift of one copy."""
    u, o = unit(p), np.array(p.origin, dtype=float)
    r = rotation(u, a)
    if p.how == 'level':
        d = np.array(p.centre, dtype=float) - o
        return np.eye(3), r @ d - d
    return r, o - r @ o + (u * p.rise * k if p.how == 'screw' else 0)


def copy(p, body, k, a):
    if p.how == 'level':
        return moved(body, placing(p, k, a)[1])
    spun = turned(body, a, tuple(unit(p)), tuple(p.origin))
    return moved(spun, unit(p) * p.rise * k) if p.how == 'screw' else spun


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
    direction(p.axis)
    body = one(p)
    shapes = [copy(p, body, k, a) for k, a in angles(p)]
    if p.base[0]:
        shapes.append(box(p.base[:3], p.base[3:]))
    if p.disc[0]:
        shapes.append(cylinder(p.disc[0], p.disc[1], p.disc[2:]))
    return union(shapes)


SCAD = """
u = axis / norm(axis);
full = how != "screw" && abs(abs(angle) - 360) < 1e-9;
before = symmetric && !full ? floor((count - 1) / 2) : 0;
share = full ? count : max(count - 1, 1);
function spun(v, a) = v * cos(a) + cross(u, v) * sin(a) + u * (u * v) * (1 - cos(a));
module one() {
    translate(at) {
        if (shape == "pin") translate([hole[0], hole[1], 0]) cylinder(r = hole[2], h = height);
        else difference() {
            linear_extrude(height) polygon(outline);
            if (hole[2] > 0) translate([hole[0], hole[1], -1]) cylinder(r = hole[2], h = height + 2);
        }
    }
}
module around(a) { translate(origin) rotate(a = a, v = u) translate(-origin) children(); }
for (k = [-before : count - 1 - before]) {
    a = how == "screw" ? angle * k : angle * k / share;
    if (how == "level") translate(spun(centre - origin, a) - (centre - origin)) one();
    else if (how == "screw") translate(u * rise * k) around(a) one();
    else around(a) one();
}
if (base[0] > 0) translate([base[3], base[4], base[5]]) cube([base[0], base[1], base[2]]);
if (disc[0] > 0) translate([disc[2], disc[3], disc[4]]) cylinder(r = disc[0], h = disc[1]);
"""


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
    n = p.count
    if p.shape == 'pin':
        r = p.hole[2]
        return {'volume': n * pi * r * r * p.height, 'bodies': n, 'faces': 3 * n, 'edges': 2 * n,
                'area': n * (2 * pi * r * r + 2 * pi * r * p.height)}
    size, cx, cy, around = area_of(p.outline)
    r = p.hole[2]
    mid = np.array([cx, cy])
    if r:
        mid = (mid * size - np.array(p.hole[:2]) * pi * r * r) / (size - pi * r * r)
    mid = np.array([*(mid + p.at[:2]), p.at[2] + p.height / 2])
    corners = np.array([[x + p.at[0], y + p.at[1], p.at[2] + z] for x, y in p.outline for z in (0, p.height)])
    places = [placing(p, k, a) for k, a in angles(p)]
    centre = np.mean([m @ mid + t for m, t in places], axis=0)
    all_corners = np.concatenate([corners @ m.T + t for m, t in places])
    cut = pi * r * r
    sides = len(p.outline)
    return {'volume': n * (size - cut) * p.height, 'bodies': n, 'centre': list(centre),
            'box': [*all_corners.min(axis=0), *all_corners.max(axis=0)],
            'area': n * (2 * (size - cut) + (around + 2 * pi * r) * p.height),
            'faces': n * (sides + 2 + (1 if r else 0)), 'edges': n * (3 * sides + (2 if r else 0))}


def sizes(m):
    """For turns by other angles than quarters: OpenSCAD rounds the turned corners to its grid, which bends flat
    four-cornered sides into two triangles. Its sizes still hold; its numbers of faces and edges mean nothing."""
    return {'volume': m.volume, 'area': m.area, 'centre': m.centre, 'inertia': m.inertia, 'box': m.box}


def total(volume, bodies, **more):
    return lambda p: {'volume': volume, 'bodies': bodies, **more}


L = [[0, 0], [6, 0], [6, 2], [2, 2], [2, 5], [0, 5]]
WEDGE = [[0, 0], [7, 0], [0, 4]]
ARROW = [[0, 0], [4, 0], [4, -1], [7, 1], [4, 3], [4, 2], [0, 2]]
BRICK = [[0, 0], [6, 0], [6, 4], [0, 4]]
TINY = [[0, 0], [0.3, 0], [0, 0.2]]


def case(name, why, how, count, angle, axis=(0, 0, 1), origin=(0, 0, 0), symmetric=0, rise=0, centre=(0, 0, 0),
         outline=L, height=3, at=(12, 0, 0), hole=(0, 0, 0), shape='prism', base=(0, 0, 0, 0, 0, 0),
         disc=(0, 0, 0, 0, 0), **more):
    given = dict(how=how, count=count, angle=angle, axis=list(axis), origin=list(origin), symmetric=symmetric,
                 rise=rise, centre=list(centre), shape=shape, outline=outline, height=height, at=list(at),
                 hole=list(hole), base=list(base), disc=list(disc))
    return Case(name, why, given, occt=pattern, scad=SCAD, **more)


CASES = [
    # full turn
    case('full_five', 'Five brackets around z.', 'circle', 5, 360, formula=apart),
    case('full_slanted_axis', 'Arrows around a slanted axis that does not pass through the origin.', 'circle', 6, 360,
         axis=(1, 1, 1), origin=(3, -2, 5), outline=ARROW, at=(20, 0, 0), formula=apart, scad_is=sizes),
    case('full_negative', 'A full turn the other way round, about a slanted axis.', 'circle', 7, -360,
         axis=(0, 1, 2), origin=(-4, 0, 1), outline=WEDGE, at=(18, 0, 0), formula=apart, scad_is=sizes),
    case('full_pinwheel', 'Four bars that close a square frame, face against face.', 'circle', 4, 360,
         outline=[[-10, 5], [5, 5], [5, 10], [-10, 10]], at=(0, 0, 0),
         formula=total(4 * 15 * 5 * 3, 1, faces=10, edges=24)),
    case('full_overlap_middle', 'Five bars that all cross the axis: the middle counts once.', 'circle', 5, 360,
         outline=[[-3, -1], [20, -1], [20, 1.5], [-3, 1.5]], at=(0, 0, 0)),
    case('full_far', 'Far from the origin, with the axis there too.', 'circle', 4, 360, axis=(2, -1, 2),
         origin=(10000, -12000, 7000), outline=ARROW, at=(10030, -12000, 7000), formula=apart, scad_is=sizes),
    case('full_on_disc', 'Wedges that stand on a round disc.', 'circle', 9, 360, outline=WEDGE, at=(14, 0, 2),
         disc=(25, 2, 0, 0, 0)),
    case('full_pins_on_disc', 'Eight round pins on a round disc, like the bolts of a flange.', 'circle', 8, 360,
         outline=[], height=6, shape='pin', hole=(0, 0, 2), at=(18, 0, 3), disc=(25, 3, 0, 0, 0)),
    case('full_hundred', 'A hundred and twenty tiny wedges around a huge plate.', 'circle', 120, 360, outline=TINY,
         height=0.4, at=(450, 0, 2), base=(1000, 1000, 2, -500, -500, 0)),
    case('full_holes', 'Plates with a round hole around a slanted axis.', 'circle', 3, 360, axis=(1, 0, 1),
         outline=BRICK, hole=(2, 2, 1.2), at=(10, 8, 0), formula=apart),
    # part of a turn, one side
    case('part_four', 'Four copies over 120 degrees, the last one at its end.', 'circle', 4, 120, at=(20, 0, 0),
         formula=apart),
    case('part_negative', 'A negative angle about the x axis turns the other way.', 'circle', 4, -270,
         axis=(1, 0, 0), origin=(0, 2, -3), outline=ARROW, at=(0, 12, 0), formula=apart),
    case('part_slanted', 'Part of a turn about a slanted axis away from the origin.', 'circle', 5, 200,
         axis=(1, -2, 2), origin=(7, 4, -6), outline=WEDGE, at=(25, 4, -6), formula=apart, scad_is=sizes),
    case('part_flip', 'Two copies over half a turn about an axis in the plane: the second one is flipped over.',
         'circle', 2, 180, axis=(1, 1, 0), outline=ARROW, at=(10, 0, 4), formula=apart),
    case('part_overlap', 'Arrows that run into each other at small angles.', 'circle', 4, 24, outline=ARROW,
         at=(4, 0, 0)),
    # part of a turn, symmetric
    case('sym_odd', 'Five brackets over 90 degrees with the original in the middle.', 'circle', 5, 90,
         symmetric=1, at=(30, 0, 0), formula=apart),
    case('sym_even', 'Four copies to both sides: one more lies where the angle leads.', 'circle', 4, 90,
         symmetric=1, at=(30, 0, 0), formula=apart),
    case('sym_even_negative', 'The same with a negative angle: the extra copy goes clockwise.', 'circle', 4, -90,
         symmetric=1, outline=ARROW, at=(30, 0, 0), formula=apart),
    case('sym_two_slanted', 'Two copies symmetric over 120 degrees about a slanted axis: one lies ahead.',
         'circle', 2, 120,
         axis=(1, 1, 1), origin=(1, 1, 1), symmetric=1, outline=WEDGE, at=(20, 0, 0), formula=apart),
    case('sym_odd_overlap', 'Three bars across the axis, symmetric, that overlap in the middle.', 'circle', 3, 100,
         symmetric=1, outline=[[-4, 0], [18, 0], [18, 3], [-4, 3]], at=(0, 0, 0)),
    # copies that keep their direction
    case('level_full', 'Five arrows on a circle that all point the same way.', 'level', 5, 360, outline=ARROW,
         at=(16, 0, 0), centre=(18, 1, 1), formula=apart),
    case('level_slanted', 'Level copies around a slanted axis away from the origin.', 'level', 6, 360,
         axis=(1, 1, 2), origin=(5, -5, 2), outline=WEDGE, at=(30, -5, 2), centre=(31, -4, 3), formula=apart),
    case('level_part_negative', 'Level copies over a negative part of a turn, to both sides, an even number.',
         'level', 4, -100, symmetric=1, outline=L, at=(25, 0, 0), centre=(27, 2, 0), formula=apart),
    case('level_overlap', 'Level copies of a big plate that overlap each other.', 'level', 4, 360,
         outline=[[0, 0], [10, 0], [10, 7], [0, 7]], at=(1, 0, 0), centre=(6, 3.5, 1.5)),
    case('level_offset_point', 'The point that goes round is not inside the body.', 'level', 3, 120,
         origin=(0, 0, 0), outline=ARROW, at=(2, 0, 0), centre=(20, 10, 0), formula=apart),
    # staircase
    case('stair_up', 'Eighteen steps of 30 degrees: more than one turn.', 'screw', 18, 30, rise=2,
         outline=[[3, -1], [12, -3], [12, 3], [3, 1]], height=1.5, at=(0, 0, 0)),
    case('stair_clockwise', 'A staircase with a negative angle and a rising axis.', 'screw', 7, -50, rise=4,
         outline=ARROW, at=(10, 0, 0), formula=apart),
    case('stair_slanted_down', 'A slanted axis away from the origin, with a negative rise.', 'screw', 5, 120,
         axis=(1, 1, 1), origin=(-3, 8, 4), rise=-3 * 3 ** 0.5, outline=WEDGE, at=(12, 8, 4), formula=apart),
    case('stair_symmetric_even', 'Six steps to both sides: three lie above the original and two below.', 'screw', 6,
         40, rise=5, symmetric=1, outline=ARROW, at=(15, 0, 0), formula=apart),
    case('stair_touching', 'Quarter turns that rise by their height: the steps rest on each other.', 'screw', 6, 90,
         rise=3, outline=[[-2, -2], [10, -2], [10, 6], [-2, 6]], at=(0, 0, 0)),
    case('stair_no_turn', 'A staircase without an angle is a row along the axis.', 'screw', 4, 0,
         axis=(0, 3, 4), rise=10, outline=ARROW, at=(5, 0, 0), formula=apart),
    case('stair_around_column', 'Steps that stick out of a round column.', 'screw', 8, 45, rise=2.5,
         outline=[[4, -2], [14, -3], [14, 3], [4, 2]], height=1.5, at=(0, 0, 0), disc=(5, 20, 0, 0, 0)),
    case('stair_slanted_free', 'Steps of 70 degrees around a slanted axis.', 'screw', 6, 70, axis=(2, 1, 2),
         origin=(-3, 8, 4), rise=-9, outline=WEDGE, at=(12, 8, 4), formula=apart, scad_is=sizes),
    case('no_axis', 'An axis of length 0 has to be refused.', 'circle', 4, 360, axis=(0, 0, 0), refused=True),
]
