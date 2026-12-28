# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Draft, 4: walls that bend, around a plane or along a pull at a slope, so that they become no cones.

Along the whole hinge the new normal n stands across the hinge and has n · pull = sin(angle). The planes with these normals
touch a surface of straight lines, each one the steepest line of its plane. (That surface is developable: see do Carmo,
Differential Geometry of Curves and Surfaces, 3-5.) Neither judge has such a wall, so both get it from these lines: OpenCascade
as the ruled surface between two closed splines through 400 of its lines, OpenSCAD as flat triangles between $fn of them.

The wall before is x = a (1 + m z) cos u, y = b (1 + m z) sin u from z = 0 to `height`: `part` is `ellipse`, the body inside
it; `stadium`, two halves of it around x = d and x = -d with flat walls between them; or `bore`, a block of `size` around
its middle without it. `half` keeps only y > 0 of the body, whose flat side stays.
"""
import math

import numpy as np

from judge import Case
from occt import box, common, cut, moved

UP = [0, 0, 1]


def lines(p, count, z0, z1, turns=None, middle=(0, 0, 0)):
    """The places at the heights z0 and z1 on so many straight lines of the leaning wall, around a middle."""
    pull = np.array(p.pull, float) / np.linalg.norm(p.pull)
    middle = np.array(middle, float)
    base, up = np.array(p.plane[0], float) - middle, np.array(p.plane[1], float)
    side = -1 if p.part == 'bore' else 1
    low, high = [], []
    for u in np.arange(count) * 2 * math.pi / count if turns is None else turns:
        flat = np.array([p.a * math.cos(u), p.b * math.sin(u), 0])
        z = (base @ up - flat @ up) / (up[2] + p.m * (flat @ up))
        at = flat * (1 + p.m * z) + [0, 0, z]
        # x cos u / a + y sin u / b = 1 + m z
        n = side * np.array([math.cos(u) / p.a, math.sin(u) / p.b, -p.m])
        along = np.cross(n, up)
        along /= np.linalg.norm(along)
        k = pull - along * (pull @ along)
        size = np.linalg.norm(k)
        k /= size
        out = n - k * (n @ k)
        share = math.sin(math.radians(p.angle)) / size
        n = k * share + out / np.linalg.norm(out) * math.sqrt(1 - share * share)
        way = pull - n * (pull @ n)
        low.append(middle + at + way * (z0 - z) / way[2])
        high.append(middle + at + way * (z1 - z) / way[2])
    return low, high


def ring(places, closed=True):
    """A spline through places at equal steps."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
    from OCP.GeomAPI import GeomAPI_Interpolate
    from OCP.TColStd import TColStd_HArray1OfReal
    from OCP.TColgp import TColgp_HArray1OfPnt
    from OCP.gp import gp_Pnt
    ways = len(places) if closed else len(places) - 1
    points, steps = TColgp_HArray1OfPnt(1, len(places)), TColStd_HArray1OfReal(1, ways + 1)
    for i, q in enumerate(places):
        points.SetValue(i + 1, gp_Pnt(*map(float, q)))
    for i in range(ways + 1):
        steps.SetValue(i + 1, i / ways)
    maker = GeomAPI_Interpolate(points, steps, closed, 1e-9)
    maker.Perform()
    return BRepBuilderAPI_MakeEdge(maker.Curve()).Edge()


def between(p, z0, z1):
    """The solid inside the wall from z0 to z1."""
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeSolid, BRepBuilderAPI_MakeWire,
                                    BRepBuilderAPI_Sewing)
    from OCP.BRepFill import BRepFill
    from OCP.BRepLib import BRepLib
    from OCP.TopAbs import TopAbs_SHELL
    from occt import line, parts
    sewing = BRepBuilderAPI_Sewing(1e-6)
    if p.part == 'stadium':
        half = np.linspace(-math.pi / 2, math.pi / 2, 301)
        right = lines(p, 0, z0, z1, half, (p.d, 0, 0))
        left = lines(p, 0, z0, z1, half + math.pi, (-p.d, 0, 0))
        rings = [[ring(a, False), line(a[-1], b[0]), ring(b, False), line(b[-1], a[0])] for a, b in zip(right, left)]
    else:
        rings = [[ring(places)] for places in lines(p, 400, z0, z1)]
    for low, high in zip(*rings):
        sewing.Add(BRepFill.Face_s(low, high))
    for edges in rings:
        wire = BRepBuilderAPI_MakeWire()
        for edge in edges:
            wire.Add(edge)
        sewing.Add(BRepBuilderAPI_MakeFace(wire.Wire(), True).Face())
    sewing.Perform()
    solid = BRepBuilderAPI_MakeSolid(parts(sewing.SewedShape(), TopAbs_SHELL)[0]).Solid()
    BRepLib.OrientClosedSolid_s(solid)
    return solid


