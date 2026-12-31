# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The smallest box in any direction, the smallest ball and cylinder around a body, and the box along any axes."""
import math

from judge import Case
from occt import Refused, box, compound, cone, cut, cylinder, extrude, join, moved, polygon, sphere, torus, turned

from OCP.Bnd import Bnd_Box, Bnd_OBB
from OCP.BRepBndLib import BRepBndLib
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeSolid, BRepBuilderAPI_Sewing
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.TopoDS import TopoDS

NO_SCAD = 'OpenSCAD measures nothing but volumes'

# Every body of these cases is turned by 40 degrees about (1, 2, -0.5), then by 109 about (-0.3, 0.1, 1), then
# shifted: our tests do the same.
TURNS = ((40, (1, 2, -0.5)), (109, (-0.3, 0.1, 1)))


def flat(p):
    from OCP.Standard import Standard_Failure
    try:
        return box(p.size)
    except Exception as error:
        raise Refused(type(error).__name__) from None


def placed(shape, shift):
    for angle, axis in TURNS:
        shape = turned(shape, angle, axis)
    return moved(shape, shift)


def back(shape, shift):
    shape = moved(shape, [-x for x in shift])
    for angle, axis in reversed(TURNS):
        shape = turned(shape, -angle, axis)
    return shape


def solid(points, faces):
    sew = BRepBuilderAPI_Sewing(1e-7)
    for face in faces:
        sew.Add(polygon([points[i] for i in face]))
    sew.Perform()
    return BRepBuilderAPI_MakeSolid(TopoDS.Shell_s(sew.SewedShape())).Solid()


def body(p):
    """The body that the parameters name, placed."""
    s = p.size
    if p.body == 'box':
        shape = box(s, [-x / 2 for x in s])
    elif p.body == 'tetrahedron':
        a = s[0]
        r, h = a / math.sqrt(3), a * math.sqrt(2 / 3)
        pts = [(r, 0, 0), (-r / 2, r * math.sqrt(3) / 2, 0), (-r / 2, -r * math.sqrt(3) / 2, 0), (0, 0, h)]
        shape = solid(pts, [(0, 2, 1), (0, 1, 3), (1, 2, 3), (2, 0, 3)])
    elif p.body == 'octahedron':
        k = s[0] / math.sqrt(2)
        pts = [(k, 0, 0), (0, k, 0), (-k, 0, 0), (0, -k, 0), (0, 0, k), (0, 0, -k)]
        shape = solid(pts, [(0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4), (1, 0, 5), (2, 1, 5), (3, 2, 5), (0, 3, 5)])
    elif p.body == 'prism':
        n, r, h = int(s[0]), s[1], s[2]
        ring = [(r * math.cos(2 * math.pi * i / n), r * math.sin(2 * math.pi * i / n), 0) for i in range(n)]
        shape = extrude(polygon(ring), h)
    elif p.body == 'sphere':
        shape = sphere(s[0])
    elif p.body == 'cylinder':
        shape = cylinder(s[0], s[1], (0, 0, -s[1] / 2))
    elif p.body == 'cone':
        shape = cone(s[0], 0, s[1])
    elif p.body == 'torus':
        shape = torus(s[0], s[1])
    elif p.body == 'capsule':
        r, long = s
        shape = join(cylinder(r, long, (0, 0, -long / 2)), sphere(r, (0, 0, long / 2)), sphere(r, (0, 0, -long / 2)))
    elif p.body == 'balls':
        shape = compound([sphere(s[0]), sphere(s[1], (s[2], s[3], 0))])
    else:
        raise ValueError(p.body)
    return placed(shape, p.shift)


def sizes(a, b, c):
    a, b, c = sorted((a, b, c), reverse=True)
    return {'volume': a * b * c, 'a': a, 'b': b, 'c': c}


