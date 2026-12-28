// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves from the numbers of a case, and sheets that the judges' reader can measure.

use crate::judged::{Beside, Case, Ours};
use crate::ours;
use body::exact::{self, Edge, Face, Loop, Shell, Side};
use body::{Body, Mesh, Shapes};
use geom::patches::whole;
use geom::{Curve, DISTANCE, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Result, Vec3};
use std::sync::Arc;

pub fn point(p: &[f64]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

/// A curve as `cases/judges/ops/surfaces_ruled.py` writes it.
pub fn curve(row: &[f64]) -> Segment {
    let rest = &row[1..];
    let (width, inner) = (if row[0] == 2.0 { 4 } else { 3 }, row[0] == 3.0);
    if row[0] == 1.0 {
        let frame = Frame::new(point(rest), point(&rest[3..]), point(&rest[6..])).expect("an axis and a direction");
        let curve = Curve::Circle { frame, radius: rest[9] };
        return Segment { curve, start: rest[10].to_radians(), end: rest[11].to_radians() };
    }
    let points: Vec<Vec3> = rest.chunks(width).map(point).collect();
    if row[0] == 0.0 && points.len() == 2 && points[0] != points[1] {
        let way = points[1] - points[0];
        let curve = Curve::Line { origin: points[0], direction: way.unit().expect("a line") };
        return Segment { curve, start: 0.0, end: way.length() };
    }
    let weights = if width == 4 { rest.chunks(4).map(|p| p[3]).collect() } else { Vec::new() };
    let degree = if inner { 3 } else { points.len() - 1 };
    let steps = points.len() - degree;
    let mut knots = vec![0.0; degree];
    knots.extend((0..=steps).map(|k| k as f64 / steps as f64));
    knots.extend(vec![1.0; degree]);
    whole(Spline { degree, knots, points, weights })
}

/// The surface of `cases/judges/ops/surfaces_tools.py`: 5 by 4 points, degree 3, with a knot at 0.5 along u.
pub fn wave(case: &Case) -> SplineSurface {
    let weights = case.list("weights");
    SplineSurface {
        degree_u: 3,
        degree_v: 3,
        knots_u: vec![0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0],
        knots_v: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        points: case.rows("net").iter().map(|row| point(row)).collect(),
        weights: if weights.len() == 20 { weights } else { Vec::new() },
    }
}

/// A whole surface as a sheet.
pub fn sheet(surface: SplineSurface) -> Result<Ours> {
    surface.check().map_err(num::Error::refused)?;
    let (u, v) = (surface.domain_u(), surface.domain_v());
    piece(Surface::Spline(Arc::new(surface)), u, v)
}

/// The part of a surface between two u and two v as a sheet.
pub fn piece(surface: Surface, u: (f64, f64), v: (f64, f64)) -> Result<Ours> {
    // From several places: opposite corners of a closed surface are the same point
    let first = surface.point(u.0, v.0);
    let far = |i: u32| {
        let share = |k: u32| f64::from(k) / 4.0;
        surface.point(u.0 + (u.1 - u.0) * share(i / 5), v.0 + (v.1 - v.0) * share(i % 5))
    };
    let across = (0..25).map(|i| (far(i) - first).length()).fold(0.0, f64::max);
    let scale = lens(across);
    let surface = larger(surface, scale);
    let patch = surface.facets(u, v, DISTANCE, (&[], &[]))?;
    let count = patch.triangles.len();
    let mesh = Mesh { points: patch.points, triangles: patch.triangles, surfaces: vec![0; count] };
    let shapes = Shapes { surfaces: vec![surface], borders: Vec::new() };
    seen(ours::body(&shapes, &Body { mesh, solid: false })?, scale)
}

/// `body::measure` is up to 2 % wrong on spline surfaces smaller than about 1 mm.
/// So the finished result is looked at through a magnifying glass, and the numbers are brought back.
fn lens(across: f64) -> f64 {
    if across < 1.0 { 1024.0 } else { 1.0 }
}

fn larger(surface: Surface, scale: f64) -> Surface {
    match surface {
        Surface::Spline(spline) if scale != 1.0 => {
            let points = spline.points.iter().map(|&p| p * scale).collect();
            Surface::Spline(Arc::new(SplineSurface { points, ..(*spline).clone() }))
        }
        other => other,
    }
}

fn seen(mut ours: Ours, scale: f64) -> Result<Ours> {
    for (name, value) in &mut ours.values {
        let factor = if name == "area" { scale * scale } else { scale };
        value.iter_mut().for_each(|x| *x /= factor);
    }
    for [area, centre @ ..] in &mut ours.faces {
        *area /= scale * scale;
        centre.iter_mut().for_each(|x| *x /= scale);
    }
    for p in &mut ours.points {
        p.iter_mut().for_each(|x| *x /= scale);
    }
    ours.beside = ours.beside.take().map(|beside| -> Beside {
        Box::new(move |p, n| {
            let (distance, angle) = beside(p.map(|x| x * scale), n);
            (distance / scale, angle)
        })
    });
    Ok(ours)
}

/// The part of a surface inside of a border that is walked with the part on the left.
pub fn cut(surface: Surface, border: &[Segment]) -> Result<Ours> {
    let across = border.iter().map(|curve| curve.length()).fold(0.0, f64::max);
    let scale = lens(across);
    let surface = larger(surface, scale);
    let border: Vec<Segment> = if scale == 1.0 {
        border.to_vec()
    } else {
        let larger = |curve: &Segment| {
            let curve = curve.to_spline();
            whole(Spline { points: curve.points.iter().map(|&p| p * scale).collect(), ..curve })
        };
        border.iter().map(larger).collect()
    };
    let count = border.len() as u32;
    let edges = (0..count).map(|i| Edge { curve: border[i as usize].clone(), start: i, end: (i + 1) % count });
    let sides = (0..count).map(|edge| Side { edge, forward: true }).collect();
    let face = Face { name: String::new(), color: None, surface, flipped: false, loops: vec![Loop::Edges(sides)] };
    let exact = exact::Body {
        name: String::new(),
        color: None,
        solid: false,
        shells: vec![Shell { closed: false, faces: vec![0] }],
        faces: vec![face],
        edges: edges.collect(),
        corners: border.iter().map(Segment::start_point).collect(),
        gap: 1e-5 * scale,
    };
    let mut shapes = Shapes::default();
    let body = body::faces::body(&mut shapes, &exact)?;
    seen(ours::body(&shapes, &body)?, scale)
}
