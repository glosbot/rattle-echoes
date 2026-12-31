# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Repair: edges and faces that are too small go, those just above the limit of 0.01 mm stay.

`way`, `height`, `holes` say the good prism. `damage` cut: corner number and leg of every corner that is cut off by a
sliver. split: edge number and the length of a short piece at its end. spot: x, y, radius and 1 for a disc in the hole,
in the top. gap: every side ends that far before its corners. none: the body as it is.

OpenCascade repairs short pieces in a line and spots itself (sewing and joining faces in one plane). It has no exact
repair of a cut corner: its fix of small faces leaves 11998.999 mm3 for 12000 on a box of 40 x 30 x 10, and sewing
keeps the sliver; so the good body is built. An open spot with no disc stays open after its sewing, so that case is
built too."""
from math import pi, sqrt

from judge import Case
import occt as o
from ops.healing_outlines import (BOX, ELL, HEX, MEASURES, PRISM, circle, flat_faces, line, prism_numbers, prism_occt,
                                  sewn)


def cut_way(way, rows):
    """The outline with corners cut off."""
    out = list(way)
    for number, leg in sorted(rows, reverse=True):
        number = int(number)
        p, before, after = way[number], way[number - 1], way[(number + 1) % len(way)]
        new = []
        for q in (before, after):
            d = sqrt((q[0] - p[0]) ** 2 + (q[1] - p[1]) ** 2)
            new.append([p[0] + (q[0] - p[0]) / d * leg, p[1] + (q[1] - p[1]) / d * leg])
        out[number:number + 1] = new
    return out


def split_way(way, rows):
    out = list(way)
    for number, length in sorted(rows, reverse=True):
        number = int(number)
        a, b = way[number], way[(number + 1) % len(way)]
        d = sqrt((b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2)
        out.insert(number + 1, [b[0] - (b[0] - a[0]) / d * length, b[1] - (b[1] - a[1]) / d * length])
    return out


def split_repair(way, height, rows):
    return lambda p: sewn(flat_faces(split_way(way, rows), [], height, p.at), 0.001, True)


def spot_repair(way, height, rows):
    def occt(p):
        faces = flat_faces(way, [], height, p.at)
        for x, y, r, disc in rows:
            at = (x + p.at[0], y + p.at[1], height + p.at[2])
            faces[1][3].append(circle(at, r, True))
            if disc:
                faces.append([(0, 0, height + p.at[2]), (0, 0, 1.0), False, [circle(at, r, False)]])
        return sewn(faces, 0.001, True)
    return occt


def case(name, why, way, height, damage, k, reach=0.01, holes=(), at=(0, 0, 0), occt=None, facets=None):
    way = [list(map(float, q)) for q in way]
    holes = [list(map(float, h)) for h in holes]
    at = list(map(float, at))
    scad = PRISM.replace('height + 2)', 'height + 2, $fn = %d)' % facets) if facets else PRISM
    return Case(name, why, dict(shape='prism', way=way, height=float(height), holes=holes, at=at, damage=damage, k=k,
                                reach=float(reach), fill=0),
                occt=occt or (lambda p: prism_occt(way, holes, height, at)), scad=scad,
                formula=lambda p: prism_numbers(way, holes, height, at), scad_is=MEASURES if facets else None)


def nothing_left(name, why, side):
    way = [[0.0, 0.0], [float(side), 0.0], [0.0, float(side)]]
    return Case(name, why, dict(shape='prism', way=way, height=float(side), holes=[], at=[0.0, 0.0, 0.0],
                                damage='none', k=[0], reach=0.01, fill=0),
                occt=lambda p: tiny(p), refused=True)


def tiny(p):
    try:
        return o.extrude(o.polygon(p.way), p.height)
    except Exception as error:      # OpenCascade takes points this near each other for one
        raise o.Refused(type(error).__name__) from None


BIG = [[0, 0], [2000, 0], [2000, 1000], [0, 1000]]
STEP = [[0, 0], [20, 0], [20, 0.012], [40, 0.012], [40, 30], [0, 30]]

CASES = [
    case('sliver_at_a_corner', 'A corner of a box is cut off by 0.004 mm: a face 0.0057 mm wide.', BOX, 10, 'cut',
         [[1, 0.004]]),
    case('two_slivers', 'Two corners of a hexagon prism are cut off by 0.005 mm.', HEX, 12, 'cut',
         [[1, 0.005], [4, 0.005]]),
    case('sliver_just_below', 'The corner face is 0.0099 mm wide: it goes.', BOX, 10, 'cut', [[1, 0.007]]),
    # 0.0072 leaves a face 0.01018 mm wide and two edges as long: all above the limit, so it stays.
    case('sliver_just_above', 'The corner face is 0.0102 mm wide: it stays.', cut_way(BOX, [[1, 0.0072]]), 10, 'none',
         [0]),
    case('corner_cut_stays', 'A corner cut off by 0.02 mm stays, its faces and edges are counted.',
         cut_way(BOX, [[1, 0.02]]), 10, 'none', [0]),
    case('short_piece', 'A wall ends in a piece of 0.004 mm that goes on straight.', BOX, 10, 'split', [[0, 0.004]],
         occt=split_repair(BOX, 10, [[0, 0.004]])),
    case('short_pieces', 'Three walls of an L prism have short pieces at their ends.', ELL, 10, 'split',
         [[0, 0.006], [2, 0.003], [5, 0.008]], occt=split_repair(ELL, 10, [[0, 0.006], [2, 0.003], [5, 0.008]])),
    case('spot_with_disc', 'A hole of 0.003 mm in the top with a disc in it.', BOX, 10, 'spot', [[12, 9, 0.003, 1]],
         occt=spot_repair(BOX, 10, [[12, 9, 0.003, 1]])),
    case('spot_without_disc', 'A hole of 0.003 mm in the top, open.', BOX, 10, 'spot', [[12, 9, 0.003, 0]]),
    case('hole_just_above', 'A hole of 0.04 mm right through a plate is a hole and stays.', BOX, 8, 'none', [0],
         holes=[[12, 9, 0.02]], facets=720),
    case('step_stays', 'A step of 0.012 mm in a wall: its face stays.', STEP, 10, 'none', [0]),
    case('tiny_gaps', 'Every side ends 0.002 mm before its corners.', ELL, 10, 'gap', [0.002]),
    case('far_away', 'Ten metres away, a corner cut off by 0.004 mm.', BOX, 10, 'cut', [[2, 0.004]],
         at=(7000, -6000, 4000)),
    case('tiny_on_huge', 'A corner of a plate of two metres is cut off by 0.004 mm.', BIG, 10, 'cut', [[1, 0.004]]),
    nothing_left('all_too_small', 'A body of a hundredth of a millionth of a millimetre: nothing is left.', 1e-8),
    nothing_left('flat_and_tiny', 'A body whose corners are all one point.', 1e-9),
]
