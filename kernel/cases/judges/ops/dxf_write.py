# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""DXF write: the kernel writes a drawing of the numbers, and the filled areas of that file become plates.

The test `io/tests/judged_dxf.rs` builds each drawing from the numbers of its case. The file that it writes is kept in
`../judged/dxf_files/ours_NAME.dxf`, where the test sees that the writer still gives the same bytes. OpenSCAD reads that
very file; OpenCascade and the formulas work from the numbers. Without the kept file a case is judged without OpenSCAD:
`DXF_OUT=folder` lets the test write the files, then `judge.py write dxf_write` judges with them.
"""
import math
import os

from judge import Case
from occt import MISSING, Refused, compound, cut, extrude
from ops.dxf_files import FOLDER
from ops.dxf_read import half_ellipse, quarters
from ops.dxf_shapes import (arc, area_of_bulges, area_of_spline, bulged, circle, edge_line, face, poly, polygon_area,
                            segment, spline, turned_point)

if not MISSING:
    from OCP.BRep import BRep_Tool
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
    from occt import surface_of

H = 5.0
ROWS = 'OpenSCAD 2021.01 takes an insert with rows and columns for one'
BULGES = 'OpenSCAD 2021.01 reads the corners and passes over the bulges'
SPLINES = 'OpenSCAD 2021.01 passes over SPLINE'
OLD = 'OpenSCAD 2021.01 passes over POLYLINE and VERTEX, with which release 12 writes a polyline'


def case(name, why, occt, formula=None, *, no_scad=None, more='', version='R2000', binary=0, lines=0.0, area=False,
         **given):
    """`area` for a drawing whose curves are written as straight lines: only its area is compared, within what the lines
    miss the curves by."""
    file = 'ours_%s.dxf' % name
    params = dict(file=file, version=version, binary=binary, lines=float(lines), h=1.0 if area else H, **given)
    if not no_scad and not os.path.exists(os.path.join(FOLDER, file)):
        no_scad = 'NOT RUN: the test has not written this file yet'
    code = 'linear_extrude(h) import(str("%s/", file)%s);' % (FOLDER.replace('\\', '/'), more)
    return Case(name, why, params, occt=occt, formula=formula, scad=None if no_scad else code, no_scad=no_scad,
                scad_is=(lambda m: {'area': m.volume}) if area and not no_scad else None)


def volume(area, **more):
    return lambda p: dict(volume=area * p.h, **more)


def plates(build):
    return lambda p: compound([extrude(f, p.h) for f in build(p)])


def holes(outer, *inner):
    def build(p):
        body = extrude(outer(p), p.h)
        return cut(body, *[extrude(h(p), p.h) for h in inner]) if inner else body
    return build


def outline(points):
    return face(poly(points))


def disc(c):
    return face([circle(c[:2], c[2])])


def arc_piece(row):
    cx, cy, r, a0, a1 = row
    ends = [(cx + r * math.cos(math.radians(t)), cy + r * math.sin(math.radians(t))) for t in (a0, a1)]
    return face([arc((cx, cy), r, a0, a1), edge_line(ends[1], ends[0])])


def arcs_shape(p):
    bodies = [extrude(arc_piece(row), p.h) for row in p.arcs]
    bodies.append(cut(extrude(outline(p.poly), p.h), extrude(disc(p.hole), p.h)))
    return compound(bodies)


def arcs_area(rows, points, hole):
    return (sum(segment(r, math.radians(b - a)) for _x, _y, r, a, b in rows)
            + polygon_area(points) - math.pi * hole[2] ** 2)


def ell_face(p):
    return face(quarters(p.centre, p.major, p.ratio))


def ell_piece(p):
    c, major, ratio, (t0, t1) = p.centre, p.major, p.ratio, p.params

    def at(t):
        return (c[0] + major[0] * math.cos(t) - major[1] * ratio * math.sin(t),
                c[1] + major[1] * math.cos(t) + major[0] * ratio * math.sin(t))
    return face(quarters(c, major, ratio, t0, t1) + [edge_line(at(t1), at(t0))])


def spline_face(p):
    edge = spline(p.poles, p.knots)
    curve = BRep_Tool.Curve_s(edge, 0.0, 1.0)
    spans = sorted(set(p.knots))
    pieces = [BRepBuilderAPI_MakeEdge(curve, float(a), float(b)).Edge() for a, b in zip(spans, spans[1:])]
    return face(pieces + [edge_line(p.poles[-1], p.poles[0])])


def rows_of(p):
    out = []
    for row in range(int(p.count[1])):
        for column in range(int(p.count[0])):
            c = turned_point([column * p.step[0], row * p.step[1]], p.angle, p.at)
            out.append(disc([c[0], c[1], p.radius]))
    return out


def block_faces(p):
    out = []
    for x, y, sx, sy, a in p.inserts:
        out.append(outline([turned_point([sx * u, sy * v], a, (x, y)) for u, v in p.poly]))
    return out


def inches_shape():
    return holes(lambda p: outline(p.poly), lambda p: disc(p.hole))


SQUARE = [[0.0, 0.0], [40.0, 0.0], [40.0, 30.0], [0.0, 30.0]]
ELL = [[0.0, 0.0], [40.0, 0.0], [40.0, 12.5], [15.0, 12.5], [15.0, 30.0], [0.0, 30.0]]
ARCS = [[0.0, 0.0, 24.0, 300.0, 420.0], [60.0, 0.0, 20.0, -90.0, 90.0]]
HOLE = [20.0, 45.0, 6.0]
BOX = [[0.0, 30.0], [40.0, 30.0], [40.0, 70.0], [0.0, 70.0]]
SPLINE = dict(poles=[[0.0, 0.0], [20.0, 60.0], [60.0, 70.0], [90.0, 20.0], [120.0, 50.0], [140.0, 0.0]],
              knots=[0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 3.0, 3.0, 3.0])
ELLIPSE = dict(centre=[3.0, 4.0], major=[48.0, 36.0], ratio=0.4)
CORNERS = [[0.0, 0.0, 0.5], [40.0, 0.0, 0.0], [40.0, 20.0, -0.25], [0.0, 20.0, 0.0]]
BIG = [[0.0, 0.0, 2.0], [20.0, 0.0, 0.0], [20.0, 15.0, 0.0], [0.0, 15.0, 0.0]]
MARK = [[10.0, 5.0], [60.0, 5.0], [60.0, 15.0], [10.0, 15.0]]


def splined(area):
    return dict(area=area) if area else None


SPLINE_AREA = area_of_spline(SPLINE['poles'], SPLINE['knots'])
ELLIPSE_AREA = math.pi * 60.0 * 24.0
QUARTERS = 'OpenCascade measures a whole elliptical edge wrongly, and in quarters it counts four faces'
CUT_SPLINE = 'OpenCascade measures the side of a spline of three spans rightly only when it is cut at its knots'

CASES = [
    case('w_lines', 'Six lines in any order, walked both ways.', holes(lambda p: outline(p.poly)),
         volume(polygon_area(ELL), bodies=1, faces=8), poly=ELL),
    case('w_arcs', 'Two arcs with their chords, one over the angle 0, one walked backwards, and a plate with a hole.',
         arcs_shape, volume(arcs_area(ARCS, BOX, HOLE), bodies=3), arcs=ARCS, poly=BOX, hole=HOLE),
    case('w_r12', 'Lines, arcs and a circle in the form of release 12.', arcs_shape,
         volume(arcs_area(ARCS, BOX, HOLE), bodies=3), version='R12', arcs=ARCS, poly=BOX, hole=HOLE),
    case('w_rings', 'Four circles in each other.',
         lambda p: compound([cut(extrude(disc([3, -4, p.radii[i]]), p.h), extrude(disc([3, -4, p.radii[i + 1]]), p.h))
                             for i in (0, 2)]),
         volume(math.pi * (1600 - 1024 + 576 - 256), bodies=2, faces=8), centre=[3.0, -4.0],
         radii=[40.0, 32.0, 24.0, 16.0]),
    case('w_ellipse', 'A turned ellipse with a round hole.', holes(ell_face, lambda p: disc(p.hole)),
         volume(ELLIPSE_AREA - math.pi * 25, bodies=1), hole=[3.0, 4.0, 5.0], **ELLIPSE),
    case('w_ellipse_arc', 'Three quarters of a turned ellipse, walked backwards, and a chord.',
         plates(lambda p: [ell_piece(p)]), volume(676.0 * (1.5 * math.pi + 1), bodies=1),
         centre=[-5.0, 2.0], major=[48.0, -20.0], ratio=0.5, params=[math.pi / 2, 2 * math.pi]),
    case('w_spline', 'A spline of degree 3 as it is, closed by a line.', plates(lambda p: [spline_face(p)]),
         volume(SPLINE_AREA, bodies=1), no_scad=SPLINES, **SPLINE),
    case('w_spline_lines', 'The spline as straight lines within 0.0001 mm, in the form of release 2000.',
         lambda p: {'area': surface_of(spline_face(p)).Mass()}, lambda p: dict(area=SPLINE_AREA), area=True,
         lines=1e-4, **SPLINE),
    case('w_spline_r12', 'The spline as straight lines in the form of release 12.',
         lambda p: {'area': surface_of(spline_face(p)).Mass()}, lambda p: dict(area=SPLINE_AREA), area=True,
         version='R12', lines=1e-4, no_scad=OLD, **SPLINE),
    case('w_ellipse_lines', 'An ellipse as straight lines in the form of release 2000.',
         lambda p: {'area': surface_of(ell_face(p)).Mass()}, lambda p: dict(area=ELLIPSE_AREA), area=True,
         lines=1e-4, **ELLIPSE),
    case('w_rational', 'A rational spline that is an exact circle.', plates(lambda p: [disc(p.circle)]),
         volume(math.pi * 400, bodies=1), no_scad=SPLINES, circle=[7.0, 8.0, 20.0]),
    case('w_polyline', 'Light polylines of straight sides, one in the other.',
         holes(lambda p: outline(p.poly), lambda p: outline(p.inner)),
         volume(polygon_area(ELL) - 50, bodies=1, faces=12), poly=ELL,
         inner=[[2.0, 2.0], [12.0, 2.0], [12.0, 7.0], [2.0, 7.0]]),
    case('w_bulges', 'A light polyline with arcs out and in, and one with a bulge of 2 beside it.',
         plates(lambda p: [face(bulged(p.corners)), face(bulged([[x + 60, y, b] for x, y, b in p.large]))]),
         volume(area_of_bulges(CORNERS) + area_of_bulges(BIG), bodies=2), no_scad=BULGES, corners=CORNERS, large=BIG),
    case('w_bulges_r12', 'The same bulges with the POLYLINE of release 12.',
         plates(lambda p: [face(bulged(p.corners))]), volume(area_of_bulges(CORNERS), bodies=1), version='R12',
         no_scad=OLD, corners=CORNERS),
    case('w_blocks', 'A block inserted four times: moved, turned, mirrored and stretched.', plates(block_faces),
         volume((1 + 1 + 1 + 3) * 300.0, bodies=4), poly=[[0.0, 0.0], [20.0, 0.0], [20.0, 15.0], [0.0, 15.0]],
         inserts=[[0.0, 0.0, 1.0, 1.0, 0.0], [50.0, 0.0, 1.0, 1.0, 90.0], [-10.0, 0.0, -1.0, 1.0, 0.0],
                  [0.0, 40.0, 2.0, 1.5, 0.0]]),
    case('w_rows', 'An insert of a round block in 4 columns and 3 rows that are turned together.', plates(rows_of),
         volume(12 * math.pi * 16, bodies=12, faces=36), no_scad=ROWS, radius=4.0, at=[10.0, 5.0], count=[4, 3],
         step=[12.0, 10.0], angle=30.0),
    case('w_layers', 'One layer of two is read back.', holes(lambda p: outline(p.poly), lambda p: disc(p.hole)),
         volume(1200 - 64 * math.pi, bodies=1), more=', layer="cut"', poly=SQUARE, hole=[20.0, 15.0, 8.0], mark=MARK),
    case('w_disturb', 'A hatch, a text and a dimension beside the outline are no curves of it.',
         holes(lambda p: outline(p.poly), lambda p: disc(p.hole)), volume(1200 - 64 * math.pi, bodies=1),
         no_scad='OpenSCAD 2021.01 warns about words, hatches and dimensions, and a judge takes no warning',
         poly=SQUARE, hole=[20.0, 15.0, 8.0], mark=MARK),
    case('w_colours', 'Release 2004 with colours of red, green and blue.', holes(lambda p: outline(p.poly)),
         volume(1200, bodies=1, faces=6), version='R2004', poly=SQUARE),
    case('w_inches', 'A drawing that counts in inches.', inches_shape(),
         volume(25.4 ** 2 * (3.75 * 2.5 - math.pi * 0.625 ** 2), bodies=1), more=', scale=25.4',
         poly=[[0.0, 0.0], [95.25, 0.0], [95.25, 63.5], [0.0, 63.5]], hole=[31.75, 31.75, 15.875]),
    case('w_binary', 'The binary form.', holes(lambda p: outline(p.poly), lambda p: disc(p.hole)),
         volume(1200 - 81 * math.pi, bodies=1), binary=1, no_scad='OpenSCAD 2021.01 reads no binary DXF', poly=SQUARE,
         hole=[20.0, 15.0, 9.0]),
    case('w_cutting', 'The short way for cutting machines: corners with bulges, release 12.',
         holes(lambda p: face(bulged(p.corners)), lambda p: outline(p.inner)),
         volume(area_of_bulges(CORNERS) - 50, bodies=1), version='R12', no_scad=OLD, corners=CORNERS,
         inner=[[2.0, 2.0], [12.0, 2.0], [12.0, 7.0], [2.0, 7.0]]),
]
for found in CASES:
    if found.name in ('w_ellipse', 'w_ellipse_arc'):
        found.pieces = QUARTERS
        if found.scad:
            found.scad_is = lambda m: {'volume': m.volume, 'area': m.area, 'centre': m.centre}
    elif found.name == 'w_spline':
        found.pieces = CUT_SPLINE
