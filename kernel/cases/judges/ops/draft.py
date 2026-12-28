# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Draft: walls of a finished body get a slant, and the faces beside them follow.

`part` names the body before: `block` from `size`; `rounded`, a block with roundings of radius r on its `rims` (upright,
top or front); `post` with the radii r and r2 below and above; `drilled`, a block with an upright hole of radius r at `at`;
`crossed`, a block with a hole of radius r along y through x and z of `at`; `outline`, a polygon raised to `height`;
`pocket`, a block without the smaller block `hole` at `at`. All of it is moved by `far`, where there is one. `on` are points on
the faces that lean, `pull` and `angle` say how, `plane` is a place and a normal of the plane that stays.
"""
import math

from judge import Case
from occt import (Refused, box, common, cone, cut, cylinder, distance, done, edges, extrude, faces, fillet, join, moved,
                  near, polygon)


def body(p):
    if p.part == 'block':
        return box(p.size)
    if p.part == 'rounded':
        x, y, z = p.size
        chosen = {'upright': lambda a, b, c: near(c, z / 2), 'top': lambda a, b, c: near(c, z),
                  'front': lambda a, b, c: near(c, z) and near(b, 0)}[p.rims]
        plain = box(p.size)
        return fillet(plain, p.r, edges(plain, chosen))
    if p.part == 'post':
        return cylinder(p.r, p.height) if p.r == p.r2 else cone(p.r, p.r2, p.height)
    if p.part == 'drilled':
        return cut(box(p.size), cylinder(p.r, p.size[2] + 2, (*p.at, -1)))
    if p.part == 'crossed':
        return cut(box(p.size), cylinder(p.r, p.size[1] + 2, (p.at[0], -1, p.at[1]), (0, 1, 0)))
    if p.part == 'outline':
        return extrude(polygon(p.outline), p.height)
    if p.part == 'pocket':
        return cut(box(p.size), box(p.hole, p.at))
    raise ValueError(p.part)


def lean(shape, on, pull, angle, plane):
    """What OpenCascade itself calls a draft."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeVertex
    from OCP.BRepOffsetAPI import BRepOffsetAPI_DraftAngle
    from OCP.gp import gp_Dir, gp_Pln, gp_Pnt
    maker = BRepOffsetAPI_DraftAngle(shape)
    stays, known = gp_Pln(gp_Pnt(*map(float, plane[0])), gp_Dir(*map(float, plane[1]))), []
    for p in on:
        spot = BRepBuilderAPI_MakeVertex(gp_Pnt(*map(float, p))).Vertex()
        for face in faces(shape):
            if distance(spot, face) < 1e-7 and not any(face.IsSame(f) for f in known):
                known.append(face)
                maker.Add(face, gp_Dir(*map(float, pull)), math.radians(angle), stays, True)
                if not maker.AddDone():
                    raise Refused('draft: %s' % maker.Status())
    if not known:
        raise ValueError('no place lies on a face')
    return done(maker, 'draft')


def drafted(p):
    return lean(body(p), p.on, p.pull, p.angle, p.plane)


def both(p):
    """Each half by itself, because OpenCascade leans whole faces only."""
    shape, z = body(p), p.plane[0][2]
    high = common(shape, box((1000, 1000, 500), (-500, -500, z)))
    low = common(shape, box((1000, 1000, 500), (-500, -500, z - 500)))
    high = lean(high, [(x, y, z + 0.5) for x, y, _ in p.on], p.pull, p.angles[0], p.plane)
    if len(p.angles) > 1:
        low = lean(low, [(x, y, z - 0.5) for x, y, _ in p.on], [-v for v in p.pull], p.angles[1], p.plane)
    return join(high, low)


