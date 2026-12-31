# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Files of triangles: what our readers and writers make of a body beside the readers of the judges."""
import os

import occt
from judge import Case
from occt import box, compound, cut, extrude, moved, polygon

FILES = os.path.join(occt.__file__.rsplit(os.sep, 3)[0], 'io', 'tests', 'data', 'meshes')

STAIRS = [[0, 0], [30, 0], [30, 24], [20, 24], [20, 16], [10, 16], [10, 8], [0, 8]]
WEDGE = [[0, 0], [24, 0], [7, 17]]
STAR = [[0, 20], [5, 7], [19, 6.25], [8, -2.5], [11.75, -16.25], [0, -8], [-11.75, -16.25], [-8, -2.5], [-19, 6.25],
        [-5, 7]]


def ring(count, r):
    from math import cos, pi, sin
    return [[round(r * cos(2 * pi * i / count) * 64) / 64, round(r * sin(2 * pi * i / count) * 64) / 64]
            for i in range(count)]


def upright(outline, height):
    text = '[%s]' % ', '.join('[%r, %r]' % tuple(p) for p in outline)
    return ('linear_extrude(%r) polygon(%s);' % (height, text), lambda: extrude(polygon(outline), height))


# Each body as a text for OpenSCAD and as a function for OpenCascade
SHAPES = {
    'plate': ('difference() { cube([40, 30, 6]); translate([5, 5, -1]) cube([10, 8, 8]); }',
              lambda: cut(box([40, 30, 6]), box([10, 8, 8], [5, 5, -1]))),
    'stairs': upright(STAIRS, 12),
    'wedge': upright(WEDGE, 9),
    'two': ('cube([10, 10, 10]); translate([20, 5, 3]) cube([4, 6, 8]);',
            lambda: compound([box([10, 10, 10]), box([4, 6, 8], [20, 5, 3])])),
    'cavity': ('difference() { cube([20, 20, 20]); translate([5, 6, 7]) cube([6, 7, 8]); }',
               lambda: cut(box([20, 20, 20]), box([6, 7, 8], [5, 6, 7]))),
    'rod': upright(ring(24, 10), 32),
    'pin': ('union() { cube([128, 128, 128]); translate([64, 32, 100]) cube([0.125, 0.125, 28.25]); }',
            lambda: occt.join(box([128, 128, 128]), box([0.125, 0.125, 28.25], [64, 32, 100]))),
    'far': ('translate([10000, -5000, 250]) difference() { cube([40, 30, 6]); translate([5, 5, -1]) cube([10, 8, 8]); }',
            lambda: moved(cut(box([40, 30, 6]), box([10, 8, 8], [5, 5, -1])), [10000, -5000, 250])),
    'star': upright(STAR, 5),
    'frame': ('''difference() { cube([30, 30, 30]); translate([5, 5, -1]) cube([20, 20, 32]);
                 translate([-1, 5, 5]) cube([32, 20, 20]); translate([5, -1, 5]) cube([20, 32, 20]); }''',
              lambda: cut(box([30, 30, 30]), box([20, 20, 32], [5, 5, -1]), box([32, 20, 20], [-1, 5, 5]),
                          box([20, 32, 20], [5, -1, 5]))),
}
VOLUMES = {'plate': 6720, 'stairs': 12 * 480, 'wedge': 9 * 204, 'two': 1192, 'cavity': 8000 - 336,
           'far': 6720, 'pin': 128 ** 3 + 0.125 ** 2 * 0.25, 'frame': 12 * 25 * 20 + 8 * 125}


