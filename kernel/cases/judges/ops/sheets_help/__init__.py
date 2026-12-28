# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sheets and tools by name, for OpenCascade and for OpenSCAD: the files `ops/sheets*.py` share them.

A sheet is a word and a list of numbers, so is a tool: `tests/judged_sheets.rs` reads the same words.

OpenSCAD knows no sheets. There a sheet is a part of the skin of a solid: the wall of a can, the top of a slab. The solid
is cut by the tool, and of its triangles only those count that still lie on that part of the skin and look out of it. So
OpenSCAD gives the area and the middle of a sheet without a thickness. Sheets of several faces are cut face by face; the
solids stand `BESIDE` millimetres apart and are moved back before they are counted.
"""
import math

import numpy as np

import occt
from occt import (box, common, compound, cone, cut, cylinder, disc, extrude, faces, frame, moved, polygon, sphere,
                  spot, torus)
from OCP.BRepAdaptor import BRepAdaptor_Surface
from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon,
                                BRepBuilderAPI_MakeWire)
from OCP.GeomAbs import GeomAbs_Plane
from OCP.BRepPrimAPI import BRepPrimAPI_MakeCylinder, BRepPrimAPI_MakeSphere
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE
from OCP.TopExp import TopExp
from OCP.TopTools import TopTools_IndexedDataMapOfShapeListOfShape
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Ax3, gp_Circ, gp_Cylinder, gp_Pln, gp_Trsf

BESIDE = 64


def number(face):
    """Area and middle of a face."""
    props = occt.surface_of(face)
    return props.Mass(), occt.centre_of(props)


def round_side(solid):
    """The faces of a turned solid that are not flat."""
    found = [f for f in faces(solid) if BRepAdaptor_Surface(f).GetType() != GeomAbs_Plane]
    return found[0] if len(found) == 1 else compound(found)


def walls(corners, height):
    """The walls over an open chain of lines."""
    maker = BRepBuilderAPI_MakePolygon()
    for p in corners:
        maker.Add(spot(p))
    return extrude(maker.Wire(), height)


def pairs(numbers):
    return [numbers[i:i + 2] for i in range(0, len(numbers), 2)]


def seam_at(angle, up=(0, 0, 1), origin=(0, 0, 0)):
    """A place whose x axis, where OpenCascade cuts round faces open, lies `angle` degrees from the usual one. It counts
    an edge that crosses this seam as two. Instead of an angle a direction can be given."""
    if isinstance(angle, tuple):
        return frame(origin, up, angle)
    place = frame(origin, up)
    x, y, a = place.XDirection(), place.YDirection(), math.radians(angle)
    way = [math.cos(a) * i + math.sin(a) * j for i, j in ((x.X(), y.X()), (x.Y(), y.Y()), (x.Z(), y.Z()))]
    return frame(origin, up, way)


def sheet(kind, s, seam=0):
    """The sheets: see the list in `scad_parts` for the numbers."""
    if kind == 'plate':
        # Its plane has its axes along those of space, which counts when it is untrimmed
        x, y, a, b = map(float, s)
        return BRepBuilderAPI_MakeFace(gp_Pln(gp_Ax3(frame())), x, a, y, b).Face()
    if kind == 'far_plate':
        a, x, y, z = s
        return moved(polygon([[-a, -a], [a, -a], [a, a], [-a, a]]), (x, y, z))
    if kind == 'disc':
        return disc(s[0])
    if kind == 'tube':
        return round_side(BRepPrimAPI_MakeCylinder(seam_at(seam), float(s[0]), float(s[1])).Shape())
    if kind == 'ball':
        # Poles and seam would be in the way of some cuts: the directions to a pole and to the middle of the seam
        pole, middle = seam or ((0, 0, 1), (1, 0, 0))
        return round_side(BRepPrimAPI_MakeSphere(seam_at(middle, pole), float(s[0])).Shape())
    if kind == 'ring':
        return round_side(torus(*s))
    if kind == 'cone':
        return round_side(cone(*s))
    if kind == 'walls':
        return walls(pairs(s[1:]), s[0])
    raise ValueError(kind)


def scad_parts(kind, s):
    """The faces of a sheet, each as a solid and a question: which places of its skin, with their normals, are the face.
    Facets lie up to 1 - cos(180 / 48 degrees) of the radius below a round face."""
    low = 0.003

    def top(p, n):
        return (abs(p[:, 2]) < 1e-6) & (n[:, 2] > 0.99)

    def slab(text):
        return [(f'translate([0, 0, -1]) linear_extrude(1) {text}', top)]
    if kind == 'plate':
        x, y, a, b = s
        return slab(f'translate([{x}, {y}]) square([{a - x}, {b - y}]);')
    if kind == 'disc':
        return slab(f'circle(r = {s[0]});')
    if kind == 'flat_ring':
        return slab(f'difference() {{ circle(r = {s[0]}); circle(r = {s[1]}); }}')
    if kind == 'outline':
        return slab(f'polygon({pairs(s)});')
    if kind == 'holed':
        x, y, a, b, r = s
        return slab(f'difference() {{ square([{x}, {y}]); translate([{a}, {b}]) circle(r = {r}); }}')
    if kind == 'bitten':
        x, y, r = s
        return slab(f'difference() {{ square([{x}, {y}]); translate([{x}, {y / 2}]) circle(r = {r}); }}')
    if kind in ('tube', 'tube_part'):
        def wall(p, n):
            r = np.hypot(p[:, 0], p[:, 1])
            return (abs(r - s[0]) < low * s[0]) & ((n[:, :2] * p[:, :2]).sum(axis=1) > 0.99 * r)
        if kind == 'tube_part':
            arc = f'[for (i = [0 : $fn]) let (a = {s[2]!r} * i / $fn) {s[0]} * [cos(a), sin(a)]]'
            return [(f'linear_extrude({s[1]}) polygon(concat([[0, 0]], {arc}));', wall)]
        return [(f'cylinder(r = {s[0]}, h = {s[1]});', wall)]
    if kind == 'ball':
        def ball(p, n):
            r = np.linalg.norm(p, axis=1)
            return (abs(r - s[0]) < low * s[0]) & ((n * p).sum(axis=1) > 0.99 * r)
        return [(f'sphere(r = {s[0]});', ball)]
    if kind == 'ring':
        def ring(p, n):
            r = np.hypot(p[:, 0], p[:, 1])
            out = np.stack([p[:, 0] * (1 - s[0] / r), p[:, 1] * (1 - s[0] / r), p[:, 2]], axis=1)
            far = np.linalg.norm(out, axis=1)
            return (abs(far - s[1]) < low * (s[0] + s[1])) & ((n * out).sum(axis=1) > 0.98 * far)
        return [(f'rotate_extrude() translate([{s[0]}, 0]) circle(r = {s[1]});', ring)]
    if kind == 'cone':
        bottom, upper, h = s
        side = math.hypot(h, bottom - upper)

        def cone_side(p, n):
            r = np.maximum(np.hypot(p[:, 0], p[:, 1]), 1e-9)
            off = (r - bottom + (bottom - upper) * p[:, 2] / h) * h / side
            up = ((n[:, :2] * p[:, :2]).sum(axis=1) / r * h + n[:, 2] * (bottom - upper)) / side
            return (abs(off) < low * bottom) & ((up > 0.99) | (r < 1e-6))
        return [(f'cylinder(r1 = {bottom}, r2 = {upper}, h = {h});', cone_side)]
    if kind == 'walls':
        result = []
        corners = pairs(s[1:])
        for (x, y), (a, b) in zip(corners, corners[1:]):
            turn, long = math.degrees(math.atan2(b - y, a - x)), math.hypot(a - x, b - y)
            # The slab lies on the left of the way, so the wall looks to the right
            out = np.array([(b - y) / long, (x - a) / long])

            def wall_side(p, n, out=out, foot=(x, y)):
                return (abs((p[:, :2] - foot) @ out) < 1e-5) & (n[:, :2] @ out > 0.99)
            result.append((f'translate([{x}, {y}, 0]) rotate({turn!r}) cube([{long!r}, 1, {s[0]}]);', wall_side))
        return result
    raise ValueError(kind)


def skin_of(parts):
    """The function for `scad_is` that counts what is left of some faces."""
    def measure(m):
        whole, first = 0.0, np.zeros(3)
        for loops in m.mesh.faces:
            i = int(round(loops[0][0][0] / BESIDE))
            loops = [loop - (BESIDE * i, 0, 0) for loop in loops]
            pieces = np.concatenate([np.stack([np.broadcast_to(loops[0][0], a.shape), a, np.roll(a, -1, axis=0)], axis=1)
                                     for a in loops])
            turns = np.cross(pieces[:, 1] - pieces[:, 0], pieces[:, 2] - pieces[:, 0]) / 2
            total = turns.sum(axis=0)
            size = np.linalg.norm(total)
            if size == 0:
                continue
            n = total / size
            corners = np.concatenate(loops)
            if not parts[i][1](corners, np.broadcast_to(n, corners.shape)).all():
                continue
            share = turns @ n
            whole += size
            first += (share[:, None] * pieces.mean(axis=1)).sum(axis=0)
        return {'area': whole, 'centre': first / whole if whole else first}
    return measure


FAR = 400.0


def tool(kind, t, seam=0):
    """A solid on the back of a plane, or a solid: what `back` and `inside` keep."""
    if kind == 'plane':
        x, y, z, a, b, c = t
        # A square block behind the plane
        size = math.sqrt(a * a + b * b + c * c)
        big = moved(box((2 * FAR, 2 * FAR, FAR)), (-FAR, -FAR, -FAR))
        return occt.placed(big, to_frame((x, y, z), (a / size, b / size, c / size)))
    if kind in ('drill', 'drill_skin', 'circle'):
        x, y, z, a, b, c, r, h = t
        return BRepPrimAPI_MakeCylinder(seam_at(seam, (a, b, c), (x, y, z)), float(r), float(h)).Shape()
    if kind == 'block':
        return box(t[3:], t[:3])
    if kind == 'ball':
        return sphere(t[3], t[:3])
    if kind == 'outline':
        return moved(extrude(polygon(pairs(t)), 2 * FAR), (0, 0, -FAR))
    raise ValueError(kind)


def to_frame(origin, up):
    change = gp_Trsf()
    change.SetTransformation(gp_Ax3(frame(origin, up)), gp_Ax3(frame()))
    return change


def scad_tool(kind, t):
    if kind == 'plane':
        x, y, z, a, b, c = t
        return f'translate([{x}, {y}, {z}]) {turn(a, b, c)} translate([{-FAR}, {-FAR}, {-FAR}]) ' \
               f'cube([{2 * FAR}, {2 * FAR}, {FAR}]);'
    if kind in ('drill', 'drill_skin', 'circle'):
        x, y, z, a, b, c, r, h = t
        return f'translate([{x}, {y}, {z}]) {turn(a, b, c)} cylinder(r = {r}, h = {h});'
    if kind == 'block':
        return f'translate({t[:3]}) cube({t[3:]});'
    if kind == 'ball':
        return f'translate({t[:3]}) sphere(r = {t[3]});'
    if kind == 'outline':
        return f'translate([0, 0, {-FAR}]) linear_extrude({2 * FAR}) polygon({pairs(t)});'
    raise ValueError(kind)


def turn(a, b, c):
    """The turn that brings z to a direction."""
    if a == 0 and b == 0:
        return '' if c > 0 else 'rotate([180, 0, 0])'
    return f'rotate([0, {math.degrees(math.atan2(math.hypot(a, b), c))!r}, {math.degrees(math.atan2(b, a))!r}])'


def trimmed(p, seams=(0, 0)):
    """What a sheet keeps in front of a tool or behind it. `seams` are the angles for the sheet and the tool."""
    whole = getattr(p, 'whole', None) or sheet(p.sheet, p.s, seams[0])
    keep = common if p.keep in ('back', 'inside') else cut
    return keep(whole, tool(p.tool, p.t, seams[1]))


def beside(texts):
    return '\n'.join(f'translate([{BESIDE * i}, 0, 0]) {{ {text} }}' for i, text in enumerate(texts))


def scad_trimmed(given):
    """The text for OpenSCAD and the function for `scad_is`."""
    parts = scad_parts(given['sheet'], given['s'])
    axis = given['t'][3:6]
    if given['sheet'] == 'ball' and (given['tool'] == 'plane' or given['tool'] == 'drill_skin' and axis == [0, 0, 1]):
        # A ball looks the same from everywhere: its axis runs along that of the tool, and rings of its corners lie on
        # the borders of the cut
        x, y, z, a, b, c = given['t'][:6]
        if given['tool'] == 'plane':
            rings = [math.degrees(math.asin((x * a + y * b + z * c) / math.sqrt(a * a + b * b + c * c) / given['s'][0]))]
        else:
            high = math.degrees(math.acos(given['t'][6] / given['s'][0]))
            rings = [-high, high]
        ends = [-90, *rings, 90]
        steps = ', '.join(f'[for (i = [1 : n]) {low!r} + {high - low!r} * i / n]' for low, high in zip(ends, ends[1:]))
        text = f'''let (n = $fn / 4, a = concat([-90], {steps}))
            {turn(a, b, c)} rotate_extrude() polygon([for (x = a) {given['s'][0]} * [cos(x), sin(x)]]);'''
        parts = [(text, parts[0][1])]
    word = 'intersection' if given['keep'] in ('back', 'inside') else 'difference'
    knife = scad_tool(given['tool'], given['t'])
    # Where the cut leaves several pieces, one of them is inside of a block
    room = f"intersection() {{ {scad_tool('block', given['room'])}" if 'room' in given else '{'
    return beside(f'{room} {word}() {{ {text} {knife} }} }}' for text, _ in parts), skin_of(parts)


def side_of_tube(r, z0, h, start, end):
    """A part of the side of a cylinder about the z axis."""
    surface = gp_Cylinder(gp_Ax3(frame((0, 0, z0))), float(r))
    return BRepBuilderAPI_MakeFace(surface, math.radians(start), math.radians(end), 0.0, float(h)).Face()


def round_disc(r, z, up):
    return disc(r, (0, 0, z), (0, 0, up))


def ring_disc(outer, inner, z):
    """A flat ring."""
    def wire(r):
        return BRepBuilderAPI_MakeWire(BRepBuilderAPI_MakeEdge(gp_Circ(frame((0, 0, z)), float(r))).Edge()).Wire()
    maker = BRepBuilderAPI_MakeFace(wire(outer), True)
    maker.Add(TopoDS.Wire_s(wire(inner).Reversed()))
    return maker.Face()


def holed(x0, y0, x1, y1, x, y, r, z):
    """A rectangle with a round hole."""
    face = polygon([[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]])
    maker = BRepBuilderAPI_MakeFace(face)
    circle = BRepBuilderAPI_MakeEdge(gp_Circ(frame((x, y, z), (0, 0, -1)), float(r))).Edge()
    maker.Add(BRepBuilderAPI_MakeWire(circle).Wire())
    return maker.Face()


def solid(kind, s, seams=(0, 0)):
    """The bodies that are taken apart. `seams` is for a hole across a can, as in `trimmed`."""
    if kind == 'block':
        return box(s)
    if kind == 'can':
        return cylinder(*s)
    if kind == 'cone':
        return cone(*s)
    if kind == 'ball':
        return sphere(*s)
    if kind == 'ring':
        return torus(*s)
    if kind == 'pipe':
        return cut(cylinder(s[0], s[2]), cylinder(s[1], s[2] + 2, (0, 0, -1)))
    if kind == 'prism':
        return extrude(polygon(pairs(s[1:])), s[0])
    if kind == 'drilled':
        return cut(box(s[:3]), cylinder(s[5], s[2] + 2, (s[3], s[4], -1)))
    if kind == 'crossed':
        can = BRepPrimAPI_MakeCylinder(seam_at(seams[0]), float(s[0]), float(s[1])).Shape()
        return cut(can, tool('drill', [-2 * s[0], 0, s[1] / 2, 1, 0, 0, s[2], 4 * s[0]], seams[1]))
    raise ValueError(kind)


def scad_like(*sheets):
    """The same for faces beside each other. Where they stand does not matter to their area, and only that is said."""
    parts = [part for kind, s in sheets for part in scad_parts(kind, s)]
    count = skin_of(parts)
    return beside(text for text, _ in parts), lambda m: {'area': count(m)['area']}


def around(f, turn=2 * math.pi, count=4000):
    """The integral over a whole period: the mean of even steps is exact there."""
    return sum(f(turn * i / count) for i in range(count)) * turn / count


def windows(r, small):
    """The area that a drill across the axis cuts out of a tube on both sides."""
    return around(lambda t: 2 * r * (small * math.cos(t)) ** 2 / math.sqrt(r * r - (small * math.sin(t)) ** 2))


def bore(r, small):
    """The area of the wall that this drill leaves in a full bar."""
    return around(lambda t: 2 * small * math.sqrt(r * r - (small * math.sin(t)) ** 2))


def chosen(shape, points):
    """The faces of a merged body nearest to some points, and the others."""
    every = faces(occt.merged(shape))
    near = []
    for p in points:
        far = [occt.distances(f, [p])[0] for f in every]
        near.append(far.index(min(far)))
    return [every[i] for i in near], [f for i, f in enumerate(every) if i not in near]


def connected(shape):
    """The faces of a shape in groups that share edges, largest first."""
    links = TopTools_IndexedDataMapOfShapeListOfShape()
    TopExp.MapShapesAndAncestors_s(shape, TopAbs_EDGE, TopAbs_FACE, links)
    groups = [[f] for f in faces(shape)]
    for i in range(1, links.Extent() + 1):
        beside = list(links.FindFromIndex(i))
        touching = [g for g in groups if any(f.IsSame(o) for f in g for o in beside)]
        if len(touching) > 1:
            groups = [g for g in groups if g not in touching] + [sum(touching, [])]
    return sorted((compound(g) for g in groups), key=lambda c: -occt.surface_of(c).Mass())
