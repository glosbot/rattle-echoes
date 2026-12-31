// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! First guesses for the surface that a spline surface is, from places with their normals and curvatures.
//!
//! - A cylinder: its axis is square to all normals.
//! - A cone: its normals have one angle to the axis, and all tangent planes go through the tip.
//! - A ball: the squares of the distances from the middle are equal.
//! - A ring: one of the two main curvatures is 1 / minor everywhere, and the middles of these circles lie on the circle
//!   with the radius `major`.

use super::round;
use crate::curve_tools::SurfaceBend;
use crate::{Frame, SplineSurface, Surface};
use num::{Vec3, solve};
use std::f64::consts::FRAC_PI_2;

/// Places along each direction, and altogether.
const PLACES: usize = 4;
const LEAST: usize = 9;
const MOST: usize = 24;

/// What is known about a place.
pub struct Look {
    pub point: Vec3,
    pub normal: Vec3,
    bend: SurfaceBend,
}

/// Places all over the surface that have a normal. A side that is only a point has none, so the places keep away from the
/// borders by a part of a step.
pub fn looks(spline: &SplineSurface) -> Vec<Look> {
    let steps = |knots: &[f64], degree: usize| {
        let mut own: Vec<f64> = knots[degree..knots.len() - degree].to_vec();
        own.dedup();
        let pieces = own.len() - 1;
        let count = (pieces * PLACES).clamp(LEAST, MOST.max(pieces.min(2 * MOST)));
        // Along the pieces, not along the parameter: short pieces count as much as long ones
        let place = |k: usize| {
            let at = (k as f64 + 0.5) / count as f64 * pieces as f64;
            let piece = (at as usize).min(pieces - 1);
            own[piece] + (own[piece + 1] - own[piece]) * (at - piece as f64)
        };
        (0..count).map(place).collect::<Vec<f64>>()
    };
    let (us, vs) = (steps(&spline.knots_u, spline.degree_u), steps(&spline.knots_v, spline.degree_v));
    let surface = Surface::Spline(std::sync::Arc::new(spline.clone()));
    let look = |u: f64, v: f64| {
        let bend = surface.bend(u, v).ok()?;
        Some(Look { point: bend.point, normal: bend.normal, bend })
    };
    us.iter().flat_map(|&u| vs.iter().map(move |&v| (u, v))).filter_map(|(u, v)| look(u, v)).collect()
}

pub fn plane(looks: &[Look]) -> Option<Surface> {
    let places: Vec<Vec3> = looks.iter().map(|look| look.point).collect();
    Some(Surface::Plane { frame: round::plane(&places)? })
}

pub fn cylinder(looks: &[Look]) -> Option<Surface> {
    let [axis, ..] = round::axes(looks.iter().map(|look| look.normal));
    let frame = Frame::around(middle(looks), axis)?;
    let flat: Vec<[f64; 2]> = looks.iter().map(|look| frame.local(look.point)).map(|p| [p.x, p.y]).collect();
    let ([x, y], radius) = round::flat_circle(&flat)?;
    Some(Surface::Cylinder { frame: Frame { origin: frame.point(Vec3::new(x, y, 0.0)), ..frame }, radius })
}

pub fn cone(looks: &[Look]) -> Option<Surface> {
    let mean = round::middle(&looks.iter().map(|look| look.normal).collect::<Vec<_>>());
    let [axis, ..] = round::axes(looks.iter().map(|look| look.normal - mean));
    let base = middle(looks);
    let rows = looks.iter().map(|look| {
        let n = look.normal;
        ([n.x, n.y, n.z], n.dot(look.point - base))
    });
    let [x, y, z] = round::fitted(rows)?;
    let tip = base + Vec3::new(x, y, z);
    // The wall opens along the axis from the tip to the places
    let axis = if axis.dot(base - tip) < 0.0 { -axis } else { axis };
    let half_angle = mean.dot(axis).abs().min(1.0).asin();
    if !(half_angle > 1e-9 && half_angle < FRAC_PI_2 - 1e-9) {
        return None;
    }
    // The origin beside the places: from there a turn moves them least
    let height = (base - tip).dot(axis);
    let frame = Frame::around(tip + axis * height, axis)?;
    Some(Surface::Cone { frame, radius: height * half_angle.tan(), half_angle })
}

pub fn ball(looks: &[Look]) -> Option<Surface> {
    let base = middle(looks);
    let mut matrix = [[0.0; 4]; 4];
    let mut right = [0.0; 4];
    for look in looks {
        let p = look.point - base;
        let row = [p.x, p.y, p.z, 1.0];
        for i in 0..4 {
            right[i] += row[i] * p.dot(p);
            for j in 0..4 {
                matrix[i][j] += row[i] * row[j];
            }
        }
    }
    let [x, y, z, rest] = solve(matrix, right)?;
    let centre = Vec3::new(x, y, z) / 2.0;
    let radius = (rest + centre.dot(centre)).sqrt();
    (radius > 0.0).then_some(Surface::Sphere { frame: Frame { origin: base + centre, ..Frame::WORLD }, radius })
}

/// Rings, one for each of the two main curvatures that could be that of the tube, the more even one first.
pub fn rings(looks: &[Look]) -> Vec<Surface> {
    let count = looks.len() as f64;
    let ring = |way: usize| {
        let of = |look: &Look| look.bend.curvatures[way];
        let mean = looks.iter().map(of).sum::<f64>() / count;
        let uneven = looks.iter().map(|look| (of(look) - mean).abs()).fold(0.0, f64::max) / mean.abs();
        if !(uneven < 0.5) {
            return None;
        }
        // A curvature above 0 bends towards the normal
        let middles: Vec<Vec3> = looks.iter().map(|look| look.point + look.normal / mean).collect();
        let (frame, major) = round::circle(&middles)?;
        Some((uneven, Surface::Torus { frame, major, minor: 1.0 / mean.abs() }))
    };
    let mut found: Vec<(f64, Surface)> = [0, 1].into_iter().filter_map(ring).collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, surface)| surface).collect()
}

fn middle(looks: &[Look]) -> Vec3 {
    looks.iter().fold(Vec3::ZERO, |sum, look| sum + look.point) / looks.len().max(1) as f64
}
