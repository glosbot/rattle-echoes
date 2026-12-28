# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Letters bent around a cylinder or a cone without stretching, raised from the face or cut into it.

OpenCascade gets the edges of every letter as curves in the parameters of its cylindrical or conical surfaces, on a
face and at the height beside it, with ruled walls between them. OpenSCAD has no way to bend a shape: it gets each
letter as a closed skin of triangles that this file makes, cut along the edges of the facets of the body and laid onto
them, and it joins that with the body or takes it away. The error of the facets falls with the square of their number.

The letters are read as in text_faces.py.
"""
import importlib.util
import math
import os

from judge import Case
from occt import common, cut, done, frame, join, moved

spec = importlib.util.spec_from_file_location('text_faces', os.path.join(os.path.dirname(__file__), 'text_faces.py'))
faces = importlib.util.module_from_spec(spec)
spec.loader.exec_module(faces)
SANS, DEJAVU, UNITS = faces.SANS, faces.DEJAVU, faces.UNITS


def plus(*v):
    return [sum(c) for c in zip(*v)]


def times(a, v):
    return [a * c for c in v]


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def axis_frame(axis, ref):
    a = faces.unit(axis)
    u = faces.unit(plus(ref, times(-dot(ref, a), a)))
    return a, u, cross(a, u)


class Wrap:
    """Where the flat point (u, v) goes. All lengths in millimetres, angles in radians."""

    def __init__(self, p):
        self.a, self.u, self.w = axis_frame(p['axis'], p['ref'])
        r1, r2, length = p['radii'][0], p['radii'][1], p['length']
        self.half = math.atan2(abs(r2 - r1), length)
        self.opens = 1 if r2 >= r1 else -1
        self.radius = r1 + (r2 - r1) * p['height'] / length
        theta = math.radians(p['angle'])
        ray = plus(times(math.cos(theta), self.u), times(math.sin(theta), self.w))
        around = plus(times(-math.sin(theta), self.u), times(math.cos(theta), self.w))
        up = plus(times(math.sin(self.half) * self.opens, ray), times(math.cos(self.half), self.a))
        out = plus(times(math.cos(self.half), ray), times(-math.sin(self.half) * self.opens, self.a))
        side = -1 if p['inner'] else 1
        normal = times(side, out)
        beta = math.radians(p['slant'])
        x = plus(times(math.cos(beta) * side, around), times(math.sin(beta), up))
        y = cross(normal, x)
        self.point = plus(p['origin'], times(p['height'], self.a), times(self.radius, ray))
        self.direction = x
        away = times(self.opens, up) if self.half else up
        self.x = (dot(x, around), dot(x, away))
        self.y = (dot(y, around), dot(y, away))
        self.theta, self.h0 = theta, p['height']
        self.far = self.radius / math.sin(self.half) if self.half else None
        # The way from the face to the height beside it, along the normal that points away from the axis
        self.rise = side * (p['h'] if p['relief'] == 'raised' else -p['h'])

    def flat(self, u, v):
        return u * self.x[0] + v * self.y[0], u * self.x[1] + v * self.y[1]

    def roll(self, u, v):
        """(angle, height above the face's own zero): along the axis on a cylinder, along the wall on a cone."""
        s, t = self.flat(u, v)
        if not self.half:
            return self.theta + s / self.radius, self.h0 + t
        q = (self.far + t, s)
        return (self.theta + math.atan2(q[1], q[0]) / math.sin(self.half),
                (math.hypot(*q) - self.far) * self.opens)

    def surface(self, offset):
        """The surface at this distance from the face, away from the axis."""
        from OCP.Geom import Geom_ConicalSurface, Geom_CylindricalSurface
        from OCP.gp import gp_Ax3, gp_Dir, gp_Pnt
        def place(origin):
            return gp_Ax3(gp_Pnt(*origin), gp_Dir(*self.a), gp_Dir(*self.u))
        if not self.half:
            if self.radius + offset <= 0:
                from occt import Refused
                raise Refused('the height passes the axis')
            return Geom_CylindricalSurface(place(self.origin), self.radius + offset)
        shift = plus(self.origin, times(self.h0 - offset * math.sin(self.half) * self.opens, self.a))
        return Geom_ConicalSurface(place(shift), self.half * self.opens, self.radius + offset * math.cos(self.half))


def wrap_of(p):
    w = Wrap(p if isinstance(p, dict) else vars(p))
    w.origin = (p if isinstance(p, dict) else vars(p))['origin']
    return w


def poles(edge):
    """The points of the Bezier curve or of the line of an edge of a flat letter."""
    from OCP.BRepAdaptor import BRepAdaptor_Curve
    from OCP.GeomAbs import GeomAbs_Line
    from OCP.TopAbs import TopAbs_REVERSED
    curve = BRepAdaptor_Curve(edge)
    if curve.GetType() == GeomAbs_Line:
        ends = [curve.Value(t) for t in (curve.FirstParameter(), curve.LastParameter())]
        found = [(q.X(), q.Y()) for q in ends]
    else:
        bezier = curve.Bezier()
        found = [(bezier.Pole(i).X(), bezier.Pole(i).Y()) for i in range(1, bezier.NbPoles() + 1)]
    return found[::-1] if edge.Orientation() == TopAbs_REVERSED else found


def drawn(w, points):
    """The curve in the parameters of the surfaces that a flat Bezier curve becomes."""
    from OCP.Geom2d import Geom2d_BezierCurve
    from OCP.Geom2dAPI import Geom2dAPI_Interpolate
    from OCP.TColgp import TColgp_Array1OfPnt2d, TColgp_HArray1OfPnt2d
    from OCP.TColStd import TColStd_HArray1OfReal
    from OCP.gp import gp_Pnt2d, gp_Vec2d
    if not w.half:                  # rolling up a cylinder stretches nothing: the points of the curve move with it
        array = TColgp_Array1OfPnt2d(1, len(points))
        for i, p in enumerate(points):
            array.SetValue(i + 1, gp_Pnt2d(*w.roll(*p)))
        return Geom2d_BezierCurve(array), 0.0, 1.0
    def at(t):
        q = [list(p) for p in points]
        while len(q) > 1:
            q = [[(1 - t) * a + t * b for a, b in zip(q[i], q[i + 1])] for i in range(len(q) - 1)]
        return w.roll(*q[0])
    n = 48
    array, params = TColgp_HArray1OfPnt2d(1, n + 1), TColStd_HArray1OfReal(1, n + 1)
    for i in range(n + 1):
        array.SetValue(i + 1, gp_Pnt2d(*at(i / n)))
        params.SetValue(i + 1, i / n)
    maker = Geom2dAPI_Interpolate(array, params, False, 1e-9)
    e = 1e-6
    ways = [gp_Vec2d(*[(b - a) / e for a, b in zip(at(0), at(e))]),
            gp_Vec2d(*[(b - a) / e for a, b in zip(at(1 - e), at(1))])]
    maker.Load(ways[0], ways[1], False)
    maker.Perform()
    return maker.Curve(), 0.0, 1.0


def loop_solid(w, wire, face):
    """The solid of one contour of a letter: what lies between the two surfaces and inside it."""
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeSolid,
                                    BRepBuilderAPI_MakeWire, BRepBuilderAPI_Sewing)
    from OCP.BRepFill import BRepFill
    from OCP.BRepLib import BRepLib
    from OCP.BRepTools import BRepTools_WireExplorer
    from OCP.ShapeFix import ShapeFix_Face, ShapeFix_Solid
    from OCP.TopAbs import TopAbs_SHELL
    from OCP.TopExp import TopExp_Explorer
    from OCP.TopoDS import TopoDS
    walk, pieces = BRepTools_WireExplorer(wire, face), []
    while walk.More():
        pieces.append(poles(walk.Current()))
        walk.Next()
    low, high = w.surface(0.0), w.surface(w.rise)
    curves = [drawn(w, p) for p in pieces]
    sewing = BRepBuilderAPI_Sewing(1e-6)
    wires = [BRepBuilderAPI_MakeWire() for _ in range(2)]
    for curve, first, last in curves:
        both = []
        for k, surface in enumerate((low, high)):
            edge = BRepBuilderAPI_MakeEdge(curve, surface, first, last).Edge()
            BRepLib.BuildCurves3d_s(edge)
            wires[k].Add(edge)
            both.append(edge)
        sewing.Add(BRepFill.Face_s(*both))
    for surface, maker in zip((low, high), wires):
        cap = BRepBuilderAPI_MakeFace(surface, maker.Wire(), True).Face()
        fix = ShapeFix_Face(cap)
        fix.Perform()
        sewing.Add(fix.Face())
    sewing.Perform()
    shell = TopExp_Explorer(sewing.SewedShape(), TopAbs_SHELL)
    solid = BRepBuilderAPI_MakeSolid(TopoDS.Shell_s(shell.Current())).Solid()
    fix = ShapeFix_Solid(solid)
    fix.Perform()
    return fix.Solid()


