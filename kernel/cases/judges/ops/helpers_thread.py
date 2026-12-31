# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Threads that are only data: the body keeps its smooth wall, and the data say what a drawing shows of the thread.

For the bodies both judges say what the body is, which `mark` must leave as it is. For the data no judge has thread tables:
the formula is written here from the published thread geometry, and OpenCascade measures what can be measured on its own
body (the wall, the planes a pitch apart that cross it, the faces that carry the thread, the rounded root of a metric or a
pipe thread as a 2d rounding of the sharp groove).

- ISO 68-1 and ISO 965-1: H = sqrt(3)/2 P; the pitch diameter is d - 0.75 H, the design root of the bolt an arc of the
  radius H/6 between flanks of 30 degrees, which makes d3 = d - 17/12 H; the nut's major diameter is d.
- ISO 228-1 and ISO 7-1: G 1/2 and R 1/2 have the major diameter 20.955, the pitch diameter 19.793, 14 threads per
  inch, flanks of 27.5 degrees and crests and roots rounded by r = 0.137329 P (parallel) or 0.137278 P (taper). The
  grooves go to d2 - H + 2 r (1/sin 27.5 - 1), where H = P/(2 tan 27.5); on a taper of 1/16 on the diameter
  (k = 1/32 on the radius) H has the factor 1 - k^2 tan^2 27.5 and the rounding goes by 1/sin 27.5 - sqrt(1 + k^2),
  because the flanks are square to the axis and not to the cone. The table's rounded minor diameter is 18.631.
- ISO 2901: for Tr 40x7 the gap at the tips is 0.5 mm, so the bolt's grooves go to d - P - 2 ac = 32 and the nut's to
  d + 2 ac = 41.
