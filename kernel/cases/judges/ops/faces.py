# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Faces: pushed, moved, replaced and taken away, while their neighbours follow."""
from math import cos, pi, radians, sin, sqrt, tan

from judge import Case
import occt as o

# A body is a list of steps, `before` the change and `after` it. The second list builds the final form directly, without any
# change of faces. Each step is a line of words and numbers:
#   add|cut|common  box    corner(3) size(3)
#                   pin    start(3) direction(3) radius radius height        a cylinder or a cone
#                   ball   centre(3) radius
#                   ring   centre(3) axis(3) ring tube
#                   prism  axis(0 1 2) from height  a b  a b ...             an outline across an axis: x: yz, y: zx, z: xy
#                   wave   from height by  x y  x y  x y  x y                 below a Bezier curve in xz that is `by` higher,
#                                                                            from x = 0 to its last x, along y
#   round|bevel     edges  size  point(3) ...                                the edges next to these places
#   turn            all    point(3) axis(3) angle
# `faces` has a place on each face that is changed; the word `round` stands for all but the planes across an axis, and
# without those that have a place in `keep`.


def outline(axis, base, numbers):
    pairs = list(zip(numbers[::2], numbers[1::2]))
    return [[(base, a, b), (b, base, a), (a, b, base)][int(axis)] for a, b in pairs]


def bezier(numbers, t):
    """Place and direction on the curve of a wave."""
    p, r = list(zip(numbers[::2], numbers[1::2])), 1 - t
    at = [r ** 3 * p[0][k] + 3 * r * r * t * p[1][k] + 3 * r * t * t * p[2][k] + t ** 3 * p[3][k] for k in (0, 1)]
    way = [3 * (r * r * (p[1][k] - p[0][k]) + 2 * r * t * (p[2][k] - p[1][k]) + t * t * (p[3][k] - p[2][k]))
           for k in (0, 1)]
    return at, way


def spot(numbers, by, t):
    """A place on the curve at a distance from that of a wave."""
    (x, z), (a, c) = bezier(numbers, t)
    size = sqrt(a * a + c * c)
    return x - by * c / size, z + by * a / size


def reaches(numbers, by, x):
    """The parameter at which that curve reaches x."""
    low, high = -0.2, 1.2
    for _ in range(200):
        t = (low + high) / 2
        low, high = (t, high) if spot(numbers, by, t)[0] < x else (low, t)
    return low


def wave(start, height, by, *numbers):
    """The body below a curve at a distance from a Bezier curve. The curve goes on beyond both ends; the walls cut it."""
    from OCP.Geom import Geom_BezierCurve, Geom_OffsetCurve
    from OCP.TColgp import TColgp_Array1OfPnt
    from OCP.gp import gp_Dir, gp_Pnt
    low, high = -0.2, 1.2
    # De Casteljau from -0.2 to 1.2: the same curve, only longer
    points = [blossom(numbers, *w) for w in ((low,) * 3, (low, low, high), (low, high, high), (high,) * 3)]
    array = TColgp_Array1OfPnt(1, 4)
    for i, (x, z) in enumerate(points):
        array.SetValue(i + 1, gp_Pnt(x, start, z))
    curve = Geom_BezierCurve(array)
    if by:
        curve = Geom_OffsetCurve(curve, by, gp_Dir(0, 1, 0))
    edge = o.BRepBuilderAPI_MakeEdge(curve).Edge()
    a, b = curve.Value(curve.FirstParameter()), curve.Value(curve.LastParameter())
    a, b = (a.X(), start, a.Z()), (b.X(), start, b.Z())
    wire = o.BRepBuilderAPI_MakeWire(edge, o.line(b, (b[0], start, -50)), o.line((b[0], start, -50), (a[0], start, -50)),
                                     o.line((a[0], start, -50), a)).Wire()
    slab = o.extrude(o.BRepBuilderAPI_MakeFace(wire, True).Face(), (0, height, 0))
    return o.common(slab, o.box((numbers[-2], height, 100), (0, start, 0)))


def blossom(numbers, a, b, c):
    p = list(zip(numbers[::2], numbers[1::2]))
    for t in (a, b, c):
        p = [tuple((1 - t) * u + t * v for u, v in zip(one, two)) for one, two in zip(p, p[1:])]
    return p[0]


def shape(kind, n):
    if kind == 'box':
        return o.box(n[3:], n[:3])
    if kind == 'pin':
        at, up, (r1, r2, h) = n[:3], n[3:6], n[6:]
        return o.cylinder(r1, h, at, up) if r1 == r2 else o.cone(r1, r2, h, at, up)
    if kind == 'ball':
        return o.sphere(n[3], n[:3])
    if kind == 'ring':
        return o.torus(n[6], n[7], n[:3], n[3:6])
    if kind == 'prism':
        way = [0, 0, 0]
        way[int(n[0])] = n[2]
        return o.extrude(o.polygon(outline(n[0], n[1], n[3:])), way)
    if kind == 'wave':
        return wave(*n)
    raise ValueError(kind)


def triples(n):
    return [n[i:i + 3] for i in range(0, len(n), 3)]


def next_to(parts, places):
    """For each place the nearest of these edges or faces."""
    from OCP.gp import gp_Pnt
    found = []
    for p in places:
        spot = o.BRepBuilderAPI_MakeVertex(gp_Pnt(*map(float, p))).Vertex()
        best = min(parts, key=lambda part: o.distance(spot, part))
        if not any(best.IsSame(f) for f in found):
            found.append(best)
    return found


def build(steps):
    body = None
    for verb, kind, *n in steps:
        if verb == 'turn':
            body = o.turned(body, n[6], n[3:6], n[:3])
        elif verb in ('round', 'bevel'):
            body = o.merged(body)
            chosen = next_to(o.edges(body), triples(n[1:]))
            body = (o.fillet if verb == 'round' else o.chamfer)(body, n[0], chosen)
        elif body is None:
            body = shape(kind, n)
        else:
            body = {'add': o.join, 'cut': o.cut, 'common': o.common}[verb](body, shape(kind, n))
    return o.merged(body)


def chosen(body, p):
    skin = o.parts(body, o.TopAbs_FACE)
    if p.faces != ['round']:
        return next_to(skin, p.faces)

    def level(face):
        surface = o.BRepAdaptor_Surface(face)
        if surface.GetType() != o.GeomAbs_Plane:
            return False
        way = surface.Plane().Axis().Direction()
        return max(abs(way.X()), abs(way.Y()), abs(way.Z())) > 1 - 1e-9
    kept = next_to(skin, getattr(p, 'keep', []))
    return [f for f in skin if not level(f) and not any(f.IsSame(k) for k in kept)]


def without(p):
    """OpenCascade takes the faces away itself."""
    from OCP.BRepAlgoAPI import BRepAlgoAPI_Defeaturing
    body = build(p.before)
    work = BRepAlgoAPI_Defeaturing()
    work.SetShape(body)
    gone = chosen(body, p)
    for face in gone:
        work.AddFaceToRemove(face)
    result = o.done(work, 'defeaturing')
    left = o.parts(result, o.TopAbs_FACE)
    if any(face.IsSame(other) for face in gone for other in left):
        raise o.Refused('defeaturing: OpenCascade leaves some of the faces')
    return result


def opened(p):
    """OpenCascade drops the faces and leaves the rest open."""
    from OCP.BRepTools import BRepTools_ReShape
    body = build(p.before)
    work = BRepTools_ReShape()
    for face in chosen(body, p):
        work.Remove(face)
    return o.compound(o.parts(work.Apply(body), o.TopAbs_FACE))


