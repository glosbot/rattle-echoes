# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Part of the tube of a ring: the solid between the axis and an arc of the tube, between two flat faces."""
import os
import sys
from importlib import import_module
from math import cos, pi, radians, sin

from judge import Case
from occt import MISSING, Refused, line, measure, revolve

if not MISSING:
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
    from OCP.BRepPrimAPI import BRepPrimAPI_MakeTorus
    from OCP.gp import gp_Circ

sys.path.append(os.path.dirname(__file__))
place = import_module('basic-bodies_place')

SCAD = place.SCAD + '''
n = $fn / 2; arc = [for (i = [0:n]) let (v = tube[0] + (tube[1] - tube[0]) * i / n) [major + minor * cos(v), minor * sin(v)]];
there() rotate_extrude(angle = angle) polygon(concat([[0, arc[0][1]]], arc, [[0, arc[n][1]]]));
'''


def tube(p):
    low, high = p.tube
    place.wanted(p.major > p.minor > 0, 'a tube without a size or beyond the axis')
    place.wanted(0 < p.angle <= 360, 'an angle of nothing or of more than a turn')
    place.wanted(low < high and (-90 <= low and high <= 90 or 90 <= low and high <= 270),
                 'a flat face would run through the tube')
    # The outline, turned. On the outside `MakeTorus` has to give the same; on the inside its answer is inside out, and on
    # its faces below the middle the search for the nearest point fails by some millimetres.
    spots = [place.world(p, q) for q in
             [(p.major + p.minor * cos(radians(v)), 0, p.minor * sin(radians(v))) for v in (high, low)] +
             [(0, 0, p.minor * sin(radians(v))) for v in (low, high)]]
    circle = gp_Circ(place.other_ax2(p, (p.major, 0, 0), (0, -1, 0), (1, 0, 0)), float(p.minor))
    maker = BRepBuilderAPI_MakeWire(BRepBuilderAPI_MakeEdge(circle, radians(low), radians(high)).Edge())
    for a, b in ((spots[1], spots[2]), (spots[2], spots[3]), (spots[3], spots[0])):
        maker.Add(line(a, b))
    if not maker.IsDone():
        raise Refused('the outline does not close')
    body = revolve(BRepBuilderAPI_MakeFace(maker.Wire(), True).Face(), p.angle, p.at, p.up)
    if high <= 90:
        other = BRepPrimAPI_MakeTorus(place.ax2(p), float(p.major), float(p.minor), *map(radians, (low, high, p.angle)))
        one, two = measure(body), measure(other.Shape())
        for name in ('volume', 'area', 'faces', 'edges'):
            if abs(one[name] - two[name]) > 1e-6 * two[name]:
                raise ValueError('MakeTorus gives another %s: %s, %s' % (name, two[name], one[name]))
    return body


def by_hand(p):
    """Integrals over the height z = r sin v of the powers of the distance a + r cos v from the axis."""
    a, r, w = p.major, p.minor, radians(p.angle)
    low, high = map(radians, p.tube)
    up = 1 if p.tube[1] <= 90 else -1

    def whole(power, height=0):
        return up * place.rule(lambda v: (a + r * cos(v)) ** power * (r * sin(v)) ** height * r * cos(v), low, high)
    volume = w * whole(2) / 2
    out = whole(3) / 3 / volume
    round_ = w * r * (a * (high - low) + r * (sin(high) - sin(low)))
    turned = p.angle == 360
    return {'volume': volume, 'bodies': 1,
            'area': round_ + w * sum((a + r * cos(v)) ** 2 for v in (low, high)) / 2 + (0 if turned else 2 * whole(1)),
            'centre': place.world(p, (out * sin(w), out * (1 - cos(w)), w * whole(2, 1) / 2 / volume)),
            'faces': 3 + (0 if turned else 1 if p.angle == 180 else 2)}


def case(name, why, major, minor, tube_, angle, where=place.PLAIN, **more):
    more = more or dict(scad=SCAD, formula=by_hand, scad_is=place.without_box if where is place.SLANTED else None)
    return Case(name, why, dict(major=major, minor=minor, tube=tube_, angle=angle, **where), occt=tube, **more)


FAR = dict(formula=by_hand, no_scad=place.SIX_DIGITS)
CASES = [
    case('upper_rim', 'A disc whose rim is rounded above: the flat face goes on into the rim smoothly.', 20, 5, [0, 90], 360),
    case('bulge', 'The whole outer half of the tube: both flat faces are smooth neighbours.', 20, 5, [-90, 90], 360),
    case('lens', 'A part that touches neither the highest nor the lowest place.', 20, 5, [-50, 30], 360),
    case('groove', 'The inner half: a hub with a round groove, for a cable.', 20, 5, [90, 270], 360),
    case('shallow_groove', 'A part of the inner half.', 20, 5, [130, 220], 360),
    case('quarter', 'A quarter of a turn: two flat faces more.', 20, 5, [-50, 30], 90),
    case('half_groove', 'Half a turn of a groove: one flat face through the axis.', 20, 5, [120, 250], 180),
    case('slanted', 'In a slanted place.', 20, 5, [-50, 30], 120, place.SLANTED),
    case('far', '5 m and more from the origin.', 20, 5, [-50, 30], 120, place.FAR, **FAR),
    case('tiny', 'A hundredth of a millimetre.', 0.01, 0.004, [-50, 60], 100, **FAR),
    case('over_the_top', 'From the outside over the highest place: a flat face would run through the tube.', 20, 5, [30, 200],
         360, refused=True),
    case('backwards', 'Angles of the tube that fall are refused.', 20, 5, [30, -20], 360, refused=True),
    case('no_angle', 'An angle of 0 is refused.', 20, 5, [-50, 30], 0, refused=True),
]
