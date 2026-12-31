# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Which edges and points of a cage stay sharp: the smooth surface of the net with its new sharpness."""
import numpy as np

from judge import Case
from ops.forms import BLOCK, HOUSE, ROOF, block, prism, sheet, torus
from ops.forms_help import EVER, NONE, case, shape
from ops.forms_help.edit import Mesh, all_sharp, given, key, mesh, refuse


def fits(sharpness):
    if not (0 < sharpness <= 8 or sharpness == EVER):
        refuse('no such sharpness')


def chosen(m, pick):
    have = m.edge_faces()
    found = {key(*e) for e in pick}
    if not found or not found <= set(have):
        refuse('no such edge')
    return found


def turns(m, angle):
    """The edges at which the two faces turn by more than the angle in degrees."""
    found = []
    for e, fs in m.edge_faces().items():
        if len(fs) == 2:
            a, b = m.normal(fs[0]), m.normal(fs[1])
            if np.degrees(np.arccos(np.clip(a @ b, -1, 1))) > angle + 1e-5:
                found.append(e)
    return found


def around(m, faces):
    """The sides of the chosen faces that no other chosen face walks the other way."""
    walked = {s for f in faces for s in m.sides(int(f))}
    found = {key(a, b) for a, b in walked if (b, a) not in walked}
    if not found:
        refuse('these faces have no border')
    return found


def edited(p):
    m = mesh(p)
    how = p.how
    if how in ('crease', 'uncrease'):
        found = chosen(m, p.pick)
    elif how == 'crease_angle':
        if not 0 <= p.angle < 180:
            refuse('no such angle')
        found = turns(m, p.angle)
    elif how == 'crease_border':
        found = around(m, p.which)
    else:
        if not p.which or max(p.which) >= len(m.points):
            refuse('no such point')
    if how in ('crease', 'crease_angle', 'crease_border', 'sharp_points'):
        fits(p.sharpness)
    if how == 'uncrease':
        for e in found:
            m.edges.pop(e, None)
    elif how == 'sharp_points':
        m.corners.update({int(i): p.sharpness for i in p.which})
    elif how == 'unsharp_points':
        for i in p.which:
            m.corners.pop(int(i), None)
    else:
        m.edges.update({e: p.sharpness for e in found})
    return m.net()


def op(name, why, points, faces, how, edges=NONE, corners=NONE, open_=False, formula=None, fn=None, no_scad=None, **more):
    extra = {} if formula is None else {'formula': formula}
    extra.update({k: v for k, v in (('fn', fn), ('no_scad', no_scad)) if v})
    return case(name, why, given(points, faces, edges, corners, how=how, **more), edited, open_=open_, **extra)


def rejected(name, why, points, faces, **more):
    return Case(name, why, given(points, faces, **more), occt=lambda p: shape(edited(p)), refused=True)


B = block(30, 20, 12)
TOP = [[4, 5], [5, 7], [7, 6], [6, 4]]
HEX = prism(6, 12, 9)
RING = torus(8, 6, 30, 10)
WAVE = sheet(4, 3, 10, lambda i, j: 6 * np.sin(i * 1.3) * np.cos(j * 0.9))
BOX_VALUES = {'volume': 7200, 'area': 2400, 'faces': 6, 'edges': 12}


# `fn` of 32 to 128: a side of the box of two cases is met between the points of the coarser nets
def box(p):
    return BOX_VALUES


