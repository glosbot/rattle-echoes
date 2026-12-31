// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The whole kernel in one crate, sorted by what one wants to do. It holds no code of its own.
//!
//! ```
//! use echoes_kernel::{Frame, Shapes, Vec3, cut, measure, solid};
//!
//! let mut shapes = Shapes::default();
//! let plate = solid::cuboid(&mut shapes, &Frame::WORLD, Vec3::new(40.0, 30.0, 4.0))?;
//! let end = |z| solid::End { centre: Vec3::new(0.0, 0.0, z), radius: 5.0 };
//! let bar = solid::cone(&mut shapes, end(-3.0), end(3.0))?;
//! let drilled = cut(&shapes, &plate, &[&bar])?;
//! let volume = 40.0 * 30.0 * 4.0 - std::f64::consts::PI * 25.0 * 4.0;
//! assert!((measure(&shapes, &drilled)?.volume - volume).abs() < 1e-6);
//! # Ok::<(), echoes_kernel::Error>(())
//! ```
//!
//! What stands here is what a user of the kernel may build on. The crates behind it are its inside: they may change from one
//! version to the next without a word, and this crate then still has the old names, or says in the list of changes what is
//! new. Until version 1.0 a new version may also add kinds of curves, surfaces and faults, so end a `match` over them with `_`.

pub use body::{
    Body, Border, Edge, Face, Loop, Measure, Mesh, Shapes, Topology, astray, common, common_near, contact, cut,
    cut_each, cut_near, examine, intersect, join, join_near, lines, measure, pieces, rough, topology,
    topology_and_astray,
};
pub use body::{SelfCrossing, crosses_itself, uncrossed};
pub use feature::{Axis, mirror, moved, scale, turn};
pub use geom::{DISTANCE, Frame};
pub use num::{Error, Fault, Matrix, Result, Vec2, Vec3, functions};

/// Curves in space, and what can be asked about them.
pub mod curve {
    /// The lines of a face along which one parameter of its surface stays the same, also found again after a change.
    pub use feature::{face_lines, face_lines_at, face_place};
    pub use geom::{
        Conic, Curve, Ends, Follows, Helix, Hyperbola, Parabola, Pulls, Segment, Spline, Way, Whole, crossing,
        curve_tools,
    };
    pub use geom::{CurveEnd, Fair, Periodic, Smooth, blend, fairest};
}

/// Exact surfaces, and surface bodies: sheets without a thickness.
pub mod surface {
    pub use feature::surface::{
        Bend, Cutter, Keep, Lean, Lies, Meets, Piece, Ruled, Stitched, Untrim, delete_faces, divided, patch,
        patch_border, reverse, ruled, ruled_between, stitch, stitch_pieces, trim, unstitch, untrim,
    };
    pub use feature::{Beyond, extend, extend_to, offset, sew, thicken};
    pub use geom::PeriodicSurface;
    pub use geom::{Derivatives, Finder, Foot, Parallel, SplineSurface, Surface, Walker, patches};
}

/// Flat areas between curves: joined, cut, filled with triangles.
pub mod area {
    pub use area2d::{Area, Border, Triangles, area_of, common, cut, enclosed, join, together, triangulate};
    pub use area2d::{BRIDGE, hull, minkowski};
}

/// Drawings on a plane: curves, shapes, trimming, offsets, rules with a solver, letters.
pub mod sketch {
    pub use ::sketch::ask;
    pub use ::sketch::{
        Area, AxisEdge, AxisNode, Border, Corners, Curve, CurveKind, Drawing, Ends, MedialAxis, Roof, RoofEdge,
        RoofFace, RoofNode, Shadow, Side, area_of_face, areas, areas_together, auto, chain, edit, letters, medial_axis,
        offset, offset_areas, offset_both, offset_with, outline_around, paths, project, roof, round_corner, shapes,
        solver,
    };
    /// Curves of bodies in a sketch: projected, cut by its plane, or as they lie in space.
    pub use ::sketch::{
        Drawn, Lines, Model, Part, Piece, Taken, cut_body, cut_curves, cut_edges, cut_faces, cut_plane, include,
        include_body, include_edges, include_faces, project_along, project_body, project_corners, project_curves,
        project_edges, project_faces, project_outline, project_outline_of_faces, project_point, straight,
    };
    pub use ::sketch::{FaceTrace, face_trace};
    /// The outline of a body that turns around an axis: the smallest turned blank around it.
    pub use feature::spun_profile;
}