def obb(p):
    """OpenCascade's own oriented box, which is the smallest one for these bodies."""
    found = Bnd_OBB()
    BRepBndLib.AddOBB_s(body(p), found, False, True, False)
    return sizes(2 * found.XHSize(), 2 * found.YHSize(), 2 * found.ZHSize())


def limits(shape):
    bounds = Bnd_Box()
    BRepBndLib.AddOptimal_s(shape, bounds, False, False)
    bounds.SetGap(0.0)
    return bounds.Get()


# For a regular solid OpenCascade's oriented box is not the smallest (707 mm3 for the tetrahedron of edge 10, twice the
# cube that holds it). Then the box along the axes of the orientation that the formula names is measured instead.
def cube_side(p):
    """The side of the smallest cube, and the turn that brings the body into it."""
    if p.body == 'tetrahedron':
        side = p.size[0] / math.sqrt(2)
        # Its corners are four corners of a cube: the three lines through the middles of opposite edges are the axes.
        a = p.size[0]
        r, h = a / math.sqrt(3), a * math.sqrt(2 / 3)
        pts = [(r, 0, 0), (-r / 2, r * math.sqrt(3) / 2, 0), (-r / 2, -r * math.sqrt(3) / 2, 0), (0, 0, h)]
        mid = lambda i, j: [(u + v) / 2 for u, v in zip(pts[i], pts[j])]
        axes = [[x - y for x, y in zip(mid(*one), mid(*other))]
                for one, other in (((0, 1), (2, 3)), ((0, 2), (1, 3)), ((0, 3), (1, 2)))]
    else:
        # The octahedron with its corners at (+-1, 0, 0) lies in the cube with these rows as axes, corners at 1/4.
        side = 2 * math.sqrt(2) * p.size[0] / 3
        axes = [[2, 2, -1], [2, -1, 2], [-1, 2, 2]]
    return side, [[x / math.sqrt(sum(y * y for y in a)) for x in a] for a in axes]


def in_cube(p):
    """The box of the body, turned into the orientation of the formula, along the axes."""
    from OCP.gp import gp_Ax3, gp_Dir, gp_Pnt, gp_Trsf
    side, (x, _y, z) = cube_side(p)
    change = gp_Trsf()
    change.SetTransformation(gp_Ax3(gp_Pnt(0, 0, 0), gp_Dir(*z), gp_Dir(*x)))
    from occt import placed as transformed
    shape = transformed(back(body(p), p.shift), change)
    low_high = limits(shape)
    return sizes(*[low_high[i + 3] - low_high[i] for i in range(3)])


def cube_formula(p):
    side = cube_side(p)[0]
    return sizes(side, side, side)


def boxed(name, why, kind, size, expected, shift=(3, -4, 7), occ=obb):
    return Case(name, why, dict(body=kind, size=size, shift=list(shift)), occt=occ, no_scad=NO_SCAD,
                formula=lambda p: expected if isinstance(expected, dict) else sizes(*expected))


def ball(name, why, kind, size, radius, shift=(3, -4, 7)):
    """OpenCascade has no smallest ball: it confirms that the ball of the formula at the middle holds the body, and
    that one 0.01 mm smaller there does not."""
    def check(p):
        shape = body(p)
        middle = placed(sphere(1e-3, p.middle), p.shift)
        bounds = limits(middle)
        centre = [(bounds[i] + bounds[i + 3]) / 2 for i in range(3)]
        for r, sticks in ((radius * (1 + 1e-5), False), (radius - 1e-2, True)):
            props = GProp_GProps()
            BRepGProp.VolumeProperties_s(cut(shape, sphere(r, centre)), props)
            if (abs(props.Mass()) > 1e-11 * radius ** 3) != sticks:
                raise Refused('the ball of radius %r %s the body' % (r, 'holds' if sticks else 'does not hold'))
        return {'radius': radius}
    middle = [0, 0, 0]
    if kind == 'tetrahedron':
        middle = [0, 0, size[0] * math.sqrt(2 / 3) / 4]
    if kind == 'cone':
        high = size[1] > size[0]
        middle = [0, 0, (size[1] ** 2 - size[0] ** 2) / (2 * size[1]) if high else 0]
    if kind == 'balls':
        far = math.hypot(size[2], size[3])
        middle = [size[2] / far * (far + size[1] - size[0]) / 2, size[3] / far * (far + size[1] - size[0]) / 2, 0]
    return Case(name, why, dict(body=kind, size=size, shift=list(shift), middle=middle), occt=check, no_scad=NO_SCAD,
                formula=lambda p: {'radius': radius})