def as_solid(triangles):
    """A solid of triangles, each given by its three corners. Skins that enclose others become separate shells."""
    from OCP.BRep import BRep_Builder
    from OCP.BRepBuilderAPI import BRepBuilderAPI_Sewing
    from OCP.BRepClass3d import BRepClass3d_SolidClassifier
    from OCP.BRepGProp import BRepGProp
    from OCP.GProp import GProp_GProps
    from OCP.TopAbs import TopAbs_SHELL
    from OCP.TopoDS import TopoDS_Solid
    sewing = BRepBuilderAPI_Sewing(1e-6)
    for corners in triangles:
        sewing.Add(polygon(corners))
    sewing.Perform()
    solids, holes = [], []
    for shell in occt.parts(sewing.SewedShape(), TopAbs_SHELL):
        solid, builder = TopoDS_Solid(), BRep_Builder()
        builder.MakeSolid(solid)
        builder.Add(solid, shell)
        size = GProp_GProps()
        BRepGProp.VolumeProperties_s(solid, size)
        (solids if size.Mass() > 0 else holes).append(solid)
    # A skin that looks inwards takes its room away from the others
    return cut(compound(solids) if len(solids) > 1 else solids[0], *(hole.Reversed() for hole in holes))


def by_stl(path, scale):
    from OCP.RWStl import RWStl
    mesh = RWStl.ReadFile_s(path)
    if mesh is None or not mesh.NbTriangles():
        raise occt.Refused('RWStl reads nothing')
    return as_solid(corners(mesh, scale))


def corners(mesh, scale):
    found = []
    for number in range(1, mesh.NbTriangles() + 1):
        nodes = [mesh.Node(i) for i in mesh.Triangle(number).Get()]
        found.append([[node.X() * scale, node.Y() * scale, node.Z() * scale] for node in nodes])
    return found


IMPORTS = ('stl', 'off', 'amf', '3mf')


def case(name, why, file, shape, unit='mm'):
    """A judge that knows the format reads the file, the other one builds the same body itself. OpenCascade's reader of
    glTF cannot be called from Python in the version of the judges; `io/judge/check_gltf.py` calls a newer one."""
    ending, scale = file.rsplit('.', 1)[1], {'mm': 1, 'in': 25.4, 'm': 1000}[unit]
    path = os.path.join(FILES, file).replace(os.sep, '/')  # OpenSCAD takes a backslash for a sign of its own
    text, build = SHAPES[shape]

    def by_occt(p):
        return by_stl(path, scale) if ending == 'stl' else grown(build(), scale)

    def by_scad():
        if ending in IMPORTS:
            return 'scale(%r) import("%s", convexity = 5);' % (scale, path)
        # A file in metres has its y up
        return 'scale(%r) %s union() { %s }' % (scale, 'rotate([90, 0, 0])' if unit == 'm' else '', text)
    volume = {'volume': VOLUMES[shape] * scale ** 3} if shape in VOLUMES else {}
    return Case(name, why, dict(file=file, shape=shape, unit=unit), occt=by_occt, scad=by_scad,
                formula=(lambda p: volume) if volume else None)


def grown(shape, scale):
    if scale == 1000:
        shape = occt.turned(shape, 90, (1, 0, 0))
    from OCP.gp import gp_Pnt, gp_Trsf
    if scale == 1:
        return shape
    change = gp_Trsf()
    change.SetScale(gp_Pnt(0, 0, 0), scale)
    return occt.placed(shape, change)


def broken(name, why, file):
    """What is wrong with these files stands in `io/judge/make_broken.py`. RWStl is asked; OpenCascade does not read the
    other formats here, so for them the refusal is made in the case."""
    def by_occt(p):
        if file.endswith('.stl'):
            return by_stl(os.path.join(FILES, file), 1)
        raise occt.Refused('the file is broken')
    return Case(name, why, dict(file=file, shape='none', unit='mm'), occt=by_occt, refused=True)


