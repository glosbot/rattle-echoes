# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Rips: narrow gaps that open a box, a prism or a flat sheet, so that it can be unfolded."""
import math

from judge import Case
from occt import box, common, compound, cut, extrude, polygon
from ops.sheet_metal_help_two import Arm, case_of, named, rect, width


def add(a, b, s=1.0):
    return tuple(x + s * y for x, y in zip(a, b))


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def unit(a):
    return tuple(x / math.sqrt(dot(a, a)) for x in a)


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def inset(outline, t):
    """The inner border of a wall of thickness t: a convex polygon, counter-clockwise."""
    n, lines, found = len(outline), [], []
    for i in range(n):
        a, b = outline[i], outline[(i + 1) % n]
        way = unit((b[0] - a[0], b[1] - a[1]))
        left = (-way[1], way[0])
        lines.append((add(a, left, t), way))
    for i in range(n):
        (p, d), (q, e) = lines[i - 1], lines[i]
        s = ((q[0] - p[0]) * e[1] - (q[1] - p[1]) * e[0]) / (d[0] * e[1] - d[1] * e[0])
        found.append((p[0] + s * d[0], p[1] + s * d[1]))
    return found


# The solids: a tube (a prism of a ring, open at both ends) or a closed box of the same outline

def solid(g):
    outline, t, h = g['outline'], g['t'], g['height']
    outer = extrude(polygon([(x, y, 0) for x, y in outline]), h)
    low, high = (t, h - t) if g['closed'] else (-1, h + 1)
    inner = extrude(polygon([(x, y, low) for x, y in inset(outline, t)]), high - low)
    return cut(outer, inner)


def prism(corners, way):
    """A body with four corners and a way along."""
    return extrude(polygon(corners), way)


def scad_prism(corners, way):
    """A prism as a polyhedron: OpenSCAD's linear_extrude rounds corners to 0.000015 mm."""
    n = len(corners)
    points = [tuple(map(float, p)) for p in corners] + [tuple(map(float, add(p, way))) for p in corners]
    faces = [list(range(n)), list(range(2 * n - 1, n - 1, -1))]
    faces += [[i, i + n, (i + 1) % n + n, (i + 1) % n] for i in range(n)]
    normal = [sum(cross(corners[i], corners[(i + 1) % n])[k] for i in range(n)) for k in range(3)]
    if dot(normal, way) < 0:
        faces = [f[::-1] for f in faces]
    return 'polyhedron([%s], %s);' % (', '.join('[%r, %r, %r]' % p for p in points), faces)


def scad_solid(g):
    t, h = g['t'], g['height']
    low, high = (t, h - t) if g['closed'] else (-1, h + 1)
    ring = lambda points, z: [(x, y, z) for x, y in points]
    return 'difference() { %s %s }' % (scad_prism(ring(g['outline'], 0), (0, 0, h)),
                                       scad_prism(ring(inset(g['outline'], t), low), (0, 0, high - low)))


def with_tools(g, tools):
    return 'difference() {\n %s\n %s\n}' % (scad_solid(g), '\n '.join(scad_prism(c, w) for c, w in tools))


def c_shape(g, side, first, second, inward=None):
    """The section of a tube whose wall at `side` (from corner `side` to the next) is open between two points of its
    outer face, `first` nearer to the corner `side`: a second way to the same body, without a boolean."""
    outline, n = [tuple(map(float, q)) for q in g['outline']], len(g['outline'])
    inner = inset(outline, g['t'])
    normal = normal_of(g, side)[0]
    deep = inward or (-normal[0] * g['t'], -normal[1] * g['t'])
    back = lambda q: (q[0] + deep[0], q[1] + deep[1])
    outer = [outline[(side + 1 + i) % n] for i in range(n)]
    inside = [inner[(side - i) % n] for i in range(n)]
    found = [second] + outer + [first, back(first)] + inside + [back(second)]
    found = [q for i, q in enumerate(found) if math.dist(q, found[i - 1]) > 1e-9]

    def turns(a, q, b):
        return abs((q[0] - a[0]) * (b[1] - q[1]) - (q[1] - a[1]) * (b[0] - q[0])) > 1e-7
    return [q for i, q in enumerate(found) if turns(found[i - 1], q, found[(i + 1) % len(found)])]


def scad_section(g, points):
    return scad_prism([(x, y, 0) for x, y in points], (0, 0, g['height']))


def normal_of(g, face):
    """The outward normal and a corner of a face: a number is a side of the outline, 'top' and 'bottom' the lids."""
    if face == 'top':
        return (0, 0, 1), (0, 0, g['height'])
    if face == 'bottom':
        return (0, 0, -1), (0, 0, 0)
    a, b = g['outline'][int(face)], g['outline'][(int(face) + 1) % len(g['outline'])]
    way = unit((b[0] - a[0], b[1] - a[1], 0))
    return (way[1], -way[0], 0), (a[0], a[1], 0)


