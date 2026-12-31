# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""What a ray or a circle meets on its way through a body: the places, and the length of the way inside the material."""
import math

from judge import Case
from occt import box, cone, cut, cylinder, edges, extrude, fillet, join, moved, sphere, torus

SIDE = 0.25   # mm: the side of the thin square bar with which OpenSCAD measures the way inside a flat body


def unit(v):
    length = math.sqrt(sum(x * x for x in v))
    return tuple(x / length for x in v)


def between(shape, p, origin, way):
    """Whether the point at `p` along the ray is inside the body."""
    from OCP.BRepClass3d import BRepClass3d_SolidClassifier
    from OCP.TopAbs import TopAbs_IN
    from OCP.gp import gp_Pnt
    point = [o + w * p for o, w in zip(origin, way)]
    return BRepClass3d_SolidClassifier(shape, gp_Pnt(*point), 1e-7).State() == TopAbs_IN


def result(shape, places, origin, way):
    """Count, places and length inside out of the sorted places on the ray."""
    found = []
    for t in sorted(places):
        if not found or t - found[-1] > 1e-5:
            found.append(t)
    inside = sum(b - a for a, b in zip(found, found[1:]) if between(shape, (a + b) / 2, origin, way))
    answer = {'count': len(found), 'inside': inside}
    answer.update({'t%d' % i: t for i, t in enumerate(found)})
    return answer


def ray(shape, p):
    """All places of the ray `origin + t way`, t from 0 on."""
    from OCP.IntCurvesFace import IntCurvesFace_ShapeIntersector
    from OCP.gp import gp_Dir, gp_Lin, gp_Pnt
    origin, way = tuple(map(float, p.origin)), unit(p.way)
    meeter = IntCurvesFace_ShapeIntersector()
    meeter.Load(shape, 1e-9)
    meeter.Perform(gp_Lin(gp_Pnt(*origin), gp_Dir(*way)), 0.0, 1e6)
    return result(shape, [meeter.WParameter(i) for i in range(1, meeter.NbPnt() + 1)], origin, way)


def circle(shape, p):
    """All places of a circle of radius `radius` about the y axis, by its angle from x towards z."""
    from OCP.BRepIntCurveSurface import BRepIntCurveSurface_Inter
    from OCP.GeomAdaptor import GeomAdaptor_Curve
    from OCP.Geom import Geom_Circle
    from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt
    axis = gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, -1, 0), gp_Dir(1, 0, 0))
    meeter = BRepIntCurveSurface_Inter()
    meeter.Init(shape, GeomAdaptor_Curve(Geom_Circle(axis, float(p.radius))), 1e-9)
    angles = []
    while meeter.More():
        angles.append(meeter.W() % (2 * math.pi))
        meeter.Next()
    angles.sort()
    answer = {'count': len(angles)}
    answer.update({'t%d' % i: t for i, t in enumerate(angles)})
    return answer


# The bar along the ray, for OpenSCAD: its volume in the body divided by its cross-section is the way inside, exactly
# where it meets only flat faces and no edge.
BAR = '''
w = way / norm(way);
about = (w.x == 0 && w.y == 0) ? [1, 0, 0] : [-w.y, w.x, 0];
intersection() {
  BODY
  translate(origin) rotate(a = acos(w.z), v = about) translate([-%g / 2, -%g / 2, 0]) cube([%g, %g, 200]);
}
''' % (SIDE, SIDE, SIDE, SIDE)


def flat(name, why, given, occt, body, formula=None):
    """A case of a body with flat faces, which OpenSCAD can measure too."""
    return Case(name, why, given, occt=lambda p: ray(occt(p), p), scad=BAR.replace('BODY', body),
                scad_is=lambda m: {'inside': m.volume / SIDE ** 2}, formula=formula)


def round_(name, why, given, occt, formula=None):
    """A case with a round face, where a bar of finite width cannot measure a chord exactly."""
    return Case(name, why, given, occt=lambda p: ray(occt(p), p),
                no_scad='a bar of finite width does not measure a chord of a round face exactly', formula=formula)


