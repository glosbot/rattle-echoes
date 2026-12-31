# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Shapes that go into files and come back, and the reading and writing of files with OpenCascade as a finished program.

The files lie in `io/tests/iges/data` and `io/tests/brep/data`. `make.py` beside this file makes them again.
"""
import math
import os

import numpy as np
from numpy.polynomial import Polynomial as Poly

import occt
from judge import Case
from occt import (Refused, box, common, compound, cone, cut, cylinder, edges, extrude, faces, fillet, join, line, mirrored, moved,
                  polygon, revolve, solids, sphere, torus, turned)

IO = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', '..', 'io'))
pi = math.pi

SPLINE = '''
function mix(a, b, t) = a * (1 - t) + b * t;
function at(p, t) = len(p) == 1 ? p[0] : at([for (i = [0 : len(p) - 2]) mix(p[i], p[i + 1], t)], t);
function run(p) = [for (i = [0 : $fn]) at(p, i / $fn)];
'''


def bezier(poles):
    from OCP.Geom import Geom_BezierCurve
    from OCP.gp import gp_Pnt
    from OCP.TColgp import TColgp_Array1OfPnt
    row = TColgp_Array1OfPnt(1, len(poles))
    for i, p in enumerate(poles):
        row.SetValue(i + 1, gp_Pnt(*p))
    return Geom_BezierCurve(row)


def edge(curve, *ends):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
    return occt.done(BRepBuilderAPI_MakeEdge(curve, *ends), 'an edge')


def wire(*pieces):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeWire
    from OCP.TopoDS import TopoDS
    maker = BRepBuilderAPI_MakeWire()
    for piece in pieces:
        maker.Add(TopoDS.Edge_s(piece))
    return occt.done(maker, 'a wire')


def filled(*pieces):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
    from OCP.TopoDS import TopoDS
    return occt.done(BRepBuilderAPI_MakeFace(TopoDS.Wire_s(wire(*pieces))), 'a face')


def polynomials(poles):
    """The coordinates of a Bezier curve as polynomials."""
    n, t = len(poles) - 1, Poly([0, 1])
    base = [math.comb(n, i) * t ** i * (1 - t) ** (n - i) for i in range(n + 1)]
    return [sum(p[k] * b for p, b in zip(poles, base)) for k in range(len(poles[0]))]


def over(poly):
    whole = poly.integ()
    return whole(1) - whole(0)


def plate(p):
    w, d, h = p.size
    return cut(box(p.size, (-w / 2, -d / 2, 0)), cylinder(p.r, h + 4, (0, 0, -2)))


PLATE = '''module plate() difference() { translate([-size[0]/2, -size[1]/2, 0]) cube(size);
  translate([0, 0, -2]) cylinder(r = r, h = size[2] + 4); }
'''


def plate_is(p, count=1):
    w, d, h = p.size
    volume = (w * d - pi * p.r ** 2) * h
    return {'volume': count * volume, 'area': count * (2 * volume / h + 2 * (w + d) * h + 2 * pi * p.r * h),
            'faces': 7 * count, 'edges': 14 * count, 'bodies': count}


def vase(p):
    low, high = p.poles[0], p.poles[-1]
    at = [(r, 0, z) for r, z in p.poles]
    return revolve(filled(edge(bezier(at)), line(at[-1], (0, 0, high[1])), line((0, 0, high[1]), (0, 0, low[1])),
                          line((0, 0, low[1]), at[0])))


def vase_is(p):
    r, z = polynomials(p.poles)
    high, up = r.deriv(), z.deriv()
    volume, middle = pi * over(r * r * up), pi * over(r * r * up * z)
    middle /= volume
    # The length of the curve has no closed form: Gauss with 64 points
    at, weight = np.polynomial.legendre.leggauss(64)
    t = (at + 1) / 2
    side = float(np.sum(weight / 2 * 2 * pi * r(t) * np.hypot(high(t), up(t))))
    lying = pi * over(r ** 4 * up) / 4 + pi * over(r * r * (z - middle) ** 2 * up)
    return {'volume': volume, 'centre': [0, 0, middle], 'faces': 3, 'edges': 2, 'bodies': 1,
            'area': side + pi * (r(0) ** 2 + r(1) ** 2), 'inertia': [lying, lying, pi / 2 * over(r ** 4 * up), 0, 0, 0]}


def wave(p):
    at = [(x, y, 0) for x, y in p.poles]
    last, back = (at[-1][0], p.top, 0), (at[0][0], p.top, 0)
    return extrude(filled(edge(bezier(at)), line(at[-1], last), line(last, back), line(back, at[0])), p.by)


def wave_is(p):
    x, y = polynomials(p.poles)
    return {'volume': over((p.top - y) * x.deriv()) * p.by[2], 'faces': 6, 'edges': 12, 'bodies': 1}


def oval(p):
    from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt
    from OCP.Geom import Geom_Ellipse
    axes = gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0))
    return extrude(filled(edge(Geom_Ellipse(axes, p.a, p.b))), (0, 0, p.h))


def oval_is(p):
    a, b, h = p.a, p.b, p.h
    volume, t = pi * a * b * h, np.arange(256) * 2 * pi / 256
    # A sum over a whole turn is exact to the last digits
    around = float(np.sum(np.hypot(a * np.sin(t), b * np.cos(t)))) * 2 * pi / 256
    return {'volume': volume, 'area': 2 * pi * a * b + around * h, 'centre': [0, 0, h / 2], 'faces': 3, 'edges': 2,
            'inertia': [volume * (b * b / 4 + h * h / 12), volume * (a * a / 4 + h * h / 12), volume * (a * a + b * b) / 4,
                        0, 0, 0]}


def hopper(p):
    """Straight lines from each side of a square to the one above, which is smaller and turned."""
    from OCP.BRepOffsetAPI import BRepOffsetAPI_ThruSections
    from OCP.TopoDS import TopoDS
    low, high = corners(p)
    maker = BRepOffsetAPI_ThruSections(True, True)
    for ring in (low, high):
        maker.AddWire(TopoDS.Wire_s(wire(*[line(ring[i], ring[(i + 1) % 4]) for i in range(4)])))
    return occt.done(maker, 'a loft')


def corners(p):
    def ring(side, turn, z):
        at = [math.radians(turn + 90 * i) for i in range(4)]
        return [(side * math.cos(a), side * math.sin(a), z) for a in at]
    return ring(p.low, 0, 0), ring(p.high, p.turn, p.h)


def hopper_is(p):
    low, high = corners(p)
    t = Poly([0, 1])
    at = [[a[k] * (1 - t) + b[k] * t for k in (0, 1)] for a, b in zip(low, high)]
    area = sum((at[i][0] * at[(i + 1) % 4][1] - at[(i + 1) % 4][0] * at[i][1]) / 2 for i in range(4))
    return {'volume': over(area) * p.h, 'faces': 6, 'edges': 12, 'bodies': 1}


HOPPER = '''
n = $fn / 4;
function low_at(k) = [low * cos(90 * k), low * sin(90 * k), 0];
function high_at(k) = [high * cos(turn + 90 * k), high * sin(turn + 90 * k), h];
function there(k, s, t) = (1 - t) * ((1 - s) * low_at(k) + s * low_at(k + 1)) + t * ((1 - s) * high_at(k) + s * high_at(k + 1));
rings = [for (i = [0 : n]) [for (k = [0 : 3], j = [0 : n - 1]) there(k, j / n, i / n)]];
m = 4 * n;
polyhedron([for (r = rings) each r], concat([[for (k = [0 : m - 1]) k], [for (k = [m - 1 : -1 : 0]) m * n + k]],
  [for (i = [0 : n - 1], k = [0 : m - 1]) let (a = m * i + k, b = m * i + (k + 1) % m)
     each ((i + k) % 2 == 0 ? [[a, a + m, b], [b, a + m, b + m]] : [[a, a + m, b + m], [a, b + m, b]])]));
'''


def rounded(p):
    body = box(p.size)
    return fillet(body, p.r, edges(body))


def rounded_is(p):
    a, b, c = (x - 2 * p.r for x in p.size)
    r = p.r
    return {'volume': a * b * c + 2 * r * (a * b + b * c + c * a) + pi * r * r * (a + b + c) + 4 / 3 * pi * r ** 3,
            'area': 2 * (a * b + b * c + c * a) + 2 * pi * r * (a + b + c) + 4 * pi * r * r, 'bodies': 1}


def crossed(p):
    return join(cylinder(p.r, 2 * p.h, (0, 0, -p.h)), cylinder(p.r2, 2 * p.h2, (-p.h2, 0, 0), (1, 0, 0)))


def tip_is(p):
    volume = pi * p.h / 3 * p.r ** 2
    lying = volume * (3 / 20 * p.r ** 2 + 3 / 80 * p.h ** 2)
    return {'volume': volume, 'faces': 2, 'inertia': [lying, lying, 0.3 * volume * p.r ** 2, 0, 0, 0]}


def ring_is(p):
    volume = 2 * pi ** 2 * p.ring * p.tube ** 2
    lying = volume * (p.ring ** 2 / 2 + 5 / 8 * p.tube ** 2)
    return {'volume': volume, 'area': 4 * pi ** 2 * p.ring * p.tube, 'faces': 1, 'edges': 0,
            'inertia': [lying, lying, volume * (p.ring ** 2 + 0.75 * p.tube ** 2), 0, 0, 0]}


def bead_is(p):
    half = (p.r ** 2 - p.hole ** 2) ** 0.5
    volume = 4 / 3 * pi * half ** 3
    around = volume * (2 * p.r ** 2 + 3 * p.hole ** 2) / 5
    lying = around / 2 + 4 / 15 * pi * half ** 5
    return {'volume': volume, 'faces': 2, 'edges': 2, 'area': 4 * pi * (p.r + p.hole) * half,
            'inertia': [lying, lying, around, 0, 0, 0]}


def splined(shape):
    """The same faces as rational splines. OpenCascade integrates the side of an ellipse, and that of a free curve that turns,
    around a whole turn with too few steps: 0.25 % beside the closed formula. Its splines are divided at their knots.

    Where a turn begins at -2e-15 instead of 0, this step of OpenCascade spoils the face, and its other way is taken."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_NurbsConvert
    from OCP.BRepCheck import BRepCheck_Analyzer
    from OCP.ShapeCustom import ShapeCustom
    result = occt.done(BRepBuilderAPI_NurbsConvert(shape, True), 'splines')
    if BRepCheck_Analyzer(result).IsValid():
        return result
    return ShapeCustom.ConvertToBSpline_s(shape, True, True, True, False)