def edge_slit(g):
    """The slit beside the edge: the other wall, at depths from t to t + gap below the face that stays whole."""
    t, gap = g['t'], g['gap']
    p, q = tuple(map(float, g['edge'][:3])), tuple(map(float, g['edge'][3:]))
    one, other = normal_of(g, g['whole'])[0], normal_of(g, g['other'])[0]
    c = dot(one, other)

    def at(d1, d2):
        """The point at the depth d1 below the whole face and d2 below the other, beside p."""
        a = add(one, other, -c)
        b = add(other, one, -c)
        return tuple(x - (d1 * u + d2 * v) / (1 - c * c) for x, u, v in zip(p, a, b))
    way = unit(add(q, p, -1))
    corners = [at(t, -t), at(t, t), at(t + gap, t), at(t + gap, -t)]
    corners = [add(x, way, -dot(add(x, p, -1), way)) for x in corners]
    return corners, add(q, p, -1)


def edge_case(name, why, outline, edge, whole, other, gap=1.0, closed=0, height=20, t=2, **more):
    given = dict(outline=[list(map(float, p)) for p in outline], height=height, closed=closed, t=t, gap=gap,
                 edge=list(map(float, edge)), whole=whole, other=other)

    def formula(p):
        one, two = normal_of(given, whole)[0], normal_of(given, other)[0]
        sine = math.sqrt(1 - dot(one, two) ** 2)
        length = math.dist(given['edge'][:3], given['edge'][3:])
        return {'bodies': 1} if closed else {'volume': ring_volume(given) - t * gap / sine * length, 'bodies': 1}
    def scad():
        if closed:
            return with_tools(given, [edge_slit(given)])
        side = int(other)
        a, b = given['outline'][side], given['outline'][(side + 1) % len(given['outline'])]
        way = unit((b[0] - a[0], b[1] - a[1]))
        one, two = normal_of(given, whole)[0], normal_of(given, other)[0]
        sine = math.sqrt(1 - dot(one, two) ** 2)
        # does the edge lie at the first corner of the side or at its second one?
        at_first = math.dist(a, given['edge'][:2]) < 1e-9
        corner, sign = (a, 1) if at_first else (b, -1)
        near, far = [(corner[0] + sign * way[0] * d / sine, corner[1] + sign * way[1] * d / sine)
                     for d in (t, t + gap)]
        first, second = (near, far) if at_first else (far, near)
        # the sides of the slit run along the face that stays whole: from the outer to the inner face of the other one
        along_whole = (-one[1], one[0])
        step = t / (along_whole[0] * -two[0] + along_whole[1] * -two[1])
        return scad_section(given, c_shape(given, side, first, second, (along_whole[0] * step, along_whole[1] * step)))
    return Case(name, why, given, occt=lambda p: cut(solid(given), prism(*edge_slit(given))),
                scad=lambda: named(scad()), formula=formula, **more)


def area(points):
    return abs(sum(a[0] * b[1] - a[1] * b[0] for a, b in zip(points, points[1:] + points[:1]))) / 2


def ring_volume(g):
    whole, hollow = area([tuple(p) for p in g['outline']]), area(inset(g['outline'], g['t']))
    if g['closed']:
        return whole * g['height'] - hollow * (g['height'] - 2 * g['t'])
    return (whole - hollow) * g['height']


def inner_wall(g):
    """The part of one wall between the corners that the walls beside it keep."""
    t, h, face = g['t'], g['height'], g['face']
    inner = inset(g['outline'], t)
    if face in ('top', 'bottom'):
        z = h - t if face == 'top' else 0.0
        return [(x, y, z) for x, y in inner], (0, 0, t)
    i = int(face)
    normal = normal_of(g, face)[0]
    a, b = inner[i], inner[(i + 1) % len(inner)]
    low, high = (t, h - t) if g['closed'] else (0, h)
    return [(a[0], a[1], low), (b[0], b[1], low), (b[0] + normal[0] * t, b[1] + normal[1] * t, low),
            (a[0] + normal[0] * t, a[1] + normal[1] * t, low)], (0, 0, high - low)