def flat(points, sides):
    """A solid from flat faces, given by the numbers of their corners: a second way where OpenCascade has no draft."""
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon, BRepBuilderAPI_MakeSolid,
                                    BRepBuilderAPI_Sewing)
    from OCP.TopAbs import TopAbs_SHELL
    from OCP.gp import gp_Pnt
    from occt import parts
    sewing = BRepBuilderAPI_Sewing(1e-6)
    for side in sides:
        wire = BRepBuilderAPI_MakePolygon()
        for i in side:
            wire.Add(gp_Pnt(*map(float, points[i])))
        wire.Close()
        sewing.Add(BRepBuilderAPI_MakeFace(wire.Wire(), True).Face())
    sewing.Perform()
    solid = BRepBuilderAPI_MakeSolid(parts(sewing.SewedShape(), TopAbs_SHELL)[0]).Solid()
    from OCP.BRepLib import BRepLib
    BRepLib.OrientClosedSolid_s(solid)
    return solid


def hulled(middles, r0, r1, h):
    """Four cones at the corners of a rectangle with the flat faces that touch them, a second way for a chain."""
    xs, ys = sorted({x for x, _ in middles}), sorted({y for _, y in middles})
    x0, x1, y0, y1 = xs[0], xs[1], ys[0], ys[1]
    side = lambda a, b, d: flat(
        [(*a, 0), (*b, 0), (*b, h), (*a, h), (a[0] + r0 * d[0], a[1] + r0 * d[1], 0), (b[0] + r0 * d[0], b[1] + r0 * d[1], 0)],
        [(0, 1, 2, 3), (4, 5, 2, 3), (0, 1, 5, 4), (0, 4, 3), (1, 5, 2)])
    core = box((x1 - x0, y1 - y0, h), (x0, y0, 0))
    return join(core, side((x0, y0), (x1, y0), (0, -1)), side((x0, y1), (x1, y1), (0, 1)),
                side((x0, y0), (x0, y1), (-1, 0)), side((x1, y0), (x1, y1), (1, 0)),
                *(cone(r0, r1, h, (x, y, 0)) for x, y in middles))


def trimmed(p):
    """A block without what lies behind planes at a slope: how the ridge of a roof is made without a draft."""
    from occt import turned
    result = box(p.size)
    for x, y, _ in p.on:
        turn = 0 if x == p.size[0] else 180 if x == 0 else 90 if y == p.size[1] else -90
        slab = moved(turned(turned(box((600, 600, 600), (0, -300, -300)), -p.angle, (0, 1, 0)), turn), (x, y, 0))
        result = cut(result, slab)
    return result


T = lambda a: math.tan(math.radians(a))
UP, FLOOR = [0, 0, 1], [[0, 0, 0], [0, 0, 1]]
WALLS = [[0, 9, 5], [40, 9, 5], [20, 0, 5], [20, 20, 5]]

# What lies beyond a wall through a place, with the direction `out` seen from above, that leans by a. One triangle of a
# tetrahedron is the wall: OpenSCAD moves its corners to a grid, and only a triangle stays flat then
WALL = '''module wall(at, out, a) { translate(at) rotate([0, 0, out]) rotate([0, -a, 0]) polyhedron(
    [[0, -900, -600], [0, 900, -600], [0, 0, 1200], [900, 0, 0]], [[0, 1, 2], [1, 0, 3], [2, 1, 3], [0, 2, 3]]); }
'''
# A block whose four walls lean around the height z
BLOCK = WALL + '''module block(s, a, z) { difference() { translate([-50, -50, 0]) cube([s[0] + 100, s[1] + 100, s[2]]);
    wall([s[0], 0, z], 0, a); wall([0, 0, z], 180, a); wall([0, s[1], z], 90, a); wall([0, 0, z], -90, a); } }
'''
# A block that is narrower by t on all four sides at its top, with corners that the grid leaves in their planes
FRUSTUM = '''module frustum(x, y, h, t) { polyhedron(
    [[0,0,0], [x,0,0], [x,y,0], [0,y,0], [t,t,h], [x-t,t,h], [x-t,y-t,h], [t,y-t,h]],
    [[0,1,2,3], [4,7,6,5], [0,4,5,1], [1,5,6,2], [2,6,7,3], [3,7,4,0]]); }
'''


