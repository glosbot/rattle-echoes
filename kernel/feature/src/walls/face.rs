// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A face and the surface to which it moves.

use super::base::Base;
use super::{GAP, at};
use crate::ground::Ground;
use body::{Body, Shapes, Topology};
use geom::{Surface, angle_near};
use num::{Error, Fault, Result, Vec3};
use std::f64::consts::TAU;
use std::rc::Rc;

/// A face of the solid.
pub(super) struct Face<'a> {
    /// What to call it in an error.
    pub name: String,
    /// The surface on which it lies now.
    ground: Rc<Ground<'a>>,
    /// 1 where the normal of the surface leads out of the solid, -1 where it leads into it.
    pub side: f64,
    /// How far it moves out of the solid, in millimetres.
    pub out: f64,
    /// Where it lies then, or why there is no room for it.
    pub moved: std::result::Result<Surface, Error>,
}

/// Seen from a place: how far out of the moved face it lies, and the direction out of the solid there.
#[derive(Clone, Copy)]
pub(super) struct Look {
    pub above: f64,
    pub normal: Vec3,
    /// Away from the axis or the centre of the surface: it turns around when a place comes to their other side.
    away: Vec3,
    /// The parameters on the surface.
    foot: (f64, f64),
}

impl Look {
    /// Whether two places lie on the same side of the axis or the centre of the face.
    pub fn is_beside(&self, other: &Look) -> bool {
        self.away.dot(other.away) > 0.0
    }
}

impl<'a> Face<'a> {
    /// The same face when it has gone a part of its way.
    pub fn part(&self, part: f64) -> Face<'a> {
        let (ground, moved) = (Rc::clone(&self.ground), self.moved.clone());
        Face { name: self.name.clone(), ground, side: self.side, out: self.out * part, moved }
    }

    /// From the face as it is when it has gone the share `part` of its way. `last` is what was seen from a place nearby.
    pub fn look(&self, place: Vec3, part: f64, last: Option<&Look>) -> Option<Look> {
        let foot = self.ground.nearest(place, last.map(|last| last.foot));
        let normal = self.ground.surface.normal(foot.u, foot.v)? * self.side;
        let away = match self.surface() {
            // The normal of a flat cone hardly changes from one side of its axis to the other
            Surface::Cone { frame, .. } => frame.x * foot.u.cos() + frame.y * foot.u.sin(),
            _ => normal,
        };
        let above = foot.distance * self.side - self.out * part;
        (above.is_finite()).then_some(Look { above, normal, away, foot: (foot.u, foot.v) })
    }

    /// The same from a place that lies on the face as it is. The walk from `last` counts only when it comes there.
    pub fn here(&self, place: Vec3, last: Option<&Look>) -> Option<Look> {
        let walked = last.and_then(|last| self.look(place, 0.0, Some(last)));
        walked.filter(|look| look.above.abs() < THERE).or_else(|| self.look(place, 0.0, None))
    }

    /// It has no room where it goes.
    pub fn vanishes(&self) -> bool {
        self.moved.is_err()
    }

    /// The surface on which it lies now.
    pub fn surface(&self) -> &Surface {
        self.ground.surface
    }

    /// The parameters of the place on that surface nearest to another one.
    pub fn foot(&self, place: Vec3) -> (f64, f64) {
        let foot = self.ground.nearest(place, None);
        (foot.u, foot.v)
    }

    /// The error for a face that has no room left where it goes.
    pub fn gone(&self) -> Error {
        if let Err(error) = &self.moved {
            return error.clone();
        }
        Error::missing(&no_room(&self.name, self.out), "feature")
    }
}

/// An edge lies this near to its faces, in millimetres, also where a file or a spline is not quite exact.
const THERE: f64 = 1e-5;

fn no_room(name: &str, out: f64) -> String {
    format!("a wall behind which {name} vanishes: {} mm is too much for it", out.abs())
}

/// Is a surface bent so sharply that nobody can tell it from an edge?
fn is_crease(surface: &Surface) -> bool {
    match surface {
        Surface::Cylinder { radius, .. } | Surface::Sphere { radius, .. } => *radius < CREASE,
        Surface::Torus { minor, .. } => *minor < CREASE,
        Surface::Plane { .. } | Surface::Cone { .. } | Surface::Spline(_) => false,
    }
}

/// A rounding with a smaller radius than this, in millimetres, is left out. The sharp edge in its place lies less than
/// half of that beside it, which is less than `thin` lets a wall be too thin.
const CREASE: f64 = 1e-5;

