# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Body from a mesh: planes, cylinders, cones, balls and rings recognised with their sizes and joined at exact edges."""
from math import atan2, cos, pi, radians, sin, sqrt
import struct

from OCP import gp

from judge import Case
import occt as o

# Our side reads only `points`, `tris`, `near`, `bend` (degrees) and `rest`. The triangles are written here, with every
# corner on the exact surfaces. The judges build the body that was meant from its sizes.


# Triangulations

def circle(r, n, x=0.0, y=0.0):
    return [(x + r * cos(2 * pi * i / n), y + r * sin(2 * pi * i / n)) for i in range(n)]


def arc(x, y, r, start, end, n):
    """n steps from the angle `start` to `end`, in degrees, both ends included."""
    return [(x + r * cos(radians(start + (end - start) * i / n)), y + r * sin(radians(start + (end - start) * i / n)))
            for i in range(n + 1)]


def turn_of(a, b, c):
    return (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])


def area_of(loop):
    return sum(a[0] * b[1] - a[1] * b[0] for a, b in zip(loop, loop[1:] + loop[:1])) / 2


def within(p, a, b, c):
    return all(turn_of(u, v, p) >= -1e-12 for u, v in ((a, b), (b, c), (c, a)))


def crosses(a, b, c, d):
    return turn_of(a, b, c) * turn_of(a, b, d) < 0 and turn_of(c, d, a) * turn_of(c, d, b) < 0


def ears(flat, loops):
    """Triangles of a flat area. `flat` is the list of its points; the first loop of numbers runs counter-clockwise, the
    loops of the holes clockwise. Every hole is first tied to the outer loop, then ears are cut off."""
    outer = list(loops[0])
    holes = sorted(loops[1:], key=lambda h: -max(flat[i][0] for i in h))
    for n, hole in enumerate(holes):
        sides = [(loop[i - 1], loop[i]) for loop in [outer, *holes[n:]] for i in range(len(loop))]
        ties = sorted(((flat[a][0] - flat[b][0]) ** 2 + (flat[a][1] - flat[b][1]) ** 2, a, b)
                      for a in set(outer) for b in hole)
        a, b = next((a, b) for _d, a, b in ties
                    if not any(crosses(flat[a], flat[b], flat[u], flat[v]) for u, v in sides
                               if not {a, b} & {u, v}))
        # The corner `a` may stand twice in the loop after an earlier tie; take the one that looks towards `b`.
        def looks(k):
            u, v, w, p = flat[outer[k - 1]], flat[outer[k]], flat[outer[(k + 1) % len(outer)]], flat[b]
            left, right = turn_of(u, v, p) > 0, turn_of(v, w, p) > 0
            return (left and right) if turn_of(u, v, w) >= 0 else (left or right)
        at = next(k for k in range(len(outer)) if outer[k] == a and looks(k))
        start = hole.index(b)
        outer[at:at + 1] = [a, *hole[start:], *hole[:start], b, a]
    found = []
    while len(outer) > 2:
        for k in range(len(outer)):
            i, j, m = outer[k - 1], outer[k], outer[(k + 1) % len(outer)]
            a, b, c = flat[i], flat[j], flat[m]
            if turn_of(a, b, c) <= 1e-9:
                continue
            if any(within(flat[p], a, b, c) for p in outer if p not in (i, j, m)):
                continue
            found.append([i, j, m])
            del outer[k]
            break
        else:
            raise ValueError('no ear is left')
    whole = sum(area_of([flat[i] for i in loop]) for loop in loops)
    assert abs(sum(turn_of(*[flat[i] for i in t]) / 2 for t in found) - whole) < 1e-9 * abs(whole)
    return found


