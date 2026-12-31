# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Hems: the edge of a plate turned over, flat, open, rolled, as a drop, round a rope or twice.

The plate is a box without the strip that the first bend takes and without the reliefs; the bends are prisms of ring
sectors and the legs flat pieces, one after the other. The angle by which the leg of a teardrop or a rope leans is found
here by bisection: the lowest corner of its far end stands `gap` above the sheet.
"""
import math

from judge import Case
from occt import box, cut

from ops.sheet_metal_help import SCAD_LIB, edge_place, fuse, lean_to, numbers, occ, scad, walk


def legs_of(p):
    """The bends of the hem as [angle, inner radius, length], for a hem that turns up."""
    t, v = p['t'], p['sizes']
    kind = p['hem']
    if kind == 'Flat':          # length, gap
        return [[180, v[1] / 2, v[0]]]
    if kind == 'Open':          # radius, length
        return [[180, v[0], v[1]]]
    if kind == 'Rolled':        # radius, angle
        return [[v[1], v[0], 0]]
    if kind == 'Teardrop':      # radius, length, gap
        legs = lambda a: [[180 + a, v[0], v[1]]]
        return legs(lean_to(t, legs, v[2]))
    if kind == 'Rope':          # radius, length, foot, gap
        legs = lambda a: [[180 + a, v[0], v[1]], [-a, v[0], v[2]]]
        return legs(lean_to(t, legs, v[3]))
    # Double: outer length, inner length, gap. The first bend leaves room for the inner layer with a gap on both sides
    return [[180, t / 2 + v[2], v[0]], [180, v[2] / 2, v[1]]]


def parts(p):
    """The boxes of the plate and of what is cut from it, and the hem as (pieces, place, u0, u1)."""
    t, (wide, deep) = p['t'], p['plate']
    legs = legs_of(p)
    first, radius = legs[0][0], legs[0][1]
    back = 0.0
    if p['position'] == 'Tangent':
        back = radius + t if first >= 90 else (radius + t) * math.sin(math.radians(first))
    if not p['up']:
        legs = [[-a, r, length] for a, r, length in legs]
    u0, u1 = 0.0, deep
    if p['extent'] == 'Middle':
        u0, u1 = (deep - p['by']) / 2, (deep + p['by']) / 2
    # The edge x = wide runs from y = 0 to y = deep; along it u is counted back from its end
    place = edge_place((wide, 0), (wide, deep), back)
    cuts = []
    if back:
        # over the border of the plate, or into the reliefs beside it
        cuts.append(((back + 1, u1 - u0 + t, t + 2), (wide - back, deep - u1 - t / 2, -1)))
    width, sink = t, t / 2          # the relief of the rule
    if p['extent'] == 'Middle':
        for u in (u0 - width, u1):
            cuts.append(((back + sink + 1, width, t + 2), (wide - back - sink, deep - u - width, -1)))
    return cuts, (walk(t, legs), place, u0, u1)


def occ_shape(p):
    p = dict(vars(p))
    cuts, (pieces, place, u0, u1) = parts(p)
    plate = box((*p['plate'], p['t']))
    for size, at in cuts:
        plate = cut(plate, box(size, at))
    return fuse([plate, occ(p['t'], pieces, place, u0, u1, p['lean'])])


def scad_text(p):
    cuts, (pieces, place, u0, u1) = parts(p)
    text = SCAD_LIB + 'union() {\ndifference() {\ncube([plate[0], plate[1], t]);\n'
    text += ''.join('translate(%s) cube(%s);\n' % (numbers(at), numbers(size)) for size, at in cuts)
    return text + '}\n' + scad(p['t'], pieces, place, u0, u1, p['lean']) + '\n}'


def by_hand(p):
    """Plate, rings and legs. Only where no layer lies on another and the sides do not lean."""
    p = dict(vars(p))
    cuts, (pieces, _place, u0, u1) = parts(p)
    t, (wide, deep), width = p['t'], p['plate'], u1 - u0
    volume = wide * deep * t - ((cuts[0][0][0] - 1) * width * t if cuts else 0)
    for q in pieces:
        if q[0] == 'bend':
            volume += math.radians(abs(q[5])) * (q[2] + t / 2) * t * width
        else:
            volume += q[4] * t * width
    return {'volume': volume, 'bodies': 1}


def hem(name, why, kind, sizes, formula=True, **given):
    p = dict(t=1.0, plate=[40, 30], hem=kind, sizes=sizes, up=True, position='Tangent', extent='Full', by=0.0,
             lean=[0.0, 0.0])
    p.update(given)
    return Case(name, why, p, occt=occ_shape, scad=scad_text(p), formula=by_hand if formula else None)


CASES = [
    hem('flat_gap', 'Pressed down to a gap of half a thickness.', 'Flat', [8.0, 0.5]),
    hem('flat_closed', 'A gap of 0: the two layers are one solid and the bend is half a disc.', 'Flat', [8.0, 0.0]),
    hem('flat_down', 'The same with a gap, turned under the plate.', 'Flat', [8.0, 0.6], up=False),
    hem('open_up', 'Turned back round a radius.', 'Open', [2.0, 7.0]),
    hem('open_adjacent_down', 'An open hem that begins in the edge and goes under.', 'Open', [1.5, 6.0], up=False,
        position='Adjacent'),
    hem('rolled_270', 'Rolled by three quarters of a turn, without a flat leg.', 'Rolled', [3.0, 270.0]),
    hem('rolled_300_down', 'Rolled further, downwards: the end comes near the sheet.', 'Rolled', [3.0, 300.0],
        up=False, t=1.5),
    hem('rolled_60', 'Rolled by less than a quarter turn: the bend begins closer to the edge.', 'Rolled', [4.0, 60.0]),
    hem('teardrop', 'More than half a turn: the leg comes back to the sheet like the side of a drop.', 'Teardrop',
        [3.0, 9.0, 0.5]),
    hem('teardrop_down', 'A teardrop under the plate, with a gap of 0.2.', 'Teardrop', [2.0, 8.0, 0.2], up=False),
    hem('rope', 'A loop with a foot that lies along the sheet.', 'Rope', [3.0, 5.0, 4.0, 0.4]),
    hem('rope_down', 'The same under a thicker plate.', 'Rope', [4.0, 6.0, 5.0, 0.3], up=False, t=1.5),
    hem('double_gap', 'Turned over twice with gaps between the layers: the raw edge lies inside.', 'Double',
        [9.0, 7.0, 0.3]),
    hem('double_closed', 'Turned over twice and pressed: three layers that are one solid.', 'Double', [9.0, 7.0, 0.0]),
    hem('middle_relief', 'A hem on the middle of the edge, with reliefs beside its bend.', 'Open', [2.0, 6.0],
        formula=False, extent='Middle', by=18.0),
    hem('middle_flat', 'A flat hem on the middle of the edge.', 'Flat', [5.0, 0.4], formula=False, extent='Middle',
        by=12.0, up=False),
    hem('leaning', 'The sides of the leg lean, as where two hems meet at a corner.', 'Flat', [8.0, 0.5], formula=False,
        lean=[45.0, 20.0]),
]
