# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""DXF files for the cases of dxf_read and dxf_lookup: written once by ezdxf, a program that others wrote.

Not a set of cases: it has none. Run once from any folder with a Python that has ezdxf:

    python dxf_files.py [name ...]

The files go to ../../judged/dxf_files/. The numbers below are all that the files are made of. The cases in dxf_read.py
and dxf_lookup.py take the same numbers and build the shapes for OpenCascade and the formulas from them, never from the
files. Coordinates of straight shapes are multiples of 1/8 mm, because OpenSCAD 2021.01 moves every corner of a file to
a multiple of 1/1024 mm.
"""
import math
import os
import sys

CASES = []
FOLDER = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'judged', 'dxf_files'))


def square(x, y, w, h=None):
    h = w if h is None else h
    return [[x, y], [x + w, y], [x + w, y + h], [x, y + h]]


def ell(x=0, y=0):
    return [[x, y], [x + 40, y], [x + 40, y + 12.5], [x + 15, y + 12.5], [x + 15, y + 30], [x, y + 30]]


N = dict(
    lines=dict(poly=ell()),
    arcs_over_zero=dict(arcs=[[5.0, 5.0, 24.0, 300.0, 420.0], [60.0, 0.0, 20.0, -90.0, 90.0]]),
    circle_hole=dict(poly=square(0, 0, 50), circle=[25.0, 25.0, 12.0]),
    rings=dict(centre=[3.0, -4.0], radii=[40.0, 32.0, 24.0, 16.0]),
    bulges=dict(corners=[[0, 0, 0.5], [40, 0, 0], [40, 20, -0.25], [0, 20, 0]]),
    bulge_large=dict(corners=[[0, 0, 2.0], [20, 0, 0], [20, 15, 0], [0, 15, 0]]),
    bulge_circle=dict(corners=[[-12.5, 3, 1.0], [12.5, 3, 1.0]]),
    old_polyline=dict(corners=[[0, 0, 0], [50, 0, 0.5], [50, 30, 0], [0, 30, 0]], hole=square(10, 5, 20, 15)),
    ellipse=dict(centre=[3.0, 4.0], major=[24.0, 18.0], ratio=0.4),
    ellipse_swapped=dict(centre=[1.0, 2.0], major=[12.0, 16.0], ratio=1.5),
    # from the end of the second axis three quarters around to the end of the first: both ends are exact
    ellipse_arc=dict(centre=[-5.0, 2.0], major=[24.0, -10.0], ratio=0.5, params=[math.pi / 2, 2 * math.pi]),
    spline=dict(poles=[[0, 0], [10, 30], [30, 35], [45, 10], [60, 25], [70, 0]], knots=[0, 0, 0, 0, 1, 2, 3, 3, 3, 3]),
    spline_circle=dict(centre=[7.0, 8.0], radius=20.0),
    # turned by the angles of the triangle 3, 4, 5, so that every corner stays a fraction of a power of two
    block_scaled=dict(base=[0, 0], poly=[[5, 0], [25, 0], [25, 5], [15, 5], [15, 15], [5, 15]],
                      inserts=[[30, 10, 2.0, 1.5, math.degrees(math.atan2(3, 4))],
                               [-30, 0, 1.0, 1.0, -math.degrees(math.atan2(4, 3))]]),
    block_base=dict(base=[2, 1], poly=[[2, 1], [12, 1], [12, 4], [2, 9]], inserts=[[30, 10, 1.0, 1.0, 0],
                                                                               [-30, 0, 1.0, 1.0, 90]]),
    block_mirrored=dict(poly=[[0, 0], [40, 0], [40, 10], [0, 30]], arc=[60.0, 0.0, 12.0, 0.0, 180.0],
                        inserts=[[0, 0, -1.0, 1.0, 0], [120, 80, 1.0, -1.0, 0], [200, 80, -2.0, -1.0, 90]]),
    block_rows=dict(radius=4.0, at=[10, 5], count=[4, 3], step=[12, 10], angle=30),
    block_nested=dict(poly=[[0, 0], [8, 0], [0, 4]], inner=[[3, 0, 90], [20, 0, 0]], outer=[[10, 10, 90], [-40, -5, 180]]),
    block_stretched=dict(radius=25.0, insert=[5, -5, 2.0, 1.0, 20]),
    inches=dict(poly=[[0, 0], [3.75, 0], [3.75, 2.5], [0, 2.5]], circle=[1.25, 1.25, 0.625]),
    layers=dict(cut=square(0, 0, 40, 30), hole=[20.0, 15.0, 8.0], mark=square(10, 5, 50, 10), mark_circle=[60.0, 40.0, 5.0]),
    origin_scale=dict(poly=square(5, 10, 40, 20), circle=[20.0, 18.0, 6.0]),
    binary=dict(poly=square(0, 0, 40, 30), circle=[20.0, 15.0, 9.0]),
    extrusion_down=dict(poly=[[0, 0], [30, 0], [30, 10], [10, 10], [10, 25], [0, 25]], circle=[20.0, 5.0, 3.0],
                        arc=[-20.0, 0.0, 12.0, 0.0, 180.0]),
    gaps=dict(side=200.0, gap=0.0005),
    doubled=dict(poly=square(0, 0, 30, 20), twice=[0, 2]),
    far=dict(at=[30000.0, -30000.0], poly=square(0, 0, 30, 20), hole=square(5, 5, 8, 9)),
    tiny_hole=dict(poly=square(0, 0, 500), circle=[250.0, 250.0, 0.05]),
    open_contour=dict(poly=square(0, 0, 10)),
    damaged=dict(poly=square(0, 0, 10)),
    bad_number=dict(poly=square(0, 0, 10)),
    branching=dict(poly=square(0, 0, 10)),
    # for dxf_lookup
    dims=dict(
        linear=['width', [0, 20], [0, 0], [30, 10], 0.0],
        upright=['height', [-10, 0], [0, 0], [30, 10], 90.0],
        turned=['slant', [0, 40], [0, 0], [30, 10], 30.0],
        aligned=['diagonal', [-4, 3], [0, 0], [30, 40]],
        radius=['bore', [50, 50], 7.0, 45.0],
        diameter=['boss', [80, 50], 6.0, 30.0],
        angle=['opening', [0, 0], [[10, 0], [10, 10]], [10, 4]],
        angle_wide=['outer', [0, 0], [[10, 0], [10, 10]], [-10, 5]],
        angle_three=['corner', [100, 0], [110, 0], [100, 10], [107, 7]],
        ordinate_x=['ordx', [0, 0], [12, 7]],
        ordinate_y=['ordy', [0, 0], [12, 7]],
        ordinate_off=['offx', [2, 1], [12, 7]],
        # one name twice, with other sizes, in two layers
        depth=['depth', [0, -20], [0, -30], [20, -30], 0.0],
        depth_other=['depth', [0, -40], [0, -50], [12, -50], 0.0],
    ),
    cross=dict(lines=[[[0, 0], [10, 10]], [[0, 8], [10, 8]]]),
    cross_extended=dict(lines=[[[0, 0], [4, 2]], [[20, -5], [20, 5]]]),
    cross_slant=dict(lines=[[[1, 2], [9, 26]], [[30, 1], [2, 41]]]),
    cross_parallel=dict(lines=[[[0, 0], [10, 0]], [[0, 3], [10, 3]]]),
    cross_three=dict(lines=[[[0, 0], [10, 0]], [[0, 3], [10, 3]], [[1, -1], [1, 9]]]),
)


def arc_ends(cx, cy, r, a, b):
    return [(cx + r * math.cos(math.radians(t)), cy + r * math.sin(math.radians(t))) for t in (a, b)]


def chain(msp, points, closed=True, **more):
    for a, b in zip(points, points[1:] + points[:1] if closed else points[1:]):
        msp.add_line(a, b, dxfattribs=more)


def poly(msp, points, closed=True, **more):
    msp.add_lwpolyline([tuple(p) for p in points], close=closed, dxfattribs=more)


def circle(msp, c, **more):
    msp.add_circle(c[:2], c[2], dxfattribs=more)


def write(name, doc, msp, n):
    """Draws the numbers of one file."""
    if name == 'lines':
        # Lines in any order and walked both ways
        p = n['poly']
        sides = [(p[i], p[(i + 1) % len(p)]) for i in range(len(p))]
        for i in (3, 0, 5, 2, 4, 1):
            a, b = sides[i]
            msp.add_line(*((a, b) if i % 2 else (b, a)))
    elif name == 'arcs_over_zero':
        for cx, cy, r, a, b in n['arcs']:
            msp.add_arc((cx, cy), r, a, b)
            msp.add_line(*arc_ends(cx, cy, r, a, b))
    elif name in ('circle_hole', 'binary'):
        poly(msp, n['poly'])
        circle(msp, n['circle'])
    elif name == 'rings':
        for r in n['radii']:
            msp.add_circle(n['centre'], r)
    elif name in ('bulges', 'bulge_large', 'bulge_circle'):
        msp.add_lwpolyline([(x, y, 0, 0, b) for x, y, b in n['corners']], format='xyseb', close=True)
    elif name == 'old_polyline':
        msp.add_polyline2d([(x, y, b) for x, y, b in n['corners']], format='xyb', close=True)
        msp.add_polyline2d([tuple(p) for p in n['hole']], close=True)
    elif name in ('ellipse', 'ellipse_swapped'):
        e = msp.add_ellipse(n['centre'], major_axis=tuple(n['major']), ratio=min(n['ratio'], 1.0))
    elif name == 'ellipse_arc':
        e = msp.add_ellipse(n['centre'], major_axis=tuple(n['major']), ratio=n['ratio'], start_param=n['params'][0],
                            end_param=n['params'][1])
        ends = list(e.vertices(n['params']))
        msp.add_line(ends[0], ends[1])
    elif name == 'spline':
        msp.add_open_spline([tuple(p) for p in n['poles']], degree=3, knots=n['knots'])
        msp.add_line(n['poles'][-1], n['poles'][0])
    elif name == 'spline_circle':
        (x, y), r = n['centre'], n['radius']
        w = math.sqrt(0.5)
        points = [(x + r, y), (x + r, y + r), (x, y + r), (x - r, y + r), (x - r, y), (x - r, y - r), (x, y - r),
                  (x + r, y - r), (x + r, y)]
        msp.add_rational_spline(points, [1, w, 1, w, 1, w, 1, w, 1], degree=2,
                                knots=[0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 4])
    elif name in ('block_scaled', 'block_base'):
        block = doc.blocks.new('PART', base_point=tuple(n['base']))
        poly(block, n['poly'])
        for x, y, sx, sy, a in n['inserts']:
            msp.add_blockref('PART', (x, y), dxfattribs=dict(xscale=sx, yscale=sy, rotation=a))
    elif name == 'block_mirrored':
        block = doc.blocks.new('PART')
        poly(block, n['poly'])
        cx, cy, r, a, b = n['arc']
        block.add_arc((cx, cy), r, a, b)
        block.add_line(*arc_ends(cx, cy, r, a, b))
        for x, y, sx, sy, a in n['inserts']:
            msp.add_blockref('PART', (x, y), dxfattribs=dict(xscale=sx, yscale=sy, rotation=a))
    elif name == 'block_rows':
        block = doc.blocks.new('PIN')
        block.add_circle((0, 0), n['radius'])
        msp.add_blockref('PIN', tuple(n['at']), dxfattribs=dict(
            column_count=n['count'][0], row_count=n['count'][1], column_spacing=n['step'][0],
            row_spacing=n['step'][1], rotation=n['angle']))
    elif name == 'block_nested':
        inner = doc.blocks.new('A')
        poly(inner, n['poly'])
        outer = doc.blocks.new('B')
        for x, y, a in n['inner']:
            outer.add_blockref('A', (x, y), dxfattribs=dict(rotation=a))
        for x, y, a in n['outer']:
            msp.add_blockref('B', (x, y), dxfattribs=dict(rotation=a))
    elif name == 'block_stretched':
        block = doc.blocks.new('PIN')
        block.add_circle((0, 0), n['radius'])
        x, y, sx, sy, a = n['insert']
        msp.add_blockref('PIN', (x, y), dxfattribs=dict(xscale=sx, yscale=sy, rotation=a))
    elif name == 'inches':
        doc.header['$INSUNITS'] = 1
        poly(msp, n['poly'])
        circle(msp, n['circle'])
    elif name == 'layers':
        doc.layers.add('cut')
        doc.layers.add('mark')
        poly(msp, n['cut'], layer='cut')
        circle(msp, n['hole'], layer='cut')
        poly(msp, n['mark'], layer='mark')
        circle(msp, n['mark_circle'], layer='mark')
        msp.add_line((0, 0), (80, 80))
    elif name == 'origin_scale':
        poly(msp, n['poly'])
        circle(msp, n['circle'])
    elif name == 'extrusion_down':
        # All numbers are of the plane of the entity, whose x axis is the -x axis of the drawing
        down = dict(extrusion=(0, 0, -1))
        poly(msp, n['poly'], **down)
        circle(msp, n['circle'], **down)
        cx, cy, r, a, b = n['arc']
        msp.add_arc((cx, cy), r, a, b, dxfattribs=down)
        (x0, y0), (x1, y1) = arc_ends(cx, cy, r, a, b)
        msp.add_line((-x0, y0), (-x1, y1))
    elif name == 'gaps':
        s, g = n['side'], n['gap']
        msp.add_line((0, 0), (s - g, 0))
        msp.add_line((s, 0), (s, s - g))
        msp.add_line((s, s), (g, s))
        msp.add_line((0, s), (0, g))
    elif name == 'doubled':
        chain(msp, n['poly'])
        for i in n['twice']:
            a, b = n['poly'][i], n['poly'][(i + 1) % len(n['poly'])]
            msp.add_line(b, a)
    elif name == 'far':
        dx, dy = n['at']
        for key in ('poly', 'hole'):
            poly(msp, [[x + dx, y + dy] for x, y in n[key]])
    elif name == 'tiny_hole':
        poly(msp, n['poly'])
        circle(msp, n['circle'])
    elif name == 'open_contour':
        chain(msp, n['poly'], closed=False)
    elif name in ('damaged', 'bad_number'):
        poly(msp, n['poly'])
    elif name == 'branching':
        chain(msp, n['poly'])
        msp.add_line(n['poly'][0], n['poly'][2])
    elif name == 'dims':
        dims(msp, n)
    elif name.startswith('cross'):
        doc.layers.add('cross')
        for a, b in n['lines']:
            msp.add_line(a, b, dxfattribs=dict(layer='cross'))
    else:
        raise ValueError(name)


def dims(msp, n):
    for key in ('linear', 'upright', 'turned'):
        text, base, p1, p2, angle = n[key]
        msp.add_linear_dim(base=tuple(base), p1=tuple(p1), p2=tuple(p2), angle=angle, text=text).render()
    text, _line, p1, p2 = n['aligned']
    msp.add_aligned_dim(p1=tuple(p1), p2=tuple(p2), distance=5, text=text).render()
    text, centre, r, angle = n['radius']
    msp.add_radius_dim(center=tuple(centre), radius=r, angle=angle, text=text).render()
    text, centre, r, angle = n['diameter']
    msp.add_diameter_dim(center=tuple(centre), radius=r, angle=angle, text=text).render()
    for key in ('angle', 'angle_wide'):
        text, corner, (a, b), arc = n[key]
        msp.add_angular_dim_2l(base=tuple(arc), line1=(tuple(corner), tuple(a)), line2=(tuple(corner), tuple(b)),
                               text=text).render()
    text, corner, a, b, arc = n['angle_three']
    msp.add_angular_dim_3p(base=tuple(arc), center=tuple(corner), p1=tuple(a), p2=tuple(b), text=text).render()
    for key, make in (('ordinate_x', msp.add_ordinate_x_dim), ('ordinate_off', msp.add_ordinate_x_dim),
                      ('ordinate_y', msp.add_ordinate_y_dim)):
        text, zero, point = n[key]
        offset = (0, 10) if key != 'ordinate_y' else (10, 0)
        make(feature_location=tuple(point), offset=offset, origin=tuple(zero), text=text).render()
    doc = msp.doc
    doc.layers.add('other')
    for key, layer in (('depth', '0'), ('depth_other', 'other')):
        text, base, p1, p2, angle = n[key]
        msp.add_linear_dim(base=tuple(base), p1=tuple(p1), p2=tuple(p2), angle=angle, text=text,
                           dxfattribs=dict(layer=layer)).render()
    # The pictures are taken out: OpenSCAD warns about their arrows and words, and a judge takes no warning
    for block in doc.blocks:
        if block.name.startswith(('*D', '_')):
            block.delete_all_entities()


def make(name):
    import ezdxf
    version = 'R12' if name == 'old_polyline' else 'R2010'
    doc = ezdxf.new(version, setup=False)
    # ezdxf would say metres
    if version != 'R12':
        doc.units = 4
    write(name, doc, doc.modelspace(), N[name])
    path = os.path.join(FOLDER, name + '.dxf')
    doc.saveas(path, fmt='bin') if name == 'binary' else doc.saveas(path)
    if name == 'binary':
        return
    with open(path, 'rb') as f:
        data = f.read()
    if name == 'ellipse_swapped':
        # ezdxf takes no ratio above 1: the number is put into its text
        at = data.index(b'\n 40\n', data.index(b'AcDbEllipse'))
        end = data.index(b'\n', at + 5)
        data = data[:at] + b'\n 40\n%r' % N[name]['ratio'] + data[end:]
    elif name == 'damaged':
        # Cut off in the middle of the entity, as a transfer that broke
        data = data[:data.index(b'AcDbPolyline') + 40]
    elif name == 'bad_number':
        at = data.index(b'\n 10\n', data.index(b'AcDbPolyline'))
        data = data[:at + 5] + b'1O.5' + data[data.index(b'\n', at + 5):]
    with open(path, 'wb') as f:
        f.write(data)


if __name__ == '__main__':
    os.makedirs(FOLDER, exist_ok=True)
    for name in sys.argv[1:] or N:
        make(name)
        print(name)