def pushed(p):
    """OpenCascade pushes the faces itself: an offset with a distance for each face, and 0 for all others."""
    from OCP.BRepOffset import BRepOffset_MakeOffset, BRepOffset_Skin
    from OCP.GeomAbs import GeomAbs_Intersection
    body = build(p.before)
    work = BRepOffset_MakeOffset()
    work.Initialize(body, 0.0, 1e-6, BRepOffset_Skin, False, False, GeomAbs_Intersection, False, False)
    for face, by in zip(chosen(body, p), p.by):
        work.SetOffsetOnFace(face, float(by))
    work.MakeOffsetShape()
    if not work.IsDone():
        raise o.Refused('offset: %s' % work.Error())
    o.check(work.Shape(), deep=True)
    return work.Shape()


def place(at, up):
    """OpenSCAD: the z axis goes to a direction."""
    size = sqrt(sum(x * x for x in up))
    from math import acos, atan2, degrees
    tilt, turn = degrees(acos(max(-1, min(1, up[2] / size)))), degrees(atan2(up[1], up[0]))
    return 'translate(%s) rotate([0, %r, %r]) ' % (list(at), tilt, turn)


def solid_text(kind, n):
    if kind == 'box':
        return 'translate(%s) cube(%s);' % (n[:3], n[3:])
    if kind == 'pin':
        return place(n[:3], n[3:6]) + 'cylinder(r1 = %r, r2 = %r, h = %r);' % tuple(n[6:])
    if kind == 'ball':
        return 'translate(%s) sphere(r = %r);' % (n[:3], n[3])
    if kind == 'ring':
        return place(n[:3], n[3:6]) + 'rotate_extrude() translate([%r, 0]) circle(r = %r);' % tuple(n[6:])
    if kind == 'prism':
        points = [list(p) for p in zip(n[3::2], n[4::2])]
        # The outline lies in xy; x and y go on to the two axes after the one along which it is raised
        turn = {0: 'multmatrix([[0,0,1,0],[1,0,0,0],[0,1,0,0],[0,0,0,1]]) ',
                1: 'multmatrix([[0,1,0,0],[0,0,1,0],[1,0,0,0],[0,0,0,1]]) ', 2: ''}[int(n[0])]
        return turn + 'translate([0, 0, %r]) linear_extrude(%r) polygon(%s);' % (n[1], n[2], points)
    if kind == 'wave':
        start, height, by, *p = n
        xs, zs = p[::2], p[1::2]
        a, b = reaches(p, by, 0), reaches(p, by, p[-2])
        return '''translate([0, %r, 0]) rotate([90, 0, 0]) translate([0, 0, %r]) linear_extrude(%r) polygon(concat(
          [[0, 0]], [for (i = [0 : 2 * $fn]) let (t = %r + %r * i / (2 * $fn), r = 1 - t, X = %s, Z = %s,
          b = [r*r*r, 3*r*r*t, 3*r*t*t, t*t*t], d = [-3*r*r, 3*r*r - 6*r*t, 6*r*t - 3*t*t, 3*t*t], w = [d * X, d * Z])
          [i == 0 ? 0 : i == 2 * $fn ? %r : b * X - %r * w[1] / norm(w), b * Z + %r * w[0] / norm(w)]], [[%r, 0]]));''' % (
            start, -height, height, a, b - a, xs, zs, p[-2], by, by, p[-2])
    raise ValueError(kind)


def text(steps):
    code = ''
    for verb, kind, *n in steps:
        if verb == 'turn':
            code = 'translate(%s) rotate(a = %r, v = %s) translate(%s) { %s }' % (
                n[:3], n[6], n[3:6], [-x for x in n[:3]], code)
        elif verb in ('round', 'bevel'):
            return None
        else:
            word = {'add': 'union', 'cut': 'difference', 'common': 'intersection'}[verb]
            code = '%s() { %s %s }' % (word, code, solid_text(kind, n)) if code else solid_text(kind, n)
    return code


ROUND = 'OpenSCAD has no roundings and bevels along edges, and one made by hand would only repeat the formula'


def case(name, why, before, faces, after=None, *, formula=None, own=None, scad=None, refused=False, fn=(48, 96, 192),
         no_scad=None, wider=None, wider_why=None, **edit):
    """`own` is what OpenCascade does; without it, it builds `after`."""
    given = dict(before=before, faces=faces, **edit)
    if refused:
        return Case(name, why, given, occt=own or (lambda p: build(after)), refused=True)
    given['after'] = after
    scad = text(after) if scad is None else scad
    rest = dict(scad=scad) if scad else dict(no_scad=no_scad or ROUND)
    if 'sphere' in (scad or ''):
        fn = (24, 48, 96)       # OpenSCAD needs minutes for finer balls
    if formula:
        rest['formula'] = lambda p: formula if isinstance(formula, dict) else {'volume': formula}
    return Case(name, why, given, occt=own or (lambda p: build(p.after)), fn=fn, wider=wider,
                wider_why=wider_why, **rest)


PLATE = ['add', 'box', 0, 0, 0, 40, 30, 10]
UP = [0, 0, 1]


def hole(x, y, r, verb='cut'):
    return [verb, 'pin', x, y, -5, *UP, r, r, 20]


def corners(size, z=None):
    """The middles of the edges of a box from the origin."""
    x, y, h = size
    found = [[x / 2, b, c] for b in (0, y) for c in (0, h)] + [[a, y / 2, c] for a in (0, x) for c in (0, h)] + [
        [a, b, h / 2] for a in (0, x) for b in (0, y)]
    return [n for p in found if z is None or p[2] == z for n in p]


STAIRS = ['add', 'prism', 1, 0, 20, 0, 0, 0, 30, 6, 30, 6, 15, 14, 15, 14, 0]      # z, x: high from x = 0 to 15
HOUSE = ['add', 'prism', 1, 0, 20, 0, 0, 0, 30, 12, 30, 16, 26, 16, 0]
CLAMP = ['add', 'prism', 1, 0, 12, 0, 0, 0, 20, 8, 20, 8, 5, 12, 5, 12, 20, 20, 20, 20, 0]
TRAPEZE = ['add', 'prism', 1, 0, 20, 0, 0, 0, 40, 10, 32, 10, 8]


def aslant(p):
    """A place after a turn by 33 degrees about 1 2 2 through 1 2 3 (Rodrigues)."""
    at, k, c, w = (1, 2, 3), (1 / 3, 2 / 3, 2 / 3), cos(radians(33)), sin(radians(33))
    v = [a - b for a, b in zip(p, at)]
    dot = sum(a * b for a, b in zip(k, v))
    cross = [k[1] * v[2] - k[2] * v[1], k[2] * v[0] - k[0] * v[2], k[0] * v[1] - k[1] * v[0]]
    return [o + a * c + b * w + d * dot * (1 - c) for o, a, b, d in zip(at, v, cross, k)]