def face_case(name, why, outline, face, closed=0, height=20, t=2):
    given = dict(outline=[list(map(float, p)) for p in outline], height=height, closed=closed, t=t, face=face)

    def tool():
        corners, way = inner_wall(given)
        if len(corners) == 4:
            return [(corners, way)]
        # an inner lid with more corners, cut into fans of four
        return [(corners[:1] + corners[i:i + 3], way) for i in range(1, len(corners) - 2, 2)]

    def formula(p):
        corners, way = inner_wall(given)
        if face in ('top', 'bottom'):
            removed = area([c[:2] for c in corners]) * t
        else:
            removed = math.dist(corners[0], corners[1]) * t * way[2]
        return {'volume': ring_volume(given) - removed, 'bodies': 1}

    def occt(p):
        return cut(solid(given), *[prism(c, w) for c, w in tool()])
    def scad():
        if closed:
            return with_tools(given, tool())
        corners = inner_wall(given)[0]
        inner, normal = inset(given['outline'], t), normal_of(given, face)[0]
        i = int(face)
        first, second = [(q[0] + normal[0] * t, q[1] + normal[1] * t) for q in (inner[i], inner[(i + 1) % len(inner)])]
        return scad_section(given, c_shape(given, i, first, second))
    return Case(name, why, given, occt=occt, scad=lambda: named(scad()), formula=formula)


def between_slit(g):
    """The band of the slit on the face, clipped to the face, through the wall. An end on a border goes on beyond."""
    t, gap = g['t'], g['gap']
    normal = normal_of(g, g['face'])[0]
    a, b = tuple(map(float, g['ends'][:3])), tuple(map(float, g['ends'][3:]))
    along = unit(add(b, a, -1))
    across = cross(normal, along)
    far = [100.0 if on else 0.0 for on in g['on_border']]
    a, b = add(a, along, -far[0]), add(b, along, far[1])
    band = [add(add(a, across, -gap / 2), normal, t), add(add(a, across, gap / 2), normal, t),
            add(add(a, across, gap / 2), normal, -t), add(add(a, across, -gap / 2), normal, -t)]
    return band, add(b, a, -1)


def face_slab(g):
    """The wall behind the whole outer face, as a prism of the face."""
    t, h, face = g['t'], g['height'], g['face']
    normal = normal_of(g, face)[0]
    if face in ('top', 'bottom'):
        z = h if face == 'top' else 0.0
        corners = [(x, y, z) for x, y in g['outline']]
    else:
        a, b = g['outline'][int(face)], g['outline'][(int(face) + 1) % len(g['outline'])]
        corners = [(a[0], a[1], 0), (b[0], b[1], 0), (b[0], b[1], h), (a[0], a[1], h)]
    return corners, tuple(-t * n for n in normal)


def between_case(name, why, outline, face, ends, on_border, gap=1.0, closed=0, height=20, t=2):
    given = dict(outline=[list(map(float, p)) for p in outline], height=height, closed=closed, t=t, gap=gap,
                 face=face, ends=list(map(float, ends)), on_border=list(on_border))

    def occt(p):
        return cut(solid(given), common(prism(*between_slit(given)), prism(*face_slab(given))))

    def scad():
        return 'difference() {\n %s\n intersection() { %s\n %s }\n}' % (
            scad_solid(given), scad_prism(*between_slit(given)), scad_prism(*face_slab(given)))
    return Case(name, why, given, occt=occt, scad=lambda: named(scad()))


# The flat pattern

def flat_slit(g):
    """Corners of the slit in the flat plate; an end on a border goes on far beyond it."""
    (ax, ay, bx, by), gap = map(float, g['ends']), g['gap']
    along = unit((bx - ax, by - ay))
    left = (-along[1], along[0])
    far = [50.0 if on else 0.0 for on in g['on_border']]
    a, b = add((ax, ay), along, -far[0]), add((bx, by), along, far[1])
    return [add(a, left, -gap / 2), add(b, left, -gap / 2), add(b, left, gap / 2), add(a, left, gap / 2)]


def flat_case(name, why, ends, on_border, gap=1.0, t=2):
    given = dict(t=t, gap=gap, ends=list(map(float, ends)), on_border=list(on_border), flange=0)
    plate = [(0, 0), (60, 0), (60, 40), (0, 40)]

    def occt(p):
        slit = common(polygon([(x, y, 0) for x, y in flat_slit(given)]), polygon([(x, y, 0) for x, y in plate]))
        return extrude(cut(polygon([(x, y, 0) for x, y in plate]), slit), t)

    def scad():
        ring = lambda points, z: [(x, y, z) for x, y in points]
        return 'difference() { %s %s }' % (scad_prism(ring(plate, 0), (0, 0, t)),
                                           scad_prism(ring(flat_slit(given), -1), (0, 0, t + 2)))
    return Case(name, why, given, occt=occt, scad=lambda: named(scad()))


