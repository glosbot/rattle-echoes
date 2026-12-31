# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""What the cases of the bevels along curves and of different sizes share: the curves by hand, the exact bevels of
OpenCascade and the polyhedra of OpenSCAD."""
import math

from occt import Refused, cut, done, extrude, join, moved, parts, turned

try:
    from OCP.BRep import BRep_Tool
    from OCP.BRepAdaptor import BRepAdaptor_Curve
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
    from OCP.BRepBuilderAPI import BRepBuilderAPI_NurbsConvert
    from OCP.BRepClass3d import BRepClass3d_SolidClassifier
    from OCP.BRepExtrema import BRepExtrema_DistShapeShape
    from OCP.BRepFilletAPI import BRepFilletAPI_MakeChamfer
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeVertex
    from OCP.Geom import Geom_BezierCurve, Geom_BSplineCurve, Geom_BSplineSurface
    from OCP.TopLoc import TopLoc_Location
    from OCP.GeomAbs import GeomAbs_Plane
    from OCP.BRepAdaptor import BRepAdaptor_Surface
    from OCP.TColgp import TColgp_Array1OfPnt
    from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
    from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE
    from OCP.TopExp import TopExp
    from OCP.TopoDS import TopoDS
    from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Elips, gp_Pnt
except ImportError:
    pass    # judge.py says so; OpenSCAD can judge alone

# A piece of an outline: [border, kind, numbers...]; the material is on the left as it is walked.
#   1  a line    x0 y0 x1 y1
#   2  an arc    cx cy radius from to (degrees; clockwise when `to` is smaller)
#   3  ellipse   cx cy major minor from to (degrees of its parameter)
#   4  Bezier    x0 y0 x1 y1 x2 y2 x3 y3
#   5  closed uniform cubic spline: its points; the parameter runs from 0 to their number
LINE, ARC, ELLIPSE, BEZIER, SPLINE = 1, 2, 3, 4, 5


# ---- the curves, by hand, for the formulas and OpenSCAD ----

def span(row):
    """The first and the last parameter of a piece."""
    kind, n = row[1], row[2:]
    if kind == ARC:
        return math.radians(n[3]), math.radians(n[4])
    if kind == ELLIPSE:
        return math.radians(n[4]), math.radians(n[5])
    if kind == SPLINE:
        return 0.0, len(n) / 2
    return 0.0, 1.0


def place(row, t):
    """Where a piece is and which way it goes, by its parameter."""
    kind, n = row[1], row[2:]
    way = 1.0 if span(row)[1] > span(row)[0] else -1.0
    if kind == LINE:
        x0, y0, x1, y1 = n
        return (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t), (x1 - x0, y1 - y0)
    if kind in (ARC, ELLIPSE):
        cx, cy = n[0], n[1]
        a, b = (n[2], n[2]) if kind == ARC else (n[2], n[3])
        return ((cx + a * math.cos(t), cy + b * math.sin(t)),
                (-a * math.sin(t) * way, b * math.cos(t) * way))
    if kind == BEZIER:
        p = [n[i:i + 2] for i in range(0, 8, 2)]
        u = 1 - t
        at = tuple(u ** 3 * p[0][k] + 3 * u * u * t * p[1][k] + 3 * u * t * t * p[2][k] + t ** 3 * p[3][k]
                   for k in (0, 1))
        go = tuple(3 * u * u * (p[1][k] - p[0][k]) + 6 * u * t * (p[2][k] - p[1][k]) +
                   3 * t * t * (p[3][k] - p[2][k]) for k in (0, 1))
        return at, go
    p = [n[i:i + 2] for i in range(0, len(n), 2)]
    i = min(max(int(math.floor(t)), 0), len(p) - 1)
    u = t - i
    q = [p[(i + j) % len(p)] for j in range(4)]
    w = ((1 - u) ** 3, 3 * u ** 3 - 6 * u * u + 4, -3 * u ** 3 + 3 * u * u + 3 * u + 1, u ** 3)
    d = (-3 * (1 - u) ** 2, 9 * u * u - 12 * u, -9 * u * u + 6 * u + 3, 3 * u * u)
    return (tuple(sum(w[j] * q[j][k] for j in range(4)) / 6 for k in (0, 1)),
            tuple(sum(d[j] * q[j][k] for j in range(4)) / 6 for k in (0, 1)))


def length_and_turn(row, steps=4000):
    """The length of a piece and by how much it turns, to the left counted as more (Simpson and the angles)."""
    a, b = span(row)
    total, turn, last = 0.0, 0.0, None
    h = (b - a) / steps
    for i in range(steps):
        t = a + i * h
        speeds = [math.hypot(*place(row, t + h * k / 2)[1]) for k in (0, 1, 2)]
        total += (speeds[0] + 4 * speeds[1] + speeds[2]) / 6 * abs(h)
    for i in range(steps + 1):
        g = place(row, a + i * h)[1]
        angle = math.atan2(g[1], g[0])
        if last is not None:
            turn += (angle - last + math.pi) % (2 * math.pi) - math.pi
        last = angle
    return total, turn


def taken(p, outward=1):
    """What the bevels take from an upright prism: the area a·b/2 along the line of its centre, which lies a third of a
    inside of the rim (Pappus; over the whole rim the bends cancel to the turn). `outward` -1: material is added at the
    foot of a boss, whose centre lies outside."""
    total = 0.0
    for row, (a, b) in zip(p.pieces, p.sizes):
        if a:
            length, turn = length_and_turn(row)
            total += a * b / 2 * (length - outward * a * turn / 3)
    return total


def area_of(p):
    """The area inside of all borders, by Green."""
    total = 0.0
    for row in p.pieces:
        a, b = span(row)
        steps = 4000
        h = (b - a) / steps
        for i in range(steps):
            for k, w in ((0, 1), (1, 4), (2, 1)):
                (x, y), (dx, dy) = place(row, a + h * (i + k / 2))
                total += w / 6 * abs(h) * (x * dy - y * dx) / 2
    return total


# ---- OpenCascade ----

def edge(row, z):
    kind, n = row[1], row[2:]
    if kind == LINE:
        return BRepBuilderAPI_MakeEdge(gp_Pnt(n[0], n[1], z), gp_Pnt(n[2], n[3], z)).Edge()
    if kind in (ARC, ELLIPSE):
        a, b = span(row)
        flip = 1 if b > a else -1
        at = gp_Ax2(gp_Pnt(n[0], n[1], z), gp_Dir(0, 0, flip), gp_Dir(1, 0, 0))
        curve = gp_Circ(at, n[2]) if kind == ARC else gp_Elips(at, n[2], n[3])
        if abs(b - a) > 6.28:
            return BRepBuilderAPI_MakeEdge(curve).Edge()
        return BRepBuilderAPI_MakeEdge(curve, a * flip, b * flip).Edge()
    count = len(n) // 2
    points = TColgp_Array1OfPnt(1, count)
    for i in range(count):
        points.SetValue(i + 1, gp_Pnt(n[2 * i], n[2 * i + 1], z))
    if kind == BEZIER:
        return BRepBuilderAPI_MakeEdge(Geom_BezierCurve(points)).Edge()
    knots, many = TColStd_Array1OfReal(1, count + 1), TColStd_Array1OfInteger(1, count + 1)
    for i in range(count + 1):
        knots.SetValue(i + 1, float(i))
        many.SetValue(i + 1, 1)
    return BRepBuilderAPI_MakeEdge(Geom_BSplineCurve(points, knots, many, 3, True)).Edge()


def prism(pieces, height, z=0.0):
    """The prism over the borders from `z` to `z + height`."""
    maker = None
    for border in sorted({row[0] for row in pieces}):
        wire = BRepBuilderAPI_MakeWire()
        for row in pieces:
            if row[0] == border:
                wire.Add(edge(row, z))
        if maker is None:
            maker = BRepBuilderAPI_MakeFace(wire.Wire(), True)
        else:
            maker.Add(wire.Wire())
    return extrude(maker.Face(), height)


def lies_on(found, row, z):
    """Whether an edge of the body is a part of this piece at the height z."""
    curve = BRepAdaptor_Curve(found)
    a, b = curve.FirstParameter(), curve.LastParameter()
    whole = edge(row, z)
    for share in (0.13, 0.5, 0.87):
        vertex = BRepBuilderAPI_MakeVertex(curve.Value(a + (b - a) * share)).Vertex()
        search = BRepExtrema_DistShapeShape(vertex, whole)
        if not search.IsDone() or search.Value() > 1e-6:
            return False
    return True


def flat_face_beside(body, found, z):
    """The level face at z beside an edge."""
    owners = TopTools_map(body)
    for face in owners.FindFromKey(found):
        face = TopoDS.Face_s(face)
        surface = BRepAdaptor_Surface(face)
        if surface.GetType() == GeomAbs_Plane and abs(surface.Plane().Axis().Direction().Z()) > 0.999:
            if abs(surface.Plane().Location().Z() - z) < 1e-6:
                return face
    raise Refused('no level face beside the edge')


def TopTools_map(body):
    from OCP.TopTools import TopTools_IndexedDataMapOfShapeListOfShape
    owners = TopTools_IndexedDataMapOfShapeListOfShape()
    TopExp.MapShapesAndUniqueAncestors_s(body, TopAbs_EDGE, TopAbs_FACE, owners)
    return owners


def chamfer_rims(body, p, levels):
    """BRepFilletAPI_MakeChamfer on the pieces that have a size, at each of the levels."""
    maker = BRepFilletAPI_MakeChamfer(body)
    added = []
    for z in levels:
        for found in parts(body, TopAbs_EDGE):
            if BRep_Tool.Degenerated_s(found) or any(found.IsSame(e) for e in added):
                continue
            for row, (a, b) in zip(p.pieces, p.sizes):
                if not (a > 0 or p.mode == 'zero') or not lies_on(found, row, z):
                    continue
                face = flat_face_beside(body, found, z)
                if p.mode == 'angle':
                    maker.AddDA(float(a), math.radians(p.angle), found, face)
                elif p.mode == 'two':
                    maker.Add(float(a), float(b), found, face)
                else:
                    maker.Add(float(a), found)
                added.append(found)
                break
    if not added:
        raise ValueError('no edge was chosen')
    return done(maker, 'chamfer')


def set_down(shape, p):
    """Turned about an axis through 0 and then moved."""
    if hasattr(p, 'at'):
        shape = moved(turned(shape, p.turn, p.axis), p.at)
    return shape


def fine(shape):
    """The same shape, its curved faces as splines with more knots.

    OpenCascade's measure of a face integrates it span by span. A face over a whole ellipse or a long spline is one span,
    and there its area, volume and moments come out wrong by up to some per cent: an upright elliptic face of 15 x 9 x
    8.5 mm gets 655.8 mm2 where its area is 650.9, the length of the ellipse times its height. A spline surface with
    knots put in is the same surface, so this is only a finer measure; it then agrees with the formulas."""
    shape = BRepBuilderAPI_NurbsConvert(shape, True).Shape()
    for face in parts(shape, TopAbs_FACE):
        surface = BRep_Tool.Surface_s(face, TopLoc_Location())
        if not isinstance(surface, Geom_BSplineSurface):
            continue
        u0, u1, v0, v1 = surface.Bounds()
        for i in range(1, 16):
            surface.InsertUKnot(u0 + (u1 - u0) * i / 16, 1, 1e-9)
            surface.InsertVKnot(v0 + (v1 - v0) * i / 16, 1, 1e-9)
    return shape


def judged(p):
    return fine(chamfered(p))


def chamfered(p):
    if p.body == 'boss':
        plate = prism(p.plate, p.low)
        body = join(plate, prism(p.pieces, p.height - p.low, p.low))
        return set_down(chamfer_rims(body, p, [p.low]), p)
    body = prism(p.pieces, p.height)
    levels = [p.height, 0.0] if p.body == 'both' else [p.height]
    return set_down(chamfer_rims(body, p, levels), p)


# ---- OpenSCAD ----

def function(number, row):
    """A piece as a function of its parameter that gives [point, the way it goes]."""
    kind, n = row[1], row[2:]
    way = 1 if span(row)[1] > span(row)[0] else -1
    if kind == LINE:
        x0, y0, x1, y1 = n
        return 'function c%d(t) = [[%r + %r * t, %r + %r * t], [%r, %r]];' % (number, x0, x1 - x0, y0, y1 - y0,
                                                                             x1 - x0, y1 - y0)
    if kind in (ARC, ELLIPSE):
        a, b = (n[2], n[2]) if kind == ARC else (n[2], n[3])
        d = '(t * %.17g)' % (180 / math.pi)
        return ('function c%d(t) = [[%r + %r * cos%s, %r + %r * sin%s], [%r * sin%s, %r * cos%s]];'
                % (number, n[0], a, d, n[1], b, d, -a * way, d, b * way, d))
    p = [[n[i], n[i + 1]] for i in range(0, len(n), 2)]
    if kind == BEZIER:
        return ('P%(k)d = %(p)s;\nfunction c%(k)d(t) = let(u = 1 - t, p = P%(k)d) '
                '[u*u*u*p[0] + 3*u*u*t*p[1] + 3*u*t*t*p[2] + t*t*t*p[3], '
                '3*u*u*(p[1]-p[0]) + 6*u*t*(p[2]-p[1]) + 3*t*t*(p[3]-p[2])];' % dict(k=number, p=p))
    return ('P%(k)d = %(p)s;\nfunction c%(k)d(t) = let(i = min(max(floor(t), 0), %(m)d), u = t - i, '
            'q = [for (j = [0:3]) P%(k)d[(i + j) %% %(c)d]]) '
            '[((1-u)*(1-u)*(1-u)*q[0] + (3*u*u*u - 6*u*u + 4)*q[1] + (-3*u*u*u + 3*u*u + 3*u + 1)*q[2] + u*u*u*q[3])/6, '
            '(-3*(1-u)*(1-u)*q[0] + (9*u*u - 12*u)*q[1] + (-9*u*u + 6*u + 3)*q[2] + 3*u*u*q[3])/6];'
            % dict(k=number, p=p, m=len(p) - 1, c=len(p)))


def steps(row):
    """How many facets a piece gets, written with $fn."""
    a, b = span(row)
    if row[1] == LINE:
        return '1'
    if row[1] in (ARC, ELLIPSE):
        return 'max(2, ceil($fn * %.17g - 1e-9))' % (abs(b - a) / (2 * math.pi))
    if row[1] == BEZIER:
        return 'ceil($fn / 2)'
    return 'ceil($fn * %d / 4)' % (len(row) / 2 - 1)


# The rim tool: a triangle in the plane square to the curve. u goes into the material (to the left), dz up. Its side from
# (sx (1+e) a, -sz e b) to (-sx e a, sz (1+e) b) goes through the two contacts (sx a, 0) and (0, sz b); the rest of it
# lies outside of the body, or for a boss inside of it.
TOOL = '''
function left(g) = [-g[1], g[0]] / norm(g);
function corners(at, a, b, e, z, sx, sz) = let(m = left(at[1]))
    [for (c = [[sx*(1+e)*a, -sz*e*b], [-sx*e*a, sz*(1+e)*b], [-sx*e*a, -sz*e*b]])
        [at[0][0] + c[0]*m[0], at[0][1] + c[0]*m[1], z + c[1]]];
module sweep(rings, closed, flip) {
    n = len(rings);
    points = [for (r = rings, p = r) p];
    sides = [for (i = [0 : (closed ? n : n - 1) - 1], k = [0:2])
        let(j = (i + 1) % n, q = [i*3 + k, i*3 + (k+1)%3, j*3 + (k+1)%3, j*3 + k])
        each [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]];
    caps = closed ? [] : [[2, 1, 0], [(n-1)*3, (n-1)*3 + 1, (n-1)*3 + 2]];
    all = concat(sides, caps);
    polyhedron(points, flip ? [for (f = all) [f[2], f[1], f[0]]] : all, convexity = 8);
}
'''


def extra(a, b):
    """By how much of the size the tool stands over: 0.02 of it, and 0.03 mm at least. A power of 2, so that the corners of
    the tool stay where they are on OpenSCAD's grid and its side still goes through the contacts."""
    return 2.0 ** math.ceil(math.log2(max(0.02, 0.03 / min(a, b))))