/// Sculpted bodies: a cage of points and faces, ways to begin one and to change it, and its smooth surface as an exact body.
pub mod form {
    pub use ::form::{
        Cage, CageOf, CageOptions, Chain, Changed, Creased, Cut, Division, EdgeRing, End, Ends, Extruded, Faces,
        Falloff, Fill, FitOptions, Fitted, Grown, Inset, Limits, Loops, Meets, Node, Onto, PipeOptions, QuadOptions,
        SHARPEST, Smooth, Station, Straight, Symmetry, TCage, TFace, Thick, Wall, Way, WeldAt, Welded, along_normals,
        ball, bevel_edges, bridge, cage_of, crease, crease_angle, crease_border, crossing, cuboid, cut_face, cut_faces,
        cylinder, cylindrify, delete_faces, divide_all_flat, divide_faces, edge, edge_loop, edge_ring, edges_between,
        erase_edges, erase_points, even_spacing, extrude_each, extrude_edges, extrude_faces, extruded, face_strip,
        faces_with, fill_hole, fit, fit_points, flatten, insert_loop, insert_point, inset, lofted, match_rim,
        merge_edges, merge_rims, mirrored_half, move_edges, move_faces, move_points, pipe, points_of, pull_soft,
        pull_surface, pulled_onto, quad_ball, quads_of, ring, round_loop, sharp_points, sheet, shortest_way,
        slide_edges, smooth, smooth_body, smoothen, straighten, surface_offset, swept, symmetric, thicken, turned,
        turned_copies, uncrease, unsharp_points, unweld_edges, weld_near, weld_points,
    };
}

/// Making solids: from sizes, from drawings, along paths, between sections.
pub mod solid {
    /// The sum of two bodies, point by point.
    pub use feature::minkowski;
    /// A body brought to a size along x, y and z. [`deform::transformed`](crate::deform::transformed) takes any matrix.
    pub use feature::resized;
    pub use feature::{
        End, Evolved, Extrude, Extrusion, FaceSection, Fit, Loft, LoftEnd, LoftWays, PathCorners, Pipe, PipeSection,
        Revolve, RevolveTo, Section, Space, Spaces, Stand, Start, Sweep, SweepSolid, Thin, TurnUntil, Until, Wall,
        Ways, cone, cuboid, elliptical_cone, evolved, extrude, extrusion, face_section, loft, loft_with, pipe,
        projected_axis, revolve, revolve_aslant, revolve_face, revolve_thin, revolve_thin_to, revolve_to, spaces,
        sphere, sweep, sweep_by, sweep_solid, torus,
    };
    /// A body from a table of heights or from the dots of a picture, in flat facets or smooth.
    pub use feature::{Floor, Heights, MAX_CELLS, Pixels, heights_facets, heights_smooth, picture_heights};
    /// The convex hull of points, areas and bodies.
    pub use feature::{Hulled, hull};
    /// An area pushed up while it turns and changes its size.
    pub use feature::{Twisted, twisted};
    /// Wedges, pyramids, slices and parts of round bodies, and a half space to cut with.
    pub use feature::{
        Wedge, cone_slice, half_space, pyramid, sphere_part, torus_part, torus_slice, twisted_wedge, wedge,
    };
}

/// Springs, and wire along a helix.
pub mod spring {
    pub use feature::{
        Across, Beside, Coil, CoilSize, Hook, Spring, SpringEnd, Wire, coil, compression, tension, wire,
    };
}

pub use feature::hole;
pub use feature::plastic;
pub use feature::thread;

/// Rounding and bevelling edges.
pub mod edge {
    pub use feature::{
        Bevel, BevelSize, Radius, Rounding, Setback, chamfer, chosen, fillet, fillet_and_rules, fillet_soft,
        tangent_chain, tangent_run,
    };
    /// Bevels with a choice of what stands in the corners where they meet.
    pub use feature::{BevelCorner, chamfer_with};
    /// Edges chosen by a rule, a face that becomes round, a ball between faces that do not touch, and one over a whole body.
    pub use feature::{Rule, edges_by_rule, full_round, round_all, round_between};
}

/// Work on the faces of a body: hollow it, lean, move, offset, replace or divide them.
pub mod face {
    pub use feature::merge_faces;
    pub use feature::{
        Around, Corners, Draft, FaceKnife, OwnWall, Shell, Slant, Target, delete_face, draft, move_face, offset_face,
        open_face, replace_face, round_face, shell, split_face,
    };
}

/// Dividing a body, and what lies in several bodies at once.
pub mod split {
    pub use body::partition;
    /// Into what lies behind a surface body and what lies before it.
    pub use body::split as split_in_two;
    pub use feature::{Knife, split};
}

/// Planes, axes, points and places that only help: on faces, edges and points, between them, touching them; the plane that
/// lies best between many points, and the middle line of a pipe.
pub mod helpers {
    pub use feature::helpers::{
        align, align_axes, axis_of, axis_of_curve, axis_square_to, axis_through, best_plane, centre_of,
        centre_of_curve, corner_near, from_point_to_point, middle_line, middle_plane, plane_across, plane_beside,
        plane_of_edges, plane_of_two_lines, plane_through, plane_turned, three_points, tip_of, touching,
        touching_at_angle, two_points, where_edge_meets, where_edges_meet, where_planes_meet, where_two_planes_meet,
    };
}

