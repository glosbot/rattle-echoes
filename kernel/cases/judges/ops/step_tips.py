# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""STEP files whose bodies have one face around both tips of a turned surface, or over almost all of a ball."""
from math import acos, cos, pi, sin
import os
import sys

from judge import Case

sys.path.append(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'io', 'judge'))
from OCP.BRepBuilderAPI import BRepBuilderAPI_NurbsConvert
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.ShapeCustom import ShapeCustom
from make_step_tips import FILES


def made(p):
    """The body that was written into the file. OpenCascade reads its own file of a lemon as the whole ring, which crosses
    itself: 213183 mm3 in place of the 33281 mm3 that it wrote and that the formula gives. Its integrals over a turned arc
    are off by a thousandth (a whole lemon gets 6309094 about x and 6303094 about y); over the same faces as splines, which
    have several spans, they are not.

    `BRepBuilderAPI_NurbsConvert` begins the turn of some faces at -1e-19 instead of 0 on Windows and spoils them: 30132.5 mm3
    in place of 30128.7 mm3. OpenCascade's other way does not, and is taken where the two differ."""
    shape = FILES[p.file[len('tips_'):]]()
    is_fine = p.file == 'tips_lemon_nurbs' or 'ball' in p.file
    if is_fine:
        return shape
    one, other = BRepBuilderAPI_NurbsConvert(shape, True).Shape(), ShapeCustom.ConvertToBSpline_s(shape, True, True, True, False)
    return one if abs(area(one) / area(other) - 1) < 1e-5 else other


def area(shape):
    sizes = GProp_GProps()
    BRepGProp.SurfaceProperties_s(shape, sizes, 1e-9)
    return sizes.Mass()


R = 30


def sizes(out, scale=1):
    """The arc x = out + R cos a, z = R sin a from tip to tip, turned: pi times the integral of x^2 dz, and the area by
    Pappus."""
    t = acos(-out / R)
    volume = pi * R * (2 * out ** 2 * sin(t) + 2 * out * R * (t + sin(t) * cos(t)) + R * R * (2 * sin(t) - 2 * sin(t) ** 3 / 3))
    area = 2 * pi * R * (2 * out * t + 2 * R * sin(t))
    return dict(volume=volume * scale ** 3, area=area * scale ** 2, inertia=[m * scale ** 5 for m in inertia(out, t)])


def inertia(out, t, steps=20000):
    """About the middle: pi / 2 times the integral of x^4 dz around the axis, half of that and pi times the integral of
    x^2 z^2 dz across it, by Simpson's rule."""
    around = across = 0.0
    for i in range(steps + 1):
        a = -t + 2 * t * i / steps
        x, z = out + R * cos(a), R * sin(a)
        weight = (1 if i in (0, steps) else 4 if i % 2 else 2) * 2 * t / steps / 3 * R * cos(a) * pi
        around += weight * x ** 4 / 2
        across += weight * x * x * z * z
    return [around / 2 + across, around / 2 + across, around, 0, 0, 0]


# The outline has a place in each tip, one at each height where something else begins, and the steps between them
BODY = '''function arc(out, a, b, n) = [for (i = [1 : n]) let (t = a + (b - a) * i / n) [out + 30 * cos(t), 30 * sin(t)]];
module body(out, at = []) { t = acos(-out / 30); all = concat([-t], [for (z = at) asin(z / 30)], [t]);
    rotate_extrude() polygon(concat([[0, -30 * sin(t)]], [for (i = [0 : len(all) - 2])
        each arc(out, all[i], all[i + 1], ceil($fn / 2 / (len(all) - 1)))], [[0, 30 * sin(t)]])); }
'''
WINDOW = 'translate([5, -6, -4]) cube([55, 12, 12]);'
LEMON, APPLE = sizes(-12), sizes(12)
TURNED = {name: value for name, value in APPLE.items() if name != 'inertia'}

CUT = ('window', 'quarter', 'eighth', 'nurbs', 'far', 'mirrored', 'tiny', 'drilled')
ROUGH = ('OpenCascade gives a lemon without a quarter the product 458431 mm5 about its middle; the integrals over its'
         ' outline give 458555.5 and OpenSCAD 458554.3, and its largest moment is 4606693')


