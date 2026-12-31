# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""A body from a table of heights and from a picture, as `surface()` of OpenSCAD."""
import math
import os
import struct
import sys
import tempfile
import zlib

sys.path.insert(0, os.path.dirname(__file__))
import occt
from judge import Case
from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon,
                                BRepBuilderAPI_MakeSolid, BRepBuilderAPI_MakeWire, BRepBuilderAPI_Sewing)
from OCP.GeomAbs import GeomAbs_C2
from OCP.GeomAPI import GeomAPI_PointsToBSplineSurface
from OCP.Approx import Approx_IsoParametric
from OCP.ShapeFix import ShapeFix_Solid
from OCP.ShapeUpgrade import ShapeUpgrade_UnifySameDomain
from OCP.TColgp import TColgp_Array2OfPnt
from OCP.TopAbs import TopAbs_SHELL
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Pnt

FOLDER = tempfile.gettempdir().replace(os.sep, '/')     # OpenSCAD takes a backslash for a sign of its own


def bottom(rows, floor):
    """The z of the floor: a number, or as OpenSCAD has it."""
    low = min(map(min, rows))
    return min(low - 1, 0.0) if floor == 'openscad' else float(floor)


def facets(rows, cell, floor, centred):
    """Triangles of the faceted body: four in each cell around its middle, walls down to a floor."""
    ny, nx = len(rows), len(rows[0])
    dx, dy = cell
    x0, y0 = (-dx * (nx - 1) / 2, -dy * (ny - 1) / 2) if centred else (0.0, 0.0)
    floor = bottom(rows, floor)
    at = lambda i, j, z: (x0 + dx * i, y0 + dy * j, z)
    out = []
    for j in range(ny - 1):
        for i in range(nx - 1):
            corners = [at(i, j, rows[j][i]), at(i + 1, j, rows[j][i + 1]), at(i + 1, j + 1, rows[j + 1][i + 1]),
                       at(i, j + 1, rows[j + 1][i])]
            middle = at(i + 0.5, j + 0.5, sum(c[2] for c in corners) / 4)
            out += [(corners[k], corners[(k + 1) % 4], middle) for k in range(4)]
    rim = [(i, 0) for i in range(nx - 1)] + [(nx - 1, j) for j in range(ny - 1)]
    rim += [(i, ny - 1) for i in range(nx - 1, 0, -1)] + [(0, j) for j in range(ny - 1, 0, -1)]
    middle = at((nx - 1) / 2, (ny - 1) / 2, floor)
    for k, (i, j) in enumerate(rim):
        m, n = rim[(k + 1) % len(rim)]
        a, b = at(i, j, rows[j][i]), at(m, n, rows[n][m])
        c, d = at(i, j, floor), at(m, n, floor)
        out += [(c, d, b), (c, b, a), (middle, d, c)]
    return out


def sewn(triangles):
    sewing = BRepBuilderAPI_Sewing(1e-7)
    for triangle in triangles:
        wire = BRepBuilderAPI_MakePolygon(*[gp_Pnt(*p) for p in triangle], True).Wire()
        sewing.Add(BRepBuilderAPI_MakeFace(wire, True).Face())
    sewing.Perform()
    shells = TopExp_Explorer(sewing.SewedShape(), TopAbs_SHELL)
    solid = BRepBuilderAPI_MakeSolid(TopoDS.Shell_s(shells.Current())).Solid()
    fix = ShapeFix_Solid(solid)
    fix.Perform()
    unify = ShapeUpgrade_UnifySameDomain(fix.Solid(), True, True, False)
    unify.Build()
    return unify.Shape()


def table(p):
    return facets(p.rows, p.cell, p.floor, p.centred)


def formula(p):
    floor = bottom(p.rows, p.floor)
    dx, dy = p.cell
    total = 0.0
    for j in range(len(p.rows) - 1):
        for i in range(len(p.rows[0]) - 1):
            a, b = p.rows[j], p.rows[j + 1]
            total += ((a[i] + a[i + 1] + b[i] + b[i + 1]) / 4 - floor) * dx * dy
    return {'volume': total}


def surface(name, rows, cell, floor, centred):
    """OpenSCAD's `surface()` of a table written to a file; another floor by a slab under it or a cut."""
    path = '%s/openscad_heights_%s.dat' % (FOLDER, name)
    with open(path, 'w') as out:
        out.write(''.join(' '.join(repr(float(h)) for h in row) + '\n' for row in rows))
    nx, ny = len(rows[0]), len(rows)
    own, z = bottom(rows, 'openscad'), bottom(rows, floor)
    body = 'surface(file="%s", center=%s);' % (path, 'true' if centred else 'false')
    at = [-(nx - 1) / 2, -(ny - 1) / 2] if centred else [0, 0]
    if z < own:
        body = 'union() { %s translate([%r, %r, %r]) cube([%d, %d, %r]); }' % (
            body, at[0], at[1], z, nx - 1, ny - 1, own - z + 0.02)
    elif z > own:
        high = max(map(max, rows))
        body = 'intersection() { %s translate([%r, %r, %r]) cube([%d, %d, %r]); }' % (
            body, at[0] - 1, at[1] - 1, z, nx + 1, ny + 1, high - z + 1)
    return 'scale([%r, %r, 1]) %s' % (cell[0], cell[1], body)


