# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Fold: a flat sheet bent along a line, straight or aslant, and steps made of two bends."""
import math

from ops.sheet_metal_help_two import Arm, case_of, din, rect, width

PLATE = rect(0, 0, 60, 40)
PRONGS = [(0, 0), (60, 0), (60, 10), (20, 10), (20, 30), (60, 30), (60, 40), (0, 40)]
CONVEX = [rect(0, 0, 20, 40), rect(20, 0, 60, 10), rect(20, 30, 60, 40)]
BETWEEN = [rect(0, 0, 60, 40), rect(20, 10, 61, 30)]      # the same as a whole plate and what is cut out of it


def table_value(kind, value, angle, radius, t):
    """The flat length of a bend from a table with the same value everywhere."""
    if kind == 'k':
        return width(angle, radius, t, value)
    if kind == 'allowance':
        return value
    return 2 * (radius + t) * math.tan(math.radians(abs(angle)) / 2) - value


def length_of(p, angle, radius):
    if p['rule'] == 'din':
        return width(angle, radius, p['t'], din(radius, p['t']))
    if p['rule'] == 'k':
        return width(angle, radius, p['t'], p['value'])
    return table_value(p['rule'], p['value'], angle, radius, p['t'])


def local(p):
    """The first line's direction and the frame of the arm: x along the line, y across it."""
    dx, dy = p['folds'][0][2], p['folds'][0][3]
    n = math.hypot(dx, dy)
    return (dx / n, dy / n), (-dy / n, dx / n)


def to_local(p, points):
    d, m = local(p)
    return [(x * d[0] + y * d[1], x * m[0] + y * m[1]) for x, y in points]


def arm(p):
    """The folds of the case in the local frame, with the flat lengths worked out here."""
    d, m = local(p)
    folds = []
    for x, y, _dx, _dy, angle, radius, line in p['folds']:
        radius = p['r'] if radius < 0 else radius
        w = length_of(p, angle, radius)
        begin = x * m[0] + y * m[1] + {0: -w / 2, 1: 0.0, 2: -w}[int(line)]
        folds.append((begin, w, angle, radius))
    degrees = math.degrees(math.atan2(d[1], d[0]))
    outline = [tuple(q) for q in p['outline']]
    convex = CONVEX if outline == PRONGS else [outline]
    holes = []
    panels = [to_local(p, c) for c in convex]
    if p.get('hole'):
        x0, y0, x1, y1 = p['hole']
        holes = to_local(p, rect(x0, y0, x1, y1))
    made = Arm(panels, folds, (0, 0, degrees))
    if outline == PRONGS:
        made.opened = [to_local(p, c) for c in BETWEEN]
    return [made], holes


def build(p):
    arms, hole = arm(p)
    if not hole:
        return arms
    # A square hole: the outline is divided around it, along and across the bend
    xs, ys = sorted({q[0] for q in hole}), sorted({q[1] for q in hole})
    old = arms[0].panels[0]
    x0, x1 = min(q[0] for q in old), max(q[0] for q in old)
    y0, y1 = min(q[1] for q in old), max(q[1] for q in old)
    arms[0].panels = [rect(x0, y0, x1, ys[0]), rect(x0, ys[1], x1, y1),
                      rect(x0, ys[0], xs[0], ys[1]), rect(xs[1], ys[0], x1, ys[1])]
    arms[0].opened = (old, hole)
    return arms


def jogged(p):
    """A step: two bends, the flat part between them as long as the height asks for."""
    x, y, dx, dy, height, angle, radius = p['jog']
    radius = p['r'] if radius < 0 else radius
    n = math.hypot(dx, dy)
    d, m = (dx / n, dy / n), (-dy / n, dx / n)
    w = width(angle, radius, p['t'], p['value'])
    a = math.radians(angle)
    between = (abs(height) - (2 * radius + p['t']) * (1 - math.cos(a))) / math.sin(a)
    sign = 1 if height > 0 else -1
    begin = x * m[0] + y * m[1]
    folds = [(begin, w, sign * angle, radius), (begin + w + between, w, -sign * angle, radius)]
    outline = [(a * d[0] + b * d[1], a * m[0] + b * m[1]) for a, b in p['outline']]
    return [Arm([outline], folds, (0, 0, math.degrees(math.atan2(d[1], d[0]))))]


def fold(name, why, folds, outline=PLATE, t=2, r=3, rule='k', value=0.44, hole=None, **more):
    given = dict(t=t, r=r, rule=rule, value=value, outline=[list(q) for q in outline], folds=folds)
    if hole:
        given['hole'] = hole
    return case_of(name, why, given, build, **more)


def jog(name, why, row, t=2, r=3, **more):
    given = dict(t=t, r=r, rule='k', value=0.44, outline=[list(q) for q in PLATE], jog=row)
    return case_of(name, why, given, jogged, **more)


def line(angle=90, radius=-1, place=0, x=30, dx=0, dy=-1, y=0):
    return [x, y, dx, dy, angle, radius, place]


CASES = [
    fold('straight_up', 'A plate folded up by a quarter turn, the strip around the line.', [line()]),
    fold('down_60', 'Folded down by 60 degrees: the underside becomes the outer side.', [line(-60)]),
    fold('strip_begins', 'The strip begins at the line.', [line(90, place=1, x=20)]),
    fold('strip_ends', 'The strip ends at the line.', [line(90, place=2, x=40)]),
    fold('other_radius', 'A radius of its own and more than a quarter turn.', [line(135, radius=6, x=28)]),
    fold('sharp', 'A radius of 0: a wedge with its inner side in one line.', [line(90)], r=0, value=0.5),
    fold('k_zero', 'K = 0: the inner side keeps its length.', [line(90)], r=4, value=0.0),
    fold('k_half', 'K = 0.5: the middle of the sheet keeps its length.', [line(-45)], r=1, value=0.5),
    fold('din', 'The K factor of DIN 6935 for a radius of 3 mm and 2 mm of sheet.', [line(90)], rule='din', value=0),
    fold('table_k', 'A bend table of K factors.', [line(90)], rule='k', value=0.3),
    fold('table_allowance', 'A bend table of flat lengths.', [line(90)], rule='allowance', value=6.5),
    fold('table_deduction', 'A bend table of deductions from the two outer legs.', [line(90)], rule='deduction',
         value=4.2),
    fold('aslant', 'A line across a rectangle at an angle: the borders wind around the bend.', [line(90, dx=0.3)]),
    fold('second_fold', 'A second fold on the panel that the first one moved.', [line(90, x=20), line(-90, x=42)]),
    fold('prongs', 'One line across two prongs bends both.', [line(60, x=40)], outline=PRONGS),
    fold('hole_over_strip', 'A square hole wider than the strip: the bend loses a sector.', [line(90)],
         hole=[24, 14, 36, 26]),
    fold('hole_in_strip', 'A square hole inside the strip: a sector is cut out of the bend.', [line(90)], r=6,
         hole=[28, 12, 32, 22]),
    jog('jog_up', 'A step up by two quarter turns.', [20, 0, 0, -1, 12, 90, -1]),
    jog('jog_down', 'A step down by two bends of 45 degrees.', [20, 0, 0, -1, -10, 45, -1]),
    jog('jog_aslant', 'A step along a line that does not run across the plate.', [26, 0, 0.1, -1, 9, 60, -1]),
]
