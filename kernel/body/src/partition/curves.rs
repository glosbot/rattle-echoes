// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves divided by solids, by surface bodies and by each other.

use crate::measure::{Place, Thing, Tree, apart, exact_place};
use crate::{Body, Shapes, topology};
use geom::crossing::{Area, curve_and_curve, curve_and_surface};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Matrix, Result, Vec3};
use std::f64::consts::TAU;

/// What is closer together, in millimetres, lies in one place.
const SAME: f64 = 1e-6;
/// So far a point may lie beside a surface on which it lies.
const ON: f64 = 1e-5;

/// A piece of a curve that nothing divides any further.
#[derive(Clone, Debug, PartialEq)]
pub struct CurvePart {
    /// The piece. It runs in the direction of its curve.
    pub curve: Segment,
    /// The number of the curve that it is a part of.
    pub of: u32,
    /// The solids in which it lies, by their numbers among the bodies.
    pub inside: Vec<u32>,
    /// The solids in whose skin it lies, and the surface bodies on whose faces it does.
    pub on: Vec<u32>,
}

/// Divides curves where they meet a face of a body or another curve, also where they only touch it. The parts come curve
/// by curve, each from the beginning of its curve to the end; the part of a circle or an ellipse that runs over its
/// beginning is one part. A closed spline is always divided at its beginning, when it is divided at all.
pub fn divide_curves(shapes: &Shapes, curves: &[Segment], bodies: &[&Body]) -> Result<Vec<CurvePart>> {
    let mut found = Vec::new();
    let refused = |text: &str| Error::refused(format!("divide_curves: {text}"));
    if let Some(i) = curves.iter().position(|c| !(c.end - c.start).is_finite() || c.length() <= SAME) {
        return Err(refused(&format!("curve {} has no length", i + 1)));
    }
    if let Some(i) = bodies.iter().position(|body| body.mesh.triangles.is_empty()) {
        return Err(refused(&format!("body {} is empty", i + 1)));
    }
    let faces = bodies.iter().map(|body| topology(shapes, body)).collect::<Result<Vec<_>>>()?;
    let trees = bodies.iter().map(|body| Tree::new(&body.mesh)).collect::<Result<Vec<_>>>()?;
    let near = |p: Vec3, thing: &Thing| Ok::<f64, Error>(apart(&Thing::Point(p), thing, &Matrix::IDENTITY)?.distance);
    for (number, curve) in curves.iter().enumerate() {
        let mut cuts: Vec<f64> = Vec::new();
        for ((body, topology), tree) in bodies.iter().zip(&faces).zip(&trees) {
            for (face, own) in topology.faces.iter().enumerate() {
                let common = meeting(curve, &shapes.surfaces[own.surface as usize]).map_err(refused)?;
                let thing = Thing::Face { shapes, mesh: &body.mesh, topology, face };
                for (t, point) in common.places {
                    if tree.nearest_within(point, 0.01).is_some() && near(point, &thing)? <= ON {
                        cuts.push(t);
                    }
                }
                if common.along.is_empty() {
                    continue;
                }
                // What runs along a face is divided by its edges
                cuts.extend(ends(curve, &common.along));
                for edge in topology.edges.iter().filter(|edge| edge.faces.contains(&(face as u32))) {
                    let common = curve_and_curve(curve, &edge.curve).map_err(refused)?;
                    cuts.extend(common.places.iter().map(|place| place.t));
                    cuts.extend(ends(curve, &common.along));
                }
            }
        }
        for (_, other) in curves.iter().enumerate().filter(|other| other.0 != number) {
            let common = curve_and_curve(curve, other).map_err(refused)?;
            cuts.extend(common.places.iter().map(|place| place.t));
            cuts.extend(ends(curve, &common.along));
        }
        for piece in pieces(curve, cuts) {
            let middle = piece.curve.point(piece.start + (piece.end - piece.start) * 0.47);
            let mut part = CurvePart { curve: piece, of: number as u32, inside: Vec::new(), on: Vec::new() };
            for (i, body) in bodies.iter().enumerate() {
                let thing = Thing::Body { shapes, mesh: &body.mesh, topology: &faces[i], tree: &trees[i] };
                if body.solid {
                    match exact_place(&thing, middle, ON)? {
                        Some(Place::Inside) => part.inside.push(i as u32),
                        Some(Place::On) => part.on.push(i as u32),
                        _ => {}
                    }
                } else if near(middle, &thing)? <= ON {
                    part.on.push(i as u32);
                }
            }
            found.push(part);
        }
    }
    Ok(found)
}

/// So far beside the tip of a cone, in millimetres, a curve is looked at.
const TIP: f64 = 1e-4;