/// All faces of a solid with the distances that they move outwards. `splines` come from `base::splines`.
pub(super) fn faces<'a>(
    shapes: &'a Shapes,
    body: &Body,
    topology: &Topology,
    out: &[f64],
    splines: &'a [Option<Base>],
) -> Result<Vec<Face<'a>>> {
    if out.len() != topology.faces.len() {
        return Err(Error::argument("a distance for each face is needed"));
    }
    // The faces around another one can close the place that it leaves. Where they cannot, a solid may need more than is
    // written here, but a sheet would be torn
    let gone = |text: String| if body.solid { Error::missing(&text, "feature") } else { Error::refused(text) };
    let mut result = Vec::with_capacity(out.len());
    for (number, (face, &out)) in topology.faces.iter().zip(out).enumerate() {
        let spline = splines.get(number).and_then(Option::as_ref);
        let base = spline.map_or(&shapes.surfaces[face.surface as usize], |spline| &spline.surface);
        let side = if face.reversed { -1.0 } else { 1.0 };
        let name = name(shapes, topology, number);
        let moved = if out == 0.0 {
            Ok(base.clone())
        } else {
            let range = spline.map_or_else(|| range(base, body, &face.triangles), |spline| spline.range);
            match base.parallel(side * out, range, GAP) {
                Ok(parallel) if is_crease(&parallel.surface) => Err(gone(no_room(&name, out))),
                Ok(parallel) => Ok(parallel.surface),
                Err(error) if error.fault == Fault::Refused => {
                    Err(gone(format!("a wall behind which {name} vanishes ({})", error.text)))
                }
                Err(error) => return Err(Error { text: format!("{name}: {}", error.text), ..error }),
            }
        };
        result.push(Face { name, ground: Rc::new(Ground::new(base)), side, out, moved });
    }
    Ok(result)
}

/// The least and the largest u and v of a face, as far as `Surface::parallel` asks for them.
fn range(surface: &Surface, body: &Body, triangles: &[u32]) -> [(f64, f64); 2] {
    let feet = |triangle: u32| {
        body.mesh.triangles[triangle as usize].map(|corner| surface.nearest(body.mesh.points[corner as usize]).v)
    };
    let v = match surface {
        Surface::Cone { .. } => {
            let all = triangles.iter().flat_map(|triangle| feet(*triangle));
            all.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| (low.min(v), high.max(v)))
        }
        Surface::Torus { .. } => around(triangles.iter().map(|triangle| feet(*triangle))),
        _ => (0.0, 0.0),
    };
    [(0.0, TAU), v]
}

/// The shortest stretch of angles that holds some angles, three by three beside each other; a whole turn when nothing
/// is left out.
fn around(triangles: impl Iterator<Item = [f64; 3]>) -> (f64, f64) {
    let (mut all, mut widest): (Vec<f64>, f64) = (Vec::new(), 0.0);
    for [a, b, c] in triangles {
        let (b, c) = (angle_near(b, a), angle_near(c, a));
        widest = widest.max(a.max(b).max(c) - a.min(b).min(c));
        all.extend([a, b, c].map(|angle| angle.rem_euclid(TAU)));
    }
    all.sort_unstable_by(f64::total_cmp);
    let (Some(&first), Some(&last)) = (all.first(), all.last()) else { return (0.0, TAU) };
    let mut gap = (first + TAU - last, last, first + TAU);
    for pair in all.windows(2) {
        if pair[1] - pair[0] > gap.0 {
            gap = (pair[1] - pair[0], pair[0], pair[1]);
        }
    }
    // A step within a triangle is no gap
    if gap.0 > widest + 1e-9 { (gap.2, gap.1 + TAU) } else { (0.0, TAU) }
}

/// What to call a face of a solid: its number, its kind and where it is.
pub(crate) fn name(shapes: &Shapes, topology: &Topology, number: usize) -> String {
    let face = &topology.faces[number];
    let kind = match &shapes.surfaces[face.surface as usize] {
        Surface::Plane { .. } => "flat".to_string(),
        Surface::Cylinder { radius, .. } => format!("a cylinder with the radius {radius} mm"),
        Surface::Cone { .. } => "a cone".to_string(),
        Surface::Sphere { radius, .. } => format!("a ball with the radius {radius} mm"),
        Surface::Torus { minor, .. } => format!("a ring with the radius {minor} mm"),
        Surface::Spline(_) => "a spline surface".to_string(),
    };
    format!("face {number} ({kind}, around {})", at(face.centre))
}