def closed(points, triangles):
    """Every side of a triangle is run once each way; this checks the meshes written here."""
    sides = [(t[k], t[(k + 1) % 3]) for t in triangles for k in range(3)]
    assert len(set(sides)) == len(sides) and all((b, a) in set(sides) for a, b in sides), 'the mesh is open'
    six = sum(sum(points[a][k] * (points[b][(k + 1) % 3] * points[c][(k + 2) % 3] -
                                  points[b][(k + 2) % 3] * points[c][(k + 1) % 3]) for k in range(3))
              for a, b, c in triangles)
    assert six > 0, 'the mesh looks inwards'
    return points, triangles


def turned(profile, n, angle=360):
    """The body between the circles that the corners (r, z) of an outline run about the z axis. The outline runs
    counter-clockwise; `n` steps lead over `angle` degrees."""
    full = angle == 360
    around = n if full else n + 1
    points, numbers = [], {}

    def at(i, j):
        j %= len(profile)
        r, z = profile[j]
        i = 0 if r == 0 else i % around
        if (i, j) not in numbers:
            numbers[i, j] = len(points)
            a = radians(angle) * i / n
            points.append([r * cos(a), r * sin(a), float(z)])
        return numbers[i, j]
    triangles = []
    for i in range(n):
        for j in range(len(profile)):
            a, b, c, d = at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)
            triangles += [t for t in ([a, b, c], [a, c, d]) if len(set(t)) == 3]
    if not full:
        cap = ears(profile, [list(range(len(profile)))])
        triangles += [[at(0, j) for j in t] for t in cap]
        triangles += [[at(n, j) for j in reversed(t)] for t in cap]
    return closed(points, triangles)


def layered(levels):
    """A body over z. `levels` is a list of (z, loops); the loops of all levels have as many points each, the first one
    counter-clockwise, the holes clockwise. Walls join a loop with the one of the next level; the ends are flat."""
    points, rows = [], []
    for z, loops in levels:
        row = []
        for loop in loops:
            row.append(list(range(len(points), len(points) + len(loop))))
            points += [[x, y, float(z)] for x, y in loop]
        rows.append(row)
    triangles = []
    for low, high in zip(rows, rows[1:]):
        for a, b in zip(low, high):
            for i in range(len(a)):
                j = (i + 1) % len(a)
                triangles += [[a[i], a[j], b[j]], [a[i], b[j], b[i]]]
    for row, level, up in ((rows[0], levels[0], False), (rows[-1], levels[-1], True)):
        flat = [p for loop in level[1] for p in loop]
        first = row[0][0]
        for t in ears(flat, [[i - first for i in loop] for loop in row]):
            triangles.append([first + i for i in (t if up else t[::-1])])
    return closed(points, triangles)


def hole(r, n, x=0.0, y=0.0):
    return circle(r, n, x, y)[::-1]


def rectangle(w, d):
    return [(-w / 2, -d / 2), (w / 2, -d / 2), (w / 2, d / 2), (-w / 2, d / 2)]


def rounded(w, d, r, n):
    x, y = w / 2 - r, d / 2 - r
    return arc(x, -y, r, -90, 0, n) + arc(x, y, r, 0, 90, n) + arc(-x, y, r, 90, 180, n) + \
        arc(-x, -y, r, 180, 270, n)


def ball_profile(r, n, low=0.0, high=0.0, start=-90, end=90):
    found = arc(0.0, 0.0, r, start, end, n)
    return [(0.0 if abs(x) < 1e-9 * r else x, y) for x, y in found]


def short(x):
    return struct.unpack('<f', struct.pack('<f', x))[0]


def placed_points(points, m, d, centre):
    return [[centre[i] + sum(m[3 * i + k] * p[k] for k in range(3)) / d for i in range(3)] for p in points]


# Judges

def move(shape, m, d, centre):
    change = gp.gp_Trsf()
    change.SetValues(*[x for i in range(3) for x in (*[m[3 * i + k] / d for k in range(3)], centre[i])])
    return o.placed(shape, change)


