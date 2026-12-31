# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Repair: faces that look the wrong way, one, some or all of them, hollows and second bodies.

`damage` turn: the faces in `k` run and look the other way. mark: only the mark that says where outside is differs.
keep: only the faces in `k` stay. See ops/healing_outlines.py for how faces are counted. Shape tube: `r` outside,
`inner` inside, `height`; faces bottom, top, outer wall, inner wall. `second`: a box [x, y, z, sx, sy, sz] whose faces
come after those of the prism, bottom, top and four walls.

OpenCascade sews the broken faces and makes the solid itself where the case has no hollow and no second body; with a
hollow or a second body it builds the right answer."""
from math import pi

from OCP.BRepBuilderAPI import BRepBuilderAPI_Sewing
from OCP.ShapeFix import ShapeFix_Solid
from OCP.TopAbs import TopAbs_SHELL
from OCP.TopoDS import TopoDS

from judge import Case
import occt as o
from ops.healing_outlines import (BOX, ELL, HEX, HOLES, PRISM, broken, flat_faces, prism_numbers, prism_occt, sewn)


def faces_of(solid, which):
    """OpenCascade's own faces of a body, the chosen ones turned round, sewn and made a solid again."""
    sewing = BRepBuilderAPI_Sewing(0.01)
    for number, face in enumerate(o.faces(solid)):
        sewing.Add(TopoDS.Face_s(face.Reversed()) if number in which else face)
    sewing.Perform()
    shells = o.parts(sewing.SewedShape(), TopAbs_SHELL)
    if len(shells) != 1:
        raise o.Refused('OpenCascade sews %d shells' % len(shells))
    return ShapeFix_Solid().SolidFromShell(shells[0])


def flat(name, why, way, height, damage, k, at=(0, 0, 0)):
    """A prism without holes, broken and repaired by OpenCascade itself."""
    way = [list(map(float, q)) for q in way]
    at = list(map(float, at))
    occt = lambda p: sewn(broken(flat_faces(p.way, [], p.height, p.at), p.damage, p.k), p.reach, True)
    return Case(name, why, dict(shape='prism', way=way, height=float(height), holes=[], at=at, damage=damage, k=k,
                                reach=0.01, fill=0), occt=occt, scad=PRISM,
                formula=lambda p: prism_numbers(way, [], height, at))


def holed(name, why, height, damage, k, which=()):
    """A plate with two holes. `which`: the faces of OpenCascade's own body that it gets turned, when it can."""
    given = dict(shape='prism', way=[list(map(float, q)) for q in BOX], height=float(height),
                 holes=[list(map(float, h)) for h in HOLES], at=[0.0, 0.0, 0.0], damage=damage, k=k, reach=0.01, fill=0)
    occt = lambda p: faces_of(prism_occt(BOX, HOLES, height), which)
    return Case(name, why, given, occt=occt, scad=PRISM, formula=lambda p: prism_numbers(BOX, HOLES, height))


def tube_numbers(r, inner, h):
    ring = pi * (r * r - inner * inner)
    return {'volume': ring * h, 'area': 2 * ring + 2 * pi * (r + inner) * h, 'centre': [0, 0, h / 2],
            'box': [-r, -r, 0, r, r, h], 'bodies': 1, 'cavities': 0, 'faces': 4, 'edges': 4}


def tube(name, why, r, inner, h, damage, k, which):
    return Case(name, why, dict(shape='tube', r=[float(r), float(r)], inner=float(inner), height=float(h),
                                at=[0.0, 0.0, 0.0], damage=damage, k=k, reach=0.01, fill=0),
                occt=lambda p: faces_of(o.cut(o.cylinder(r, h), o.cylinder(inner, h + 2, (0, 0, -1))), which),
                scad='difference() { cylinder(r = r[0], h = height); '
                     'translate([0, 0, -1]) cylinder(r = inner, h = height + 2); }',
                formula=lambda p: tube_numbers(r, inner, h))


OUT = [[-30, -30], [30, -30], [30, 30], [-30, 30]]


def box_area(s):
    return 2 * (s[0] * s[1] + s[1] * s[2] + s[2] * s[0])


def two(name, why, damage, k, second, hollow):
    """A box of 60 x 60 x 40 and a second one, inside as a hollow or beside it as a body."""
    at, size = second[:3], second[3:]
    way = [list(map(float, q)) for q in OUT]
    outer, inner = 60.0 * 60 * 40, size[0] * size[1] * size[2]
    sign = -1 if hollow else 1
    volume = outer + sign * inner
    mid = [at[i] + size[i] / 2 for i in range(3)]
    centre = [(outer * c + sign * inner * mid[i]) / volume for i, c in enumerate((0, 0, 20))]
    low = [min(a, at[i]) for i, a in enumerate((-30, -30, 0))]
    high = [max(a, at[i] + size[i]) for i, a in enumerate((30, 30, 40))]

    def occt(p):
        one, other = o.box((60, 60, 40), (-30, -30, 0)), o.box(size, at)
        return o.cut(one, other) if hollow else o.compound([one, other])

    scad = ('%s() { translate([-30, -30, 0]) cube([60, 60, 40]); '
            'translate([second[0], second[1], second[2]]) cube([second[3], second[4], second[5]]); }'
            % ('difference' if hollow else 'union'))
    return Case(name, why, dict(shape='two', way=way, height=40.0, holes=[], at=[0.0, 0.0, 0.0],
                                second=list(map(float, second)), damage=damage, k=k, reach=0.01, fill=0),
                occt=occt, scad=scad,
                formula=lambda p: {'volume': volume, 'area': box_area((60, 60, 40)) + box_area(size), 'centre': centre,
                                   'box': low + high, 'bodies': 1 if hollow else 2, 'cavities': 1 if hollow else 0,
                                   'faces': 12, 'edges': 24})


