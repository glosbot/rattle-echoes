# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Operations that stand on cutting and joining: divided faces, a rest, trimming, a boss foot, a knife that goes on."""
# The inputs of body/tests/faults (made.rs, foot.rs, ramps.rs) as far as a judge can build them.
import math

from OCP.BOPAlgo import BOPAlgo_Builder
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
from OCP.GC import GC_MakeArcOfCircle
from OCP.Geom import Geom_BezierCurve
from OCP.gp import gp_Ax3, gp_Trsf
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.TopAbs import TopAbs_FACE

from judge import Case
from occt import (box, common, cone, cut, cylinder, extrude, frame, join, line, parts, placed, revolve, sphere, spot,
                  surface_of)


# A ball divided into gores

def split(face, tools):
    """The pieces of a face that planes divide."""
    work = BOPAlgo_Builder()
    work.AddArgument(face)
    for tool in tools:
        work.AddArgument(tool)
    work.Perform()
    out = work.Modified(face)
    from OCP.TopoDS import TopoDS
    found = []
    while not out.IsEmpty():
        found.append(TopoDS.Face_s(out.First()))
        out.RemoveFirst()
    return found


def plane_face(origin, up, size=200):
    from OCP.gp import gp_Pln
    from OCP.gp import gp_Ax3 as Ax3
    return BRepBuilderAPI_MakeFace(gp_Pln(Ax3(frame(origin, up))), -size, size, -size, size).Face()


def area(shape):
    return surface_of(shape).Mass()