def smooth(p, one, two):
    """Whether piece `two` goes on from piece `one` without a corner."""
    (_, g), (_, h) = place(p.pieces[one], span(p.pieces[one])[1]), place(p.pieces[two], span(p.pieces[two])[0])
    return abs(math.atan2(g[0] * h[1] - g[1] * h[0], g[0] * h[0] + g[1] * h[1])) < 1e-4


def chains(p):
    """The pieces with a size in runs: (border, indices, closed). A run goes on where the next piece of the border has
    the same size and no corner is between them."""
    found = []
    for border in sorted({row[0] for row in p.pieces}):
        own = [i for i, row in enumerate(p.pieces) if row[0] == border]

        def on(one, two):
            return p.sizes[one] == p.sizes[two] and smooth(p, one, two)
        runs = []
        for i in own:
            if runs and on(runs[-1][-1], i):
                runs[-1].append(i)
            else:
                runs.append([i])
        if len(runs) > 1 and on(runs[-1][-1], runs[0][0]):
            runs[0] = runs.pop() + runs[0]
        closed = len(runs) == 1 and (len(own) == 1 and smooth(p, own[0], own[0]) or len(own) > 1 and on(own[-1], own[0]))
        found += [(border, run, closed) for run in runs if p.sizes[run[0]][0] > 0]
    return found