def shell(points, triangles):
    """A shell whose faces share their edges and keep the way their corners run."""
    from OCP.BRep import BRep_Builder
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeVertex,
                                    BRepBuilderAPI_MakeWire)
    from OCP.TopoDS import TopoDS, TopoDS_Shell
    vertices, edges = {}, {}

    def vertex(i):
        if i not in vertices:
            vertices[i] = BRepBuilderAPI_MakeVertex(o.spot(points[i])).Vertex()
        return vertices[i]
    skin, builder = TopoDS_Shell(), BRep_Builder()
    builder.MakeShell(skin)
    for t in triangles:
        t = [int(i) for i in t]
        wire = BRepBuilderAPI_MakeWire()
        for k in range(3):
            a, b = t[k], t[(k + 1) % 3]
            key = (min(a, b), max(a, b))
            if key not in edges:
                edges[key] = BRepBuilderAPI_MakeEdge(vertex(key[0]), vertex(key[1])).Edge()
            wire.Add(edges[key] if a < b else TopoDS.Edge_s(edges[key].Reversed()))
        p = [o.spot(points[i]) for i in t]
        normal = gp.gp_Vec(p[0], p[1]).Crossed(gp.gp_Vec(p[0], p[2]))
        builder.Add(skin, BRepBuilderAPI_MakeFace(gp.gp_Pln(p[0], gp.gp_Dir(normal)), wire.Wire(), True).Face())
    return skin


def faceted(p):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeSolid
    return BRepBuilderAPI_MakeSolid(shell(p.points, p.tris)).Solid()


def ellipsoid(axes):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_GTransform
    stretch = gp.gp_GTrsf()
    for i in range(3):
        stretch.SetValue(i + 1, i + 1, float(axes[i]))
    return BRepBuilderAPI_GTransform(o.sphere(1), stretch, True).Shape()


def recognised(p):
    """OpenCascade is asked whether any face of the egg lies on a known surface. None does: it is refused."""
    from OCP.BRepAdaptor import BRepAdaptor_Surface
    from OCP.GeomAbs import GeomAbs_Torus
    from OCP.ShapeAnalysis import ShapeAnalysis_CanonicalRecognition
    from OCP.TopAbs import TopAbs_FACE
    shape = ellipsoid(p.axes)
    for face in o.parts(shape, TopAbs_FACE):
        look = ShapeAnalysis_CanonicalRecognition(face)
        found = [look.IsPlane(p.near, gp.gp_Pln()), look.IsCylinder(p.near, gp.gp_Cylinder()),
                 look.IsCone(p.near, gp.gp_Cone()), look.IsSphere(p.near, gp.gp_Sphere()),
                 BRepAdaptor_Surface(face).GetType() == GeomAbs_Torus]
        if any(found):
            return shape
    raise o.Refused('no face of the egg is a plane, cylinder, cone, ball or ring')


def unsettled(_p):
    raise o.Refused('nothing settles the answer')


def profile_scad(name='profile'):
    return 'rotate_extrude() polygon(%s);' % name


def mesh(triangles, near=1e-4, bend=31, rest='refuse', **sizes):
    return dict(points=triangles[0], tris=triangles[1], near=near, bend=bend, rest=rest, **sizes)


def round_case(name, why, triangles, occt, scad, formula=None, near=1e-4, more=None, **sizes):
    return Case(name, why, mesh(triangles, near, **sizes), occt=occt, scad=scad, formula=formula, **(more or {}))


def bush(p):
    """A flange, a boss on it and a hole through both."""
    body = o.join(o.cylinder(p.flange, p.thick), o.cylinder(p.boss, p.height))
    return o.cut(body, o.cylinder(p.bore, 3 * p.height, (0, 0, -p.height)))


BUSH = '''difference() { union() { cylinder(r = flange, h = thick); cylinder(r = boss, h = height); }
  translate([0, 0, -1]) cylinder(r = bore, h = height + 2); }'''


def bush_mesh(flange, thick, boss, height, bore, n=48):
    return turned([(bore, 0), (flange, 0), (flange, thick), (boss, thick), (boss, height), (bore, height)], n)