PUSH = [
    case('push_top', 'The top of a block goes up: the simplest push.', [PLATE], [[5, 5, 10]],
         [['add', 'box', 0, 0, 0, 40, 30, 15]], edit='offset', by=[5], formula=18000),
    case('push_sides', 'Three faces at once by different distances, one of them inwards.', [PLATE],
         [[5, 5, 10], [40, 5, 5], [5, 0, 5]], [['add', 'box', 0, 2, 0, 47, 28, 13]], edit='offset', by=[3, 7, -2],
         formula=47 * 28 * 13),
    case('push_all', 'All faces of a block outwards: corners stay sharp.', [PLATE],
         [[5, 5, 10], [5, 5, 0], [40, 5, 5], [0, 5, 5], [5, 0, 5], [5, 30, 5]], [['add', 'box', -1, -1, -1, 42, 32, 12]],
         edit='offset', by=[1] * 6, formula=42 * 32 * 12),
    case('push_slanted', 'Neighbours that lean towards each other: the pushed face becomes narrower.', [TRAPEZE],
         [[20, 5, 10]], [['add', 'prism', 1, 0, 20, 0, 0, 0, 40, 16, 27.2, 16, 12.8]], edit='offset', by=[6]),
    case('push_past_a_bevel', 'A side goes in past the slanted face beside it, which vanishes.', [HOUSE], [[30, 5, 5]],
         [['add', 'box', 0, 0, 0, 24, 20, 16]], edit='offset', by=[-6], formula=24 * 20 * 16),
    case('push_step', 'The high step goes below the low one: the wall between them looks the other way.', [STAIRS],
         [[5, 5, 14]], [['add', 'prism', 1, 0, 20, 0, 0, 0, 30, 6, 30, 6, 15, 3, 15, 3, 0]], edit='offset', by=[-11],
         formula=20 * (15 * 3 + 15 * 6)),
    case('push_step_level', 'The low step goes up exactly to the high one: the wall between them vanishes.', [STAIRS],
         [[25, 5, 6]], [['add', 'box', 0, 0, 0, 30, 20, 14]], edit='offset', by=[8], formula=8400),
    case('push_level_boss', 'A boss goes down exactly to its face: nothing of it is left.',
         [PLATE, ['add', 'box', 5, 5, 10, 10, 10, 5]], [[7, 7, 15]], [PLATE], edit='offset', by=[-5], formula=12000),
    case('push_pocket_through', 'The floor of a pocket goes down exactly to the lower face: the pocket is open there.',
         [PLATE, ['cut', 'box', 5, 5, 4, 10, 10, 10]], [[7, 7, 4]], [PLATE, ['cut', 'box', 5, 5, -1, 10, 10, 12]],
         edit='offset', by=[-4], formula=11000),
    case('push_boss', 'A square boss goes down through its face and becomes a pocket.',
         [PLATE, ['add', 'box', 5, 5, 10, 10, 10, 5]], [[7, 7, 15]], [PLATE, ['cut', 'box', 5, 5, 7, 10, 10, 5]],
         edit='offset', by=[-8], formula=11700),
    case('push_through', 'A square boss goes down right through the plate and leaves a hole.',
         [PLATE, ['add', 'box', 5, 5, 10, 10, 10, 5]], [[7, 7, 15]], [PLATE, ['cut', 'box', 5, 5, -1, 10, 10, 12]],
         edit='offset', by=[-18], formula=11000),
    case('push_into_a_jaw', 'The lower jaw of a clamp grows into the upper one: both become one block.', [CLAMP],
         [[15, 5, 8]], [['add', 'box', 0, 0, 0, 20, 12, 20]], edit='offset', by=[6], formula=4800),
    case('push_drilled', 'A face with a hole and a boss goes up: the hole becomes longer, the boss shorter.',
         [PLATE, ['add', 'box', 5, 5, 10, 10, 10, 9], hole(28, 15, 5)], [[1, 1, 10]],
         [['add', 'box', 0, 0, 0, 40, 30, 14], ['add', 'box', 5, 5, 10, 10, 10, 9], hole(28, 15, 5)],
         edit='offset', by=[4], formula=16800 + 500 - 350 * pi),
    case('push_cone', 'The end of a cone goes out, and the cone goes on to it.',
         [['add', 'pin', 0, 0, 0, *UP, 12, 8, 10]], [[0, 0, 10]], [['add', 'pin', 0, 0, 0, *UP, 12, 6, 15]],
         edit='offset', by=[5], formula=pi * 15 / 3 * (144 + 72 + 36)),
    case('push_flat_on_a_pin', 'The flat on a round pin goes in: it becomes wider between two lines on the cylinder.',
         [['add', 'pin', 0, 0, 0, *UP, 10, 10, 20], ['cut', 'box', 7, -20, -1, 20, 40, 22]], [[7, 0, 10]],
         [['add', 'pin', 0, 0, 0, *UP, 10, 10, 20], ['cut', 'box', 3, -20, -1, 20, 40, 22]], edit='offset', by=[-4]),
    case('push_flat_to_the_round', 'The flat on a pin goes out until it only touches the cylinder: it vanishes.',
         [['add', 'pin', 0, 0, 0, *UP, 10, 10, 20], ['cut', 'box', 7, -20, -1, 20, 40, 22]], [[7, 0, 10]],
         [['add', 'pin', 0, 0, 0, *UP, 10, 10, 20]], edit='offset', by=[3], formula=2000 * pi),
    case('push_flat_on_a_ball', 'The flat on a ball goes out until it only touches the ball: it vanishes.',
         [['add', 'ball', 0, 0, 0, 10], ['cut', 'box', -20, -20, 6, 40, 40, 20]], [[0, 0, 6]], [['add', 'ball', 0, 0, 0, 10]],
         edit='offset', by=[4], formula=4000 / 3 * pi, scad='rotate_extrude() polygon([for (i = [0 : $fn / 2]) '
         'let (a = -90 + 360 * i / $fn) [i == 0 || i == $fn / 2 ? 0 : 10 * cos(a), 10 * sin(a)]]);'),
    case('push_beside_a_rounding', 'The top of a block with a rounded edge: the rounding goes with it.',
         [PLATE, ['round', 'edges', 3, 40, 15, 10]], [[5, 5, 10]],
         [['add', 'box', 0, 0, 0, 40, 30, 16], ['round', 'edges', 3, 40, 15, 16]], edit='offset', by=[6],
         formula=40 * 30 * 16 - 30 * (9 - 9 * pi / 4)),
    case('push_all_rounded', 'The top of a block whose edges are all rounded: roundings and corners go with it.',
         [PLATE, ['round', 'edges', 2, *corners([40, 30, 10])]], [[20, 15, 10]],
         [['add', 'box', 0, 0, 0, 40, 30, 14], ['round', 'edges', 2, *corners([40, 30, 14])]], edit='offset', by=[4],
         scad='''hull() for (x = [2, 38], y = [2, 28], z = [2, 12]) translate([x, y, z]) sphere(r = 2);''',
         formula=36 * 26 * 10 + 4 * (36 * 26 + 26 * 10 + 10 * 36) + pi * 4 * (36 + 26 + 10) + 32 / 3 * pi),
    case('push_tiny', 'A thousandth of a millimetre on a body of half a metre.',
         [['add', 'box', 0, 0, 0, 500, 300, 200], ['add', 'box', 5, 5, 200, 0.5, 0.5, 0.01]], [[5.25, 5.25, 200.01]],
         [['add', 'box', 0, 0, 0, 500, 300, 200], ['add', 'box', 5, 5, 200, 0.5, 0.5, 0.011]], edit='offset', by=[0.001]),
    case('push_far_away', 'A block ten metres from the origin.', [['add', 'box', 10000, -8000, 3000, 40, 30, 10]],
         [[10005, -7995, 3010]], [['add', 'box', 10000, -8000, 3000, 40, 30, 12.5]], edit='offset', by=[2.5],
         formula=15000),
    case('push_aslant', 'A wedge turned out of all axes: planes in no main direction.',
         [TRAPEZE, ['turn', 'all', 1, 2, 3, 1, 2, 2, 33]], [aslant([20, 10, 10])], [
             ['add', 'prism', 1, 0, 20, 0, 0, 0, 40, 16, 27.2, 16, 12.8], ['turn', 'all', 1, 2, 3, 1, 2, 2, 33]],
         edit='offset', by=[6], own=lambda p: build(p.after), scad='', no_scad='OpenSCAD rounds the corners of a '
         'turned body to other places, and its flat faces fall apart'),
    case('push_to_nothing', 'The top goes down to the bottom: nothing would be left.', [PLATE], [[5, 5, 10]],
         edit='offset', by=[-10], own=pushed, refused=True),
    case('push_inside_out', 'The top goes down below the bottom: the block would be turned inside out.', [PLATE],
         [[5, 5, 10]], edit='offset', by=[-13], own=pushed, refused=True),
]