def letter_solids(p):
    from OCP.BRepTools import BRepTools
    from OCP.TopAbs import TopAbs_FACE, TopAbs_WIRE
    from OCP.TopExp import TopExp_Explorer
    from OCP.TopoDS import TopoDS
    w = wrap_of(p)
    for shape in faces.flat_letters(p.font, p.codes, p.em, p.xs):
        walk = TopExp_Explorer(shape, TopAbs_FACE)
        while walk.More():
            face = TopoDS.Face_s(walk.Current())
            walk.Next()
            outer = BRepTools.OuterWire_s(face)
            solid = loop_solid(w, outer, face)
            wires = TopExp_Explorer(face, TopAbs_WIRE)
            while wires.More():
                wire = TopoDS.Wire_s(wires.Current())
                wires.Next()
                if not wire.IsSame(outer):
                    solid = cut(solid, loop_solid(w, wire, face))
            yield solid


def built(p):
    from OCP.BRepPrimAPI import BRepPrimAPI_MakeCone, BRepPrimAPI_MakeCylinder
    a, u, _ = axis_frame(p.axis, p.ref)
    place = frame(p.origin, a, u)
    r1, r2 = p.radii
    if r1 != r2:
        return BRepPrimAPI_MakeCone(place, r1, r2, p.length).Shape()
    body = BRepPrimAPI_MakeCylinder(place, r1 if not p.inner else r1 + p.wall, p.length).Shape()
    if p.inner:
        body = cut(body, BRepPrimAPI_MakeCylinder(place, r1, p.length).Shape())
    return body


