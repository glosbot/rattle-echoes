# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Boundary fill: the closed rooms between planes, surface bodies and solids, all of them or a choice joined."""
from math import pi

from OCP.BOPAlgo import BOPAlgo_MakerVolume
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon
from OCP.BRepClass3d import BRepClass3d_SolidClassifier
from OCP.TopAbs import TopAbs_FACE, TopAbs_IN
from OCP.TopTools import TopTools_ListOfShape
from OCP.gp import gp_Dir, gp_Pln, gp_Pnt

from judge import Case
from occt import (Refused, box, compound, cone, cylinder, join, merged, parts, polygon, solids, sphere, surface_of)

REACH = 100.0       # half the side of the face that stands for an endless plane


def plane(row):
    x, y, z, a, b, c = map(float, row)
    return BRepBuilderAPI_MakeFace(gp_Pln(gp_Pnt(x, y, z), gp_Dir(a, b, c)), -REACH, REACH, -REACH, REACH).Face()


def quad(row):
    corners = [row[i:i + 3] for i in range(0, 12, 3)]
    face = BRepBuilderAPI_MakePolygon()
    for p in corners:
        face.Add(gp_Pnt(*map(float, p)))
    face.Close()
    return BRepBuilderAPI_MakeFace(face.Wire(), True).Face()


def tube(row):
    """The round side of a cylinder alone: x, y, z, direction, radius, length."""
    whole = cylinder(row[6], row[7], row[:3], row[3:6])
    return max(parts(whole, TopAbs_FACE), key=lambda f: surface_of(f).Mass() if round_face(f) else 0)


def round_face(face):
    from OCP.BRepAdaptor import BRepAdaptor_Surface
    from OCP.GeomAbs import GeomAbs_Cylinder
    return BRepAdaptor_Surface(face).GetType() == GeomAbs_Cylinder


def rooms(p):
    walls = [plane(r) for r in p.planes] + [quad(r) for r in p.quads]
    walls += [box(r[3:], r[:3]) for r in p.blocks]
    walls += [sphere(r[3], r[:3]) for r in p.balls]
    walls += [tube(r) for r in p.tubes]
    walls += [cylinder(r[6], r[7], r[:3], r[3:6]) for r in p.cylinders]
    walls += [cone(r[3], r[4], r[5], r[:3]) for r in p.cones]
    if not walls:
        raise Refused('boundary fill: there are no walls')
    given = TopTools_ListOfShape()
    for w in walls:
        given.Append(w)
    maker = BOPAlgo_MakerVolume()
    maker.SetArguments(given)
    maker.SetIntersect(True)
    maker.SetAvoidInternalShapes(True)
    maker.Perform()
    if maker.HasErrors():
        raise Refused('boundary fill: MakerVolume fails')
    return solids(maker.Shape())


def holds(solid, point):
    search = BRepClass3d_SolidClassifier(solid)
    search.Perform(gp_Pnt(*map(float, point)), 1e-7)
    return search.State() == TopAbs_IN


def each(p):
    """How many rooms there are, and the size of each."""
    found = rooms(p)
    volumes = sorted(volume_of(s) for s in found)
    areas = sorted(surface_of(s).Mass() for s in found)
    result = {'rooms': len(found), 'volume_sum': sum(volumes), 'area_sum': sum(areas)}
    result.update({'volume%d' % (i + 1): v for i, v in enumerate(volumes)})
    result.update({'area%d' % (i + 1): a for i, a in enumerate(areas)})
    return result


def volume_of(solid):
    from OCP.BRepGProp import BRepGProp
    from OCP.GProp import GProp_GProps
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(solid, props, 1e-9, False, False)
    return props.Mass()


def joined(p):
    """The rooms around the points of `pick`, or all of them, as one body."""
    found = rooms(p)
    if p.pick:
        chosen = [next(s for s in found if holds(s, q)) for q in p.pick]
    else:
        chosen = found
    return chosen[0] if len(chosen) == 1 else join(*chosen)


def chosen_apart(p):
    found = rooms(p)
    return compound([next(s for s in found if holds(s, q)) for q in p.pick])


def block_planes(at, size):
    """The six planes around a block, as parameters."""
    x, y, z = at
    a, b, c = size
    mid = [x + a / 2, y + b / 2, z + c / 2]
    found = []
    for axis, side in ((0, 0), (0, 1), (1, 0), (1, 1), (2, 0), (2, 1)):
        o, n = list(mid), [0, 0, 0]
        o[axis] = at[axis] + side * size[axis]
        n[axis] = 1
        found.append(o + n)
    return found


