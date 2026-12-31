# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""DXF read: a file that another program wrote becomes a sketch, and its filled areas become plates.

The files are written by `dxf_files.py`, whose numbers the cases take. OpenSCAD reads the same file itself; OpenCascade
builds the exact shape from the numbers.
"""
import math

from judge import Case
from occt import MISSING, Refused, compound, cut, extrude
from ops.dxf_files import FOLDER, N
from ops.dxf_shapes import (arc, arc3, area_of_bulges, area_of_spline, bulged, circle, edge_line, ell_arc, face, poly,
                            polygon_area, segment, spline, turned_point)

if not MISSING:
    from OCP.BRep import BRep_Tool
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge

H = 5.0


def scad(more=''):
    """OpenSCAD reads the file of the case itself."""
    return lambda: 'linear_extrude(h) import(str("%s/", file)%s);' % (FOLDER.replace('\\', '/'), more)


def case(name, why, occt, formula=None, *, no_scad=None, more='', extra=None, refused=False, **judge):
    given = dict(file=name + '.dxf', h=H, **(extra or {}))
    if refused:
        return Case(name, why, given, occt=occt, refused=True, no_scad=no_scad)
    return Case(name, why, given, occt=occt, scad=None if no_scad else scad(more), no_scad=no_scad, formula=formula,
                **judge)


def plates(*faces_):
    return lambda p: compound([extrude(f, p.h) for f in faces_])


def outline(points):
    return face(poly(points))


def with_holes(outer, *holes):
    """Holes are cut out of the plate, as bodies."""
    def build(p):
        body = extrude(outer(), p.h)
        return cut(body, *[extrude(h(), p.h) for h in holes]) if holes else body
    return build


def volume(area, **more):
    return lambda p: dict(volume=area * p.h, **more)


def segments():
    faces_, area = [], 0.0
    for cx, cy, r, a, b in N['arcs_over_zero']['arcs']:
        ends = [(cx + r * math.cos(math.radians(t)), cy + r * math.sin(math.radians(t))) for t in (a, b)]
        faces_.append(face([arc((cx, cy), r, a, b), edge_line(ends[1], ends[0])]))
        area += segment(r, math.radians(b - a))
    return faces_, area


def ring(i):
    c, radii = N['rings']['centre'], N['rings']['radii']
    return cut(extrude(face([circle(c, radii[i])]), H), extrude(face([circle(c, radii[i + 1])]), H))


def rings_area():
    r = N['rings']['radii']
    return math.pi * (r[0] ** 2 - r[1] ** 2 + r[2] ** 2 - r[3] ** 2)


def old_polyline():
    n = N['old_polyline']
    body = extrude(face(bulged(n['corners'])), H)
    return cut(body, extrude(outline(n['hole']), H))


def ellipse_area(name, ratio=None):
    n = N[name]
    a = math.hypot(*n['major'])
    return math.pi * a * a * (ratio or n['ratio'])


def quarters(c, major, ratio, t0=0.0, t1=2 * math.pi):
    """A piece of an ellipse as arcs of a quarter turn at most. OpenCascade 7.8 measures a face with a whole elliptical
    edge wrongly by 0.4 percent, as a formula for the perimeter shows, and rightly in quarters."""
    count = math.ceil((t1 - t0) / (math.pi / 2) - 1e-9)
    step = (t1 - t0) / count
    return [ell_arc(c, major, ratio, t0 + i * step, t0 + (i + 1) * step) for i in range(count)]


def ell_face(name):
    n = N[name]
    major, ratio = n['major'], n['ratio']
    if ratio > 1:       # the longer axis is the other one
        major = [-major[1] * ratio, major[0] * ratio]
        ratio = 1 / ratio
    return face(quarters(n['centre'], major, ratio))


def ell_piece():
    n = N['ellipse_arc']
    c, major, ratio, (t0, t1) = n['centre'], n['major'], n['ratio'], n['params']
    def at(t):
        return (c[0] + major[0] * math.cos(t) - major[1] * ratio * math.sin(t),
                c[1] + major[1] * math.cos(t) + major[0] * ratio * math.sin(t))
    return face(quarters(c, major, ratio, t0, t1) + [edge_line(at(t1), at(t0))])


def spline_face():
    n = N['spline']
    edge = spline(n['poles'], n['knots'])
    curve = BRep_Tool.Curve_s(edge, 0.0, 1.0)
    spans = sorted(set(n['knots']))
    pieces = [BRepBuilderAPI_MakeEdge(curve, float(a), float(b)).Edge() for a, b in zip(spans, spans[1:])]
    return face(pieces + [edge_line(n['poles'][-1], n['poles'][0])])


def block_scaled_faces(name='block_scaled'):
    n = N[name]
    out = []
    for x, y, sx, sy, a in n['inserts']:
        points = [turned_point([sx * (px - n['base'][0]), sy * (py - n['base'][1])], a, (x, y)) for px, py in n['poly']]
        out.append(outline(points))
    return out


def scaled_area():
    n = N['block_scaled']
    return sum(abs(sx * sy) for _x, _y, sx, sy, _a in n['inserts']) * polygon_area(n['poly'])


def mirrored_shape():
    n = N['block_mirrored']
    cx, cy, r, a0, a1 = n['arc']
    faces_, area = [], 0.0
    for x, y, sx, sy, a in n['inserts']:
        def put(q):
            return turned_point([sx * q[0], sy * q[1]], a, (x, y))
        faces_.append(outline([put(q) for q in n['poly']]))
        area += polygon_area(n['poly']) * abs(sx * sy)
        if abs(sx) == abs(sy):
            middle = put((cx + r * math.cos(math.radians((a0 + a1) / 2)), cy + r * math.sin(math.radians((a0 + a1) / 2))))
            start = put((cx + r * math.cos(math.radians(a0)), cy + r * math.sin(math.radians(a0))))
            end = put((cx + r * math.cos(math.radians(a1)), cy + r * math.sin(math.radians(a1))))
            faces_.append(face([arc3(start, middle, end), edge_line(end, start)]))
            area += segment(r * abs(sx), math.radians(a1 - a0))
        else:
            # Stretched by two: half an ellipse, turned a quarter so that x of the block runs along y
            major = [put((cx + r, cy))[i] - put((cx, cy))[i] for i in (0, 1)]
            minor = [put((cx, cy + r))[i] - put((cx, cy))[i] for i in (0, 1)]
            faces_.append(half_ellipse(put((cx, cy)), major, minor))
            area += math.pi / 2 * math.hypot(*major) * math.hypot(*minor)
    return faces_, area


def half_ellipse(c, u, v):
    """The half c + u cos t + v sin t for t from 0 to 180 degrees, closed by its diameter. u is the longer axis."""
    ratio = math.hypot(*v) / math.hypot(*u)
    left = u[0] * v[1] - u[1] * v[0] > 0
    major = u
    # Counter-clockwise from +u when v lies to the left of u, otherwise the same half is walked from -u
    if not left:
        major = [-u[0], -u[1]]
    edge = ell_arc(c, major, ratio, 0.0, math.pi)
    ends = [(c[0] + major[0], c[1] + major[1]), (c[0] - major[0], c[1] - major[1])]
    return face([edge, edge_line(ends[1], ends[0])])


def rows_circles():
    n = N['block_rows']
    out = []
    for row in range(n['count'][1]):
        for column in range(n['count'][0]):
            c = turned_point([column * n['step'][0], row * n['step'][1]], n['angle'], n['at'])
            out.append(face([circle(c, n['radius'])]))
    return out


def nested_faces():
    n = N['block_nested']
    out = []
    for ox, oy, oa in n['outer']:
        for ix, iy, ia in n['inner']:
            out.append(outline([turned_point(turned_point(q, ia, (ix, iy)), oa, (ox, oy)) for q in n['poly']]))
    return out


def stretched_face():
    n = N['block_stretched']
    x, y, sx, sy, a = n['insert']
    r = n['radius']
    major = turned_point([sx * r, 0], a, (0, 0))
    return face(quarters((x, y), major, sy / sx))


def in_mm(points):
    return [[25.4 * v for v in q] for q in points]


def inches():
    n = N['inches']
    x, y, r = [25.4 * v for v in n['circle']]
    return with_holes(lambda: outline(in_mm(n['poly'])), lambda: face([circle((x, y), r)]))


def layer_plate():
    n = N['layers']
    x, y, r = n['hole']
    return with_holes(lambda: outline(n['cut']), lambda: face([circle((x, y), r)]))


def placed_square():
    n = N['origin_scale']
    def put(q):
        return [2.0 * (q[0] - 12.5), 2.0 * (q[1] + 7.5)]
    x, y, r = n['circle']
    return with_holes(lambda: outline([put(q) for q in n['poly']]), lambda: face([circle(put((x, y)), 2.0 * r)]))


def down_shape():
    n = N['extrusion_down']
    mirror = lambda q: [-q[0], q[1]]
    x, y, r = n['circle']
    cx, cy, ar, a0, a1 = n['arc']
    def build(p):
        body = extrude(outline([mirror(q) for q in n['poly']]), p.h)
        body = cut(body, extrude(face([circle((-x, y), r)]), p.h))
        half = face([arc((-cx, cy), ar, 180 - a1, 180 - a0), edge_line((-cx - ar, cy), (-cx + ar, cy))])
        return compound([body, extrude(half, p.h)])
    return build


def down_area():
    n = N['extrusion_down']
    return (polygon_area(n['poly']) - math.pi * n['circle'][2] ** 2 + math.pi * n['arc'][2] ** 2 / 2)


def doubled_plate():
    return with_holes(lambda: outline(N['doubled']['poly']))


def far_shape():
    n = N['far']
    dx, dy = n['at']
    return with_holes(*[lambda key=key: outline([[a + dx, b + dy] for a, b in n[key]]) for key in ('poly', 'hole')])


# Where a shape is turned, the corners of OpenSCAD's facets miss its farthest places, and its box does not run evenly to
# the exact one: then only the sizes are compared. The box is compared with OpenCascade's.
def sizes(m):
    return {'volume': m.volume, 'area': m.area, 'centre': m.centre}


QUARTERS = 'OpenCascade measures a whole elliptical edge wrongly, and in quarters it counts four faces'


def nobody(_p):
    raise Refused('nothing settles the answer')


faces_over, area_over = segments()
mirrored_faces, mirrored_area = mirrored_shape()
NOBODY = 'OpenSCAD does not say that such a file is wrong'
# What OpenSCAD 2021.01 does with files, seen from outside: it passes over SPLINE and POLYLINE entities and over the
# bulges of a polyline, takes rows and columns of an insert for one, ignores the direction of an extrusion, and reads no
# binary file.
CASES = [
    case('lines', 'LINE entities in any order and walked both ways.', with_holes(lambda: outline(N['lines']['poly'])),
         volume(polygon_area(N['lines']['poly']), bodies=1, faces=8)),
    case('arcs_over_zero', 'Arcs that pass the angle 0: one from 300 to 420, one from -90 to 90.',
         plates(*faces_over), volume(area_over, bodies=2)),
    case('circle_hole', 'A circle in a square is a hole.',
         with_holes(lambda: outline(N['circle_hole']['poly']),
                    lambda: face([circle(N['circle_hole']['circle'][:2], N['circle_hole']['circle'][2])])),
         volume(2500 - math.pi * 144, bodies=1, faces=7)),
    case('rings', 'Four circles in each other: ring, hole, island ring, hole.',
         lambda p: compound([ring(0), ring(2)]), volume(rings_area(), bodies=2, faces=8)),
    case('bulges', 'A light polyline with an arc out and an arc into the area.',
         with_holes(lambda: face(bulged(N['bulges']['corners']))),
         volume(area_of_bulges(N['bulges']['corners']), bodies=1),
         no_scad='OpenSCAD 2021.01 reads the corners and passes over the bulges'),
    case('bulge_large', 'A bulge of 2 turns by more than half a turn and sticks out sideways.',
         with_holes(lambda: face(bulged(N['bulge_large']['corners']))),
         volume(area_of_bulges(N['bulge_large']['corners']), bodies=1),
         no_scad='OpenSCAD 2021.01 reads the corners and passes over the bulges'),
    case('bulge_circle', 'Two corners with a bulge of 1 each are a whole circle.',
         plates(face([circle((0, 3), 12.5)])), volume(math.pi * 12.5 ** 2, bodies=1),
         no_scad='OpenSCAD 2021.01 reads the corners and passes over the bulges'),
    case('old_polyline', 'The old POLYLINE with VERTEX records of release 12, with a bulge and a hole.',
         lambda p: old_polyline(),
         volume(area_of_bulges(N['old_polyline']['corners']) - polygon_area(N['old_polyline']['hole']), bodies=1),
         no_scad='OpenSCAD 2021.01 passes over POLYLINE and VERTEX'),
    case('ellipse', 'A whole ellipse that is turned.', plates(ell_face('ellipse')),
         volume(ellipse_area('ellipse'), bodies=1), pieces=QUARTERS,
         scad_is=sizes),
    case('ellipse_swapped', 'An ellipse whose second axis is longer than the one that the file names.',
         plates(ell_face('ellipse_swapped')), volume(ellipse_area('ellipse_swapped'), bodies=1),
         pieces=QUARTERS, scad_is=sizes),
    case('ellipse_arc', 'A turned piece of an ellipse and a line.', plates(ell_piece()),
         volume(math.hypot(24, -10) ** 2 * 0.5 / 2 * (1.5 * math.pi + 1), bodies=1), pieces=QUARTERS,
         scad_is=sizes),
    case('spline', 'A clamped spline of degree 3 with three pieces, closed by a line.', plates(spline_face()),
         volume(area_of_spline(N['spline']['poles'], N['spline']['knots']), bodies=1),
         no_scad='OpenSCAD 2021.01 passes over SPLINE',
         pieces='OpenCascade measures the side of a spline of three spans rightly only when it is cut at its knots'),
    case('spline_circle', 'A rational spline that is an exact circle.',
         plates(face([circle(N['spline_circle']['centre'], 20)])), volume(math.pi * 400, bodies=1),
         no_scad='OpenSCAD 2021.01 passes over SPLINE'),
    case('block_scaled', 'A block with a base point, put twice with other scales along x and y and turned.',
         plates(*block_scaled_faces()), volume(scaled_area(), bodies=2)),
    case('block_base', 'A block whose base point is not the origin of its own numbers.',
         plates(*block_scaled_faces('block_base')), volume(2 * 55, bodies=2, faces=12),
         no_scad='OpenSCAD 2021.01 passes over the base point of a block'),
    case('block_mirrored', 'Blocks mirrored along x, along y, and stretched by -2 along x and -1 along y.',
         plates(*mirrored_faces), volume(mirrored_area, bodies=6)),
    case('block_rows', 'A block in 4 columns and 3 rows that are turned together.', plates(*rows_circles()),
         volume(12 * math.pi * 16, bodies=12, faces=36),
         no_scad='OpenSCAD 2021.01 takes an insert with rows and columns for one'),
    case('block_nested', 'A block that holds a block twice, both turned.', plates(*nested_faces()),
         volume(4 * 16, bodies=4, faces=20)),
    case('block_stretched', 'A circle in a block that is stretched along x is an ellipse.', plates(stretched_face()),
         volume(math.pi * 25 * 50, bodies=1), pieces=QUARTERS,
         scad_is=sizes),
    case('inches', 'A file in inches, read in millimetres.', inches(),
         volume(25.4 ** 2 * (3.75 * 2.5 - math.pi * 0.625 ** 2), bodies=1), more=', scale=25.4'),
    case('layers', 'One layer of several is taken; the others hold shapes that cross it.', layer_plate(),
         volume(1200 - 64 * math.pi, bodies=1), more=', layer=layer', extra=dict(layer='cut')),
    case('origin_scale', 'A point of the file comes to the origin, then everything is doubled.', placed_square(),
         volume(4 * (800 - 36 * math.pi), bodies=1), more=', origin=origin, scale=scale',
         extra=dict(origin=[12.5, -7.5], scale=2.0)),
    case('binary', 'A binary file.',
         with_holes(lambda: outline(N['binary']['poly']),
                    lambda: face([circle(N['binary']['circle'][:2], N['binary']['circle'][2])])),
         volume(1200 - 81 * math.pi, bodies=1), no_scad='OpenSCAD 2021.01 reads no binary DXF'),
    case('extrusion_down', 'Entities whose plane looks down are mirrored: an outline, a circle and an arc.',
         down_shape(), volume(down_area(), bodies=2),
         no_scad='OpenSCAD 2021.01 ignores the direction of the plane of an entity'),
    # Which of the two ends of a gap becomes the corner is the reader's choice, so that only sizes are compared
    case('gaps', 'Lines that miss each other by 0.0005 mm are one outline.',
         with_holes(lambda: outline([[0, 0], [200, 0], [200, 200], [0, 200]])), volume(40000, bodies=1, faces=6),
         scad_is=lambda m: {'volume': m.volume}),
    case('doubled', 'Two sides are drawn twice, the other way around.', doubled_plate(), volume(600, bodies=1, faces=6)),
    case('far', 'An outline 100 m away from the origin.', far_shape(), volume(600 - 72, bodies=1, faces=10)),
    case('tiny_hole', 'A hole of 0.1 mm in a plate of 500 mm.',
         with_holes(lambda: outline(N['tiny_hole']['poly']), lambda: face([circle((250, 250), 0.05)])),
         volume(250000 - math.pi * 0.0025, bodies=1, faces=7),
         # Too small for the judge to see that it is round: it takes the file for a flat one and draws an octagon
         scad_is=lambda m: {'volume': m.volume}),
    Case('open_contour', 'An outline that is not closed holds nothing.', dict(file='open_contour.dxf', h=H),
         occt=lambda p: compound([]), no_scad='OpenSCAD 2021.01 closes an open outline on its own'),
    case('damaged', 'A file that was cut off in the middle of an entity.', nobody, refused=True, no_scad=NOBODY),
    case('bad_number', 'A coordinate that is no number.', nobody, refused=True, no_scad=NOBODY),
    case('branching', 'Three lines meet in one point, so that it is not clear which way the outline goes.', nobody,
         refused=True, no_scad=NOBODY),
]
