// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Moving, turning and resizing a shape until the squares of its distances from places are least (Gauss and Newton).

use crate::{Curve, Frame, Surface};
use num::{Vec3, solve};
use std::array::from_fn;
use std::f64::consts::FRAC_PI_2;

/// Ways in which a shape can change: moved along x, y and z, turned around x, y and z, and two sizes.
const WAYS: usize = 8;
/// Rounds; from a fair guess four or five are enough.
const ROUNDS: usize = 40;
/// What is added to the sums, so that a way in which the shape can slide along itself changes nothing.
const EASE: f64 = 1e-13;

type Row = ([f64; WAYS], f64);

/// The steps for which the rows, each a way in which one distance changes and that distance, are least.
fn step(rows: &[Row]) -> Option<[f64; WAYS]> {
    let size: [f64; WAYS] = from_fn(|k| rows.iter().map(|(row, _)| row[k] * row[k]).sum::<f64>().sqrt());
    let scale = size.map(|size| if size > 0.0 { 1.0 / size } else { 0.0 });
    let mut matrix = [[0.0; WAYS]; WAYS];
    let mut right = [0.0; WAYS];
    for (row, off) in rows {
        for i in 0..WAYS {
            let own = row[i] * scale[i];
            right[i] -= own * off;
            for j in 0..WAYS {
                matrix[i][j] += own * row[j] * scale[j];
            }
        }
    }
    for i in 0..WAYS {
        matrix[i][i] = if scale[i] > 0.0 { matrix[i][i] + EASE } else { 1.0 };
    }
    let found = solve(matrix, right)?;
    Some(from_fn(|k| found[k] * scale[k]))
}

/// A frame moved and turned a little.
fn stepped(frame: &Frame, step: &[f64; WAYS]) -> Option<Frame> {
    let turn = frame.vector(Vec3::new(step[3], step[4], step[5]));
    let origin = frame.origin + frame.vector(Vec3::new(step[0], step[1], step[2]));
    Frame::new(origin, frame.z + turn.cross(frame.z), frame.x + turn.cross(frame.x))
}

/// How the distance to a place changes when the shape moves and turns: the foot of the place goes with it.
fn moving(frame: &Frame, normal: Vec3, foot: Vec3) -> [f64; WAYS] {
    let arm = foot - frame.origin;
    let mut row = [0.0; WAYS];
    for (k, axis) in [frame.x, frame.y, frame.z].into_iter().enumerate() {
        row[k] = -normal.dot(axis);
        row[k + 3] = -normal.dot(axis.cross(arm));
    }
    row
}

/// Repeats steps as long as the largest distance falls. `rows` gives `None` where a shape has become none.
fn repeated<T: Clone>(
    first: T,
    rows: &dyn Fn(&T) -> Vec<Row>,
    change: &dyn Fn(&T, &[f64; WAYS]) -> Option<T>,
) -> (T, f64) {
    let largest = |rows: &[Row]| rows.iter().map(|row| row.1.abs()).fold(0.0, f64::max);
    let sum = |rows: &[Row]| rows.iter().map(|row| row.1 * row.1).sum::<f64>();
    let mut own = rows(&first);
    let mut best = (first.clone(), largest(&own), sum(&own));
    let (mut now, mut idle) = (first, 0);
    for _ in 0..ROUNDS {
        let Some(next) = step(&own).and_then(|step| change(&now, &step)) else { break };
        own = rows(&next);
        let (most, squares) = (largest(&own), sum(&own));
        if !squares.is_finite() {
            break;
        }
        idle = if squares < 0.5 * best.2 { 0 } else { idle + 1 };
        if squares < best.2 {
            best = (next.clone(), most, squares);
        }
        if idle > 3 {
            break;
        }
        now = next;
    }
    (best.0, best.1)
}

/// The surface of the same kind that lies nearest to the places, and the largest distance of one of them.
pub fn surface(first: Surface, places: &[Vec3]) -> (Surface, f64) {
    let rows = |surface: &Surface| -> Vec<Row> { places.iter().map(|&p| row(surface, p)).collect() };
    repeated(first, &rows, &changed)
}