/// The same thing many times: bodies, faces or whole features in rows, circles and along paths.
pub mod pattern {
    pub use feature::{
        Along, Change, Distance, Feature, Operation, Row, Step, along, circle, circle_level, combined, copies,
        feature_of, grid, hexagonal, joined, mirrored, onto_frames, onto_points, random, repeated, repeated_faces,
        rows, screw, square, varied, without,
    };
    pub use feature::{Overhang, Periodic, Twin, periodic, periodic_together, repeated_cell};
}

/// Bodies from a function in space: gyroids, bars that repeat, and solids filled with them.
pub mod lattice {
    pub use lattice::{
        Bar, Lattice, Skin, Struts, Wall, bars, bars_everywhere, common, cut, fill, fill_body, inside, join,
        join_round, mesh, repeat, skin, skin_by, struts,
    };
}

/// Letters as solids, straight and around a body. Their outlines come from [`sketch::letters`].
pub mod relief {
    pub use feature::{Ends, Relief, Seat, letters_straight, letters_wrapped};
}

/// Bodies that change their shape as a whole: scaled unevenly, sheared, bent, twisted, tapered, stretched, pulled by a net
/// of points, laid around a face, and outlines or reliefs raised from a face or sunk into it.
pub mod deform {
    pub use feature::deform::{
        Between, ControlNet, Deformed, Emboss, Stamp, bend, emboss, reshape, scale_along, stretch, taper, transformed,
        twist, wrap,
    };
}

/// Sheet metal: flat sheet bent into flanges, hems and corners, its flat pattern, sheets between two
/// outlines, punches and louvres, and rips that open a thin-walled solid, which then becomes sheet metal.
pub mod sheet_metal {
    pub use ::sheet::{
        Allowance, Bend, BendLine, BendTable, Chain, Contour, Corner, CornerRelief, Datum, Edge, Extent, Flange,
        FlatPattern, Fold, FoldLine, Form, FormKind, Hem, HemPlace, Jog, Leg, LoftStyle, LoftedFlange, Mark, Panel,
        Position, Punch, Relief, ReliefShape, Rule, Sheet, TEAR, TableKind, rip_between, rip_edge, rip_face, rows,
        wall_thickness,
    };
}

/// Moulds: slopes, undercuts, where the halves part.
pub mod mould {
    pub use feature::{
        Halves, Parting, PartingLine, Slope, Undercut, allow_shrinkage, parting, parting_surface, slopes, split_mould,
        split_silhouette, undercuts,
    };
}

/// Cuts through a body, its shadow and its outline, and curves thrown onto it.
pub mod view {
    pub use body::{
        Coarse, Crossings, Light, Look, Piece, Sections, Seen, Trimmed, Wire, by_parameter, by_parts, crossings,
        crossings_with, light, outline, section, section_of_bodies, shadow, silhouette, together,
    };
    pub use feature::{Throw, project_on, wrap_on};
}

/// Technical drawings: views with visible and hidden lines, sections with hatching, details, dimensions and signs
/// (`notes`), sheets with frame, title block and parts list (`sheet`), and all of it as SVG, PDF and DXF.
pub mod drawing {
    pub use ::drawing::{
        Along, Anchor, BreakLine, Broken, Cut, CutFace, Cutting, Detail, Exploded, Explosion, Fill, Hatching, Ink,
        Kind, Line, Outline, Page, Pattern, Pen, QUICK_TOLERANCE, QuickBody, QuickEdge, QuickLine, Section, Sectioned,
        Shown, Strip, Stroke, View, Words, arc, broken, clipped, cut_faces, cut_sign, detail, dxf, exploded, flat,
        font, hatch, hidden_lines, hidden_lines_and_grid, hidden_lines_of, ink, line, neighbours, notes, pdf,
        quick_ink, quick_lines, removed_section, section_view, sheet, spacing_for, svg, title,
    };
}

/// Parts laid out with a gap: outlines nested on plates of any shape, boxes in containers, rectangles on boards.
pub mod arrange {
    pub use feature::{
        Arrangement, Board, Box3, Container, Filled, Packing, PlacedBox, Pose, Poses, Rect, arrange_boxes,
        arrange_rectangles,
    };
    pub use feature::{
        Layout, MOST_COPIES, MOST_PLATES, MOST_TURNS, Nesting, Part, Placed, Plate, PlateUse, arrange, check_layout,
        clearance, turns_every,
    };
}

