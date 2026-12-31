// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surfaces near points that have no order.

use super::base::{Base, range};
use super::net::Laid;
use super::plate::{Energy, Grid, Plate, Want};
use super::refit::check_within;
use crate::{Frame, Surface};
use num::{Error, Result, Vec3};

/// How many cells the finest surface has along its longer side.
const FINEST: usize = 64;
/// So far, as a part of its size, the surface reaches beyond the outermost points.
const BEYOND: f64 = 0.01;

/// The smoothest surface that passes all points at `within` millimetres at most, as a spline of degree 5. The points need no
/// order, and there may be gaps between them; it bends little where there are none.
///
/// It is laid out on `base`, without one on the plane that lies nearest to the points; there, no two points may lie above
/// each other at different heights. So a scan of half a tube needs the tube as its base. The surface covers a rectangle on
/// the base, a little larger than the one around the points.
///
/// Refused: fewer than four points, points on a line, and points that no surface with 64 cells in a row comes near enough
/// to, because they scatter more than that. The error says how near it came.
pub fn near_points(points: &[Vec3], base: Option<&Surface>, within: f64) -> Result<Laid> {
    check_within(within)?;
    if points.len() < 4 {
        return Err(Error::refused("a surface near points needs four of them"));
    }
    if !points.iter().all(|p| p.length().is_finite()) {
        return Err(Error::refused("a point is infinite or not a number"));
    }
    if let Some(surface) = base {
        surface.check().map_err(Error::refused)?;
    }
    let base = match base {
        Some(surface) => Base::of(surface, points)?,
        None => Base::plane(nearest_plane(points)?),
    };
    let places: Vec<[f64; 2]> = points.iter().map(|&p| base.place(p)).collect();
    let range = range(&places, BEYOND)?;
    let weight = 1.0 / points.len() as f64;
    let wants: Vec<Want> = points
        .iter()
        .zip(&places)
        .map(|(&value, &at)| Want { at, parts: vec![([0, 0], 1.0)], value, weight })
        .collect();
    let mut best = f64::INFINITY;
    let mut cells = 4;
    while cells <= FINEST {
        let grid = Grid::new(range, cells);
        let start = base.sheet(&grid)?;
        let plate = Plate::new(grid, None, Energy::Bending);
        let trial = |stiff: f64| -> Result<Laid> {
            let surface = plate.nearly(&start, &wants, stiff)?.surface();
            let gaps = points.iter().zip(&places).map(|(&p, at)| (surface.point(at[0], at[1]) - p).length());
            Ok(Laid { gap: gaps.fold(0.0, f64::max), surface })
        };
        // The stiffest plate that still comes near enough
        let mut found: Option<(f64, Laid)> = None;
        for power in 0..=13 {
            let stiff = 10f64.powi(-power);
            let laid = trial(stiff)?;
            best = best.min(laid.gap);
            if laid.gap <= within {
                found = Some((stiff, laid));
                break;
            }
        }
        if let Some((mut stiff, mut laid)) = found {
            for _ in 0..4 {
                let more = trial(stiff * 1.7)?;
                if more.gap > within {
                    break;
                }
                (stiff, laid) = (stiff * 1.7, more);
            }
            return Ok(laid);
        }
        cells *= 2;
    }
    Err(Error::refused(format!(
        "no smooth surface passes the points within {within:.3e} mm: the nearest one is {best:.3e} mm beside one of them; two \
         points may lie above each other, or they scatter more"
    )))
}

/// The plane with the smallest sum of squares of the distances.
fn nearest_plane(points: &[Vec3]) -> Result<Frame> {
    let middle = points.iter().fold(Vec3::ZERO, |sum, &p| sum + p) / points.len() as f64;
    let mut m = [[0.0f64; 3]; 3];
    for &p in points {
        let d = p - middle;
        let d = [d.x, d.y, d.z];
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += d[i] * d[j];
            }
        }
    }
    let mut axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    // Jacobi's turns bring the matrix to its axes
    for _ in 0..50 {
        let off = m[0][1].abs() + m[0][2].abs() + m[1][2].abs();
        if off <= 1e-15 * (m[0][0] + m[1][1] + m[2][2]) {
            break;
        }
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            if m[p][q] == 0.0 {
                continue;
            }
            let angle = 0.5 * (2.0 * m[p][q]).atan2(m[q][q] - m[p][p]);
            let (s, c) = angle.sin_cos();
            for k in 0..3 {
                let (a, b) = (m[k][p], m[k][q]);
                (m[k][p], m[k][q]) = (c * a - s * b, s * a + c * b);
            }
            for k in 0..3 {
                let (a, b) = (m[p][k], m[q][k]);
                (m[p][k], m[q][k]) = (c * a - s * b, s * a + c * b);
            }
            for axis in &mut axes {
                let (a, b) = (axis[p], axis[q]);
                (axis[p], axis[q]) = (c * a - s * b, s * a + c * b);
            }
        }
    }
    let size = [m[0][0], m[1][1], m[2][2]];
    let mut order = [0, 1, 2];
    order.sort_by(|&a, &b| size[a].total_cmp(&size[b]));
    if size[order[1]] <= 1e-12 * size[order[2]] || size[order[2]] <= 0.0 {
        return Err(Error::refused("the points lie on a line"));
    }
    let axis = |k: usize| Vec3::new(axes[0][k], axes[1][k], axes[2][k]);
    let normal = axis(order[0]);
    // Up rather than down, so that it does not depend on the order of the turns
    let up = [normal.z, normal.y, normal.x].into_iter().find(|t| t.abs() > 1e-9).unwrap_or(1.0);
    let normal = if up < 0.0 { -normal } else { normal };
    Frame::new(middle, normal, axis(order[2])).ok_or_else(|| Error::refused("the points lie on a line"))
}