CASES = [
    op('top_sharp', 'crease the four edges of the top for ever.', B, BLOCK, 'crease', pick=TOP, sharpness=EVER),
    op('lower_again', 'crease replaces the sharpness that an edge had, also with a smaller one.', B, BLOCK, 'crease',
       [[4, 5, 3], [5, 7, EVER], [6, 7, 1]], pick=[[5, 4], [5, 7]], sharpness=0.4, fn=(32, 64, 128)),
    op('highest', 'crease with the highest finite sharpness, eight steps, on one edge of a block.', B, BLOCK, 'crease',
       pick=[[4, 5]], sharpness=8,
       no_scad='an edge of sharpness 8 stays sharp for eight steps, more than a polyhedron here has'),
    op('smooth_top', 'uncrease takes the sharpness of the top off a block with all edges sharp.', B, BLOCK, 'uncrease',
       all_sharp(BLOCK), pick=TOP),
    op('rim_stays', 'uncrease of an edge of a rim changes nothing: it is sharp by itself.', *WAVE, 'uncrease',
       [[0, 1, 2], [5, 6, 2]], open_=True, pick=[[0, 1], [5, 6]]),
    op('angle_block', 'crease_angle of 45 degrees makes all twelve edges of a block sharp: the block itself.', B, BLOCK,
       'crease_angle', angle=45, sharpness=EVER, formula=box),
    op('angle_at_the_limit', 'crease_angle of exactly 90 degrees finds no edge of a block: they have to turn by more.',
       B, BLOCK, 'crease_angle', [[4, 5, 1]], angle=90, sharpness=EVER),
    op('angle_lids', 'crease_angle of 75 degrees makes the rims of a prism sharp and leaves its walls smooth.', *HEX,
       'crease_angle', angle=75, sharpness=EVER),
    op('angle_roof', 'crease_angle with a finite sharpness on a house with a ridge.', HOUSE, ROOF, 'crease_angle',
       angle=50, sharpness=1.5),
    op('angle_open', 'crease_angle on a waved sheet: only edges with two faces are taken.', *WAVE, 'crease_angle',
       open_=True, angle=25, sharpness=EVER),
    op('band', 'crease_border of a band of faces around a torus: two sharp rings.', *RING, 'crease_border',
       which=[i for i in range(48) if i % 6 in (0, 1)], sharpness=EVER),
    op('two_faces', 'crease_border of the top and the front together: the edge between them stays smooth.', B, BLOCK,
       'crease_border', which=[1, 2], sharpness=2.5),
    op('border_at_rim', 'crease_border of faces at the rim of a sheet.', *WAVE, 'crease_border', open_=True,
       which=[0, 1], sharpness=EVER),
    op('points_finite', 'sharp_points with a finite sharpness at two corners of a block.', B, BLOCK, 'sharp_points',
       which=[7, 0], sharpness=2),
    op('points_for_ever', 'sharp_points for ever on smooth edges: the skin goes through the corner in a tip.', B, BLOCK,
       'sharp_points', which=[7], sharpness=EVER),
    op('points_replaced', 'sharp_points replaces the sharpness of a point, also with a smaller one.', B, BLOCK,
       'sharp_points', NONE, [[7, 4], [6, 1]], which=[7], sharpness=0.5, fn=(32, 64, 128)),
    op('points_at_sharp', 'sharp_points for ever where all edges are sharp already: the block itself.', B, BLOCK,
       'sharp_points', all_sharp(BLOCK), which=list(range(8)), sharpness=EVER, formula=box),
    op('points_on_rim', 'sharp_points for ever at the four tips of a sheet: they stay corners.', *WAVE, 'sharp_points',
       open_=True, which=[0, 3, 16, 19], sharpness=EVER),
    op('points_smooth', 'unsharp_points makes two of three sharp points smooth again.', B, BLOCK, 'unsharp_points',
       NONE, [[7, 3], [0, 2], [5, 2]], which=[7, 0]),
    op('points_smooth_rim', 'unsharp_points at the tips of a sheet: the border rounds them again.', *WAVE,
       'unsharp_points', NONE, [[0, EVER], [3, EVER], [16, EVER], [19, EVER]], open_=True, which=[0, 19]),
    rejected('no_sharpness', 'crease with a sharpness of nothing.', B, BLOCK, how='crease', pick=TOP, sharpness=0),
    rejected('too_sharp', 'sharp_points above eight and not for ever.', B, BLOCK, how='sharp_points', which=[7],
             sharpness=9),
    rejected('across', 'crease of an edge across a face.', B, BLOCK, how='crease', pick=[[4, 7]], sharpness=1),
    rejected('straight_angle', 'crease_angle of 180 degrees.', B, BLOCK, how='crease_angle', angle=180, sharpness=1),
    rejected('all_faces', 'crease_border of every face of a closed cage: no border.', B, BLOCK, how='crease_border',
             which=[0, 1, 2, 3, 4, 5], sharpness=1),
    rejected('no_point', 'unsharp_points of a point that is not there.', B, BLOCK, how='unsharp_points', which=[9]),
]
