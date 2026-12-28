# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""A helix on a cylinder: by pitch or by height, with part turns, right and left handed, also going down."""
import math

import numpy as np

from judge import Case
from occt import Refused
from ops.curves import CHORDS, built, told

try:
    from OCP.BRep import BRep_Tool
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
    from OCP.BRepLib import BRepLib
    from OCP.GeomAbs import GeomAbs_C2
    from OCP.Geom import Geom_ConicalSurface, Geom_CylindricalSurface
    from OCP.Geom2d import Geom2d_BezierCurve
    from OCP.TColgp import TColgp_Array1OfPnt2d
    from OCP.gp import gp_Ax3, gp_Dir, gp_Pnt, gp_Pnt2d
except ImportError:
    pass        # occt.py says that OpenCascade is missing

# The parameters of a case. `half` is the lean of the cone in degrees, `pitch` and `grow` are per turn, at the start and
# at the end. The angle runs over `turns` turns; the pitch changes evenly with it.


def rates(p):
    """How much height and radius grow per turn, at the start and at the end."""
    if p.what == 'spiral':
        return [0.0, 0.0], p.pitch
    pitch = [p.height / p.turns] * 2 if p.what == 'height' else p.pitch
    lean = math.tan(math.radians(getattr(p, 'half', 0.0)))
    return pitch, [x * lean for x in pitch]


def grown(two, turns, n):
    """What has been added after n turns."""
    bend = (two[1] - two[0]) / (2 * turns) if turns else 0.0      # no turns: only to reach OpenCascade's refusal
    return two[0] * n + bend * n * n


def axes(p):
    z = np.array(p.axis, dtype=float)
    z /= np.linalg.norm(z)
    x = np.array(p.along, dtype=float)
    x -= z * (x @ z)
    x /= np.linalg.norm(x)
    y = np.cross(z, x)
    return np.array(p.origin, dtype=float), x, -y if p.left else y, z


def points(p, n):
    """Points and derivatives by the angle after n turns (an array), by the formula."""
    o, x, y, z = axes(p)
    rise, grow = rates(p)
    a = 2 * math.pi * n
    r = p.radius + grown(grow, p.turns, n)
    h = grown(rise, p.turns, n)
    dr, dh = ((two[0] + (two[1] - two[0]) * n / p.turns) / (2 * math.pi) for two in (grow, rise))
    out = np.outer(np.cos(a), x) + np.outer(np.sin(a), y)
    ahead = np.outer(np.cos(a), y) - np.outer(np.sin(a), x)
    point = o + out * r[:, None] + np.outer(h, z)
    way = out * np.reshape(dr * np.ones_like(n), (-1, 1)) + ahead * r[:, None] + np.outer(dh * np.ones_like(n), z)
    return point, way


def quarter(p):
    """The number of turns at the angle that is compared by itself: a quarter turn, or half of a shorter curve."""
    return min(0.25, p.turns / 2)


def integrals(p):
    """Length and centre by the rule of Gauss, 16 places on every sixteenth of a turn, and the point at `quarter`."""
    places, shares = np.polynomial.legendre.leggauss(16)
    parts = max(1, math.ceil(p.turns * 16))
    half = p.turns / parts / 2
    n = (half * (2 * np.arange(parts)[:, None] + 1 + places[None, :])).ravel()
    point, way = points(p, n)
    steps = np.linalg.norm(way, axis=1) * np.tile(shares, parts) * half * 2 * math.pi
    length = steps.sum()
    found = {'length': length, 'said': length, 'centre': (point * steps[:, None]).sum(axis=0) / length}
    found['quarter'] = points(p, np.array([quarter(p)]))[0][0]
    return found


def frame3(p):
    """The place of the surface. It is right-handed; a left-handed curve runs to smaller u."""
    return gp_Ax3(gp_Pnt(*map(float, p.origin)), gp_Dir(*map(float, p.axis)), gp_Dir(*map(float, p.along)))