"""
from math import ceil, floor, pi, radians, sin, sqrt, tan

import occt
from judge import Case
from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve, BRepAdaptor_Surface
from OCP.BRepAlgoAPI import BRepAlgoAPI_Section
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon
from OCP.BRepExtrema import BRepExtrema_DistShapeShape
from OCP.BRepFilletAPI import BRepFilletAPI_MakeFillet2d
from OCP.GeomAbs import GeomAbs_Circle, GeomAbs_Cone, GeomAbs_Cylinder
from OCP.gp import gp_Dir, gp_Pln, gp_Pnt
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_VERTEX
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS

PITCH = 25.4 / 14
FLANK = radians(27.5)


def whitworth(k, r):
    """The groove diameter of the bolt G 1/2 or R 1/2 at the height 0; `k` the slope of the cone, `r` in pitches."""
    height = PITCH / (2 * tan(FLANK)) * (1 - (k * tan(FLANK)) ** 2)
    return 19.793 - height + 2 * r * PITCH * (1 / sin(FLANK) - sqrt(1 + k * k))


# name: (nominal diameter, pitch, starts, groove diameter of the bolt, of the nut, taper on the diameter)
H = sqrt(3) / 2
SIZES = {
    'M10': (10.0, 1.5, 1, 10 - 17 / 12 * H * 1.5, 10.0, 0.0),
    'M8x1': (8.0, 1.0, 1, 8 - 17 / 12 * H * 1.0, 8.0, 0.0),
    'G1/2': (20.955, PITCH, 1, whitworth(0.0, 0.137329), 20.955, 0.0),
    'R1/2': (20.955, PITCH, 1, whitworth(1 / 32, 0.137278), None, 1 / 16),
    'Tr40x7': (40.0, 7.0, 1, 32.0, 41.0, 0.0),
    'Tr40x14P7': (40.0, 7.0, 2, 32.0, 41.0, 0.0),
}


def each(shape, kind):
    found, explorer = [], TopExp_Explorer(shape, kind)
    while explorer.More():
        found.append(explorer.Current())
        explorer.Next()
    return found


# The bodies

def body(p):
    """`what`: a pin, a pin with a head, a pin with a ring groove, a block with a hole, a cone, or a block alone."""
    d, long = p.wall, p.long
    if p.what == 'bored':
        x, y = p.block
        return occt.cut(occt.box([x, y, long], [-x / 2, -y / 2, 0]), occt.cylinder(d / 2, long + 2, (0, 0, -1)))
    if p.what == 'block':
        x, y = p.block
        return occt.box([x, y, long], [-x / 2, -y / 2, 0])
    if p.what == 'taper':
        return occt.cone(d / 2, d / 2 + long / 32, long)
    pin = occt.cylinder(d / 2, long)
    if p.what == 'headed':
        return occt.join(pin, occt.cylinder(p.head[0] / 2, p.head[1], (0, 0, long)))
    if p.what == 'grooved':
        at, wide, deep = p.groove
        ring = occt.cut(occt.cylinder(d, wide, (0, 0, at)), occt.cylinder(d / 2 - deep, wide, (0, 0, at)))
        return occt.cut(pin, ring)
    return pin


SCAD = """
module pin() cylinder(d = wall, h = long);
if (what == "bored") difference() {
    translate([-block[0] / 2, -block[1] / 2, 0]) cube([block[0], block[1], long]);
    translate([0, 0, -1]) cylinder(d = wall, h = long + 2);
}
if (what == "block") translate([-block[0] / 2, -block[1] / 2, 0]) cube([block[0], block[1], long]);
if (what == "taper") cylinder(r1 = wall / 2, r2 = wall / 2 + long / 32, h = long);
if (what == "pin") pin();
if (what == "headed") union() {
    cylinder(d = wall, h = long + 0.02);
    translate([0, 0, long]) cylinder(d = head[0], h = head[1]);
}
if (what == "grooved") difference() {
    pin();
    translate([0, 0, groove[0]]) difference() {
        cylinder(d = 2 * wall, h = groove[1]);
        translate([0, 0, -1]) cylinder(d = wall - 2 * groove[2], h = groove[1] + 2);
    }
}
"""


# What OpenCascade can measure

def walls(shape):
    """The round faces about the z axis: cylinders and cones."""
    found = []
    for face in each(shape, TopAbs_FACE):
        surface = BRepAdaptor_Surface(TopoDS.Face_s(face))
        if surface.GetType() in (GeomAbs_Cylinder, GeomAbs_Cone):
            form = surface.Cylinder() if surface.GetType() == GeomAbs_Cylinder else surface.Cone()
            found.append((TopoDS.Face_s(face), form))
    return found


def radius_at(face, height):
    """The radius of the circle in which the plane at a height crosses a face, or None."""
    plane = BRepBuilderAPI_MakeFace(gp_Pln(gp_Pnt(0, 0, float(height)), gp_Dir(0, 0, 1)), -200, 200, -200, 200).Face()
    section = BRepAlgoAPI_Section(face, plane)
    section.Build()
    for edge in each(section.Shape(), TopAbs_EDGE):
        curve = BRepAdaptor_Curve(TopoDS.Edge_s(edge))
        if curve.GetType() == GeomAbs_Circle:
            return curve.Circle().Radius()
    return None


def wall_of(p, shape, heights):
    """The faces of the body whose circle at one of the heights has the radius of the wall there."""
    found = []
    taper = SIZES[p.size][5]
    for face, _form in walls(shape):
        for z in heights:
            radius = radius_at(face, z)
            if radius is not None and abs(radius - (p.wall / 2 + taper * z / 2)) < 1e-6:
                found.append(face)
                break
    return found


def root(p):
    """The groove of a bolt with a rounded root by OpenCascade: the sharp groove, rounded in the plane through the axis,
    and its distance from a line through the origin that runs parallel to the wall."""
    d, pitch, taper = SIZES[p.size][0], SIZES[p.size][1], SIZES[p.size][5]
    k = taper / 2
    if p.size.startswith('M'):
        flank, height = radians(30), H * pitch
        pitch_radius, rounding_radius = (d - 0.75 * height) / 2, height / 6
    else:
        flank = FLANK
        height = pitch / (2 * tan(flank)) * (1 - (k * tan(flank)) ** 2)
        pitch_radius, rounding_radius = 19.793 / 2, (0.137278 if taper else 0.137329) * pitch
    apex = pitch_radius - height / 2
    out = 2 * height
    wide = out * tan(flank)
    triangle = BRepBuilderAPI_MakePolygon(gp_Pnt(apex, 0, 0), gp_Pnt(apex + out, 0, wide),
                                          gp_Pnt(apex + out, 0, -wide), True)
    face = BRepBuilderAPI_MakeFace(triangle.Wire()).Face()
    rounding = BRepFilletAPI_MakeFillet2d(face)
    for vertex in each(face, TopAbs_VERTEX):
        vertex = TopoDS.Vertex_s(vertex)
        if BRep_Tool.Pnt_s(vertex).X() < apex + 1e-9:
            rounding.AddFillet(vertex, rounding_radius)
            break
    rounding.Build()
    line = BRepBuilderAPI_MakeEdge(gp_Pnt(-20 * k, 0, -20), gp_Pnt(20 * k, 0, 20)).Edge()
    near = BRepExtrema_DistShapeShape(line, rounding.Shape())
    return 2 * near.Value() * sqrt(1 + k * k)


def values(p, ground, wall, faces, rings, mirrored):
    """The data of a thread from `from` to `to` along the z axis, with a run-out at its end."""
    start, end = p.heights
    taper = SIZES[p.size][5]
    depth = end - start - p.runout
    high = end - p.runout
    found = {'wall_low': wall[0], 'wall_high': wall[1], 'ground_low': ground + taper * start,
             'ground_high': ground + taper * high, 'depth': depth, 'rings': float(rings),
             'lead': SIZES[p.size][1] * SIZES[p.size][2], 'carriers': float(faces),
             'left': float(1 - p.left if mirrored else p.left)}
    if mirrored:
        # The mirror in the plane x = `mirror` puts the axis at twice that
        found['axis_x'] = 2.0 * p.mirror
    return found


def ground_of(p):
    size = SIZES[p.size]
    return size[3] if p.side == 'outside' else size[4]


def check_wall(p, shape):
    """Refused: no round wall there, or one that the grooves do not reach into."""
    start, end = p.heights
    heights = [start + 1e-7, (start + end) / 2, end - 1e-7]
    ground = ground_of(p)
    found = [r for r in (radius_at(face, z) for face, _form in walls(shape) for z in heights) if r is not None]
    if not found:
        raise occt.Refused('OpenCascade finds no round wall there')
    radius = max(found) if p.side == 'outside' else min(found)
    if (2 * radius - ground) * (1 if p.side == 'outside' else -1) <= 1e-5:
        raise occt.Refused('the wall of %g mm does not leave room for grooves to %g mm' % (2 * radius, ground))


def data_occt(p):
    shape = body(p)
    check_wall(p, shape)
    start, end = p.heights
    pitch = SIZES[p.size][1]
    size = SIZES[p.size]
    mirrored = p.mirror > 0
    spots = shape
    if mirrored:
        spots = occt.mirrored(shape, (1, 0, 0), (p.mirror, 0, 0))
    # Planes a pitch apart: those that cross the wall
    heights = [pitch * k for k in range(ceil(start / pitch - 1e-9), floor(end / pitch + 1e-9) + 1)]
    # The wall at both ends of the thread, measured 1e-7 inside of them
    radii = []
    faces = wall_of(p, shape, [start + 1e-7, end - 1e-7, (start + end) / 2] + heights)
    for z in (start + 1e-7, end - 1e-7):
        found = [r for r in (radius_at(f, z) for f in faces) if r is not None]
        radii.append(2 * found[0] - size[5] * (z - (start if z < (start + end) / 2 else end)))
    rings = len(heights)
    ground = root(p) if p.side == 'outside' and not p.size.startswith('Tr') else ground_of(p)
    out = values(p, ground, radii, len(faces), rings, mirrored)
    if mirrored:
        forms = [form for face, form in walls(spots)]
        out['axis_x'] = forms[0].Axis().Location().X()
    return out


def data_formula(p):
    start, end = p.heights
    pitch, taper = SIZES[p.size][1], SIZES[p.size][5]
    wall = [p.wall + taper * z for z in p.heights]
    rings = floor(end / pitch + 1e-9) - ceil(start / pitch - 1e-9) + 1
    faces = 2 if p.what == 'grooved' else 1
    return values(p, ground_of(p), wall, faces, rings, p.mirror > 0)


def given_of(what, size, side, wall, long, **more):
    given = dict(what=what, size=size, side=side, wall=wall, long=long, mirror=0.0, left=0, runout=0.0,
                 klass='none', heights=[0.0, long])
    given.update(more)
    return given


def as_it_is(name, why, given):
    """The body of a case, which `mark` leaves alone."""
    return Case(name, why, dict(given, job='body'), occt=body, scad=SCAD)


def data(name, why, given):
    return Case(name, why, dict(given, job='data'), occt=data_occt, no_scad='OpenSCAD has no thread data',
                formula=data_formula)


def refusal(name, why, given):
    def occ(p):
        check_wall(p, body(p))
        return {}
    return Case(name, why, dict(given, job='data'), occt=occ, refused=True)


PIN = given_of('pin', 'M10', 'outside', 10.0, 18.0, klass='6g')
HEADED = given_of('headed', 'M10', 'outside', 10.0, 18.0, head=[16.0, 6.0], klass='6g', runout=3.0)
BORED = given_of('bored', 'M8x1', 'inside', 8.0 - 1.25 * H, 12.0, block=[20.0, 16.0], klass='6H')
TAPER = given_of('taper', 'R1/2', 'outside', 20.955, 12.0)
TRAPEZ = given_of('pin', 'Tr40x7', 'outside', 40.0, 42.0, klass='7e', left=1)

CASES = [
    as_it_is('pin_body', 'A pin with an M10 thread as data keeps its smooth wall.', PIN),
    as_it_is('headed_body', 'A pin with a head.', HEADED),
    as_it_is('bored_body', 'A block with the hole for an M8x1 thread.', BORED),
    as_it_is('taper_body', 'The cone of a pipe thread R 1/2.', TAPER),
    as_it_is('trapezoid_body', 'A spindle with a left-hand Tr 40x7.', TRAPEZ),
    data('m10_bolt', 'M10 of class 6g on a pin: the root of the bolt is d - 17/12 H.', PIN),
    data('m10_bolt_run_out', 'The same with a run-out of 3 mm against a head.', HEADED),
    data('m8x1_nut', 'M8x1 of class 6H in a hole: the nut goes to 8 mm.', BORED),
    data('g_half', 'The pipe thread G 1/2 on a pin.', given_of('pin', 'G1/2', 'outside', 20.955, 20.0)),
    data('tr_40x7_left', 'A left-hand trapezoidal thread Tr 40x7.', TRAPEZ),
    data('tr_two_starts', 'Tr 40x14 P7: two starts, one turn moves 14 mm.',
         given_of('pin', 'Tr40x14P7', 'outside', 40.0, 42.0)),
    data('m10_part_of_the_pin', 'A thread on a part of the pin only.',
         given_of('pin', 'M10', 'outside', 10.0, 30.0, heights=[7.0, 26.0])),
    data('m10_over_a_groove', 'A ring groove divides the wall into two faces that both carry the thread.',
         given_of('grooved', 'M10', 'outside', 10.0, 30.0, groove=[14.0, 2.0, 2.0])),
    data('m10_mirrored', 'Mirrored with its body: the right-hand thread becomes a left-hand one.',
         given_of('pin', 'M10', 'outside', 10.0, 18.0, mirror=20.0)),
    refusal('pin_too_thin', 'A pin of 8 mm is thinner than the grooves of M10 go.',
            given_of('pin', 'M10', 'outside', 8.0, 18.0)),
    refusal('hole_too_wide', 'A hole of 8.2 mm is wider than the grooves of the M8x1 nut go.',
            given_of('bored', 'M8x1', 'inside', 8.2, 12.0, block=[20.0, 16.0])),
    refusal('no_wall', 'A block has no round wall for a thread.',
            given_of('block', 'M10', 'outside', 10.0, 18.0, block=[20.0, 16.0])),
]