def case(name, why, rows, cell=(1.0, 1.0), floor='openscad', centred=False, **more):
    given = dict(rows=rows, cell=list(cell), floor=floor, centred=centred)
    return Case(name, why, given, occt=lambda p: sewn(table(p)),
                scad=lambda: surface(name, rows, cell, floor, centred), formula=formula, **more)


def interpolated(p):
    """The smooth body by OpenCascade's own interpolation, with the parameters in equal steps."""
    ny, nx = len(p.rows), len(p.rows[0])
    dx, dy = p.cell
    x0, y0 = (-dx * (nx - 1) / 2, -dy * (ny - 1) / 2) if p.centred else (0.0, 0.0)
    points = TColgp_Array2OfPnt(1, nx, 1, ny)
    for i in range(nx):
        for j in range(ny):
            points.SetValue(i + 1, j + 1, gp_Pnt(x0 + dx * i, y0 + dy * j, p.rows[j][i]))
    maker = GeomAPI_PointsToBSplineSurface()
    maker.Interpolate(points, Approx_IsoParametric, False)
    surface = maker.Surface()
    floor = bottom(p.rows, p.floor)
    x1, y1 = x0 + dx * (nx - 1), y0 + dy * (ny - 1)
    sewing = BRepBuilderAPI_Sewing(1e-7)
    sewing.Add(BRepBuilderAPI_MakeFace(surface, 1e-7).Face())
    low = [(x0, y0, floor), (x1, y0, floor), (x1, y1, floor), (x0, y1, floor)]
    sewing.Add(occt.polygon(low))
    u0, u1, v0, v1 = surface.Bounds()
    # Each wall: the rim of the top, two upright lines and one on the floor, as a flat face
    rims = [(surface.VIso(v0), 0, 1), (surface.UIso(u1), 1, 2), (surface.VIso(v1), 3, 2), (surface.UIso(u0), 0, 3)]
    for rim, a, b in rims:
        first, last = rim.FirstParameter(), rim.LastParameter()
        one, two = rim.Value(first), rim.Value(last)
        wire = BRepBuilderAPI_MakeWire()
        wire.Add(BRepBuilderAPI_MakeEdge(rim).Edge())
        wire.Add(BRepBuilderAPI_MakeEdge(two, gp_Pnt(*low[b])).Edge())
        wire.Add(BRepBuilderAPI_MakeEdge(gp_Pnt(*low[b]), gp_Pnt(*low[a])).Edge())
        wire.Add(BRepBuilderAPI_MakeEdge(gp_Pnt(*low[a]), one).Edge())
        sewing.Add(BRepBuilderAPI_MakeFace(wire.Wire(), True).Face())
    sewing.Perform()
    shells = TopExp_Explorer(sewing.SewedShape(), TopAbs_SHELL)
    fix = ShapeFix_Solid(BRepBuilderAPI_MakeSolid(TopoDS.Shell_s(shells.Current())).Solid())
    fix.Perform()
    return fix.Solid()


def grid(nx, ny, f):
    return [[float(f(i, j)) for i in range(nx)] for j in range(ny)]


def bicubic(x, y):
    """A surface of degree 3 in x and in y, which the spline through its values gives back exactly."""
    return 8 + 0.3 * x - 0.02 * x * x + 0.001 * x ** 3 + 0.2 * y - 0.01 * y ** 3 / 3 + 0.004 * x * y


def whole(f, width, depth, floor, n=4000):
    """The volume between f and the floor by Gauss-Legendre with 3 points, exact for degree 5."""
    nodes = [(-math.sqrt(0.6), 5 / 9), (0.0, 8 / 9), (math.sqrt(0.6), 5 / 9)]
    total = sum(wa * wb * (f(width / 2 * (1 + a), depth / 2 * (1 + b)) - floor) for a, wa in nodes for b, wb in nodes)
    return total * width * depth / 4


def smooth(name, why, rows, cell, floor, centred=False, volume=None, **more):
    given = dict(rows=rows, cell=list(cell), floor=float(floor), centred=centred)
    extra = {} if volume is None else {'formula': lambda p: {'volume': volume, 'faces': 6, 'edges': 12}}
    return Case(name, why, given, occt=interpolated, no_scad='OpenSCAD has no smooth surface through a table',
                **extra, **more)


def picture(width, height, kind, dots):
    raw = b''.join(b'\0' + bytes(c for d in dots[y * width:(y + 1) * width] for c in (d if kind else [d]))
                   for y in range(height))

    def chunk(t, d):
        return struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))

    head = struct.pack('>IIBBBBB', width, height, 8, 2 if kind else 0, 0, 0, 0)
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', head) + chunk(b'IDAT', zlib.compress(raw)) + chunk(b'IEND', b'')


