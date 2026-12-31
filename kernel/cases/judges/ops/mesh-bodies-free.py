# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Body from a mesh: smooth free surfaces laid over the skins that are no plane and no known round surface."""
from math import acos, cos, dist, pi, sin, sqrt
import struct

import numpy as np
from OCP import gp

from judge import Case
import occt as o

# Laid surfaces only come near the true skin. So the judges do not give sizes to be met to the last digit. The file says
# how large the true sizes are and how far ours may lie from them; every value here is by how much something lies
# beyond that, and has to be 0. This is the way of `curves_fit.py`.
#
# How far is allowed follows from the task alone:
#   T, the distance of our skin from the true one:  `within`, which the corners may lie beside it, and a quarter of
#      the sagitta s of the triangles. s is the largest  side * angle / 8  over the sides of the triangles, with the
#      angle between the true normals at its two ends. A skin that is between the corners no nearer than s / 4 would be
#      no better than the flat triangles of a mesh with sides half as long, and then there was no use in laying it.
#   volume:    area * T, the shell of that thickness.
#   box:       T on each side.
#   centre:    area * T * D / volume, with D half the diagonal of the box: the shell lies no farther from the centre.
#   moments:   area * T * D**2, the same way.
#   area:      area * (2 * k * T + (4 * T / L)**2 / 2), with k the largest  angle / side  (the curvature) and L the
#      median side: a skin moved by T changes by 2 * k * T of its area, and waves of the height T over half a side
#      lean by 4 * T / L at most.
# The judges have to meet the true sizes to a quarter of this, the corners of the mesh lie on the true skin, and the true
# skin passes through the sample points `on`.


# Meshes whose corners lie on the true surface, with the true normal of its face at each corner of a triangle

def unit(v):
    return v / np.linalg.norm(v)


def normal_of(f, u, v, h=1e-6):
    return unit(np.cross(f(u + h, v) - f(u - h, v), f(u, v + h) - f(u, v - h)))


class Skin:
    def __init__(self):
        self.points, self.tris, self.normals = [], [], []

    def add(self, p):
        self.points.append(np.array(p, dtype=float))
        return len(self.points) - 1

    def tri(self, corners, normals):
        self.tris.append(list(corners))
        self.normals.append(list(normals))

    def lid(self, ring, normal, up):
        """A flat end: all triangles meet in the middle of the ring, which runs counter-clockwise seen along z."""
        middle = self.add(sum(self.points[i] for i in ring) / len(ring))
        for i in range(len(ring)):
            a, b = ring[i], ring[(i + 1) % len(ring)]
            self.tri([middle, a, b] if up else [middle, b, a], [normal] * 3)


def ellipsoid(axes, rows):
    """Rows of triangles from the lower to the upper pole, twice as many around."""
    skin, around = Skin(), 2 * rows
    a = np.array(axes, dtype=float)
    low = skin.add((0, 0, -a[2]))
    ring = [[skin.add(a * (sin(pi * j / rows) * cos(2 * pi * i / around), sin(pi * j / rows) * sin(2 * pi * i / around),
                           -cos(pi * j / rows))) for i in range(around)] for j in range(1, rows)]
    high = skin.add((0, 0, a[2]))

    def tri(*c):
        skin.tri(c, [unit(skin.points[i] / a ** 2) for i in c])
    for i in range(around):
        k = (i + 1) % around
        tri(low, ring[0][k], ring[0][i])
        tri(high, ring[-1][i], ring[-1][k])
        for lower, upper in zip(ring, ring[1:]):
            tri(lower[i], lower[k], upper[k])
            tri(lower[i], upper[k], upper[i])
    return skin


def tube(f, around, rows, closed_along=False, lids=True):
    """The skin f(u, v), u and v from 0 to 1, closed along u. Its ends get flat lids, or it is closed along v too."""
    skin = Skin()
    levels = rows if closed_along else rows + 1
    ring = [[skin.add(f(i / around, j / rows)) for i in range(around)] for j in range(levels)]
    for j in range(rows):
        for i in range(around):
            corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
            numbers = [ring[y % levels][x % around] for x, y in corners]
            normals = [normal_of(f, x / around, y / rows) for x, y in corners]
            for t in ([0, 1, 2], [0, 2, 3]):
                skin.tri([numbers[k] for k in t], [normals[k] for k in t])
    if lids and not closed_along:
        skin.lid(ring[0], np.array([0.0, 0.0, -1.0]), False)
        skin.lid(ring[-1], np.array([0.0, 0.0, 1.0]), True)
    return skin