DRILLED = [PLATE, hole(15, 12, 4)]
STEPPED = [PLATE, hole(15, 12, 3), ['cut', 'pin', 15, 12, 6, *UP, 5, 5, 10]]
SHELF = ['add', 'prism', 1, 0, 20, 0, 0, 0, 30, 6, 30, 6, 10, 20, 10, 20, 0]        # an inner corner at x = 10, z = 6

# A ball of OpenSCAD that is cut anywhere has a rough error. These have their corners on the border.
BOWL = '''difference() { cube([40, 30, 10]); translate([20, 15, 12]) rotate_extrude() polygon(concat([[0, -2]],
  [for (i = [0 : $fn / 2]) let (a = -90 + i / ($fn / 2) * (90 - asin(2 / 9))) [i == 0 ? 0 : 9 * cos(a),
  i == $fn / 2 ? -2 : 9 * sin(a)]], [[sqrt(77), 1], [0, 1]])); }'''
DOME = '''rotate_extrude() polygon(concat([[0, 0], [6, 0]], [for (i = [0 : $fn / 2])
  let (a = asin(0.8) + i / ($fn / 2) * (90 - asin(0.8))) [i == $fn / 2 ? 0 : 10 * cos(a), 6 + 10 * sin(a)]]));'''
UNDER_A_BALL = '''n = $fn / 2; m = n + 1;
  function at(i, j) = [40 * i / n, 30 * j / n];
  polyhedron([for (k = [0, 1], i = [0 : n], j = [0 : n]) let (p = at(i, j)) [p[0], p[1],
    k == 0 ? 0 : -30 + sqrt(2025 - pow(p[0] - 20, 2) - pow(p[1] - 15, 2))]], concat(
    [for (i = [0 : n - 1], j = [0 : n - 1], t = [0, 1]) let (a = i * m + j) t == 0 ? [a, a + m, a + m + 1] : [a, a + m + 1, a + 1]],
    [for (i = [0 : n - 1], j = [0 : n - 1], t = [0, 1]) let (a = m * m + i * m + j) t == 0 ? [a, a + m + 1, a + m] : [a, a + 1, a + m + 1]],
    [for (i = [0 : n - 1], j = [0, n], t = [0, 1]) let (a = i * m + j, b = a + m, c = m * m, f = t == 0 ? [a, b + c, b] : [a, a + c, b + c])
      j == 0 ? f : [f[0], f[2], f[1]]],
    [for (j = [0 : n - 1], i = [0, n], t = [0, 1]) let (a = i * m + j, b = a + 1, c = m * m, f = t == 0 ? [a, b, b + c] : [a, b + c, a + c])
      i == 0 ? f : [f[0], f[2], f[1]]]));'''



def under_an_arc(x, z, r, hollow):
    """A block 40 long and 30 wide below, or above for a hollow, a lying cylinder; the outline ends in the walls."""
    angle = 'asin(20 / %r)' % r
    side = '-' if hollow else ''
    return '''multmatrix([[0,1,0,0],[0,0,1,0],[1,0,0,0],[0,0,0,1]]) linear_extrude(30) polygon(concat([[0, 0]],
      [for (i = [0 : $fn]) let (a = (i / $fn * 2 - 1) * %s) [%r %s %r * cos(a), i == 0 ? 0 : i == $fn ? 40 :
      %r + %r * sin(a)]], [[0, 40]]));''' % (angle, z, side or '+', r, x, r)


ROUND_FACES = [
    case('round_hole_wider', 'A hole gets another radius.', DRILLED, [[19, 12, 5]], [PLATE, hole(15, 12, 7)],
         edit='radius', radius=7, formula=12000 - 490 * pi),
    case('round_hole_narrower', 'The wall of a hole is pushed out of the material: the hole becomes narrower.', DRILLED,
         [[19, 12, 5]], [PLATE, hole(15, 12, 2.5)], edit='offset', by=[1.5], formula=12000 - 62.5 * pi),
    case('round_pin', 'A pin on a plate becomes thicker.', [PLATE, ['add', 'pin', 15, 12, 10, *UP, 4, 4, 8]],
         [[19, 12, 15]], [PLATE, ['add', 'pin', 15, 12, 10, *UP, 6, 6, 8]], edit='radius', radius=6,
         formula=12000 + 288 * pi),
    case('round_counterbore', 'Only the wide part of a stepped hole gets another radius.', STEPPED, [[20, 12, 8]],
         [PLATE, hole(15, 12, 3), ['cut', 'pin', 15, 12, 6, *UP, 8, 8, 10]], edit='radius', radius=8,
         formula=12000 - pi * (9 * 6 + 64 * 4)),
    case('round_cone', 'A countersink is pushed into the material: the cone moves, and its angle stays.',
         [PLATE, hole(15, 12, 3), ['cut', 'pin', 15, 12, 7, *UP, 3, 6, 3]], [[19.5, 12, 8.5]],
         [PLATE, hole(15, 12, 3), ['cut', 'pin', 15, 12, 5, *UP, 3, 8, 5]], edit='offset', by=[-sqrt(2)],
         formula=12000 - pi * (9 * 5 + 5 / 3 * (9 + 24 + 64))),
    case('round_ball', 'A round hollow in a face gets a larger ball.', [PLATE, ['cut', 'ball', 20, 15, 12, 6]],
         [[20, 15, 6]], [PLATE, ['cut', 'ball', 20, 15, 12, 9]], edit='radius', radius=9, scad=BOWL,
         formula=12000 - pi * 49 * (27 - 7) / 3),
    case('round_ring', 'The tube of a whole ring becomes thicker.', [['add', 'ring', 5, 0, 0, *UP, 12, 3]], [[20, 0, 0]],
         [['add', 'ring', 5, 0, 0, *UP, 12, 4.5]], edit='radius', radius=4.5, formula=2 * pi * pi * 12 * 4.5 ** 2),
    case('round_cross', 'A hole across a pin becomes wider: its borders are no circles.',
         [['add', 'pin', 0, 0, 0, *UP, 10, 10, 30], ['cut', 'pin', -20, 0, 15, 1, 0, 0, 3, 3, 40]], [[0, 0, 18]],
         [['add', 'pin', 0, 0, 0, *UP, 10, 10, 30], ['cut', 'pin', -20, 0, 15, 1, 0, 0, 6, 6, 40]], edit='radius',
         radius=6),
    case('round_over_the_side', 'A hole grows across the side of its plate: it stays open there.', DRILLED,
         [[19, 12, 5]], [PLATE, hole(15, 12, 13)], edit='radius', radius=13, formula=6757.905407725843,
         wider={'inertia': 2e-5},
         wider_why='an exact integral gives 667337.714 1199627.943 1754333.900 132226.921, as OpenSCAD does; '
         'OpenCascade is 27 beside it',
         scad='''difference() { cube([40, 30, 10]); translate([0, 0, -1]) linear_extrude(12) polygon(concat([[20, -1],
           [20, 0]], [for (i = [1 : $fn - 1]) let (a = -asin(12 / 13) + i / $fn * (180 + 2 * asin(12 / 13)))
           [15 + 13 * cos(a), 12 + 13 * sin(a)]], [[10, 0], [10, -1]])); }'''),
    case('round_edge', 'The rounding of one edge gets another radius.', [PLATE, ['round', 'edges', 2, 40, 0, 5]],
         [[40 - 2 + sqrt(2), 2 - sqrt(2), 5]], [PLATE, ['round', 'edges', 6, 40, 0, 5]], edit='radius', radius=6,
         formula=12000 - 10 * 36 * (1 - pi / 4)),
    case('round_inner_edge', 'The rounding of an inner edge gets a smaller radius.',
         [SHELF, ['round', 'edges', 4, 10, 10, 6]], [[14 - 4 * sqrt(0.5), 10, 10 - 4 * sqrt(0.5)]],
         [SHELF, ['round', 'edges', 1.5, 10, 10, 6]], edit='radius', radius=1.5,
         formula=20 * (180 + 140 + 1.5 ** 2 * (1 - pi / 4))),
    case('round_all_edges', 'All roundings of a block with their corners get another radius.',
         [PLATE, ['round', 'edges', 2, *corners([40, 30, 10])]], ['round'],
         [PLATE, ['round', 'edges', 3, *corners([40, 30, 10])]], edit='radius', radius=3,
         scad='hull() for (x = [3, 37], y = [3, 27], z = [3, 7]) translate([x, y, z]) sphere(r = 3);',
         formula=34 * 24 * 4 + 6 * (34 * 24 + 24 * 4 + 4 * 34) + pi * 9 * (34 + 24 + 4) + 36 * pi),
    case('round_rim', 'The rounded rim of a hole gets another radius: a part of a ring.',
         [*DRILLED, ['round', 'edges', 1, 19, 12, 10]], [[15 + 5 - sqrt(0.5), 12, 9 + sqrt(0.5)]],
         [*DRILLED, ['round', 'edges', 2.5, 19, 12, 10]], edit='radius', radius=2.5,
         formula=12000 - 160 * pi - 2 * pi * (2.5 ** 2 * 5.25 - pi * 2.5 ** 2 / 4 * (6.5 - 10 / (3 * pi)))),
    case('round_pin_over_the_side', 'A pin on a plate grows until it hangs over the side.',
         [PLATE, ['add', 'pin', 15, 6, 10, *UP, 4, 4, 8]], [[15, 10, 14]],
         [PLATE, ['add', 'pin', 15, 6, 10, *UP, 9, 9, 8]], edit='radius', radius=9, formula=12000 + 648 * pi),
    case('round_pin_into_a_wall', 'A pin grows into the block beside it, which is as high.',
         [PLATE, ['add', 'box', 25, 0, 10, 15, 30, 8], ['add', 'pin', 15, 14, 10, *UP, 4, 4, 5]], [[11, 14, 12]],
         [PLATE, ['add', 'box', 25, 0, 10, 15, 30, 8], ['add', 'pin', 15, 14, 10, *UP, 12, 12, 5]], edit='radius',
         radius=12),
    case('round_to_sharp', 'A rounding with a radius of 0 is a sharp edge again.', [PLATE, ['round', 'edges', 2, 40, 0, 5]],
         [[40 - 2 + sqrt(2), 2 - sqrt(2), 5]], [PLATE], edit='radius', radius=0, formula=12000),
    case('round_too_large', 'A rounding larger than the block.', [PLATE, ['round', 'edges', 2, 40, 0, 5]],
         [[40 - 2 + sqrt(2), 2 - sqrt(2), 5]], [PLATE, ['round', 'edges', 45, 40, 0, 5]], edit='radius', radius=45,
         refused=True),
]


