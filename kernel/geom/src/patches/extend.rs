// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surfaces made longer.

use super::mixed::Mixed;
use super::refit::refused;
use crate::SplineSurface;
use crate::spline::net::{Rows, Weighted};
use num::{Error, Result};

/// One of the four borders of a surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Border {
    /// Where u is lowest.
    LowU,
    /// Where u is highest.
    HighU,
    /// Where v is lowest.
    LowV,
    /// Where v is highest.
    HighV,
}

/// How a surface goes on behind its border.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Going {
    /// Along straight lines, tangent to the surface.
    Straight,
    /// With the curvature that it has at the border.
    Bent,
    /// As its last piece goes on by itself. Far beyond the border such a surface can run away.
    Same,
}

/// The same surface, longer at one border. The lines across the border grow by `by` millimetres at least, the one that
/// moves slowest by just that. The parameters of the old part stay; the range grows by as much as the new part needs.
///
/// Refused: a surface that is closed that way, a border without a direction, and lengths that a surface with weights
/// cannot reach.
pub fn extended(surface: &SplineSurface, border: Border, by: f64, going: Going) -> Result<SplineSurface> {
    surface.check().map_err(refused)?;
    if !(by > 0.0 && by.is_finite()) {
        return Err(Error::refused(format!("a surface cannot grow by {by} mm")));
    }
    let turned = |surface: SplineSurface| match border {
        Border::LowU => surface.reversed_u(),
        Border::HighU => surface,
        Border::LowV => surface.swapped().reversed_u(),
        Border::HighV => surface.swapped(),
    };
    let own = turned(surface.piece(surface.domain_u(), surface.domain_v()));
    if own.is_closed_u() {
        return Err(Error::refused("the surface is closed that way and has no border there"));
    }
    let (first, last) = own.domain_u();
    let mixed = Mixed::of(&own);
    let width = own.count_v();
    let rows = Rows { degree: own.degree_u, knots: own.knots_u.clone(), width, net: mixed.net };
    let (first_v, last_v) = own.domain_v();
    let lines = 4 * own.count_v().max(8);
    let grown = |step: f64| {
        let rows = longer(&rows, last + step, going);
        let fine = rows.net.iter().all(|q| q.w > 1e-6 && q.p.length().is_finite());
        fine.then(|| Mixed::along_u(rows, own.degree_v, own.knots_v.clone()).surface(!own.weights.is_empty()))
    };
    let shortest = |surface: &SplineSurface, step: f64| {
        let long = |i: usize| {
            surface.line_at_v(first_v + (last_v - first_v) * i as f64 / lines as f64).length(last, last + step)
        };
        (0..=lines).map(long).fold(f64::INFINITY, f64::min)
    };
    // The surface after a step and how much its slowest line has grown; nothing where a weight would vanish
    let reached = |step: f64| -> Result<Option<(SplineSurface, f64)>> {
        let Some(surface) = grown(step).transpose()? else { return Ok(None) };
        let long = shortest(&surface, step);
        Ok(Some((surface, long)))
    };
    let (mut low, mut high) = (0.0, (last - first) * 1e-3);
    let mut result = loop {
        match reached(high)? {
            Some((surface, long)) if long >= by => break surface,
            Some(_) if high < (last - first) * 1e6 => (low, high) = (high, high * 2.0),
            _ => {
                return Err(Error::refused(format!(
                    "the surface cannot go on by {by} mm there: a line across the border stands still or never gets so long"
                )));
            }
        }
    };
    for _ in 0..60 {
        let middle = (low + high) * 0.5;
        if middle <= low || middle >= high {
            break;
        }
        match reached(middle)? {
            Some((surface, long)) if long >= by => {
                (high, result) = (middle, surface);
                if long - by <= 1e-12 * by {
                    break;
                }
            }
            _ => low = middle,
        }
    }
    // Turned back, the old part has its old parameters
    Ok(match border {
        Border::HighU => result,
        Border::HighV => result.swapped(),
        Border::LowU => mirrored(result, first + last),
        Border::LowV => mirrored(result, first + last).swapped(),
    })
}

/// Turned round in u, so that the parameter u becomes `sum - u`.
fn mirrored(surface: SplineSurface, sum: f64) -> SplineSurface {
    let knots: Vec<f64> = surface.knots_u.iter().rev().map(|knot| sum - knot).collect();
    SplineSurface { knots_u: knots, ..surface.reversed_u() }
}

/// Rows that go on to the parameter `end`. The knots at the old end are there as often as the degree plus one.
fn longer(rows: &Rows, end: f64, going: Going) -> Rows {
    let order = match going {
        Going::Straight => 1,
        Going::Bent => 2,
        Going::Same => {
            let (p, w) = (rows.degree, rows.width);
            let mut rows = rows.clone();
            let count = rows.knots.len();
            let old = rows.clone();
            rows.knots[count - p - 1..].iter_mut().for_each(|knot| *knot = end);
            let span = old.spans().last().copied().unwrap_or(p);
            for i in span - p..=span {
                let points = old.polar(span, &rows.knots[i + 1..=i + p]);
                rows.net[i * w..(i + 1) * w].copy_from_slice(&points);
            }
            return rows;
        }
    };
    let mut rows = rows.clone();
    while rows.degree < order {
        rows.raise();
    }
    let (p, w) = (rows.degree, rows.width);
    let last = rows.knots[rows.knots.len() - 1];
    let step = end - last;
    // The points of the piece whose first derivatives are those at the border and whose others are 0
    let [at, one, two] = rows.at(last);
    let choose = |n: usize, k: usize| (0..k).map(|i| (n - i) as f64 / (i + 1) as f64).product::<f64>();
    let mut piece: Vec<Weighted> = Vec::with_capacity(p * w);
    for i in 1..=p {
        for j in 0..w {
            let mut point = at[j].add(one[j], step * i as f64 / p as f64);
            if order == 2 {
                point = point.add(two[j], step * step / 2.0 * choose(i, 2) / choose(p, 2));
            }
            piece.push(point);
        }
    }
    rows.knots.pop();
    rows.knots.extend(vec![end; p + 1]);
    rows.net.extend(piece);
    rows
}