def wrapped(p):
    result = built(p)
    for tool in letter_solids(p):
        result = join(result, tool) if p.relief == 'raised' else cut(result, tool)
    return result


def refused_case(p):
    """What OpenCascade refuses by itself: no height, a surface behind the axis, or a tool that crosses itself."""
    from occt import Refused
    if not p.h > 0:
        from occt import extrude
        for face in faces.flat_letters(p.font, p.codes, p.em, p.xs):
            try:
                extrude(face, p.h)
            except Exception as error:
                raise Refused(type(error).__name__) from None
    try:
        tools = list(letter_solids(p))
    except Exception as error:
        raise Refused(type(error).__name__) from None
    from occt import compound
    return compound(tools)


def meshed(loops):
    """Triangles that fill what lies inside an odd number of loops, with no corner of one on the side of another.

    The plane is cut into upright slabs at every corner and every given line; in a slab the sides do not cross.
    """
    loops, lines = loops
    # OpenSCAD moves corners to a grid of 1/1048576 mm: what is closer than that becomes one here
    def snapped(values):
        found, last = {}, None
        for v in sorted(values):
            if last is None or v - last > 3e-6:
                last = v
            found[v] = last
        return found
    low_x, high_x = min(x for l in loops for x, _ in l), max(x for l in loops for x, _ in l)
    lines = [t for t in lines if low_x < t < high_x]
    to_x = snapped([x for l in loops for x, _ in l] + lines)
    to_y = snapped([y for l in loops for _, y in l])
    loops = [[(to_x[x], to_y[y]) for x, y in loop] for loop in loops]
    lines = [to_x[t] for t in lines]
    sides = [(a, b) if a[0] < b[0] else (b, a) for loop in loops for a, b in zip(loop, loop[1:] + loop[:1])
             if a[0] != b[0]]
    xs = sorted({x for loop in loops for x, _ in loop} | set(lines))
    on_line, slabs = {x: set() for x in xs}, []
    for loop in loops:
        for x, y in loop:
            on_line[x].add(round(y, 10))
    for a, b in zip(xs, xs[1:]):
        def at(side, x):
            (x0, y0), (x1, y1) = side
            return round(y0 if x == x0 else y1 if x == x1 else y0 + (y1 - y0) * (x - x0) / (x1 - x0), 10)
        def near(x, y):
            return next((v for v in on_line[x] if abs(v - y) <= 3e-6), y)
        across = sorted(((at(q, a), at(q, b)) for q in sides if q[0][0] <= a and q[1][0] >= b), key=sum)
        across = [(near(a, p), near(b, q)) for p, q in across]
        for low, high in zip(across[::2], across[1::2]):
            low, high = [(near(a, e[0]), near(b, e[1])) for e in (low, high)]
            on_line[a].update((low[0], high[0]))
            on_line[b].update((low[1], high[1]))
            slabs.append((a, b, low, high))
    triangles = []
    for a, b, low, high in slabs:
        ring = [(a, low[0])]
        ring += [(b, y) for y in sorted(on_line[b]) if low[1] <= y <= high[1]]
        ring += [(a, y) for y in sorted(on_line[a], reverse=True) if low[0] < y <= high[0]]
        ring = [q for i, q in enumerate(ring) if q != ring[i - 1]]
        if len(ring) > 2:
            middle = (sum(q[0] for q in ring) / len(ring), sum(q[1] for q in ring) / len(ring))
            triangles += [(middle, q, ring[(i + 1) % len(ring)]) for i, q in enumerate(ring)]
    return triangles


