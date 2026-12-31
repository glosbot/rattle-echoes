// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Repairs a body whose faces, edges and corners do not fit together, as files hold them.
//!
//! 1. The faces are taken apart, each with its own copy of its outlines (`soup`).
//! 2. Each outline is put in order: sides that stand in the wrong place or run backwards, sides that are too small, ends
//!    that do not meet, a side that is missing, a seam that is there once, ways out and back (`outline`), and outlines
//!    that cross themselves or each other (`cross`). Its direction follows from the side on which it leaves its area.
//! 3. Faces without a width go, and so does the second one of two in the same place (`small`).
//! 4. The outlines are laid beside each other, and what runs side by side becomes one edge (`sew`).
//! 5. An edge that does not lie on both of its faces is put where their surfaces cross, and a corner where its faces
//!    meet (`settle`).
//! 6. The faces are turned until all look outwards, and shells become solids and hollows (`shells`).
//! 7. The result is looked at once more (`look`): what is still outside of the limits is named with its place and size.
//!
//! The surfaces of the file stay as they are, but for a spline surface that ends before its face does. What moves are edges
//! and corners, and none of them farther than the caller allows.

mod cross;
mod fill;
mod kink;
mod lay;
mod look;
mod map;
mod outline;
mod part;
mod pierce;
mod seam;
mod settle;
mod sew;
mod shells;
mod small;
mod soup;

pub use look::look;

use crate::{Body, Shapes, exact};
use num::{Error, Result, Vec3};
use soup::Soup;

/// What counts as a fault, and how far a repair may go. Lengths are in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// How far an edge may lie from its faces, and its ends from its corners.
    pub gap: f64,
    /// An edge that is shorter is a fault.
    pub edge: f64,
    /// A face that is narrower is a fault.
    pub width: f64,
    /// The largest kink inside of a curve or a surface, in radians.
    pub kink: f64,
    /// An outline that comes nearer to itself than this, and two faces that lie nearer on each other, are faults.
    pub near: f64,
    /// Nothing is moved farther than this. A gap that is wider stays, and the answer names it.
    pub reach: f64,
    /// A face that runs all around its surface gets a seam, as many other programs want it.
    pub seams: bool,
    /// A closed flat outline without a face gets one. It is a guess: a sheet with a hole is closed by it as well.
    pub fill: bool,
}

impl Limits {
    /// The threshold values of the car industry for design data, as in MIL-STD-31000A, appendix C: gaps, short edges, narrow
    /// faces, outlines near themselves and faces on each other 0.01 mm, kinks 2 degrees. `reach` is how far edges and
    /// corners may be moved to get there.
    pub fn car_industry(reach: f64) -> Limits {
        Limits {
            gap: 0.01,
            edge: 0.01,
            width: 0.01,
            kink: 2f64.to_radians(),
            near: 0.01,
            reach,
            seams: true,
            fill: false,
        }
    }

    fn check(&self) -> Result<()> {
        let sizes = [self.gap, self.edge, self.width, self.kink, self.near];
        if sizes.iter().any(|size| !(*size >= 0.0 && size.is_finite())) {
            return Err(Error::argument("heal: a limit is below 0 or no number"));
        }
        if !(self.reach >= LEAST && self.reach.is_finite()) {
            return Err(Error::argument(format!("heal: nothing can be repaired with a reach below {LEAST} mm")));
        }
        Ok(())
    }
}

/// The smallest reach. Places that are nearer to each other are the same, in millimetres.
const LEAST: f64 = 1e-6;

