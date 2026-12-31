// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surfaces at a distance from another one.

use super::bend::from_derivatives;
use super::bezier::joined_over;
use super::refit::{check_within, refused};
use crate::spline::basis::domain;
use crate::{Ends, SplineSurface, Surface, Way};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// A fitted offset gets at most so many points in a row between two kinks.
const MOST: usize = 400;
/// A normal that turns by more than this, in radians, at a knot is a kink, and there the offset would tear.
const KINK: f64 = 1e-6;

/// A surface at a distance from another one.
#[derive(Clone, Debug, PartialEq)]
pub struct Offset {
    /// The surface. Its normal points to the same side as that of the first one, and the point at (u, v) lies above the
    /// one with the same parameters.
    pub surface: Surface,
    /// How far it is beside the true offset, in millimetres, at the places that were looked at; 0 where it is exact.
    pub gap: f64,
}

/// The surface whose points lie `by` millimetres along the normal, or against it when `by` is below 0.
///
/// Planes, cylinders, cones, spheres and rings give surfaces of their own kind, exactly, and so does a spline surface that
/// is flat. Any other spline surface has no exact offset as a spline: it gets a surface of degree 3 that is at most
/// `within` millimetres beside it.
///
/// Refused: a radius that would vanish, a surface with a kink, places without a normal, and a distance at which the
/// offset folds back because the surface bends more tightly there.
pub fn offset(surface: &Surface, by: f64, within: f64) -> Result<Offset> {
    surface.check().map_err(Error::refused)?;
    check_within(within)?;
    if !by.is_finite() {
        return Err(Error::refused("an offset by a distance that is not finite"));
    }
    let radius = |radius: f64| {
        if radius > super::TOUCH {
            Ok(radius)
        } else {
            Err(Error::refused(format!("nothing is left of the radius after an offset by {by} mm")))
        }
    };
    let exact = match surface.clone().plain() {
        Surface::Plane { mut frame } => {
            if let Surface::Spline(spline) = surface {
                // It keeps its borders and its parameters
                let points = spline.points.iter().map(|&p| p + frame.z * by).collect();
                Surface::Spline(Arc::new(SplineSurface { points, ..(**spline).clone() }))
            } else {
                frame.origin = frame.origin + frame.z * by;
                Surface::Plane { frame }
            }
        }
        Surface::Cylinder { frame, radius: r } => Surface::Cylinder { frame, radius: radius(r + by)? },
        Surface::Sphere { frame, radius: r } => Surface::Sphere { frame, radius: radius(r + by)? },
        Surface::Torus { frame, major, minor } => Surface::Torus { frame, major, minor: radius(minor + by)? },
        Surface::Cone { frame, radius, half_angle } => {
            // The same height stays above the same point only along the axis: the cone moves along its axis instead
            let (sin, cos) = half_angle.sin_cos();
            let mut frame = frame;
            frame.origin = frame.origin - frame.z * (by * sin);
            Surface::Cone { frame, radius: radius + by * cos, half_angle }
        }
        Surface::Spline(spline) => {
            let (surface, gap) = fitted(&spline, by, within)?;
            return Ok(Offset { surface: Surface::Spline(Arc::new(surface)), gap });
        }
    };
    Ok(Offset { surface: exact, gap: 0.0 })
}

/// The stops between which a spline has two derivatives everywhere, and for each part its knots.
fn parts(knots: &[f64], degree: usize) -> Vec<Vec<f64>> {
    let (first, last) = domain(knots, degree);
    let mut inner: Vec<f64> = knots.iter().copied().filter(|&k| first <= k && k <= last).collect();
    inner.dedup();
    let times = |knot: f64| knots.iter().filter(|&&k| k == knot).count();
    let mut result = vec![vec![first]];
    let count = inner.len();
    for (i, &knot) in inner.iter().enumerate().skip(1) {
        if let Some(part) = result.last_mut() {
            part.push(knot);
        }
        if i + 1 < count && times(knot) + 2 > degree {
            result.push(vec![knot]);
        }
    }
    result
}

