# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""STEP files: bodies and sheets of every surface kind, unit and schema, read back."""
import math
import os

from judge import Case

from OCP.IFSelect import IFSelect_RetDone
from OCP.STEPControl import STEPControl_Reader

FOLDER = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'io', 'tests', 'step')
NO_SCAD = 'OpenSCAD reads no STEP file'


def read(p):
    reader = STEPControl_Reader()
    assert reader.ReadFile(os.path.join(FOLDER, p.file + '.step')) == IFSelect_RetDone
    reader.TransferRoots()
    return reader.OneShape()


def case(name, file, why, formula=None, scad=None, **more):
    given = dict(file=file)
    return Case(name, why, given, occt=None if more.get('no_occt') else read, scad=scad, no_scad=None if scad else NO_SCAD,
                formula=None if formula is None else (lambda p, f=formula: dict(f)), **more)


def box_area(a, b, c):
    return 2 * (a * b + b * c + c * a)


PI = math.pi
# The plate with a blind hole of the copies: its volume and area
HOLED, HOLED_AREA = 480 - 16 * PI, 376 + 2 * PI * 2 * 4
THROUGH, THROUGH_AREA = 480 - 24 * PI, 376 - 8 * PI + 2 * PI * 2 * 6


INCH, FOOT = 25.4, 304.8


def assembly(depth):
    blocks, pins = 2 ** depth, 2 ** depth - 1
    return dict(volume=24 * blocks + 5 * PI * pins, area=52 * blocks + 12 * PI * pins, bodies=blocks + pins)


HYPERBOLA = '''rotate_extrude() polygon(concat([[1, -2 * (exp(1.1) - exp(-1.1)) / 2]],
    [for (i = [0 : 400]) let (t = -1.1 + 2.2 * i / 400)
        [2 + 3 * (exp(t) + exp(-t)) / 2, 2 * (exp(t) - exp(-t)) / 2]],
    [[1, 2 * (exp(1.1) - exp(-1.1)) / 2]]));'''


def hyperbola_volume(t):
    """Between the line x = 1 and x = 2 + 3 cosh, z = 2 sinh, turned around z: pi times the integral of x^2 - 1 over z."""
    s = math.sinh(t)
    return 4 * PI * (3 * s + 12 * (t / 2 + math.sinh(2 * t) / 4) + 9 * (s + s ** 3 / 3))


# A ring with R = 3 and a tube of 5: it meets its axis where cos v = -3 / 5
TIP = math.acos(-0.6)
DEGENERATE = 'its reader gives both flags the same face of 745.249 mm2, the two parts together'
RING = '''TIP = acos(-0.6); a = %s; b = %s;
rotate_extrude() polygon([for (i = [0 : 3000]) let (t = a + (b - a) * i / 3000)
    [abs(3 + 5 * cos(t)) < 1e-9 ? 0 : abs(3 + 5 * cos(t)), 5 * sin(t)]]);'''
APPLE = 4 * math.pi * 5 * (3 * TIP + 5 * 0.8)
LEMON = 4 * math.pi * 5 * (5 * 0.8 - 3 * (math.pi - TIP))


def zone(r, low, high, turn):
    """A piece of a ball between two latitudes, down to its axis."""
    a, b = r * math.sin(math.radians(low)), r * math.sin(math.radians(high))
    return PI * (r * r * (b - a) - (b ** 3 - a ** 3) / 3) * turn / 360


