# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The geometry by hand for `ops/bevels_knots.py`: its curves, the heights and insets of its tools, the flat tools at
the corners and the formulas."""
import math

from ops.bevels_help import ARC, BEZIER, ELLIPSE, LINE, span

M = 0.13        # by this much of a size the tools go beyond the two contacts
OVER = 4.0      # how far a tool goes on straight beyond a corner
AWAY = 3.0      # how far behind the edge a tool ends where it does not go on


# ---- the curves by hand, by a parameter from 0 to 1 ----

def curve(row, u):
    """The point, the first and the second derivative of a piece."""
    kind, n = row[1], row[2:]
    if kind == LINE:
        dx, dy = n[2] - n[0], n[3] - n[1]
        return (n[0] + dx * u, n[1] + dy * u), (dx, dy), (0.0, 0.0)
    if kind == BEZIER:
        p = [n[i:i + 2] for i in range(0, 8, 2)]
        v = 1 - u
        return tuple(tuple(sum(w * p[j][k] for j, w in enumerate(weights)) for k in (0, 1)) for weights in
                     ((v ** 3, 3 * v * v * u, 3 * v * u * u, u ** 3),
                      (-3 * v * v, 3 * v * v - 6 * v * u, 6 * v * u - 3 * u * u, 3 * u * u),
                      (6 * v, -12 * v + 6 * u, 6 * v - 12 * u, 6 * u)))
    a, b = span(row)
    t, w = a + (b - a) * u, b - a
    major, minor = (n[2], n[2]) if kind == ARC else (n[2], n[3])
    c, s = math.cos(t), math.sin(t)
    return ((n[0] + major * c, n[1] + minor * s), (-major * s * w, minor * c * w), (-major * c * w * w, -minor * s * w * w))


def moved_in(row, u, s):
    """The point of the piece moved by `s` to the left, into the shape, and how fast it moves."""
    p, d, dd = curve(row, u)
    speed = math.hypot(*d)
    bend = (d[0] * dd[1] - d[1] * dd[0]) / speed ** 3
    return ((p[0] - s * d[1] / speed, p[1] + s * d[0] / speed),
            (d[0] * (1 - s * bend), d[1] * (1 - s * bend)))


def smooth(row, other, end=1.0):
    """Whether `other` goes on from `row` (end 1), or `row` from `other` (end 0), without a corner."""
    (p, g, _), (q, h, _) = curve(row, end), curve(other, 1 - end)
    return (math.hypot(p[0] - q[0], p[1] - q[1]) < 1e-6 and
            abs(math.atan2(g[0] * h[1] - g[1] * h[0], g[0] * h[0] + g[1] * h[1])) < 1e-4)


def overs(row, rows):
    """How far the tool goes on straight before and after a piece: nowhere where the outline goes on smoothly."""
    return tuple(0.0 if any(other is not row and smooth(row, other, end) for other in rows) else OVER
                 for end in (0.0, 1.0))


def far_points(row, rows, side):
    """The corners that close the cross-section of a tool behind its curve, the same at both heights; `side` is 'out' of
    the shape or 'in' it. From the end of the curve to its start."""
    if overs(row, rows) == (0.0, 0.0):
        n = 1 if row[1] == LINE else 24
        way = -AWAY if side == 'out' else AWAY
        return [moved_in(row, 1 - i / n, way)[0] for i in range(n + 1)]
    up = 40.0 if (row[1] == LINE) == (side == 'in') else -40.0
    ends = [40.0, -40.0] if row[1] == LINE else [-40.0, 40.0]
    if row[1] == LINE or side == 'in':
        return [(x, up) for x in ends]
    # Around the straight ends, which lean under the curve where the corner is obtuse
    low = min(curve(row, u)[0][1] - OVER for u in (0, 1))
    return [(-40.0, low), (-40.0, 40.0), (40.0, 40.0), (40.0, low)]


# ---- the levels of the tools ----

def rim(a, b, height, bottom=False):
    """Two (height, inset) for the rim of a prism: a on the level face, b down the wall."""
    low, high = (height - b * (1 + M), -a * M), (height + b * M, a * (1 + M))
    return [(height - high[0], high[1]), (height - low[0], low[1])] if bottom else [low, high]


def pocket(a, b, height):
    """The rim of a pocket: the hole grows outward, so the inset is the other way round."""
    return [(height - b * (1 + M), a * M), (height + b * M, -a * (1 + M))]


def foot(a, b):
    """The foot of a block: a on the plate, b up the wall."""
    return [(-b * M, -a * (1 + M)), (b * (1 + M), a * M)]


# ---- corners: the upright edges and the tips of a piece of an ellipse ----

def bisect(rises, low=0.0, high=0.5):
    for _ in range(80):
        middle = (low + high) / 2
        low, high = (middle, high) if rises(middle) else (low, middle)
    return (low + high) / 2


def corner_places(p):
    """At the right corner of a piece and a line, for one distance on all edges: the corner, the places on the ellipse and
    on the line that lie at this distance from it, and where the two bevels of the top meet on the top face."""
    row, d = p.pieces[0], p.vertical
    corner = curve(row, 0)[0]
    u = bisect(lambda u: math.hypot(curve(row, u)[0][0] - corner[0], curve(row, u)[0][1] - corner[1]) < d)
    on_line = (corner[0] - d, corner[1])
    low = corner[1] + d
    q, g = moved_in(row, 0, d)
    if q[1] > low:          # beyond the end, on the straight part
        top = (q[0] - (q[1] - low) * g[0] / g[1], low)
    else:
        top = moved_in(row, bisect(lambda u: moved_in(row, u, d)[0][1] < low), d)[0]
    return corner, curve(row, u)[0], on_line, top


def corner_tools(p):
    """The polygons to be cut at both corners: the upright bevel, and with Tip the flat tip at the top and the bottom.
    Each is (points, the way it goes on)."""
    corner, e, l, top = corner_places(p)
    height, d = p.height, p.vertical
    found = []
    for mirror in (1, -1):
        # The upright bevel, a plane through e and l
        way = [e[0] - l[0], e[1] - l[1]]
        length = math.hypot(*way)
        way = [w / length for w in way]
        out = [way[1], -way[0]]
        if out[0] * (corner[0] - l[0]) + out[1] * (corner[1] - l[1]) < 0:
            out = [-out[0], -out[1]]
        a = [l[0] - way[0], l[1] - way[1]]
        b = [e[0] + way[0], e[1] + way[1]]
        quad = [a, b, [b[0] + 3 * out[0], b[1] + 3 * out[1]], [a[0] + 3 * out[0], a[1] + 3 * out[1]]]
        found.append(([(mirror * x, y, -1.0) for x, y in quad], (0, 0, height + 2)))
        if p.corner != 'tip':
            continue
        for flip in (False, True):
            def at(q, z):
                return (mirror * q[0], q[1], height - z if flip else z)
            three = [at(top, height), at(e, height - d), at(l, height - d)]
            u, v = ([three[i][k] - three[0][k] for k in range(3)] for i in (1, 2))
            n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
            n = [x / math.sqrt(sum(y * y for y in n)) for x in n]
            tip = at(corner, height)
            if sum(n[k] * (tip[k] - three[0][k]) for k in range(3)) < 0:
                n = [-x for x in n]
            middle = [sum(q[k] for q in three) / 3 for k in range(3)]
            first = [three[0][k] - middle[k] for k in range(3)]
            size = math.sqrt(sum(x * x for x in first))
            first = [x / size for x in first]
            second = [n[1] * first[2] - n[2] * first[1], n[2] * first[0] - n[0] * first[2],
                      n[0] * first[1] - n[1] * first[0]]
            square = [[middle[k] + 3 * (i * first[k] + j * second[k]) for k in range(3)]
                      for i, j in ((1, 0), (0, 1), (-1, 0), (0, -1))]
            found.append((square, [3 * x for x in n]))
    return found


# ---- the formulas ----

def integral(f, a, b, n=200):
    h = (b - a) / n
    return sum(w * f(a + h * (i + k / 2)) for i in range(n) for k, w in ((0, 1), (1, 4), (2, 1))) * h / 6


def left_over(row, inset, lift):
    """The area of a symmetric piece and a line when the curve moves in by `inset` and the line by `lift`."""
    low = curve(row, 0)[0][1] + lift
    q, g = moved_in(row, 0, inset)
    straight, start = 0.0, 0.0
    if q[1] > low:
        straight = -(q[1] - low) ** 2 * g[0] / g[1] / 2
    else:
        start = bisect(lambda u: moved_in(row, u, inset)[0][1] < low)

    def part(u):
        q, g = moved_in(row, u, inset)
        return (q[1] - low) * -g[0]
    return 2 * (integral(part, start, 0.5) + straight)


def top_rim(p):
    """The volume of a piece and a line with bevels on the top rim: layer by layer down from the top."""
    row = p.pieces[0]
    (a, b), (c, d) = p.sizes
    full = left_over(row, 0, 0)

    def gone(h):
        return full - left_over(row, a * max(0.0, 1 - h / b), c * max(0.0, 1 - h / d) if d else 0.0)
    cuts = sorted({0.0, b, d})
    taken = sum(integral(gone, x, y, 40) for x, y in zip(cuts, cuts[1:]))
    return {'volume': full * p.height - taken, 'bodies': 1}


def around(p):
    """A pocket or a foot: what the bevel of d takes from the pocket's plate, or adds at the foot (see knots.rs)."""
    row, d = p.pieces[0], p.sizes[0][0]
    corner, g = curve(row, 0)[:2]
    length = integral(lambda u: math.hypot(*curve(row, u)[1]), 0, 1) + 2 * corner[0]
    inside = math.atan2(g[1], -g[0])
    extra = length * d * d / 2 + (inside + 2 / math.tan(inside / 2)) * d ** 3 / 3
    area = left_over(row, 0, 0)
    x, y = 2 * abs(p.plate[0][2]), 2 * abs(p.plate[0][3])
    if p.body == 'pocket':
        return {'volume': (x * y - area) * p.height - extra, 'bodies': 1}
    return {'volume': x * y * p.low + area * p.height + extra, 'bodies': 1}


def half_end(p):
    """One end of a slot alone: half an ellipse, by Pappus with its turn of half a circle."""
    d = p.sizes[1][0]
    length = integral(lambda u: math.hypot(*curve(p.pieces[1], u)[1]), 0, 1)
    n = p.pieces[1]
    plain = 20 * 2 * n[5] + math.pi * n[4] * n[5]
    return {'volume': plain * p.height - d * d / 2 * (length - d * math.pi / 3), 'bodies': 1}


def slot_sizes(p):
    """Lines of one size and ends of another on a slot."""
    n = p.pieces[1]
    line, end = p.sizes[0][0], p.sizes[1][0]
    around_ = 2 * integral(lambda u: math.hypot(*curve(n, u)[1]), 0, 1)
    plain = 20 * 2 * n[5] + math.pi * n[4] * n[5]
    return {'volume': plain * p.height - 40 * line * line / 2 - end * end / 2 * (around_ - end * 2 * math.pi / 3),
            'bodies': 1}
