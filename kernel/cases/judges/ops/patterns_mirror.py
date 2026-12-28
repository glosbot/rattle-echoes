# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Mirror: bodies mirrored at a plane, alone or joined with the original in one step."""
from math import acos, atan2, degrees, pi, sqrt

from judge import Case
from occt import box, common, cone, cut, cylinder, extrude, join, mirrored, moved, polygon, sphere, torus

# A body is a list of rows, done one after the other: [what, kind, numbers...].
# what: 0 joins, 1 cuts, 2 keeps the common room.
# kind: 0 box (size, low), 1 cylinder (from, to, r), 2 cone (from, to, r1, r2), 3 prism (low, high, x, y, x, y ...),
#       4 ball (centre, r), 5 torus (centre, axis, R, r).
JOIN, CUT, KEEP = 0, 1, 2


def block(size, low, what=JOIN):
    return [what, 0, *size, *low]


def rod(a, b, r, what=JOIN):
    return [what, 1, *a, *b, r]


def taper(a, b, r1, r2, what=JOIN):
    return [what, 2, *a, *b, r1, r2]


def prism(outline, low, high, what=JOIN):
    return [what, 3, low, high, *[x for p in outline for x in p]]


def ball(centre, r, what=JOIN):
    return [what, 4, *centre, r]


def ring(centre, axis, big, small, what=JOIN):
    return [what, 5, *centre, *axis, big, small]


def along(a, b):
    v = [y - x for x, y in zip(a, b)]
    return v, sqrt(sum(x * x for x in v))


def solid(row):
    kind, n = row[1], row[2:]
    if kind == 0:
        return box(n[:3], n[3:6])
    if kind in (1, 2):
        v, h = along(n[:3], n[3:6])
        if kind == 1:
            return cylinder(n[6], h, n[:3], v)
        return cone(n[6], n[7], h, n[:3], v)
    if kind == 3:
        points = [(n[i], n[i + 1], n[0]) for i in range(2, len(n), 2)]
        return extrude(polygon_at(points), n[1] - n[0])
    if kind == 4:
        return sphere(n[3], n[:3])
    return torus(n[6], n[7], n[:3], n[3:6])


def polygon_at(points):
    face = polygon([(x, y) for x, y, _z in points])
    return moved(face, (0, 0, points[0][2]))


def built(rows):
    body = solid(rows[0])
    for row in rows[1:]:
        body = (join, cut, common)[row[0]](body, solid(row))
    return body


def text(row):
    """The same in OpenSCAD."""
    kind, n = row[1], row[2:]
    if kind == 0:
        return 'translate(%s) cube(%s);' % (list(n[3:6]), list(n[:3]))
    if kind in (1, 2):
        v, h = along(n[:3], n[3:6])
        turn = 'rotate([0, %r, %r])' % (degrees(acos(v[2] / h)), degrees(atan2(v[1], v[0])))
        r = 'r = %r' % n[6] if kind == 1 else 'r1 = %r, r2 = %r' % (n[6], n[7])
        return 'translate(%s) %s cylinder(%s, h = %r);' % (list(n[:3]), turn, r, h)
    if kind == 3:
        points = [[n[i], n[i + 1]] for i in range(2, len(n), 2)]
        return 'translate([0, 0, %r]) linear_extrude(%r) polygon(%s);' % (n[0], n[1] - n[0], points)
    if kind == 4:
        return 'translate(%s) sphere(%r);' % (list(n[:3]), n[3])
    assert list(n[3:6]) == [0, 0, 1]
    return 'translate(%s) rotate_extrude() translate([%r, 0]) circle(%r);' % (list(n[:3]), n[6], n[7])


def program(rows):
    code = text(rows[0])
    for row in rows[1:]:
        code = '%s() { %s %s }' % (('union', 'difference', 'intersection')[row[0]], code, text(row))
    return code


def image(shape, p):
    for at, normal in zip(p.at, p.normal):
        shape = mirrored(shape, normal, at)
    return shape


def flip(at, normal, code):
    return 'translate(%s) mirror(%s) translate(%s) %s' % (list(at), list(normal), [-x for x in at], code)


def shape_of(p):
    """`image`: the mirror image alone. `joined`: the body and its images at all planes."""
    body = built(p.body)
    if p.mode == 'image':
        return image(body, p)
    for at, normal in zip(p.at, p.normal):
        body = join(body, mirrored(body, normal, at))
    return body


def sizes_only(m):
    """Numbers without counts of faces: after a slanted mirror the corners of OpenSCAD no longer lie in one plane,
    because it moves each one to its grid, and it counts the pieces."""
    return {k: getattr(m, k) for k in ('volume', 'area', 'centre', 'box', 'inertia')}