def bent(_p):
    """A block 20 x 8 whose top is a curve through (20, 10), (10, 13) and (0, 10), pushed 8 mm along z."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
    from OCP.GeomAPI import GeomAPI_Interpolate
    from OCP.TColgp import TColgp_HArray1OfPnt
    from OCP.gp import gp_Pnt
    through = TColgp_HArray1OfPnt(1, 3)
    for i, q in enumerate([(20, 10), (10, 13), (0, 10)]):
        through.SetValue(i + 1, gp_Pnt(q[0], q[1], 0))
    curve = GeomAPI_Interpolate(through, False, 1e-9)
    curve.Perform()
    wire = BRepBuilderAPI_MakeWire()
    for a, b in [((0, 0), (20, 0)), ((20, 0), (20, 10))]:
        wire.Add(BRepBuilderAPI_MakeEdge(gp_Pnt(a[0], a[1], 0), gp_Pnt(b[0], b[1], 0)).Edge())
    wire.Add(BRepBuilderAPI_MakeEdge(curve.Curve()).Edge())
    wire.Add(BRepBuilderAPI_MakeEdge(gp_Pnt(0, 10, 0), gp_Pnt(0, 0, 0)).Edge())
    return extrude(BRepBuilderAPI_MakeFace(wire.Wire()).Face(), 8)


def plate(p):
    """40 x 40 x 6 about the middle, with a hole of radius 4 and four of radius 2 at (±12, ±12)."""
    bars = [cylinder(4, 10, (0, 0, -5))]
    bars += [cylinder(2, 10, (x, y, -5)) for x in (-12, 12) for y in (-12, 12)]
    return cut(box((40, 40, 6), (-20, -20, -3)), *bars)


def l_shape(_p):
    return join(box((30, 10, 10)), box((10, 30, 10)))


def hollow(_p):
    return cut(box((30, 20, 20)), box((24, 14, 14), (3, 3, 3)))


def slit(_p):
    return cut(box((20, 10, 10)), box((0.001, 12, 9), (10, -1, 2)))


def lumps(_p):
    return join(join(box((5, 10, 10)), box((5, 10, 10), (10, 0, 0))), sphere(3, (25, 5, 5)))


def rounded(p):
    body = box((40, 30, 20))
    return cut(fillet(body, 3, edges(body)), cylinder(6, 30, (20, 15, -5)))


CASES = [
    flat('block_straight', 'Through two faces of a block.', dict(origin=[-5, 4, 3], way=[1, 0, 0]),
         lambda p: box((40, 30, 10)), 'cube([40, 30, 10]);',
         formula=lambda p: {'count': 2, 't0': 5, 't1': 45, 'inside': 40}),
    flat('block_slanted', 'At a slant: the direction (3, 4, 0) leaves through the far side.', dict(origin=[-6, -4, 5], way=[3, 4, 0]),
         lambda p: box((40, 30, 10)), 'cube([40, 30, 10]);',
         formula=lambda p: {'count': 2, 't0': 10, 't1': 42.5, 'inside': 32.5}),
    flat('l_shape_two_runs', 'Through both arms of an L, so four places.', dict(origin=[36, -3, 5], way=[-1, 1, 0]),
         l_shape, 'union() { cube([30, 10, 10]); cube([10, 30, 10]); }'),
    flat('hollow_box', 'Through a hollow box: two walls, four places.', dict(origin=[-4, 7, 9], way=[1, 0.1, 0.05]),
         hollow, 'difference() { cube([30, 20, 20]); translate([3, 3, 3]) cube([24, 14, 14]); }'),
    flat('slit_of_a_thousandth', 'A slit of 0.001 mm: four places, the two in the middle close together.',
         dict(origin=[-5, 5, 5], way=[1, 0, 0]), slit,
         'difference() { cube([20, 10, 10]); translate([10, -1, 2]) cube([0.001, 12, 9]); }',
         formula=lambda p: {'count': 4, 't0': 5, 't1': 15, 't2': 15.001, 't3': 25, 'inside': 19.999}),
    round_('through_a_rod', 'Off the middle of a cylinder.', dict(origin=[-20, 3, 4], way=[1, 0, 0]),
           lambda p: cylinder(5, 12), formula=lambda p: {'count': 2, 't0': 16, 't1': 24, 'inside': 8}),
    round_('grazing_a_rod', '0.001 mm inside the side of a cylinder: a short chord.', dict(origin=[-20, 4.999, 4], way=[1, 0, 0]),
           lambda p: cylinder(5, 12),
           formula=lambda p: {'count': 2, 'inside': 2 * math.sqrt(10 * 0.001 - 0.001 ** 2)}),
    round_('ball_off_middle', 'Past the middle of a ball.', dict(origin=[-30, 2, 3], way=[1, 0, 0]),
           lambda p: sphere(7, (1, 2, 3)), formula=lambda p: {'count': 2, 'inside': 14}),
    round_('cone_across', 'Across a cone below its tip.', dict(origin=[-30, 0, 10], way=[1, 0, 0]),
           lambda p: cone(10, 0, 20), formula=lambda p: {'count': 2, 't0': 25, 't1': 35, 'inside': 10}),
    round_('ring_four_places', 'Across a ring: four places.', dict(origin=[-30, 0, 1.5], way=[1, 0, 0]),
           lambda p: torus(10, 3), formula=lambda p: {'count': 4, 'inside': 4 * math.sqrt(6.75)}),
    round_('ring_slanted', 'Slantwise through a ring.', dict(origin=[-30, -4, -3], way=[1, 0.1, 0.1]), lambda p: torus(10, 3)),
    round_('drilled_and_rounded', 'Through roundings, the hole and both walls of it.',
           dict(origin=[-10, 14, 18.5], way=[1, 0.02, 0]), rounded),
    round_('several_lumps', 'Two blocks and a ball, apart from each other.', dict(origin=[-5, 5, 5], way=[1, 0, 0]), lumps,
           formula=lambda p: {'count': 6, 'inside': 16}),
    Case('from_inside', 'The ray begins inside: one place in front.', dict(origin=[10, 10, 3], way=[0, 0, 1]),
         occt=lambda p: ray(box((40, 30, 10)), p), no_scad='the bar would not begin at a point of the ray',
         formula=lambda p: {'count': 1, 't0': 7, 'inside': 0}),
    Case('through_an_edge', 'Through two opposite edges of a cube, at 45 degrees.', dict(origin=[-5, 5, 15], way=[1, 0, -1]),
         occt=lambda p: ray(box((10, 10, 10)), p), no_scad='a bar over an edge is cut at another length than the ray',
         formula=lambda p: {'count': 2, 't0': 5 * math.sqrt(2), 't1': 15 * math.sqrt(2), 'inside': 10 * math.sqrt(2)}),
    round_('curved_top', 'Down through a curved face: the curve goes through its middle point.',
           dict(origin=[10, 30, 4], way=[0, -1, 0]), bent, formula=lambda p: {'count': 2, 't0': 17, 't1': 30, 'inside': 13}),
    Case('circle_through_a_plate', 'A circle meets a drilled plate four times.', dict(radius=12),
         occt=lambda p: circle(plate(p), p), no_scad='OpenSCAD has no curves to measure',
         formula=lambda p: {'count': 4, 't0': math.asin(3 / p.radius), 't1': math.pi - math.asin(3 / p.radius)}),
]