def dome(r, high, long, rows, around):
    """A rod of radius r and length `long` under half an ellipsoid of the height `high`."""
    skin = Skin()

    def circle(radius, z):
        return [skin.add((radius * cos(2 * pi * i / around), radius * sin(2 * pi * i / around), z))
                for i in range(around)]

    def band(a, b, na, nb):
        for i in range(around):
            k = (i + 1) % around
            skin.tri([a[i], a[k], b[k]], [na(a[i]), na(a[k]), nb(b[k])])
            skin.tri([a[i], b[k], b[i]], [na(a[i]), nb(b[k]), nb(b[i])])
    side = lambda i: unit(skin.points[i] * (1, 1, 0))
    egg = lambda i: unit((skin.points[i] - (0, 0, long)) / (r * r, r * r, high * high))
    foot, neck = circle(r, 0.0), circle(r, long)
    skin.lid(foot, np.array([0.0, 0.0, -1.0]), False)
    band(foot, neck, side, side)
    below = neck
    for j in range(1, rows):
        a = pi / 2 * j / rows
        ring = circle(r * cos(a), long + high * sin(a))
        band(below, ring, egg, egg)
        below = ring
    tip = skin.add((0, 0, long + high))
    for i in range(around):
        k = (i + 1) % around
        skin.tri([tip, below[i], below[k]], [egg(tip), egg(below[i]), egg(below[k])])
    return skin


def vase_at(u, v):
    r = 10 + 3 * sin(2 * pi * 32 * v / 40)
    return np.array([r * cos(2 * pi * u), 0.7 * r * sin(2 * pi * u), 32 * v])


def knob_at(u, v):
    r = (15 + 1.5 * cos(5 * 2 * pi * u)) * (1 + 0.1 * sin(pi * v))
    return np.array([r * cos(2 * pi * u), r * sin(2 * pi * u), 14 * v])


def oval_ring_at(u, v):
    """An upright oval of 4 by 6 mm around a circle of 20 mm; u runs around the circle."""
    r = 20 + 4 * cos(2 * pi * v)
    return np.array([r * cos(2 * pi * u), r * sin(2 * pi * u), 6 * sin(2 * pi * v)])


def wave(x, y):
    return 8 + 1.5 * sin(x / 7) * cos(y / 6)


def wave_normal(x, y):
    return unit(np.array([-1.5 / 7 * cos(x / 7) * cos(y / 6), 1.5 / 6 * sin(x / 7) * sin(y / 6), 1.0]))


def waved(count, top_only=False):
    """A plate of 40 by 30 mm with a waved top, `count` steps along x."""
    skin, rows = Skin(), count * 3 // 4
    low, top = {}, {}
    for j in range(rows + 1):
        for i in range(count + 1):
            x, y = 40 * i / count, 30 * j / rows
            if not top_only:
                low[i, j] = skin.add((x, y, 0))
            top[i, j] = skin.add((x, y, wave(x, y)))
    up = lambda k: wave_normal(skin.points[k][0], skin.points[k][1])
    down = np.array([0.0, 0.0, -1.0])
    for j in range(rows):
        for i in range(count):
            a, b, c, d = (i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)
            for t in ([a, b, c], [a, c, d]):
                numbers = [top[k] for k in t]
                skin.tri(numbers, [up(k) for k in numbers])
                if not top_only:
                    skin.tri([low[k] for k in t[::-1]], [down] * 3)
    if not top_only:
        ways = [([(i, 0) for i in range(count + 1)], (0, -1, 0)), ([(count, j) for j in range(rows + 1)], (1, 0, 0)),
                ([(i, rows) for i in range(count, -1, -1)], (0, 1, 0)),
                ([(0, j) for j in range(rows, -1, -1)], (-1, 0, 0))]
        for way, out in ways:
            n = np.array(out, dtype=float)
            for a, b in zip(way, way[1:]):
                skin.tri([low[a], low[b], top[b]], [n] * 3)
                skin.tri([low[a], top[b], top[a]], [n] * 3)
    return skin


# What the file says

