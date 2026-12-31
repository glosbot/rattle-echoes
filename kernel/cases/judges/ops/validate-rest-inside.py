# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Inside: whether a place of a surface belongs to a face or to a hole in it, and where a point is seen from a solid."""
from math import cos, pi, radians, sin, sqrt

from judge import Case
import occt as o


def vertex(q):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeVertex
    return BRepBuilderAPI_MakeVertex(o.spot(q)).Vertex()


def classify(shape, points, face_at):
    """For each point 1 when it lies on the face that holds `face_at`, else 0."""
    from OCP.TopAbs import TopAbs_FACE
    faces = o.parts(shape, TopAbs_FACE)
    face = min(faces, key=lambda f: o.distance(f, vertex(face_at)))
    return [1 if o.distance(face, vertex(q)) < 1e-7 else 0 for q in points]


def places(shape, points):
    """0 outside, 1 on the skin, 2 inside, as a solid classifier says."""
    from OCP.BRepClass3d import BRepClass3d_SolidClassifier
    from OCP.TopAbs import TopAbs_IN, TopAbs_ON, TopAbs_OUT
    from OCP.gp import gp_Pnt
    found = []
    for q in points:
        c = BRepClass3d_SolidClassifier(shape, gp_Pnt(*q), 1e-7)
        found.append({TopAbs_OUT: 0, TopAbs_ON: 1, TopAbs_IN: 2}[c.State()])
    return found


def case(name, why, given, shape, formula=None, **more):
    def occt(p):
        body = shape(p)
        found = {'face': classify(body, p.points, p.on)}
        if hasattr(p, 'asked'):
            found['places'] = places(body, p.asked)
        return found
    return Case(name, why, given, occt=occt, no_scad='OpenSCAD has no faces and no way to ask about a point',
                formula=formula, **more)


def plate(p):
    a, b, c = p.size
    body = o.box(p.size)
    for x, y, r in p.holes:
        body = o.cut(body, o.cylinder(r, 3 * c, (x, y, -c)))
    x, y, w, h = p.slot
    return o.cut(body, o.box([w, h, 3 * c], (x, y, -c)))


def on_plate(p, q):
    """Whether a point of the plane z = c lies on the top face, with its border."""
    a, b, c = p.size
    x, y = q[0], q[1]
    if not (-1e-9 <= x <= a + 1e-9 and -1e-9 <= y <= b + 1e-9):
        return 0
    for cx, cy, r in p.holes:
        if sqrt((x - cx) ** 2 + (y - cy) ** 2) < r - 1e-9:
            return 0
    sx, sy, w, h = p.slot
    if sx + 1e-9 < x < sx + w - 1e-9 and sy + 1e-9 < y < sy + h - 1e-9:
        return 0
    return 1


def polar(cx, cy, r, angle):
    return [cx + r * cos(radians(angle)), cy + r * sin(radians(angle))]


PLATE_HOLES = [[10, 10, 4], [28, 18, 6]]
PLATE_SLOT = [3, 20, 9, 5]


def plate_points():
    z = 5
    flat = [[1, 1], [20, 3], [39.999, 29.999],        # well inside, and close to a corner
            [0, 0], [40, 30], [40, 12], [17, 0],      # the outer border and its corners
            [-0.001, 5], [20, 30.001], [41, 1],       # just beyond it
            [10, 10], [28, 18], [7, 22],              # in the middle of the holes
            polar(10, 10, 4, 0), polar(10, 10, 4, 137), polar(28, 18, 6, 270),      # the rims of the round holes
            polar(10, 10, 3.999, 30), polar(10, 10, 4.001, 30), polar(28, 18, 5.99, 200), polar(28, 18, 6.01, 200),
            [3, 22], [12, 25], [5, 25], [2.999, 22], [3.001, 22], [7.5, 24.999], [7.5, 25.001]]
    return [[x, y, z] for x, y in flat]


def pin(p):
    """A bar along z with a hole through along x, which its seam crosses, and one along y higher up."""
    body = o.cylinder(p.r, p.h)
    body = o.cut(body, o.cylinder(p.a, 4 * p.r, (-2 * p.r, 0, p.za), (1, 0, 0)))
    return o.cut(body, o.cylinder(p.b, 4 * p.r, (0, -2 * p.r, p.zb), (0, 1, 0)))


def on_pin(p, q):
    """Whether a point of the round wall lies on the face."""
    x, y, z = q
    if not -1e-9 <= z <= p.h + 1e-9:
        return 0
    if y * y + (z - p.za) ** 2 < (p.a - 1e-9) ** 2:
        return 0
    if x * x + (z - p.zb) ** 2 < (p.b - 1e-9) ** 2:
        return 0
    return 1


def wall(r, angle, z):
    return polar(0, 0, r, angle) + [z]


def pin_points():
    r, za, a, zb, b = 10, 12, 4, 24, 3
    q = [wall(r, ang, z) for ang, z in (
        (0, 2), (0, 20), (360 - 1e-7, 2), (180, 20), (37, 5),       # across the seam and elsewhere
        (0, 0), (0, 30), (200, 0), (200, 30),                       # the rims
        (0, za), (0, za + 3.9), (180, za), (90, zb), (270, zb),     # in the holes
        (0, -0.001), (45, 30.001))]
    q += [[sqrt(r * r - y * y), y, za + dz] for y, dz in ((0, a), (0, -a), (a, 0), (-a, 0),        # the rims of the holes
                                                        (0, a + 0.001), (0, a - 0.001), (a - 0.01, 0), (a + 0.01, 0))]
    q += [[x, sqrt(r * r - x * x), zb + dz] for x, dz in ((b, 0), (0, b), (b + 0.001, 0), (b - 0.001, 0))]
    return q