class Shape:
    def __init__(self, why, given, occt, scad=None, formula=None, **more):
        self.why, self.given, self.occt, self.scad, self.formula, self.more = why, given, occt, scad, formula, more


SPHERE = lambda r: 4 / 3 * pi * r ** 3
#: A ball and other bodies in the same way in every file.
SHAPES = {
    'box': Shape('A box: six flat faces, the simplest file', {'size': [10, 20, 30]}, lambda p: box(p.size), 'cube(size);',
                 lambda p: {'volume': np.prod(p.size), 'faces': 6, 'edges': 12, 'bodies': 1}),
    'bar': Shape('A bar: a face that closes on itself at a seam', {'r': 5, 'h': 10}, lambda p: cylinder(p.r, p.h),
                 'cylinder(r = r, h = h);', lambda p: {'volume': pi * p.r ** 2 * p.h, 'faces': 3, 'edges': 2}),
    'cone': Shape('A cone without its tip, narrower at the top', {'r1': 5, 'r2': 2, 'h': 8}, lambda p: cone(p.r1, p.r2, p.h),
                  'cylinder(r1 = r1, r2 = r2, h = h);',
                  lambda p: {'volume': pi * p.h / 3 * (p.r1 ** 2 + p.r1 * p.r2 + p.r2 ** 2), 'faces': 3}),
    'tip': Shape('A cone with its tip, where an edge has no length', {'r': 5, 'h': 8}, lambda p: cone(p.r, 0, p.h),
                 'cylinder(r1 = r, r2 = 0, h = h);', tip_is),
    'ball': Shape('A ball: one face with a seam and two poles', {'r': 5}, lambda p: sphere(p.r),
                  'rotate_extrude() intersection() { circle(r); translate([0, -r]) square([r, 2 * r]); }',
                  lambda p: {'volume': SPHERE(p.r), 'area': 4 * pi * p.r ** 2, 'faces': 1, 'edges': 0}),
    'ring': Shape('A ring: one face that closes in both directions and has no real border', {'ring': 8, 'tube': 3},
                  lambda p: torus(p.ring, p.tube), 'rotate_extrude() translate([ring, 0]) circle(tube);',
                  ring_is),
    'plate': Shape('A plate with a hole: a face with an inner border', {'size': [20, 20, 10], 'r': 4}, plate,
                   PLATE + 'plate();', plate_is),
    'crossed': Shape('Two bars that cross: free curves in space on two round faces', {'r': 4, 'h': 10, 'r2': 3, 'h2': 12},
                     crossed, 'union() { translate([0, 0, -h]) cylinder(r = r, h = 2 * h);'
                     ' translate([-h2, 0, 0]) rotate([0, 90, 0]) cylinder(r = r2, h = 2 * h2); }', lambda p: {'bodies': 1}),
    'bead': Shape('A ball with a hole through it: a zone without its poles', {'r': 6, 'hole': 3},
                  lambda p: cut(sphere(p.r), cylinder(p.hole, 4 * p.r, (0, 0, -2 * p.r))),
                  'last = acos(hole / r); rotate_extrude() polygon([for (i = [0 : $fn / 2]) let (a = last * (4 * i / $fn - 1))'
                  ' r * [cos(a), sin(a)]]);',
                  bead_is),
    'hollow': Shape('A box with a hollow that nobody sees: a solid with two skins', {'size': [10, 10, 10], 'r': 3},
                    lambda p: cut(box(p.size), sphere(p.r, [x / 2 for x in p.size])),
                    'difference() { cube(size); translate(size / 2) sphere(r); }',
                    lambda p: {'volume': np.prod(p.size) - SPHERE(p.r), 'cavities': 1, 'bodies': 1, 'faces': 7}),
    'rounded': Shape('A box with all edges round: every corner is a piece of a ball', {'size': [10, 20, 30], 'r': 2}, rounded,
                     'translate([r, r, r]) minkowski() { cube([size[0] - 2 * r, size[1] - 2 * r, size[2] - 2 * r]); sphere(r); }',
                     rounded_is),
    'sector': Shape('A profile turned by a third of a circle: a cone, a slanted ring face, two flat ends',
                    {'profile': [[4, 0], [9, 0], [7, 6], [4, 5]], 'angle': 120},
                    lambda p: revolve(polygon([(x, 0, z) for x, z in p.profile]), p.angle),
                    'rotate_extrude(angle = angle) polygon(profile);', lambda p: {'faces': 6, 'edges': 12, 'bodies': 1}),
    'vase': Shape('A body turned from a free curve', {'poles': [[4, 0], [8, 3], [1, 6], [5, 10]]}, vase,
                  SPLINE + 'rotate_extrude() polygon(concat([[0, poles[0][1]]], run(poles), [[0, poles[3][1]]]));', vase_is, as_splines=True),
    'wave': Shape('A free curve pushed along a slanted line', {'poles': [[0, 0], [3, 4], [6, -3], [10, 3]], 'top': 9,
                                                             'by': [1, 1, 5]}, wave,
                  SPLINE + '''multmatrix([[1, 0, by[0] / by[2], 0], [0, 1, by[1] / by[2], 0], [0, 0, 1, 0]])
linear_extrude(by[2]) polygon(concat(run(poles), [[poles[3][0], top], [poles[0][0], top]]));''', wave_is),
    'oval': Shape('An ellipse pushed upwards: its edge is one whole ellipse', {'a': 6, 'b': 4, 'h': 5}, oval,
                  'linear_extrude(h) scale([a, b]) circle(1);', oval_is, as_splines=True,
                  wider={'inertia': 1e-4}, wider_why='Also of the splines OpenCascade takes too few steps: the formula of the '
                  'ellipse says 2293.36264, OpenSCAD 2293.36259, OpenCascade 2293.47689'),
    'hopper': Shape('A square pulled to a smaller one that is turned: four twisted faces', {'low': 10, 'high': 6, 'turn': 30, 'h': 12},
                    hopper, HOPPER, hopper_is),
    'far': Shape('A plate some metres away: the digits of the file have to reach', {'size': [20, 20, 10], 'r': 4,
                                                                                   'at': [5000, -3000, 800]},
                 lambda p: moved(plate(p), p.at), PLATE + 'translate(at) plate();', plate_is),
    'tiny': Shape('A hole of a tenth of a millimetre in a large block', {'size': [100, 100, 100], 'r': 0.05, 'deep': 0.5},
                  lambda p: cut(box(p.size), cylinder(p.r, 2 * p.deep, (50, 50, p.size[2] - p.deep))),
                  None,
                  lambda p: {'volume': np.prod(p.size) - pi * p.r ** 2 * p.deep, 'faces': 8, 'edges': 14},
                  no_scad='the hole is a part of 0.000000004 of the volume, less than its facets are measured with'),
    'touching': Shape('Two boxes that touch in one edge, which four faces share', {'size': [10, 10, 10]},
                      lambda p: join(box(p.size), box(p.size, (p.size[0], p.size[1], 0))), None,
                      lambda p: {'volume': 2 * np.prod(p.size), 'bodies': 2, 'faces': 12},
                      no_scad='one edge for four faces is no body for OpenSCAD'),
    'mirror': Shape('A mirrored plate: OpenCascade keeps its axes left-handed', {'size': [20, 14, 10], 'r': 4},
                    lambda p: moved(mirrored(plate(p), (1, 1, 0)), (3, 0, 0)), PLATE + 'translate([3, 0, 0]) mirror([1, 1, 0]) plate();',
                    plate_is),
    'places': Shape('One plate at three places, moved and turned', {'size': [20, 20, 10], 'r': 4, 'at': [30, 0, 0],
                                                                 'at2': [0, 30, 0], 'turn': 30},
                    lambda p: (lambda one: compound([one, moved(one, p.at), turned(moved(one, p.at2), p.turn)]))(plate(p)),
                    PLATE + 'plate(); translate(at) plate(); rotate([0, 0, turn]) translate(at2) plate();',
                    lambda p: plate_is(p, 3)),
    'sheet': Shape('Two flat faces that share an edge: a surface body', {'side': 5},
                   lambda p: extrude(wire(line((0, 0, 0), (p.side, 0, 0)), line((p.side, 0, 0), (p.side, p.side, 0))), (0, 0, p.side)),
                   'translate([-1, -1, 0]) cube([side, 1, side]); translate([side, 0, 0]) cube([1, side, side]);',
                   lambda p: {'area': 2 * p.side ** 2, 'faces': 2}, scad_is=lambda m: {'area': m.volume}),
}
#: The parts of a file that a judge or our kernel reads.
ENDINGS = {'solids': 'igs', 'faces': 'igs', 'inch': 'igs', 'inch_faces': 'igs', 'brep': 'brep'}