def measures(skin, closed):
    """Volume, area, centre, box and moments as OpenCascade and OpenSCAD list them, of the flat triangles."""
    p = np.array(skin.points)
    a, b, c = np.moveaxis(p[np.array(skin.tris)], 1, 0)
    used = p[np.unique(np.array(skin.tris))]
    box = np.concatenate([used.min(axis=0), used.max(axis=0)])
    twice = np.linalg.norm(np.cross(b - a, c - a), axis=1)
    area = twice.sum() / 2
    if not closed:
        return {'area': area, 'box': box, 'centre': (twice[:, None] * (a + b + c) / 6).sum(axis=0) / area}
    six = np.einsum('ij,ij->i', a, np.cross(b, c))
    s = a + b + c
    volume = six.sum() / 6
    centre = (six[:, None] * s).sum(axis=0) / 24 / volume

    def second(i, j):
        total = (six * (a[:, i] * a[:, j] + b[:, i] * b[:, j] + c[:, i] * c[:, j] + s[:, i] * s[:, j])).sum() / 120
        return total - volume * centre[i] * centre[j]
    xx, yy, zz, xy, yz, zx = (second(*at) for at in ((0, 0), (1, 1), (2, 2), (0, 1), (1, 2), (2, 0)))
    return {'volume': volume, 'area': area, 'centre': centre, 'box': box,
            'inertia': np.array([yy + zz, zz + xx, xx + yy, -xy, -yz, -zx])}


def truth(make, closed=True):
    """The sizes of the true skin: two fine meshes of it, carried on to the one without facets."""
    one, two = measures(make(1), closed), measures(make(2), closed)
    return {k: (4 * two[k] - one[k]) / 3 for k in one}, make(2)


def allowances(skin, within, true, closed):
    sides, turns = [], []
    for t, n in zip(skin.tris, skin.normals):
        for i in range(3):
            a, b = skin.points[t[i]], skin.points[t[(i + 1) % 3]]
            sides.append(np.linalg.norm(b - a))
            turns.append(acos(max(-1.0, min(1.0, float(n[i] @ n[(i + 1) % 3])))))
    sides, turns = np.array(sides), np.array(turns)
    sag = float((sides * turns).max() / 8)
    curvature, usual = float((turns / sides).max()), float(np.median(sides))
    off = within + sag / 4
    area, far = float(true['area']), float(np.linalg.norm(true['box'][3:] - true['box'][:3])) / 2
    slack = {'off': off, 'box': off, 'area': area * (2 * curvature * off + (4 * off / usual) ** 2 / 2)}
    if closed:
        volume = float(true['volume'])
        slack.update(volume=area * off, centre=area * off * far / volume, inertia=area * off * far ** 2)
    else:
        slack['centre'] = off + far * slack['area'] / area
    return slack


def floats(x):
    return [float(v) for v in np.atleast_1d(x)]


def beyond(found, true, slack):
    return max(0.0, float(np.max(np.abs(np.atleast_1d(found) - np.atleast_1d(true)))) - slack)


# Judges

def over(found, p, distances=None, corners=None):
    """By how much a judge misses the true sizes of the file by more than a quarter of what we may."""
    given = {k: beyond(found[k], getattr(p, k), getattr(p, k + '_may') / 4) for k in p.sizes}
    if distances:
        given['points_over'] = max(0.0, max(distances(p.on)) - p.off_may / 4)
        given['corners_over'] = max(0.0, max(distances(corners)) - p.within / 4)
    return {k if k.endswith('_over') else k + '_over': v for k, v in given.items()}


def box_of(shape):
    """The box by the distances to planes far away. OpenCascade's own box of a stretched ball, a spline with weights, is
    up to 0.05 mm too large on a ball of 12 mm; the distance is exact."""
    far = 1000.0
    ends = []
    for side in (-1, 1):
        for k in range(3):
            low = [-far / 2] * 3
            low[k] = side * far - (1 if side < 0 else 0)
            size = [far] * 3
            size[k] = 1
            gap = o.distance(o.compound(o.faces(shape)), o.box(size, low))
            ends.append(side * (far - gap))
    return ends


def judged_by_occt(shape, closed=True):
    def judge(p):
        solid = shape(p)
        o.check(solid)
        found = dict(o.measure(solid), box=box_of(solid))
        return over(found, p, lambda points: o.distances(solid, points), p.points)
    return judge


