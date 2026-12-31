# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Makes the DXF files in this folder that `tests/dxf` reads: `python make.py [FOLDER]`.

Needs ezdxf (MIT licence) from the Python package index; the files here are from version 1.4.5. They are written by
another program than ours, so that our reader does not only read what our writer writes. What is in them is drawn here
by numbers; the tests compare with the same numbers.
"""
import sys
from pathlib import Path

import ezdxf
from ezdxf import units
from ezdxf.math import Vec2

OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).parent


def fixed(doc):
    """The same file on every day."""
    ezdxf.options.write_fixed_meta_data_for_testing = True
    return doc


def everything(version):
    """One entity of every kind that the reader knows, each at a place of its own."""
    doc = fixed(ezdxf.new(version, units=units.MM))
    msp = doc.modelspace()
    doc.layers.add('CUT', color=1, linetype='DASHED' if 'DASHED' in doc.linetypes else 'Continuous')
    hidden = doc.layers.add('HIDDEN', color=3)
    hidden.off()
    frozen = doc.layers.add('FROZEN', color=5)
    frozen.freeze()
    locked = doc.layers.add('LOCKED', color=6)
    locked.lock()
    doc.linetypes.add('GAPS', [4.0, 3.0, -1.0], description='dash and gap')
    cut = {'layer': 'CUT'}
    msp.add_line((0, 0), (10, 5), cut)
    msp.add_line((0, 0, 1), (10, 5, 7), {'layer': 'HIDDEN', 'linetype': 'GAPS', 'color': 2})
    msp.add_circle((20, 0), 4, cut)
    msp.add_arc((30, 0), 5, 350, 80, dxfattribs=cut)
    msp.add_arc((40, 0), 5, 30, 120, dxfattribs={'layer': 'FROZEN', 'extrusion': (0, 0, -1)})
    msp.add_point((1, 2, 3))
    msp.add_solid([(0, 20), (10, 20), (0, 30), (10, 30)])
    msp.add_3dface([(0, 40, 0), (10, 40, 0), (10, 50, 5), (0, 50, 5)])
    msp.add_polyline2d([(50, 0, 0.0), (60, 0, 1.0), (60, 10, 0.0), (50, 10, -0.5)], format='xyb', close=True)
    msp.add_polyline3d([(70, 0, 0), (80, 0, 5), (80, 10, 10)])
    msp.add_text('Width %%c12 \u00b0', height=2.5, rotation=30, dxfattribs=cut).set_placement((5, 60))
    msp.add_text('Middle', height=5).set_placement((50, 60), align=ezdxf.enums.TextEntityAlignment.MIDDLE_CENTER)
    mesh = msp.add_polymesh((3, 3))
    for i in range(3):
        for j in range(3):
            mesh.set_mesh_vertex((i, j), (100 + i, j, i * j))
    from ezdxf.render.forms import cube
    cube().scale_uniform(2).translate(110, 0, 0).render_polyface(msp)
    block = doc.blocks.new('BOLT', base_point=(1, 1))
    block.add_circle((1, 1), 3)
    block.add_line((1, 1), (4, 1), {'layer': 'CUT', 'color': 0})
    block.add_attdef('SIZE', (1, 5), 'size', height=2)
    one = msp.add_blockref('BOLT', (0, 100), {'layer': 'LOCKED', 'color': 4})
    one.add_attrib('SIZE', '8 x 40', (0, 104), {'height': 2})
    msp.add_blockref('BOLT', (20, 100), {'xscale': 2, 'yscale': 1, 'rotation': 90})
    msp.add_blockref('BOLT', (40, 100), {'xscale': -1, 'column_count': 3, 'row_count': 2,
                                         'column_spacing': 10, 'row_spacing': 20})
    outer = doc.blocks.new('PLATE')
    outer.add_blockref('BOLT', (5, 0), {'rotation': 45, 'xscale': 0.5, 'yscale': 0.5})
    msp.add_blockref('PLATE', (100, 100), {'xscale': 3, 'yscale': 2})
    msp.add_linear_dim(base=(0, -10), p1=(0, 0), p2=(10, 5), dimstyle='Standard').render()
    msp.add_linear_dim(base=(0, -20), p1=(0, 0), p2=(10, 5), angle=90, text='<> high').render()
    msp.add_aligned_dim(p1=(0, 0), p2=(10, 5), distance=4).render()
    msp.add_radius_dim((20, 0), radius=4, angle=45).render()
    msp.add_diameter_dim((20, 0), radius=4, angle=30).render()
    msp.add_angular_dim_3p(base=(5, 5), center=(0, 0), p1=(10, 0), p2=(0, 10)).render()
    msp.add_angular_dim_2l(base=(6, 2), line1=((2, 0), (10, 0)), line2=((1, 1), (5, 5))).render()
    msp.add_ordinate_x_dim((10, 5), (0, 5), origin=(3, 0)).render()
    if version == 'R12':
        return doc
    msp.add_ellipse((130, 0), (6, 8), 0.5, 0.5, 4.0, dxfattribs=cut)
    msp.add_ellipse((150, 0), (0, 7), 0.25)
    msp.add_open_spline([(0, 200), (10, 220), (20, 180), (30, 200), (40, 210)], degree=3, dxfattribs=cut)
    msp.add_rational_spline([(50, 200), (60, 200), (60, 210)], [1, 0.5 ** 0.5, 1], degree=2)
    ring = ezdxf.math.closed_uniform_bspline([(70, 200), (80, 200), (80, 210), (70, 210)], order=4)
    msp.add_spline().apply_construction_tool(ring)
    msp.add_spline([(100, 200), (110, 205), (120, 200)], dxfattribs=cut)
    msp.add_lwpolyline([(50, 20, 0, 0, 0), (60, 20, 0, 0, 1), (60, 30, 0, 0, 0)],
                       dxfattribs={'elevation': 4, 'const_width': 0.5}, close=True)
    msp.add_mtext('One\\P{\\fArial|b0|i0;two} \\S1/2; \u4e2d%%d', {'insert': (0, 250), 'char_height': 3, 'width': 40,
                                                            'attachment_point': 5, 'rotation': 90})
    msp.add_leader([(0, 270), (10, 280), (20, 280)])
    msp.add_xline((0, 300), (1, 1))
    msp.add_ray((0, 310), (0, 5))
    full = msp.add_hatch(color=1)
    full.paths.add_polyline_path([(0, 320), (10, 320, 1), (10, 330), (0, 330)], is_closed=True)
    lines = msp.add_hatch(dxfattribs=cut)
    lines.set_pattern_fill('ANSI31', scale=0.5)
    edge = lines.paths.add_edge_path()
    edge.add_line((20, 320), (40, 320))
    edge.add_arc((40, 325), 5, 270, 90, ccw=True)
    edge.add_line((40, 330), (20, 330))
    edge.add_arc((20, 325), 5, 90, 270, ccw=False)
    round_ = msp.add_hatch()
    edge = round_.paths.add_edge_path()
    edge.add_ellipse((60, 325), (8, 0), 0.5, 0, 180)
    edge.add_line((52, 325), (68, 325))
    from ezdxf.render.forms import cube
    if version >= 'R2004':
        msp.add_line((0, 400), (1, 400), {'true_color': 0x102030, 'lineweight': 50})
        cube().translate(200, 0, 0).render_mesh(msp)
    doc.paperspace().add_line((0, 0), (420, 297))
    return doc


def inches():
    doc = fixed(ezdxf.new('R2000', units=units.IN))
    block = doc.blocks.new('HOLE', base_point=(1, 0))
    block.add_circle((1, 0), 0.25)
    msp = doc.modelspace()
    msp.add_lwpolyline([(0, 0), (4, 0), (4, 2), (0, 2)], close=True)
    msp.add_blockref('HOLE', (1, 1), {'column_count': 3, 'column_spacing': 1})
    msp.add_text('one inch', height=1).set_placement((0, 3))
    return doc


if __name__ == '__main__':
    everything('R12').saveas(OUT / 'everything_r12.dxf')
    everything('R2000').saveas(OUT / 'everything_r2000.dxf')
    everything('R2010').saveas(OUT / 'everything_r2010.dxf')
    everything('R2018').saveas(OUT / 'everything_r2018.dxf')
    everything('R2000').saveas(OUT / 'everything_binary.dxf', fmt='bin')
    everything('R12').saveas(OUT / 'everything_r12_binary.dxf', fmt='bin')
    inches().saveas(OUT / 'inches.dxf')