ALL = [[i] for i in range(6)]
SECOND = [[i] for i in range(6, 12)]


def lids(name, why, way, height):
    """Only bottom and top of a prism: two faces that share nothing stay two sheets."""
    way = [list(map(float, q)) for q in way]
    area = prism_numbers(way, [], height)['volume'] / height

    def occt(p):
        return o.compound([o.polygon([(x, y, 0) for x, y in way]), o.polygon([(x, y, height) for x, y in way])])

    return Case(name, why, dict(shape='prism', way=way, height=float(height), holes=[], at=[0.0, 0.0, 0.0],
                                damage='keep', k=[0, 1], reach=0.01, fill=0), occt=occt,
                scad='for (z = [0, height]) translate([0, 0, z]) linear_extrude(1) polygon(way);',
                scad_is=lambda m: {'area': m.volume},
                formula=lambda p: {'area': 2 * area, 'faces': 2, 'edges': 2 * len(way)})


def no_size(name, why, r):
    return Case(name, why, dict(shape='tube', r=[float(r), float(r)], inner=0.0, height=10.0, at=[0.0, 0.0, 0.0],
                                damage='none', k=[0], reach=0.01, fill=0),
                occt=lambda p: made(p), refused=True)


def made(p):
    try:
        return o.cylinder(p.r[0], p.height)
    except Exception as error:      # OpenCascade's own words for a radius that is none
        raise o.Refused(type(error).__name__) from None


CASES = [
    flat('top_turned', 'The top of a box looks into the body.', BOX, 10, 'turn', [[1]]),
    flat('wall_turned', 'A wall of a hexagon prism looks into the body.', HEX, 12, 'turn', [[4]]),
    flat('every_second_face', 'Every second face of a hexagon prism looks into the body.', HEX, 12, 'turn',
         [[0], [2], [4], [6]]),
    flat('all_turned', 'All faces look into the box: it is inside out.', BOX, 10, 'turn', ALL),
    flat('mark_only', 'Only the mark of one face is wrong, its outline runs as before.', ELL, 10, 'mark', [[3]]),
    flat('every_mark', 'The mark of every face of an L prism is wrong.', ELL, 10, 'mark', [[i] for i in range(8)]),
    holed('hole_wall_turned', 'The round wall of one hole looks into the plate.', 8, 'turn', [[7]], which=(5,)),
    holed('lid_with_holes_turned', 'The top with its two holes and a hole wall look the wrong way.', 8, 'turn',
          [[1], [6]], which=(1, 6)),
    tube('tube_all_turned', 'A tube that is inside out, round walls and ring lids.', 10, 6, 20, 'turn',
         [[0], [1], [2], [3]], (0, 1, 2, 3)),
    tube('tube_wall_turned', 'The inner wall of a thin tube looks the wrong way.', 10, 9.9, 20, 'turn', [[3]], (1,)),
    two('hollow_looks_solid', 'A box inside a box as if it were a body of its own: it is a hollow.', 'none', [0],
        [-10, -12, 10, 20, 24, 18], True),
    two('hollow_outer_turned', 'The outer faces of a hollow box look inwards.', 'turn', ALL,
        [-10, -12, 10, 20, 24, 18], True),
    two('second_body_inside_out', 'A second box beside the first one is inside out.', 'turn', SECOND,
        [40, -5, 0, 10, 12, 15], False),
    two('second_body_one_face', 'One face of the second body looks the wrong way.', 'turn', [[9]],
        [40, -5, 0, 10, 12, 15], False),
    lids('faces_sharing_nothing', 'Only the two lids are left: two sheets that do not touch.', HEX, 12),
    flat('far_away', 'Ten metres away with three faces turned.', ELL, 10, 'turn', [[0], [3], [5]],
         at=(7000, -6000, 4000)),
    flat('tiny_on_huge', 'A plate of 0.25 mm height under a metre of width, its top turned.',
         [[0, 0], [1000, 0], [1000, 500], [0, 500]], 0.25, 'turn', [[1]]),
    no_size('radius_below_zero', 'A round wall with a radius below zero is no surface.', -5),
    no_size('radius_zero', 'A round wall with no radius at all.', 0),
]
