# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Emboss on a flat face: outlines raised and sunk, with and without leaning walls, and reliefs.

`base`, `size` and `at` say the body, `seat` the point of the face where the origin of the stamp lands, `dir` where
its x leads. `areas`, `height`, `slope` (degrees) and `relief` say the stamp, see `ops/deform_wrap_help`; `blocks` [x,
y, z, sx, sy, sz] with `bore` [x, y, r], `frustum` and `dome` are reliefs.

OpenCascade: prisms, lofts through the offset outlines and turned profiles, joined or cut. OpenSCAD: polyhedra and
cylinders.
"""
import math

import numpy as np

import occt
from ops.deform_wrap_help import (Names, Refused, area_at, base_scad, base_shape, base_surface, carried, disc, face,
                                  flat_mesh, fmt, height_of, plain, polyhedron, rect, region_at, regions, relief,
                                  simpson,
                                  slope_of, sunk, vec, wire)


def placed(shape, surface):
    """From the flat place of the stamp to the seat."""
    from OCP.gp import gp_Ax3, gp_Dir, gp_Pnt, gp_Trsf
    change = gp_Trsf()
    frame = gp_Ax3(gp_Pnt(*map(float, surface.p)), gp_Dir(*map(float, surface.n)), gp_Dir(*map(float, surface.x)))
    change.SetTransformation(frame, gp_Ax3())
    return occt.placed(shape, change)


def border(ring, z, hole):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
    if ring[0] == 'circle':
        from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Pnt
        c = gp_Ax2(gp_Pnt(float(ring[1][0]), float(ring[1][1]), float(z)), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0))
        return wire([BRepBuilderAPI_MakeEdge(gp_Circ(c, float(ring[2]))).Edge()])
    pts = [(x, y, z) for x, y in ring[1]]
    return wire([occt.line(pts[i], pts[(i + 1) % len(pts)]) for i in range(len(pts))])


def lofted(low, high, z0, z1):
    from OCP.BRepOffsetAPI import BRepOffsetAPI_ThruSections
    maker = BRepOffsetAPI_ThruSections(True, True)
    maker.AddWire(border(low, z0, False))
    maker.AddWire(border(high, z1, False))
    return occt.done(maker, 'loft')


def prism(region, z0, z1, inset):
    """The solid of one area between two heights, whose borders are moved in by `inset(z)`."""
    low, high = region_at(region, inset(z0)), region_at(region, inset(z1))
    shape = lofted(low[0], high[0], z0, z1)
    for a, b in zip(low[1], high[1]):
        shape = occt.cut(shape, lofted(a, b, z0, z1))
    return shape


def turned_relief(p):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
    from OCP.GC import GC_MakeArcOfCircle
    from OCP.gp import gp_Pnt
    centre, radius, h = relief(p)
    s = -1 if sunk(p) else 1
    a, b = float(radius(0.0)), float(radius(h))
    edges = [occt.line((0, 0, 0), (a, 0, 0))]
    if hasattr(p, 'frustum'):
        edges.append(occt.line((a, 0, 0), (b, 0, s * h)))
    else:
        mid = float(radius(h / 2))
        arc = GC_MakeArcOfCircle(gp_Pnt(a, 0, 0), gp_Pnt(mid, 0, s * h / 2), gp_Pnt(b, 0, s * h)).Value()
        edges.append(BRepBuilderAPI_MakeEdge(arc).Edge())
    if b > 1e-9:
        edges.append(occt.line((b, 0, s * h), (0, 0, s * h)))
    edges.append(occt.line((0, 0, s * h), (0, 0, 0)))
    return occt.moved(occt.revolve(face(wire(edges))), (centre[0], centre[1], 0))


def stepped(p):
    """Blocks joined, with a bore through them."""
    shape = occt.join(*[occt.box(b[3:], b[:3]) for b in p.blocks])
    if hasattr(p, 'bore'):
        shape = occt.cut(shape, occt.cylinder(p.bore[2], 40, (p.bore[0], p.bore[1], -20)))
    return shape


def flat_tools(p):
    s = -1 if sunk(p) else 1
    if hasattr(p, 'areas'):
        h, t = height_of(p), slope_of(p)
        z0, z1 = sorted((0.0, s * h))
        return [prism(r, z0, z1, lambda z: s * z * t) for r in regions(p.areas)]
    if hasattr(p, 'blocks'):
        low = min(s * b[2] if s > 0 else -(b[2] + b[5]) for b in p.blocks)
        high = max((b[2] + b[5]) if s > 0 else -b[2] for b in p.blocks)
        if high <= 0:
            raise Refused('nothing of the relief lies on that side of z = 0')
        if low > 1e-9:
            raise Refused('the relief stands free above the plane')
        return [stepped(p)]
    return [turned_relief(p)]


def stamped(p):
    surface, shape = base_surface(p), base_shape(p)
    if hasattr(p, 'areas'):
        height_of(p)
        carried(p, surface, shape)
    for tool in flat_tools(p):
        shape = (occt.cut if sunk(p) else occt.join)(shape, placed(tool, surface))
    return shape


# OpenSCAD: the same in the flat place, turned to the seat

def scad(p, level):
    surface = base_surface(p)
    n = 48 * level
    s = -1 if sunk(p) else 1
    root = 0.5
    place = 'multmatrix([%s])' % ', '.join(vec([surface.x[i], surface.y[i], surface.n[i],
        surface.p[i]]) for i in range(3))
    tools = []
    if hasattr(p, 'areas'):
        h, t = height_of(p), slope_of(p)
        z0, z1 = sorted((-s * root, s * h))
        for r in regions(p.areas):
            outer, holes = r
            if outer[0] == 'circle' and not holes:
                a = outer[2] - s * z0 * t
                b = outer[2] - s * z1 * t
                tools.append('translate([%s, %s, %s]) cylinder(r1 = %s, r2 = %s, h = %s, $fn = %d);' % (
                    fmt(outer[1][0]), fmt(outer[1][1]), fmt(z0), fmt(a), fmt(b), fmt(z1 - z0), n))
            else:
                k = 1 if outer[0] == 'poly' and all(h[0] == 'poly' for h in holes) else 6 * level
                tools.append(polyhedron(*flat_mesh(r, [z0, z1], lambda z: s * z * t, k, lambda xyz: xyz)))
    elif hasattr(p, 'blocks'):
        # The sides of the blocks that stand on the plane go on into the body
        parts = []
        for x, y, z, a, b, c in p.blocks:
            if s > 0 and z <= 0:
                z, c = -root, c + z + root
            if s < 0 and z + c >= 0:
                c = root - z
            parts.append('translate(%s) cube(%s);' % (vec([x, y, z]), vec([a, b, c])))
        text = 'union() { %s }' % ' '.join(parts)
        if hasattr(p, 'bore'):
            text = 'difference() { %s translate([%s, %s, -20]) cylinder(r = %s, h = 40, $fn = %d); }' % (
                text, fmt(p.bore[0]), fmt(p.bore[1]), fmt(p.bore[2]), n)
        tools.append(text)
    else:
        centre, radius, h = relief(p)
        if hasattr(p, 'frustum'):
            profile = [(float(radius(z)), s * z) for z in (0.0, h)]
        else:
            # Even steps of the angle on the ball, which stays fine at the top
            big = p.dome[2]
            low = math.asin((big - h) / big)
            profile = [(big * math.cos(a), s * (big * math.sin(a) - big + h))
                       for a in np.linspace(low, math.pi / 2, 12 * level + 1)]
        profile = [(profile[0][0], -s * root), *profile]
        profile += [(0.0, s * h), (0.0, -s * root)]
        profile = [(max(r, 0.0), z) for r, z in profile]
        tools.append('translate([%s, %s, 0]) rotate_extrude($fn = %d) polygon([%s]);' % (
            fmt(centre[0]), fmt(centre[1]), n, ', '.join(map(vec, profile))))
    body = base_scad(p, level)
    tools = ' '.join('%s %s' % (place, t) for t in tools)
    return ('difference() { %s %s }' if sunk(p) else 'union() { %s %s }') % (body, tools)


def scad_text(given):
    p = Names(given)
    texts = [scad(p, k) for k in (1, 2, 4)]
    return 'if ($fn == 192) { %s } else if ($fn == 96) { %s } else { %s }' % (texts[2], texts[1], texts[0])


def volume(counts):
    """Areas: the integral of the area of the offset outline over the heights, a polynomial of degree 2."""
    def formula(p):
        s = -1 if sunk(p) else 1
        more = simpson(lambda d: area_at(p.areas, d * slope_of(p)), 0, p.height, 4)
        return dict(counts, volume=plain(p) + s * more)
    return formula


def case(name, why, params, formula=True, **more):
    from judge import Case
    params.setdefault('at', [0, 0, 0])
    params.setdefault('dir', [1.0, 0.0, 0.0])
    params.setdefault('relief', 'raised')
    if formula is True:
        formula = volume({'bodies': 1})
    if more.get('refused'):
        return Case(name, why, params, occt=stamped, **more)
    if 'no_scad' not in more:
        more['scad'] = lambda: scad_text(params)
    return Case(name, why, params, occt=stamped, formula=formula, **more)


PLATE = dict(base='block', size=[40, 30, 8], seat=[20, 15, 8])
SIDE = dict(base='block', size=[40, 30, 20], seat=[20, 0, 10])
PIN = dict(base='pin', size=[12, 20], seat=[0, 0, 20])
TUBE = dict(base='tube', size=[20, 10, 12], seat=[15, 0, 12])
L = [0, 0, -10, -7, 8, -7, 8, -2, -3, -2, -3, 7, -10, 7]


def given(base, areas, height, **more):
    return dict(base, areas=areas, height=height, **more)


def with_relief(base, **more):
    return dict(base, **more)


def cap(r, h):
    """The volume of a cap of the height h of a ball of the radius r."""
    return math.pi * h * h * (3 * r - h) / 3


def frustum(a, b, h):
    return math.pi * h / 3 * (a * a + a * b + b * b)


def by(value):
    return lambda p: {'volume': plain(p) + value, 'bodies': 1}


CASES = [
    case('raised_rectangle', 'A rectangle raised from the top of a plate.', given(PLATE, [rect(-8, -5, 8, 5)], 2.0)),
    case('sunk_rectangle', 'A rectangle sunk into a plate.', given(PLATE, [rect(-8, -5, 8, 5)], 2.0, relief='cut')),
    case('leaning_raised', 'Leaning walls: the raised part gets narrower outwards.',
         given(PLATE, [rect(-8, -5, 8, 5)], 3.0, slope=15)),
    case('leaning_sunk', 'Leaning walls: the sunk part gets narrower inwards.',
         given(PLATE, [rect(-8, -5, 8, 5)], 3.0, slope=15, relief='cut')),
    case('leaning_disc', 'A disc with leaning walls is a frustum.', given(PLATE, [disc(2, 1, 6)], 2.5, slope=30)),
    case('outline_with_hole', 'A frame with leaning walls: its hole grows while its outside shrinks.',
         given(PLATE, [rect(-10, -8, 10, 8), rect(-5, -4, 5, 4, 1)], 2.0, slope=10)),
    case('ring_sunk', 'A ring sunk into a plate: the hole of its outline stays standing.',
         given(PLATE, [disc(0, 0, 9), disc(0, 0, 5, 1)], 1.5, relief='cut')),
    case('several_areas', 'Three areas at once: an L, a triangle and a disc.',
         given(PLATE, [L, [0, 0, 1, 1, 12, 1, 6, 10], disc(13, -7, 3)], 1.5)),
    case('l_sunk_leaning', 'An L with leaning walls has one corner that turns inwards.',
         given(PLATE, [L], 2.0, slope=20, relief='cut')),
    case('side_face_turned', 'On a side face, the stamp turned by 30 degrees.',
         dict(given(SIDE, [rect(-7, -4, 7, 4)], 1.5), dir=[math.cos(math.pi / 6), 0.0, math.sin(math.pi / 6)])),
    case('just_inside_the_border', 'The stamp ends 0.05 mm inside the border of the face.',
         given(PLATE, [rect(-19.95, -14.95, 19.95, 14.95)], 1.0)),
    case('tiny_on_huge', 'A stamp of 0.2 mm on a plate of a metre.',
         given(dict(base='block', size=[1000, 800, 5], seat=[500, 400, 5]), [rect(-0.1, -0.1, 0.1, 0.1)], 0.1)),
    case('far_away', 'Ten metres from the origin.',
         dict(given(PLATE, [rect(-8, -5, 8, 5)], 2.0, slope=10), at=[10000, -8000, 6000], seat=[10020, -7985, 6008]),
         no_scad='OpenSCAD moves corners to a grid and writes them with 24 bits, which leaves too little there'),
    case('end_of_a_pin', 'On the flat end of a pin, whose border is a circle.',
         given(PIN, [rect(-7, -3, 7, 3)], 2.0)),
    case('end_of_a_tube', 'On the flat end of a tube, between its two circles.',
         given(TUBE, [rect(-3, -6, 3, 6)], 1.5, relief='cut')),
    case('relief_dome', 'A cap of a ball as a relief, raised.', with_relief(PLATE, dome=[2, 1, 7, 3]),
         formula=by(cap(7, 3))),
    case('relief_bowl', 'The same hollowed into the plate.', with_relief(PLATE, dome=[2, 1, 7, 3], relief='cut'),
         formula=by(-cap(7, 3))),
    case('relief_frustum', 'A frustum as a relief, raised.', with_relief(PLATE, frustum=[0, 0, 6, 3, 4]),
         formula=by(frustum(6, 3, 4))),
    case('relief_steps_and_bore', 'A relief of two heights with a bore: one wall goes down to the root.',
         with_relief(PLATE, blocks=[[-8, -5, 0, 16, 10, 1.5], [-8, -5, 1, 6, 10, 2]], bore=[4, 0, 2]),
         formula=by(240 + 90 - 6 * math.pi)),
    case('relief_with_its_root', 'A relief that already reaches 0.5 mm through the plane.',
         with_relief(PLATE, blocks=[[-6, -4, -0.5, 12, 8, 2.5]]), formula=by(12 * 8 * 2)),
    case('relief_sunk_steps', 'A relief that hangs below the plane, with two depths.',
         with_relief(PLATE, blocks=[[-8, -5, -1.5, 16, 10, 1.5], [-8, -5, -3, 6, 10, 2]], relief='cut'),
         formula=by(-(240 + 90))),

    case('over_the_border', 'The stamp reaches over the border of the face.', given(PLATE, [rect(12, -5, 25, 5)], 1.0),
         refused=True),
    case('over_a_hole', 'A bore lies wholly inside the stamp.',
         dict(given(PLATE, [rect(-6, -6, 6, 6)], 1.0), drill=[[23, 17, -1, 0, 0, 1, 1.5, 12]]), refused=True),
    case('height_zero', 'Nothing to raise.', given(PLATE, [rect(-4, -4, 4, 4)], 0.0), refused=True),
    case('relief_on_the_wrong_side', 'A relief that hangs below the plane cannot be raised.',
         with_relief(PLATE, blocks=[[-4, -4, -2, 8, 8, 2]]), refused=True),
    case('relief_that_floats', 'A relief with no side in the plane z = 0 has nothing that holds it.',
         with_relief(PLATE, blocks=[[-4, -4, 1, 8, 8, 2]]), refused=True),
]