def dome(p):
    """A ball without what is below z = cut."""
    return o.common(o.sphere(p.r), o.box([3 * p.r] * 3, (-1.5 * p.r, -1.5 * p.r, p.cut)))


def ball(r, lon, lat):
    return [r * cos(radians(lat)) * cos(radians(lon)), r * cos(radians(lat)) * sin(radians(lon)), r * sin(radians(lat))]


def dome_points():
    r = 10
    low = -17.457603123722095             # asin(-3 / 10) in degrees
    return [ball(r, a, t) for a, t in ((0, 0), (0, 89.999), (0, 90), (77, 90), (0, 45), (359.9999, 30), (180, 10),
                                       (0, low), (135, low), (0, low - 0.01), (0, low + 0.01), (10, -40), (0, -90))]


def horseshoe(p):
    """A ring without the half where y is below 0: both seams of the ring lie in what is left."""
    return o.common(o.torus(p.major, p.minor), o.box([40, 20, 10], (-20, 0, -5)))


def ring_point(major, minor, around, tube):
    out = major + minor * cos(radians(tube))
    return [out * cos(radians(around)), out * sin(radians(around)), minor * sin(radians(tube))]


def horseshoe_points():
    R, r = 10, 3
    return [ring_point(R, r, a, t) for a, t in ((0, 0), (0, 90), (0, 359.9999), (0, 180), (90, 0), (90, 270),
                                                (179.99, 45), (180, 45), (180.001, 45), (-0.001, 45), (270, 0),
                                                (1e-7, 200), (100, 0))]


def cone_wall(p):
    """A cone with a round hole bored into one side."""
    body = o.cone(p.r, p.s, p.h)
    return o.cut(body, o.cylinder(p.a, 2 * p.r, (0, 0, p.z), (1, 0, 0)))


def cone_points():
    r, s, h, a, z = 10, 4, 20, 3, 8

    def on(angle, height):
        return polar(0, 0, r + (s - r) * height / h, angle) + [height]
    return [on(a_, h_) for a_, h_ in ((0, 1), (0, 18), (0, z), (180, z), (90, 8), (270, 8), (0, 0), (33, 20),
                                      (359.9999, 2), (0, z + 2.9), (0, z + 3.3), (10, z), (25, z), (33, 20.001),
                                      (0, -0.001))]


def asked_plate():
    return [[20, 3, 2.5], [20, 3, 5], [20, 3, 5.001], [10, 10, 2.5], [10, 10, 5], polar(10, 10, 4, 33) + [2],
            [-1e-4, 5, 2], [0, 0, 0], [40, 30, 5], [7, 22, 1], [1, 28, 4.999]]


def asked_pin():
    return [[0, 0, 2], [0, 0, 12], [0, 0, 24], wall(10, 0, 2), wall(10, 0, 12), wall(10, 123, 17), [9.999, 0, 2],
            [10.001, 0, 2], [0, 0, 30], [0, 0, 30.001], [5, 0, 12], [5, 0, 16]]


CASES = [
    case('plate', 'A plate with two round holes and a square one: the top face and its borders, to 0.001 mm.',
         dict(size=[40, 30, 5], holes=PLATE_HOLES, slot=PLATE_SLOT, on=[20, 3, 5], points=plate_points(),
              asked=asked_plate()),
         plate, formula=lambda p: {'face': [on_plate(p, q) for q in p.points]}),
    case('pin', 'The round wall of a bar with two cross holes; the seam of the cylinder runs through one.',
         dict(r=10, h=30, a=4, za=12, b=3, zb=24, on=wall(10, 37, 5), points=pin_points(), asked=asked_pin()),
         pin, formula=lambda p: {'face': [on_pin(p, q) for q in p.points]}),
    case('dome', 'A ball cut off below: the poles, the seam and the rim.',
         dict(r=10, cut=-3, on=[0, 0, 10], points=dome_points(),
              asked=[[0, 0, 0], [0, 0, -3], [0, 0, -3.001], [0, 0, 10], [0, 0, 10.001], ball(10, 0, 0),
                     ball(9.999, 40, 50), ball(10.001, 40, 50), [0, 9, -3]]),
         dome),
    case('horseshoe', 'Half a ring: the seams of a torus go through it.',
         dict(major=10, minor=3, on=ring_point(10, 3, 90, 90), points=horseshoe_points(),
              asked=[ring_point(10, 2.999, 90, 45), ring_point(10, 3.001, 90, 45), [10, 0, 0], [0, -10, 0],
                     [10, 0, 3], [0, 0, 0], [-10, 0, 0]]),
         horseshoe),
    case('cone', 'The wall of a frustum with a blind hole in one side.',
         dict(r=10, s=4, h=20, a=3, z=8, on=polar(0, 0, 8.5, 180) + [5], points=cone_points(),
              asked=[[0, 0, 8], [0, 0, 19.999], [0, 0, 20], [8.5, 0, 8], [-7.6, 0, 8], [6, 0, 8]]),
         cone_wall),
]