fn fitted(surface: &SplineSurface, by: f64, within: f64) -> Result<(SplineSurface, f64)> {
    surface.check().map_err(refused)?;
    let (parts_u, parts_v) = (parts(&surface.knots_u, surface.degree_u), parts(&surface.knots_v, surface.degree_v));
    let ends = |parts: &[Vec<f64>]| -> Vec<f64> {
        parts.iter().map(|part| part[0]).chain(parts.last().and_then(|part| part.last()).copied()).collect()
    };
    let (stops_u, stops_v) = (ends(&parts_u), ends(&parts_v));
    let range = |stops: &[f64], i: usize| (stops[i], stops[i + 1]);
    let tiles: Vec<SplineSurface> = (0..parts_u.len())
        .flat_map(|i| (0..parts_v.len()).map(move |j| (i, j)))
        .map(|(i, j)| surface.piece(range(&stops_u, i), range(&stops_v, j)))
        .collect();
    let place = |tile: &SplineSurface, u: f64, v: f64| -> Result<Vec3> {
        let lost = || Error::refused(format!("the surface has no normal at u = {u}, v = {v}"));
        let d = tile.derivatives(u, v);
        let normal = tile.normal(u, v).ok_or_else(lost)?;
        if let Some(bend) = from_derivatives(&d, normal) {
            let tightest = (by * bend.least).max(by * bend.most);
            if tightest >= 1.0 - 1e-6 {
                let radius = 1.0 / (tightest / by).abs();
                return Err(Error::refused(format!(
                    "an offset by {by} mm folds back at u = {u}, v = {v}, where the surface has a radius of {radius:.6} mm"
                )));
            }
        }
        Ok(d.point + normal * by)
    };
    tears(&tiles, &parts_u, &parts_v)?;
    let least = |parts: &[Vec<f64>]| if parts.iter().any(|part| part.len() < 3) { 4 } else { 2 };
    let mut steps = [least(&parts_u), least(&parts_v)];
    loop {
        let finer = |part: &Vec<f64>, steps: usize| -> Vec<f64> {
            let mut places = vec![part[0]];
            for pair in part.windows(2) {
                let at = |k: usize| {
                    if k == steps { pair[1] } else { pair[0] + (pair[1] - pair[0]) * k as f64 / steps as f64 }
                };
                places.extend((1..=steps).map(at));
            }
            places
        };
        let us: Vec<Vec<f64>> = parts_u.iter().map(|part| finer(part, steps[0])).collect();
        let vs: Vec<Vec<f64>> = parts_v.iter().map(|part| finer(part, steps[1])).collect();
        let mut off = [0.0f64; 3];
        let mut pieces = Vec::with_capacity(tiles.len());
        for (number, tile) in tiles.iter().enumerate() {
            let (us, vs) = (&us[number / vs.len()], &vs[number % vs.len()]);
            let mut points = Vec::with_capacity(us.len() * vs.len());
            for &u in us {
                for &v in vs {
                    points.push(place(tile, u, v)?);
                }
            }
            let way = |places: &[f64]| Way { places: places.to_vec(), ends: Ends::Open };
            let piece = SplineSurface::through_grid(&points, &way(us), &way(vs)).map_err(refused)?;
            let middles = |places: &[f64]| places.windows(2).map(|pair| (pair[0] + pair[1]) * 0.5).collect::<Vec<_>>();
            let (across_u, across_v) = (middles(us), middles(vs));
            for (kind, us, vs) in [(0, &across_u, vs), (1, us, &across_v), (2, &across_u, &across_v)] {
                for &u in us {
                    for &v in vs {
                        off[kind] = off[kind].max((piece.point(u, v) - place(tile, u, v)?).length());
                    }
                }
            }
            pieces.push(piece);
        }
        let gap = off[0].max(off[1]).max(off[2]);
        // In the middle between its points it is farthest away, nearly
        if gap <= 0.9 * within {
            return Ok((joined_over(&pieces, &stops_u, &stops_v)?, gap));
        }
        let mut finer = false;
        for (k, places) in [&us, &vs].into_iter().enumerate() {
            if off[k] > 0.4 * within || (off[1 - k] <= 0.4 * within && k == 0) {
                if places.iter().any(|part| 2 * part.len() > MOST) {
                    return Err(Error::refused(format!(
                        "an offset with {MOST} points in a row is still {gap:.3e} mm beside the true one; {within:.3e} mm is allowed"
                    )));
                }
                steps[k] *= 2;
                finer = true;
            }
        }
        if !finer {
            return Err(Error::broken("an offset that does not become finer"));
        }
    }
}

/// Refuses a surface whose normal jumps where two tiles meet.
fn tears(tiles: &[SplineSurface], parts_u: &[Vec<f64>], parts_v: &[Vec<f64>]) -> Result<()> {
    let count_v = parts_v.len();
    let check = |one: &SplineSurface, two: &SplineSurface, u: f64, v: f64| match (one.normal(u, v), two.normal(u, v)) {
        (Some(a), Some(b)) if (a - b).length() > KINK => Err(Error::refused(format!(
            "the surface has a kink at u = {u}, v = {v}, where its offset would tear; divide it there"
        ))),
        _ => Ok(()),
    };
    let samples = |part: &[f64]| -> Vec<f64> {
        let along = |pair: &[f64]| [0.0, 0.3, 0.7, 1.0].map(|share| pair[0] + (pair[1] - pair[0]) * share);
        part.windows(2).flat_map(along).collect()
    };
    for (i, part_u) in parts_u.iter().enumerate() {
        for (j, part_v) in parts_v.iter().enumerate() {
            let own = &tiles[i * count_v + j];
            if i > 0 {
                for v in samples(part_v) {
                    check(&tiles[(i - 1) * count_v + j], own, part_u[0], v)?;
                }
            }
            if j > 0 {
                for u in samples(part_u) {
                    check(&tiles[i * count_v + j - 1], own, u, part_v[0])?;
                }
            }
        }
    }
    Ok(())
}
