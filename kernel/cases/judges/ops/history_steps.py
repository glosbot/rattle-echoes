# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Designs after a change: the body that comes out against the same one made anew by the judges."""
from math import cos, pi, sin, tan, radians

from OCP.BRepBuilderAPI import BRepBuilderAPI_MakePolygon
from OCP.BRepOffsetAPI import BRepOffsetAPI_ThruSections

from judge import Case
from occt import (Refused, box, chamfer, common, cut, cylinder, done, edges, extrude, fillet, join, mirrored, moved, near,
                  polygon, revolve, sphere, spot)


def bracket(p):
    """A plate with an outline, a rounding on its far upright edges, and holes in a row."""
    try:
        body = extrude(polygon(p.outline), p.wall)
    except Exception as error:
        raise Refused('extrude: %s' % error) from None
    if p.r:
        body = fillet(body, p.r, edges(body, lambda x, y, z: near(x, p.long) and near(z, p.wall / 2)))
    if p.holes:
        body = cut(body, *(cylinder(p.hole / 2, p.wall + 2, (x, 20, -1)) for x in p.holes))
    return body


BRACKET = '''difference() {
  linear_extrude(wall) if (r > 0) { difference() { polygon(outline);
      for (y = [0, 40]) translate([long, y]) mirror([0, y > 0 ? 1 : 0]) mirror([1, 0])
        difference() { translate([-1, -1]) square(r + 1); translate([r, r]) circle(r); } } } else polygon(outline);
  for (x = holes) translate([x, 20, -1]) cylinder(d = hole, h = wall + 2);
}'''


def size(p, outline_area):
    return {'volume': p.wall * (outline_area - 2 * (1 - pi / 4) * p.r ** 2 - len(p.holes) * pi * p.hole ** 2 / 4),
            'bodies': 1}


def plate(name, why, long, wall, r, holes, hole=8, outline=None, area=None):
    outline = outline or [[0, 0], [long, 0], [long, 40], [0, 40]]
    return Case(name, why, dict(long=long, wall=wall, r=r, holes=holes, hole=hole, outline=outline), occt=bracket,
                scad=BRACKET, formula=lambda p: size(p, area or long * 40))


def row(long, count):
    return [10 + (long - 25) * i / (count - 1) for i in range(count)]


def frustum(p):
    maker = BRepOffsetAPI_ThruSections(True, True)
    lean = p.height * tan(radians(p.angle))
    for z, more in ((0, 0), (p.height, lean)):
        wire = BRepBuilderAPI_MakePolygon()
        for x, y in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            wire.Add(spot((x * (p.width / 2 + more), y * (p.depth / 2 + more), z)))
        wire.Close()
        maker.AddWire(wire.Wire())
    return done(maker, 'frustum')


def ring_of(p):
    spots = [(p.around * cos(2 * pi * i / p.count), p.around * sin(2 * pi * i / p.count), -1) for i in range(p.count)]
    return cut(cylinder(p.outer / 2, p.wall), *(cylinder(p.hole / 2, p.wall + 2, spot) for spot in spots))


def turned_ring(p):
    return revolve(polygon([(x, 0, z) for x, z in p.outline]))


def mirror_pair(p):
    foot = join(box((30, 20, 6)), box((6, 20, 25)))
    foot = cut(foot, cylinder(3, 8, (20, 10, -1)))
    return join(foot, mirrored(foot, (1, 0, 0), (p.at, 0, 0)))


def bored(p):
    body = box((40, 30, p.height))
    for x in p.at:
        body = cut(body, cylinder(3, p.height + 2, (x, 15, -1)), cylinder(5.5, 6, (x, 15, p.height - 6)))
    return body


def bevelled(p):
    body = box((p.width, p.depth, p.height))
    return chamfer(body, p.size, edges(body, lambda x, y, z: near(y, 0) and near(z, p.height)))


LEAN = '''lean = height * tan(angle); w = width / 2; d = depth / 2; a = w + lean; b = d + lean;
polyhedron([[-w, -d, 0], [w, -d, 0], [w, d, 0], [-w, d, 0], [-a, -b, height], [a, -b, height], [a, b, height], [-a, b, height]],
  [[0, 1, 2, 3], [7, 6, 5, 4], [0, 4, 5, 1], [1, 5, 6, 2], [2, 6, 7, 3], [3, 7, 4, 0]]);'''