fn row(surface: &Surface, p: Vec3) -> Row {
    let foot = surface.nearest(p);
    let (point, normal) = surface.point_and_normal(foot.u, foot.v);
    let Some(normal) = normal else { return ([0.0; WAYS], foot.distance) };
    let outwards = |frame: &Frame| normal.dot(frame.x * foot.u.cos() + frame.y * foot.u.sin());
    let mut row = match surface {
        Surface::Plane { frame }
        | Surface::Cylinder { frame, .. }
        | Surface::Cone { frame, .. }
        | Surface::Sphere { frame, .. }
        | Surface::Torus { frame, .. } => moving(frame, normal, point),
        Surface::Spline(_) => [0.0; WAYS],
    };
    match surface {
        Surface::Plane { .. } | Surface::Spline(_) => {}
        Surface::Cylinder { .. } | Surface::Sphere { .. } => row[6] = -1.0,
        Surface::Cone { frame, half_angle, .. } => {
            let out = outwards(frame);
            // A move along the axis is the same as another radius
            row[2] = 0.0;
            row[6] = -out;
            row[7] = -out * foot.v / half_angle.cos().powi(2);
        }
        Surface::Torus { frame, .. } => {
            row[6] = -outwards(frame);
            row[7] = -1.0;
        }
    }
    // A turn around the own axis changes nothing
    row[5] = 0.0;
    if let Surface::Sphere { .. } = surface {
        (row[3], row[4]) = (0.0, 0.0);
    }
    (row, foot.distance)
}

fn changed(surface: &Surface, step: &[f64; WAYS]) -> Option<Surface> {
    let radius_of = |radius: f64, by: f64| Some(radius + by).filter(|radius| *radius > 0.0 && radius.is_finite());
    Some(match surface {
        Surface::Plane { frame } => Surface::Plane { frame: stepped(frame, step)? },
        Surface::Cylinder { frame, radius } => {
            Surface::Cylinder { frame: stepped(frame, step)?, radius: radius_of(*radius, step[6])? }
        }
        Surface::Cone { frame, radius, half_angle } => {
            let half_angle = Some(half_angle + step[7]).filter(|angle| angle.abs() < FRAC_PI_2 - 1e-6)?;
            Surface::Cone { frame: stepped(frame, step)?, radius: radius + step[6], half_angle }
        }
        Surface::Sphere { frame, radius } => {
            Surface::Sphere { frame: stepped(frame, step)?, radius: radius_of(*radius, step[6])? }
        }
        Surface::Torus { frame, major, minor } => Surface::Torus {
            frame: stepped(frame, step)?,
            major: radius_of(*major, step[6])?,
            minor: radius_of(*minor, step[7])?,
        },
        Surface::Spline(_) => return None,
    })
}

/// The same for a circle or an ellipse. Each place counts twice: how high it is above the plane of the curve, and how far
/// beside the curve it lies in the plane.
pub fn curve(first: Curve, places: &[Vec3]) -> (Curve, f64) {
    let rows = |curve: &Curve| -> Vec<Row> { places.iter().flat_map(|&p| curve_rows(curve, p)).collect() };
    let (found, _) = repeated(first, &rows, &curve_changed);
    let far = |p: &Vec3| (found.point(found.nearest(*p)) - *p).length();
    let most = places.iter().map(far).fold(0.0, f64::max);
    (found, most)
}

fn curve_rows(curve: &Curve, p: Vec3) -> [Row; 2] {
    let (Curve::Circle { frame, .. } | Curve::Ellipse { frame, .. }) = curve else { return [([0.0; WAYS], 0.0); 2] };
    let t = curve.nearest(p);
    let [foot, along, _] = curve.derivatives(t);
    let Some(normal) = along.cross(frame.z).unit() else { return [([0.0; WAYS], 0.0); 2] };
    let mut beside = moving(frame, normal, foot);
    match curve {
        Curve::Circle { .. } => {
            beside[5] = 0.0;
            beside[6] = -1.0;
        }
        _ => {
            beside[6] = -normal.dot(frame.x) * t.cos();
            beside[7] = -normal.dot(frame.y) * t.sin();
        }
    }
    [(moving(frame, frame.z, foot), (p - foot).dot(frame.z)), (beside, (p - foot).dot(normal))]
}

fn curve_changed(curve: &Curve, step: &[f64; WAYS]) -> Option<Curve> {
    match curve {
        Curve::Circle { frame, radius } => {
            let radius = Some(radius + step[6]).filter(|radius| *radius > 0.0)?;
            Some(Curve::Circle { frame: stepped(frame, step)?, radius })
        }
        Curve::Ellipse { frame, major, minor } => {
            let frame = stepped(frame, step)?;
            let (major, minor) = (major + step[6], minor + step[7]);
            if !(major > 0.0 && minor > 0.0) {
                return None;
            }
            // The larger radius lies along x
            let turned = Frame { x: frame.y, y: -frame.x, ..frame };
            let (frame, major, minor) = if minor > major { (turned, minor, major) } else { (frame, major, minor) };
            Some(Curve::Ellipse { frame, major, minor })
        }
        _ => None,
    }
}