/// Boxes, inertia, distances, overlaps, and points inside a body. The first numbers, volume and area, come from
/// [`measure`](crate::measure()).
pub mod measures {
    /// The smallest box, ball and cylinder in any direction, and how far bodies reach.
    pub use body::measure::{
        Ball, Cylinder, Extreme, Least, LeastRound, Proof, Reach, TurnedBox, box_along, smallest_ball, smallest_box,
        smallest_cylinder,
    };
    pub use body::measure::{
        Bounds, Deviation, Gap, Inertia, Nearest, Overlap, Patch, Place, Quantity, Thing, Tree, Value, apart, bounds,
        deviation, exact_inertia, exact_place, inertia, point_on_face, values, values_between,
    };
    /// Which parts of an assembly overlap, touch or come near, which faces do, and the largest distance.
    pub use body::measure::{Clash, ClashKind, ClashOptions, FaceGap, clashes, faces_within, farthest};
    /// Volume, area, length, centre, moments and main axes, each with a largest error.
    pub use body::measure::{MainAxis, Mass, Sure, Warranted, warranted, warranted_curves, warranted_faces};
}

/// Looking at a finished body: what a ray meets, how thick its walls are, how its faces lean, bend and go on into each
/// other, what can be reached, how far two bodies are apart everywhere; the check against limits that lists small faces,
/// short edges and open borders; and which holes, pockets, roundings and bevels a body from a file has.
pub mod inspect {
    pub use ::inspect::{
        Away, Bands, Bend, Beside, Bevelled, Blend, Border, Boss, Bottom, Chain, Checked, EdgeAngle, FaceWidth,
        Features, Flaw, Hole, HoleGroup, HoleKind, Hull, LONG, Level, Limits, Map, Meet, Near, Part, Passes, Pattern,
        Pocket, Reading, Rib, Seam, Smallness, Smooth, Spot, Step, Stripes, Subject, Toward, Turn, Wall, Walls, Weak,
        aligned, free_borders_exact, free_borders_of_mesh, hole_groups, weak_spots, weak_spots_exact,
    };
}

/// Which face of a body came from which face of the bodies it was made of.
pub mod origin {
    pub use body::{Origins, Source, origins, traced};
}

/// The same shape in another form: its exact faces, faces divided, as splines or as Bezier patches, and splines that are
/// planes, cylinders, cones, balls, rings, lines, circles or ellipses.
pub mod convert {
    pub use body::convert::{
        Divided, Division, Recognised, beziers, body, divided, exact, recognised, splines, united,
    };
    pub use geom::recognise;
}

/// Files: STEP, IGES, BREP, STL, 3MF, GLB, USD, DXF, PNG, zip, JSON and fonts.
pub mod file {
    pub use body::{exact, faces};
    pub use io::{
        Assembly, Error, Item, Look, Part, Scene, Sha256, Use, brep, dxf, f3d, font, glb, iges, json, png, sat, sha256,
        step, stl, store, threemf, usd, zip,
    };
    // Triangles from other programs, and outlines as SVG
    pub use io::{Fineness, Model, Picture, Placed, Triangles, Unit, amf, model, obj, off, ply, svg};
}

/// Damaged bodies from files: finding what is wrong with their faces, edges and corners, and repairing it.
pub mod repair {
    pub use body::heal::{Change, Finding, Healed, Kind, Limits, Part, heal, look};
}

/// Triangles and four-sided pieces of a body as fine as one wants, for a printer, a picture or a calculation.
pub mod triangles {
    pub use body::triangles::{
        Corner, Fineness, Finer, Found, Middles, Pattern, Steps, Texture, Triangles, Where, level_within, levels,
        triangles,
    };
}

/// Meshes of triangles from files: repairing them, joining and cutting them although they are not clean, and exact bodies
/// made of them. Any mesh in pieces and in groups of faces (`groups`), its outlines in sections, with fewer or even
/// triangles, with a smoother skin or a wall.
pub mod meshes {
    pub use body::groups;
    pub use mesh::{even, outlines, reduce, repair, smooth, to_body, unclean, wall};
}

/// Designs as a list of steps with settings, formulas and units: a [`Document`](crate::history::Document) builds again only
/// what a change touches, and faces and edges keep their names. Steps of one's own (`custom`), and parts of other designs
/// (`linked`).
pub mod history {
    pub use ::history::{
        Among, At, Built, Changes, Column, Design, Document, Drawn, EdgeRef, Entry, FaceRef, Fates, Files, Folder,
        Group, InMemory, Kept, Kind, Library, Made, Make, Mark, MarkName, Name, Named, NewStep, Operation, Origins,
        Outcome, Parameter, Quantity, Row, Setting, Shown, State, Step, Table, Use, Value, Varied, Work, Workshop,
        changes, checksum, custom, evaluate, is_word, linked, names, read, renamed, write,
    };
}