/// Single places on a curve, by parameter and point, and stretches of it from one parameter to another.
struct Met {
    places: Vec<(f64, Vec3)>,
    along: Vec<(f64, f64)>,
}

/// What a curve and a whole surface have in common, also where the curve passes a point at which the surface has no
/// parameters of its own: a pole of a ball, or the tip of a cone.
fn meeting(curve: &Segment, surface: &Surface) -> std::result::Result<Met, &'static str> {
    let whole = |curve: &Segment, surface: &Surface| -> std::result::Result<Met, &'static str> {
        let common = curve_and_surface(curve, &Area::whole(surface.clone()))?;
        Ok(Met { places: common.places.iter().map(|hit| (hit.t, hit.point)).collect(), along: common.along })
    };
    match surface {
        Surface::Sphere { frame, radius } => {
            // The poles are where the frame has them, so another frame moves them away from the curve
            let mut found = whole(curve, surface);
            for axis in [frame.x, frame.y, frame.x + frame.y + frame.z] {
                if found.is_err()
                    && let Some(frame) = Frame::around(frame.origin, axis)
                {
                    found = whole(curve, &Surface::Sphere { frame, radius: *radius });
                }
            }
            found
        }
        Surface::Cone { frame, radius, half_angle } if half_angle.tan() != 0.0 => {
            let tip = frame.origin - frame.z * (radius / half_angle.tan());
            let t = curve.nearest(tip);
            let [at, way, _] = curve.curve.derivatives(t);
            if (at - tip).length() > SAME {
                return whole(curve, surface);
            }
            let (gap, rising) = (TIP / way.length(), if curve.end > curve.start { 1.0 } else { -1.0 });
            let mut found = Met { places: vec![(t, tip)], along: Vec::new() };
            for (start, end) in [(curve.start, t - gap * rising), (t + gap * rising, curve.end)] {
                if (end - start) * rising <= gap {
                    continue;
                }
                let part = whole(&Segment { curve: curve.curve.clone(), start, end }, surface)?;
                let beside = |x: f64| if (x - t).abs() <= 1.5 * gap { t } else { x };
                found.places.extend(part.places.into_iter().filter(|place| beside(place.0) != t));
                found.along.extend(part.along.into_iter().map(|(from, to)| (beside(from), beside(to))));
            }
            Ok(found)
        }
        _ => whole(curve, surface),
    }
}

/// Where the stretches along something begin and end. One that runs on over the beginning of a circle does not end there.
fn ends(curve: &Segment, along: &[(f64, f64)]) -> Vec<f64> {
    let is = |t: f64, end: f64| (t - end).abs() <= 1e-9 * (1.0 + end.abs());
    let all: Vec<f64> = along.iter().flat_map(|along| [along.0, along.1]).collect();
    let runs_on = [curve.start, curve.end].iter().all(|&end| all.iter().any(|&t| is(t, end)));
    all.into_iter().filter(|&t| !(runs_on && (is(t, curve.start) || is(t, curve.end)))).collect()
}

/// The pieces of a curve between some of its parameters.
fn pieces(curve: &Segment, mut cuts: Vec<f64>) -> Vec<Segment> {
    let at = |t: f64| curve.curve.point(t);
    let turns = matches!(curve.curve, Curve::Circle { .. } | Curve::Ellipse { .. });
    let whole = turns && ((curve.end - curve.start).abs() - TAU).abs() < 1e-9;
    let (first, last) = (curve.start, curve.end);
    let rising = last > first;
    cuts.sort_by(|a, b| if rising { a.total_cmp(b) } else { b.total_cmp(a) });
    // The ends are cuts already; a full circle has none unless something meets it there
    let is_end = |t: f64, end: f64| (at(t) - at(end)).length() <= SAME && (t - end).abs() < 0.5 * (last - first).abs();
    let at_seam = cuts.iter().any(|&t| is_end(t, first) || is_end(t, last));
    cuts.retain(|&t| !is_end(t, first) && !is_end(t, last) && (t - first) * (last - t) > 0.0);
    cuts.dedup_by(|a, b| (at(*a) - at(*b)).length() <= SAME && (*a - *b).abs() < 0.5 * (last - first).abs());
    let segment = |start: f64, end: f64| Segment { curve: curve.curve.clone(), start, end };
    if whole && !at_seam && !cuts.is_empty() {
        let mut all: Vec<Segment> = cuts.windows(2).map(|pair| segment(pair[0], pair[1])).collect();
        all.push(segment(cuts[cuts.len() - 1], cuts[0] + (last - first)));
        return all;
    }
    let stops: Vec<f64> = [first].into_iter().chain(cuts).chain([last]).collect();
    stops.windows(2).map(|pair| segment(pair[0], pair[1])).collect()
}