/// The kinds of faults.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// The sides of an outline do not follow each other.
    Order,
    /// An outline runs so that its face would lie on its wrong side.
    Direction,
    /// An outline is open; the size is the way between its ends.
    Open,
    /// A face runs all around its surface, and its outline goes along the seam only once or not at all.
    Seam,
    /// An outline crosses itself or another one of its face; the size is the width of what is cut off.
    Crossing,
    /// An outline goes somewhere and comes back the same way; the size is the length of that way.
    Tail,
    /// An outline comes nearer to itself than allowed; the size is the distance.
    Near,
    /// An edge is too short; the size is its length.
    ShortEdge,
    /// A face is too narrow; the size is its width.
    NarrowFace,
    /// A corner does not lie where an edge ends; the size is the distance.
    Corner,
    /// An edge does not lie on its face; the size is the distance.
    Apart,
    /// Two faces have borders of their own where they meet; the size is the largest distance between them.
    Unsewn,
    /// An edge has a face on one side only; the size is its length. In a solid only.
    Free,
    /// An edge has more than two faces, and nothing says which belong together; the size is their number.
    Crowded,
    /// A face looks the other way than its neighbours do.
    Turned,
    /// A shell looks inwards as a whole, or a hollow outwards.
    Inwards,
    /// Two faces lie on each other; the size is their distance.
    Doubled,
    /// Two faces go through each other; the size is how deep a triangle does. Flat ones that cross between two common
    /// corners are divided there. Only `heal` finds it, for `look` makes no triangles.
    Through,
    /// An outline leaves the range of its spline surface; the size is how far.
    Outside,
    /// A curve has a kink; the size is its angle in degrees.
    KinkedCurve,
    /// A surface has a kink; the size is its angle in degrees.
    KinkedSurface,
    /// A flat face is missing inside a closed outline; the size is the length of that outline.
    MissingFace,
}

/// A fault with its place.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    /// What is wrong.
    pub kind: Kind,
    /// The number of the face, in the body that was looked at. `None` when it is about no single face.
    pub face: Option<u32>,
    /// Where it is, in millimetres.
    pub place: Vec3,
    /// How large it is; `Kind` says what is measured and in which unit. 0 where nothing can be measured.
    pub size: f64,
}

/// What `heal` did.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    /// The fault that was repaired. Its face is numbered as in the body from the file.
    pub finding: Finding,
    /// How far edges or corners moved for it, in millimetres; 0 where only the description changed.
    pub moved: f64,
}

/// One body of the answer.
#[derive(Clone, Debug)]
pub struct Part {
    /// Exact faces with common edges, as a file holds them. `solid` says whether they are closed.
    pub faces: exact::Body,
    /// The same with triangles, for the operations of the kernel.
    pub body: Body,
}

/// What `heal` gives back.
#[derive(Clone, Debug)]
pub struct Healed {
    /// The bodies: a solid for each closed outer shell, together with its hollows, then a surface body for each open one.
    pub parts: Vec<Part>,
    /// What was repaired, in the order of the work.
    pub changes: Vec<Change>,
    /// What is still outside of the limits. The faces are numbered through all parts, one after the other.
    pub left: Vec<Finding>,
}

impl Healed {
    /// The solids, or an error that names the first fault that is left, or the first shell that is open. For callers that
    /// go on only with a sound body.
    pub fn solids(self) -> Result<Vec<Part>> {
        if let Some(fault) = self.left.first() {
            return Err(Error::refused(format!("heal: {} faults are left, the first: {fault}", self.left.len())));
        }
        if self.parts.is_empty() || self.parts.iter().any(|part| !part.faces.solid) {
            return Err(Error::refused("heal: the faces do not close"));
        }
        Ok(self.parts)
    }

    /// The largest way that an edge or a corner was moved, in millimetres.
    pub fn moved(&self) -> f64 {
        self.changes.iter().map(|change| change.moved).fold(0.0, f64::max)
    }
}

impl std::fmt::Display for Finding {
    fn fmt(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
        let Vec3 { x, y, z } = self.place;
        write!(out, "{}", self.kind)?;
        if let Some(face) = self.face {
            write!(out, " at face {face}")?;
        }
        write!(out, ", near ({x:.4}, {y:.4}, {z:.4})")?;
        let unit = match self.kind {
            Kind::KinkedCurve | Kind::KinkedSurface => " degrees",
            Kind::Crowded => " faces",
            _ => " mm",
        };
        if self.size > 0.0 { write!(out, ": {:.6}{unit}", self.size) } else { Ok(()) }
    }
}

