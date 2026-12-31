// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Every place of a body that breaks a limit: the check that a design office runs before data leaves the house.
//!
//! The limits are a value ([`Limits`]). The ready set [`Limits::CARS`] holds the threshold values for design data of
//! MIL-STD-31000A, appendix C; [`Limits::OWN`] holds what this kernel asks of its own bodies.
//!
//! [`weak_spots`] looks at a `body::Body`, also one that is broken: first at its triangles (open borders, edges with
//! three triangles, turned and flat triangles, numbers that are not finite), then at its faces and edges as far as they
//! can still be worked out. [`weak_spots_exact`] looks at the exact faces that a STEP file holds, before anything is
//! mended.
//!
//! Widths of faces: the mean width is twice the area over the length of the border (as measuring programs take it). For a
//! long face (length above [`LONG`] times the mean width) the width is the widest place instead: the largest distance
//! from the longest edge to the others. Then a wedge that runs out is not called narrow because it is thin at one end.

mod exact;
mod faces;
mod lists;
mod mesh;
mod width;

pub use exact::{free_borders_exact, weak_spots_exact};
pub use lists::{EdgeAngle, Smallness, Turn};
pub use mesh::{Chain, free_borders_of_mesh};
pub use width::{FaceWidth, LONG};

use num::{Error, Result, Vec3};

/// The limits of a check. Lengths in millimetres, angles in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// Largest distance between an edge and one of its faces, and between the end of an edge and its corner.
    pub gap: f64,
    /// No edge is shorter.
    pub shortest: f64,
    /// No face is narrower.
    pub narrowest: f64,
    /// Largest kink inside a curve or a surface.
    pub kink: f64,
    /// Borders of one face that are no neighbours, and a curve with itself, keep at least this distance.
    pub near: f64,
    /// Faces that are no neighbours keep at least this distance where they run beside each other.
    pub coincide: f64,
    /// Above this angle between two faces, and up to `kink`, an edge counts as almost smooth (information only).
    pub smooth: f64,
    /// A face whose length is more than this many times its width is a sliver.
    pub slender: f64,
    /// Two faces that meet at a smaller angle than this make a knife edge.
    pub knife: f64,
}

impl Limits {
    /// MIL-STD-31000A, appendix C: gap 0.01 mm, edge and face at least 0.01 mm, kink 2 degrees, nearness 0.01 mm. The
    /// standard says nothing about slivers and knives: here faces over 1000 times as long as wide and angles below 2
    /// degrees.
    pub const CARS: Limits = Limits {
        gap: 0.01,
        shortest: 0.01,
        narrowest: 0.01,
        kink: 2.0 * DEGREE,
        near: 0.01,
        coincide: 0.01,
        smooth: 0.1 * DEGREE,
        slender: 1000.0,
        knife: 2.0 * DEGREE,
    };
    /// What this kernel asks of itself: gaps of 0.001 mm and kinks of 0.1 degrees; else as [`Limits::CARS`].
    pub const OWN: Limits = Limits { gap: 0.001, kink: 0.1 * DEGREE, smooth: 0.1 * DEGREE, ..Limits::CARS };

    /// An `Argument` when a limit is not a number of at least 0.
    pub(crate) fn check(&self) -> Result<()> {
        let all = [
            self.gap,
            self.shortest,
            self.narrowest,
            self.kink,
            self.near,
            self.coincide,
            self.smooth,
            self.slender,
            self.knife,
        ];
        if all.iter().all(|limit| *limit >= 0.0) {
            return Ok(());
        }
        Err(Error::argument("every limit must be a number of at least 0"))
    }
}

/// One degree in radians.
pub(crate) const DEGREE: f64 = std::f64::consts::PI / 180.0;