def below(by, *numbers, height):
    """The volume below the curve of a wave between the walls, by Simpson's rule on where the curve itself runs."""
    width = numbers[-2]

    a, b, n = reaches(numbers, by, 0), reaches(numbers, by, width), 4000
    total, step = 0.0, (b - a) / n
    for i in range(n):
        t = a + i * step
        (x0, z0), (x1, z1), (x2, z2) = (spot(numbers, by, u) for u in (t, t + step / 2, t + step))
        # The integral of z dx with a parabola through three places for both
        total += ((z0 * (-3 * x0 + 4 * x1 - x2) + 4 * z1 * (x2 - x0) + z2 * (x0 - 4 * x1 + 3 * x2))) / 6
    return total * height


def free(name, why, by, *numbers, extra=(), edit='offset', **more):
    before = [['add', 'wave', 0, 20, 0, *numbers], *extra]
    # Places on both sides of what is cut out in the middle: a slot leaves two faces
    places = [[x, 10, z] for (x, z), _way in (bezier(numbers, t) for t in ((0.25, 0.75) if extra else (0.5,)))]
    formula = None if extra else below(by, *numbers, height=20)
    return case(name, why, before, places, [['add', 'wave', 0, 20, by, *numbers], *extra], edit=edit, by=[by] * len(places),
                formula=formula, **more)


HILL = (0, 10, 13, 10, 27, 18, 40, 18)
# OpenCascade measures steeper waves too roughly, up to 0.04 % of the volume; tests/faces.rs has one, against an exact integral
WAVE = (0, 15, 13, 21, 27, 11, 40, 18)
FREE = [
    free('free_level_ends', 'A free face that ends level at both walls goes up.', 3, *HILL),
    free('free_inwards', 'The same face goes into the body.', -4, *HILL),
    free('free_steep_ends', 'It meets the walls aslant, so that it has to be longer than it was.', 3, 0, 10, 13, 22, 27, 22, 40, 12),
    free('free_steep_inwards', 'It meets the walls aslant and becomes shorter.', -3, 0, 10, 13, 22, 27, 22, 40, 12),
    free('free_hollow', 'A hollow face goes out: it bends more sharply afterwards.', 4, 0, 20, 13, 10, 27, 10, 40, 20),
    free('free_wave', 'A face with a hill and a valley.', 2, *WAVE),
    free('free_tiny', 'By a hundredth of a millimetre.', 0.01, *WAVE),
    free('free_far', 'As far as the body is high.', 14, 0, 10, 13, 22, 27, 22, 40, 12),
    free('free_drilled', 'With a hole that ends in the free face and becomes longer with it.', 3, *HILL,
         extra=[['cut', 'pin', 20, 10, -5, *UP, 3, 3, 60]]),
    free('free_with_a_slot', 'A slot divides the free face; both parts go up together.', 2, *HILL,
         extra=[['cut', 'box', 18, -1, 5, 4, 22, 50]]),
    case('free_folds', 'A hollow face goes out by more than it bends: it would fold over.',
         [['add', 'wave', 0, 20, 0, 0, 30, 18, 0, 22, 0, 40, 30]], [[20, 10, 7.5]],
         edit='offset', by=[12], own=pushed, refused=True),
]


def spin(at, axis, angle, by=(0, 0, 0)):
    return [*at, *axis, angle, *by]


def shift(*by):
    return spin((0, 0, 0), UP, 0, by)


POCKET = ['cut', 'box', 6, 8, 4, 10, 8, 10]
IN_POCKET = [[7, 9, 4], [6, 9, 6], [16, 9, 6], [7, 8, 6], [7, 16, 6]]
BOSS = ['add', 'box', 6, 8, 10, 10, 8, 5]
ON_BOSS = [[7, 9, 15], [6, 9, 12], [16, 9, 12], [7, 8, 12], [7, 16, 12]]


def tilted(degrees):
    """The top of the plate turned about the line x = 20, z = 10."""
    d = 20 * tan(radians(degrees))
    return ['add', 'prism', 1, 0, 30, 0, 0, 0, 40, 10 - d, 40, 10 + d, 0]


def square(x, y, angle):
    """The corners of the boss turned about its middle."""
    c, s = cos(radians(angle)), sin(radians(angle))
    return [n for a, b in ((-5, -4), (5, -4), (5, 4), (-5, 4)) for n in (x + a * c - b * s, y + a * s + b * c)]