def shades(width, height, colours, dots, invert):
    """Heights of a picture as OpenSCAD counts them, the lowest row first."""
    def v(d):
        return (0.2126 * d[0] + 0.7152 * d[1] + 0.0722 * d[2]) / 255 if colours else d / 255
    base, sign = (100 / 255, -1) if invert else (0, 1)
    return [[base + sign * v(dots[y * width + x]) * 100 for x in range(width)] for y in range(height - 1, -1, -1)]


def from_picture(name, why, width, height, dots, colours=False, invert=False):
    def scad():
        path = '%s/openscad_heights_%s.png' % (FOLDER, name)
        with open(path, 'wb') as out:
            out.write(picture(width, height, colours, dots))
        return 'surface(file="%s", invert=%s);' % (path, 'true' if invert else 'false')

    def rows(p):
        return shades(p.width, p.height, p.colours, p.dots, p.invert)

    given = dict(width=width, height=height, dots=dots, colours=colours, invert=invert)
    return Case(name, why, given, scad=scad,
                occt=lambda p: sewn(facets(rows(p), [1, 1], 'openscad', False)),
                formula=lambda p: formula(__import__('types').SimpleNamespace(rows=rows(p), cell=[1, 1], floor='openscad')))


BUMPS = grid(7, 5, lambda i, j: 3 + ((i * 3 + j * 5) % 7) * 0.5)
CASES = [
    case('two_cells', 'Two cells whose middles are the means of their corners.', [[1, 2, 3], [4, 5, 6]]),
    case('below_zero', 'Negative heights: the floor follows the lowest one.', [[8, 1, -5, 2], [2, -9, 4, 11], [-3, 7, 9, -2]]),
    case('centred', 'The middle of the rectangle stands on the z axis.', BUMPS, centred=True),
    case('flat', 'All heights equal: a box with six faces.', grid(4, 3, lambda i, j: 2), floor=-1.0),
    case('plane', 'Heights on a slanted plane: all facets become one face.', grid(5, 4, lambda i, j: 1 + i + 2 * j)),
    case('thick_floor', 'A floor far below the lowest height.', BUMPS, floor=-5.0),
    case('cut_floor', 'A floor above the one that OpenSCAD makes.', BUMPS, floor=2.0),
    case('wide_cells', 'Cells that are not squares.', BUMPS, cell=(3.0, 1.25)),
    case('far_up', 'Heights around 500 mm that differ by a quarter.', grid(4, 4, lambda i, j: 500 + 0.25 * ((i + j) % 2)),
         cell=(10.0, 10.0)),
    case('waves', 'Many cells of a wavy top.', grid(16, 12, lambda i, j: 4 + round(math.sin(i / 2) * math.cos(j / 3) * 8) / 4),
         cell=(2.0, 2.0)),
    case('steps', 'Steps between neighbouring heights: tall narrow facets.', grid(6, 3, lambda i, j: 20 if i % 2 else 0),
         cell=(0.5, 4.0)),
    from_picture('picture_grey', 'A grey picture: black is 0, white is 100 and the top row is at the largest y.', 4, 3,
                 [0, 60, 120, 255, 10, 10, 200, 30, 255, 0, 90, 45]),
    from_picture('picture_colours', 'A colour picture: brightness by the weights of BT.709.', 3, 3,
                 [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0], [128, 128, 128], [0, 0, 0],
                  [255, 255, 255], [12, 200, 99], [90, 20, 160]], colours=True),
    from_picture('picture_inverted', 'An inverted picture, counted as OpenSCAD counts it.', 3, 2,
                 [0, 100, 200, 255, 50, 5], invert=True),
    smooth('smooth_plane', 'Heights of a slanted plane: the spline is that plane.',
           grid(6, 5, lambda i, j: 4 + 0.5 * i + 0.25 * j), (2.0, 3.0), 3.0,
           volume=(4 + 0.5 * 2.5 + 0.25 * 2 - 3) * 10 * 12),
    smooth('smooth_cubic', 'Values of a surface of degree 3 come back exactly, so the integral is known.',
           grid(8, 7, lambda i, j: bicubic(i * 2.0, j * 2.5)), (2.0, 2.5), -1.0,
           volume=whole(bicubic, 14.0, 15.0, -1.0)),
    smooth('smooth_waves', 'A wavy seat with many heights.',
           grid(9, 8, lambda i, j: 12 + 3 * math.sin(i * 0.8) * math.cos(j * 0.7)), (5.0, 5.0), 5.0),
    smooth('smooth_centred', 'Centred, with a bump in the middle and no other bend.',
           grid(5, 5, lambda i, j: 9 if (i, j) == (2, 2) else 5), (4.0, 4.0), 1.0, centred=True),
    smooth('smooth_low_hills', 'Five by six heights on a plate 200 mm wide with low hills.',
           grid(5, 6, lambda i, j: 3 + 1.0 * ((i * j) % 3)), (50.0, 40.0), 0.5),
]
