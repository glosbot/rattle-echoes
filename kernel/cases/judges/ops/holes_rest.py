# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Rests: flat places on walls of any shape."""
from judge import Case
from occt import box, common, cut, cylinder, extrude, join, polygon, solids

# The rest looks up; its plane is z = `top`, and `at` holds a corner of its outline and its length and width. The housing is
# the upper half of a tube along y, `tube`: radius outside and inside, length; or a plate, `slab`: length, width, and the
# heights of its lower and upper side at x = 0 and at its other end. What lies below the outer side is `under`, below the
# inner side `within`. Without a `wall` everything between the rest and the outer side is filled. With one, its plate is
# as thick as the wall; above the housing it stands on a ring inside of the outline, and below on a ring around it.
TEXT = '''
module lying(r) rotate([-90, 0, 0]) cylinder(r = r, h = tube[2]);
module wedge(a, b, low) translate([0, slab[1], 0]) rotate([90, 0, 0]) linear_extrude(slab[1])
  polygon([[0, low], [slab[0], low], [slab[0], b], [0, a]]);
module under() if (len(tube) > 0) lying(tube[0]); else wedge(slab[3], slab[5], -50);
module within() if (len(tube) > 0) { if (tube[1] > 0) lying(tube[1]); } else wedge(slab[2], slab[4], -50);
module body() if (len(tube) > 0) difference() { intersection() { under(); translate([-100, -1, 0]) cube([200, 200, 100]); } within(); }
  else difference() { under(); within(); }
module column(by, low, high) translate([at[0] - by, at[1] - by, low]) cube([at[2] + 2 * by, at[3] + 2 * by, high - low]);
if (wall == 0) difference() { union() { body(); column(0, 0.5, top); } column(0, top, 100); }
else ONE_OR_THE_OTHER
'''
# The body of a rest with a wall in two ways: the opening is cut last, or the parts are united last. Where parts lie flat on
# one another, OpenSCAD now and then keeps an edge inside of a flat face, in each way at other places.
CUT_LAST = '''union() {
  difference() {
    union() {
      difference() { body(); column(-wall, -60, top - wall); }
      intersection() { column(wall, top - wall, 100); under(); }
      column(0, top - wall, top);
    }
    column(0, top, 101);
  }
  difference() { column(0, 0, top); column(-wall, -1, top - wall); under(); }
}
'''
JOINED_LAST = '''union() {
  difference() { body(); column(0, top, 100); column(-wall, -60, top - wall); }
  column(0, top - wall, top);
  difference() { column(0, 0, top); column(-wall, -1, 100); under(); }
  intersection() { difference() { column(wall, top - wall, 100); column(0, top, 101); } within(); }
}
'''


def lying(p, r):
    return cylinder(r, p.tube[2], (0, 0, 0), (0, 1, 0))


def wedge(p, a, b):
    side = polygon([(0, 0, -50), (p.slab[0], 0, -50), (p.slab[0], 0, b), (0, 0, a)])
    return extrude(side, (0, p.slab[1], 0))


def rest(p):
    if p.tube:
        under, within = lying(p, p.tube[0]), lying(p, p.tube[1]) if p.tube[1] else None
        body = common(under, box((200, 200, 100), (-100, -1, 0)))
    else:
        under, within = wedge(p, p.slab[3], p.slab[5]), wedge(p, p.slab[2], p.slab[4])
        body = under
    body = cut(body, within) if within else body

    def column(by, low, high):
        return box((p.at[2] + 2 * by, p.at[3] + 2 * by, high - low), (p.at[0] - by, p.at[1] - by, low))
    t = p.wall
    if not t:
        left = cut(body, column(0, p.top, 100))
        more = cut(column(0, 0, p.top), under)
        return join(left, more) if volume(more) else left
    parts = [cut(column(0, 0, p.top), column(-t, -1, 100), under),
             common(cut(column(t, p.top - t, 100), column(0, -1, 101)), within)]
    left = cut(body, column(0, p.top, 100), column(-t, -60, p.top - t))
    return join(left, column(0, p.top - t, p.top), *[q for q in parts if volume(q)])