def on_surface(p):
    """OpenCascade's own construction: a curve in the parameter plane of a cylinder or cone, u the angle and v the way
    along the wall. Height and angle make a parabola there, which a Bezier curve of degree 2 is exactly."""
    half = math.radians(getattr(p, 'half', 0.0))
    rise, _grow = rates(p)
    surface = built(lambda: Geom_ConicalSurface(frame3(p), half, float(p.radius)) if half else
                    Geom_CylindricalSurface(frame3(p), float(p.radius)))
    end = (-1 if p.left else 1) * 2 * math.pi * p.turns
    flat = TColgp_Array1OfPnt2d(1, 3)
    flat.SetValue(1, gp_Pnt2d(0.0, 0.0))
    flat.SetValue(2, gp_Pnt2d(end / 2, rise[0] * p.turns / 2 / math.cos(half)))
    flat.SetValue(3, gp_Pnt2d(end, grown(rise, p.turns, p.turns) / math.cos(half)))
    pcurve = Geom2d_BezierCurve(flat)
    maker = BRepBuilderAPI_MakeEdge(pcurve, surface)
    if not maker.IsDone():
        raise Refused('OpenCascade makes no edge: %s' % maker.Error())
    edge = maker.Edge()
    if not BRepLib.BuildCurves3d_s(edge, 1e-10, GeomAbs_C2, 14, 2000):
        raise Refused('OpenCascade builds no curve in space')
    return BRep_Tool.Curve_s(edge, 0.0, 1.0), surface, pcurve


def told_on_surface(p):
    curve, surface, pcurve = on_surface(p)
    found = told(curve, count=p.count)
    found['said'] = found['length']
    at = pcurve.Value(quarter(p) / p.turns)
    q = surface.Value(at.X(), at.Y())
    found['quarter'] = [q.X(), q.Y(), q.Z()]
    return found


# For OpenSCAD, whose angles are in degrees: `pt(t)` by the formula, from 0 to 360 * turns.
CURVE = '''
z = axis / norm(axis); x0 = along - z * (along * z); x = x0 / norm(x0); y = cross(z, x) * (left ? -1 : 1);
function grown(two, n) = two[0] * n + (two[1] - two[0]) * n * n / (2 * turns);
function pt(t) = let (n = t / 360) origin + (x * cos(t) + y * sin(t)) * (radius + grown(grow, n)) + z * grown(rise, n);
'''


# The bar of `tell` in ops/curves.py, but along z, so that a long curve costs no digits of the centre in x and y, and
# 100 mm thick: OpenSCAD writes six digits, and across a bar of 1 mm they would cost the length up to 2e-5 of itself.
UPRIGHT = CHORDS.replace('cube([total(l), 1, 1]', 'cube([100, 100, total(l)]')


def scad(p, base, size, chords):
    rise = {'spiral': '[0, 0]', 'height': '[height / turns, height / turns]'}.get(p.what, 'pitch')
    grow = {'spiral': 'pitch', 'cone': 'pitch * tan(half)'}.get(p.what, '[0, 0]')
    n = ', n=%d' % chords if chords else ''
    head, tail = 'rise = %s; grow = %s;\n' % (rise, grow), 'tell(0, 360 * turns, %s, %s%s);' % (base, size, n)
    return head + CURVE + UPRIGHT + tail


def helix(name, why, what, radius, turns, size=1, chords=None, count=None, left=False, occt=told_on_surface,
          formula=integrals, origin=(0, 0, 0), axis=(0, 0, 1), along=(1, 0, 0), **more):
    """A case. `size` and `origin` draw the bar of OpenSCAD small and near, so that its six digits are enough. `chords`
    is a fixed number of chords, for a curve so nearly straight that judge.py would take it for a flat body."""
    words = {k: more.pop(k) for k in ('pitch', 'height', 'half') if k in more}
    count = count or (int(4 * turns) + 1 if 1 <= 4 * turns <= 16 and 4 * turns == int(4 * turns) else 9)
    given = dict(what=what, radius=radius, turns=turns, left=left, count=count, origin=list(origin), axis=list(axis),
                 along=list(along), **words)
    p = type('P', (), given)
    base = list(origin)
    far = max(map(abs, base)) > 1e4

    def meant(m):
        length = {'length': m.volume * size / 1e4}
        # So far away, 2^-23 of the place is more than the centre may miss: there the length alone is compared.
        return length if far else dict(length, centre=[b + size * c for b, c in zip(base, m.centre)])
    fn = max(96, 48 * math.ceil(turns))
    return Case(name, why, given, occt=occt, scad=scad(p, base, size, chords), scad_is=meant, fn=(fn, 2 * fn, 4 * fn),
                formula=formula, **more)