def frustum(x, y, h, t, z=0):
    """The volume of a block whose four walls lean by the slope t around the height z."""
    area = lambda s: (x - 2 * t * (s - z)) * (y - 2 * t * (s - z))
    return h / 6 * (area(0) + 4 * area(h / 2) + area(h))


def disc(r, h, t, z=0):
    """The volume of a cylinder whose wall leans by the slope t around the height z."""
    a, b = r + t * z, r - t * (h - z)
    return math.pi * h / 3 * (a * a + a * b + b * b)


def round_block(x, y, h, r, t, z=0):
    """The volume of a block with four upright roundings, whose walls all lean by the slope t around the height z."""
    def area(s):
        off = t * (s - z)
        return (x - 2 * off) * (y - 2 * off) - (4 - math.pi) * (r - off) ** 2
    return h / 6 * (area(0) + 4 * area(h / 2) + area(h))


ONE = dict(part='block', size=[40, 20, 10], on=[[40, 9, 5]], pull=UP, angle=10, plane=FLOOR)
FOUR = dict(ONE, on=WALLS)
ELL = [[0, 0], [30, 0], [30, 12], [12, 12], [12, 30], [0, 30]]
POST = dict(part='post', r=10, r2=10, height=20, on=[[10, 0, 10]], pull=UP, angle=5, plane=FLOOR)
SOFT = dict(part='rounded', size=[40, 30, 20], r=6, rims='upright', on=[[40, 15, 10]], pull=UP, angle=6, plane=FLOOR)
PART = dict(part='block', size=[40, 30, 20], on=[[0, 9, 5], [40, 9, 5], [20, 0, 5], [20, 30, 5]], pull=UP,
            angles=[8, 3], plane=[[0, 0, 12], [0, 0, 1]])