def leaned(p):
    if p.part == 'bore':
        x, y, z = p.size
        return cut(box(p.size, (-x / 2, -y / 2, 0)), between(p, -1, z + 1))
    solid = between(p, 0, p.height)
    if 'half' in vars(p):
        solid = common(solid, box((400, 200, 400), (-200, 0, -200)))
    return moved(solid, p.far) if 'far' in vars(p) else solid


def area(p, z):
    """The area inside the wall at a height, from the curve through 4000 of its lines."""
    q = np.array(lines(p, 4000, z, z + 1)[0])[:, :2]
    turn = np.fft.fftfreq(len(q), 1 / len(q)) * 1j
    dx, dy = (np.fft.ifft(turn * np.fft.fft(q[:, i])).real for i in (0, 1))
    return abs(np.sum(q[:, 0] * dy - q[:, 1] * dx)) * math.pi / len(q)


def volume(p):
    """Between two planes the area is a polynomial of degree 2 in z, for which Simpson's rule is exact."""
    h = p.size[2] if p.part == 'bore' else p.height
    inside = h / 6 * (area(p, 0) + 4 * area(p, h / 2) + area(p, h))
    return p.size[0] * p.size[1] * h - inside if p.part == 'bore' else inside


WALL = '''function unit(v) = v / norm(v);
  function row(u, z0, z1, s, x = 0) = let (up = plane[1], q = unit(pull), f = [a * cos(u), b * sin(u), 0],
      z = (plane[0] * up - x * up[0] - f * up) / (up[2] + m * (f * up)), at = f * (1 + m * z) + [x, 0, z],
      e = s * [cos(u) / a, sin(u) / b, -m], t = unit(cross(e, up)), k = q - t * (q * t), g = unit(k), o = unit(e - g * (e * g)),
      c = sin(angle) / norm(k), n = g * c + o * sqrt(1 - c * c), w = q - n * (q * n))
    [at + w * (z0 - z) / w[2], at + w * (z1 - z) / w[2]];
  module inside(z0, z1, s) { n = $fn; r = [for (i = [0 : n - 1]) row(i * 360 / n, z0, z1, s)];
    polyhedron(concat([for (q = r) q[0]], [for (q = r) q[1]]), concat([[for (i = [0 : n - 1]) i]],
      [[for (i = [0 : n - 1]) 2 * n - 1 - i]], [for (i = [0 : n - 1]) [i, n + i, (i + 1) % n]],
      [for (i = [0 : n - 1]) [n + i, n + (i + 1) % n, (i + 1) % n]])); }
'''
# Two round walls around x = d and x = -d; the hull adds the flat ones
STADIUM = '''r = concat([for (i = [0 : $fn / 2]) row(i * 360 / $fn - 90, 0, height, 1, d)],
      [for (i = [0 : $fn / 2]) row(i * 360 / $fn + 90, 0, height, 1, -d)]);
  p = [for (q = r, k = [0, 1]) q[k]]; hull() polyhedron(p, [for (i = [0 : len(p) - 3]) [i, i + 1, i + 2]]);'''
INSIDE = WALL + 'inside(0, height, 1);'
AROUND = WALL + '''difference() { translate([-size[0] / 2, -size[1] / 2, 0]) cube(size); inside(-1, size[2] + 1, -1); }'''

POST = dict(part='ellipse', a=10, b=10, m=0, height=20, pull=UP, angle=5, plane=[[0, 0, 10], [0.3, 0.1, 1]])
OVAL = dict(POST, a=15, b=9, angle=8, plane=[[0, 0, 0], UP])
BORE = dict(part='bore', size=[40, 36, 15], a=8, b=8, m=0, pull=UP, angle=6, plane=[[0, 0, 7], [0, 0.25, 1]])
KNOWN = lambda p: {'volume': volume(p), 'faces': 3, 'edges': 2}