def quads_of_box(low, high, over=0.0, without=()):
    """Six flat rectangles around a box that reach `over` beyond its edges. `without` names sides 0 to 5."""
    found = []
    for side in range(6):
        axis, end = divmod(side, 2)
        u, v = (axis + 1) % 3, (axis + 2) % 3
        row = []
        for du, dv in ((0, 0), (1, 0), (1, 1), (0, 1)):
            q = [0.0, 0.0, 0.0]
            q[axis] = (low, high)[end][axis]
            q[u] = (low, high)[du][u] + (over if du else -over)
            q[v] = (low, high)[dv][v] + (over if dv else -over)
            row += q
        if side not in without:
            found.append(row)
    return found


def given(mode, **walls):
    """The parameters of a case: every kind of wall is there, empty where a case has none."""
    empty = {k: [] for k in ('planes', 'quads', 'blocks', 'balls', 'tubes', 'cylinders', 'cones', 'pick')}
    return dict(mode=mode, **{**empty, **walls})




# The slice of the cube of planes with a slanted plane x + z = 12, in x and z, as four bars along y that stand apart.
SLANTED_PARTS = '''translate([20 * i, 0, 0]) rotate([90, 0, 0]) translate([0, 0, -10]) linear_extrude(10) polygon(part);'''
SLANTED = '''for (i = [0 : 3]) {
    part = [[[0, 0], [10, 0], [10, 2], [2, 10], [0, 10]], [[10, 2], [10, 10], [2, 10]],
            [[0, 10], [2, 10], [0, 12]], [[10, 0], [12, 0], [10, 2]]][i];
    %s }''' % SLANTED_PARTS


def apart(m):
    """The rooms stand apart in OpenSCAD, so that their sizes add up."""
    return {'rooms': m.bodies, 'volume_sum': m.volume, 'area_sum': m.area}


