// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A whole ball at the end of a rod, which it touches along a circle.
//!
//! The facets of a ball crowd around its two poles. Where the circle runs through them the ball and the rod do not get the
//! same edges, and their facets cross many times: the border came out in dozens of pieces, with crumbs beside it. A whole
//! ball looks the same from everywhere, so its poles are turned onto the axis of the rod first. A face of a ball that
//! belongs to a larger body stays as it is.

use crate::Mesh;
use geom::{Frame, Surface};
use num::Vec3;

/// Each body that is such a ball, with its facets turned; `None` for all others.
pub fn turned(surfaces: &[Surface], bodies: &[&Mesh], tolerance: f64) -> Vec<Option<Mesh>> {
    let balls: Vec<_> = bodies.iter().map(|body| whole_ball(surfaces, body)).collect();
    if balls.iter().all(Option::is_none) {
        return vec![None; bodies.len()];
    }
    // The surfaces of each body, each once
    let numbers = |body: &Mesh| {
        let mut numbers = body.surfaces.clone();
        numbers.sort_unstable();
        numbers.dedup();
        numbers.into_iter().filter_map(|number| surfaces.get(number as usize)).collect::<Vec<_>>()
    };
    let faces: Vec<Vec<&Surface>> = bodies.iter().map(|body| numbers(body)).collect();
    let turn = |(at, ball): (usize, Option<(Frame, f64)>)| {
        let (own, radius) = ball?;
        let others = || (0..).zip(&faces).filter(|(other, _)| *other != at).flat_map(|(_, faces)| faces);
        // The same ball in another body has the same facets as this one, and has to keep them
        let is_same = |surface: &&&Surface| {
            matches!(surface, Surface::Sphere { frame, radius: other }
                if (frame.origin - own.origin).length() + (other - radius).abs() <= 2.0 * geom::DISTANCE)
        };
        if others().any(|surface| is_same(&surface)) {
            return None;
        }
        let rod = others().find_map(|surface| rod(surface, own.origin, radius, tolerance))?;
        let place = |p: &Vec3| rod.point(own.local(*p));
        Some(Mesh { points: bodies[at].points.iter().map(place).collect(), ..bodies[at].clone() })
    };
    balls.into_iter().enumerate().map(turn).collect()
}

/// Its frame and its radius when a body is nothing but one ball.
fn whole_ball(surfaces: &[Surface], body: &Mesh) -> Option<(Frame, f64)> {
    let first = *body.surfaces.first()?;
    match surfaces.get(first as usize)? {
        Surface::Sphere { frame, radius } if body.surfaces.iter().all(|&other| other == first) => {
            Some((*frame, *radius))
        }
        _ => None,
    }
}

/// The axis, around the middle of a ball, of a round surface that the ball touches along a circle.
fn rod(surface: &Surface, middle: Vec3, ball: f64, tolerance: f64) -> Option<Frame> {
    let near = |a: f64, b: f64| (a - b).abs() <= 2.0 * geom::DISTANCE + tolerance;
    let (frame, wide) = match surface {
        Surface::Cylinder { frame, radius } => (*frame, *radius),
        // Square to its wall
        Surface::Cone { frame, radius, half_angle } => {
            (*frame, (radius + frame.local(middle).z * half_angle.tan()) * half_angle.cos())
        }
        _ => return None,
    };
    let at = frame.local(middle);
    (near(at.x.hypot(at.y), 0.0) && near(wide.abs(), ball)).then_some(Frame { origin: middle, ..frame })
}