def case(name, why, body, at, normal, mode, formula=None, *, whole=None, **more):
    """`at` and `normal` are one plane, or lists of planes that are taken one after the other."""
    many = isinstance(at[0], (list, tuple))
    at, normal = (at, normal) if many else ([at], [normal])
    code = program(body)
    if mode == 'image':
        for o, n in zip(at, normal):
            code = flip(o, n, code)
    else:
        code = nested(code, at, normal)
    return Case(name, why, dict(body=body, at=[list(x) for x in at], normal=[list(x) for x in normal], mode=mode),
                occt=shape_of if whole is None else lambda p: built(whole),
                scad=None if 'no_scad' in more else code, formula=formula, **more)


# Where OpenCascade's join of a body with its mirror image is wrong (the frames of an image are left-handed: round faces
# stay in two, for the quarter ring and the notched block even the volume is wrong, against formula and OpenSCAD, and
# for the cones the moments of inertia about two axes differ, which symmetry forbids),
# it builds the whole body from the start, which is what the join has to give. OpenSCAD still mirrors.
def nested(code, at, normal):
    for o, n in zip(at, normal):
        code = 'union() { %s %s }' % (code, flip(o, n, code))
    return code


def poly_area(outline):
    return abs(sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(outline, outline[1:] + outline[:1]))) / 2


ELL = [[0, 0], [12, 0], [12, 4], [5, 4], [5, 11], [0, 11]]
ELL_VOLUME = poly_area(ELL) * 6


def reflect(point, at, normal):
    n = [x / sqrt(sum(y * y for y in normal)) for x in normal]
    d = 2 * sum((p - o) * k for p, o, k in zip(point, at, n))
    return [p - d * k for p, k in zip(point, n)]


def ell_centre():
    # Two blocks: 12 x 4 and 5 x 7, raised from 0 to 6.
    return [(48 * 6 + 35 * 2.5) / 83, (48 * 2 + 35 * 7.5) / 83, 3]


def ell_image(at, normal):
    return lambda p: {'volume': ELL_VOLUME, 'centre': reflect(ell_centre(), at, normal), 'bodies': 1, 'faces': 8}


HOLED = [block([20, 12, 6], [1, 2, 0]), rod([6, 6, -1], [6, 6, 7], 2.5, CUT)]
NOTCH = [block([14, 12, 6], [0, -6, 0]), rod([0, 1, -1], [0, 1, 7], 3, CUT), rod([8, -2, -1], [8, -2, 7], 2, CUT)]