CASES = [
    case('units_boxes_mm_ap203', 'boxes_ap203', 'Two boxes, one turned, written as AP203.',
         formula=dict(volume=540, area=376 + box_area(3, 4, 5), bodies=2)),
    case('units_box_inch_ap242', 'box_ap242_inch', 'A box in inches, written as AP242.',
         formula=dict(volume=25.4 * 50.8 * 12.7, area=box_area(25.4, 50.8, 12.7), faces=6, edges=12),
         scad='cube([25.4, 50.8, 12.7]);'),
    case('units_box_metre', 'box_m', 'A box in metres.', formula=dict(volume=576000, area=box_area(120, 80, 60)),
         scad='cube([120, 80, 60]);'),
    case('units_cylinder_centimetre', 'cylinder_cm', 'A cylinder in centimetres.',
         formula=dict(volume=PI * 144 * 30, area=2 * PI * 12 * 30 + 2 * PI * 144)),
    case('units_cones_foot', 'cone_ft', 'A frustum and a pointed cone in feet.',
         formula=dict(volume=FOOT ** 3 * PI / 3 * (0.15 * (0.01 + 0.003 + 0.0009) + 0.0036 * 0.1), bodies=2)),
    case('surface_balls_inch', 'balls_inch', 'Two whole spheres in inches: a face whose border is one point.',
         formula=dict(volume=4 * PI / 3 * INCH ** 3 * (0.4 ** 3 + 0.25 ** 3),
                      area=4 * PI * INCH ** 2 * (0.4 ** 2 + 0.25 ** 2), bodies=2)),
    case('surface_rings_ap203', 'rings_ap203', 'Two whole tori.',
         formula=dict(volume=2 * PI * PI * (12 * 9 + 8 * 4), area=4 * PI * PI * (36 + 16), bodies=2)),
    case('surface_parts_of_round', 'parts_of_round', 'Parts of a sphere, a torus, a cylinder and a cone.',
         formula=dict(volume=zone(5, -30, 50, 250) + PI * 4 * 8 * math.radians(130) + PI * 9 * 6 * 100 / 360
                      + PI * 7 / 3 * 39 * 200 / 360, bodies=4)),
    case('curve_edge_ellipse', 'cut_cylinder', 'A cylinder cut aslant: an edge that is an ellipse.',
         formula=dict(bodies=1)),
    case('curve_edge_crossing_walls', 'cross_drilled', 'A cylinder drilled across: edges that are splines.'),
    case('surface_plate_with_holes', 'plate_with_holes', 'A plate with four holes.',
         formula=dict(volume=3200 - 144 * PI, faces=10), scad='difference() { cube([40, 20, 4]);'
         ' for (x = [5, 15, 25, 35]) translate([x, 10, -1]) cylinder(r=3, h=6); }'),
    case('surface_extrusion_spline', 'extrusion_spline', 'A prism with a side along a spline.'),
    case('surface_extrusion_slanted', 'extrusion_slanted', 'A spline pushed aslant.'),
    case('surface_extrusion_conics', 'extrusion_conics', 'Prisms with sides along an ellipse, a hyperbola, a parabola.',
         wider={'area': 3e-5}, wider_why='the adaptive area of OpenCascade gives the face along the ellipse 33.87069 mm2;'
         ' 5 times the length of the arc from x = 5 + 4 cos t, z = 2 sin t is 33.86220'),
    case('surface_extrusion_bezier', 'extrusion_bezier', 'A prism with a side along a Bezier curve.'),
    case('surface_extrusion_rational', 'extrusion_rational', 'A prism with a side along a curve with weights.'),
    case('surface_revolution_spline_inch', 'revolution_spline', 'A spline turned by 110 degrees, in inches.'),
    case('surface_revolution_part', 'revolution_part', 'A spline turned by 140 degrees.'),
    case('surface_revolution_conics', 'revolution_conics', 'An ellipse and a parabola turned around.',
         formula=dict(volume=2317.6679768018694, inertia=[45256.2766, 516926.6448, 541125.3818, 0, 0, 0]),
         wider={'inertia': 1e-3}, wider_why='OpenCascade gives 45269.47, 516641.0, 540852.9 where the integrals of the'
         ' two turned outlines give 45256.28, 516926.64, 541125.38'),
    case('surface_revolution_conics_part', 'revolution_conics_part', 'The same turned by 100 degrees, as AP203.'),
    Case('surface_revolution_hyperbola', 'A hyperbola turned around an axis.', dict(file='revolution_hyperbola'),
         no_occt='its STEP reader gives an invalid shape for this file', scad=HYPERBOLA, fn=(64, 128, 256),
         formula=lambda p: dict(volume=hyperbola_volume(1.1), bodies=1)),
    case('surface_revolution_arc_beside_axis', 'revolution_arc_beside_axis',
         'An arc turned around an axis that its plane does not hold: no torus.'),
    case('surface_revolution_torus_sphere', 'revolution_torus_and_sphere',
         'Arcs turned into a part of a torus and into a sphere.',
         formula=dict(volume=128 * PI + 24 * PI * PI + 32 * PI / 3 + 4 * PI / 3 * 125, bodies=2)),
    case('surface_offset_extrusion', 'offset_extrusion', 'A sheet beside a pushed spline, trimmed.'),
    case('surface_offset_revolution', 'offset_revolution', 'A sheet beside a turned spline.'),
    case('surface_trimmed_cylinder', 'trimmed_surfaces', 'A piece of a cylinder.',
         formula=dict(area=5 * 2.5 * 7, faces=1)),
    case('surface_bezier_sheets', 'bezier_surfaces', 'Two Bezier surfaces, one with weights.'),
    case('surface_nurbs_bodies', 'nurbs_bodies', 'A cylinder, sphere, torus and cone as splines with weights.',
         formula=dict(volume=PI * 160 + 4 * PI / 3 * 125 + 2 * PI * PI * 32 + PI * 2 * 28, bodies=4)),
    case('tree_mirrored_copies', 'mirrored_copies', 'Bodies and their mirror images.'),
    case('tree_scaled_copies', 'scaled_copies', 'Copies that are larger and smaller.',
         formula=dict(volume=HOLED * (1 + 2.5 ** 3) + 2 * PI * PI * 8 * 4 / 8, area=HOLED_AREA * (1 + 2.5 ** 2)
                      + 4 * PI * PI * 16 / 4, bodies=3)),
    case('surface_mirrored_round', 'mirrored_round', 'Mirrored parts of a torus, a sphere and a cylinder.',
         formula=dict(bodies=3)),
    case('surface_reversed_faces', 'reversed_faces', 'Single faces that look the other way.',
         formula=dict(area=2 * PI * 40 + 32 * PI, faces=3)),
    case('surface_voids', 'voids', 'A block with two hollows.',
         formula=dict(volume=12000 - 4 * PI / 3 * 125 - PI * 16 * 8, bodies=1, cavities=2),
         scad='difference() { cube([30, 20, 20]); translate([8, 10, 10]) sphere(5);'
         ' translate([22, 10, 6]) cylinder(r=4, h=8); }'),
    case('surface_open_shell', 'open_shell', 'Five sides of a box.', formula=dict(area=376 - 80, faces=5)),
    case('surface_closed_shell', 'closed_shell', 'The skin of a box with a hole, as a surface body.',
         formula=dict(area=THROUGH_AREA)),
    case('surface_single_faces', 'single_faces', 'A square with a hole, a piece of a sphere and of a cylinder.',
         formula=dict(area=240 - 9 * PI + 36 * 2 * PI / 3 * (math.sin(math.radians(60)) - math.sin(math.radians(10)))
                      + 84, faces=3)),
    case('surface_whole_sphere_face', 'whole_sphere_face', 'A whole sphere as a sheet.',
         formula=dict(area=100 * PI)),
    case('surface_whole_torus_face', 'whole_torus_face', 'A whole torus as a sheet.',
         formula=dict(area=64 * PI * PI)),
    case('surface_cone_tip_face', 'cone_tip_face', 'A cone up to its tip as a sheet.',
         formula=dict(area=PI * 5 * math.sqrt(89))),
    case('units_far_away', 'far_away', 'Bodies 750 mm and a kilometre from the origin.',
         formula=dict(volume=3 * THROUGH, area=3 * THROUGH_AREA, bodies=3)),
    case('units_very_small', 'very_small', 'Bodies of a hundredth of a millimetre.',
         formula=dict(volume=6e-6 + PI * 1e-4 * 0.04 + 4 * PI / 3 * 1e-6, bodies=3)),
    case('units_small_and_far_inch', 'small_far_inch', 'Small bodies far away, in inches.',
         formula=dict(volume=INCH ** 3 * (0.05 ** 3 + PI * 0.04 * 0.5), bodies=2)),
    case('tree_assembly_one', 'assembly_1', 'An assembly of a block and a pin, AP203.', formula=assembly(1)),
    case('tree_assembly_two_inch', 'assembly_2', 'Two levels of parts, in inches.', formula=assembly(2)),
    case('tree_assembly_three_metre', 'assembly_3', 'Three levels of parts, in metres.', formula=assembly(3)),
    case('tree_assembly_six', 'assembly_6', 'Six levels, the block used 64 times.', formula=assembly(6)),
    case('damaged_sheet_torus_borders', 'trial_band_sheet',
         'A surface body of a cone and a ring of a torus whose borders OpenCascade writes the wrong way round.',
         formula=dict(faces=2)),
    case('surface_long_tube_along_a_helix', 'trial_thread_two_turns',
         'A circle swept two and a quarter turns along a helix: the ends of the face are close in space and far apart on'
         ' it.', formula=dict(bodies=1, faces=3)),
    case('surface_faceted', 'hand_faceted', 'A box as a FACETED_BREP with borders that are points alone.',
         formula=dict(volume=480, area=376, faces=6, edges=12, bodies=1), scad='cube([10, 8, 6]);'),
    case('damaged_edges_of_their_own', 'hand_own_edges', 'Each face of a box has edges and corners of its own.', no_occt='its reader does not join edges that are there twice',
         formula=dict(volume=480, area=376, faces=6, edges=12, bodies=1), scad='cube([10, 8, 6]);'),
    case('curve_edges_without_curves', 'hand_edges_without_curves', 'Edges that are only two corners (EDGE).', no_occt='it makes no triangles for faces whose edges have no curve',
         formula=dict(volume=480, area=376, faces=6, edges=12, bodies=1), scad='cube([10, 8, 6]);'),
    case('surface_oriented_faces', 'hand_oriented_faces', 'Faces that stand turned round in ORIENTED_FACE.', no_occt='its reader makes an invalid shape of ORIENTED_FACE',
         formula=dict(volume=480, area=376, faces=6, edges=12, bodies=1), scad='cube([10, 8, 6]);'),
    case('damaged_shell_turned_back', 'hand_shell_turned_back', 'A shell inside out, named turned round.',
         formula=dict(volume=480, area=376, faces=6, edges=12, bodies=1), scad='cube([10, 8, 6]);'),
    case('surface_face_based_model', 'hand_face_based', 'A surface model of a set of faces.',
         formula=dict(area=376, faces=6)),
    case('surface_pieces_of_faces', 'hand_pieces_of_faces_and_edges',
         'A SUBFACE of a square, and a face whose sides are SUBEDGEs of longer lines.',
         formula=dict(area=124, faces=2), no_occt='its reader makes an invalid shape of SUBFACE',
         scad='translate([5, 5, 0]) cube([10, 10, 1]); translate([30, 0, 0]) cube([6, 4, 1]);',
         scad_is=lambda m: {'area': m.volume}),
    case('surface_replicas', 'hand_replicas', 'A cylinder of a SURFACE_REPLICA and CURVE_REPLICAs.',
         formula=dict(volume=160 * PI, area=112 * PI, faces=3, bodies=1),
         scad='translate([20, 5, 3]) cylinder(r=4, h=10);'),
    case('surface_oriented_surface', 'hand_oriented_surface', 'A face on an ORIENTED_SURFACE that is turned round.', no_occt='its reader loses the face on an ORIENTED_SURFACE',
         formula=dict(volume=160 * PI, area=112 * PI, faces=3, bodies=1), scad='cylinder(r=4, h=10);'),
    case('surface_degenerate_apple', 'hand_apple', 'The outer part of a ring whose tube is thicker than its middle.',
         formula=dict(area=APPLE), no_occt=DEGENERATE, scad=RING % ('-TIP', 'TIP'), scad_is=lambda m: {'area': m.area}),
    case('surface_degenerate_lemon', 'hand_lemon', 'The inner part of such a ring.', formula=dict(area=LEMON),
         no_occt=DEGENERATE, scad=RING % ('TIP', '360 - TIP'), scad_is=lambda m: {'area': m.area}, wider={'area': 3e-5},
         wider_why='OpenSCAD gives 76.53435 for an outline whose 3000 straight pieces turned have 76.53637 mm2'),
    case('tree_mapped_items', 'hand_mapped', 'A box that stands twice in an assembly as a MAPPED_ITEM.',
         formula=dict(volume=960, area=752, bodies=2),
         scad='translate([0, 20, 0]) cube([10, 8, 6]); translate([30, 0, 5]) rotate(90) cube([10, 8, 6]);'),
    case('tree_transformation_operator', 'hand_operator',
         'A part that a CARTESIAN_TRANSFORMATION_OPERATOR_3D turns, moves and doubles.',
         no_occt='its reader turns and moves the part, but does not double it',
         formula=dict(volume=3840, area=1504, bodies=1),
         scad='translate([100, 0, 0]) rotate(90) scale(2) cube([10, 8, 6]);'),
    case('tree_mirrored_place', 'hand_mirrored_place', 'A part placed as it is and by an operator that mirrors it.',
         formula=dict(volume=320 * PI, area=224 * PI, bodies=2), no_occt='its reader places a part without mirroring it',
         scad='translate([20, 5, 0]) cylinder(r=4, h=10); translate([80, 5, 0]) cylinder(r=4, h=10);'),
    case('units_two_in_one_file', 'hand_two_units', 'One part in millimetres and one in inches in one assembly.',
         formula=dict(volume=480 + 6 * INCH ** 3, area=376 + 22 * INCH ** 2, bodies=2),
         scad='translate([0, 0, 50]) cube([10, 8, 6]); translate([40, 0, 0]) cube([25.4, 50.8, 76.2]);'),
    case('units_degrees', 'hand_degrees', 'A frustum of a cone whose half angle is in degrees.',
         formula=dict(volume=PI * 10 / 3 * 63, bodies=1), scad='cylinder(r1=6, r2=3, h=10);'),
    case('damaged_third_edition', 'hand_third_edition', 'ANCHOR and REFERENCE sections around the data.',
         formula=dict(volume=480, area=376, faces=6, bodies=1), scad='cube([10, 8, 6]);'),
    case('surface_alone_in_a_set', 'hand_surfaces_alone',
         'A RECTANGULAR_TRIMMED_SURFACE and a CURVE_BOUNDED_SURFACE that no face holds.',
         formula=dict(area=25 * PI + 9 * PI, faces=2)),
]