def path(who, shape, how):
    """The file of a shape from the folder of the crate: `who` is `occt` or `ours`."""
    kind = 'brep' if ENDINGS[how] == 'brep' else 'iges'
    return 'tests/%s/data/%s/%s%s.%s' % (kind, who, shape, '' if kind == 'brep' else '_' + how, ENDINGS[how])


def read(file):
    """What OpenCascade reads out of a file. Loose faces are sewn together, as the reader of a file has to do."""
    file = os.path.join(IO, file)
    if not os.path.exists(file):
        raise FileNotFoundError(file)
    if file.endswith('.brep'):
        from OCP.BRep import BRep_Builder
        from OCP.BRepTools import BRepTools
        from OCP.TopoDS import TopoDS_Shape
        shape = TopoDS_Shape()
        if not BRepTools.Read_s(shape, file, BRep_Builder()) or shape.IsNull():
            raise Refused('OpenCascade cannot read the file')
        return shape
    from OCP.IFSelect import IFSelect_RetDone
    from OCP.IGESControl import IGESControl_Reader
    reader = IGESControl_Reader()
    if reader.ReadFile(file) != IFSelect_RetDone:
        raise Refused('OpenCascade cannot read the file')
    reader.TransferRoots()
    if not reader.NbShapes():
        raise Refused('OpenCascade finds no shape in the file')
    shape = reader.OneShape()
    return shape if solids(shape) or not faces(shape) else sewn(shape)


