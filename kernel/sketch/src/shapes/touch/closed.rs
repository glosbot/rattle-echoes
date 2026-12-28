// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Circles that touch lines, circles and points: the problem of Apollonius. Every condition is either linear in the
//! centre and the radius, or says that the centre is as far from a point as the radius and a known length together.
//! The difference of two of the second kind is linear, so that in the end one square equation is left.

use super::Thing;
use num::{Error, Result, Vec3};

/// Rows whose numbers are smaller than this part of the largest one say nothing new.
const NOTHING: f64 = 1e-11;

/// A way to fulfil one demand.
#[derive(Clone, Copy)]
enum Way {
    /// x, y and radius times three numbers make the fourth.
    Flat([f64; 4]),
    /// The centre is so far from the point, plus the radius when the last one is 1.
    Far(Vec3, f64, f64),
}

enum Answer {
    Places(Vec<[f64; 3]>),
    /// A whole family of circles.
    Endless,
}

/// All circles, or nothing when the demands need a search.
pub(super) fn circles(things: &[(usize, Thing)]) -> Result<Option<Vec<(Vec3, f64)>>> {
    // Far from the origin the squares would lose digits, so everything counts from the middle of the figure.
    let spots: Vec<Vec3> = things.iter().filter_map(|(_, thing)| spot(thing)).collect();
    let middle = spots.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / spots.len().max(1) as f64;
    let size = super::extent(things.iter().map(|(_, thing)| thing));
    let known = things
        .iter()
        .find_map(|(_, thing)| if let Thing::Radius(radius) = thing { Some(*radius / size) } else { None });
    let mut choices: Vec<Vec<Way>> = Vec::new();
    for (_, thing) in things {
        let from = |p: &Vec3| (*p - middle) / size;
        let line = |p: &Vec3, n: &Vec3, sign: f64| Way::Flat([n.x, n.y, -sign, n.dot(from(p))]);
        choices.push(match thing {
            Thing::Line(p, n) => vec![line(p, n, 1.0), line(p, n, -1.0)],
            Thing::OnLine(p, n) => vec![line(p, n, 0.0)],
            Thing::Point(p) => vec![Way::Far(from(p), 0.0, 1.0)],
            Thing::Circle(p, radius) => [1.0, -1.0].map(|sign| Way::Far(from(p), sign * radius / size, 1.0)).to_vec(),
            Thing::OnCircle(p, radius) => vec![Way::Far(from(p), radius / size, 0.0)],
            Thing::Radius(radius) => vec![Way::Flat([0.0, 0.0, 1.0, radius / size])],
            Thing::Curve(_) | Thing::OnCurve(_) | Thing::Middle(_) => return Ok(None),
        });
    }
    if let Some(radius) = known {
        for way in choices.iter_mut().flatten() {
            if let Way::Far(p, far, 1.0) = *way {
                *way = Way::Far(p, far + radius, 0.0);
            }
        }
    }
    let kinds: Vec<f64> =
        choices.iter().filter_map(|c| if let Way::Far(_, _, kind) = c[0] { Some(kind) } else { None }).collect();
    if kinds.windows(2).any(|pair| pair[0] != pair[1]) {
        return Ok(None);
    }
    let mut found = Vec::new();
    for &a in &choices[0] {
        for &b in &choices[1] {
            for &c in &choices[2] {
                match solve([a, b, c]) {
                    Answer::Places(places) => found.extend(places),
                    Answer::Endless => {
                        return Err(Error::refused("so many circles do this that they are a whole family"));
                    }
                }
            }
        }
    }
    let fits = |x: &[f64; 3]| x[2] > 0.0;
    let back = |x: [f64; 3]| (middle + Vec3::new(x[0], x[1], 0.0) * size, x[2] * size);
    Ok(Some(found.into_iter().filter(fits).map(back).collect()))
}

fn spot(thing: &Thing) -> Option<Vec3> {
    match thing {
        Thing::Point(p) | Thing::Circle(p, _) | Thing::OnCircle(p, _) | Thing::Line(p, _) | Thing::OnLine(p, _) => {
            Some(*p)
        }
        _ => None,
    }
}

