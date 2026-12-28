# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Snap hooks on a plate, and the window for their catch."""
from math import atan, degrees, pi, radians, tan

from OCP.BRep import BRep_Tool
from OCP.BRepFilletAPI import BRepFilletAPI_MakeFillet2d
from OCP.TopAbs import TopAbs_VERTEX
from judge import Case
from occt import box, common, cut, done, extrude, join, near, parts, polygon
from ops.holes_rib import BODY, SCENE, scene

# The root lies at x = 0 on a plate below z = 0; the hook stands along z and catches towards x. `profile` holds its corners
# in x and z, led 1 mm into the plate, and was worked out by hand from the sizes above it.
HOOK = dict(blocks=[[-15, -15, -4, 30, 30, 4]], length=20, thick=[2, 2], wide=[6, 6], undercut=1.5, hold=90, lead=45,
            land=0, tip=1, foot=0, window=[0, 0, 0])
TEXT = SCENE + '''
module hook() intersection() {
  translate([0, wide[0] / 2, 0]) rotate([90, 0, 0]) linear_extrude(wide[0]) {
    polygon(profile);
    if (foot > 0) { translate([0, 0]) corner(); translate([-thick[0], 0]) mirror([1, 0]) corner(); } }
  rotate([90, 0, 90]) translate([0, 0, -50]) linear_extrude(100) polygon([[-wide[0] / 2, -1], [wide[0] / 2, -1],
    [wide[0] / 2, 0], [wide[1] / 2, length], [wide[1] / 2, 100], [-wide[1] / 2, 100], [-wide[1] / 2, length], [-wide[0] / 2, 0]]);
}
module corner() difference() { square(foot); translate([foot, foot]) circle(r = foot); }
'''


def hook(p):
    (a, b), h = p.wide, p.length
    side = polygon([(x, -a / 2, z) for x, z in p.profile])
    if p.foot:
        # The outline of hook and plate together, rounded in the plane by OpenCascade
        around = [(x, -a / 2, z) for x, z in p.profile if z > 0]
        side = polygon([(0, -a / 2, 0), *around, (-p.thick[0], -a / 2, 0), (-14, -a / 2, 0), (-14, -a / 2, -1),
                        (14, -a / 2, -1), (14, -a / 2, 0)])
        maker = BRepFilletAPI_MakeFillet2d(side)
        for corner in parts(side, TopAbs_VERTEX):
            q = BRep_Tool.Pnt_s(corner)
            if near(q.Z()) and (near(q.X()) or near(q.X(), -p.thick[0])):
                maker.AddFillet(corner, float(p.foot))
        side = done(maker, 'fillet in the plane')
    body = extrude(side, (0, a, 0))
    if b < a:
        plan = [(-50, -a / 2, -1), (-50, a / 2, -1), (-50, a / 2, 0), (-50, b / 2, h), (-50, b / 2, 100),
                (-50, -b / 2, 100), (-50, -b / 2, h), (-50, -a / 2, 0)]
        body = common(body, extrude(polygon(plan), (100, 0, 0)))
    return body


def on_plate(p):
    return join(scene(p), hook(p))


def profile(p):
    """The corners of the hook in x and z."""
    length, (a, b) = p['length'], p['thick']
    full = length + (p['undercut'] / tan(radians(p['hold'])) if p['hold'] < 90 else 0)
    high = full + p['land']
    end = high + (p['undercut'] + b - p['tip']) / tan(radians(p['lead']))
    corners = [(0, -1), (0, length), (p['undercut'], full), (p['undercut'], high), (p['tip'] - b, end), (-b, end),
               (-b, length), (-a, 0), (-a, -1)]
    if not p['land']:
        del corners[3]
    if a == b:
        corners = [c for c in corners if c not in ((-b, length), (-a, 0))]
    return [list(map(float, c)) for c in corners]


def case(name, why, formula=None, no_scad=None, **given):
    given = {**BODY, **HOOK, **given}
    given['profile'] = profile(given)
    if no_scad:
        return Case(name, why, given, occt=on_plate, no_scad=no_scad, formula=formula)
    return Case(name, why, given, occt=on_plate, scad=TEXT + 'union() { scene(); hook(); }', formula=formula)


def window(name, why, formula=None, **given):
    """A wall in front of the hook, with `window` as the room around the catch, how deep it goes, and nothing."""
    given = {**BODY, **HOOK, 'blocks': [[0, -15, 0, 5, 30, 40]], **given}
    corners = given['profile'] = profile(given)
    low, high, room, half = given['length'], max(z for _, z in corners), given['window'][0], given['wide'][1] / 2
    deep = given['window'][1] or 50
    given['opening'] = [[0, -half - room, low, deep, 2 * (half + room), high + room - low]]
    return Case(name, why, given, occt=lambda p: cut(scene(p), *[box(b[3:], b[:3]) for b in p.opening]),
                scad=SCENE + 'difference() { scene(); for (b = opening) block(b); }', formula=formula)


PLATE = 3600


CASES = [
    case('plain', 'A beam of equal thickness, a square catch and a slope of 45 degrees.',
         formula=lambda p: {'volume': PLATE + 6 * (40 + 2.5 + 2.5 ** 2 / 2)}),
    case('thinner', 'The thickness falls to half on the way.', thick=[2, 1], tip=0.5),
    case('narrower', 'The width falls to a quarter on the way.', wide=[8, 2]),
    case('thinner_and_narrower', 'Both fall.', thick=[2, 1.5], wide=[8, 5]),
    case('leaning_catch', 'A catch that slides out again, with a flat piece at its height.', hold=45, land=1),
    case('steep_lead', 'A slope of 1 in 4: a long end.', lead=degrees(atan(0.25)), land=0.5),
    case('sharp', 'The end is a twentieth of a millimetre thick.', tip=0.05),
    case('thick_end', 'The end is thicker than the beam.', tip=2.5),
    case('foot', 'Rounded in front of the beam and behind it.', foot=1,
         formula=lambda p: {'volume': PLATE + 6 * (40 + 2.5 + 2.5 ** 2 / 2) + 12 * (1 - pi / 4)}),
    case('foot_of_a_thinner_one', 'The rounding behind touches a side that leans.', foot=1.5, thick=[3, 1.5],
         no_scad='the middle of the rounding behind would have to be worked out with the same formula as ours'),
    window('window', 'The window in a wall, with room around the catch.', window=[0.2, 0, 0],
           formula=lambda p: {'volume': 5 * 30 * 40 - 5 * 6.4 * 2.7}),
    window('window_pocket', 'A window that does not go through.', window=[0.3, 2, 0], thick=[2, 1], tip=0.5, wide=[6, 4],
           formula=lambda p: {'volume': 5 * 30 * 40 - 2 * 4.6 * 2.3}),
]
