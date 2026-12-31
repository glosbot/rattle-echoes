# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""A step of one's own: a plate with a row of holes from a few settings, as in `history/tests/own.rs`."""
from math import pi

from judge import Case
from occt import Refused, box, cut, cylinder


def plate(p):
    try:
        body = box((p.long, 40, p.thick))
    except Exception as error:
        raise Refused('box: %s' % error) from None
    at = [p.long * (i + 0.5) / p.holes for i in range(p.holes)]
    return cut(body, *(cylinder(p.hole / 2, p.thick + 2, (x, 20, -1)) for x in at))


SCAD = '''difference() { cube([long, 40, thick]);
  for (i = [0 : holes - 1]) translate([long * (i + 0.5) / holes, 20, -1]) cylinder(d = hole, h = thick + 2); }'''


def case(name, why, long, holes, hole=10, thick=8, **more):
    formula = lambda p: {'volume': p.thick * (p.long * 40 - p.holes * pi * p.hole ** 2 / 4), 'bodies': 1,
                         'faces': 6 + p.holes, 'edges': 12 + 2 * p.holes}
    if 'refused' not in more:
        more.update(scad=SCAD, formula=formula)
    return Case(name, why, dict(long=long, holes=holes, hole=hole, thick=thick), occt=plate, **more)


CASES = [
    case('as_it_is', 'All settings at their defaults.', 100, 3),
    case('one_hole', 'The lowest number of holes.', 60, 1),
    case('many_holes', 'The highest number of holes.', 500, 12),
    case('shortest', 'The lowest length.', 20, 1),
    case('narrow_bridges', 'Between the holes stays a tenth of a millimetre.', 101, 10),
    case('long_changed', 'The length comes from a parameter that was changed.', 137.5, 4),
    case('holes_changed', 'The number of holes comes from a formula.', 90, 5, 6),
    case('inches', 'Settings in inches.', 152.4, 4, 12.7, 6.35),
    case('foil', 'A plate of a sixteenth of a millimetre.', 100, 3, thick=0.0625),
    case('thick', 'A plate that is higher than wide.', 100, 2, 30, 90),
    case('switched_on_again', 'Off, moved and on again.', 75, 2),
    case('no_thickness', 'A thickness of 0 is below the limit of the setting.', 100, 3, thick=0, refused=True),
]