CASES = [
    # Flat walls around a plane
    Case('flat_one_wall', 'One wall leans, the four beside it follow.', ONE, occt=drafted,
         scad=WALL + 'difference() { cube(size); wall([40, 0, 0], 0, angle); }',
         formula=lambda p: {'volume': 8000 - T(10) * 100 / 2 * 20, 'faces': 6, 'edges': 12}),
    Case('flat_four_walls', 'All walls lean, so every corner moves along two of them.', FOUR, occt=drafted,
         scad=BLOCK + 'block(size, angle, 0);',
         formula=lambda p: {'volume': frustum(40, 20, 10, T(10)), 'faces': 6, 'edges': 12}),
    Case('flat_plane_in_the_middle', 'The body gets thinner above the plane and thicker below it.',
         dict(FOUR, plane=[[0, 0, 5], [0, 0, 1]]), occt=drafted, scad=BLOCK + 'block(size, angle, 5);',
         formula=lambda p: {'volume': frustum(40, 20, 10, T(10), 5), 'faces': 6, 'edges': 12}),
    Case('flat_outwards', 'An angle below 0: the walls lean out, and the corners go on.', dict(FOUR, angle=-20),
         occt=drafted, scad=BLOCK + 'block(size, angle, 0);',
         formula=lambda p: {'volume': frustum(40, 20, 10, T(-20)), 'faces': 6, 'edges': 12}),
    Case('flat_plane_beside_the_body', 'The plane that stays does not touch the body.',
         dict(FOUR, plane=[[0, 0, -7], [0, 0, 1]], angle=8), occt=drafted, scad=BLOCK + 'block(size, angle, -7);',
         formula=lambda p: {'volume': frustum(40, 20, 10, T(8), -7), 'faces': 6, 'edges': 12}),
    Case('flat_tiny_angle', 'A hundredth of a degree: 0.0017 mm at the top.', dict(FOUR, angle=0.01), occt=drafted,
         scad='''t = tan(angle) * size[2]; x = size[0]; y = size[1]; z = size[2];
                 hull() polyhedron([[0,0,0],[x,0,0],[x,y,0],[0,y,0],[t,t,z],[x-t,t,z],[x-t,y-t,z],[t,y-t,z]],
                   [[0,1,2,3],[4,7,6,5],[0,4,5,1],[1,5,6,2],[2,6,7,3],[3,7,4,0]]);''',
         formula=lambda p: {'volume': frustum(40, 20, 10, T(0.01)), 'faces': 6, 'edges': 12}),
    Case('flat_pocket', 'The walls of a pocket: along the pull the pocket gets wider, not narrower.',
         dict(part='pocket', size=[40, 30, 20], hole=[20, 10, 15], at=[10, 10, 5], pull=UP, angle=7,
              on=[[10, 15, 10], [30, 15, 10], [20, 10, 10], [20, 20, 10]], plane=[[0, 0, 5], [0, 0, 1]]), occt=drafted,
         scad=WALL + '''difference() { cube(size); difference() { translate([-50, -50, 5]) cube([200, 200, 50]);
                        wall([30, 0, 5], 0, -angle); wall([10, 0, 5], 180, -angle);
                        wall([0, 20, 5], 90, -angle); wall([0, 10, 5], -90, -angle); } }''',
         formula=lambda p: {'volume': 24000 - frustum(20, 10, 15, -T(7)), 'faces': 11, 'edges': 24}),
    Case('flat_inner_corner', 'An outline with an inner corner: one edge gets longer while its neighbours get shorter.',
         dict(part='outline', outline=ELL, height=10, pull=UP, angle=12, plane=FLOOR,
              on=[[15, 0, 5], [30, 5, 5], [20, 12, 5], [12, 20, 5], [5, 30, 5], [0, 15, 5]]), occt=drafted,
         scad=WALL + '''module leg(x, y) { difference() { translate([-50, -50, 0]) cube([200, 200, height]);
                          wall([x, 0, 0], 0, angle); wall([0, 0, 0], 180, angle);
                          wall([0, y, 0], 90, angle); wall([0, 0, 0], -90, angle); } }
                        union() { leg(30, 12); leg(12, 30); }''',
         formula=lambda p: {'volume': 2 * frustum(30, 12, 10, T(12)) - frustum(12, 12, 10, T(12)), 'faces': 8,
                            'edges': 18}),
    Case('flat_was_slanted', 'A wall that leans already gets this angle, not this much more.',
         dict(part='outline', outline=[[0, 0], [30, 0], [36, 20], [0, 20]], height=15, pull=[0, 1, 0], angle=5,
              on=[[33, 10, 7]], plane=[[0, 0, 0], [0, 1, 0]]), occt=drafted,
         scad='''difference() { cube([50, 20, height]); translate([30, 0, 0]) rotate([0, 0, angle])
                   translate([0, -300, -300]) cube(600); }''',
         formula=lambda p: {'volume': (600 - 200 * T(5)) * 15, 'faces': 6, 'edges': 12}),
    Case('flat_plane_at_a_slope', 'The plane that stays does not stand across the pull, so the hinge runs at a slope.',
         dict(ONE, plane=[[0, 20, 0], [0, 1, 3]]), occt=drafted,
         scad='''// The hinge runs from h along (0, 3, -1), the straight lines of the wall up from it; its normal is (a, b, c)
                 c = sin(angle); b = c / 3; a = sqrt(1 - b * b - c * c); h = [40, 20, 0];
                 // One large triangle of the wall, so that rounded corners cannot bend it
                 p = h + 60 * [0, 3, -1]; q = h - 60 * [0, 3, -1]; r = h + 100 * cross([a, b, c], [0, 3, -1]) / sqrt(10);
                 s = h - 100 * cross([a, b, c], [0, 3, -1]) / sqrt(10);
                 difference() { cube([60, 20, 10]); hull() polyhedron([q - 2 * (r - q), p + p - q, r + r - q, [900, 0, 0]],
                   [[0, 1, 2], [0, 3, 1], [1, 3, 2], [2, 3, 0]]); }''',
         formula=lambda p: {'faces': 6, 'edges': 12}),
    Case('flat_pull_at_a_slope', 'The pull does not stand across the plane.', dict(ONE, pull=[0.2, 0.3, 1]), occt=drafted,
         scad='''p = [0.2, 0.3, 1] / norm([0.2, 0.3, 1]);   // the hinge runs along y: n = (cos w, 0, sin w)
                 w = asin(sin(angle) / norm([p[0], 0, p[2]])) - atan2(p[0], p[2]);
                 difference() { cube([60, 20, 10]); translate([40, 0, 0]) rotate([0, -w, 0]) translate([0, -300, -300])
                   cube(600); }''',
         formula=lambda p: {'faces': 6, 'edges': 12}),
    Case('flat_hole_across', 'A round hole goes through the wall: its rim becomes an ellipse and the hole longer or shorter.',
         dict(part='crossed', size=[40, 40, 30], r=8, at=[20, 15], on=[[1, 0, 1]], pull=UP, angle=8, plane=FLOOR),
         occt=drafted, scad=WALL + '''difference() { cube(size); wall([0, 0, 0], -90, angle);
                                        translate([20, -1, 15]) rotate([-90, 0, 0]) cylinder(r = r, h = 99); }''',
         formula=lambda p: {'volume': 40 * (40 * 30 - T(8) * 450) - math.pi * 64 * (40 - 15 * T(8)), 'faces': 7,
                            'edges': 14}),
    Case('flat_far_away', 'A small block ten metres from the origin.',
         dict(FOUR, size=[4, 2, 1], on=[[0, 1, .5], [4, 1, .5], [2, 0, .5], [2, 2, .5]], far=[10000, -8000, 6000]),
         occt=lambda p: moved(drafted(p), p.far), scad=BLOCK + 'translate(far) block(size, angle, 0);',
         formula=lambda p: {'volume': frustum(4, 2, 1, T(10))}),
    Case('flat_tiny_on_huge', 'A step of 0.05 mm in a plate of a metre.',
         dict(part='outline', outline=[[0, 0], [1000, 0], [1000, 5], [10, 5], [10, 4.95], [0, 4.95]], height=800,
              pull=[0, 1, 0], angle=30, on=[[10, 4.97, 400]], plane=[[0, 4.95, 0], [0, 1, 0]]), occt=drafted,
         scad='''linear_extrude(height) polygon([[0, 0], [1000, 0], [1000, 5], [10 + 0.05 * tan(angle), 5], [10, 4.95],
                                                 [0, 4.95]]);''',
         formula=lambda p: {'faces': 8, 'edges': 18}),
    Case('flat_top_becomes_a_ridge', 'At 45 degrees the top of 20 mm is gone after 10 mm: exactly at the end.',
         dict(FOUR, angle=45), occt=lambda p: flat(
             [(0, 0, 0), (40, 0, 0), (40, 20, 0), (0, 20, 0), (10, 10, 10), (30, 10, 10)],
             [(0, 1, 2, 3), (0, 1, 5, 4), (1, 2, 5), (2, 3, 4, 5), (3, 0, 4)]),
         scad=BLOCK + 'block(size, angle, 0);', formula=lambda p: {'volume': 10 * 20 * 100 / 6, 'faces': 5, 'edges': 9}),
    Case('flat_top_vanishes', 'Steeper still: the top vanishes on the way and the ridge comes down.', dict(FOUR, angle=60),
         occt=trimmed, scad=BLOCK + 'block(size, angle, 0);',
         formula=lambda p: {'volume': 10 / T(60) * 20 * 100 / 6, 'faces': 5, 'edges': 9}),
    Case('flat_pyramid', 'All four sides of the top vanish at once: four faces in one corner.',
         dict(FOUR, size=[20, 20, 15], angle=50, on=[[0, 9, 5], [20, 9, 5], [10, 0, 5], [10, 20, 5]]), occt=trimmed,
         scad=BLOCK + 'block(size, angle, 0);',
         formula=lambda p: {'volume': 400 * 10 / T(50) / 3, 'faces': 5, 'edges': 8}),
    Case('flat_wall_vanishes', 'One wall leans so far that it reaches the wall across before the top.',
         dict(ONE, size=[10, 20, 30], on=[[10, 9, 5]], angle=30), occt=trimmed,
         scad=WALL + 'difference() { cube(size); wall([size[0], 0, 0], 0, angle); }',
         formula=lambda p: {'volume': 10 * 10 / T(30) / 2 * 20, 'faces': 5, 'edges': 9}),
    Case('flat_looks_along_the_pull', 'The top is no wall.', dict(ONE, on=[[20, 10, 10]]), refused=True, occt=drafted,
         scad=None, no_scad='OpenSCAD cannot refuse'),

    # Cylinders and cones
    Case('round_post', 'A cylinder becomes a cone.', POST, occt=drafted,
         scad='cylinder(r1 = r, r2 = r - height * tan(angle), h = height);',
         formula=lambda p: {'volume': disc(10, 20, T(5)), 'faces': 3, 'edges': 2}),
    Case('round_post_middle', 'It keeps its radius at the plane, and gets thicker below.',
         dict(POST, plane=[[0, 0, 5], [0, 0, 1]]), occt=drafted,
         scad='cylinder(r1 = r + 5 * tan(angle), r2 = r - 15 * tan(angle), h = height);',
         formula=lambda p: {'volume': disc(10, 20, T(5), 5), 'faces': 3, 'edges': 2}),
    Case('round_outwards', 'An angle below 0.', dict(POST, angle=-30), occt=drafted,
         scad='cylinder(r1 = r, r2 = r - height * tan(angle), h = height);',
         formula=lambda p: {'volume': disc(10, 20, T(-30)), 'faces': 3, 'edges': 2}),
    Case('round_against_the_pull', 'The pull points down: the post gets thicker upwards.', dict(POST, pull=[0, 0, -1]),
         occt=drafted, scad='cylinder(r1 = r, r2 = r + height * tan(angle), h = height);',
         formula=lambda p: {'volume': disc(10, 20, T(-5)), 'faces': 3, 'edges': 2}),
    Case('round_cone', 'A cone gets another angle.', dict(POST, r2=6, on=[[8, 0, 10]], angle=20, plane=[[0, 0, 8], [0, 0, 1]]), occt=drafted,
         scad='m = r - 8 * (r - r2) / height; cylinder(r1 = m + 8 * tan(angle), r2 = m - 12 * tan(angle), h = height);',
         formula=lambda p: {'volume': disc(10 - 8 * 0.2, 20, T(20), 8), 'faces': 3, 'edges': 2}),
    Case('round_cone_to_cylinder', 'With the angle 0 a cone becomes a cylinder.', dict(POST, r2=6, on=[[8, 0, 10]], angle=0),
         occt=lambda p: cylinder(p.r, p.height), scad='cylinder(r = r, h = height);',
         formula=lambda p: {'volume': 2000 * math.pi, 'faces': 3, 'edges': 2}),
    Case('round_hole', 'A hole gets wider along the pull.',
         dict(part='drilled', size=[40, 30, 15], r=6, at=[18, 14], on=[[24, 14, 7]], pull=UP, angle=8, plane=FLOOR),
         occt=drafted, scad='''difference() { cube(size); translate([18, 14, 0])
                                  translate([0, 0, -1]) cylinder(r1 = r - tan(angle), r2 = r + 16 * tan(angle), h = 17); }''',
         formula=lambda p: {'volume': 18000 - disc(6, 15, -T(8)), 'faces': 7, 'edges': 14}),
    Case('round_to_its_tip', 'The top of the post vanishes exactly at the end: a cone with a tip.',
         dict(POST, angle=math.degrees(math.atan(0.5))), occt=lambda p: cone(p.r, 0, p.height),
         scad='cylinder(r1 = r, r2 = 0, h = height);',
         formula=lambda p: {'volume': 2000 * math.pi / 3, 'faces': 2, 'edges': 1}),
    Case('round_past_its_tip', 'The top vanishes on the way, and the tip comes down.', dict(POST, angle=40),
         occt=lambda p: cone(p.r, 0, p.r / T(p.angle)), scad='cylinder(r1 = r, r2 = 0, h = r / tan(angle));',
         formula=lambda p: {'volume': 1000 * math.pi / T(40) / 3, 'faces': 2, 'edges': 1}),
    Case('round_tiny', 'A post of 0.02 mm.', dict(POST, r=0.02, r2=0.02, height=0.05, on=[[0.02, 0, 0.02]]), occt=drafted,
         scad='cylinder(r1 = r, r2 = r - height * tan(angle), h = height);',
         formula=lambda p: {'volume': disc(0.02, 0.05, T(5)), 'faces': 3, 'edges': 2}),
    Case('round_plane_through_the_tip', 'A cone has no width where the plane cuts it.',
         dict(POST, r2=6, on=[[8, 0, 10]], angle=10, plane=[[0, 0, 50], [0, 0, 1]]), refused=True, occt=drafted, scad=None,
         no_scad='OpenSCAD cannot refuse'),

    # Walls that go on smoothly
    Case('chain_four_roundings', 'One wall is chosen, and all eight lean: the roundings become cones.', SOFT, occt=drafted,
         scad='''hull() for (x = [r, size[0] - r], y = [r, size[1] - r]) translate([x, y, 0])
                   cylinder(r1 = r, r2 = r - size[2] * tan(angle), h = size[2]);''',
         formula=lambda p: {'volume': round_block(40, 30, 20, 6, T(6)), 'faces': 10, 'edges': 16}),
    Case('chain_from_a_rounding', 'The chosen face is one of the roundings.',
         dict(SOFT, on=[[6 - 6 * math.sqrt(0.5), 6 - 6 * math.sqrt(0.5), 10]], plane=[[0, 0, 20], [0, 0, 1]]), occt=drafted,
         scad='''hull() for (x = [r, size[0] - r], y = [r, size[1] - r]) translate([x, y, 0])
                   cylinder(r1 = r + size[2] * tan(angle), r2 = r, h = size[2]);''',
         formula=lambda p: {'volume': round_block(40, 30, 20, 6, T(6), 20), 'faces': 10, 'edges': 16}),
    Case('chain_outwards', 'The roundings get larger.', dict(SOFT, angle=-15), occt=drafted,
         scad='''hull() for (x = [r, size[0] - r], y = [r, size[1] - r]) translate([x, y, 0])
                   cylinder(r1 = r, r2 = r - size[2] * tan(angle), h = size[2]);''',
         formula=lambda p: {'volume': round_block(40, 30, 20, 6, T(-15)), 'faces': 10, 'edges': 16}),
    Case('chain_roundings_end_in_tips', 'The roundings are used up exactly at the top.',
         dict(SOFT, angle=math.degrees(math.atan(0.3))),
         occt=lambda p: hulled([(x, y) for x in (6, 34) for y in (6, 24)], 6, 0, 20),
         scad='''hull() for (x = [r, size[0] - r], y = [r, size[1] - r]) translate([x, y, 0])
                   cylinder(r1 = r, r2 = 0, h = size[2]);''',
         formula=lambda p: {'volume': round_block(40, 30, 20, 6, 0.3), 'faces': 10}),

    # A parting line
    Case('parting_block', 'Two angles: the block is widest at the parting line.', PART, occt=both,
         scad=FRUSTUM + '''translate([0, 0, 12]) { frustum(40, 30, 8, 8 * tan(angles[0]));
                   mirror([0, 0, 1]) frustum(40, 30, 12, 12 * tan(angles[1])); }''',
         formula=lambda p: {'volume': frustum(40, 30, 8, T(8)) + frustum(40, 30, 12, T(3)), 'faces': 10, 'edges': 20}),
    Case('parting_same_angle', 'The same angle on both sides.', dict(PART, angles=[5, 5], plane=[[0, 0, 10], [0, 0, 1]]),
         occt=both, scad=FRUSTUM + '''translate([0, 0, 10]) { frustum(40, 30, 10, 10 * tan(angles[0]));
                   mirror([0, 0, 1]) frustum(40, 30, 10, 10 * tan(angles[1])); }''',
         formula=lambda p: {'volume': 2 * frustum(40, 30, 10, T(5)), 'faces': 10, 'edges': 20}),
    Case('parting_front_only', 'Only the part in front of the plane leans.', dict(PART, angles=[10]), occt=both,
         scad=FRUSTUM + 'cube([40, 30, 12]); translate([0, 0, 12]) frustum(40, 30, 8, 8 * tan(angles[0]));',
         formula=lambda p: {'volume': 14400 + frustum(40, 30, 8, T(10)), 'faces': 10, 'edges': 20}),
    Case('parting_one_wall', 'One wall of four: it becomes two, and the walls beside it get one more corner.',
         dict(PART, on=[[40, 9, 5]]), occt=both,
         scad=WALL + '''intersection() { difference() { cube([40, 30, 20]); wall([40, 0, 12], 0, angles[0]); }
                                        difference() { cube([40, 30, 20]); wall([40, 0, 12], 0, -angles[1]); } }''',
         formula=lambda p: {'volume': 24000 - 30 * (64 * T(8) + 144 * T(3)) / 2, 'faces': 7, 'edges': 15}),
    Case('parting_post', 'A cylinder becomes two cones.',
         dict(POST, angles=[4, 9], plane=[[0, 0, 7], [0, 0, 1]], on=[[10, 0, 5]]), occt=both,
         scad='''cylinder(r1 = r - 7 * tan(angles[1]), r2 = r, h = 7);
                 translate([0, 0, 7]) cylinder(r1 = r, r2 = r - 13 * tan(angles[0]), h = 13);''',
         formula=lambda p: {'volume': disc(10, 13, T(4)) + disc(10, 7, T(9)), 'faces': 4, 'edges': 3}),
    Case('parting_roundings', 'A chain of walls and roundings on both sides.',
         dict(SOFT, angles=[6, 2], plane=[[0, 0, 8], [0, 0, 1]]), occt=both,
         scad='''module half(h, t) { hull() for (x = [r, size[0] - r], y = [r, size[1] - r]) translate([x, y, 0])
                   cylinder(r1 = r, r2 = r - h * tan(t), h = h); }
                 translate([0, 0, 8]) { half(12, angles[0]); mirror([0, 0, 1]) half(8, angles[1]); }''',
         formula=lambda p: {'volume': round_block(40, 30, 12, 6, T(6)) + round_block(40, 30, 8, 6, T(2)), 'faces': 18,
                            'edges': 24}),
    Case('parting_hole_across', 'A round hole lies across the parting line and stays one face.',
         dict(part='crossed', size=[40, 40, 30], r=8, at=[20, 15], on=[[1, 0, 1]], pull=UP, angles=[5, 5],
              plane=[[0, 0, 15], [0, 0, 1]]), occt=both,
         scad=WALL + '''difference() { cube(size);
                   intersection() { wall([0, 0, 15], -90, angles[0]); translate([-300, -300, 15]) cube(600); }
                   intersection() { wall([0, 0, 15], -90, -angles[1]); translate([-300, -300, -585]) cube(600); }
                   translate([20, -1, 15]) rotate([-90, 0, 0]) cylinder(r = r, h = 99); }''',
         formula=lambda p: {'volume': 48000 - 40 * 225 * T(5) - math.pi * 64 * 40 + 4 * 512 / 3 * T(5), 'faces': 8}),
]