MOVE = [
    case('move_top_tilted', 'The top of a block turns about a line through its middle.', [PLATE], [[5, 5, 10]],
         [tilted(15)], edit='move', move=spin((20, 0, 10), (0, 1, 0), 15), formula=12000),
    case('move_side_tilted', 'The side of a drilled block turns: top and bottom follow, the hole stays.', DRILLED,
         [[40, 5, 5]], [['add', 'prism', 1, 0, 30, 0, 0, 0, 40 - 5 * tan(radians(20)), 10, 40 + 5 * tan(radians(20)), 10, 0],
                        hole(15, 12, 4)], edit='move', move=spin((40, 0, 5), (0, 1, 0), 20)),
    case('move_hole', 'A hole goes elsewhere in its plate.', DRILLED, [[19, 12, 5]], [PLATE, hole(27, 18, 4)],
         edit='move', move=shift(12, 6, 0), formula=12000 - 160 * pi),
    case('move_hole_tilted', 'A hole turns about its middle: its borders become ellipses.', DRILLED, [[19, 12, 5]],
         [PLATE, ['cut', 'pin', 15 - 20 * sin(radians(25)), 12, 5 - 20 * cos(radians(25)), sin(radians(25)), 0,
                  cos(radians(25)), 4, 4, 40]], edit='move', move=spin((15, 12, 5), (0, 1, 0), 25)),
    case('move_hole_over_the_side', 'A hole goes across the side of the plate and is open there.', DRILLED, [[19, 12, 5]],
         [PLATE, hole(38, 12, 4)], edit='move', move=shift(23, 0, 0)),
    case('move_pocket', 'A pocket with all its faces, deeper at the same time.', [PLATE, POCKET], IN_POCKET,
         [PLATE, ['cut', 'box', 25, 12, 2, 10, 8, 10]], edit='move', move=shift(19, 4, -2), formula=12000 - 640),
    case('move_boss_over_the_side', 'A square boss goes partly over the side of the plate and hangs there.',
         [PLATE, BOSS], ON_BOSS, [PLATE, ['add', 'box', 34, 8, 10, 10, 8, 5]], edit='move', move=shift(28, 0, 0),
         formula=12400),
    case('move_boss_onto_a_pin', 'A boss goes onto a pin beside it: both become one.',
         [PLATE, BOSS, ['add', 'pin', 28, 12, 10, *UP, 4, 4, 9]], ON_BOSS,
         [PLATE, ['add', 'box', 20, 8, 10, 10, 8, 5], ['add', 'pin', 28, 12, 10, *UP, 4, 4, 9]], edit='move',
         move=shift(14, 0, 0)),
    case('move_hole_into_a_pocket', 'A hole goes into the pocket beside it.', [PLATE, POCKET, hole(28, 12, 3)],
         [[31, 12, 5]], [PLATE, POCKET, hole(15, 12, 3)], edit='move', move=shift(-13, 0, 0)),
    case('move_boss_turned', 'A square boss turns by 30 degrees about its middle.', [PLATE, BOSS], ON_BOSS,
         [PLATE, ['add', 'prism', 2, 9, 6, *square(11, 12, 30)]], edit='move', move=spin((11, 12, 0), UP, 30),
         formula=12400, scad='', no_scad='OpenSCAD rounds corners that no short number has, and points on the faces '
         'beside them then lie 0.000015 mm off'),
    case('move_stepped_hole', 'A hole with a countersink goes as one.',
         [PLATE, hole(15, 12, 3), ['cut', 'pin', 15, 12, 7, *UP, 3, 6, 3]], [[12, 12, 3], [19.5, 12, 8.5]],
         [PLATE, hole(26, 18, 3), ['cut', 'pin', 26, 18, 7, *UP, 3, 6, 3]], edit='move', move=shift(11, 6, 0),
         formula=12000 - pi * (63 + 63)),
    case('move_boss_with_foot', 'A round boss with a rounded foot: the rounding follows.',
         [PLATE, ['add', 'pin', 12, 12, 10, *UP, 4, 4, 9], ['round', 'edges', 2, 16, 12, 10]],
         [[16, 12, 15], [12, 12, 19]],
         [PLATE, ['add', 'pin', 26, 17, 10, *UP, 4, 4, 9], ['round', 'edges', 2, 30, 17, 10]], edit='move',
         move=shift(14, 5, 0),
         formula=12000 + 144 * pi + 2 * pi * (4 * 5 - pi * (6 - 8 / (3 * pi)))),
    case('move_step', 'The wall between two steps goes sideways.', [STAIRS], [[15, 5, 10]],
         [['add', 'prism', 1, 0, 20, 0, 0, 0, 30, 6, 30, 6, 22, 14, 22, 14, 0]], edit='move', move=shift(7, 0, 0),
         formula=20 * (22 * 14 + 8 * 6)),
    case('move_on_a_slope', 'A square post on a slanted face goes uphill: its foot follows the slope.',
         [tilted(15), ['add', 'box', 24, 10, 5, 6, 6, 20]], [[27, 13, 25], [24, 13, 20], [30, 13, 20], [27, 10, 20], [27, 16, 20]],
         [tilted(15), ['add', 'box', 9, 10, 5, 6, 6, 20]], edit='move', move=shift(-15, 0, 0)),
]

FAR = ['add', 'box', 10000, -8000, 3000, 40, 30, 10]
HUGE = ['add', 'box', 0, 0, 0, 500, 300, 200]


def far_hole(x):
    return ['cut', 'pin', x, -7988, 2995, *UP, 4, 4, 20]


MOVE += [
    case('move_far_away', 'A hole ten metres from the origin goes elsewhere.', [FAR, far_hole(10015)],
         [[10019, -7988, 3005]], [FAR, far_hole(10027)], edit='move', move=shift(12, 0, 0), formula=12000 - 160 * pi,
         scad='', no_scad='OpenSCAD writes places ten metres away with six digits, so round ones lie 0.02 mm off'),
    case('move_tiny', 'A tiny boss on a body of half a metre goes a hundredth of a millimetre.',
         [HUGE, ['add', 'box', 5, 5, 200, 0.5, 0.5, 0.1]],
         [[5.25, 5.25, 200.1], [5, 5.25, 200.05], [5.5, 5.25, 200.05], [5.25, 5, 200.05], [5.25, 5.5, 200.05]],
         [HUGE, ['add', 'box', 5.01, 5, 200, 0.5, 0.5, 0.1]], edit='move', move=shift(0.01, 0, 0),
         formula=30000000 + 0.025),
]