CASES = [
    Case('six_planes', 'Six endless planes around a block: one room, the simplest boundary fill.',
         given('joined', planes=block_planes([0, 0, 0], [3, 4, 5])),
         occt=joined, scad='cube([3, 4, 5]);',
         formula=lambda p: {'volume': 60, 'area': 94, 'faces': 6, 'edges': 12, 'bodies': 1}),
    Case('seven_planes_each', 'A seventh plane gives two rooms: each is found with its own size.',
         given('each', planes=block_planes([0, 0, 0], [3, 4, 5]) + [[1.5, 2, 1, 0, 0, 1]]),
         occt=each, scad='cube([3, 4, 1]); translate([10, 0, 1]) cube([3, 4, 4]);', scad_is=apart,
         formula=lambda p: {'rooms': 2, 'volume1': 12, 'volume2': 48}),
    Case('seven_planes_joined', 'Both rooms chosen: no wall may stay between them.',
         given('joined', planes=block_planes([0, 0, 0], [3, 4, 5]) + [[1.5, 2, 1, 0, 0, 1]]),
         occt=joined, scad='cube([3, 4, 5]);',
         formula=lambda p: {'volume': 60, 'faces': 6, 'edges': 12, 'bodies': 1}),
    Case('slanted_plane', 'A slanted plane through the planes of a cube: two prisms in it and two wedges beside it.',
         given('each', planes=block_planes([0, 0, 0], [10, 10, 10]) + [[6, 5, 6, 1, 0, 1]]),
         occt=each, scad=SLANTED, scad_is=apart,
         formula=lambda p: {'rooms': 4, 'volume1': 20, 'volume2': 20, 'volume3': 320, 'volume4': 680}),
    Case('reach_too_far', 'Six surfaces that run on beyond the edges of the room: what sticks out encloses nothing.',
         given('joined', quads=quads_of_box([0, 0, 0], [8, 6, 4], over=3)),
         occt=joined, scad='cube([8, 6, 4]);',
         formula=lambda p: {'volume': 192, 'area': 208, 'faces': 6, 'edges': 12, 'bodies': 1}),
    Case('one_of_two_rooms', 'Two rooms side by side with a common wall, one of them chosen.',
         given('joined', quads=quads_of_box([0, 0, 0], [10, 6, 4], over=1) + [[4, -1, -1, 4, 7, -1, 4, 7, 5, 4, -1, 5]],
              pick=[[7, 3, 2]]),
         occt=joined, scad='translate([4, 0, 0]) cube([6, 6, 4]);',
         formula=lambda p: {'volume': 144, 'faces': 6, 'bodies': 1}),
    Case('both_of_two_rooms', 'Both rooms of a divided box chosen: the common wall goes.',
         given('joined', quads=quads_of_box([0, 0, 0], [10, 6, 4], over=1) + [[4, -1, -1, 4, 7, -1, 4, 7, 5, 4, -1, 5]],
              pick=[[2, 3, 2], [7, 3, 2]]),
         occt=joined, scad='cube([10, 6, 4]);',
         formula=lambda p: {'volume': 240, 'faces': 6, 'edges': 12, 'bodies': 1}),
    Case('open_box', 'A box without its lid encloses no room at all.',
         given('each', quads=quads_of_box([0, 0, 0], [8, 6, 4], over=1, without=(5,))),
         occt=each, no_scad='OpenSCAD cannot say that there is no room', formula=lambda p: {'rooms': 0}),
    Case('tube_between_planes', 'A tube of surface only, closed by two planes: a cylinder.',
         given('joined', tubes=[[0, 0, -15, 0, 0, 1, 5, 30]], planes=[[0, 0, -8, 0, 0, 1], [0, 0, 8, 0, 0, 1]]),
         occt=joined, scad='translate([0, 0, -8]) cylinder(r = 5, h = 16);',
         formula=lambda p: {'volume': 400 * pi, 'area': 210 * pi, 'faces': 3, 'edges': 2, 'bodies': 1}),
    Case('ball_cap', 'A solid ball and a plane: the cap above the plane is chosen.',
         given('joined', balls=[[0, 0, 0, 6]], planes=[[0, 0, 2, 0, 0, 1]], pick=[[0, 0, 4]]),
         occt=joined,
         scad='''low = asin(2 / 6); rotate_extrude() polygon(concat([[0, 2]],
                 [for (i = [0 : $fn]) let (a = low + i * (90 - low) / $fn) [6 * cos(a), 6 * sin(a)]]));''',
         # Its STL file holds six digits, too few for the moments of a body this small.
         scad_is=lambda m: {'volume': m.volume, 'area': m.area, 'box': m.box},
         formula=lambda p: {'volume': pi * 16 * 14 / 3, 'area': 2 * pi * 6 * 4 + pi * 32, 'faces': 2, 'bodies': 1}),
    Case('cone_slab', 'A solid cone and two planes: the slab between them.',
         given('joined', cones=[[0, 0, 0, 8, 2, 12]], planes=[[0, 0, 3, 0, 0, 1], [0, 0, 9, 0, 0, 1]],
              pick=[[0, 0, 6]]),
         occt=joined, scad='translate([0, 0, 3]) cylinder(r1 = 6.5, r2 = 3.5, h = 6);',
         formula=lambda p: {'volume': pi * 6 / 3 * (6.5 ** 2 + 6.5 * 3.5 + 3.5 ** 2), 'faces': 3, 'bodies': 1}),
    Case('pocket_on_a_solid', 'A room between a solid and surfaces that stand in it and on it: two rooms.',
         given('each', blocks=[[0, 0, 0, 10, 10, 4]],
              quads=[[2, 2, 2, 2, 8, 2, 2, 8, 7, 2, 2, 7], [8, 2, 2, 8, 8, 2, 8, 8, 7, 8, 2, 7],
                     [2, 2, 2, 8, 2, 2, 8, 2, 7, 2, 2, 7], [2, 8, 2, 8, 8, 2, 8, 8, 7, 2, 8, 7],
                     [1, 1, 7, 9, 1, 7, 9, 9, 7, 1, 9, 7]]),
         occt=each, scad='cube([10, 10, 4]); translate([20, 0, 0]) cube([6, 6, 3]);', scad_is=apart,
         formula=lambda p: {'rooms': 2, 'volume1': 108, 'volume2': 400}),
    Case('two_solids_nested', 'A solid right inside another one: the room around it has a cavity.',
         given('each', blocks=[[0, 0, 0, 20, 20, 20], [5, 6, 7, 4, 3, 2]]),
         occt=each,
         scad='''difference() { cube(20); translate([5, 6, 7]) cube([4, 3, 2]); }
                 translate([30, 0, 0]) cube([4, 3, 2]);''', scad_is=apart,
         formula=lambda p: {'rooms': 2, 'volume1': 24, 'volume2': 7976}),
    Case('far_away', 'The planes of a cube and a slanted one 5 m from the origin: the same four rooms.',
         given('each', planes=block_planes([5000, -5000, 5000], [10, 10, 10]) + [[5006, -4995, 5006, 1, 0, 1]]),
         occt=each, scad='translate([5000, -5000, 5000]) ' + SLANTED, scad_is=apart,
         formula=lambda p: {'rooms': 4, 'volume1': 20, 'volume2': 20, 'volume3': 320, 'volume4': 680}),
    Case('thin_room', 'Two planes a thousandth of a millimetre apart still enclose a room.',
         given('joined', planes=block_planes([0, 0, 0], [40, 30, 0.001])),
         occt=joined, no_scad='OpenSCAD moves corners to a grid that is too coarse for a plate this thin',
         formula=lambda p: {'volume': 1.2, 'faces': 6, 'edges': 12, 'bodies': 1}),
    Case('ball_touches_six_planes', 'A ball that touches the six planes of a cube from inside: two rooms.',
         given('each', planes=block_planes([-5, -5, -5], [10, 10, 10]), balls=[[0, 0, 0, 5]]),
         occt=each, no_scad='OpenSCAD counts the pinched room with facets that change its sizes unevenly',
         formula=lambda p: {'rooms': 2, 'volume1': 1000 - 500 * pi / 3, 'volume2': 500 * pi / 3,
                            'area1': 100 * pi, 'area2': 600 + 100 * pi}),
    Case('tube_touches_four_planes', 'A round wall that touches four planes along lines: five rooms.',
         given('each', planes=block_planes([-5, -5, 0], [10, 10, 8]), tubes=[[0, 0, -2, 0, 0, 1, 5, 12]]),
         occt=each, no_scad='facets of a corner that ends in a tip do not extrapolate',
         formula=lambda p: {'rooms': 5, 'volume1': 200 - 50 * pi, 'volume2': 200 - 50 * pi,
                            'volume3': 200 - 50 * pi, 'volume4': 200 - 50 * pi, 'volume5': 200 * pi}),
    Case('crossing_cylinders', 'Two round bars that cross: the room that both enclose is chosen.',
         given('joined', cylinders=[[0, 0, -10, 0, 0, 1, 3, 20], [-10, 0, 0, 1, 0, 0, 3, 20]], pick=[[0, 0, 0]]),
         occt=joined,
         scad='intersection() { translate([0, 0, -10]) cylinder(r = 3, h = 20); rotate([0, 90, 0]) '
              'translate([0, 0, -10]) cylinder(r = 3, h = 20); }',
         formula=lambda p: {'volume': 144, 'bodies': 1}),
    Case('tube_through_ball', 'A round wall with open ends through a ball: a core and a ring.',
         given('each', balls=[[0, 0, 0, 5]], tubes=[[0, 0, -10, 0, 0, 1, 3, 20]]),
         occt=each,
         # The core: the bar with its two round ends. The ring: what lies between the bar and the ball.
         scad='''edge = acos(3 / 5);
                 rotate_extrude() polygon(concat(
                     [for (i = [0 : $fn]) let (a = -90 + i * (90 - edge) / $fn) [i == 0 ? 0 : 5 * cos(a), 5 * sin(a)]],
                     [for (i = [0 : $fn]) let (a = edge + i * (90 - edge) / $fn) [i == $fn ? 0 : 5 * cos(a), 5 * sin(a)]]));
                 translate([20, 0, 0]) rotate_extrude() polygon(
                     [for (i = [0 : $fn]) let (a = -edge + i * 2 * edge / $fn) [5 * cos(a), 5 * sin(a)]]);''',
         scad_is=apart,
         formula=lambda p: {'rooms': 2, 'volume_sum': 500 * pi / 3, 'volume1': 4 * pi / 3 * (125 - 64),
                            'volume2': 4 * pi / 3 * 64}),
    Case('ball_touches_a_tube', 'A ball that fills a tube closed by two planes, and touches it along a circle: three rooms.',
         given('each', balls=[[0, 0, 0, 5]], tubes=[[0, 0, -15, 0, 0, 1, 5, 30]],
               planes=[[0, 0, -8, 0, 0, 1], [0, 0, 8, 0, 0, 1]]),
         occt=each, no_scad='facets of a ball and a tube that touch do not extrapolate',
         formula=lambda p: {'rooms': 3, 'volume1': 25 * pi * 8 - 250 * pi / 3, 'volume2': 25 * pi * 8 - 250 * pi / 3,
                            'volume3': 500 * pi / 3}),
    Case('two_rooms_apart', 'Two rooms that do not touch are chosen: one result of two bodies.',
         given('joined', planes=block_planes([0, 0, 0], [12, 4, 5]) + [[3, 2, 2, 1, 0, 0], [8, 2, 2, 1, 0, 0]],
               pick=[[1, 2, 2], [10, 2, 2]]),
         occt=lambda p: chosen_apart(p), scad='cube([3, 4, 5]); translate([8, 0, 0]) cube([4, 4, 5]);',
         formula=lambda p: {'volume': 140, 'bodies': 2, 'faces': 12, 'edges': 24}),
    Case('no_walls', 'Nothing to make a room of: it has to be refused.',
         given('joined'), occt=joined, refused=True),
]
