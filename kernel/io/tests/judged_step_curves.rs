// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Reading single curves and points and the curves on surfaces (PCURVE) from STEP files, against OpenCascade and numbers
//! worked out by hand (`cases/judged/step_curves`).

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
#[allow(dead_code)] // the curves need no bodies with faces
mod placed;

use geom::Segment;
use io::step::{Shape, Step, Thing, Trace};
use judged::{Case, Ours};
use num::{Error, Matrix, Result, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

/// Gauss places and weights on -1 to 1.
const GAUSS: [(f64, f64); 5] = [
    (-0.906_179_845_938_664, 0.236_926_885_056_189_1),
    (-0.538_469_310_105_683, 0.478_628_670_499_366_5),
    (0.0, 0.568_888_888_888_888_9),
    (0.538_469_310_105_683, 0.478_628_670_499_366_5),
    (0.906_179_845_938_664, 0.236_926_885_056_189_1),
];

/// So many places along a curve on a surface find the ends of u and v.
const ENDS: u32 = 4096;

/// The single curves and points of a file, each where its part stands.
fn singles(step: &Step) -> Result<(Vec<Segment>, Vec<Vec3>)> {
    let (mut curves, mut points) = (Vec::new(), Vec::new());
    for (product, place) in placed::places(&step.model) {
        for single in step.extra.singles.iter().filter(|single| single.product == product) {
            match &single.shape {
                Shape::Point(p) => points.push(place.point(*p)),
                Shape::Curve(pieces) => {
                    for piece in pieces {
                        let moved = if place == Matrix::IDENTITY { Some(piece.clone()) } else { piece.moved(&place) };
                        curves.push(moved.ok_or_else(|| Error::broken("a place that does not only turn and move"))?);
                    }
                }
            }
        }
    }
    Ok((curves, points))
}

/// The length of curves and the centre of it.
fn length(curves: &[Segment]) -> (f64, Vec3) {
    let (mut length, mut moment) = (0.0, Vec3::ZERO);
    for curve in curves {
        // So many pieces that one knot of a spline is not far from the end of one
        let pieces = 2000;
        let half = (curve.end - curve.start) / f64::from(pieces) / 2.0;
        for i in 0..pieces {
            let middle = curve.start + half * f64::from(2 * i + 1);
            for (at, weight) in GAUSS {
                let [p, along, _] = curve.curve.derivatives(middle + half * at);
                let piece = weight * half.abs() * along.length();
                length += piece;
                moment = moment + p * piece;
            }
        }
    }
    (length, moment / length)
}

fn box_of(curves: &[Segment], points: &[Vec3]) -> Vec<f64> {
    let ends = curves.iter().flat_map(|curve| {
        let (low, high) = curve.bounds();
        [low, high]
    });
    let all = ends.chain(points.iter().copied());
    let mut low = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut high = -low;
    for p in all {
        low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
        high = Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
    }
    vec![low.x, low.y, low.z, high.x, high.y, high.z]
}

fn list(v: Vec3) -> Vec<f64> {
    vec![v.x, v.y, v.z]
}

/// How many curves on surfaces there are, how far the farthest lies beside its edge, and for each kind of elementary
/// surface the least and the most of u and v.
fn traces(step: &Step) -> Result<Vec<(String, Vec<f64>)>> {
    let mut gap = 0.0f64;
    let mut ends: BTreeMap<&str, [f64; 4]> = BTreeMap::new();
    for Trace { spot, edge, path, .. } in &step.extra.traces {
        let Thing::Face(body, face) = spot.thing else {
            return Err(Error::broken("a curve on a surface that names no face"));
        };
        let body = &step.model.products[spot.product].bodies[body];
        let surface = &body.faces[face as usize].surface;
        let edge = &body.edges[*edge as usize].curve;
        let kind = match surface {
            geom::Surface::Plane { .. } => Some("plane"),
            geom::Surface::Cylinder { .. } => Some("cylinder"),
            geom::Surface::Cone { .. } => Some("cone"),
            geom::Surface::Sphere { .. } => Some("sphere"),
            geom::Surface::Torus { .. } => Some("torus"),
            geom::Surface::Spline(_) => None,
        };
        let along = |i: u32| path.curve.point(path.start + (path.end - path.start) * f64::from(i) / f64::from(ENDS));
        let turns: [bool; 2] = match surface {
            geom::Surface::Cylinder { .. } | geom::Surface::Cone { .. } | geom::Surface::Sphere { .. } => [true, false],
            geom::Surface::Torus { .. } => [true, true],
            _ => [false, false],
        };
        // A whole turn is the same place: each curve is taken where its middle lies in the first turn
        let middle = (0..=ENDS).map(along).fold(Vec3::ZERO, |sum, p| sum + p) / f64::from(ENDS + 1);
        let home = |turns: bool, middle: f64| if turns { -((middle + 1e-6) / TAU).floor() * TAU } else { 0.0 };
        let shift = Vec3::new(home(turns[0], middle.x), home(turns[1], middle.y), 0.0);
        for i in 0..=ENDS {
            let at = along(i) + shift;
            let p = surface.point(at.x, at.y);
            if i % (ENDS / 64) == 0 {
                gap = gap.max((p - edge.curve.point(edge.nearest(p))).length());
            }
            if let Some(kind) = kind {
                let one = ends.entry(kind).or_insert([at.x, at.x, at.y, at.y]);
                *one = [one[0].min(at.x), one[1].max(at.x), one[2].min(at.y), one[3].max(at.y)];
            }
        }
    }
    let mut values = vec![("traces".to_string(), vec![step.extra.traces.len() as f64]), ("gap".into(), vec![gap])];
    values.extend(ends.into_iter().map(|(kind, ends)| (format!("uv_{kind}"), ends.to_vec())));
    Ok(values)
}

fn made(case: &Case) -> Result<Ours> {
    let step = placed::read(case.word("file"), true)?;
    if !step.left_out.is_empty() || !step.repairs.is_empty() {
        return Err(Error::broken(format!("left out {:?}, repairs {:?}", step.left_out, step.repairs)));
    }
    let mut ours = Ours::default();
    if case.name.starts_with("trace_") && case.name != "trace_only_curves" {
        ours.values = traces(&step)?;
        return Ok(ours);
    }
    let (mut curves, points) = singles(&step)?;
    if case.name == "trace_only_curves" {
        // The edges of the cylinder, which the file has only on the faces
        let edges = placed::bodies(&step)?.into_iter().flat_map(|body| body.edges);
        curves.extend(edges.map(|edge| edge.curve));
    }
    let (length, centre) = length(&curves);
    ours.values = vec![("box".into(), box_of(&curves, &points)), ("count".into(), vec![points.len() as f64])];
    if !curves.is_empty() {
        ours.values.push(("length".into(), vec![length]));
        ours.values.push(("centre".into(), list(centre)));
    }
    Ok(ours)
}

#[test]
fn step_curves() {
    judged::compare("step_curves", made);
}
