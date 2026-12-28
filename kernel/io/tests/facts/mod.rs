// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the borders of exact faces say about them, computed apart from the reader.

use geom::{Curve, Surface};
use io::exact::{Body, Color, Loop};
use num::Vec3;

/// The area of each plane face from its borders alone. A border that runs the wrong way round gives a negative one.
pub fn plane_areas(body: &Body) -> Vec<f64> {
    let mut result = Vec::new();
    for face in &body.faces {
        let Surface::Plane { frame } = &face.surface else {
            continue;
        };
        let outside = if face.flipped { -frame.z } else { frame.z };
        let mut area = 0.0;
        for border in &face.loops {
            let Loop::Edges(sides) = border else { continue };
            for side in sides {
                let curve = &body.edges[side.edge as usize].curve;
                let (from, to) = if side.forward { (curve.start, curve.end) } else { (curve.end, curve.start) };
                let sum = |n: usize| {
                    let at = |i: usize| point(&curve.curve, from + (to - from) * i as f64 / n as f64) - frame.origin;
                    (0..n).map(|i| at(i).cross(at(i + 1)).dot(outside) / 2.0).sum::<f64>()
                };
                // Twice as many pieces make the error a quarter
                area += (sum(400) * 4.0 - sum(200)) / 3.0;
                // Where curves do not end exactly in the corner, straight pieces close the border
                let edge = &body.edges[side.edge as usize];
                let corner = |i: u32| body.corners[i as usize] - frame.origin;
                let (first, last) = if side.forward { (edge.start, edge.end) } else { (edge.end, edge.start) };
                let [begin, stop] = [from, to].map(|t| point(&curve.curve, t) - frame.origin);
                area += (corner(first).cross(begin) + stop.cross(corner(last))).dot(outside) / 2.0;
            }
        }
        result.push(area);
    }
    result
}

/// De Boor's way, written apart from the reader's own.
fn point(curve: &Curve, t: f64) -> Vec3 {
    let Curve::Spline(spline) = curve else {
        return curve.point(t);
    };
    let (d, knots) = (spline.degree, &spline.knots);
    let span = knots.partition_point(|&k| k <= t).clamp(d + 1, spline.points.len()) - 1;
    let weight = |i: usize| spline.weights.get(i).copied().unwrap_or(1.0);
    let mut row: Vec<(Vec3, f64)> = (span - d..=span).map(|i| (spline.points[i] * weight(i), weight(i))).collect();
    for level in 1..=d {
        for i in (level..=d).rev() {
            let (low, high) = (knots[span - d + i], knots[span + 1 + i - level]);
            let part = (t - low) / (high - low);
            row[i] = (row[i - 1].0 * (1.0 - part) + row[i].0 * part, row[i - 1].1 * (1.0 - part) + row[i].1 * part);
        }
    }
    row[d].0 * (1.0 / row[d].1)
}

pub fn surface_kind(surface: &Surface) -> &'static str {
    match surface {
        Surface::Plane { .. } => "plane",
        Surface::Cylinder { .. } => "cylinder",
        Surface::Cone { .. } => "cone",
        Surface::Sphere { .. } => "sphere",
        Surface::Torus { .. } => "torus",
        Surface::Spline(_) => "spline",
    }
}

pub fn curve_kind(curve: &Curve) -> &'static str {
    match curve {
        Curve::Line { .. } => "line",
        Curve::Circle { .. } => "circle",
        Curve::Ellipse { .. } => "ellipse",
        Curve::Spline(_) => "spline",
    }
}

/// How far the middle of an edge lies from the surfaces of its faces at most, for the kinds that `geom` can compute.
pub fn off_surface(body: &Body) -> f64 {
    let mut worst: f64 = 0.0;
    for face in &body.faces {
        if surface_kind(&face.surface) == "spline" {
            continue;
        }
        for border in &face.loops {
            let Loop::Edges(sides) = border else { continue };
            for side in sides {
                let curve = &body.edges[side.edge as usize].curve;
                if curve_kind(&curve.curve) != "spline" {
                    let p: Vec3 = curve.curve.point((curve.start + curve.end) * 0.5);
                    worst = worst.max(face.surface.nearest(p).distance.abs());
                }
            }
        }
    }
    worst
}

/// As the web writes it, with the opacity behind it where it is not 1. Empty without a color.
pub fn color(color: Option<&Color>) -> String {
    let Some(color) = color else {
        return String::new();
    };
    let [r, g, b] = color.rgb.map(|c| (c * 255.0).round() as u8);
    let opacity = if color.opacity == 1.0 { String::new() } else { format!("/{:.3}", color.opacity) };
    format!("{r:02x}{g:02x}{b:02x}{opacity}")
}
