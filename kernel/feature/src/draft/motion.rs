// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! All surfaces of a body, and the lines on which they only touch, while some of its faces lean over.

use super::follow::{ball, between, contact};
use super::lean::{Lean, Pivot, ruling};
use super::net::Net;
use super::place::{Hold, settle};
use crate::checks::missing;
use geom::{Curve, Frame, Surface};
use num::{Error, Result, Vec3};

/// What becomes of an edge along which two faces pass smoothly into each other.
#[derive(Clone, Debug)]
enum Seam {
    /// Both faces stay, or it is no such edge.
    None,
    /// The straight line of a wall that starts at this place of the hinge.
    Ruling(Pivot),
    /// Where a rounding touches.
    Contact,
    /// The hinge that divides a wall.
    Stays(Curve),
}

/// The surfaces as functions of a number from 0, before, to 1.
pub(super) struct Motion {
    base: Vec<Surface>,
    flipped: Vec<bool>,
    leans: Vec<Option<Lean>>,
    /// The angle that each wall gets.
    angles: Vec<f64>,
    seams: Vec<Seam>,
    pull: Vec3,
}

impl Motion {
    /// `smooth` says of every edge whether two faces pass smoothly into each other there. `hinges` are the edges that divide
    /// a wall: they stay.
    #[allow(clippy::too_many_arguments)] // the numbers of one step, each with its name
    pub fn new(
        net: &Net,
        base: Vec<Surface>,
        leans: Vec<Option<Lean>>,
        angles: Vec<f64>,
        smooth: &[bool],
        hinges: &[usize],
        pull: Vec3,
        plane: Option<&Frame>,
    ) -> Result<Motion> {
        let mut seams = Vec::with_capacity(net.edges.len());
        for (edge, smooth) in net.edges.iter().zip(smooth) {
            let [a, b] = edge.faces.map(|face| leans[face].as_ref());
            seams.push(match (a, b) {
                _ if !smooth => Seam::None,
                (None, None) => Seam::None,
                (Some(one), Some(two)) if one.from().is_some() && two.from().is_some() => {
                    if angles[edge.faces[0]] != angles[edge.faces[1]] {
                        return Err(Error::refused("two walls that pass smoothly into each other need the same angle"));
                    }
                    let Some(plane) = plane else { return Err(missing("a wall that goes on smoothly from an edge")) };
                    Seam::Ruling(pivot(net, &base, edge.faces[0], &edge.curve.curve, plane)?)
                }
                _ => Seam::Contact,
            });
        }
        for &edge in hinges {
            seams[edge] = Seam::Stays(net.edges[edge].curve.curve.clone());
        }
        let flipped = net.faces.iter().map(|face| face.flipped).collect();
        Ok(Motion { base, flipped, leans, angles, seams, pull })
    }

    /// Whether a face moves at all.
    pub fn moves(&self, face: usize) -> bool {
        self.leans[face].is_some()
    }

    /// The largest turn of a wall, in radians.
    pub fn turn(&self) -> f64 {
        let turn = |(lean, angle): (&Option<Lean>, &f64)| lean.as_ref()?.from().map(|from| (angle - from).abs());
        self.leans.iter().zip(&self.angles).filter_map(turn).fold(0.0, f64::max)
    }

    /// Whether a surface has to be computed from many places.
    pub fn is_slow(&self) -> bool {
        self.leans.iter().flatten().any(|lean| matches!(lean, Lean::Ruled { .. }))
    }

    pub fn surfaces(&self, part: f64) -> Result<Vec<Surface>> {
        let mut known: Vec<Option<Surface>> = vec![None; self.base.len()];
        for face in 0..self.base.len() {
            self.surface(face, part, &mut known, 0)?;
        }
        known.into_iter().map(|surface| surface.ok_or_else(|| Error::broken("a face without a surface"))).collect()
    }

    fn surface(&self, face: usize, part: f64, known: &mut Vec<Option<Surface>>, depth: usize) -> Result<Surface> {
        if let Some(surface) = &known[face] {
            return Ok(surface.clone());
        }
        if depth > 8 {
            return Err(missing("a slant beside roundings that all depend on each other"));
        }
        let surface = match &self.leans[face] {
            None => self.base[face].clone(),
            Some(Lean::Between { beside: [one, two], away, old, middle }) => {
                let one = self.surface(*one, part, known, depth + 1)?;
                let two = self.surface(*two, part, known, depth + 1)?;
                between([&one, &two], *away, old, *middle)?
            }
            Some(Lean::Ball { beside, radius, middle, frame }) => {
                let mut around = Vec::with_capacity(beside.len());
                for other in beside {
                    around.push(self.surface(*other, part, known, depth + 1)?);
                }
                ball(&around.iter().collect::<Vec<_>>(), *radius, *middle, frame)?
            }
            Some(wall) => {
                let from = wall.from().unwrap_or(0.0);
                wall.at(from + (self.angles[face] - from) * part, self.flipped[face])?
            }
        };
        known[face] = Some(surface.clone());
        Ok(surface)
    }

    /// The line on which the two faces of an edge touch; `None` for an edge at which they cross, or which stays.
    pub fn seam(&self, net: &Net, edge: usize, surfaces: &[Surface], part: f64) -> Result<Option<Curve>> {
        let faces = net.edges[edge].faces;
        Ok(match self.seams.get(edge).unwrap_or(&Seam::None) {
            Seam::None => None,
            Seam::Stays(curve) => Some(curve.clone()),
            Seam::Ruling(pivot) => {
                let face = faces[0];
                let from = self.leans[face].as_ref().and_then(Lean::from).unwrap_or(0.0);
                let angle = from + (self.angles[face] - from) * part;
                let way = ruling(pivot, self.pull, angle)?;
                let direction = way.unit().ok_or_else(|| Error::broken("a wall without a direction"))?;
                Some(Curve::Line { origin: pivot.at, direction })
            }
            Seam::Contact => Some(contact(faces.map(|face| &surfaces[face]), &net.edges[edge].curve.curve)?),
        })
    }
}

/// Where a smooth edge between two walls meets the fixed plane.
fn pivot(net: &Net, base: &[Surface], face: usize, curve: &Curve, plane: &Frame) -> Result<Pivot> {
    let Curve::Line { origin, .. } = curve else {
        return Err(missing("a slant for walls that pass smoothly into each other along a bent line"));
    };
    let holds = [Hold::Along(curve), Hold::Across(plane.origin, plane.z)];
    let at = settle(&holds, *origin);
    let at = at.ok_or_else(|| missing("a slant for walls whose smooth edge runs along the fixed plane"))?;
    let foot = base[face].nearest(at);
    let normal = base[face].normal(foot.u, foot.v).ok_or_else(|| Error::broken("a wall without a normal"))?;
    let out = if net.faces[face].flipped { -normal } else { normal };
    let along = out.cross(plane.z).unit().ok_or_else(|| Error::broken("a hinge without a direction"))?;
    Ok(Pivot { at, along, out })
}
