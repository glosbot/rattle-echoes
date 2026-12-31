# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Bent strips for the judges, built from their numbers alone: prisms of flat pieces and of ring sectors.

A section lies in a plane: x leads outwards from where the first bend begins, y up through the sheet (0 is the underside,
t the upper side). A `Place` puts it into space and extrudes it along the bend line. Angles are in degrees.
Use: `from ops.sheet_metal_help import ...`.

    walk(t, legs, start=(0, 0), heading=0)   pieces of a chain of [angle, inner radius, length] legs; angle > 0 bends up
    strip(t, base, legs)                     the same with a flat piece of length `base` before the first bend
    lowest(t, pieces)                        the lowest y of the far end of the last flat piece
    lean_to(t, legs_of, gap)                 bisects the lean angle at which the end of `legs_of(lean)` is `gap` above t
    Place(origin, u, v, w)                   section x along v, y along w, extrusion along u
    edge_place(start, end, back)             the place for an edge of the flat plate, the sheet to the left of start->end
    occ(t, pieces, place, u0, u1, lean)      an OpenCascade shape; lean = [at the start, at the end of the edge] in degrees
    scad(t, pieces, place, u0, u1, lean)     the same as OpenSCAD statements; SCAD_LIB has to stand before them
    fuse(shapes)                             one shape, with neighbouring faces of one surface made one
"""
import math

# In OpenSCAD no two pieces only touch: a last digit that comes out differently would leave a gap or a skin between them.
# The overlaps lie inside of the body, or are too small to be seen in its sizes. OpenSCAD's plane has steps of 1.5e-5 mm.
EPS = 2e-4          # a piece reaches this far back into the one before
SIDE = 1e-4         # and this far into what lies beside it, or into a layer that lies on it


def add(*v):
    return tuple(map(sum, zip(*v)))


def mul(v, k):
    return tuple(x * k for x in v)


def unit(v):
    return mul(v, 1 / math.hypot(*v))


def turn(v, a):
    c, s = math.cos(math.radians(a)), math.sin(math.radians(a))
    return (c * v[0] - s * v[1], s * v[0] + c * v[1])


def walk(t, legs, start=(0.0, 0.0), heading=0.0):
    """Pieces: ('bend', centre, r_in, r_out, from, by) with polar angles, and ('flat', corner, way, up, length)."""
    p, d = tuple(start), turn((1.0, 0.0), heading)
    pieces = []
    for angle, radius, length in legs:
        n = turn(d, 90)
        if angle:
            # The centre lies on the side to which the sheet turns; p is on the underside
            centre = add(p, mul(n, radius + t)) if angle > 0 else add(p, mul(n, -radius))
            arm = add(p, mul(centre, -1))
            first = math.degrees(math.atan2(arm[1], arm[0])) if math.hypot(*arm) > 0 else math.degrees(
                math.atan2(n[1], n[0]))     # a sharp fold down turns around the underside itself
            pieces.append(('bend', centre, radius, radius + t, first, angle))
            p = add(centre, turn(arm, angle))
            d = turn(d, angle)
            n = turn(d, 90)
        if length > 0:
            pieces.append(('flat', p, d, n, length))
            p = add(p, mul(d, length))
    return pieces


def strip(t, base, legs):
    return [('flat', (-base, 0.0), (1.0, 0.0), (0.0, 1.0), base)] + walk(t, legs)


def lowest(t, pieces):
    _, p, d, n, length = [q for q in pieces if q[0] == 'flat'][-1]
    end = add(p, mul(d, length))
    return min(end[1], add(end, mul(n, t))[1])


def lean_to(t, legs_of, gap):
    """The angle between 0 and 90 at which the end comes down to `gap` above the sheet."""
    low, high = 0.0, 90.0
    height = lambda a: lowest(t, walk(t, legs_of(a))) - t
    assert height(low) > gap >= height(high), 'the leg cannot end at this gap'
    for _ in range(100):
        middle = (low + high) / 2
        low, high = (middle, high) if height(middle) > gap else (low, middle)
    return high


class Place:
    def __init__(self, origin, u, v, w):
        self.origin, self.u, self.v, self.w = tuple(map(float, origin)), unit(u), unit(v), unit(w)

    def at(self, u, x, y):
        return add(self.origin, mul(self.u, u), mul(self.v, x), mul(self.w, y))


def edge_place(start, end, back=0.0):
    """u from the end of the edge towards its start, v outwards, the section begins `back` before the edge."""
    u = unit((start[0] - end[0], start[1] - end[1]))
    v = (-u[1], u[0])
    return Place((end[0] - v[0] * back, end[1] - v[1] * back, 0.0), (*u, 0.0), (*v, 0.0), (0.0, 0.0, 1.0))


def flat_corners(t, piece, u0, u1, lean, back=0.0):
    """The eight corners of a flat piece: the four on its underside as it goes round, then those above them."""
    _, p, d, n, length = piece
    start, far = add(p, mul(d, -back)), add(p, mul(d, length))
    low, high = math.tan(math.radians(lean[1])), math.tan(math.radians(lean[0]))
    foot = [(u0 - low * back, start), (u1 + high * back, start), (u1 - high * length, far), (u0 + low * length, far)]
    return [(u, q) for u, q in foot] + [(u, add(q, mul(n, t))) for u, q in foot]


SIDES = [(0, 1, 2, 3), (4, 7, 6, 5), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0)]


def occ(t, pieces, place, u0, u1, lean=(0.0, 0.0), leaning=None):
    """One shape for all pieces. `leaning` says which flat piece leans: the last one when not given."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
    from OCP.BRepPrimAPI import BRepPrimAPI_MakePrism
    from OCP.GC import GC_MakeArcOfCircle
    from OCP.gp import gp_Pnt, gp_Vec
    flats = [i for i, q in enumerate(pieces) if q[0] == 'flat']
    leaning = flats[-1] if leaning is None and flats else leaning
    shapes = []
    for i, q in enumerate(pieces):
        if q[0] == 'flat':
            own = lean if i == leaning else (0.0, 0.0)
            corners = [place.at(u, *xy) for u, xy in flat_corners(t, q, u0, u1, own, 0.0)]
            shapes.append(hexa(corners))
            continue
        _, centre, r_in, r_out, first, by = q
        dot = lambda r, a: gp_Pnt(*place.at(u0, centre[0] + r * math.cos(math.radians(a)),
                                            centre[1] + r * math.sin(math.radians(a))))
        arc = lambda r, a, b: BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(dot(r, a), dot(r, (a + b) / 2),
                                                                         dot(r, b)).Value()).Edge()
        line = lambda a, b: BRepBuilderAPI_MakeEdge(a, b).Edge()
        last = first + by
        wire = BRepBuilderAPI_MakeWire()
        wire.Add(arc(r_out, first, last))
        if r_in > 0:
            wire.Add(line(dot(r_out, last), dot(r_in, last)))
            wire.Add(arc(r_in, last, first))
            wire.Add(line(dot(r_in, first), dot(r_out, first)))
        else:
            wire.Add(line(dot(r_out, last), dot(0, 0)))
            wire.Add(line(dot(0, 0), dot(r_out, first)))
        face = BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()
        shapes.append(BRepPrimAPI_MakePrism(face, gp_Vec(*mul(place.u, u1 - u0))).Shape())
    return fuse(shapes)