impl std::fmt::Display for Kind {
    fn fmt(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
        out.write_str(match self {
            Kind::Order => "sides in the wrong order",
            Kind::Direction => "an outline in the wrong direction",
            Kind::Open => "an open outline",
            Kind::Seam => "a missing seam",
            Kind::Crossing => "an outline that crosses itself",
            Kind::Tail => "an outline that goes out and back",
            Kind::Near => "an outline too near to itself",
            Kind::ShortEdge => "a short edge",
            Kind::NarrowFace => "a narrow face",
            Kind::Corner => "a corner beside its edge",
            Kind::Apart => "an edge beside its face",
            Kind::Unsewn => "faces that are not joined",
            Kind::Free => "an edge with one face",
            Kind::Crowded => "an edge with too many faces",
            Kind::Turned => "a face that looks the wrong way",
            Kind::Inwards => "a shell that looks the wrong way",
            Kind::Doubled => "two faces in one place",
            Kind::Through => "two faces that go through each other",
            Kind::Outside => "an outline outside of its surface",
            Kind::KinkedCurve => "a kink in a curve",
            Kind::KinkedSurface => "a kink in a surface",
            Kind::MissingFace => "a missing flat face",
        })
    }
}

/// Repairs a body: puts its outlines in order, closes gaps, takes out what is too small or there twice, joins the faces
/// along their borders and turns them outwards. `exact.solid` and the shells do not count: which faces hang together, and
/// whether they close, is found anew.
///
/// Edges are renewed where their surfaces cross, so a body whose surfaces are right becomes exact again, however far its
/// edges were off within `limits.reach`. Two surfaces that touch smoothly but lie apart keep that distance; it is named in
/// `Healed::left`. Faces keep their names and colors.
///
/// Refused: a number that is none, a surface without a size, a table that names what is not there, an outline that stays
/// open because nothing within `limits.reach` closes it, and a body of which nothing is left. The error names the face and
/// the place. An `Argument` is a limit that is none.
pub fn heal(shapes: &mut Shapes, exact: &exact::Body, limits: &Limits) -> Result<Healed> {
    limits.check()?;
    let mut soup = Soup::new(exact, limits)?;
    kink::curves(&mut soup)?;
    outline::shrink(&mut soup);
    outline::close(&mut soup)?;
    outline::tails(&mut soup);
    cross::cut(&mut soup)?;
    kink::surfaces(&mut soup)?;
    outline::direct(&mut soup)?;
    kink::outside(&mut soup)?;
    small::narrow(&mut soup)?;
    small::doubled(&mut soup)?;
    sew::sew(&mut soup)?;
    part::part(&mut soup);
    seam::dissolve(&mut soup);
    settle::settle(&mut soup)?;
    // Corners that came together may have left an edge without a length
    outline::shrink(&mut soup);
    if limits.fill {
        fill::fill(&mut soup)?;
    }
    seam::add(&mut soup)?;
    let parts = shells::build(shapes, &mut soup, exact)?;
    let mut left = Vec::new();
    let mut before = 0;
    for part in &parts {
        for mut fault in look(&part.faces, limits)? {
            fault.face = fault.face.map(|face| face + before);
            left.push(fault);
        }
        left.extend(pierce::pierced(shapes, part, before));
        before += part.faces.faces.len() as u32;
        // A surface body has free edges by its nature. One that came as a solid does not.
        if exact.solid && !part.faces.solid {
            left.extend(look::free(&part.faces, before - part.faces.faces.len() as u32));
        }
    }
    Ok(Healed { parts, changes: soup.changes, left })
}
