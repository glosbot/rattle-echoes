# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Bodies out of other designs, after these have changed: the same as when everything stood in one design."""
from math import pi

from judge import Case
from occt import Refused, box, cut, cylinder, edges, fillet, join, moved, near


def bar(p):
    """A bar with a hole through its far end, `long` out of its own design."""
    try:
        body = box((p.long, 20, 10))
    except Exception as error:
        raise Refused('box: %s' % error) from None
    return cut(body, cylinder(4, 12, (p.long - 10, 10, -1)))


BAR = '''module bar() difference() { cube([long, 20, 10]); translate([long - 10, 10, -1]) cylinder(r = 4, h = 12); }
'''


def rounded(p):
    body = bar(p)
    return fillet(body, p.r, edges(body, lambda x, y, z: near(x, p.long) and near(z, 5)))


def on_foot(p):
    return join(bar(p), box((20, 20, p.foot), (0, 0, -p.foot)))


FOOT = BAR + 'union() { bar(); translate([0, 0, -foot]) cube([20, 20, foot + 5]); }'


def volume(p):
    return 200 * p.long - 160 * pi


def case(name, why, long, formula=volume, occt=bar, scad=BAR + 'bar();', **more):
    more = dict(more)
    given = {key: more.pop(key) for key in ('r', 'foot', 'by', 'count') if key in more}
    if more.get('refused'):
        return Case(name, why, dict(long=long, **given), occt=occt, **more)
    return Case(name, why, dict(long=long, **given), occt=occt, scad=scad, formula=lambda p: {'volume': formula(p)}, **more)


CASES = [
    case('as_taken', 'A body as it stands in the other design.', 50),
    case('longer', 'The other design got longer, and the link was updated.', 70),
    case('much_longer', 'From centimetres to metres.', 3000),
    case('not_updated', 'The other design got longer, and the link was not updated: the old length counts.', 50),
    case('file_gone', 'The file is gone: the last body stays.', 64),
    case('unlinked', 'The link was cut after an update, and the other design has changed since.', 85),
    case('rounded_here', 'A rounding of this design on an edge of the linked body goes along when that gets longer.', 90, r=5,
         occt=rounded, formula=lambda p: volume(p) - 2 * (1 - pi / 4) * p.r ** 2 * 10,
         scad=BAR + '''difference() { bar(); for (y = [0, 20]) translate([long, y, -1]) mirror([0, y > 0 ? 1 : 0, 0])
           mirror([1, 0, 0]) difference() { translate([-1, -1, 0]) cube([r + 1, r + 1, 12]);
             translate([r, r, -1]) cylinder(r = r, h = 14); } }'''),
    case('chain_of_three', 'The bar out of the first design gets a foot in the second, and the third takes both.', 60,
         foot=30, occt=on_foot, scad=FOOT, formula=lambda p: volume(p) + 400 * p.foot),
    case('chain_changed', 'The first design changed, and the second and the third were updated.', 95, foot=30,
         occt=on_foot, scad=FOOT, formula=lambda p: volume(p) + 400 * p.foot),
    case('variant', 'A line out of the table of the other design.', 120),
    case('moved_here', 'The linked body is moved far away in this design.', 50, by=[4000, -2500, 700],
         occt=lambda p: moved(bar(p), p.by), scad=BAR + 'translate(by) bar();'),
    case('no_length', 'The other design has no body with this value.', 0, refused=True),
]