def sewn(shape):
    """The solids that loose faces make together, or a surface body where they leave a gap. A skin inside another is a hollow.

    The faces become splines: a cylinder comes back as a turned line, which OpenCascade integrates too coarsely."""
    from OCP.BRep import BRep_Builder, BRep_Tool
    from OCP.BRepBuilderAPI import BRepBuilderAPI_Sewing
    from OCP.BRepLib import BRepLib
    from OCP.TopAbs import TopAbs_SHELL
    from OCP.TopoDS import TopoDS, TopoDS_Shell, TopoDS_Solid
    build, maker = BRep_Builder(), BRepBuilderAPI_Sewing(1e-5)
    maker.Add(shape)
    maker.Perform()
    whole = maker.SewedShape()
    skins = [TopoDS.Shell_s(shell) for shell in occt.parts(whole, TopAbs_SHELL)]
    known = {face.HashCode(2 ** 31 - 1) if hasattr(face, 'HashCode') else hash(face) for skin in skins for face in faces(skin)}
    for face in faces(whole):
        # A ball or a ring is a skin alone
        if (face.HashCode(2 ** 31 - 1) if hasattr(face, 'HashCode') else hash(face)) not in known:
            skin = TopoDS_Shell()
            build.MakeShell(skin)
            build.Add(skin, face)
            skins.append(skin)
    result = []
    for skin in skins:
        if not BRep_Tool.IsClosed_s(skin):
            return splined(whole)
        skin.Closed(True)
        solid = TopoDS_Solid()
        build.MakeSolid(solid)
        build.Add(solid, skin)
        BRepLib.OrientClosedSolid_s(solid)
        result.append(splined(solid))
    result.sort(key=lambda solid: -volume(solid))
    if len(result) == 2 and volume(common(*result)) > 0.999 * volume(result[1]):
        return cut(*result)
    return result[0] if len(result) == 1 else compound(result)


