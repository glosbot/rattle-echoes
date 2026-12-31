# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Two sheets joined by a bend, and marks for a press brake cut at the ends of the bend lines."""
import math

from ops.sheet_metal_help_two import Arm, case_of, rect, width


def chain(p):
    """The joined sheet as one flat strip: the first sheet, the bend, the second sheet (perhaps bent itself)."""
    t, r, k, angle, cross, far = p['t'], p['r'], p['k'], p['angle'], p['cross'], p['far']
    before = (r + t if angle > 0 else r) * math.tan(math.radians(abs(angle)) / 2)
    start, w = cross - before, width(angle, r, t, k)
    first, second = p['first'], p['second']
    low, high = max(first[0], second[0]), min(first[1], second[1])
    end = start + w + far - before
    folds = [(start, w, angle, r)]
    pieces = [rect(-first[1], 0, -first[0], start), rect(-high, start, -low, start + w)]
    if p['bent']:
        place, turn, radius = p['bent']
        own = width(turn, radius, t, k)
        begin = start + w + place - before
        folds.append((begin, own, turn, radius))
        end = start + w + far - before
        pieces += [rect(-second[1], start + w, -second[0], begin),
                   rect(-second[1], begin, -second[0], begin + own),
                   rect(-second[1], begin + own, -second[0], end)]
    else:
        pieces.append(rect(-second[1], start + w, -second[0], end))
    return [Arm(pieces, folds, (0, 0, -90))]


def join(name, why, angle=90, cross=40, far=30, first=(0, 30), second=(0, 30), own=30, edge=5, turned=0, r=3, t=2,
         k=0.44, bent=None, **more):
    """`own` is the length of the first sheet, `edge` where the second one begins, measured from the crossing line;
    `turned`: it lies with its upper side down."""
    given = dict(t=t, r=r, k=k, angle=angle, cross=cross, far=far, first=list(first), second=list(second), own=own,
                 edge=edge, turned=turned, bent=list(bent) if bent else 0)
    return case_of(name, why, given, chain, **more)


X, Y = 60.0, 40.0


def marked(p):
    """A plate with one flange and V notches at both ends of its bend line, as a flat strip or folded."""
    t, r, k, angle, height = p['t'], p['r'], p['k'], p['angle'], p['height']
    back = (r + t) * math.tan(math.radians(abs(angle)) / 2)
    start, w = X - back, width(angle, r, t, k)
    end = start + w + height - back
    half, deep = p['notch'][0] / 2, p['notch'][1]
    middle = start + w / 2
    cuts = sorted({0.0, start, start + w, end, middle - half, middle, middle + half})
    pieces = []
    for low, high in zip(cuts, cuts[1:]):
        go = lambda v: max(0.0, deep * (1 - abs(v - middle) / half))
        pieces.append([(-Y + go(low), low), (-go(low), low), (-go(high), high), (-Y + go(high), high)])
    a = angle if p['state'] == 'folded' else 0
    return [Arm(pieces, [(start, w, a, r)], (0, 0, -90))]


def notched(name, why, state, angle=90, height=20, notch=(3, 2), r=3, t=2, **more):
    given = dict(t=t, r=r, k=0.44, angle=angle, height=height, notch=list(notch), state=state)
    return case_of(name, why, given, marked, **more)


CASES = [
    join('square', 'Two sheets at right angles; the first one grows until the bend fits.'),
    join('half_square', 'At 45 degrees.', angle=45),
    join('obtuse', 'At 120 degrees.', angle=120, cross=42, far=35, edge=14),
    join('downwards', 'The second sheet leads down.', angle=-90),
    join('downwards_45', 'Down by 45 degrees.', angle=-45),
    join('turned_over', 'The second sheet lies with its upper side down.', turned=1),
    join('turned_down', 'Turned over and leading down.', angle=-60, turned=1),
    join('overlapping', 'Edges of different length and place: the bend is as wide as what both have.',
         first=(0, 30), second=(12, 45)),
    join('inside', 'The second edge lies within the first one.', first=(0, 40), second=(10, 25)),
    join('shrinks', 'The first sheet is longer than needed and is cut back.', own=45),
    join('long_legs', 'Long legs: both sheets grow.', cross=70, far=60, own=20, edge=25),
    join('other_radius', 'A radius of its own, 6 mm.', r=6, cross=45),
    join('sharp', 'A join without a radius.', r=0, k=0.5),
    join('second_bent', 'The second sheet has a bend of its own.', far=45, bent=(22, -90, 3)),
    join('second_bent_turned', 'The same, turned over.', far=45, turned=1, bent=(24, 60, 4)),
    notched('marks_flat', 'Notches at the ends of the bend line, in the flat sheet.', 'flat'),
    notched('marks_folded', 'The notches lie within the strip and wind round the bend.', 'folded', notch=(4, 3), fn=(96, 192, 384)),
    notched('marks_down', 'Notches of a bend that goes down.', 'folded', angle=-90, notch=(5, 2), fn=(96, 192, 384)),
]