# The outermost place lies between two facets, so there have to be many of them
FINE = (192, 384, 768)

CASES = [
    Case('post_plane_at_a_slope', 'The hinge of a cylinder is an ellipse at a slope.', POST, occt=leaned, scad=INSIDE, fn=FINE,
         formula=KNOWN),
    Case('post_pull_at_a_slope', 'The pull does not run along the axis.', dict(POST, pull=[0.15, -0.1, 1], plane=[[0, 0, 5], UP]),
         occt=leaned, scad=INSIDE, fn=FINE, formula=KNOWN),
    Case('post_both_at_a_slope', 'Plane and pull at a slope, in different directions.', dict(POST, pull=[0.1, 0.1, 1], angle=9),
         occt=leaned, scad=INSIDE, fn=FINE, formula=KNOWN),
    Case('post_outwards', 'An angle below 0.', dict(POST, angle=-12), occt=leaned, scad=INSIDE, fn=FINE, formula=KNOWN),
    Case('cone_plane_at_a_slope', 'A cone gets another angle around a plane at a slope.', dict(POST, m=-0.02, angle=3),
         occt=leaned, scad=INSIDE, fn=FINE, formula=KNOWN),
    Case('oval', 'The wall of an ellipse goes inwards by the same way everywhere, so its top is no ellipse.', OVAL,
         occt=leaned, scad=INSIDE, fn=FINE, formula=KNOWN),
    Case('oval_outwards', 'The same, wider at the top.', dict(OVAL, angle=-20), occt=leaned, scad=INSIDE, fn=FINE, formula=KNOWN),
    Case('oval_plane_at_a_slope', 'An ellipse and a plane at a slope.', dict(OVAL, plane=[[0, 0, 8], [0.2, -0.1, 1]]),
         occt=leaned, scad=INSIDE, fn=FINE, formula=KNOWN),
    Case('bore', 'A round hole around a plane at a slope gets wider.', BORE, occt=leaned, scad=AROUND, fn=FINE,
         formula=lambda p: {'volume': volume(p), 'faces': 7, 'edges': 14}),
    Case('bore_oval', 'A hole with an oval outline.', dict(BORE, a=12, b=7, plane=[[0, 0, 0], UP]), occt=leaned, scad=AROUND, fn=FINE,
         formula=lambda p: {'volume': volume(p), 'faces': 7, 'edges': 14}),
    Case('half_post', 'Half a post: its flat side stays, and the round wall goes on or stops there.', dict(POST, half=1),
         occt=leaned, scad=WALL + 'intersection() { inside(0, height, 1); translate([-200, 0, -200]) cube(400); }', fn=FINE,
         formula=lambda p: {'faces': 4, 'edges': 6}),
    Case('stadium', 'Two flat walls and two round ones that go on into each other, around a plane at a slope.',
         dict(POST, part='stadium', d=12, a=8, b=8, plane=[[0, 0, 6], [0.2, 0.15, 1]]), occt=leaned, scad=WALL + STADIUM,
         fn=FINE, formula=lambda p: {'faces': 6, 'edges': 8}),
    Case('far_away', 'A tiny post, ten metres from the origin.',
         dict(POST, a=0.5, b=0.5, height=1, plane=[[0, 0, 0.5], [0.3, 0.1, 1]], far=[10000, -8000, 6000]), occt=leaned,
         scad=None, no_scad='OpenSCAD writes places with six digits, which leaves 0.1 mm there', formula=KNOWN),
    Case('hinge_too_steep', 'The plane runs so steeply that the hinge rises more than the wall may lean.',
         dict(POST, angle=30, plane=[[0, 0, 10], [2, 0, 1]]), refused=True, occt=lambda p: refuse(p), scad=None,
         no_scad='OpenSCAD cannot refuse'),
]


def refuse(p):
    """What OpenCascade itself says to it."""
    from ops.draft import lean
    from occt import cylinder
    return lean(cylinder(p.a, p.height), [(p.a, 0, 5)], p.pull, p.angle, p.plane)
