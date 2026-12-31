# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""DXF lookup: the size of a dimension that is named by its words, and the place where two lines cross.

The files are written by `dxf_files.py`, whose numbers the cases take. OpenSCAD reads them itself with `dxf_dim` and
`dxf_cross`; a cube that is moved by the number, or to the place, hands it out. OpenCascade works them out from the points.
"""
import math

from judge import Case
from occt import MISSING, Refused
from ops.dxf_files import FOLDER, N

if not MISSING:
    from OCP.Geom2d import Geom2d_Line
    from OCP.Geom2dAPI import Geom2dAPI_InterCurveCurve
    from OCP.gp import gp_Circ, gp_Ax2, gp_Dir, gp_Dir2d, gp_Lin2d, gp_Pnt, gp_Pnt2d, gp_Vec

D = N['dims']
WHERE = 'str("%s/", file)' % FOLDER.replace('\\', '/')


def vector(a, b):
    return gp_Vec(float(b[0] - a[0]), float(b[1] - a[1]), 0.0)


def along(a, b, degrees):
    """How far b lies from a in a direction."""
    way = gp_Vec(math.cos(math.radians(degrees)), math.sin(math.radians(degrees)), 0.0)
    return abs(vector(a, b).Dot(way))


def apart(a, b):
    return vector(a, b).Magnitude()


def between(u, v):
    """The angle between two ways, up to half a turn."""
    return vector((0, 0), u).Angle(vector((0, 0), v))


def radius(centre, r):
    return gp_Circ(gp_Ax2(gp_Pnt(*map(float, centre), 0.0), gp_Dir(0, 0, 1)), float(r)).Radius()


def line2(a, b):
    way = gp_Dir2d(float(b[0] - a[0]), float(b[1] - a[1]))
    return Geom2d_Line(gp_Lin2d(gp_Pnt2d(float(a[0]), float(a[1])), way))


def meet(lines):
    """Where two straight lines cross, also beyond their ends."""
    found = Geom2dAPI_InterCurveCurve(line2(*lines[0]), line2(*lines[1]), 1e-9)
    if found.NbPoints() != 1:
        raise Refused('OpenCascade finds %d crossings' % found.NbPoints())
    p = found.Point(1)
    return p.X(), p.Y()


def nobody(_p):
    raise Refused('nothing settles the answer')


def size(name, why, words, value, occt, *, layer=None, origin=(0, 0), scale=1.0, no_scad=None, angle=False):
    """A dimension: its size, or an angle in radians. OpenSCAD gives angles in degrees."""
    given = dict(file='dims.dxf', words=words, origin=list(map(float, origin)), scale=float(scale))
    more = ''
    if layer is not None:
        given['layer'], more = layer, ', layer=layer'
    code = 'translate([dxf_dim(file=%s, name=words, origin=origin, scale=scale%s), 0, 0]) cube(1);' % (WHERE, more)
    turn = (lambda x: math.radians(x)) if angle else (lambda x: x)
    return Case(name, why, given, occt=lambda p: {'size': occt()}, formula=lambda p: {'size': value},
                scad=None if no_scad else code, no_scad=no_scad,
                scad_is=None if no_scad else lambda m: {'size': turn(m.box[0])})


def cross(name, why, value, *, file=None, origin=(0, 0), scale=1.0):
    file = file or name
    given = dict(file=file + '.dxf', origin=list(map(float, origin)), scale=float(scale))
    code = 'c = dxf_cross(file=%s, layer="cross", origin=origin, scale=scale); translate([c[0], c[1], 0]) cube(1);' % WHERE
    def occt(p):
        x, y = meet(N[file]['lines'])
        return {'x': (x - p.origin[0]) * p.scale, 'y': (y - p.origin[1]) * p.scale}
    return Case(name, why, given, occt=occt, formula=lambda p: dict(zip('xy', value)), scad=code,
                scad_is=lambda m: {'x': m.box[0], 'y': m.box[1]})


def refused(name, why, file, occt=nobody, **given):
    return Case(name, why, dict(file=file, **given), occt=occt, refused=True,
                no_scad='OpenSCAD gives undef and a warning, which is no judgement')


ANGLE_THREE = D['angle_three']
CASES = [
    size('width', 'A linear dimension along x.', 'width', 30.0,
         lambda: along(D['linear'][2], D['linear'][3], 0)),
    size('upright', 'A linear dimension turned by 90 degrees.', 'height', 10.0,
         lambda: along(D['upright'][2], D['upright'][3], 90)),
    size('slant', 'A linear dimension turned by 30 degrees.', 'slant', 30 * math.sqrt(3) / 2 + 5,
         lambda: along(D['turned'][2], D['turned'][3], 30)),
    size('aligned', 'The distance of two points.', 'diagonal', 50.0, lambda: apart(D['aligned'][2], D['aligned'][3])),
    size('aligned_scaled', 'A size is made larger by the scale and not moved by the origin.', 'diagonal', 125.0,
         lambda: 2.5 * apart(D['aligned'][2], D['aligned'][3]), origin=(3, 4), scale=2.5),
    size('bore', 'A radius.', 'bore', 7.0, lambda: radius(D['radius'][1], D['radius'][2])),
    size('boss', 'A diameter.', 'boss', 12.0, lambda: 2 * radius(D['diameter'][1], D['diameter'][2])),
    size('opening', 'The angle between two lines, given in radians.', 'opening', math.pi / 4,
         lambda: between((10, 0), (10, 10)), angle=True),
    size('opening_scaled', 'An angle stays as it is whatever the scale.', 'opening', math.pi / 4,
         lambda: between((10, 0), (10, 10)), scale=3.0, angle=True),
    size('outer', 'The point on the arc lies in the wider angle beside the two lines.', 'outer', 3 * math.pi / 4,
         lambda: between((-10, 0), (10, 10)), angle=True,
         no_scad='OpenSCAD 2021.01 gives the angle between the directions and passes over the point on the arc'),
    size('corner', 'The angle at a corner between the ways to two points.', 'corner', math.pi / 2,
         lambda: between((10, 0), (0, 10)), angle=True,
         no_scad='OpenSCAD 2021.01 does not support an angular dimension of three points'),
    size('ordinate_x', 'How far a point lies from the zero point along x.', 'ordx', 12.0,
         lambda: along(D['ordinate_x'][1], D['ordinate_x'][2], 0)),
    size('ordinate_y', 'How far a point lies from the zero point along y.', 'ordy', 7.0,
         lambda: along(D['ordinate_y'][1], D['ordinate_y'][2], 90)),
    size('ordinate_off', 'The zero point is not the origin.', 'offx', 10.0,
         lambda: along(D['ordinate_off'][1], D['ordinate_off'][2], 0),
         no_scad='OpenSCAD 2021.01 gives the coordinate of the point and passes over the zero point'),
    size('by_layer', 'One name stands in two layers with other sizes: the layer says which.', 'depth', 12.0,
         lambda: along(D['depth_other'][2], D['depth_other'][3], 0), layer='other'),
    cross('cross', 'Two lines that cross inside their ends.', (8.0, 8.0)),
    cross('cross_extended', 'Lines that have to be made longer to meet.', (20.0, 10.0)),
    cross('cross_slant', 'Two slanted lines.', (314 / 31, 911 / 31)),
    cross('cross_moved', 'The crossing comes with the origin and the scale.', (30.0, 24.0), file='cross_extended',
          origin=(5, -2), scale=2.0),
    refused('no_such_name', 'No dimension has these words.', 'dims.dxf', words='missing'),
    refused('two_sizes', 'Two dimensions with one name and other sizes, and no layer to choose.', 'dims.dxf',
            words='depth'),
    refused('parallel', 'Two parallel lines cross nowhere.', 'cross_parallel.dxf',
            occt=lambda p: meet(N['cross_parallel']['lines'])),
    refused('three_lines', 'Three lines do not say which crossing is meant.', 'cross_three.dxf'),
]