def scad_of(skin):
    text = 'polyhedron([%s], [%s]);' % (
        ', '.join('[%r, %r, %r]' % tuple(float(x) for x in p) for p in skin.points),
        ', '.join('[%d, %d, %d]' % (a, c, b) for a, b, c in skin.tris))
    return lambda: text


def free_case(name, why, make, shape, within, what='body', bend=31, shape_points=None, closed=True, fine=(1, 2, 0),
              formula=None, **more):
    """`make(k)` is the mesh of the true skin: k = 0 the one that goes to us, 1 and 2 fine ones for the sizes, 3 the
    polyhedron of OpenSCAD."""
    given_skin = make(0)
    true, finest = truth(make, closed)
    slack = allowances(given_skin, within, true, closed)
    points = shape_points or [floats(p) for p in given_skin.points]
    used = sorted({i for t in finest.tris for i in t})
    on = [floats(finest.points[i]) for i in used[3::len(used) // 400 or 1]]
    params = dict(points=points, tris=given_skin.tris, what=what, within=within, bend=bend, on=on,
                  sizes=list(true), closed=int(closed), off_may=slack['off'])
    for key, value in true.items():
        params[key] = floats(value)
        params[key + '_may'] = slack[key]
    judges = {'occt': judged_by_occt(shape, closed)}
    if closed:
        def seen(m):
            return {k + '_over': beyond(getattr(m, k), true[k], slack[k] / 4) for k in true}
        judges.update(scad=scad_of(make(3)), scad_is=seen)
    else:
        judges.update(no_scad='OpenSCAD has no open surfaces')
    if formula:
        # The volume by hand, against the one in the file
        judges['formula'] = lambda p: {'volume_over': beyond(formula, p.volume, p.volume_may / 4)}
    return Case(name, why, params, **judges, **more)


def placed(skin, change, turn):
    """The same skin moved by `change`; `turn` moves its normals."""
    moved = Skin()
    moved.points = [change(p) for p in skin.points]
    moved.tris = skin.tris
    moved.normals = [[turn(n) for n in row] for row in skin.normals]
    return moved


THIRDS = np.array([[2, -1, 2], [2, 2, -1], [-1, 2, 2]]) / 3
CENTRE = np.array([3.0, -7.0, 11.0])
EGG = [6, 9, 12]
ROWS = {0: 24, 1: 128, 2: 256, 3: 56}


def egg(axes):
    return lambda k: ellipsoid(axes, ROWS[k])


def turned_egg(k):
    return placed(ellipsoid(EGG, ROWS[k]), lambda p: CENTRE + THIRDS @ p, lambda n: THIRDS @ n)


def short(x):
    return struct.unpack('<f', struct.pack('<f', x))[0]


def ellipsoid_shape(axes):
    def shape(_p):
        from OCP.BRepBuilderAPI import BRepBuilderAPI_GTransform
        stretch = gp.gp_GTrsf()
        for i in range(3):
            stretch.SetValue(i + 1, i + 1, float(axes[i]))
        return BRepBuilderAPI_GTransform(o.sphere(1), stretch, True).Shape()
    return shape


def turned_shape(p):
    change = gp.gp_Trsf()
    change.SetValues(*[x for i in range(3) for x in (*[float(v) for v in THIRDS[i]], float(CENTRE[i]))])
    return o.placed(ellipsoid_shape(EGG)(p), change)


def dome_shape(_p):
    head = o.common(o.moved(ellipsoid_shape([6, 6, 9])(None), (0, 0, 10)), o.box([14, 14, 10], (-7, -7, 10)))
    return o.join(o.cylinder(6, 10), head)


def lofted(wires):
    from OCP.BRepOffsetAPI import BRepOffsetAPI_ThruSections
    maker = BRepOffsetAPI_ThruSections(True, False, 1e-9)
    for w in wires:
        maker.AddWire(w)
    return o.done(maker, 'loft')


def wire(edge):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeWire
    return BRepBuilderAPI_MakeWire(edge).Wire()


def vase_shape(_p):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
    wires = []
    for j in range(65):
        x, z = vase_at(0, j / 64)[0], 32 * j / 64
        ring = gp.gp_Elips(o.frame((0, 0, z), (0, 0, 1), (1, 0, 0)), float(x), float(0.7 * x))
        wires.append(wire(BRepBuilderAPI_MakeEdge(ring).Edge()))
    return lofted(wires)


def knob_shape(_p):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
    from OCP.GeomAPI import GeomAPI_Interpolate
    from OCP.TColgp import TColgp_HArray1OfPnt
    wires = []
    for j in range(33):
        ring = TColgp_HArray1OfPnt(1, 240)
        for i in range(240):
            ring.SetValue(i + 1, o.spot(knob_at(i / 240, j / 32)))
        maker = GeomAPI_Interpolate(ring, True, 1e-9)
        maker.Perform()
        wires.append(wire(BRepBuilderAPI_MakeEdge(maker.Curve()).Edge()))
    return lofted(wires)


def wave_face():
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
    from OCP.GeomAbs import GeomAbs_C2
    from OCP.GeomAPI import GeomAPI_PointsToBSplineSurface
    from OCP.TColgp import TColgp_Array2OfPnt
    net = TColgp_Array2OfPnt(1, 81, 1, 61)
    for i in range(81):
        for j in range(61):
            net.SetValue(i + 1, j + 1, o.spot((i / 2, j / 2, wave(i / 2, j / 2))))
    surface = GeomAPI_PointsToBSplineSurface(net, 3, 8, GeomAbs_C2, 1e-7).Surface()
    return BRepBuilderAPI_MakeFace(surface, 1e-7).Face()


def plate_shape(_p):
    return o.common(o.extrude(wave_face(), (0, 0, -15)), o.box([40, 30, 20]))


def ring_shape(_p):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace
    # An ellipse in the plane of x and z with its long axis along z
    oval = gp.gp_Elips(o.frame((20, 0, 0), (0, 1, 0), (0, 0, 1)), 6.0, 4.0)
    face = BRepBuilderAPI_MakeFace(wire(BRepBuilderAPI_MakeEdge(oval).Edge()), True).Face()
    return o.revolve(face)


def rounded_points(skin):
    return [[short(float(x)) for x in p] for p in skin.points]


# Refused

def unsettled(_p):
    raise o.Refused('nothing settles the answer')


def fitting(p):
    """OpenCascade's own look at a shell whose faces share their edges: three faces at one side are refused."""
    from OCP.BRep import BRep_Builder
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeVertex,
                                    BRepBuilderAPI_MakeWire)
    from OCP.ShapeAnalysis import ShapeAnalysis_Shell
    from OCP.TopoDS import TopoDS, TopoDS_Shell
    vertices, edges = {}, {}

    def vertex(i):
        if i not in vertices:
            vertices[i] = BRepBuilderAPI_MakeVertex(o.spot(p.points[i])).Vertex()
        return vertices[i]
    skin, builder = TopoDS_Shell(), BRep_Builder()
    builder.MakeShell(skin)
    for t in p.tris:
        loop = BRepBuilderAPI_MakeWire()
        for k in range(3):
            a, b = int(t[k]), int(t[(k + 1) % 3])
            key = (min(a, b), max(a, b))
            if key not in edges:
                edges[key] = BRepBuilderAPI_MakeEdge(vertex(key[0]), vertex(key[1])).Edge()
            loop.Add(edges[key] if a < b else TopoDS.Edge_s(edges[key].Reversed()))
        q = [o.spot(p.points[int(i)]) for i in t]
        normal = gp.gp_Vec(q[0], q[1]).Crossed(gp.gp_Vec(q[0], q[2]))
        builder.Add(skin, BRepBuilderAPI_MakeFace(gp.gp_Pln(q[0], gp.gp_Dir(normal)), loop.Wire(), True).Face())
    look = ShapeAnalysis_Shell()
    look.LoadShells(skin)
    if look.CheckOrientedShells(skin, True) or look.HasBadEdges():
        raise o.Refused('the triangles do not fit together')
    return skin


def refused(name, why, skin, occt=unsettled, within=0.005, what='free', bend=34, points=None, tris=None):
    given = dict(points=points or [floats(p) for p in skin.points], tris=tris or skin.tris, what=what, within=within,
                 bend=bend)
    reason = 'only OpenCascade can refuse' if occt is not unsettled else 'nobody else takes this word'
    return Case(name, why, given, occt=occt, no_scad=reason, refused=True)


def vase(k):
    around, rows = {0: (48, 36), 1: (256, 256), 2: (512, 512), 3: (96, 64)}[k]
    return tube(vase_at, around, rows)


def knob(k):
    around, rows = {0: (120, 12), 1: (480, 128), 2: (960, 256), 3: (240, 24)}[k]
    return tube(knob_at, around, rows)


def oval_ring(k):
    long, across = {0: (60, 24), 1: (256, 128), 2: (512, 256), 3: (96, 48)}[k]
    return tube(oval_ring_at, long, across, closed_along=True)


def dome_at(k):
    rows, around = {0: (16, 48), 1: (128, 256), 2: (256, 512), 3: (24, 64)}[k]
    return dome(6, 9, 10, rows, around)


def plate(k):
    return waved({0: 40, 1: 240, 2: 480, 3: 48}[k])


def top(k):
    return waved({0: 40, 1: 240, 2: 480, 3: 48}[k], top_only=True)


ROUGH = [floats(p) for p in waved(24, top_only=False).points]
ROUGH = [[x, y, z + (0.4 if (i // 2) % 3 == 0 else -0.2) if i % 2 else z] for i, (x, y, z) in enumerate(ROUGH)]
SMALL_EGG = ellipsoid(EGG, 12)
FIN = waved(12)

CASES = [
    free_case('egg', 'An ellipsoid of three half axes: no known surface anywhere, closed all around.', egg(EGG),
              ellipsoid_shape(EGG), 0.01, what='free', bend=34, formula=4 / 3 * pi * 6 * 9 * 12),
    free_case('egg_turned', 'The same turned in space and moved away.', turned_egg, turned_shape, 0.01, what='free',
              bend=34, formula=4 / 3 * pi * 6 * 9 * 12),
    free_case('egg_of_24_bits', 'The egg with corners stored as in an STL file.', egg(EGG), ellipsoid_shape(EGG), 0.01,
              what='free', bend=34, shape_points=rounded_points(ellipsoid(EGG, ROWS[0])),
              formula=4 / 3 * pi * 6 * 9 * 12),
    free_case('small_egg', 'An egg of about 2 mm.', egg([0.6, 0.9, 1.2]), ellipsoid_shape([0.6, 0.9, 1.2]), 0.001,
              what='free', bend=34, formula=4 / 3 * pi * 0.6 * 0.9 * 1.2),
    free_case('large_egg', 'An egg of 240 mm.', egg([60, 90, 120]), ellipsoid_shape([60, 90, 120]), 0.05,
              what='free', bend=34, formula=4 / 3 * pi * 60 * 90 * 120),
    free_case('dome', 'Half an egg on a rod: a free surface goes over smoothly into a cylinder.', dome_at, dome_shape,
              0.01, formula=pi * 36 * (10 + 6)),
    free_case('vase', 'A bar whose elliptical section grows and shrinks along it, with flat ends.', vase, vase_shape,
              0.01),
    free_case('knob', 'A knob with five waves around and a little wider in the middle.', knob, knob_shape, 0.01,
              formula=pi * (225 + 1.5 * 1.5 / 2) * (1 + 0.2 * 2 / pi + 0.01 / 2) * 14),
    free_case('waved_plate', 'Five flat faces and one waved top.', plate, plate_shape, 0.005,
              formula=40 * 30 * 8 + 1.5 * 7 * (1 - cos(40 / 7)) * 6 * sin(30 / 6)),
    free_case('oval_ring', 'A ring with an oval section: a skin without end in two directions.', oval_ring,
              ring_shape, 0.01, what='free', bend=34, formula=2 * pi ** 2 * 20 * 4 * 6),
    free_case('open_wave', 'Only the waved top: a surface body with one border.', top, lambda _p: wave_face(), 0.005,
              what='free', bend=34, closed=False),
    refused('no_distance', 'A distance of 0 for the free surfaces.', SMALL_EGG, within=0),
    refused('less_than_nothing', 'A distance below 0 for the rest of a recognised body.', SMALL_EGG, within=-1,
            what='body', bend=31),
    refused('wide_angle', 'An angle of more than 90 degrees.', SMALL_EGG, within=0.01, bend=115),
    refused('three_at_a_side', 'A third triangle stands on one side: no skin.', FIN, occt=fitting,
            tris=FIN.tris + [[0, 2, 5]]),
    refused('rough', 'The points of the top scatter by 0.4 mm and may lie 0.0001 beside the skin: no smooth skin does.',
            waved(24), within=1e-4, bend=57, points=ROUGH),
]