/// What breaks a limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Flaw {
    /// A point of the mesh is not a finite number. Value: how many.
    NotFinite,
    /// A triangle without area. Value: its height in mm.
    FlatTriangle,
    /// Triangles that run against their neighbours. Value: how many of them hang together.
    TurnedTriangles,
    /// An open border in a body that is to be closed. Value: its length in mm. `way` holds its points.
    OpenBorder,
    /// An edge with more than two triangles or faces. Value: how many.
    CrowdedEdge,
    /// An edge off one of its faces. Value: the distance in mm.
    Gap,
    /// An edge that does not end in its corner. Value: the distance in mm.
    CornerGap,
    /// A loop whose edges do not follow on each other. Value: the distance in mm.
    OpenLoop,
    /// An edge shorter than the limit. Value: its length in mm.
    ShortEdge,
    /// A face narrower than the limit. Value: its width in mm.
    NarrowFace,
    /// A face far longer than wide. Value: length over width.
    Sliver,
    /// A kink inside a curve or a surface. Value: the angle in radians.
    Kink,
    /// A border of a face, or a curve, that nearly touches itself. Value: the distance in mm.
    NearItself,
    /// Two faces that lie on each other. Value: the distance in mm.
    FacesTogether,
    /// The normal of a face against that of its surface, or a whole body inside out. Value: see the text of the fault.
    TurnedFace,
    /// Two faces that meet at a very small angle. Value: the angle between them in radians.
    Knife,
}

/// One place that breaks a limit.
#[derive(Clone, Debug, PartialEq)]
pub struct Weak {
    /// What is wrong.
    pub flaw: Flaw,
    /// The measured value; its unit stands at [`Flaw`].
    pub value: f64,
    /// The limit that it breaks, in the same unit; 0 where none may be at all.
    pub limit: f64,
    /// A place of the fault, in millimetres.
    pub point: Vec3,
    /// The numbers of the faces, where they are known: of the topology, or of `exact::Body::faces`.
    pub faces: Vec<u32>,
    /// The numbers of the edges, where they are known.
    pub edges: Vec<u32>,
    /// For an open border the points along it, the first again at the end; else empty.
    pub way: Vec<Vec3>,
}

impl Weak {
    pub(crate) fn at(flaw: Flaw, value: f64, limit: f64, point: Vec3) -> Weak {
        Weak { flaw, value, limit, point, faces: Vec::new(), edges: Vec::new(), way: Vec::new() }
    }
}

/// The answer of a check.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Checked {
    /// Every place that breaks a limit, in the order of the faults of [`Flaw`].
    pub weak: Vec<Weak>,
    /// Why faces and edges were not measured, where the body is too broken for that. `None` when everything was looked
    /// at.
    pub unmeasured: Option<String>,
}

impl Checked {
    /// Nothing breaks a limit and everything was looked at.
    pub fn is_sound(&self) -> bool {
        self.weak.is_empty() && self.unmeasured.is_none()
    }

    /// How many places have this fault.
    pub fn count(&self, flaw: Flaw) -> usize {
        self.weak.iter().filter(|weak| weak.flaw == flaw).count()
    }
}

/// Every place where a body breaks a limit.
///
/// Open borders are a fault only where the body claims to be solid; for a surface body ask
/// [`free_borders_of_mesh`]. Where the triangles are too broken for faces and edges, the answer says so in
/// `unmeasured` and holds what the triangles alone show. A body without triangles is refused.
pub fn weak_spots(shapes: &body::Shapes, body: &body::Body, limits: &Limits) -> Result<Checked> {
    limits.check()?;
    if body.mesh.triangles.is_empty() {
        return Err(Error::refused("a body without triangles has nothing to check"));
    }
    let mut checked = Checked::default();
    let clean = mesh::look(body, &mut checked.weak)?;
    let examined = body::topology(shapes, &clean).and_then(|topology| {
        let subject = crate::Subject::new(shapes, &clean, &topology)?;
        subject.weak_faces(limits, &mut checked.weak)
    });
    if let Err(error) = examined {
        checked.unmeasured = Some(format!("faces and edges were not measured: {error}"));
    }
    checked.weak.sort_by_key(|a| a.flaw);
    Ok(checked)
}