def bush_formula(p):
    return {'volume': pi * (p.flange ** 2 * p.thick + p.boss ** 2 * (p.height - p.thick) - p.bore ** 2 * p.height),
            'bodies': 1, 'faces': 6, 'edges': 6}


# Stepped shaft with a chamfer of `c` at both ends and at the step
def chamfered(p):
    body = o.join(o.cylinder(p.big, p.low), o.cylinder(p.small, p.high, (0, 0, p.low)))
    at = lambda x, y, z: o.near(z) or o.near(z, p.low + p.high) or (o.near(z, p.low) and sqrt(x * x + y * y) > p.small + 1)
    return o.chamfer(body, p.c, o.edges(body, at))


SHAFT = [(0, 0), (7, 0), (8, 1), (8, 9), (7, 10), (5, 10), (5, 21), (4, 22), (0, 22)]


def plate(p):
    body = o.box([p.wide, p.deep, p.thick], (-p.wide / 2, -p.deep / 2, 0))
    upright = o.edges(body, lambda x, y, z: o.near(z, p.thick / 2))
    body = o.fillet(body, p.corner, upright)
    for x, y, r in p.holes:
        body = o.cut(body, o.cylinder(r, 3 * p.thick, (x, y, -p.thick)))
    return body


PLATE = '''difference() {
  hull() { for (x = [-1, 1]) for (y = [-1, 1])
      translate([x * (wide / 2 - corner), y * (deep / 2 - corner), 0]) cylinder(r = corner, h = thick); }
  for (h = holes) translate([h[0], h[1], -1]) cylinder(r = h[2], h = thick + 2); }'''

PLATE_HOLES = [[-13, -5, 3], [13, -5, 3], [13, 5, 3], [-13, 5, 3]]


def countersunk(p):
    body = o.box([p.wide, p.deep, p.thick], (-p.wide / 2, -p.deep / 2, 0))
    for x, y in p.places:
        body = o.cut(body, o.cylinder(p.r, 3 * p.thick, (x, y, -p.thick)),
                     o.cone(p.r, p.top, p.sink, (x, y, p.thick - p.sink)))
    return body


SUNK = '''difference() { translate([-wide / 2, -deep / 2, 0]) cube([wide, deep, thick]);
  for (q = places) translate([q[0], q[1], 0]) {
    translate([0, 0, -1]) cylinder(r = r, h = thick + 2);
    translate([0, 0, thick - sink]) cylinder(r1 = r, r2 = top + (top - r) / sink / 2, h = sink + 0.5); } }'''
SUNK_PLACES = [[-7, 0], [7, 0]]


def sunk_mesh(n=32):
    def loops(r):
        return [rectangle(30, 20)] + [hole(r, n, x, y) for x, y in SUNK_PLACES]
    return layered([(0, loops(2.5)), (3.5, loops(2.5)), (6, loops(5.0))])


def foot(p):
    """A shaft on a flange, the corner between them rounded."""
    body = o.join(o.cylinder(p.flange, p.thick), o.cylinder(p.shaft, p.height))
    at = lambda x, y, z: o.near(z, p.thick) and sqrt(x * x + y * y) < p.shaft + 1
    return o.fillet(body, p.f, o.edges(body, at))


FOOT = '''rotate_extrude() { square([flange, thick]); square([shaft, height]);
  difference() { translate([shaft - 1, thick - 1]) square([f + 1, f + 1]); translate([shaft + f, thick + f]) circle(f); } }'''


def foot_mesh(flange, thick, shaft, height, f, n=48, steps=10):
    rounding = arc(shaft + f, thick + f, f, 270, 180, steps)
    return turned([(0, 0), (flange, 0), (flange, thick), *rounding, (shaft, height), (0, height)], n)


def half_pipe(p):
    ring = o.cut(o.cylinder(p.outer, p.long), o.cylinder(p.inner, p.long + 2, (0, 0, -1)))
    return o.common(ring, o.box([3 * p.outer, p.outer + 1, p.long + 2], (-1.5 * p.outer, 0, -1)))