def ends_beside(p, border, index, forward):
    """The neighbour of a piece along its border."""
    own = [i for i, row in enumerate(p.pieces) if row[0] == border]
    return own[(own.index(index) + (1 if forward else -1)) % len(own)]


def tool(p, border, run, closed, z, sx, sz):
    """The text of the tool of one run."""
    a, b = p.sizes[run[0]]
    if closed and len(run) == 1:
        samples = ['[for (i = [0 : %(n)s - 1]) c%(k)d(%(a)r + %(w)r * i / %(n)s)]'
                   % dict(n=steps(p.pieces[k]), k=k, a=span(p.pieces[k])[0], w=span(p.pieces[k])[1] - span(p.pieces[k])[0])
                   for k in run]
    else:
        samples = []
        for place_, k in enumerate(run):
            row = p.pieces[k]
            first, last = span(row)
            lists = '[for (i = [0 : %s - %d]) c%d(%r + %r * i / %s)]' % (
                steps(row), 0 if place_ == len(run) - 1 and not closed else 1, k, first, last - first, steps(row))
            samples.append(lists)
        if not closed:
            for forward in (False, True):
                k = run[-1] if forward else run[0]
                row = p.pieces[k]
                first, last = span(row)
                beside = ends_beside(p, border, k, forward)
                end = last if forward else first
                speed = math.hypot(*place(row, end)[1])
                if not (smooth(p, k, beside) if forward else smooth(p, beside, k)):
                    # A corner: the tool goes on beyond it, out of the body.
                    over = (1.5 * max(a, b) + 0.5) / speed
                elif p.sizes[beside][0] > a:
                    over = 0.03 / speed     # into the larger tool beside it
                else:
                    continue
                t = end + over * (1 if last > first else -1) * (1 if forward else -1)
                one = '[c%d(%.17g)]' % (k, t)
                samples = samples + [one] if forward else [one] + samples
    e = extra(a, b)
    rings = 'concat(%s)' % ', '.join(samples + ['[]'])
    return 'sweep([for (s = %s) corners(s, %r, %r, %.17g, %r, %d, %d)], %s, %s);' % (
        rings, a, b, e, z, sx, sz, 'true' if closed else 'false', 'true' if sx * sz > 0 else 'false')