TALL = ['add', 'box', 0, 0, 0, 40, 30, 60]
REPLACE = [
    case('replace_by_a_plane', 'The top of a block becomes a slanted plane.', [PLATE], [[5, 5, 10]],
         [['add', 'prism', 1, 0, 30, 0, 0, 0, 40, 8, 40, 16, 0]], edit='replace', target=['plane', 0, 0, 16, 1, 0, 5],
         formula=14400),
    case('replace_drilled', 'A slanted plane on a drilled block: the hole ends in it.', DRILLED, [[1, 1, 10]],
         [['add', 'prism', 1, 0, 30, 0, 0, 0, 40, 10, 40, 18, 0], ['cut', 'pin', 15, 12, -5, *UP, 4, 4, 40]],
         edit='replace',
         target=['plane', 0, 0, 18, 1, 0, 5], formula=30 * 40 * 14 - 16 * pi * 15),
    case('replace_by_a_cylinder', 'The top becomes a part of a lying cylinder.', [PLATE], [[5, 5, 10]],
         [TALL, ['common', 'pin', 20, -1, -20, 0, 1, 0, 35, 35, 40]], edit='replace',
         target=['pin', 20, 0, -20, 0, 1, 0, 35, 35, 1], scad=under_an_arc(20, -20, 35, False)),
    case('replace_by_a_hollow', 'The top becomes hollow: a cylinder from above.', [PLATE], [[5, 5, 10]],
         [['add', 'box', 0, 0, 0, 40, 30, 20], ['cut', 'pin', 20, -1, 30, 0, 1, 0, 25, 25, 40]], edit='replace',
         target=['pin', 20, 0, 30, 0, 1, 0, 25, 25, 1], scad=under_an_arc(20, 30, 25, True)),
    case('replace_by_a_ball', 'The top becomes a part of a ball.', [PLATE], [[5, 5, 10]],
         [TALL, ['common', 'ball', 20, 15, -30, 45]], edit='replace', target=['ball', 20, 15, -30, 45], scad=UNDER_A_BALL),
    case('replace_wall_by_a_cone', 'The wall of a hole becomes a cone.', DRILLED, [[19, 12, 5]],
         [PLATE, ['cut', 'pin', 15, 12, 0, *UP, 3, 6, 10]], edit='replace', target=['pin', 15, 12, 0, *UP, 3, 6, 10],
         formula=12000 - pi * 10 / 3 * (9 + 18 + 36)),
    case('replace_by_a_face', 'The low step gets the plane of the high one: the wall between them goes.', [STAIRS],
         [[25, 5, 6], [15, 5, 10]], [['add', 'box', 0, 0, 0, 30, 20, 14]], edit='replace', target=['face', 5, 5, 14],
         formula=8400),
    case('replace_steps', 'Three faces of a stair become one slope.', [STAIRS], [[25, 5, 6], [15, 5, 10], [5, 5, 14]],
         [['add', 'prism', 1, 0, 20, 0, 0, 0, 30, 5, 30, 20, 0]], edit='replace', target=['plane', 0, 0, 20, 1, 0, 2],
         formula=7500),
    case('replace_far_away', 'A slanted plane ten metres from the origin.', [FAR], [[10005, -7995, 3010]],
         [['add', 'prism', 1, -8000, 30, 3000, 10000, 3000, 10040, 3008, 10040, 3016, 10000]], edit='replace',
         target=['plane', 10000, -8000, 3016, 1, 0, 5], formula=14400),
    case('replace_tangent', 'The top becomes half a cylinder that only touches two of the walls.', [PLATE], [[5, 5, 10]],
         [PLATE, ['add', 'pin', 20, 0, 10, 0, 1, 0, 20, 20, 30], ['cut', 'box', -1, -1, -30, 60, 60, 30]], edit='replace',
         target=['pin', 20, 0, 10, 0, 1, 0, 20, 20, 1], formula=12000 + 6000 * pi),
    case('replace_by_a_roof', 'The top becomes a surface body of two slopes.', [PLATE], [[5, 5, 10]],
         [['add', 'prism', 1, 0, 30, 0, 0, 0, 40, 8, 40, 20, 20, 8, 0]], edit='replace',
         target=['sheet', -10, 2, 20, 20, 50, 2], formula=30 * 40 * 14),
    case('replace_by_a_gutter', 'The top becomes a surface body with an inner edge, below the old face.', [PLATE],
         [[5, 5, 10]], [['add', 'prism', 1, 0, 30, 0, 0, 0, 40, 9, 40, 4, 25, 9, 0]], edit='replace',
         target=['sheet', -25, 14, 25, 4, 55, 14], formula=30 * 260),
    case('replace_pin_end', 'The end of a pin becomes a ball: the cylinder goes on to it.',
         [['add', 'pin', 0, 0, 0, *UP, 6, 6, 10]], [[0, 0, 10]],
         [['add', 'pin', 0, 0, 0, *UP, 6, 6, 30], ['common', 'ball', 0, 0, 6, 10]], edit='replace',
         target=['ball', 0, 0, 6, 10], formula=pi * 36 * 14 + pi * 2 * (108 + 4) / 6, scad=DOME),
]


def gone(name, why, before, faces, after, **more):
    return case(name, why, before, faces, after, edit='delete', own=more.pop('own', without), **more)


LETTER = ['prism', 2, 7, 6, 6, 6, 18, 6, 18, 9, 9, 9, 9, 14, 16, 14, 16, 17, 9, 17, 9, 21, 18, 21, 18, 24, 6, 24]
IN_LETTER = [[7, 7, 7], [7, 6, 8], [18, 7, 8], [12, 9, 8], [9, 12, 8], [12, 14, 8], [16, 15, 8], [12, 17, 8], [9, 19, 8],
             [12, 21, 8], [18, 23, 8], [12, 24, 8], [6, 15, 8]]


DELETE = [
    gone('delete_hole', 'A round hole is closed.', DRILLED, [[19, 12, 5]], [PLATE], formula=12000),
    gone('delete_pocket', 'A pocket with its floor is closed.', [PLATE, POCKET], IN_POCKET, [PLATE], formula=12000),
    gone('delete_boss', 'A boss goes.', [PLATE, BOSS], ON_BOSS, [PLATE], formula=12000),
    gone('delete_stepped_hole', 'A hole with a countersink: two faces that only close together.',
         [PLATE, hole(15, 12, 3), ['cut', 'pin', 15, 12, 7, *UP, 3, 6, 3]], [[12, 12, 3], [19.5, 12, 8.5]], [PLATE],
         formula=12000),
    gone('delete_letter', 'An engraved letter of thirteen faces.', [PLATE, ['cut', *LETTER]], IN_LETTER, [PLATE],
         formula=12000),
    gone('delete_raised_letter', 'A raised letter.', [PLATE, ['add', *LETTER]], [[x, y, 13 if z == 7 else 11] for x, y, z in IN_LETTER],
         [PLATE], formula=12000),
    gone('delete_slot', 'A slot across the whole plate divides its top: both parts become one face again.',
         [PLATE, ['cut', 'box', 15, -1, 6, 6, 32, 10]], [[16, 5, 6], [15, 5, 8], [21, 5, 8]], [PLATE], formula=12000),
    gone('delete_notch', 'A notch in an edge: two faces and their edge are whole again.',
         [PLATE, ['cut', 'box', 10, -1, 6, 8, 5, 10]], [[12, 2, 6], [10, 2, 8], [18, 2, 8], [12, 4, 8]], [PLATE],
         formula=12000),
    gone('delete_corner_notch', 'A notch in a corner: three faces meet in it again.',
         [PLATE, ['cut', 'box', 30, 20, 6, 20, 20, 10]], [[35, 25, 6], [30, 25, 8], [35, 20, 8]], [PLATE], formula=12000),
    gone('delete_hole_in_a_pin', 'A hole across a pin: the round face is closed on both sides.',
         [['add', 'pin', 0, 0, 0, *UP, 10, 10, 30], ['cut', 'pin', -20, 0, 15, 1, 0, 0, 3, 3, 40]], [[0, 0, 18]],
         [['add', 'pin', 0, 0, 0, *UP, 10, 10, 30]], formula=3000 * pi),
    gone('delete_hollow', 'A hollow inside of a block is filled.', [PLATE, ['cut', 'box', 10, 10, 3, 8, 8, 4]],
         [[11, 11, 3], [11, 11, 7], [10, 11, 5], [18, 11, 5], [11, 10, 5], [11, 18, 5]], [PLATE], formula=12000,
         own=lambda p: build(p.after)),
    gone('delete_on_a_slope', 'A post on the ridge of a roof stands on two faces, and both close below it.',
         [['add', 'prism', 1, 0, 30, 0, 0, 0, 40, 8, 40, 20, 20, 8, 0], ['add', 'box', 16, 10, 10, 9, 8, 20]],
         [[20, 14, 30], [16, 14, 25], [25, 14, 25], [20, 10, 25], [20, 18, 25]],
         [['add', 'prism', 1, 0, 30, 0, 0, 0, 40, 8, 40, 20, 20, 8, 0]], formula=30 * 40 * 14),
    gone('delete_step', 'The upper step of a stair goes: the lower one goes on to the wall.', [STAIRS],
         [[5, 5, 14], [15, 5, 10]], [['add', 'box', 0, 0, 0, 30, 20, 6]], formula=3600),
    gone('delete_pocket_floor', 'The floor of a pocket alone: its walls go on through the plate.', [PLATE, POCKET],
         [[7, 9, 4]], [PLATE, ['cut', 'box', 6, 8, -1, 10, 8, 12]], formula=11200),
    gone('delete_blind_end', 'The flat end of a blind hole alone: the hole goes through.',
         [PLATE, ['cut', 'pin', 15, 12, 4, *UP, 4, 4, 10]], [[15, 12, 4]], DRILLED, formula=12000 - 160 * pi),
    gone('delete_far_away', 'A hole ten metres from the origin.', [FAR, far_hole(10015)], [[10019, -7988, 3005]], [FAR],
         formula=12000),
    gone('delete_tiny', 'A tiny boss on a body of half a metre.', [HUGE, ['add', 'box', 5, 5, 200, 0.5, 0.5, 0.01]],
         [[5.25, 5.25, 200.01], [5, 5.25, 200.005], [5.5, 5.25, 200.005], [5.25, 5, 200.005], [5.25, 5.5, 200.005]],
         [HUGE], formula=30000000),
    gone('delete_top', 'The top of a block alone: its walls are parallel.', [PLATE], [[5, 5, 10]], None, refused=True),
]


