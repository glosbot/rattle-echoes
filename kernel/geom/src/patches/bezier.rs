// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bezier patches: surfaces that are one polynomial, and the way there and back.

use super::mixed::Mixed;
use super::refit::refused;
use crate::SplineSurface;
use crate::spline::basis::{MAX_DEGREE, spans};
use crate::spline::net::join;
use num::{Error, Result, Vec3};

/// The Bezier patch of a net of points, `points[i * count_v + j]`, over u and v from 0 to 1. The degrees are one less than
/// the numbers of points in a row. `weights` has one number for each point, or none when all are 1.
pub fn bezier(points: &[Vec3], count_v: usize, weights: &[f64]) -> Result<SplineSurface> {
    if count_v < 2 || !points.len().is_multiple_of(count_v) || points.len() < 2 * count_v {
        return Err(Error::refused("a net needs two rows of two points at least, all of the same length"));
    }
    let degree = [points.len() / count_v - 1, count_v - 1];
    if degree[0].max(degree[1]) > MAX_DEGREE {
        return Err(Error::refused(format!("a row has more than {} points", MAX_DEGREE + 1)));
    }
    let knots = |degree: usize| [vec![0.0; degree + 1], vec![1.0; degree + 1]].concat();
    let surface = SplineSurface {
        degree_u: degree[0],
        degree_v: degree[1],
        knots_u: knots(degree[0]),
        knots_v: knots(degree[1]),
        points: points.to_vec(),
        weights: weights.to_vec(),
    };
    surface.check().map_err(refused)?;
    Ok(surface)
}

/// The Bezier patches that make up a surface, row by row along v, and how many are in a row. Each keeps its range of u and
/// v, so that it is the same surface there.
pub fn bezier_pieces(surface: &SplineSurface) -> Result<(Vec<SplineSurface>, usize)> {
    surface.check().map_err(refused)?;
    let steps = |knots: &[f64], degree: usize| -> Vec<(f64, f64)> {
        spans(knots, degree).into_iter().map(|i| (knots[i], knots[i + 1])).collect()
    };
    let (us, vs) = (steps(&surface.knots_u, surface.degree_u), steps(&surface.knots_v, surface.degree_v));
    let mut pieces = Vec::with_capacity(us.len() * vs.len());
    for &u in &us {
        let strip = surface.piece(u, surface.domain_v());
        pieces.extend(vs.iter().map(|&v| strip.piece(u, v)));
    }
    Ok((pieces, vs.len()))
}

/// One surface of several that lie side by side along v and row behind row along u, `pieces[i * count_v + j]`. Neighbours
/// must have the same border within `TOUCH`, with the same shares of the parameter. Each piece gets an equal share of u and
/// v from 0 to 1. The surface may have kinks between them.
pub fn joined(pieces: &[SplineSurface], count_v: usize) -> Result<SplineSurface> {
    if count_v == 0 || pieces.is_empty() || !pieces.len().is_multiple_of(count_v) {
        return Err(Error::refused("the number of pieces does not fit the rows"));
    }
    let even = |count: usize| (0..=count).map(|i| i as f64 / count as f64).collect::<Vec<_>>();
    joined_over(pieces, &even(pieces.len() / count_v), &even(count_v))
}

/// The same with the parameters at which the pieces begin and end.
pub(super) fn joined_over(pieces: &[SplineSurface], stops_u: &[f64], stops_v: &[f64]) -> Result<SplineSurface> {
    for piece in pieces {
        piece.check().map_err(refused)?;
    }
    let mut rows: Vec<SplineSurface> = Vec::with_capacity(stops_u.len() - 1);
    for pieces in pieces.chunks(stops_v.len() - 1) {
        rows.push(row(pieces, stops_v)?.swapped().surface(true)?);
    }
    row(&rows, stops_u)?.swapped().surface(true)
}

/// Pieces one after the other along v, each from one stop to the next. Along u they keep the range of the first.
fn row(pieces: &[SplineSurface], stops: &[f64]) -> Result<Mixed> {
    let (from_u, to_u) = pieces[0].domain_u();
    let whole = |surface: &SplineSurface| {
        let (u, v) = (surface.domain_u(), surface.domain_v());
        let mut mixed = Mixed::of(&surface.piece(u, v));
        for (knots, (from, to)) in mixed.knots.iter_mut().zip([u, v]) {
            knots.iter_mut().for_each(|knot| *knot = (*knot - from) / (to - from));
        }
        mixed
    };
    // A sum with nothing but the other pieces in it brings all to the same degrees and knots
    let all: Vec<Mixed> = pieces.iter().map(whole).collect();
    let alike: Vec<Mixed> = (0..all.len())
        .map(|own| Mixed::sum(all.iter().enumerate().map(|(k, mixed)| (mixed.clone(), f64::from(k == own))).collect()))
        .collect();
    let (degree, width) = (alike[0].degree, alike[0].count_v());
    let count = alike.len();
    let mut knots = vec![stops[0]; degree[1] + 1];
    for (k, piece) in alike.iter().enumerate() {
        let place = |knot: f64| if knot == 1.0 { stops[k + 1] } else { stops[k] + (stops[k + 1] - stops[k]) * knot };
        let own = &piece.knots[1];
        knots.extend(own[degree[1] + 1..own.len() - degree[1] - 1].iter().map(|&knot| place(knot)));
        // Where two pieces meet, the knot is there as often as the degree
        knots.extend(vec![place(1.0); degree[1] + usize::from(k + 1 == count)]);
    }
    let lines = alike[0].net.len() / width;
    let mut net = Vec::new();
    for i in 0..lines {
        let mut factor = 1.0;
        for (k, piece) in alike.iter().enumerate() {
            let line = &piece.net[i * width..(i + 1) * width];
            if k > 0 {
                let before: &crate::spline::net::Weighted = &net[net.len() - 1];
                let gap = (before.point() - line[0].point()).length();
                if gap > super::TOUCH {
                    return Err(Error::refused(format!("neighbouring pieces are {gap:.6} mm apart")));
                }
                factor = before.w / line[0].w;
            }
            net.extend(line[usize::from(k > 0)..].iter().map(|q| join(&[q.point()], &[q.w * factor])[0]));
        }
    }
    // All lines of one piece have to be scaled alike, or its inside would change
    let even = |k: usize| {
        let first = |i: usize| net[i * (net.len() / lines) + k].w / alike_weight(&alike, width, i, k);
        (1..lines).all(|i| (first(i) / first(0) - 1.0).abs() < 1e-9)
    };
    if !(0..net.len() / lines).all(even) {
        return Err(Error::missing("joining pieces whose weights along the common border differ", "surfaces"));
    }
    let place = |&knot: &f64| if knot == 1.0 { to_u } else { from_u + (to_u - from_u) * knot };
    Ok(Mixed { degree, knots: [alike[0].knots[0].iter().map(place).collect(), knots], net })
}

/// The weight that a point of a joined line has in the piece it comes from.
fn alike_weight(pieces: &[Mixed], width: usize, line: usize, place: usize) -> f64 {
    let (piece, own) = if place == 0 { (0, 0) } else { ((place - 1) / (width - 1), (place - 1) % (width - 1) + 1) };
    pieces[piece].net[line * width + own].w
}