class Pieces(list):
    def items_of(self, border):
        return [(k, row) for k, row in enumerate(self) if row[0] == border]


def polygons(rows, offset=0):
    """The text of the 2D shape of the borders."""
    rows = Pieces(rows)
    lists = []
    for border in sorted({row[0] for row in rows}):
        own = ['[for (i = [0 : %s - 1]) c%d(%r + %r * i / %s)[0]]'
               % (steps(row), k + offset, span(row)[0], span(row)[1] - span(row)[0], steps(row))
               for k, row in rows.items_of(border)]
        lists.append('polygon(concat(%s));' % ', '.join(own + ['[]']))
    return lists[0] if len(lists) == 1 else 'difference() { %s }' % ' '.join(lists)


def scad(data):
    """The same body in OpenSCAD: a polyhedron along each run of bevels, cut from the prism."""
    p = data
    rows = list(p.pieces) + (list(p.plate) if p.body == 'boss' else [])
    text = [function(k, row) for k, row in enumerate(rows)]
    text.append(TOOL)
    if p.body == 'boss':
        tools = [tool(p, border, run, closed, p.low, -1, 1) for border, run, closed in chains(p)]
        body = ('union() {\n linear_extrude(%r) %s\n translate([0, 0, %r]) linear_extrude(%r) %s\n %s\n}'
                % (p.low, polygons(p.plate, len(p.pieces)), p.low - 0.05, p.height - p.low + 0.05, polygons(p.pieces),
                   '\n '.join(tools)))
    else:
        levels = [(p.height, -1)] + ([(0.0, 1)] if p.body == 'both' else [])
        tools = [tool(p, border, run, closed, z, 1, sz) for border, run, closed in chains(p) for z, sz in levels]
        body = 'difference() {\n linear_extrude(%r, convexity = 8) %s\n %s\n}' % (p.height, polygons(p.pieces),
                                                                                '\n '.join(tools))
    if hasattr(p, 'at'):
        body = 'translate(%r) rotate(a = %r, v = %r) %s' % (list(p.at), p.turn, list(p.axis), body)
    return '\n'.join(text + [body])


def number(pieces):
    return [[int(row[0]), int(row[1])] + [float(x) for x in row[2:]] for row in pieces]


def rect(x, y, border=0):
    c = [(-x / 2, -y / 2), (x / 2, -y / 2), (x / 2, y / 2), (-x / 2, y / 2)]
    return [[border, LINE, *c[i], *c[(i + 1) % 4]] for i in range(4)]