def rod(name, why, kind, size, radius, height, axis=(0, 0, 1), centre=(0, 0, 0), least='volume', shift=(3, -4, 7)):
    """OpenCascade has no smallest cylinder: it confirms that the cylinder of the formula holds the body, and that one
    0.01 mm thinner or 0.02 mm shorter there does not."""
    def check(p):
        shape = back(body(p), p.shift)
        ways = ((radius * (1 + 1e-5), height * (1 + 1e-5), False), (radius - 1e-2, height, True),
                (radius, height - 2e-2, True))
        for r, h, sticks in ways:
            base = [c - a * h / 2 for c, a in zip(centre, axis)]
            props = GProp_GProps()
            BRepGProp.VolumeProperties_s(cut(shape, cylinder(r, h, base, axis)), props)
            if (abs(props.Mass()) > 1e-11 * radius ** 2 * height) != sticks:
                raise Refused('the cylinder %r by %r %s the body' % (r, h, 'holds' if sticks else 'does not hold'))
        return {'radius': radius, 'height': height}
    return Case(name, why, dict(body=kind, size=size, shift=list(shift), least=least), occt=check, no_scad=NO_SCAD,
                formula=lambda p: {'radius': radius, 'height': height})


def along(name, why, kind, size, axis, shift=(3, -4, 7)):
    """The box along the frame with the z axis `axis`: OpenCascade turns the body into it and measures it."""
    def measured(p):
        from OCP.gp import gp_Ax3, gp_Dir, gp_Pnt, gp_Trsf
        from occt import placed as transformed
        change = gp_Trsf()
        change.SetTransformation(gp_Ax3(gp_Pnt(1, 2, 3), gp_Dir(*p.axis), gp_Dir(*p.xaxis)))
        bounds = limits(transformed(body(p), change))
        return dict(zip(('low_x', 'low_y', 'low_z', 'high_x', 'high_y', 'high_z'), bounds))
    length = math.sqrt(sum(x * x for x in axis))
    z = [x / length for x in axis]
    across = [1 - z[0] * z[0], -z[0] * z[1], -z[0] * z[2]]
    size_ = math.sqrt(sum(x * x for x in across))
    return Case(name, why, dict(body=kind, size=size, shift=list(shift), axis=z, xaxis=[x / size_ for x in across]),
                occt=measured, no_scad=NO_SCAD)


R2, R3 = math.sqrt(2), math.sqrt(3)
PENTA = (2 * 10 * math.sin(0.4 * math.pi), 10 * (1 + math.cos(0.2 * math.pi)), 40)