def volume(shape):
    return len(solids(shape)) > 0


def case(name, why, formula=None, fn=(48, 96, 192), way=CUT_LAST, **given):
    text = TEXT.replace('ONE_OR_THE_OTHER', way)
    return Case(name, why, {**dict(tube=[], slab=[], wall=0), **given}, occt=rest, scad=text, formula=formula, fn=fn)


FULL, COVER = [60, 40, 0, 10, 0, 10], [60, 40, 20, 23, 20, 23]
CASES = [
    case('pad', 'Above a flat face: a pad.', slab=FULL, at=[10, 10, 30, 15], top=14,
         formula=lambda p: {'volume': 24000 + 30 * 15 * 4, 'faces': 11}),
    case('pocket', 'Below it: a pocket.', slab=FULL, at=[10, 10, 30, 15], top=6,
         formula=lambda p: {'volume': 24000 - 30 * 15 * 4, 'faces': 11}),
    case('on_a_slope', 'Half above the face and half below it.', slab=[60, 40, 0, 10, 0, 25], at=[10, 10, 30, 15], top=16),
    case('at_the_side', 'The outline ends in a side of the body.', slab=[60, 40, 0, 10, 0, 25], at=[0, 10, 30, 15], top=16),
    case('on_a_bar', 'On a round bar, wider than the place where it would cut.', tube=[30, 0, 50], at=[-10, 10, 20, 25], top=33),
    case('into_a_bar', 'On a round bar, cut in the middle and filled at the sides.', tube=[30, 0, 50], at=[-14, 10, 28, 25],
         top=28),
    case('raised', 'A cover of 3 mm with a rest above it, hollow from below.', slab=COVER, at=[10, 10, 30, 20], top=30, wall=3,
         formula=lambda p: {'volume': 7200 + 1800 + (600 - 336) * 4 - 336 * 3}),
    case('sunk', 'The rest lies deeper than the cover: walls lead down to it.', slab=COVER, at=[10, 10, 30, 20], top=17, wall=3,
         formula=lambda p: {'volume': 7200 - 1800 + 1800 + (36 * 26 - 600) * 6}),
    case('sunk_a_little', 'The plate still touches the cover.', slab=COVER, at=[10, 10, 30, 20], top=21.5, wall=3,
         formula=lambda p: {'volume': 7200 - 600 * 1.5 + 600 * 1.5 + (36 * 26 - 600) * 1.5}),
    case('raised_a_little', 'The plate still touches the cover from above.', slab=COVER, at=[10, 10, 30, 20], top=24, wall=3,
         formula=lambda p: {'volume': 7200 + 600 - 336}),
    case('on_a_slanted_cover', 'Above it at one end and below it at the other.', slab=[60, 40, 20, 23, 35, 38],
         at=[10, 10, 30, 20], top=30, wall=3, way=JOINED_LAST),
    case('tube_raised', 'On a tube, wholly above it.', tube=[30, 27, 50], at=[-8, 10, 16, 20], top=34, wall=3),
    case('tube_sunk', 'In a tube, wholly below its outer side.', tube=[30, 27, 50], at=[-8, 10, 16, 20], top=23, wall=2,
         fn=(144, 288, 576)),
    case('tube_mixed', 'Sunk in the middle and raised at the sides.', tube=[30, 27, 50], at=[-14, 10, 28, 20], top=28, wall=3,
         fn=(144, 288, 576)),
    case('thin_and_high', 'Walls of a fifth of a millimetre, 20 mm high.', slab=COVER, at=[10, 10, 30, 20], top=43,
         wall=0.25, formula=lambda p: {'volume': 7200 + 150 + (600 - 29.5 * 19.5) * 19.75 - 29.5 * 19.5 * 3}),
]