def capsule(p):
    return o.join(o.cylinder(p.r, p.long), o.sphere(p.r), o.sphere(p.r, (0, 0, p.long)))


def capsule_mesh(r, long, n=48, steps=12):
    low = [(0.0 if abs(x) < 1e-9 else x, y) for x, y in arc(0, 0, r, -90, 0, steps)]
    high = [(0.0 if abs(x) < 1e-9 else x, y) for x, y in arc(0, long, r, 0, 90, steps)]
    return turned(low + high, n)


def stepped(p):
    return o.join(o.cylinder(p.big, p.low), o.cylinder(p.small, p.high, (0, 0, p.low)))


def stepped_mesh(big, low, small, high, n=40):
    return turned([(0, 0), (big, 0), (big, low), (small, low), (small, low + high), (0, low + high)], n)


THIRDS = [2, -1, 2, 2, 2, -1, -1, 2, 2]
STEP = dict(big=8, low=6, small=4.5, high=11)
STEP_VOLUME = pi * (8 ** 2 * 6 + 4.5 ** 2 * 11)
STEP_M = stepped_mesh(8, 6, 4.5, 11)
STL_M = bush_mesh(14.3, 4.1, 8.7, 17.9, 5.3, 40)
STL_M = [[short(x) for x in p] for p in STL_M[0]], STL_M[1]
TOOL = turned([(0, 0), (0.25, 0), (0.25, 0.3), (0.1, 0.5), (0, 0.5)], 36)
AXES = [6, 9, 12]
EGG = turned(ball_profile(1, 16), 32)
EGG = [[x * a for x, a in zip(p, AXES)] for p in EGG[0]], EGG[1]


def egg_of_whole_numbers():
    """An egg with half axes of 6.25, 9.375 and 12.5 whose corners are exact binary numbers, so that every side between
    two of its rings is flat in every program."""
    around = [(5, 0), (4, 3), (3, 4), (0, 5), (-3, 4), (-4, 3), (-5, 0), (-4, -3), (-3, -4), (0, -5), (3, -4), (4, -3)]
    levels = [(3, -4), (4, -3), (5, 0), (4, 3), (3, 4)]     # five times the share of the width and of the height
    points = [[x * s / 4, 3 * y * s / 8, 2.5 * h] for s, h in levels for x, y in around]
    low, high = len(points), len(points) + 1
    points += [[0.0, 0.0, -12.5], [0.0, 0.0, 12.5]]
    triangles = []
    for i in range(12):
        j = (i + 1) % 12
        triangles += [[low, j, i], [high, 48 + i, 48 + j]]
        for k in range(4):
            a, b, c, d = 12 * k + i, 12 * k + j, 12 * k + 12 + j, 12 * k + 12 + i
            triangles += [[a, b, c], [a, c, d]]
    return closed(points, triangles)


def prism_mesh(n, r, h):
    return turned([(0, 0), (r, 0), (r, h), (0, h)], n)


# One polyhedron: pieces that only touch can fall apart, and flat outlines are rounded too coarsely for `tiny`
PEG = '''n = $fn;
ring = function(r, z) [for (i = [0 : n - 1]) [r * cos(360 * i / n), r * sin(360 * i / n), z]];
polyhedron(concat(ring(r, 0), ring(r, low), ring(top, h)), concat([[for (i = [0 : n - 1]) i]],
  [for (k = [0, n]) for (i = [0 : n - 1]) let (j = (i + 1) % n) [k + i, k + n + i, k + n + j, k + j]],
  [[for (i = [0 : n - 1]) 3 * n - 1 - i]]));'''
PRISM = 'rotate_extrude($fn = sides) polygon([[0, 0], [r, 0], [r, h], [0, h]]);'


def prism(p):
    return o.extrude(o.polygon(circle(p.r, int(p.sides))), p.h)