def gores(p):
    ball = parts(sphere(p.r), TopAbs_FACE)[0]
    levels = split(ball, [plane_face((0, 0, z), (0, 0, 1)) for z in (p.level, -p.level)])
    belt = max(levels, key=area)
    caps = [f for f in levels if not f.IsSame(belt)]
    ways = [math.radians(180 * i / (p.count / 2)) for i in range(p.count // 2)]
    pieces = split(belt, [plane_face((0, 0, 0), (-math.sin(a), math.cos(a), 0)) for a in ways])
    sizes = [area(f) for f in pieces]
    return {'pieces': len(pieces) + len(caps), 'cap': min(area(f) for f in caps), 'gore_least': min(sizes),
            'gore_most': max(sizes), 'area': sum(sizes) + sum(area(f) for f in caps)}


def gore_formula(p):
    ring = 2 * math.pi * p.r
    gore = ring * 2 * p.level / p.count
    return {'pieces': p.count + 2, 'cap': ring * (p.r - p.level), 'gore_least': gore, 'gore_most': gore,
            'area': ring * 2 * p.r}


NO_FACES = 'OpenSCAD has no faces to divide: the ball stays the ball'
GORES = [Case('gores_%d' % n, 'A ball divided into %d gores and two caps; the knives along great circles were refused.' % n,
              dict(r=30, level=27.8, count=n), occt=gores, no_scad=NO_FACES, formula=gore_formula) for n in (8, 10)]


# A rest on a handle of a rod, a ball and a cone

def handle(p):
    r = p.r
    return join(cylinder(r, p.long, (0, 0, 0), (1, 0, 0)), sphere(r, (p.long, 0, 0)),
                cone(p.nose, r, p.reach, (-p.reach, 0, 0), (1, 0, 0)))


def rest(p):
    (a, b), half = p.along, p.half
    upper = box((b - a, 2 * half, p.r + 10), (a, -half, p.plane))
    lower = box((b - a, 2 * half, p.plane), (a, -half, 0))
    return join(cut(handle(p), upper), lower)


def rest_volume(p):
    r, z, half = p.r, p.plane, p.half
    whole = (math.pi * r * r * p.long + math.pi * p.reach / 3 * (p.nose ** 2 + p.nose * r + r * r) +
             2 / 3 * math.pi * r ** 3)
    angle = math.acos(z / r)
    above = r * r * (angle - math.sin(angle) * math.cos(angle))
    a = math.sqrt(r * r - z * z)

    def under(y):
        return (y * math.sqrt(r * r - y * y) + r * r * math.asin(y / r)) / 2
    beside = 2 * (z * (half - a) - (under(half) - under(a)))
    return whole - (p.along[1] - p.along[0]) * (above - beside)


HANDLE = ('module handle() rotate([0, 90, 0]) rotate_extrude() polygon(concat([[0, -reach], [nose, -reach], [r, 0]],\n'
          '    [for (i = [0 : $fn]) let (a = 90 * i / $fn) [r*cos(a), long + r*sin(a)]]));\n')
REST = Case('rest_handle', 'A flat rest on a rod that is joined with a ball and a cone; it took more than a minute.',
            dict(r=18, long=120, nose=12, reach=14, plane=16, along=[28, 78], half=10), occt=rest,
            scad=HANDLE + 'union() { difference() { handle(); translate([along[0], -half, plane])\n'
                          '    cube([along[1] - along[0], 2*half, r + 10]); }\n'
                          '    translate([along[0], -half, 0]) cube([along[1] - along[0], 2*half, plane]); }',
            formula=lambda p: {'volume': rest_volume(p)})


# The skin of a large ball trimmed by planes

def trimmed(p):
    out = parts(sphere(p.r), TopAbs_FACE)[0]
    for way in p.ways[:p.count]:
        long = math.hypot(*way)
        n = [x / long for x in way]
        change = gp_Trsf()
        change.SetDisplacement(gp_Ax3(), gp_Ax3(frame([x * -p.back for x in n], n)))
        out = common(out, placed(box((800, 800, 400), (-400, -400, 0)), change))
    return out


NO_SHEETS = 'OpenSCAD has no surfaces without thickness'
WAYS = [[0.3, 0.2, 1.0], [1.0, 0.1, 0.2], [-0.3, 1.0, 0.4]]
TRIMS = [
    Case('trim_once', 'The skin of a ball of radius 130 cut by one aslant plane; each such trim took twelve seconds.',
         dict(r=130, back=40, ways=WAYS, count=1), occt=trimmed, no_scad=NO_SHEETS,
         formula=lambda p: {'area': 2 * math.pi * p.r * (p.r + p.back)}),
    Case('trim_three', 'The same skin cut by three planes one after the other.', dict(r=130, back=40, ways=WAYS, count=3),
         occt=trimmed, no_scad=NO_SHEETS),
]


# The rounded foot of a boss where it reaches an opening or the edge of the plate

HIGH = 7.0


def radii(p):
    """The radii of the post at the plate, where the arc of the foot begins and where it ends."""
    base = p.diameter / 2 + HIGH * math.tan(p.draft)
    outer = base + p.foot * (1 - math.sin(p.draft)) / math.cos(p.draft)
    return base, outer, outer - p.foot * math.cos(p.draft)


def post(p):
    base, outer, inner = radii(p)
    low, foot, x = 2.0, p.foot, p.at
    centre = (outer, low + foot)
    start, end = -math.pi / 2, math.pi + p.draft      # down to the plate, and to the side of the post
    middle = (start + end - 2 * math.pi) / 2

    def on(angle):
        return (x + centre[0] + foot * math.cos(angle), 0, centre[1] + foot * math.sin(angle))
    top = p.diameter / 2
    arc = BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(spot(on(start)), spot(on(middle)), spot(on(end))).Value()).Edge()
    wire = BRepBuilderAPI_MakeWire()
    for edge in (line((x, 0, low), on(start)), arc, line(on(end), (x + top, 0, low + HIGH)),
                 line((x + top, 0, low + HIGH), (x, 0, low + HIGH)), line((x, 0, low + HIGH), (x, 0, low))):
        wire.Add(edge)
    face = BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()
    return revolve(face, 360, (x, 0, 0), (0, 0, 1))


def boss(p):
    holes = [h for h in p.holes if h[2] > 0]
    plate = box((40, 40, 2), (-20, -20, 0))
    out = join(plate, post(p))
    for x, y, r in holes:
        out = cut(out, cylinder(r, 10, (x, y, -1)))
    return cut(out, box((20, 60, 20), (20, -30, -5)))


def ring(p, steps=400000):
    """The volume of the ring of the foot over the material: circles around the axis, less the part in an opening."""
    base, outer, inner = radii(p)
    step = (outer - inner) / steps
    total = 0.0
    for i in range(steps):
        rho = inner + (i + 0.5) * step
        height = p.foot - math.sqrt(max(p.foot ** 2 - (outer - rho) ** 2, 0.0))
        if rho < base:
            height -= (base - rho) / math.tan(p.draft)
        open_ = 0.0
        for x, y, r in p.holes:
            if r > 0:
                away = math.hypot(x - p.at, y)
                open_ += 2 * math.acos(max(-1.0, min(1.0, (rho * rho + away * away - r * r) / (2 * rho * away))))
        open_ += 2 * math.acos(min(1.0, (20 - p.at) / rho))
        total += height * rho * (2 * math.pi - open_) * step
    return total


def boss_volume(p):
    base, top = radii(p)[0], p.diameter / 2
    frustum = math.pi * HIGH / 3 * (base * base + base * top + top * top)
    return 3200 - sum(2 * math.pi * r * r for _, _, r in p.holes) + frustum + ring(p)


BOSS = ('low = 2; d = draft * 180 / PI; base = diameter/2 + 7*tan(d);\n'
        'outer = base + foot * (1 - sin(d)) / cos(d);\n'
        'arc = [for (i = [0 : $fn]) let (a = 270 - (90 - d) * i / $fn) [outer + foot*cos(a), low + foot + foot*sin(a)]];\n'
        'difference() {\n'
        '    union() { translate([-20, -20, 0]) cube([40, 40, 2]);\n'
        '        translate([at, 0, 0]) rotate_extrude() polygon(concat([[0, low - 0.02], [outer, low - 0.02]], arc,\n'
        '            [[diameter/2, low + 7], [0, low + 7]])); }\n'
        '    for (h = holes) if (h[2] > 0) translate([h[0], h[1], -1]) cylinder(r = h[2], h = 10);\n'
        '    translate([20, -30, -5]) cube([20, 60, 20]); }')


def boss_case(name, why, holes, foot, faces_, draft=0.0, at=0.0):
    # A hole of radius 0 is none: a case keeps a list for them also where there is no opening.
    given = dict(diameter=7, draft=draft, foot=foot, at=at, holes=holes)
    return Case(name, why, given, occt=boss, scad=BOSS, formula=lambda p: {'volume': boss_volume(p), 'faces': faces_})


BOSSES = [
    boss_case('boss_opening', 'The rounded foot of a boss reaches into an opening beside it.', [[7, 0, 3.4]], 1.0, 10),
    boss_case('boss_two_openings', 'A wide foot that reaches into openings on both sides.', [[7, 0, 3], [-8, 0, 3.5]], 2.0,
              11),
    boss_case('boss_edge', 'The foot goes over the edge of the plate.', [[0, 10, 0]], 2.0, 9, at=16.0),
    boss_case('boss_draft', 'A foot on a post with a draft, at an opening.', [[8, 0, 3.4]], 1.5, 10, draft=0.08),
]


# A knife that ends inside the block and has to go on

def parabola_top(p):
    """Where the parabola z = 26 + (x + 10)^2 / 160 reaches the top of the block."""
    return 40 * math.sqrt(2.6) - 10


def under_knife(p):
    top = parabola_top(p)
    low = extrude(under_face(p, top), (0, 60, 0))
    return low


def under_face(p, top):
    points = TColgp_Array1OfPnt(1, 3)
    for i, (x, z) in enumerate(((-10, 26), ((top - 10) / 2, 26), (top, 52))):
        points.SetValue(i + 1, spot((x, -30, z)))
    curve = BRepBuilderAPI_MakeEdge(Geom_BezierCurve(points)).Edge()
    corners = [(-10, 26), (-70, 26), (-70, 0), (70, 0), (70, 52), (top, 52)]
    wire = BRepBuilderAPI_MakeWire()
    wire.Add(curve)
    path = [(top, 52), (70, 52), (70, 0), (-70, 0), (-70, 26), (-10, 26)]
    for a, b in zip(path, path[1:]):
        wire.Add(line((a[0], -30, a[1]), (b[0], -30, b[1])))
    return BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()


def half(p):
    low = under_knife(p)
    return low if p.side == 'lower' else cut(box((140, 60, 52), (-70, -30, 0)), low)


def under_volume(p):
    top = parabola_top(p)
    return 60 * (26 * (top + 70) + (top + 10) ** 3 / 480 + 52 * (70 - top))


KNIFE = ('top = 40 * sqrt(2.6) - 10;\n'
         'path = concat([for (i = [0 : 4*$fn]) let (x = -10 + (top + 10) * i / (4*$fn)) [x, 26 + (x + 10)*(x + 10)/160]],\n'
         '    [[70, 52], [70, 0], [-70, 0], [-70, 26]]);\n'
         'module low() translate([0, 30, 0]) rotate([90, 0, 0]) linear_extrude(60) polygon(path);\n'
         'if (side == "lower") low();\n'
         'else difference() { translate([-70, -30, 0]) cube([140, 60, 52]); low(); }')


def knife_case(side, volume):
    # The knife: a flat line at z = 26 to x = -10 and the curve of degree 2 with the corners in `curve`, which goes on to
    # the top of the block.
    return Case('knife_%s' % side, 'A knife with a parabola that ends inside the block is made longer in its own shape.',
                dict(side=side, curve=[[-10, 26], [10, 26], [30, 36]], wide=20), occt=half, scad=KNIFE,
                formula=lambda p: {'volume': volume(p)})


KNIVES = [knife_case('lower', under_volume), knife_case('upper', lambda p: 140 * 60 * 52 - under_volume(p))]

CASES = GORES + TRIMS + BOSSES + KNIVES + [REST]