def flange_slit(name, why, at, deep, gap=1.0, angle=90, state='folded', t=2, r=3):
    """A plate with a flange; a slit square to the edge from the far end of the flange, across the bend."""
    k, height = 0.44, 20
    given = dict(t=t, r=r, k=k, gap=gap, at=at, deep=deep, flange=[angle, height], state=state)

    def arms(g):
        back = (r + t) * math.tan(math.radians(angle) / 2)
        start, w = 60 - back, width(angle, r, t, k)
        end = start + w + height - back
        low, high = -at - gap / 2, -at + gap / 2
        stop = end - deep
        pieces = []
        for a, b in ((start, start + w), (start + w, end)):
            if a < stop < b:
                pieces.append(rect(-40, a, 0, stop))
                a = stop
            if a >= stop:
                pieces += [rect(-40, a, low, b), rect(high, a, 0, b)]
            else:
                pieces.append(rect(-40, a, 0, b))
        a = angle if state == 'folded' else 0
        base = [rect(-40, 0, 0, start)]
        if stop < start:
            base = [rect(-40, 0, 0, stop), rect(-40, stop, low, start), rect(high, stop, 0, start)]
        return [Arm(base, [], (0, 0, -90)), Arm(pieces, [(start, w, a, r)], (0, 0, -90))]
    return case_of(name, why, given, arms)


BOX = [(0, 0), (40, 0), (40, 30), (0, 30)]
HEX = [(20.0, 0.0), (10.0, 10 * math.sqrt(3)), (-10.0, 10 * math.sqrt(3)), (-20.0, 0.0),
       (-10.0, -10 * math.sqrt(3)), (10.0, -10 * math.sqrt(3))]
TRIANGLE = [(0.0, 0.0), (30.0, 0.0), (15.0, 15 * math.sqrt(3))]

CASES = [
    edge_case('box_edge', 'A closed box opened along an upright edge; the side at x = 40 stays whole.', BOX,
              (40, 30, 0, 40, 30, 20), 1, 2, closed=1),
    edge_case('box_edge_other', 'The same edge, the other wall whole.', BOX, (40, 30, 0, 40, 30, 20), 2, 1, closed=1),
    edge_case('box_edge_top', 'An edge of the lid, the lid stays whole.', BOX, (0, 0, 20, 40, 0, 20), 'top', 0,
              closed=1),
    edge_case('tube_edge', 'A square tube opened along its whole length.', BOX, (0, 0, 0, 0, 0, 20), 3, 0, gap=0.5),
    edge_case('hexagon', 'A corner of 120 degrees.', HEX, (20, 0, 0, 20, 0, 20), 5, 0),
    edge_case('hexagon_other', 'The other wall of 120 degrees whole, with a wide gap.', HEX, (20, 0, 0, 20, 0, 20), 0,
              5, gap=3),
    edge_case('triangle', 'A sharp corner of 60 degrees.', TRIANGLE, (30, 0, 0, 30, 0, 20), 0, 1),
    face_case('face_top', 'The lid of a box removed, the walls keep their corners.', BOX, 'top', closed=1),
    face_case('face_side', 'A side of a closed box removed.', BOX, 1, closed=1),
    face_case('face_tube', 'A side of a tube: a C is left.', BOX, 0),
    face_case('face_hexagon', 'A side of a hexagon.', HEX, 2),
    between_case('across', 'From one end of a tube to the other.', BOX, 0, (20, 0, 0, 20, 0, 20), (1, 1)),
    between_case('around', 'Along the middle of a box side, into its corners.', BOX, 0, (0, 0, 10, 40, 0, 10), (1, 1),
                 closed=1),
    between_case('inside', 'A slit within a face, aslant.', BOX, 0, (10, 0, 5, 30, 0, 14), (0, 0), gap=2),
    between_case('to_border', 'Aslant from inside to one border.', BOX, 0, (12, 0, 8, 28, 0, 20), (0, 1), gap=2),
    between_case('aslant', 'Aslant across the wall from border to border.', BOX, 0, (12, 0, 0, 24, 0, 20), (1, 1),
                 gap=2),
    between_case('lid', 'A slit in the lid of a closed box.', BOX, 'top', (10, 15, 20, 30, 15, 20), (0, 0), closed=1),
    flat_case('flat_in', 'A slit from the border into the flat plate.', (30, 0, 30, 25), (1, 0)),
    flat_case('flat_aslant', 'Aslant from a border.', (10, 0, 35, 30), (1, 0), gap=2),
    flat_case('flat_within', 'A slit that reaches no border.', (15, 10, 45, 30), (0, 0), gap=3),
    flange_slit('flange_flat', 'A slit along the flange and across the bend, seen flat.', 20, 15, state='flat'),
    flange_slit('flange_bent', 'The same folded: the slit goes round the bend.', 20, 18),
]