def volume(shape):
    from OCP.BRepGProp import BRepGProp
    from OCP.GProp import GProp_GProps
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, props)
    return props.Mass()


def cases(chosen, who):
    """A case for each shape and way: files of OpenCascade beside the shape itself, or our files as OpenCascade reads them."""
    ways = {'solids': 'as a solid', 'faces': 'as trimmed faces', 'inch': 'as a solid in inches',
            'inch_faces': 'as trimmed faces in inches', 'brep': 'as BREP'}
    result = []
    for name, how in chosen:
        shape, file = SHAPES[name], path(who, name, how)
        made = shape.occt if who == 'occt' else (lambda p: read(p.file))
        more = dict(shape.more)
        if more.pop('as_splines', False):
            made = (lambda made: lambda p: splined(made(p)))(made)
        if 'faces' in how and who == 'ours' and name in ('tip', 'ring', 'bead'):
            more.update(wider={'inertia': 1e-4}, wider_why='After sewing OpenCascade integrates splines around a whole turn with '
                        'too few steps, up to 0.00007 beside the formula')
        if shape.scad:
            more['scad'] = shape.scad
        result.append(Case(name if how == 'brep' else name + '_' + how, '%s, %s.' % (shape.why, ways[how]),
                           {'file': file, **shape.given}, occt=made, formula=shape.formula, **more))
    return result