def fuse(shapes):
    from OCP.BRepAlgoAPI import BRepAlgoAPI_Fuse
    from OCP.ShapeUpgrade import ShapeUpgrade_UnifySameDomain
    from OCP.TopTools import TopTools_ListOfShape
    whole = shapes[0]
    if len(shapes) > 1:
        maker = BRepAlgoAPI_Fuse()
        first, others = TopTools_ListOfShape(), TopTools_ListOfShape()
        first.Append(whole)
        for s in shapes[1:]:
            others.Append(s)
        maker.SetArguments(first)
        maker.SetTools(others)
        maker.SetFuzzyValue(1e-7)
        maker.Build()
        assert maker.IsDone(), 'fuse'
        whole = maker.Shape()
    unify = ShapeUpgrade_UnifySameDomain(whole, True, True, False)
    unify.Build()
    return unify.Shape()


# A whole number of facets for every bend, which doubles with $fn; the points of a bend without a radius are all one.
# `under` and `upper` run beside each other with the same number of points. A solid of triangles: OpenSCAD's own polygons
# have steps of 1.5e-5 mm, and a side with four corners is not flat any more on its grid of 1e-6 mm
SCAD_LIB = '''
function bow(c, r, a0, by) = let(n = max(1, ceil(abs(by) * 48 / 360 - 1e-9)) * $fn / 48)
    [for (i = [0 : n]) r > 0 ? c + r * [cos(a0 + by * i / n), sin(a0 + by * i / n)] : c];
// a point that is not quite the one before becomes that one, and where this happens on both sides both go
function calm(row) = [for (i = 0, q = row[0]; i < len(row); i = i + 1, q = i < len(row) && norm(row[i] - q) > 1e-6 ? row[i] : q) q];
module chain(m, w, one, other) {
    a = calm(one); b = calm(other);
    kept = [for (i = [0 : len(a) - 1]) if (i == 0 || a[i] != a[i - 1] || b[i] != b[i - 1]) i];
    under = [for (i = kept) a[i]]; upper = [for (i = kept) b[i]];
    n = len(kept);
    p = concat([for (q = under) [q[0], q[1], 0]], [for (q = upper) [q[0], q[1], 0]],
               [for (q = under) [q[0], q[1], w]], [for (q = upper) [q[0], q[1], w]]);
    quads = concat([for (i = [0 : n - 2]) each [[i, n + i, n + i + 1, i + 1], [2 * n + i, 2 * n + i + 1, 3 * n + i + 1, 3 * n + i],
                                                [i, i + 1, 2 * n + i + 1, 2 * n + i], [n + i, 3 * n + i, 3 * n + i + 1, n + i + 1]]],
                   [[0, 2 * n, 3 * n, n], [n - 1, 2 * n - 1, 4 * n - 1, 3 * n - 1]]);
    multmatrix(m) polyhedron(p, [for (q = quads) each [for (f = [[q[0], q[2], q[1]], [q[0], q[3], q[2]]])
        if (p[f[0]] != p[f[1]] && p[f[1]] != p[f[2]] && p[f[2]] != p[f[0]]) f]]);
}
'''