def bevelled(*places, size=2):
    return ['bevel', 'edges', size, *[n for p in places for n in p]]


def on_edge(p, out, r=2):
    """The middle of a rounding of this radius at an edge with these two directions out of the body."""
    return [x - r * d + r * sqrt(0.5) * d for x, d in zip(p, out)]


ALL_ROUND = ['round']
SHARP = [
    gone('sharp_rounding', 'The rounding of one edge goes.', [PLATE, ['round', 'edges', 3, 40, 15, 10]],
         [on_edge([40, 15, 10], [1, 0, 1], 3)], [PLATE], formula=12000),
    gone('sharp_inner_rounding', 'The rounding of an inner edge goes.', [SHELF, ['round', 'edges', 4, 10, 10, 6]],
         [[14 - 4 * sqrt(0.5), 10, 10 - 4 * sqrt(0.5)]], [SHELF], formula=6400),
    gone('sharp_top_rounding', 'The four roundings around the top go, with the corners where they meet.',
         [PLATE, ['round', 'edges', 2, *corners([40, 30, 10], 10)]], ALL_ROUND, [PLATE], formula=12000),
    gone('sharp_all_roundings', 'All roundings of a block go, with their corners.',
         [PLATE, ['round', 'edges', 2, *corners([40, 30, 10])]], ALL_ROUND, [PLATE], formula=12000),
    gone('sharp_corner', 'Three roundings and the ball in their corner go.',
         [PLATE, ['round', 'edges', 2, 40, 15, 10, 20, 30, 10, 40, 30, 5]], ALL_ROUND, [PLATE], formula=12000),
    gone('sharp_rim', 'The rounded rim of a hole goes.', [*DRILLED, ['round', 'edges', 1, 19, 12, 10]], ALL_ROUND,
         DRILLED, keep=[[11, 12, 3]], formula=12000 - 160 * pi),
    gone('sharp_bevel', 'The bevel of one edge goes.', [PLATE, bevelled([40, 15, 10])], [[39, 15, 9]], [PLATE],
         formula=12000),
    gone('sharp_all_bevels', 'All bevels of a block go.', [PLATE, ['bevel', 'edges', 2, *corners([40, 30, 10])]], ALL_ROUND,
         [PLATE], formula=12000),
    gone('sharp_top_bevel', 'A bevel around the top goes: it closes on itself.',
         [PLATE, ['bevel', 'edges', 2, *corners([40, 30, 10], 10)]], ALL_ROUND, [PLATE], formula=12000),
    gone('sharp_cut_corner', 'A corner that was cut off grows again.',
         [PLATE, ['cut', 'prism', 2, 3, 20, 30, 31, 41, 20, 41, 31]], [[35.5, 25.5, 6], [39, 29, 3]], [PLATE], formula=12000),
    gone('sharp_pin_bevel', 'The bevel at the end of a pin, a part of a cone, goes.',
         [['add', 'pin', 0, 0, 0, *UP, 10, 10, 20], ['bevel', 'edges', 2, 10, 0, 20]], [[9, 0, 19]],
         [['add', 'pin', 0, 0, 0, *UP, 10, 10, 20]], formula=2000 * pi),
    gone('sharp_slanted_ends', 'A rounding between two slanted ends goes.',
         [['add', 'prism', 0, 0, 40, 0, 0, 30, 0, 24, 10, 6, 10], ['round', 'edges', 3, 40, 15, 10]],
         [on_edge([40, 15, 10], [1, 0, 1], 3)], [['add', 'prism', 0, 0, 40, 0, 0, 30, 0, 24, 10, 6, 10]],
         formula=40 * 240),
    gone('sharp_two_sizes', 'Two bevels of different sizes at opposite edges go together.',
         [PLATE, bevelled([40, 15, 10]), bevelled([0, 15, 10], size=5)], ALL_ROUND, [PLATE], formula=12000),
    gone('sharp_tiny', 'A rounding of a hundredth of a millimetre.', [PLATE, ['round', 'edges', 0.01, 40, 15, 10]],
         [on_edge([40, 15, 10], [1, 0, 1], 0.01)], [PLATE], formula=12000),
    gone('sharp_far_away', 'A rounding ten metres from the origin.', [FAR, ['round', 'edges', 3, 10040, -7985, 3010]],
         [on_edge([10040, -7985, 3010], [1, 0, 1], 3)], [FAR], formula=12000),
    gone('sharp_half', 'Half of a rounded block: the round end between parallel walls cannot close.',
         [PLATE, ['add', 'pin', 40, 15, 0, *UP, 15, 15, 10]], [[55, 15, 5]], None, refused=True),
]

def left(name, why, before, faces, area):
    return case(name, why, before, faces, before, edit='open', own=opened, formula={'area': area}, scad='',
                no_scad='OpenSCAD has no surface bodies')


BLOCK = 2 * (1200 + 400 + 300)
OPEN = [
    left('open_top', 'A block without its top is an open box.', [PLATE], [[5, 5, 10]], BLOCK - 1200),
    left('open_tube', 'A block without two opposite faces is a tube.', [PLATE], [[0, 5, 5], [40, 5, 5]], BLOCK - 600),
    left('open_one_face', 'Five faces go, one is left.', [PLATE],
         [[5, 5, 10], [5, 5, 0], [40, 5, 5], [0, 5, 5], [5, 0, 5]], 400),
    left('open_hole', 'The wall of a hole goes: the holes in top and bottom stay.', DRILLED, [[19, 12, 5]], BLOCK - 32 * pi),
    left('open_drilled_top', 'The face with a hole goes, and the wall of the hole stays.', DRILLED, [[1, 1, 10]],
         BLOCK - 1200 - 16 * pi + 80 * pi),
    left('open_pocket_floor', 'The floor of a pocket goes.', [PLATE, POCKET], [[7, 9, 4]], BLOCK - 80 + 2 * 6 * 18),
    left('open_rounding', 'A rounding goes and leaves a gap between its neighbours.',
         [PLATE, ['round', 'edges', 3, 40, 15, 10]], [on_edge([40, 15, 10], [1, 0, 1], 3)],
         BLOCK - 2 * 3 * 30 - 2 * (9 - 9 * pi / 4)),
    left('open_pin', 'A cylinder without its two ends: one round face with two borders.',
         [['add', 'pin', 0, 0, 0, *UP, 10, 10, 20]], [[0, 0, 0], [0, 0, 20]], 400 * pi),
    left('open_apart', 'What is left hangs together nowhere: top and bottom.', [PLATE],
         [[0, 5, 5], [40, 5, 5], [5, 0, 5], [5, 30, 5]], 2400),
    left('open_tiny', 'A tiny face on a large body.',
         [['add', 'box', 0, 0, 0, 500, 300, 200], ['add', 'box', 5, 5, 200, 0.5, 0.5, 0.01]], [[5.25, 5.25, 200.01]],
         620000 + 0.02 - 0.25),
    left('open_far', 'A block ten metres from the origin.', [['add', 'box', 10000, -8000, 3000, 40, 30, 10]],
         [[10005, -7995, 3010]], BLOCK - 1200),
]

CASES = OPEN + PUSH + ROUND_FACES + FREE + MOVE + REPLACE + DELETE + SHARP