def even(p):
    """An even helix on a cylinder, all in closed form."""
    o, x, y, z = axes(p)
    pitch = p.height / p.turns if p.what == 'height' else p.pitch[0]
    a = 2 * math.pi * p.turns
    length = p.turns * math.hypot(2 * math.pi * p.radius, pitch)
    centre = o + p.radius / a * (x * math.sin(a) + y * (1 - math.cos(a))) + z * pitch * p.turns / 2
    q = 2 * math.pi * quarter(p)
    at = o + p.radius * (x * math.cos(q) + y * math.sin(q)) + z * pitch * quarter(p)
    found = {'length': length, 'said': length, 'centre': centre, 'quarter': at}
    if p.turns >= 1 and tuple(p.axis) == (0, 0, 1) and tuple(p.along) == (1, 0, 0):
        rise = pitch * p.turns
        found['box'] = [o[0] - p.radius, o[1] - p.radius, o[2] + min(0, rise),
                        o[0] + p.radius, o[1] + p.radius, o[2] + max(0, rise)]
    return found


def cylinder(name, why, radius, pitch, turns, **more):
    return helix(name, why, 'cylinder', radius, turns, pitch=[pitch, pitch], formula=even, **more)


def height(name, why, radius, high, turns, **more):
    return helix(name, why, 'height', radius, turns, height=high, formula=even, **more)


def refused(name, why, radius, turns, **given):
    given = dict(dict(what='cylinder', radius=radius, pitch=[2.0, 2.0], turns=turns, left=False, count=5,
                      origin=[0, 0, 0], axis=[0, 0, 1], along=[1, 0, 0]), **given)
    return Case(name, why, given, occt=lambda p: told_on_surface(p), no_scad='only OpenCascade can refuse',
                refused=True)


CASES = [
    cylinder('one_turn', 'One turn, right handed: a quarter turn from x lies towards y.', 5, 3, 1),
    cylinder('eight_turns', 'Many turns.', 10, 4, 8),
    cylinder('left_handed', 'The other hand: it turns from x away from y.', 5, 3, 2, left=True),
    height('by_height', 'Given by its height, not by its pitch.', 8, 30, 4),
    height('by_height_left', 'By its height, left handed, with a part turn at the end.', 6, 9, 2.25, left=True),
    cylinder('quarter_turn', 'A quarter of a turn only.', 12, 8, 0.25),
    cylinder('part_turn', 'Less than a turn, ending at an odd angle.', 9, 5, 0.7),
    cylinder('going_down', 'A pitch below zero goes down.', 6, -4, 2.5),
    cylinder('going_down_left', 'Down and left handed, which is right handed as a thread.', 6, -4, 1.75, left=True),
    cylinder('no_pitch', 'A pitch of zero is an arc of a circle.', 7, 0, 0.75),
    cylinder('tilted', 'An axis that is oblique in space.', 7, 5, 2.5, origin=[1, -2, 3], axis=[1, 2, 2],
             along=[2, 1, -2]),
    cylinder('tilted_left', 'Oblique, left handed, going down.', 4, -9, 1.5, origin=[3, 1, -5], axis=[-2, 3, -6],
             along=[1, 0, 0], left=True),
    cylinder('far_away', 'A small helix a kilometre away.', 3, 2, 3, origin=[1e6, -1e6, 1e6]),
    cylinder('nearly_closed', 'The turns nearly lie on each other.', 20, 0.001, 3),
    cylinder('steep', 'The pitch is far larger than the radius: nearly straight.', 1, 500, 1.5, size=4, chords=4000),
    cylinder('tiny', 'A radius of a hundredth of a millimetre.', 0.01, 0.02, 4, size=0.001),
    cylinder('forty_turns', 'A long coil of forty turns.', 4, 1.5, 40, size=4),
    refused('negative_radius', 'A radius below zero is no helix.', -2, 2),
]