def numbers(v, digits=None):
    one = lambda x: repr((float(x) if digits is None else round(float(x), digits)) + 0.0)
    return '[%s]' % ', '.join(numbers(x, digits) if isinstance(x, (list, tuple)) else one(x) for x in v)


def layers(t, piece, others):
    """How far a flat piece reaches over its underside and its upper side: into a layer that it lies on."""
    _, p, d, n, length = piece
    over = [0.0, 0.0]
    for _, q, e, m, far in others:
        if abs(d[0] * e[1] - d[1] * e[0]) > 1e-9:
            continue
        ends = sorted(sum((q[k] + e[k] * s - p[k]) * d[k] for k in (0, 1)) for s in (0.0, far))
        if ends[0] > 1e-9 or ends[1] < length - 1e-9:
            continue
        levels = sorted(sum((q[k] + m[k] * s - p[k]) * n[k] for k in (0, 1)) for s in (0.0, t))
        over = [SIDE if abs(levels[1]) < 1e-9 else over[0], SIDE if abs(levels[0] - t) < 1e-9 else over[1]]
    return over


def chain(t, pieces, place, u0, u1):
    """Rings and flats that follow each other as one polygon. It begins with a straight bit within what lies before it."""
    under, upper = [], []

    def ends(p, n):
        under.append(numbers([p]))
        upper.append(numbers([add(p, mul(n, t))]))
    for i, q in enumerate(pieces):
        if q[0] == 'flat':
            _, p, d, n, length = q
            if i == 0:
                ends(add(p, mul(d, -EPS)), n)
            ends(add(p, mul(d, length)), n)
            continue
        _, c, r_in, r_out, first, by = q
        radii = (r_out, r_in) if by > 0 else (r_in, r_out)
        if i == 0:
            way = turn((1.0, 0.0), first + (90 if by > 0 else -90))
            for side, r in zip((under, upper), radii):
                side.append(numbers([add(c, mul(turn((1.0, 0.0), first), r), mul(way, -EPS))]))
        for side, r in zip((under, upper), radii):
            side.append('bow(%s, %r, %r, %r)' % (numbers(c), float(r), float(first), float(by)))
    base = place.at(u0, 0, 0)
    matrix = [[place.v[k], place.w[k], place.u[k], base[k]] for k in range(3)]
    return 'chain(%s, %r, concat(%s), concat(%s));' % (numbers(matrix), float(u1 - u0), ', '.join(under), ', '.join(upper))