CASES = [
    plate('longer', 'The plate gets longer: rounding and holes go along.', 120, 10, 6, row(120, 4)),
    plate('shorter', 'The plate gets shorter than it ever was.', 50, 10, 6, row(50, 4)),
    plate('more_holes', 'Two holes become seven.', 100, 10, 6, row(100, 7)),
    plate('outline_changed', 'Three corners more in the outline: the numbers of the faces move, the edges stay the same.', 80, 10, 6, row(80, 4),
          outline=[[0, 0], [80, 0], [80, 40], [0, 40], [0, 30], [-12, 20], [0, 10]], area=3200 + 120),
    plate('moved_step', 'The rounding is put behind the holes.', 80, 10, 6, row(80, 4)),
    plate('switched_off', 'The rounding is off.', 80, 10, 0, row(80, 4)),
    plate('rolled_back', 'The design ends before the holes.', 80, 10, 6, []),
    plate('variant', 'A line of the table with other values.', 160, 16, 12, row(160, 5), 11),
    plate('thin', 'A wall of a tenth of a millimetre.', 80, 0.1, 6, row(80, 4)),
    Case('shell_after_height', 'A box is opened at its top after it grew: the top is still the top.',
         dict(width=50, depth=30, height=42, wall=2), scad='''difference() { cube([width, depth, height]);
           translate([wall, wall, wall]) cube([width - 2 * wall, depth - 2 * wall, height]); }''',
         occt=lambda p: cut(box((p.width, p.depth, p.height)),
                            moved(box((p.width - 2 * p.wall, p.depth - 2 * p.wall, p.height)), (p.wall,) * 3)),
         formula=lambda p: {'volume': 50 * 30 * 42 - 46 * 26 * 40, 'faces': 11}),
    Case('bevel_after_height', 'The bevel stays at the top edge.', dict(width=50, depth=30, height=42, size=4),
         occt=bevelled,
         scad='''rotate([90, 0, 90]) linear_extrude(width)
           polygon([[0, 0], [depth, 0], [depth, height], [size, height], [0, height - size]]);''',
         formula=lambda p: {'volume': 50 * (30 * 42 - 8), 'faces': 7}),
    Case('ring_of_holes', 'Four holes around an axis become nine.', dict(outer=90, wall=12, around=32, hole=9, count=9),
         occt=ring_of, scad='''difference() { cylinder(d = outer, h = wall);
           for (i = [0 : count - 1]) rotate(360 * i / count) translate([around, 0, -1]) cylinder(d = hole, h = wall + 2); }''',
         formula=lambda p: {'volume': 12 * pi * (45 ** 2 - 9 * 4.5 ** 2), 'faces': 12}),
    Case('turned_outline', 'An outline turned about the upright axis, with a groove that came later.',
         dict(outline=[[20, 0], [40, 0], [40, 5], [34, 5], [34, 9], [40, 9], [40, 15], [20, 15]]), occt=turned_ring,
         scad='rotate_extrude() polygon(outline);',
         formula=lambda p: {'volume': pi * (20 * 20 * 3 * 15 - 4 * (40 ** 2 - 34 ** 2)), 'faces': 8}),
    Case('mirror_after_length', 'An angle and its mirror image overlap in one foot.', dict(at=26), occt=mirror_pair,
         scad='''module foot() difference() { union() { cube([30, 20, 6]); cube([6, 20, 25]); }
           translate([20, 10, -1]) cylinder(r = 3, h = 8); }
         union() { foot(); translate([2 * at, 0, 0]) mirror([1, 0, 0]) foot(); }'''),
    Case('holes_on_a_moved_face', 'Stepped holes on the top face go up with it.', dict(height=28, at=[9, 31]), occt=bored,
         scad='''difference() { cube([40, 30, height]); for (x = at) translate([x, 15, 0]) {
           translate([0, 0, -1]) cylinder(r = 3, h = height + 2); translate([0, 0, height - 6]) cylinder(r = 5.5, h = 7); } }''',
         formula=lambda p: {'volume': 1200 * 28 - 2 * pi * (9 * 22 + 5.5 ** 2 * 6), 'faces': 12}),
    Case('leaning_sides', 'A sketch pushed up with sides that lean outwards.', dict(width=30, depth=20, height=15, angle=10),
         occt=frustum, scad=LEAN),
    Case('split_part', 'One part of a block that a plane divides.', dict(size=[40, 20, 30], at=12.5),
         occt=lambda p: common(box(p.size), box((40, 20, p.at))),
         scad='intersection() { cube(size); cube([size[0], size[1], at]); }',
         formula=lambda p: {'volume': 40 * 20 * 12.5, 'faces': 6}),
    Case('ball_joined', 'A ball on a bar, whose bar got longer.', dict(ball=20, bar=8, long=45),
         occt=lambda p: join(cylinder(p.bar / 2, p.long), sphere(p.ball / 2, (0, 0, p.long))),
         scad='union() { cylinder(d = bar, h = long); translate([0, 0, long]) sphere(d = ball); }'),
    Case('far_and_tiny', 'A pocket of 0.2 mm in a block of half a metre that was moved five metres away.',
         dict(size=[500, 400, 300], pocket=0.2, by=[5000, -3000, 800]),
         occt=lambda p: moved(cut(box(p.size), moved(box((p.pocket, p.pocket, 2)), (100, 100, 299.8))), p.by),
         scad='translate(by) difference() { cube(size); translate([100, 100, size[2] - pocket]) cube([pocket, pocket, 2]); }',
         formula=lambda p: {'volume': 500 * 400 * 300 - 0.008, 'faces': 11}),
    Case('rounding_too_large', 'After the change the rounding has no room any more.',
         dict(long=80, wall=10, r=45, holes=[], hole=8, outline=[[0, 0], [80, 0], [80, 40], [0, 40]]), occt=bracket,
         refused=True),
    Case('no_height', 'After the change the plate has no height.',
         dict(long=80, wall=0, r=0, holes=[], hole=8, outline=[[0, 0], [80, 0], [80, 40], [0, 40]]), occt=bracket,
         refused=True),
]