def case(name, why, scad=None, formula=None, **more):
    given = dict(file='tips_' + name)
    no_scad = None if scad else 'the points of the spline alone do not say what it is between them'
    if more.get('no_scad'):
        no_scad = more.pop('no_scad')
    if any(word in name for word in CUT):
        more.update(wider={'inertia': 5e-5}, wider_why=ROUGH)
    return Case(name, why, given, occt=made, scad=scad and BODY + scad, no_scad=no_scad,
                formula=formula and (lambda p, f=formula: dict(f)), **more)


CASES = [
    case('lemon', 'An arc turned around its chord: one face, two tips, no edge.', 'body(-12);',
         dict(LEMON, bodies=1, faces=1)),
    case('apple', 'The larger part of the ring: the tips lie in dimples.', 'body(12, [-30, 0, 30]);', dict(APPLE, bodies=1, faces=1)),
    case('pear', 'A spline through points, turned.', formula=dict(bodies=1, faces=1)),
    case('lemon_window', 'A pocket in the side: both tips stay inside the face.',
         'difference() { body(-12, [-4, 0, 8]); %s }' % WINDOW, dict(bodies=1, faces=6)),
    case('apple_window', 'The same in an apple.', 'difference() { body(12, [-30, -4, 0, 8, 30]); translate([20, -6, -4]) cube([40, 12, 12]); }',
         dict(bodies=1, faces=6)),
    case('lemon_drilled', 'Two bores across: four holes in one face.',
         'difference() { body(-12, [-9, 0, 3]); translate([-40, 0, 3]) rotate([0, 90, 0]) cylinder(r=4, h=80);'
         ' translate([0, -40, -9]) rotate([-90, 0, 0]) cylinder(r=2.5, h=80); }', dict(bodies=1, faces=3)),
    case('lemon_quarter', 'A quarter is missing: the border comes to both tips.',
         'difference() { body(-12); translate([0, 0, -50]) cube(100); }',
         dict(volume=LEMON['volume'] * 3 / 4, bodies=1, faces=3)),
    case('apple_quarter', 'The same with an apple.', 'difference() { body(12, [-30, 0, 30]); translate([0, 0, -50]) cube(100); }',
         dict(volume=APPLE['volume'] * 3 / 4, bodies=1, faces=3)),
    case('lemon_upper_eighth', 'The border comes to one tip and leaves the other inside.',
         'difference() { body(-12, [0, 4]); translate([0, 0, 4]) cube(100); }', dict(bodies=1, faces=4)),
    case('lemon_nurbs', 'The lemon with a pocket, every surface as a spline.',
         'difference() { body(-12, [-4, 0, 8]); %s }' % WINDOW, dict(bodies=1, faces=6)),
    case('lemon_far', 'Two metres away and tilted.',
         'translate([750, -300, 2000]) rotate(a=25, v=[1, 2, 0.5]) difference() { body(-12, [-4, 0, 8]); %s }' % WINDOW,
         dict(bodies=1, faces=6)),
    case('apple_far', 'Four metres away and tilted.', 'translate([-4000, 750, 0]) rotate([40, 0, 0]) body(12, [-30, 0, 30]);',
         dict(TURNED, bodies=1, faces=1)),
    case('lemon_mirrored', 'Mirrored, turned, with a pocket beside the middle.',
         'translate([10, 0, 0]) rotate([0, 70, 0]) mirror([1, 0, 0]) difference() { body(-12, [-9, 0, 2]);'
         ' translate([4, 1, -9]) cube([56, 8, 11]); }', dict(bodies=1, faces=6)),
    case('lemon_tiny', 'A lemon of half a millimetre with a pocket.',
         'scale(0.01) difference() { body(-12, [-4, 0, 8]); %s }' % WINDOW, dict(bodies=1, faces=6)),
    case('lemon_hollow', 'A smaller one inside as a hollow.', 'difference() { body(-12); scale(0.8) body(-12); }',
         dict(volume=LEMON['volume'] * (1 - 0.8 ** 3), area=LEMON['area'] * 1.64,
              inertia=[m * (1 - 0.8 ** 5) for m in LEMON['inertia']], bodies=1, faces=2)),
    case('ball_window', 'A bore of 0.6 mm in a ball of 40 mm.', 
         'difference() { sphere(20); rotate([0, acos(1 / sqrt(3)), 45]) cylinder(r=0.3, h=30); }',
         dict(bodies=1, faces=3)),
    case('ball_slots', 'Seven slots of 0.05 mm around a ball, each with a bridge.',
         no_scad='facets of a ball are farther from it than a slot is wide', formula=dict(bodies=1)),
]