fn solve(ways: [Way; 3]) -> Answer {
    let mut rows = Vec::new();
    let mut first: Option<(Vec3, f64, f64)> = None;
    for way in ways {
        match (way, first) {
            (Way::Flat(row), _) => rows.push(row),
            (Way::Far(p, far, kind), None) => first = Some((p, far, kind)),
            (Way::Far(p, far, kind), Some((q, other, _))) => {
                let apart = q - p;
                let right = far * far - other * other + q.dot(q) - p.dot(p);
                rows.push([2.0 * apart.x, 2.0 * apart.y, -2.0 * kind * (far - other), right]);
            }
        }
    }
    let Some((base, ways)) = settled(rows) else { return Answer::Places(Vec::new()) };
    let Some((p, far, kind)) = first else {
        return if ways.is_empty() { Answer::Places(vec![base]) } else { Answer::Endless };
    };
    let [way] = ways[..] else { return Answer::Endless };
    // |base + s way - p|² = (far + kind (radius + s way))²
    let (x, y, reach) = (base[0] - p.x, base[1] - p.y, far + kind * base[2]);
    let square = way[0] * way[0] + way[1] * way[1] - kind * way[2] * way[2];
    let half = x * way[0] + y * way[1] - kind * way[2] * reach;
    let rest = x * x + y * y - reach * reach;
    let steps = if square.abs() <= 1e-13 {
        if half.abs() <= 1e-13 {
            return if rest.abs() <= 1e-12 { Answer::Endless } else { Answer::Places(Vec::new()) };
        }
        vec![-rest / (2.0 * half)]
    } else {
        let under = half * half - square * rest;
        // Two answers that become one, give or take the last digits.
        if under < -1e-13 * (half * half + (square * rest).abs() + 1e-2) {
            return Answer::Places(Vec::new());
        }
        let root = under.max(0.0).sqrt();
        let sum = -(half + if half < 0.0 { -root } else { root });
        if sum == 0.0 { vec![0.0] } else { vec![sum / square, rest / sum] }
    };
    Answer::Places(steps.into_iter().map(|s| [0, 1, 2].map(|i| base[i] + s * way[i])).collect())
}

/// One solution of linear equations with three unknowns, and the directions in which it is free, each with length 1.
/// `None` when they contradict each other.
fn settled(mut rows: Vec<[f64; 4]>) -> Option<([f64; 3], Vec<[f64; 3]>)> {
    let length = |v: &[f64]| v.iter().take(3).map(|x| x * x).sum::<f64>().sqrt();
    let dot = |a: &[f64], b: &[f64]| (0..3).map(|i| a[i] * b[i]).sum::<f64>();
    // An orthogonal basis of the rows, the longest one first. What is left of a row counts beside its old length.
    let old: Vec<f64> = rows.iter().map(|row| length(row).max(1e-3)).collect();
    let mut left: Vec<usize> = (0..rows.len()).collect();
    let mut kept: Vec<[f64; 4]> = Vec::new();
    while !left.is_empty() {
        let share = |k: usize| length(&rows[k]) / old[k];
        let best = (0..left.len()).max_by(|&a, &b| share(left[a]).total_cmp(&share(left[b])))?;
        let k = left.swap_remove(best);
        if share(k) <= NOTHING {
            if rows[k][3].abs() > 1e-10 * old[k].max(1.0) {
                return None;
            }
            continue;
        }
        let size = length(&rows[k]);
        let row = rows[k].map(|x| x / size);
        for &other in &left {
            let along = dot(&rows[other], &row);
            for i in 0..4 {
                rows[other][i] -= along * row[i];
            }
        }
        kept.push(row);
    }
    let mut base = [0.0; 3];
    for row in &kept {
        for i in 0..3 {
            base[i] += row[3] * row[i];
        }
    }
    let mut free: Vec<[f64; 3]> = Vec::new();
    while kept.len() + free.len() < 3 {
        // The axis that is least known already, without what is known.
        let without = |axis: usize| {
            let mut v = [0.0; 3];
            v[axis] = 1.0;
            for _ in 0..2 {
                for known in kept.iter().map(|row| [row[0], row[1], row[2]]).chain(free.iter().copied()) {
                    let along = dot(&v, &known);
                    v = [0, 1, 2].map(|i| v[i] - along * known[i]);
                }
            }
            v
        };
        let best = (0..3).map(without).max_by(|a, b| length(a).total_cmp(&length(b)))?;
        let size = length(&best);
        free.push(best.map(|x| x / size));
    }
    Some((base, free))
}
