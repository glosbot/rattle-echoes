# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Unfold and fold again: the flat body, bends half open, and holes that are cut into the flat sheet."""
import math

from judge import Case
from occt import common, cut, line, extrude
from ops.sheet_metal_help_two import Arm, case_of, face, flat_face, rect, volume, width

X, Y = 60.0, 40.0


def bends(p):
    """For each flange: the side (0 at x = X, 1 at x = 0), the angle, where its strip begins, its width and leg."""
    t, r = p['t'], p['r']
    found = []
    for side, angle, height in p['flanges']:
        back = (r + t) * math.tan(math.radians(abs(angle)) / 2)
        start = X - back if side == 0 else -back
        found.append((int(side), angle, start, width(angle, r, t, p['k']), height - back, back))
    return found


def arms(p, shares=None):
    """The arms of the sheet with each bend open by its share: the strip keeps its width, the radius grows."""
    t, r, k = p['t'], p['r'], p['k']
    low, high = 0.0, X
    flanges = []
    for i, (side, angle, start, w, leg, back) in enumerate(bends(p)):
        share = shares[i] if shares else (1.0 if p['state'] == 'folded' else p['state'][i])
        a = angle * share
        radius = r if share == 1 else (w / math.radians(abs(a)) - k * t if a else r)
        if side == 0:
            high = X - back
        else:
            low = back
        flanges.append((side, a, start, w, leg, radius))
    made = []
    base_holes = [(x, y, r_) for x, y, r_ in p['holes']]
    local = {0: lambda x, y: (-y, x), 1: lambda x, y: (y, -x)}
    taken = []
    for side, a, start, w, leg, radius in flanges:
        holes = [(*local[side](x, y), r_) for x, y, r_ in base_holes]
        tools = []
        for (x, y, r_), (u, v, _) in zip(base_holes, holes):
            if v + r_ > start and (x, y) not in taken:
                tools.append((u, v, r_))
                taken.append((x, y))
        span = rect(-Y, start, 0, start + w + leg) if side == 0 else rect(0, start, Y, start + w + leg)
        made.append(Arm([span], [(start, w, a, radius)], (0, 0, -90 if side == 0 else 90), holes, tools))
    holes = [(-y, x, r_) for x, y, r_ in base_holes]
    tools = [(-y, x, r_) for x, y, r_ in base_holes if (x, y) not in taken]
    made.append(Arm([rect(-Y, low, 0, high)], [], (0, 0, -90), holes, tools))
    return made


def unfold(name, why, flanges, state='folded', holes=(), t=2, r=3, k=0.44, **more):
    given = dict(t=t, r=r, k=k, flanges=[list(f) for f in flanges],
                 state=state if isinstance(state, str) else list(state),
                 holes=[list(h) for h in holes] or [[0, 0, 0]])
    cleaned = lambda g: arms(dict(g, holes=[h for h in g['holes'] if h[2] > 0]))
    if state == 'flat':
        cleaned = lambda g: arms(dict(g, holes=[h for h in g['holes'] if h[2] > 0], state=[0] * len(g['flanges'])))
    return case_of(name, why, given, cleaned, **more)


def pattern(name, why, flanges, holes=(), t=2, r=3, k=0.44):
    """The flat pattern as numbers: its area, the widths and the lengths of the middle lines of the bends."""
    given = dict(t=t, r=r, k=k, flanges=[list(f) for f in flanges], state='flat',
                 holes=[list(h) for h in holes] or [[0, 0, 0]])

    def parts(g):
        low, high = ends(g)
        flat = face(rect(low, 0, high, Y))
        for x, y, radius in g['holes']:
            if radius > 0:
                import occt
                flat = cut(flat, occt.disc(radius, (x, y, 0)))
        return flat

    def ends(g):
        low, high = 0.0, X
        for side, angle, start, w, leg, back in bends(g):
            if side == 0:
                high = start + w + leg
            else:
                low = -(start + w + leg)
        return low, high

    def measured(p):
        import occt
        flat = parts(given)
        total, found = 0.0, {}
        for side, angle, start, w, leg, back in bends(given):
            at = start + w / 2 if side == 0 else -(start + w / 2)
            total += occt.length_of(common(line((at, -10), (at, Y + 10)), flat)).Mass()
            found['width%d' % len(found)] = w
        found.update(area=occt.surface_of(flat).Mass(), middle=total)
        return found

    return Case(name, why, given, occt=measured, no_scad='OpenSCAD has no lines and keeps no bend strips')


R = 5.0
CASES = [
    unfold('flat_flange', 'The flat body of a flange: longer than the part by what the strip and leg take.',
           [(0, 90, 20)], 'flat'),
    unfold('flat_two', 'Two flanges at opposite edges, one up and one down, unfolded.', [(0, 90, 18), (1, -60, 15)],
           'flat'),
    unfold('flat_hole', 'A round hole cut across the bend, seen in the flat body.', [(0, 90, 20)], 'flat',
           holes=[(56, 20, R)]),
    unfold('open_all', 'The bend share 0: flat again.', [(0, 90, 20)], [0]),
    unfold('half_open', 'A bend half open: 45 degrees on a larger radius.', [(0, 90, 20)], [0.5]),
    unfold('half_down', 'The same for a flange that bends down.', [(0, -90, 20)], [0.5]),
    unfold('half_wide', 'A bend of 135 degrees, half open.', [(0, 120, 22)], [0.5]),
    unfold('shut', 'The share 1: folded as it was made.', [(0, 90, 20)], [1]),
    unfold('one_of_two', 'Of two bends one is half open.', [(0, 90, 18), (1, 90, 18)], [0.5, 1]),
    unfold('hole_in_leg', 'A round hole in the leg, cut in the flat state, after folding back.', [(0, 90, 30)],
           holes=[(72, 20, R)]),
    unfold('hole_in_base', 'A round hole in the standing panel.', [(0, 90, 20)], holes=[(25, 20, 8)]),
    unfold('hole_at_bend', 'A round hole across the first line of the bend: a part of it winds round the bend.',
           [(0, 90, 20)], holes=[(56, 20, R)]),
    unfold('hole_in_bend', 'A round hole within the strip, on a large radius.', [(0, 90, 30)], holes=[(56, 20, 3)],
           r=8),
    unfold('hole_over_bend', 'A round hole wider than the strip, from panel to leg.', [(0, 90, 24)],
           holes=[(58, 20, 9)]),
    unfold('hole_bend_down', 'A round hole across a bend that goes down.', [(0, -90, 20)], holes=[(56, 20, R)]),
    unfold('two_holes', 'Holes across the bends of two flanges.', [(0, 90, 20), (1, 90, 20)],
           holes=[(56, 12, 4), (4, 28, 4)]),
    pattern('lines_one', 'Area, width and bend line of one flange.', [(0, 90, 20)]),
    pattern('lines_hole', 'A hole across the middle of the strip divides the bend line.', [(0, 90, 20)],
            holes=[(56, 20, R)]),
    pattern('lines_two', 'Two bends, up and down, with a hole across one of them.', [(0, 90, 18), (1, -60, 15)],
            holes=[(3, 20, 4)]),
]
