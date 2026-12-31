# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Bent around an axis between two heights: the line through the origin of the frame along z keeps its length and becomes
an arc of `angle` degrees towards x, with the radius (end - start) / angle. Below `start` the body stays, above `end` it
goes along as the last cross-section does.

OpenCascade turns the cross-section of a box, a rod or an outline around the axis of the bend (`BRepPrimAPI_MakeRevol`)
and joins the straight ends. Holes across the axis and balls are spline surfaces through mapped points. The lists of the
part are those of `deform_help`; they count in the frame.
"""
import math

import numpy as np

from judge import Case
from occt import Refused, box, common, cut, disc, done, extrude, join, moved, polygon, revolve, solids, turned
from ops.deform_help import mapped
from ops.deform_help.course import FAR, FAR_WHY, SLANTED, case, heights, refused

pi = math.pi


def radius(p):
    return (p.end - p.start) / math.radians(p.angle)


def the_map(p):
    big, start, end = radius(p), p.start, p.end

    def at(q, k):
        if k == 0:
            return q.copy()
        w = (np.minimum(q[..., 2], end) if k == 1 else end) - start
        w = np.broadcast_to(w / big, q.shape[:-1]) if k == 2 else (q[..., 2] - start) / big
        along = q[..., 2] - end if k == 2 else 0
        out = big - q[..., 0]
        found = q.copy()
        found[..., 0] = big - out * np.cos(w) + along * np.sin(w)
        found[..., 2] = start + out * np.sin(w) + along * np.cos(w)
        return found
    return mapped.Map(at, [start, end])


def section(row, kind, z):
    """The cross-section of an upright primitive at a height."""
    if kind == 'box':
        x, y, _z, a, b, _c = row
        return polygon([[x, y, z], [x + a, y, z], [x + a, y + b, z], [x, y + b, z]])
    if kind == 'cone':
        return disc(row[6], [row[0], row[1], z])
    return polygon([[x, y, z] for x, y in row])


def bent_prism(p, row, kind, low, high):
    """The three pieces of an upright primitive: below the bend, in it, above it."""
    big, found = radius(p), []
    axis, centre = (0, 1, 0), (big, 0, p.start)
    if low < p.start:
        found.append(extrude(section(row, kind, low), min(high, p.start) - low))
    a, b = max(low, p.start), min(high, p.end)
    if b - a > 1e-9:
        first = turned(section(row, kind, p.start), math.degrees((a - p.start) / big), axis, centre)
        found.append(revolve(first, math.degrees((b - a) / big), centre, axis))
    elif high <= p.start:
        pass
    if high > p.end:
        a = max(low, p.end)
        straight = extrude(section(row, kind, a - (p.end - p.start)), high - a)
        found.append(turned(straight, p.angle, axis, centre))
    return found


def primitives(p, m, before):
    g, found = vars(p), []
    for row in g.get(before + 'boxes', []):
        found.append(bent_prism(p, row, 'box', row[2], row[2] + row[5]))
    for row in g.get(before + 'cones', []):
        if mapped.is_upright(row) and row[6] == row[7] and row[5] > 0:
            found.append(bent_prism(p, row, 'cone', row[2], row[2] + row[8]))
        else:
            found.append([mapped.mapped_rod(m, row, 0, row[8], m.piece(row[2]))])
    if before + 'outline' in g:
        found.append(bent_prism(p, g[before + 'outline'], 'outline', 0, g[before + 'height']))
    for row in g.get(before + 'balls', []):
        found.append([mapped.mapped_ball(m, row)])
    return found


def sound(p):
    """Refuses what reaches the axis of the bend, or runs into itself."""
    heights(p)
    if not 0 < p.angle < 1e300:
        raise Refused('a bend by an angle that is not above 0')
    reach = max(b[0] + b[3] for b in vars(p).get('boxes', [[0, 0, 0, 0]]))
    if reach >= radius(p):
        raise Refused('the body reaches the axis of the bend')


def build(p):
    sound(p)
    m = the_map(p)
    pieces = primitives(p, m, '')
    if p.angle > 180 and len(pieces) == 1 and len(pieces[0]) == 3:
        # The straight ends may meet
        both = common(pieces[0][0], pieces[0][2])
        if solids(both):
            raise Refused('the ends run through each other')
    result = join(*[join(*parts) for parts in pieces])
    less = [join(*parts) for parts in primitives(p, m, 'no_')]
    return cut(result, *less) if less else result


def scad(given):
    function = '''big = (end - start) / (angle * PI / 180);
function f(p) = let (w = min(max((p[2] - start) / (end - start), 0), 1) * angle, u = max(p[2] - end, 0), out = big - p[0])
  p[2] <= start ? p : [big - out * cos(w) + u * sin(w), p[1], start + out * sin(w) + u * cos(w)];'''
    return mapped.scad(given, 'PI = 3.141592653589793;\n' + function, '[start, end]')


def bend(name, why, part, start, end, angle, volume=None, **more):
    more.setdefault('fn', (16, 32, 64) if 'no_cones' in part else (32, 64, 128))
    text = more.pop('scad', None)
    return case(name, why, part, start, end, dict(angle=angle), build, (lambda given: text) if text else scad,
                volume or (lambda p: mapped.volume(p, the_map(p))), **more)


def prism_scad(given):
    """An outline bent: one polyhedron through its corners below, along the arc and above; all its faces are flat."""
    return '''big = (end - start) / (angle * 3.141592653589793 / 180);
function f(p) = let (w = min(max((p[2] - start) / (end - start), 0), 1) * angle, u = max(p[2] - end, 0), out = big - p[0])
  p[2] <= start ? p : [big - out * cos(w) + u * sin(w), p[1], start + out * sin(w) + u * cos(w)];
k = len(outline);
zs = concat([0], [for (i = [0 : $fn]) start + (end - start) * i / $fn], [height]);
l = len(zs);
polyhedron([for (z = zs) for (p = outline) f([p[0], p[1], z])],
  concat([[for (i = [0 : k - 1]) i]], [[for (i = [0 : k - 1]) l * k - 1 - i]],
    [for (j = [0 : l - 2]) for (i = [0 : k - 1]) let (a = j * k + i, b = j * k + (i + 1) % k)
      each [[a, b + k, b], [a, a + k, b + k]]]));'''


def triangle_volume(p):
    """Pappus: the area times the way of its centre, which lies at x = -1."""
    big = radius(p)
    return 27 * (50 - (p.end - p.start) + math.radians(p.angle) * (big + 1))


BAR = dict(boxes=[[-2, -3, 0, 4, 6, 50]])
WIDE = dict(boxes=[[-3, -5, 0, 6, 10, 50]])
CASES = [
    bend('quarter', 'A quarter of a turn: planes and cylinders.', BAR, 10, 40, 90),
    bend('half', 'Half a turn, a hairpin.', BAR, 10, 40, 180),
    bend('past_half', 'More than half a turn, still clear of itself.', dict(boxes=[[-2, -3, 0, 4, 6, 45]]), 10, 40, 240),
    bend('rod', 'A rod along the line that keeps its length becomes a piece of a ring.',
         dict(cones=[[0, 0, 0, 0, 0, 1, 3, 3, 50]]), 10, 40, 100),
    bend('rod_off_line', 'A rod whose axis is nearer to the axis of the bend.', dict(cones=[[1, 2, 0, 0, 0, 1, 3, 3, 50]]),
         10, 40, 120),
    bend('prism', 'A triangle: two of its sides become cones.', dict(outline=[[-4, -3], [5, 0], [-4, 3]], height=50), 10, 40,
         120, volume=triangle_volume, scad=prism_scad(None), fn=(48, 96, 192)),
    bend('whole_length', 'Both heights lie on the end faces.', BAR, 0, 50, 90),
    bend('below_the_body', 'Beside the body: all of it is turned and set on the end of the arc.', BAR, -20, -10, 90),
    bend('above_the_body', 'Beside the body on the other side: nothing changes.', BAR, 60, 70, 90),
    bend('tube', 'A tube: two rings.', dict(cones=[[0, 0, 0, 0, 0, 1, 4, 4, 50]], no_cones=[[0, 0, -1, 0, 0, 1, 3, 3, 52]]),
         10, 40, 90, fn=(32, 64, 128)),
    bend('thin_strip', 'A strip of 0.1 mm.', dict(boxes=[[-0.05, -5, 0, 0.1, 10, 50]]), 10, 40, 90, fn=(64, 128, 256)),
    bend('hole_along_axis', 'A hole in the direction of the axis of the bend.',
         dict(WIDE, no_cones=[[0, -9, 25, 0, 1, 0, 1.5, 1.5, 18]]), 10, 40, 90),
    bend('hole_across', 'A hole from the inner wall to the outer one.', dict(WIDE, no_cones=[[-9, 1, 25, 1, 0, 0, 2, 2, 18]]),
         10, 40, 90, fn=(32, 64, 128)),
    bend('ball', 'A ball in the bend.', dict(balls=[[0, 0, 25, 5]]), 10, 40, 90, fn=(64, 128, 256), wider={'box': 2e-3},
         wider_why='the box is that of the facets, which can be 0.002 mm too small'),
    bend('a_hair', 'A bend by half a degree: a radius of 3 metres.', BAR, 10, 40, 0.5),
    bend('slanted', 'Around an axis that is aslant.', BAR, 10, 40, 90, frame=SLANTED),
    bend('far_away', 'Ten metres from the origin.', BAR, 10, 40, 90, frame=FAR, no_scad=FAR_WHY),
    refused('reaches_the_axis', 'A radius of 1.9 mm for a wall 2 mm inwards.', BAR, 10, 40, dict(angle=916.7), build),
    refused('runs_into_itself', 'Three quarters of a turn: the upper end runs through the lower one.', BAR, 10, 40,
            dict(angle=270), build),
    refused('angle_zero', 'A bend by nothing has no radius.', BAR, 10, 40, dict(angle=0), build),
    refused('angle_below_zero', 'A bend the other way is asked for by turning the frame.', BAR, 10, 40, dict(angle=-30),
            build),
    refused('no_height', 'Both heights the same.', BAR, 20, 20, dict(angle=45), build),
]