class Faceted:
    """The letters as closed skins of triangles on a cylinder or cone with `n` facets around."""

    def __init__(self, p, n):
        self.p, self.n = p, n
        self.w = wrap_of(p)
        self.a, self.u, self.v = axis_frame(p['axis'], p['ref'])
        r1, r2 = p['radii']
        self.apex = r1 * p['length'] / (r1 - r2) if r1 != r2 else None
        self.opens = 1 if r2 >= r1 else -1

    def flat_loops(self, code, x):
        """The contours of one letter as (angle, height) or (angle, distance from the tip)."""
        p, w, found = self.p, self.w, []
        sides = max(2, self.n // 4)
        for contour in faces.outline(p['font'], int(code)):
            loop = []
            for piece in faces.pieces(contour):
                q = [(x + px * p['em'] / UNITS, py * p['em'] / UNITS) for px, py in piece]
                # On a cone a straight side bends when it is rolled up
                count = sides if len(q) == 3 or w.half else 1
                for i in range(count):
                    t = i / count
                    mix = ([(1 - t) ** 2, 2 * t * (1 - t), t * t] if len(q) == 3 else [1 - t, t])
                    u, v = [sum(m * c[k] for m, c in zip(mix, q)) for k in (0, 1)]
                    s, along = w.flat(u, v)
                    if w.half:
                        angle = w.theta + math.atan2(s, w.far + along) / math.sin(w.half)
                        loop.append((angle, math.hypot(w.far + along, s)))
                    else:
                        loop.append((w.theta + s / w.radius, w.h0 + along))
            found.append([(round(a, 12), round(b, 10)) for a, b in loop])
        return found

    def place(self, angle, y, off):
        """On the facet at this angle, `off` millimetres from the face, away from the axis."""
        step = 2 * math.pi / self.n
        k = math.floor(angle / step + 1e-9)
        part = angle / step - k
        ray = [0.0, 0.0, 0.0]
        for turn, share in ((k, 1 - part), (k + 1, part)):
            ray = plus(ray, times(share, plus(times(math.cos(turn * step), self.u), times(math.sin(turn * step), self.v))))
        if self.apex is None:
            return plus(self.p['origin'], times(y, self.a), times(self.p['radii'][0] + off, ray))
        half = self.w.half
        height = self.apex + self.opens * (y * math.cos(half) - off * math.sin(half))
        return plus(self.p['origin'], times(height, self.a), times(y * math.sin(half) + off * math.cos(half), ray))

    def skin(self, code, x):
        rise, eps = self.w.rise, 1e-3 * self.w.radius
        offs = (-eps, rise) if rise > 0 else (rise, eps)
        step = 2 * math.pi / self.n
        loops = self.flat_loops(code, x)
        angles = [a for loop in loops for a, _ in loop]
        # Finer than the facets: a slanted wall is twisted, and its triangles follow it the better the narrower they are
        lines = [round(k * step / 4, 12)
                 for k in range(4 * math.floor(min(angles) / step), 4 * math.ceil(max(angles) / step) + 1)]
        triangles = meshed((loops, lines))
        numbers, points, found = {}, [], []
        def number(q, k):
            key = (round(q[0], 9), round(q[1], 8), k)
            if key not in numbers:
                numbers[key] = len(points)
                points.append(self.place(q[0], q[1], offs[k]))
            return numbers[key]
        directed = set()
        for t in triangles:
            found.append([number(q, 1) for q in t])
            found.append([number(q, 0) for q in t][::-1])
            keys = [(round(q[0], 9), round(q[1], 8)) for q in t]
            for i in range(3):
                directed.add((keys[i], keys[(i + 1) % 3]))
        for a, b in directed:
            if (b, a) not in directed:
                one, two = [[numbers[(q[0], q[1], k)] for q in (a, b)] for k in (0, 1)]
                # Around the middle of the wall, so that a twisted one is off to both sides alike
                middle = len(points)
                points.append(self.place((a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (offs[0] + offs[1]) / 2))
                ring = [one[0], one[1], two[1], two[0]]
                found += [[ring[i], ring[(i + 1) % 4], middle] for i in range(4)]
        six = sum(dot(points[i], cross(points[j], points[k])) for i, j, k in found)
        if six > 0:             # OpenSCAD wants the corners clockwise seen from outside
            found = [f[::-1] for f in found]
        return points, found


def scad(p):
    a, u, v = axis_frame(p['axis'], p['ref'])
    text = ['au = %r; uu = %r; vu = %r;' % (a, u, v), 'module letters() {']
    for n in p['fn']:
        mesh = Faceted(p, n)
        text.append('    if ($fn == %d) {' % n)
        for code, x in zip(p['codes'], p['xs']):
            points, found = mesh.skin(code, x)
            text.append('        polyhedron(%r, %r, convexity = 10);' % (points, found))
        text.append('    }')
    text.append('}')
    return '\n'.join(text) + '''
module tube(r1, r2, h, z = 0) {
    multmatrix([[uu[0], vu[0], au[0], origin[0] + z * au[0]], [uu[1], vu[1], au[1], origin[1] + z * au[1]],
                [uu[2], vu[2], au[2], origin[2] + z * au[2]]]) cylinder(r1 = r1, r2 = r2, h = h);
}
module solid() {
    if (inner) difference() { tube(radii[0] + wall, radii[0] + wall, length); tube(radii[0], radii[0], length + 2, -1); }
    else tube(radii[0], radii[1], length);
}
if (relief == "raised") union() { solid(); letters(); }
else difference() { solid(); letters(); }
'''


def flat_area(p):
    from occt import surface_of
    return sum(surface_of(f).Mass() for f in faces.flat_letters(p.font, p.codes, p.em, p.xs))


def over_distance(p):
    """The integral of 1 / (distance to the tip of the unrolled cone) over the letters."""
    from OCP.BRep import BRep_Tool
    from OCP.BRepMesh import BRepMesh_IncrementalMesh
    from OCP.TopAbs import TopAbs_FACE
    from OCP.TopLoc import TopLoc_Location
    from occt import parts
    w, total = wrap_of(p), 0.0
    for shape in faces.flat_letters(p.font, p.codes, p.em, p.xs):
        BRepMesh_IncrementalMesh(shape, 2e-5 * p.em, False, 0.02)
        for face in parts(shape, TopAbs_FACE):
            net = BRep_Tool.Triangulation_s(face, TopLoc_Location())
            for i in range(1, net.NbTriangles() + 1):
                c = [net.Node(k) for k in net.Triangle(i).Get()]
                c = [w.flat(q.X(), q.Y()) for q in c]
                area = abs((c[1][0] - c[0][0]) * (c[2][1] - c[0][1]) - (c[1][1] - c[0][1]) * (c[2][0] - c[0][0])) / 2
                for k in range(3):      # the middles of the three sides, right to the second power
                    s, t = [(c[k][i] + c[(k + 1) % 3][i]) / 2 for i in range(2)]
                    total += area / 3 / math.hypot(w.far + t, s)
    return total


def volume(p):
    """A h (1 + h / 2R) for letters outwards of a cylinder, A h (1 - h / 2R) inwards; on a cone 1/R changes."""
    w, (r1, r2) = wrap_of(p), p.radii
    area = flat_area(p)
    h = abs(w.rise)
    sign = 1 if w.rise > 0 else -1
    bent = (math.cos(w.half) / math.sin(w.half) * over_distance(p)) if w.half else area / w.radius
    letters = area * h + sign * h * h / 2 * bent
    if r1 != r2:
        whole = math.pi * p.length / 3 * (r1 * r1 + r1 * r2 + r2 * r2)
    else:
        whole = math.pi * p.length * (((r1 + p.wall) ** 2 - r1 ** 2) if p.inner else r1 ** 2)
    return {'volume': whole + (letters if p.relief == 'raised' else -letters)}


def case(name, why, *, refused=False, formula=True, font=SANS, fn=(48, 96, 192), **given):
    p = dict(font=font, codes=[65], em=8.0, xs=[0.0], h=0.8, relief='raised', origin=[0.0, 0.0, 0.0],
             axis=[0.0, 0.0, 1.0], ref=[1.0, 0.0, 0.0], radii=[10.0, 10.0], length=30.0, height=12.0, angle=0.0,
             slant=0.0, inner=False, wall=3.0)
    p.update(given)
    p['codes'] = [ord(c) for c in p['codes']] if isinstance(p['codes'], str) else p['codes']
    if p['h'] > 0 and not refused:
        w = wrap_of(p)
        p['point'], p['direction'] = w.point, w.direction
    else:
        theta = math.radians(p['angle'])
        a, u, v = axis_frame(p['axis'], p['ref'])
        ray = plus(times(math.cos(theta), u), times(math.sin(theta), v))
        p['point'] = plus(p['origin'], times(p['height'], a), times(p['radii'][0], ray))
        p['direction'] = plus(times(-math.sin(theta), u), times(math.cos(theta), v))
    return Case(name, why, p, occt=refused_case if refused else wrapped,
                scad=None if refused else scad(dict(p, fn=fn)), refused=refused, fn=fn,
                formula=volume if formula and not refused else None)


CASES = [
    case('raised', 'Letters with holes raised from a rod.', codes='Ab8', xs=[0.0, 5.5, 10.5]),
    case('cut', 'Letters cut into a rod.', codes='Ro', xs=[0.0, 6.5], relief='cut'),
    case('dots_and_holes', 'An i with its dot, a per cent sign and a B with two holes.',
         codes='i%B', xs=[0.0, 3.0, 11.0], font=DEJAVU, h=0.5),
    # Where the rod reaches farthest along x, y and z lies on a corner of its facets
    case('tilted_away', 'A tilted rod away from the origin.', codes='Se', xs=[0.0, 6.0], origin=[60.0, -40.0, 25.0],
         axis=[0.6, 0.0, 0.8], ref=[0.0, 1.0, 0.0], angle=70.0,
         fn=(24, 48, 96)),
    case('aslant', 'Letters that read at 30 degrees to the way around: straight sides become helices.',
         codes='HT', xs=[0.0, 6.0], slant=30.0,
         ref=[-1.0, 0.0, 0.0], angle=180.0),     # the seam of OpenCascade's rod lies behind, away from the letters
    case('along_the_axis', 'Letters that read along the axis.', codes='EL', xs=[0.0, 6.0], slant=90.0, height=8.0,
         relief='cut'),
    case('bore_raised', 'Letters that stand into a bore.', codes='Gq', xs=[0.0, 6.5], inner=True, angle=90.0),
    case('bore_cut', 'Letters cut into the wall of a bore.', codes='Gq', xs=[0.0, 6.5], inner=True, relief='cut'),
    case('touching_rim', 'The feet of the letters lie on the rim of the rod.', codes='HI', xs=[0.0, 6.5], height=0.0),
    case('nearly_around', 'A text that leaves a small gap once around a thin rod.', codes='MNW', xs=[0.0, 7.0, 14.0],
         radii=[4.0, 4.0]),
    case('tiny_on_huge', 'Letters of 2 mm on a rod of 100 mm radius.', codes='LI', xs=[0.0, 1.5], em=2.0, h=0.1,
         radii=[100.0, 100.0], length=20.0, height=8.0, angle=-0.2),
    case('cone_raised', 'Letters raised from a cone that narrows upwards.', codes='Ok', xs=[0.0, 6.5],
         radii=[14.0, 7.0], length=24.0, height=8.0),
    case('cone_cut', 'Letters cut into a cone that widens upwards.', codes='Da', xs=[0.0, 6.5], relief='cut',
         radii=[7.0, 14.0], length=24.0, height=12.0),
    case('cone_aslant', 'Slanted letters on a steep cone.', codes='Vx', xs=[0.0, 6.0], slant=-25.0,
         radii=[16.0, 4.0], length=14.0, height=6.5, angle=140.0),
    case('zero_height', 'Letters without height are refused.', h=0.0, refused=True),
    case('past_the_axis', 'A cut deeper than the radius is refused.', relief='cut', h=11.0, refused=True),
    case('twice_around', 'A text longer than once around would overlap itself.', codes='WWWW',
         xs=[0.0, 8.0, 16.0, 24.0], radii=[3.0, 3.0], refused=True),
]