CASES = [
    round_case('cylinder', 'A round bar: two discs and one wall, two circles between them.',
               prism_mesh(36, 5, 12), lambda p: o.cylinder(p.r, p.h), 'cylinder(r = r, h = h);',
               lambda p: {'volume': pi * p.r ** 2 * p.h, 'faces': 3, 'edges': 2}, r=5, h=12),
    round_case('truncated_cone', 'A cone without its tip.', turned([(0, 0), (9, 0), (4, 11), (0, 11)], 40),
               lambda p: o.cone(p.r1, p.r2, p.h), 'cylinder(r1 = r1, r2 = r2, h = h);',
               lambda p: {'volume': pi * p.h * (p.r1 ** 2 + p.r1 * p.r2 + p.r2 ** 2) / 3, 'faces': 3, 'edges': 2},
               r1=9, r2=4, h=11),
    round_case('cone_tip', 'A cone with its tip: the triangles meet in one point.',
               turned([(0, 0), (6, 0), (0, 9)], 40), lambda p: o.cone(p.r, 0, p.h),
               'cylinder(r1 = r, r2 = 0, h = h);',
               lambda p: {'volume': pi * p.r ** 2 * p.h / 3, 'faces': 2, 'edges': 1}, r=6, h=9),
    round_case('ball', 'A ball: one face without an edge.', turned(ball_profile(7, 24), 48),
               lambda p: o.sphere(p.r),
               'rotate_extrude() intersection() { circle(r); translate([0, -r]) square([r, 2 * r]); }',
               lambda p: {'volume': 4 / 3 * pi * p.r ** 3, 'area': 4 * pi * p.r ** 2, 'faces': 1, 'edges': 0}, r=7),
    round_case('ring', 'A ring: one face without an edge.', turned(circle(3, 24, 10, 0), 48),
               lambda p: o.torus(p.ring, p.tube), 'rotate_extrude() translate([ring, 0]) circle(tube);',
               lambda p: {'volume': 2 * pi ** 2 * p.ring * p.tube ** 2, 'faces': 1, 'edges': 0}, ring=10, tube=3),
    round_case('chamfered_shaft', 'A shaft with a step, chamfers at both ends and at the step.',
               turned(SHAFT, 48), chamfered, profile_scad(),
               lambda p: {'faces': 8, 'edges': 7}, big=8, low=10, small=5, high=12, c=1, profile=SHAFT),
    round_case('bush', 'A flange with a boss and a hole through both.', bush_mesh(15, 5, 9, 20, 5), bush, BUSH,
               bush_formula, flange=15, thick=5, boss=9, height=20, bore=5),
    round_case('rounded_plate', 'A plate with rounded corners and four holes: walls that pass into flat sides.',
               layered([(z, [rounded(40, 24, 5, 8)] + [hole(r, 32, x, y) for x, y, r in PLATE_HOLES])
                        for z in (0, 6)]), plate, PLATE,
               lambda p: {'volume': (p.wide * p.deep - (4 - pi) * p.corner ** 2 - 4 * pi * 9) * p.thick,
                          'faces': 14}, wide=40, deep=24, thick=6, corner=5, holes=PLATE_HOLES),
    round_case('capsule', 'A cylinder with two half balls: faces that pass smoothly into each other.',
               capsule_mesh(6, 14), capsule,
               'rotate_extrude() intersection() { hull() { circle(r); translate([0, long]) circle(r); }'
               ' translate([0, -r]) square([r, long + 2 * r]); }',
               lambda p: {'volume': pi * p.r ** 2 * p.long + 4 / 3 * pi * p.r ** 3, 'faces': 3}, r=6, long=14),
    round_case('countersunk_plate', 'A plate with two countersunk holes: cones that meet cylinders.', sunk_mesh(),
               countersunk, SUNK,
               lambda p: {'volume': 30 * 20 * 6 - 2 * (pi * 2.5 ** 2 * 3.5 + pi * 2.5 * (25 + 12.5 + 6.25) / 3),
                          'faces': 10}, wide=30, deep=20, thick=6, r=2.5, top=5, sink=2.5, places=SUNK_PLACES),
    round_case('rounded_foot', 'A shaft on a flange with a rounding between them: a part of a ring.',
               foot_mesh(15, 4, 6, 20, 3), foot, FOOT, lambda p: {'faces': 6}, flange=15, thick=4, shaft=6,
               height=20, f=3),
    round_case('half_pipe', 'A pipe cut in two along its axis.',
               turned([(7, 0), (10, 0), (10, 25), (7, 25)], 24, 180), half_pipe,
               'rotate_extrude(angle = 180) translate([inner, 0]) square([outer - inner, long]);',
               lambda p: {'volume': pi / 2 * (p.outer ** 2 - p.inner ** 2) * p.long, 'faces': 6},
               outer=10, inner=7, long=25),
    round_case('turned_in_space', 'A stepped shaft whose axis points nowhere along an axis of space.',
               (placed_points(STEP_M[0], THIRDS, 3, [3, -7, 11]), STEP_M[1]),
               lambda p: move(stepped(p), p.m, 3, p.centre),
               '''multmatrix([[m[0] / 3, m[1] / 3, m[2] / 3, centre[0]], [m[3] / 3, m[4] / 3, m[5] / 3, centre[1]],
  [m[6] / 3, m[7] / 3, m[8] / 3, centre[2]]]) { cylinder(r = big, h = low);
  translate([0, 0, low / 2]) cylinder(r = small, h = high + low / 2); }''',
               lambda p: {'volume': STEP_VOLUME, 'faces': 5, 'edges': 4}, m=THIRDS, centre=[3, -7, 11], **STEP),
    round_case('stl_numbers', 'Corners stored with 24 bits, as in an STL file.', STL_M, bush, BUSH, bush_formula,
               flange=14.3, thick=4.1, boss=8.7, height=17.9, bore=5.3),
    round_case('tiny', 'A tip of half a millimetre.', TOOL,
               lambda p: o.join(o.cylinder(p.r, p.low), o.cone(p.r, p.top, p.h - p.low, (0, 0, p.low))),
               PEG,
               lambda p: {'volume': pi * p.r ** 2 * p.low + pi * (p.h - p.low) * (p.r ** 2 + p.r * p.top + p.top ** 2) / 3,
                          'faces': 4, 'edges': 3}, near=1e-5, r=0.25, low=0.3, top=0.1, h=0.5),
    round_case('large', 'A bush two metres wide.', bush_mesh(1000, 120, 650, 900, 400), bush, BUSH, bush_formula,
               flange=1000, thick=120, boss=650, height=900, bore=400),
    round_case('eight_sides', 'A prism of eight sides stays a prism.', prism_mesh(8, 5, 4), prism, PRISM,
               lambda p: {'faces': 10, 'edges': 24}, r=5, h=4, sides=8),
    round_case('twelve_sides', 'Twelve sides are taken as a circle, as the usual angle of 31 degrees says.',
               prism_mesh(12, 5, 4), lambda p: o.cylinder(p.r, p.h), 'cylinder(r = r, h = h);',
               lambda p: {'volume': pi * 25 * 4, 'faces': 3, 'edges': 2}, r=5, h=4),
    Case('egg_kept_flat', 'An egg with three half axes is no known surface; its flat sides stay when that is asked for.',
         mesh(egg_of_whole_numbers(), rest='flat'), occt=faceted,
         scad='polyhedron(points, [for (t = tris) [t[0], t[2], t[1]]]);'),
    Case('egg_refused', 'The same egg is refused when the rest may not stay.', mesh(EGG, axes=AXES), occt=recognised,
         no_scad='only OpenCascade can refuse', refused=True),
    Case('no_distance', 'A distance of 0 is refused: it is our own rule.', mesh(prism_mesh(36, 5, 12), near=0),
         occt=unsettled, no_scad='nobody else takes this word', refused=True),
    Case('wide_angle', 'An angle of more than 90 degrees is refused: it is our own rule.',
         mesh(prism_mesh(36, 5, 12), bend=115), occt=unsettled, no_scad='nobody else takes this word', refused=True),
]