CASES = [
    boxed('box_turned', 'A turned box is its own smallest box.', 'box', [30, 20, 5], (30, 20, 5)),
    boxed('box_far', 'The same far from the origin.', 'box', [20, 10, 5], (20, 10, 5), (1e5, -1e5, 5e4)),
    boxed('box_needle', 'A needle: tiny sides beside a long one.', 'box', [100, 0.01, 0.01], (100, 0.01, 0.01)),
    boxed('box_tiny', 'A box of hundredths of a millimetre.', 'box', [0.04, 0.02, 0.01], (0.04, 0.02, 0.01)),
    Case('tetrahedron', 'A regular tetrahedron lies in a cube of side a / sqrt 2: no face of it is flush.',
         dict(body='tetrahedron', size=[10], shift=[3, -4, 7]), occt=in_cube, no_scad=NO_SCAD, formula=cube_formula),
    Case('octahedron', 'A regular octahedron lies in a cube of side 2 sqrt 2 a / 3, its corners on the faces.',
         dict(body='octahedron', size=[12], shift=[3, -4, 7]), occt=in_cube, no_scad=NO_SCAD, formula=cube_formula),
    boxed('pentagon', 'The smallest rectangle around a regular pentagon is flush with a side.', 'prism', [5, 10, 40],
          PENTA),
    boxed('hexagon', 'Around a hexagon it is 2 R by sqrt 3 R.', 'prism', [6, 10, 40], (20, 10 * R3, 40)),
    boxed('ball_box', 'Every box around a ball is a cube.', 'sphere', [7], (14, 14, 14)),
    boxed('cylinder_box', 'A turned cylinder: its axis has to be found.', 'cylinder', [4, 30], (30, 8, 8)),
    boxed('torus_box', 'A ring: its axis has to be found.', 'torus', [20, 3], (46, 46, 6)),
    boxed('capsule_box', 'Three bodies, a cylinder and two balls, as one.', 'capsule', [3, 20], (26, 6, 6)),
    Case('flat_box_refused', 'A box without a side is none.', dict(body='box', size=[0, 1, 1], shift=[0, 0, 0]),
         occt=flat, refused=True),

    ball('ball_of_box', 'Half the diagonal.', 'box', [30, 20, 5], math.sqrt(30**2 + 20**2 + 5**2) / 2),
    ball('ball_of_tetrahedron', 'a sqrt(3/8).', 'tetrahedron', [10], 10 * math.sqrt(3 / 8)),
    ball('ball_of_ball', 'A ball is its own.', 'sphere', [7], 7),
    ball('ball_of_cylinder', 'Through both rims.', 'cylinder', [4, 30], math.hypot(4, 15)),
    ball('ball_of_torus', 'R + r.', 'torus', [20, 3], 23),
    ball('ball_of_tall_cone', 'Through the tip and the rim.', 'cone', [6, 10], (36 + 100) / 20),
    ball('ball_of_low_cone', 'That of the base.', 'cone', [10, 2], 10),
    ball('ball_of_two', 'Two balls far apart.', 'balls', [3, 5, 30, 40], 29),
    rod('rod_of_cylinder', 'A cylinder is its own smallest one.', 'cylinder', [4, 30], 4, 30),
    rod('rod_thinnest', 'Its thinnest bar too.', 'cylinder', [4, 30], 4, 30, least='radius'),
    rod('rod_of_box', 'Along the longest side of the box.', 'box', [40, 6, 4], math.sqrt(52) / 2, 40, (1, 0, 0)),
    rod('rod_of_torus', 'R + r around, 2 r high.', 'torus', [20, 3], 23, 6),
    rod('rod_of_capsule', 'Along the capsule.', 'capsule', [3, 20], 3, 26),
    rod('rod_of_hexagon', 'The circle through the corners.', 'prism', [6, 10, 40], 10, 40, centre=(0, 0, 20)),
    rod('rod_of_ball', 'Any axis: 2 r high.', 'sphere', [7], 7, 14),

    along('along_cylinder', 'A cylinder in a slanted frame.', 'cylinder', [4, 30], [1, 1, 1]),
    along('along_cone', 'A cone: the tip and the rim.', 'cone', [6, 10], [0.3, -0.5, 1]),
    along('along_torus', 'A ring in a slanted frame.', 'torus', [20, 3], [1, 2, 3]),
    along('along_capsule', 'Three bodies together.', 'capsule', [3, 20], [-1, 0.4, 0.2]),
    along('along_box', 'A box along other axes than its own.', 'box', [30, 20, 5], [0.1, 0.2, 1]),
]