CASES = [
    case('stl_plate', 'Binary, written by us and read by all.', 'own_plate.stl', 'plate'),
    case('stl_plate_text', 'The same as text.', 'own_plate_text.stl', 'plate'),
    case('stl_stairs', 'Text of OpenSCAD.', 'openscad_stairs.stl', 'stairs'),
    case('stl_wedge', 'Binary of OpenCascade with a slanted side.', 'opencascade_wedge.stl', 'wedge'),
    case('stl_frame', 'Text of OpenCascade: a body with many holes.', 'opencascade_frame.stl', 'frame'),
    case('stl_two', 'Two bodies in one heap of triangles.', 'trimesh_two.stl', 'two'),
    case('stl_star', 'Text with another layout.', 'trimesh_star_text.stl', 'star'),
    case('stl_cavity', 'A skin inside of another one, looking inwards.', 'meshio_cavity.stl', 'cavity'),
    case('stl_rod', 'Many narrow sides, as text.', 'own_rod_text.stl', 'rod'),
    case('stl_pin', 'A pin of 0.125 mm on a block of 128 mm.', 'own_pin.stl', 'pin'),
    case('stl_far', 'Ten metres away: numbers of 32 bits hold it still.', 'own_far.stl', 'far'),
    case('stl_inch', 'Written in inches, which the file does not say.', 'own_plate_inch.stl', 'plate', 'in'),
    case('stl_wedge_fine', 'As text, with no side longer than 3 mm: the body is the same.', 'own_wedge_fine.stl', 'wedge'),
    case('stl_star_fine', 'The same with hollow corners.', 'own_star_fine.stl', 'star'),
    case('stl_cavity_fine', 'The same with a cavity.', 'own_cavity_fine.stl', 'cavity'),

    case('off_plate', 'Written by hand from the description.', 'plate.off', 'plate'),
    case('off_stairs', 'Another one.', 'stairs.off', 'stairs'),
    case('off_wedge', 'Numbers with exponents.', 'meshio_wedge.off', 'wedge'),
    case('off_frame', 'As OpenSCAD writes it.', 'openscad_frame.off', 'frame'),
    case('off_star', 'As another library writes it.', 'trimesh_star.off', 'star'),
    case('off_two', 'Two bodies in one list of points.', 'trimesh_two.off', 'two'),
    case('off_cavity', 'A body with a cavity.', 'cavity.off', 'cavity'),
    case('off_pin', 'Tiny on huge.', 'pin.off', 'pin'),
    case('off_far', 'Far away.', 'own_far.off', 'far'),
    case('off_rod', 'Written by us.', 'own_rod.off', 'rod'),

    case('ply_plate', 'Binary, lowest byte first, written by us.', 'own_plate.ply', 'plate'),
    case('ply_stairs', 'Binary, highest byte first.', 'own_stairs_highest.ply', 'stairs'),
    case('ply_wedge', 'Text of another library.', 'meshio_wedge_text.ply', 'wedge'),
    case('ply_frame', 'Binary with 64 bits.', 'meshio_frame.ply', 'frame'),
    case('ply_two', 'Binary with 32 bits, two bodies.', 'trimesh_two.ply', 'two'),
    case('ply_star', 'Text.', 'trimesh_star_text.ply', 'star'),
    case('ply_rod', 'Many narrow sides.', 'trimesh_rod.ply', 'rod'),
    case('ply_cavity', 'A body with a cavity, as text.', 'own_cavity_text.ply', 'cavity'),
    case('ply_pin', 'Tiny on huge.', 'own_pin.ply', 'pin'),
    case('ply_far', 'Far away.', 'own_far.ply', 'far'),

    case('obj_plate', 'Of another library.', 'trimesh_plate.obj', 'plate'),
    case('obj_star', 'With corners in the plane between its tips.', 'trimesh_star.obj', 'star'),
    case('obj_rod', 'Many narrow sides.', 'trimesh_rod.obj', 'rod'),
    case('obj_frame', 'Of a third library.', 'meshio_frame.obj', 'frame'),
    case('obj_stairs', 'By hand: faces with eight corners that are hollow, and numbers that count backwards.',
         'hand_stairs.obj', 'stairs'),
    case('obj_two', 'Written by us: two groups.', 'own_two.obj', 'two'),
    case('obj_wedge', 'Written by us.', 'own_wedge.obj', 'wedge'),
    case('obj_cavity', 'A body with a cavity.', 'own_cavity.obj', 'cavity'),
    case('obj_pin', 'Tiny on huge.', 'own_pin.obj', 'pin'),
    case('obj_far', 'Far away.', 'own_far.obj', 'far'),

    case('amf_wedge', 'As OpenSCAD writes it.', 'openscad_wedge.amf', 'wedge'),
    case('amf_two', 'Two bodies.', 'openscad_two.amf', 'two'),
    case('amf_cavity', 'A cavity. In a file of OpenSCAD its skin looks the wrong way, so this one is ours.',
         'own_cavity.amf', 'cavity'),
    case('amf_plate', 'Written by us.', 'own_plate.amf', 'plate'),
    case('amf_stairs', 'Written by us in a zip archive.', 'own_stairs_packed.amf', 'stairs'),
    case('amf_frame', 'Written by us.', 'own_frame.amf', 'frame'),
    case('amf_rod', 'Written by us.', 'own_rod.amf', 'rod'),
    case('amf_star', 'Written by us.', 'own_star.amf', 'star'),
    case('amf_pin', 'Tiny on huge.', 'own_pin.amf', 'pin'),
    case('amf_far', 'Far away.', 'own_far.amf', 'far'),

    case('3mf_plate', 'As OpenSCAD writes it.', 'openscad_plate.3mf', 'plate'),
    case('3mf_frame', 'As OpenSCAD writes it.', 'openscad_frame.3mf', 'frame'),
    case('3mf_two', 'Two bodies in one mesh.', 'openscad_two.3mf', 'two'),
    case('3mf_wedge', 'As another library writes it.', 'trimesh_wedge.3mf', 'wedge'),
    case('3mf_star', 'As another library writes it.', 'trimesh_star.3mf', 'star'),
    case('3mf_stairs', 'Written by us.', 'own_stairs.3mf', 'stairs'),
    case('3mf_cavity', 'A cavity, written by us.', 'own_cavity.3mf', 'cavity'),
    case('3mf_rod', 'Written by us.', 'own_rod.3mf', 'rod'),
    case('3mf_pin', 'Tiny on huge.', 'own_pin.3mf', 'pin'),
    case('3mf_far', 'Far away.', 'own_far.3mf', 'far'),

    case('gltf_plate', 'As OpenCascade writes it: metres with y up.', 'opencascade_plate.glb', 'plate'),
    case('gltf_stairs', 'As OpenCascade writes it.', 'opencascade_stairs.glb', 'stairs'),
    case('gltf_two', 'Text with its numbers in a second file.', 'opencascade_two.gltf', 'two'),
    case('gltf_frame', 'Written by us.', 'own_frame.glb', 'frame'),
    case('gltf_star', 'Written by us, as text.', 'own_star.gltf', 'star'),
    case('gltf_star_metres', 'Of another library that takes its numbers for metres: a star of 40 m.', 'trimesh_star.glb',
         'star', 'm'),
    case('gltf_wedge', 'Written by us.', 'own_wedge.glb', 'wedge'),
    case('gltf_cavity', 'A cavity.', 'own_cavity.glb', 'cavity'),
    case('gltf_rod', 'Written by us.', 'own_rod.glb', 'rod'),
    case('gltf_pin', 'Tiny on huge.', 'own_pin.glb', 'pin'),
    case('gltf_far', 'Far away.', 'own_far.glb', 'far'),
    broken('stl_cut_off', 'Half of the file is missing.', 'broken_plate.stl'),
    broken('off_no_point', 'A triangle names a point that is not there.', 'broken_plate.off'),
    broken('ply_cut_off', 'The last bytes are missing.', 'broken_plate.ply'),
    broken('obj_no_point', 'A triangle names a point that is not there.', 'broken_wedge.obj'),
    broken('amf_cut_off', 'The XML does not end.', 'broken_plate.amf'),
    broken('3mf_cut_off', 'The archive has lost its list of files.', 'broken_rod.3mf'),
    broken('gltf_cut_off', 'The last numbers are missing.', 'broken_wedge.glb'),
]
