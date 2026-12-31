// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The quick version of hidden lines, on triangles alone: for pictures and large assemblies (what others call a poly
//! algorithm, such as `HLRBRep_PolyAlgo`).
//!
//! The lines are sides of triangles: sharp and smooth edges that the input names, and outlines, which are sides between
//! a triangle that looks to the viewer and one that does not. Each such side is cut into the parts before which no
//! triangle lies (`hide`), and parts that follow each other become one polyline (`join`).
//!
//! Nothing bends. Edges are as far from the exact ones as the chords of the mesh: at most 1.5 times
//! [`body::Coarse::distance`] for a mesh that [`QuickBody::from_body`] made coarser. An outline is made of sides of
//! facets that happen to lie where the facets turn away, and can be about 4 times as far inside of the exact one (6 times
//! the distance). At a cusp of an outline short whiskers of the length of a facet can stick out. A finer mesh makes both
//! smaller. Curves in which bodies go through each other are not drawn.
//!
//! In perspective the points are carried by a projective map that keeps lines and planes, in which the picture is one
//! seen from far away, with a depth that falls with one over the distance from the eye.

mod hide;
mod input;
mod join;

use crate::View;
use crate::hidden::{Kind, Shown};
use crate::ink::{Ink, Pen};
use num::{Error, Result, Vec2, Vec3};

pub use input::{QuickBody, QuickEdge};

/// How close two things on the drawing, in millimetres, are taken for the same: a line that far below a triangle is not
/// hidden by it, and a triangle that is narrower than this is seen from its side. Far above the rounding of numbers of
/// some metres, far below what a pen shows.
pub const QUICK_TOLERANCE: f64 = 1e-6;

/// The same for ways that are no sides of triangles: nothing of the mesh runs along them, so rounding alone counts.
const FINE: f64 = 1e-9;

/// The eye of a perspective view must be this part of its distance farther than every point, so that the picture does
/// not grow without end.
const BEHIND: f64 = 1e-6;

/// A polyline of a quick view that is wholly visible or wholly hidden.
#[derive(Clone, Debug, PartialEq)]
pub struct QuickLine {
    /// Where it runs, in space. A closed one ends where it begins.
    pub points: Vec<Vec3>,
    /// The same points on the drawing.
    pub flat: Vec<Vec2>,
    /// What it is. A free border of an open mesh is sharp.
    pub kind: Kind,
    /// Nothing lies before it.
    pub visible: bool,
    /// The number of its body among those that were given.
    pub body: usize,
}

/// A point carried to the drawing: x and y on the paper, z the depth, larger when nearer to the viewer.
pub(crate) fn carry(view: &View, point: Vec3) -> Result<Vec3> {
    if !point.is_finite() {
        return Err(Error::argument("a point of a body is not a number"));
    }
    let local = view.place.local(point);
    match view.eye {
        None => Ok(local),
        Some(far) => {
            let gap = far - local.z;
            if gap <= BEHIND * far {
                return Err(Error::refused("a part of a body lies at or behind the eye of the view"));
            }
            Ok(local * (far / gap))
        }
    }
}

/// The way back from [`carry`].
pub(crate) fn lift(view: &View, carried: Vec3) -> Vec3 {
    let local = match view.eye {
        None => carried,
        Some(far) => carried / (1.0 + carried.z / far),
    };
    let place = &view.place;
    place.origin + place.x * local.x + place.y * local.y + place.z * local.z
}

/// The visible and hidden lines of bodies given as triangles, which hide each other and themselves. `tolerance` is in
/// millimetres on the drawing, see [`QUICK_TOLERANCE`].
///
/// Sides that are seen from their end give no line. An argument when a body names a point that is not there, a number
/// is not finite or the tolerance is not above 0; refused when something lies behind the eye of a perspective view.
pub fn quick_lines(bodies: &[QuickBody], view: &View, tolerance: f64) -> Result<Vec<QuickLine>> {
    view.check()?;
    if !(tolerance > 0.0 && tolerance.is_finite()) {
        return Err(Error::argument("the tolerance of a quick view is above 0"));
    }
    let mut carried = Vec::with_capacity(bodies.len());
    for body in bodies {
        body.check()?;
        carried.push(body.points.iter().map(|&p| carry(view, p)).collect::<Result<Vec<_>>>()?);
    }
    let hider = hide::Hider::new(bodies, &carried, tolerance);
    let mut pieces = Vec::new();
    for (number, (body, points)) in bodies.iter().zip(&carried).enumerate() {
        for side in input::drawn(body, points, tolerance) {
            let [a, b] = side.ends;
            let ends = [points[a as usize], points[b as usize]];
            if (ends[1].x - ends[0].x).hypot(ends[1].y - ends[0].y) <= tolerance {
                continue;
            }
            for (from, to, visible) in hider.split(number, side.ends, ends) {
                let at = |t: f64| {
                    let flat = ends[0] + (ends[1] - ends[0]) * t;
                    let space = if t <= 0.0 {
                        body.points[a as usize]
                    } else if t >= 1.0 {
                        body.points[b as usize]
                    } else {
                        lift(view, flat)
                    };
                    (space, Vec2::new(flat.x, flat.y))
                };
                let piece = join::Piece { ends: [at(from), at(to)], kind: side.kind, visible, body: number };
                pieces.push(piece);
            }
        }
    }
    Ok(join::joined(&pieces))
}

/// The parts of straight ways through space, on the drawing, before which no triangle of the bodies lies.
pub(crate) fn uncovered(bodies: &[body::Body], view: &View, ways: &[[Vec3; 2]]) -> Result<Vec<[Vec2; 2]>> {
    let meshes = bodies.iter().map(|body| (body.mesh.points.clone(), body.mesh.triangles.clone()));
    let bodies: Vec<QuickBody> =
        meshes.map(|(points, triangles)| QuickBody { points, triangles, edges: Vec::new() }).collect();
    let mut carried = Vec::with_capacity(bodies.len());
    for body in &bodies {
        carried.push(body.points.iter().map(|&p| carry(view, p)).collect::<Result<Vec<_>>>()?);
    }
    let hider = hide::Hider::new(&bodies, &carried, FINE);
    let mut found = Vec::new();
    for way in ways {
        let [a, b] = [carry(view, way[0])?, carry(view, way[1])?];
        if (b.x - a.x).hypot(b.y - a.y) <= FINE {
            continue;
        }
        // The way belongs to no body, so every triangle can hide it
        let at = |t: f64| Vec2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
        let parts = hider.split(usize::MAX, [0, 0], [a, b]).into_iter().filter(|part| part.2);
        found.extend(parts.map(|(from, to, _)| [at(from), at(to)]));
    }
    Ok(found)
}

/// The lines of a quick view as ink, each with the pen that suits it, as [`ink`](crate::ink) does for exact lines.
pub fn quick_ink(lines: &[QuickLine], shown: Shown) -> Ink {
    let mut ink = Ink::default();
    for line in lines {
        let pen = match (line.kind, line.visible) {
            (Kind::Smooth | Kind::Grid, true) => Pen::Smooth,
            (Kind::Smooth | Kind::Grid, false) => Pen::HiddenSmooth,
            (_, true) => Pen::Visible,
            (_, false) => Pen::Hidden,
        };
        if (line.visible || shown.hidden) && (matches!(line.kind, Kind::Sharp | Kind::Outline) || shown.smooth) {
            ink.path(&line.flat, pen);
        }
    }
    ink
}
