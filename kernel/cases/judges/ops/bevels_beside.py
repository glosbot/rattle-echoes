# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Bevels beside faces that bend away from the edge: half a cylinder, a disc with a flat cone, rims under a ball, a torus.

Distances go straight from the edge to the place on the face; the angle is against the direction in which the first face
leaves the edge. Volumes come from the cross-section: the triangle of the edge and both contacts and the pieces between
chord and arc, along the edge or, by Pappus, around the axis.
"""
import math
from math import asin, atan2, cos, pi, radians, sin, sqrt, tan

from judge import Case
from occt import box, common, cut, cylinder, done, edges, faces, near, revolve, sphere

try:
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
    from OCP.BRepFilletAPI import BRepFilletAPI_MakeChamfer
    from OCP.GC import GC_MakeArcOfCircle
    from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE
    from OCP.TopExp import TopExp
    from OCP.TopTools import TopTools_IndexedDataMapOfShapeListOfShape
    from OCP.TopoDS import TopoDS
    from OCP.gp import gp_Pnt
except ImportError:
    pass


def beside(body, edge, wanted):
    """The face next to the edge that `wanted` picks: a face of OpenCascade."""
    owners = TopTools_IndexedDataMapOfShapeListOfShape()
    TopExp.MapShapesAndUniqueAncestors_s(body, TopAbs_EDGE, TopAbs_FACE, owners)
    picked = faces(body, wanted)
    for face in picked:
        for k in range(1, owners.Extent() + 1):
            if owners.FindKey(k).IsSame(edge) and any(TopoDS.Face_s(f).IsSame(face) for f in owners.FindFromIndex(k)):
                return face
    raise ValueError('no such face beside the edge')


def occ_chamfer(body, chosen, kind, size, first=None):
    """`kind`: equal, two or angle; `first` picks the face of the first distance."""
    maker = BRepFilletAPI_MakeChamfer(body)
    for edge in chosen:
        if kind == 'equal':
            maker.Add(float(size[0]), edge)
        elif kind == 'two':
            maker.Add(float(size[0]), float(size[1]), edge, beside(body, edge, first))
        else:
            maker.AddDA(float(size[0]), radians(size[1]), edge, beside(body, edge, first))
    return done(maker, 'chamfer')


# ---- half a cylinder: the straight edge at x = R between the flat face y = 0 and the round wall ----

def contacts(R, kind, size, first):
    """Where the bevel ends: on the flat face, and on the wall, in the plane across the edge."""
    size = list(size) if isinstance(size, (list, tuple)) else [size]

    def wall(chord):
        turn = 2 * asin(chord / (2 * R))
        return (R * cos(turn), R * sin(turn))
    if kind == 'equal':
        return (R - size[0], 0.0), wall(size[0])
    if kind == 'two':
        flat, round_ = (size[0], size[1]) if first == 'flat' else (size[1], size[0])
        return (R - flat, 0.0), wall(round_)
    d, a = size[0], radians(size[1])
    if first == 'flat':
        # from (R - d, 0) at the angle a to the flat face, up to the circle
        x, u, w = R - d, cos(a), sin(a)
        t = -x * u + sqrt((x * u) ** 2 + R * R - x * x)
        return (x, 0.0), (x + u * t, w * t)
    # from the wall at the angle a to the direction in which the wall leaves the edge, down to the flat face
    q = wall(d)
    return (q[0] - q[1] * tan(a), 0.0), q


def removed(R, flat, on_wall):
    """The cross-section that the bevel takes: a triangle and the piece between chord and arc."""
    turn = atan2(on_wall[1], on_wall[0])
    triangle = (R - flat[0]) * on_wall[1] / 2
    return triangle + R * R * (turn - sin(turn)) / 2


def half_body(p):
    R, H = p.radius, p.height
    return common(cylinder(R, H), box((2 * R, R, H), (-R, 0, 0)))


def half_occ(p):
    R = p.radius
    body = half_body(p)
    edge = edges(body, lambda x, y, z: near(x, R) and near(y, 0))
    first = (lambda x, y, z: near(y, 0)) if p.first == 'flat' else (lambda x, y, z: y > 1 and z > 0.5 and z < 7.5)
    return occ_chamfer(body, edge, p.kind, p.size, first)


def half_volume(p):
    flat, wall = contacts(p.radius, p.kind, p.size, p.first)
    return p.height * (pi * p.radius ** 2 / 2 - removed(p.radius, flat, wall))


def half_formula(p):
    return {'volume': half_volume(p), 'bodies': 1, 'faces': 5}


def half_scad(given):
    """The half disc without the piece that the chord takes: its arc ends at the contact on the wall."""
    from types import SimpleNamespace
    p = SimpleNamespace(**given)

    def text():
        flat, wall = contacts(p.radius, p.kind, p.size, p.first)
        start = math.degrees(atan2(wall[1], wall[0]))
        return ('R = %r; a = %r; n = $fn; linear_extrude(%r) polygon(concat([[%r, 0]], '
                '[for (k = [0:n]) let(t = a + (180 - a) * k / n) [R * cos(t), R * sin(t)]]));'
                % (p.radius, start, p.height, flat[0]))
    return text


def half(name, why, kind, size, first='flat', flat_faces=5, **more):
    given = dict(radius=10.0, height=8.0, kind=kind, size=[float(x) for x in size], first=first)
    return Case(name, why, given, occt=None if 'no_occt' in more else half_occ, scad=half_scad(given), formula=lambda p: dict(half_formula(p), faces=flat_faces),
                **more)


# ---- turned bodies: a rim between two faces of which one bends ----

def arc_points(centre, r, start, end, n):
    return [(centre[0] + r * cos(start + (end - start) * k / n), centre[1] + r * sin(start + (end - start) * k / n))
            for k in range(n + 1)]


def volume_of(outline):
    """The volume of a closed outline [(r, z), ...] around the axis r = 0, counterclockwise."""
    total = 0.0
    for (r, z), (s, w) in zip(outline, outline[1:] + outline[:1]):
        total += (w - z) * (r * r + r * s + s * s) / 3
    return pi * total


def meet_circle(E, centre, r, chord, turn):
    """The place on the circle that lies the chord away from E, going the way `turn` (+1 or -1) around the centre."""
    at = atan2(E[1] - centre[1], E[0] - centre[0])
    return at + turn * 2 * asin(chord / (2 * r))


def point(centre, r, t):
    return (centre[0] + r * cos(t), centre[1] + r * sin(t))


def turned_shape(pieces):
    """A solid from the outline in the plane (r, z): pieces are ('line', a, b) or ('arc', a, middle, b)."""
    def spot(q):
        return gp_Pnt(float(q[0]), 0.0, float(q[1]))
    wire = BRepBuilderAPI_MakeWire()
    for piece in pieces:
        if piece[0] == 'line':
            wire.Add(BRepBuilderAPI_MakeEdge(spot(piece[1]), spot(piece[2])).Edge())
        else:
            curve = GC_MakeArcOfCircle(spot(piece[1]), spot(piece[2]), spot(piece[3])).Value()
            wire.Add(BRepBuilderAPI_MakeEdge(curve).Edge())
    return revolve(BRepBuilderAPI_MakeFace(wire.Wire(), True).Face())


def turn_scad(outline_text):
    return 'n = $fn; rotate_extrude() polygon(%s);' % outline_text


def points_text(points):
    return '[%s]' % ', '.join('[%r, %r]' % (float(a), float(b)) for a, b in points)


def arc_text(centre, r, start, end):
    """OpenSCAD points of an arc from `start` to `end` in degrees, with as many as `n` says."""
    return ('[for (k = [0:n]) let(t = %r + (%r) * k / n) [%r + %r * cos(t), %r + %r * sin(t)]]'
            % (math.degrees(start), math.degrees(end - start), centre[0], r, centre[1], r))


# a flat cone on a disc of radius 12 and height 5
def cone_occ(p):
    b = radians(p.lean)
    R, H = 12.0, 5.0
    body = turned_shape([('line', (0, 0), (R, 0)), ('line', (R, 0), (R, H)), ('line', (R, H), (0, H + R * tan(b))),
                         ('line', (0, H + R * tan(b)), (0, 0))])
    return occ_chamfer(body, edges(body, lambda x, y, z: near(z, H)), 'equal', [p.size])


def cone_outline(p):
    b, a, R, H = radians(p.lean), p.size, 12.0, 5.0
    return [(0, 0), (R, 0), (R, H - a), (R - a * cos(b), H + a * sin(b)), (0, H + R * tan(b))]


def cone_formula(p):
    return {'volume': volume_of(cone_outline(p)), 'bodies': 1, 'faces': 4, 'edges': 3}


def cone_case(name, why, lean, size=1.0):
    given = dict(lean=lean, size=size)
    from types import SimpleNamespace
    return Case(name, why, given, occt=cone_occ, scad=turn_scad(points_text(cone_outline(SimpleNamespace(**given)))),
                formula=cone_formula)


# the rim of a cylinder under a sphere cap: the cylinder of radius 10 up to z = 8, the ball around (0, 0, 2) over it
def cap_parts(a):
    R, H, z = 10.0, 8.0, 2.0
    r = math.hypot(R, H - z)
    centre = (0.0, z)
    t = meet_circle((R, H), centre, r, a, 1)
    return R, H, centre, r, t


def cap_occ(p):
    R, H, centre, r, _ = cap_parts(p.size)
    top = centre[1] + r
    body = turned_shape([('line', (0, 0), (R, 0)), ('line', (R, 0), (R, H)),
                         ('arc', (R, H), point(centre, r, (atan2(H - centre[1], R) + pi / 2) / 2), (0, top)),
                         ('line', (0, top), (0, 0))])
    return occ_chamfer(body, edges(body, lambda x, y, z: near(z, H)), 'equal', [p.size])


def cap_outline(p, n=4000):
    R, H, centre, r, t = cap_parts(p.size)
    return [(0, 0), (R, 0), (R, H - p.size)] + arc_points(centre, r, t, pi / 2, n)


def cap_text(p):
    R, H, centre, r, t = cap_parts(p.size)
    return 'concat([[0, 0], [%r, 0], [%r, %r]], %s)' % (R, R, H - p.size, arc_text(centre, r, t, pi / 2))


# the same under a torus: the ring around (6, 2) with the radius 5 goes from (10, 5) up to (6, 7)
def ring_parts(a):
    R, H, centre, r = 10.0, 5.0, (6.0, 2.0), 5.0
    return R, H, centre, r, meet_circle((R, H), centre, r, a, 1)


def ring_occ(p):
    R, H, centre, r, _ = ring_parts(p.size)
    body = turned_shape([('line', (0, 0), (R, 0)), ('line', (R, 0), (R, H)),
                         ('arc', (R, H), point(centre, r, (atan2(3, 4) + pi / 2) / 2), (6.0, 7.0)),
                         ('line', (6.0, 7.0), (0, 7.0)), ('line', (0, 7.0), (0, 0))])
    return occ_chamfer(body, edges(body, lambda x, y, z: near(z, H)), 'equal', [p.size])


def ring_outline(p, n=4000):
    R, H, centre, r, t = ring_parts(p.size)
    return [(0, 0), (R, 0), (R, H - p.size)] + arc_points(centre, r, t, pi / 2, n) + [(0, 7.0)]


def ring_text(p):
    R, H, centre, r, t = ring_parts(p.size)
    return 'concat([[0, 0], [%r, 0], [%r, %r]], %s, [[0, 7]])' % (R, R, H - p.size, arc_text(centre, r, t, pi / 2))


# a ball of radius 10 with a hole of radius 4 along the axis, both rims bevelled
def ball_parts(a):
    R, r = 10.0, 4.0
    h = sqrt(R * R - r * r)
    t = meet_circle((r, h), (0.0, 0.0), R, a, -1)
    return R, r, h, t


def ball_occ(p):
    R, r, h, _ = ball_parts(p.size)
    body = cut(sphere(R), cylinder(r, 30, (0, 0, -15)))
    rims = edges(body, lambda x, y, z: near(abs(z), h, 1e-4) and abs(math.hypot(x, y) - r) < 1e-4)
    return occ_chamfer(body, rims, 'equal', [p.size])


def ball_outline(p, n=4000):
    R, r, h, t = ball_parts(p.size)
    return [(r, -h + p.size)] + arc_points((0, 0), R, -t, t, n) + [(r, h - p.size)]


def ball_text(p):
    R, r, h, t = ball_parts(p.size)
    return 'concat([[%r, %r]], %s, [[%r, %r]])' % (r, -h + p.size, arc_text((0, 0), R, -t, t), r, h - p.size)


def rim(name, why, occ, outline, text, size, faces_, edges_):
    from types import SimpleNamespace
    given = dict(size=size)
    p = SimpleNamespace(**given)
    return Case(name, why, given, occt=occ, scad=turn_scad(text(p)),
                formula=lambda q: {'volume': volume_of(outline(q)), 'bodies': 1, 'faces': faces_, 'edges': edges_})


CASES = [
    half('equal', 'Equal distances on the flat face and on the round wall of half a cylinder.', 'equal', [2.0]),
    half('two_flat', '2 mm on the flat face, 3 mm on the round wall.', 'two', [2.0, 3.0]),
    half('two_round', '2 mm on the round wall, 3 mm on the flat face.', 'two', [2.0, 3.0], 'round'),
    half('angle_flat', '2 mm on the flat face and 35 degrees from it.', 'angle', [2.0, 35.0]),
    half('angle_round', '2 mm on the round wall and 35 degrees from the way it leaves the edge.', 'angle', [2.0, 35.0],
         'round'),
    half('wide', 'A bevel far into both faces.', 'equal', [9.0]),
    half('flat_all_but', 'The flat face used up all but 0.00001 mm.', 'two', [19.99999, 2.0],
         no_occt='OpenCascade gives an invalid shape with a face 0.00001 mm wide'),
    half('flat_used_up', 'The flat face used up exactly: the bevel ends on its far edge.', 'two', [20.0, 2.0], flat_faces=4,
         no_occt='OpenCascade does not make a bevel that leaves nothing of a face'),
    Case('flat_beyond', '0.00001 mm beyond the flat face.',
         dict(radius=10.0, height=8.0, kind='two', size=[20.00001, 2.0], first='flat'), occt=half_occ,
         no_scad='refused', refused=True),
    Case('beyond_face', 'A size beyond the face.', dict(radius=10.0, height=8.0, kind='two', size=[22.0, 2.0],
                                                        first='flat'), occt=half_occ, no_scad='refused', refused=True),
    Case('angle_never', 'At 140 degrees from the flat face the bevel never reaches the wall.',
         dict(radius=10.0, height=8.0, kind='angle', size=[2.0, 140.0], first='flat'), occt=half_occ,
         no_scad='refused', refused=True),
    Case('nothing', 'A bevel of 0 mm.', dict(radius=10.0, height=8.0, kind='equal', size=[0.0], first='flat'),
         occt=half_occ, no_scad='refused', refused=True),
    cone_case('cone2', 'A disc whose top is a cone of 2 degrees, almost flat.', 2.0),
    cone_case('cone5', 'The same with 5 degrees.', 5.0),
    cone_case('cone10', 'The same with 10 degrees.', 10.0),
    rim('under_cap', 'The rim of a cylinder under a cap of a ball.', cap_occ, cap_outline, cap_text, 1.5, 4, 3),
    rim('under_torus', 'The rim of a cylinder under a torus.', ring_occ, ring_outline, ring_text, 1.0, 5, 3),
    rim('ball_hole', 'The two rims of a hole through a ball.', ball_occ, ball_outline, ball_text, 1.0, 4, 4),
]