CASES = [
    # The mirror image alone.
    case('image_main_x', 'An L at a main plane: a mirror that forgets to turn the triangles gives a negative volume.',
         [prism(ELL, 0, 6)], [0, 0, 0], [1, 0, 0], 'image', ell_image([0, 0, 0], [1, 0, 0])),
    case('image_main_beside', 'A main plane that does not go through the origin.',
         [prism(ELL, 0, 6)], [0, -7, 0], [0, 1, 0], 'image', ell_image([0, -7, 0], [0, 1, 0])),
    case('image_slanted', 'A slanted plane: every face and corner of the L lands in a new direction.',
         [prism(ELL, 0, 6)], [2, -1, 4], [1, 2, 3], 'image', ell_image([2, -1, 4], [1, 2, 3]), scad_is=sizes_only),
    case('image_far', 'Body and plane ten metres from the origin.',
         [prism([[x + 10000, y - 8000] for x, y in ELL], 9000, 9006)], [10020, -8000, 9000], [3, 1, 1], 'image',
         lambda p: {'volume': ELL_VOLUME, 'bodies': 1, 'faces': 8}, scad_is=sizes_only),
    case('image_through', 'The plane runs through the body; the image alone is still the whole body.',
         [prism(ELL, 0, 6)], [4, 3, 2], [1, -1, 1], 'image', ell_image([4, 3, 2], [1, -1, 1]), scad_is=sizes_only),
    case('image_holed', 'A block with a round hole off the middle at a slanted plane.',
         HOLED, [0, 0, -2], [2, 1, 1], 'image',
         lambda p: {'volume': 20 * 12 * 6 - pi * 6.25 * 6, 'bodies': 1, 'faces': 7}),
    case('image_cone', 'A slanted cone cut off, mirrored at another slant.',
         [taper([1, 2, 3], [7, 5, 12], 4, 1.5)], [-3, 0, 0], [1, 1, -1], 'image',
         lambda p: {'volume': pi / 3 * sqrt(36 + 9 + 81) * (16 + 6 + 2.25), 'bodies': 1, 'faces': 3}),
    case('image_torus_quarter', 'A quarter of a ring: the image has to be the quarter on the other side.',
         [ring([0, 0, 0], [0, 0, 1], 10, 3), block([20, 20, 10], [0, 0, -5], KEEP)], [-2, 1, 0], [1, 0, 0], 'image',
         lambda p: {'volume': 2 * pi * pi * 10 * 9 / 4, 'bodies': 1, 'faces': 3}),
    case('image_cavity', 'A block with a cavity off the middle: the skin of the cavity is turned round too.',
         [block([16, 12, 10], [0, 0, 0]), block([4, 3, 5], [2, 2, 2], CUT)], [0, 20, 0], [1, 1, 0], 'image',
         lambda p: {'volume': 1920 - 60, 'bodies': 1, 'cavities': 1, 'faces': 12}),
    case('image_two_pieces', 'A body of two pieces that do not touch.',
         [block([3, 4, 5], [2, 1, 0]), rod([10, 8, 1], [10, 8, 9], 2)], [0, 0, 0], [2, -1, 0], 'image',
         lambda p: {'volume': 60 + 32 * pi, 'bodies': 2, 'faces': 9}),
    # The body and its image as one.
    case('joined_flush', 'The body ends in the plane: no wall may stay there.',
         [prism(ELL, 0, 6)], [0, 0, 0], [1, 0, 0], 'joined',
         lambda p: {'volume': 2 * ELL_VOLUME, 'bodies': 1, 'faces': 10, 'box': [-12, 0, 0, 12, 11, 6]}),
    case('joined_reach_through', 'The body reaches through the plane: the room that both cover counts once.',
         [prism(ELL, 0, 6)], [3, 0, 0], [1, 0, 0], 'joined',
         # Of the foot [0, 12] both halves cover [-6, 12]; the upright [0, 5] and its image [1, 6] cover [0, 6].
         lambda p: {'volume': (18 * 4 + 6 * 7) * 6, 'bodies': 1, 'box': [-6, 0, 0, 12, 11, 6]}),
    case('joined_beside', 'The plane lies beside the body: two pieces.',
         [prism(ELL, 0, 6)], [-2, 0, 0], [1, 0, 0], 'joined',
         lambda p: {'volume': 2 * ELL_VOLUME, 'bodies': 2, 'faces': 16}),
    case('joined_hair_beside', 'Body and image are 0.004 mm apart and stay two.',
         [prism(ELL, 0, 6)], [-0.002, 0, 0], [1, 0, 0], 'joined',
         lambda p: {'volume': 2 * ELL_VOLUME, 'bodies': 2, 'faces': 16}),
    case('joined_symmetric', 'A body that is its own image: nothing changes.',
         [block([10, 6, 4], [-5, 1, 0]), rod([0, 4, -1], [0, 4, 5], 1.5, CUT)], [0, 0, 0], [1, 0, 0], 'joined',
         lambda p: {'volume': 240 - 9 * pi, 'area': 2 * (60 - 2.25 * pi) + 128 + 12 * pi, 'bodies': 1, 'faces': 7}),
    case('joined_slanted_flush', 'A face that lies in a slanted plane disappears.',
         [prism([[0, 0], [5, 1], [12, -2], [16, 4], [10, 10]], 0, 5)], [0, 0, 0], [1, -1, 0], 'joined',
         lambda p: {'volume': 2 * 5 * poly_area([[0, 0], [5, 1], [12, -2], [16, 4], [10, 10]]), 'bodies': 1}),
    case('joined_slanted_through', 'A slanted plane through the L: faces that cross at odd angles.',
         [prism(ELL, 0, 6)], [4, 3, 2], [1, -2, 1], 'joined', scad_is=sizes_only),
    case('joined_far', 'Flush at a plane ten metres from the origin.',
         [prism([[x + 10000, y - 8000] for x, y in ELL], 9000, 9006)], [10000, 0, 0], [1, 0, 0], 'joined',
         lambda p: {'volume': 2 * ELL_VOLUME, 'bodies': 1, 'faces': 10,
                    'box': [9988, -8000, 9000, 10012, -7989, 9006]}),
    case('joined_point_touch', 'Body and image meet in one corner only.',
         [block([5, 6, 7], [0, 0, 0])], [0, 0, 0], [1, 1, 1], 'joined',
         lambda p: {'volume': 420}, scad_is=sizes_only),
    case('joined_half_cylinder', 'Half a cylinder and its image: the round face has to become one face.',
         [rod([0, 0, 0], [0, 0, 9], 5), block([8, 12, 9], [0, -6, 0], KEEP)], [0, 0, 0], [1, 0, 0], 'joined',
         lambda p: {'volume': 225 * pi, 'area': 50 * pi + 90 * pi, 'bodies': 1, 'faces': 3},
         whole=[rod([0, 0, 0], [0, 0, 9], 5)]),
    case('joined_half_ball', 'Half a ball and its image are a whole ball of one face.',
         [ball([0, 0, 0], 6), block([14, 14, 7], [-7, -7, 0], KEEP)], [0, 0, 0], [0, 0, 1], 'joined',
         lambda p: {'volume': 288 * pi, 'area': 144 * pi, 'bodies': 1, 'faces': 1}, whole=[ball([0, 0, 0], 6)]),
    case('joined_quarter_torus', 'A quarter of a ring and its image are half a ring with one round face.',
         [ring([0, 0, 0], [0, 0, 1], 10, 3), block([20, 20, 10], [0, 0, -5], KEEP)], [0, 0, 0], [1, 0, 0], 'joined',
         lambda p: {'volume': pi * pi * 10 * 9, 'area': 2 * pi * pi * 10 * 3 + 18 * pi,
                    'bodies': 1, 'faces': 3},
         whole=[ring([0, 0, 0], [0, 0, 1], 10, 3), block([40, 20, 10], [-20, 0, -5], KEEP)]),
    case('joined_balls_overlap', 'A ball that reaches through the plane: two balls with a lens in common.',
         [ball([3, 1, 2], 5)], [0, 0, 0], [1, 0, 0], 'joined',
         lambda p: {'volume': 2 * 4 / 3 * pi * 125 - 2 * pi * 4 * (15 - 2) / 3, 'bodies': 1, 'faces': 2}),
    case('joined_cylinder_oblique', 'A cylinder through a slanted plane: the two images cross in ellipses.',
         [rod([-2, 0, 0], [12, 0, 0], 3)], [0, 0, 0], [1, 0, 0.5], 'joined'),
    case('joined_notch', 'Half a round hole ends in the plane and becomes a whole one, a second hole is doubled.',
         NOTCH, [0, 0, 0], [1, 0, 0], 'joined',
         lambda p: {'volume': 2 * (14 * 12 * 6 - pi * 9 / 2 * 6 - pi * 4 * 6), 'bodies': 1, 'faces': 9},
         whole=[block([28, 12, 6], [-14, -6, 0]), rod([0, 1, -1], [0, 1, 7], 3, CUT),
                rod([8, -2, -1], [8, -2, 7], 2, CUT),
                rod([-8, -2, -1], [-8, -2, 7], 2, CUT)]),
    case('joined_cavity', 'A pocket in the face on the plane becomes a cavity inside the whole.',
         [block([9, 12, 10], [0, 0, 0]), block([3, 4, 5], [0, 2, 3], CUT)], [0, 0, 0], [1, 0, 0], 'joined',
         lambda p: {'volume': 2 * (1080 - 60), 'bodies': 1, 'cavities': 1, 'faces': 12}),
    case('joined_two_pieces', 'One piece ends in the plane, the other beside it: one body and two more.',
         [block([4, 4, 4], [0, 0, 0]), rod([8, 9, 0], [8, 9, 3], 2)], [0, 0, 0], [1, 0, 0], 'joined',
         lambda p: {'volume': 128 + 24 * pi, 'bodies': 3, 'faces': 12}),
    case('joined_cone_tip', 'The tip of a cone touches the plane: the two cones meet in a point.',
         [taper([8, 0, 0], [0, 0, 0], 4, 0)], [0, 0, 0], [1, 0, 0], 'joined',
         lambda p: {'volume': 2 * pi * 16 * 8 / 3},
         no_scad='OpenSCAD warns when it writes the STL file of two cones that meet in a point',
         # OpenCascade's moments of the mirrored cone are wrong (Iyy and Izz differ): two cones built as they are.
         whole=[taper([8, 0, 0], [0, 0, 0], 4, 0), taper([-8, 0, 0], [0, 0, 0], 4, 0)]),
    case('joined_two_planes', 'Mirrored at one plane and then at another: four of the L, flush at both.',
         [prism(ELL, 0, 6)], [[0, 0, 0], [0, 0, 0]], [[1, 0, 0], [0, 1, 0]], 'joined',
         lambda p: {'volume': 4 * ELL_VOLUME, 'bodies': 1, 'box': [-12, -11, 0, 12, 11, 6]}),
]
