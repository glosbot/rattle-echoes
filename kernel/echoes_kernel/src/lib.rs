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
pub use feature::{Axis, mirror, moved, scale, turn};
pub use geom::{DISTANCE, Frame};
pub use num::{Error, Fault, Matrix, Result, Vec2, Vec3, functions};

/// Curves in space, and what can be asked about them.
pub mod curve {
    pub use geom::{
        Conic, Curve, Ends, Follows, Helix, Hyperbola, Parabola, Pulls, Segment, Spline, Way, Whole, crossing,
        curve_tools,
    };
}

/// Exact surfaces, and surface bodies: sheets without a thickness.
pub mod surface {
    pub use feature::surface::{
        Bend, Cutter, Keep, Lean, Lies, Meets, Piece, Ruled, Stitched, Untrim, delete_faces, divided, patch,
        patch_border, reverse, ruled, ruled_between, stitch, stitch_pieces, trim, unstitch, untrim,
    };
    pub use feature::{Beyond, extend, offset, sew, thicken};
    pub use geom::{Derivatives, Finder, Foot, Parallel, SplineSurface, Surface, patches};
}

/// Flat areas between curves: joined, cut, filled with triangles.
pub mod area {
    pub use area2d::{Area, Border, Triangles, area_of, common, cut, enclosed, join, together, triangulate};
}

/// Drawings on a plane: curves, shapes, trimming, offsets, rules with a solver, letters.
pub mod sketch {
    pub use ::sketch::{
        Area, AxisEdge, AxisNode, Border, Corners, Curve, CurveKind, Drawing, Ends, MedialAxis, Roof, RoofEdge,
        RoofFace, RoofNode, Shadow, Side, area_of_face, areas, areas_together, chain, edit, letters, medial_axis,
        offset, offset_areas, offset_both, offset_with, outline_around, paths, project, roof, round_corner, shapes,
        solver,
    };
}

/// Making solids: from sizes, from drawings, along paths, between sections.
pub mod solid {
    pub use feature::{
        End, Evolved, Extrude, Extrusion, FaceSection, Fit, Loft, LoftEnd, LoftWays, PathCorners, Pipe, PipeSection,
        Revolve, RevolveTo, Section, Space, Spaces, Stand, Start, Sweep, SweepSolid, Thin, TurnUntil, Until, Wall,
        Ways, cone, cuboid, elliptical_cone, evolved, extrude, extrusion, face_section, loft, loft_with, pipe,
        projected_axis, revolve, revolve_aslant, revolve_face, revolve_thin, revolve_thin_to, revolve_to, spaces,
        sphere, sweep, sweep_by, sweep_solid, torus,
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
        Bevel, BevelSize, Radius, Rounding, chamfer, chosen, fillet, fillet_and_rules, tangent_chain, tangent_run,
    };
}

/// Work on the faces of a body: hollow it, lean, move, offset, replace or divide them.
pub mod face {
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

/// The same thing many times: bodies, faces or whole features in rows, circles and along paths.
pub mod pattern {
    pub use feature::{
        Along, Change, Distance, Feature, Operation, Row, Step, along, circle, circle_level, combined, copies,
        feature_of, grid, hexagonal, joined, mirrored, onto_frames, onto_points, random, repeated, repeated_faces,
        rows, screw, square, varied, without,
    };
}

/// Letters as solids, straight and around a body. Their outlines come from [`sketch::letters`].
pub mod relief {
    pub use feature::{Ends, Relief, Seat, letters_straight, letters_wrapped};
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
        Coarse, Crossings, Light, Look, Piece, Sections, Seen, Trimmed, Wire, by_parameter, crossings, crossings_with,
        light, outline, section, section_of_bodies, shadow, silhouette, together,
    };
    pub use feature::{Throw, project_on, wrap_on};
}

/// Boxes, inertia, distances, overlaps, and points inside a body. The first numbers, volume and area, come from
/// [`measure`](crate::measure()).
pub mod measures {
    pub use body::measure::{
        Bounds, Gap, Inertia, Nearest, Overlap, Patch, Place, Quantity, Thing, Tree, Value, apart, bounds, exact_place,
        inertia, point_on_face, values, values_between,
    };
}

/// Which face of a body came from which face of the bodies it was made of.
pub mod origin {
    pub use body::{Origins, Source, origins};
}

/// Files: STEP, STL, 3MF, GLB, DXF, PNG, zip, JSON and fonts.
pub mod file {
    pub use body::{exact, faces};
    pub use io::{
        Assembly, Error, Item, Look, Part, Scene, Sha256, Use, dxf, font, glb, json, png, sha256, step, stl, store,
        threemf, zip,
    };
}
