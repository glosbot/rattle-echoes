# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""What the cases of `deform` share: a part is put together from lists, and a map moves its points.

The lists of a part, each a list of rows: `boxes` with a corner and a size; `cones` (cylinders when both radii agree) with
the middle of one end, the direction of the axis, both radii and the height; `balls` with middle and radius; `rings` with
middle, axis and both radii; `outline`, corners in the plane z = 0, raised to `height`. Lists with `no_` before their name
are cut away afterwards.

`origin`, `x` and `z` give a frame. The lists count in it, and so does the change.
"""
import numpy as np

from occt import box, cone, cut, cylinder, done, extrude, join, polygon, sphere, torus

KEYS = ('boxes', 'cones', 'balls', 'rings', 'outline', 'height')


def pieces(p, before=''):
    g, found = vars(p), []
    found += [box(b[3:], b[:3]) for b in g.get(before + 'boxes', [])]
    found += [cylinder(c[6], c[8], c[:3], c[3:6]) if c[6] == c[7] else cone(c[6], c[7], c[8], c[:3], c[3:6])
              for c in g.get(before + 'cones', [])]
    found += [sphere(b[3], b[:3]) for b in g.get(before + 'balls', [])]
    found += [torus(r[6], r[7], r[:3], r[3:6]) for r in g.get(before + 'rings', [])]
    if before + 'outline' in g:
        found.append(extrude(polygon(g[before + 'outline']), g[before + 'height']))
    return found


def solid(p, before=''):
    result = join(*pieces(p, before))
    less = pieces(p, 'no_' + before)
    return cut(result, *less) if less else result


def finer(shape, spans=16):
    """The same shape with more knots in every spline surface and between no two of them more than a part of the whole.
    OpenCascade integrates span by span, and over one wide span of a surface with weights it is off by a part of 1e-5 and
    more: the area of a cylinder that `GTransform` has made oval differs from its formula by 0.03 of 404 mm2."""
    from OCP.BRep import BRep_Tool
    from OCP.Geom import Geom_BSplineSurface
    from OCP.TopAbs import TopAbs_FACE
    from occt import parts
    done_ = []
    for f in parts(shape, TopAbs_FACE):
        s = BRep_Tool.Surface_s(f)
        if not isinstance(s, Geom_BSplineSurface) or any(s == other for other in done_):
            continue
        done_.append(s)
        for count, knot, insert in ((s.NbUKnots, s.UKnot, s.InsertUKnot), (s.NbVKnots, s.VKnot, s.InsertVKnot)):
            old = [knot(i) for i in range(1, count() + 1)]
            for a, b in zip(old, old[1:]):
                for i in range(1, spans):
                    insert(a + (b - a) * i / spans, 1, 1e-12)
    return shape


def frame(p):
    """Origin and the three axes of the frame of a case."""
    g = vars(p)
    x, z = np.array(g.get('x', [1, 0, 0]), float), np.array(g.get('z', [0, 0, 1]), float)
    return np.array(g.get('origin', [0, 0, 0]), float), x, np.cross(z, x), z


def placed(shape, p):
    """A shape that was made in the frame of the case, where the frame is."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_Transform
    from OCP.gp import gp_Trsf
    o, x, y, z = frame(p)
    change = gp_Trsf()
    change.SetValues(x[0], y[0], z[0], o[0], x[1], y[1], z[1], o[1], x[2], y[2], z[2], o[2])
    return done(BRepBuilderAPI_Transform(shape, change, True), 'place')


# The same for OpenSCAD; a list that a case does not have counts as empty
MODULES = '''module along(q) { translate([q[0], q[1], q[2]]) rotate([0, acos(q[5] / norm([q[3], q[4], q[5]])), atan2(q[4], q[3])]) children(); }
module ball(q) { translate([q[0], q[1], q[2]]) rotate_extrude() polygon([for (i = [0 : $fn / 2]) let (t = 360 * i / $fn - 90)
  [i == 0 || i == $fn / 2 ? 0 : q[3] * cos(t), q[3] * sin(t)]]); }
module all(boxes, cones, balls, rings, outline, height) {
  for (q = is_undef(boxes) ? [] : boxes) translate([q[0], q[1], q[2]]) cube([q[3], q[4], q[5]]);
  for (q = is_undef(cones) ? [] : cones) along(q) cylinder(r1 = q[6], r2 = q[7], h = q[8]);
  for (q = is_undef(balls) ? [] : balls) ball(q);
  for (q = is_undef(rings) ? [] : rings) along(q) rotate_extrude() translate([q[6], 0]) circle(q[7]);
  if (!is_undef(outline)) linear_extrude(height) polygon(outline); }
'''


def part_module(given):
    """The text with a module `part` that builds the lists of a case."""
    def call(before):
        return 'all(%s);' % ', '.join('%s = %s' % (k, before + k) for k in KEYS if before + k in given)
    if not any(k.startswith('no_') for k in given):
        return MODULES + 'module part() { %s }\n' % call('')
    return MODULES + 'module part() { difference() { union() { %s } %s } }\n' % (call(''), call('no_'))


def placing(given):
    """The words that put what follows into the frame of the case."""
    if not any(k in given for k in ('origin', 'x', 'z')):
        return ''
    o = 'origin' if 'origin' in given else '[0, 0, 0]'
    x = 'x' if 'x' in given else '[1, 0, 0]'
    z = 'z' if 'z' in given else '[0, 0, 1]'
    return ('multmatrix([for (i = [0 : 2]) [%s[i], cross(%s, %s)[i], %s[i], %s[i]]]) ' % (x, z, x, z, o))