def scad(t, pieces, place, u0, u1, lean=(0.0, 0.0), leaning=None):
    """One polygon as far as it goes. What leans, or lies on another layer, is a solid of its own that reaches into it."""
    flats = [i for i, q in enumerate(pieces) if q[0] == 'flat']
    leaning = flats[-1] if leaning is None and flats else leaning
    plate = ('flat', (-1e4, 0.0), (1.0, 0.0), (0.0, 1.0), 1e4)
    out, row = [], []
    for i, q in enumerate(pieces):
        under = over = low = high = 0.0
        if q[0] == 'flat':
            under, over = layers(t, q, [plate] + [pieces[k] for k in flats if k < i])
            low, high = [math.tan(math.radians(a)) if i == leaning else 0.0 for a in (lean[1], lean[0])]
        if not (under or over or low or high):
            row.append(q)
            continue
        if row:
            out.append(chain(t, row, place, u0, u1))
            row = []
        _, p, d, n, length = q
        # a tongue as wide as the ring
        outline = [(u0, 0.0), (u0, -EPS), (u1, -EPS), (u1, 0.0), (u1 - high * length, length), (u0 + low * length, length)]
        points = [place.at(u, *add(p, mul(d, v), mul(n, -under))) for u, v in outline]
        up = mul(n, t + under + over)
        out.append(prism_scad(points, add(mul(place.v, up[0]), mul(place.w, up[1]))))
    if row:
        out.append(chain(t, row, place, u0, u1))
    return '\n'.join(out)


def hexa(corners):
    """A solid with six flat sides from eight points, the first four round one side and the others opposite them."""
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon, BRepBuilderAPI_MakeSolid,
                                    BRepBuilderAPI_Sewing)
    from OCP.BRepLib import BRepLib
    from OCP.TopoDS import TopoDS
    from OCP.gp import gp_Pnt
    sewing = BRepBuilderAPI_Sewing(1e-7)
    for side in SIDES:
        around = BRepBuilderAPI_MakePolygon()
        for k in side:
            around.Add(gp_Pnt(*corners[k]))
        around.Close()
        sewing.Add(BRepBuilderAPI_MakeFace(around.Wire(), True).Face())
    sewing.Perform()
    solid = BRepBuilderAPI_MakeSolid(TopoDS.Shell_s(sewing.SewedShape())).Solid()
    BRepLib.OrientClosedSolid_s(solid)
    return solid


def prism_occ(points, by):
    """A flat polygon in space, extruded by the vector `by`."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon
    from OCP.BRepLib import BRepLib
    from OCP.BRepPrimAPI import BRepPrimAPI_MakePrism
    from OCP.TopoDS import TopoDS
    from OCP.gp import gp_Pnt, gp_Vec
    around = BRepBuilderAPI_MakePolygon()
    for q in points:
        around.Add(gp_Pnt(*q))
    around.Close()
    solid = TopoDS.Solid_s(BRepPrimAPI_MakePrism(BRepBuilderAPI_MakeFace(around.Wire(), True).Face(),
                                                 gp_Vec(*by)).Shape())
    BRepLib.OrientClosedSolid_s(solid)
    return solid


def ears(points):
    """Triangles of a polygon in the plane that runs counter-clockwise, as numbers of its corners."""
    left = lambda a, b, c: (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    rest, found = list(range(len(points))), []
    while len(rest) > 3:
        best = None
        for i in range(len(rest)):
            a, b, c = rest[i - 1], rest[i], rest[(i + 1) % len(rest)]
            p, q, r = points[a], points[b], points[c]
            size = left(p, q, r)
            if size > 0 and not any(min(left(p, q, x), left(q, r, x), left(r, p, x)) >= -1e-12
                                    for x in (points[k] for k in rest if k not in (a, b, c))):
                best = max(best or (0, 0), (size / max(math.dist(p, r), 1e-9), i))
        assert best, 'the polygon crosses itself'
        i = best[1]
        found.append((rest[i - 1], rest[i], rest[(i + 1) % len(rest)]))
        del rest[i]
    return found + [tuple(rest)]


def prism_scad(points, by):
    """The same as a polyhedron of triangles; the faces turn so that the volume comes out positive."""
    n = len(points)
    normal = [0.0, 0.0, 0.0]
    for a, b in zip(points, points[1:] + points[:1]):
        for k in range(3):
            i, j = (k + 1) % 3, (k + 2) % 3
            normal[k] += (a[i] - b[i]) * (a[j] + b[j])
    if sum(x * y for x, y in zip(normal, by)) < 0:
        points, normal = points[::-1], [-x for x in normal]
    k = max(range(3), key=lambda i: abs(normal[i]))
    i, j = ((k + 1) % 3, (k + 2) % 3) if normal[k] > 0 else ((k + 2) % 3, (k + 1) % 3)
    lid = ears([(q[i], q[j]) for q in points])
    # OpenSCAD wants the points of a face clockwise seen from outside
    faces = [list(f) for f in lid] + [[n + c, n + b, n + a] for a, b, c in lid]
    for a in range(n):
        b = (a + 1) % n
        faces += [[a, n + a, n + b], [a, n + b, b]]
    return 'polyhedron(%s, %s);' % (numbers(points + [add(q, by) for q in points]), faces)
