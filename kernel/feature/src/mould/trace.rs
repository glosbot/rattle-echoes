// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The silhouette of a spline surface, found on a grid.
//!
//! On the grid the sign of normal · pull changes along some ways between neighbouring places. In each cell these places are
//! joined, which gives chains. Then places at equal steps along a chain are moved across it to where the sign changes.

use super::silhouette::fitted;
use crate::checks::missing;
use geom::{Segment, SplineSurface};
use num::{Error, Result, Vec2, Vec3};
use std::collections::BTreeMap;

/// Cells in each direction. A closed line that is smaller than a cell can be missed.
const CELLS: usize = 128;

/// Smaller sines count as none.
const NONE: f64 = 1e-9;

/// The way from a node of the grid to the next one, along u or along v.
type Way = (usize, usize, bool);

struct Field<'a> {
    surface: &'a SplineSurface,
    pull: Vec3,
    /// The first u and v, and the size of a cell.
    low: Vec2,
    step: Vec2,
    closed: [bool; 2],
}

impl Field<'_> {
    /// The parameters that belong to a place on the grid, whose cells have the size 1.
    fn at(&self, p: Vec2) -> [f64; 2] {
        let ways = [(p.x, self.low.x, self.step.x), (p.y, self.low.y, self.step.y)];
        let mut result = [0.0; 2];
        for (i, (x, low, step)) in ways.into_iter().enumerate() {
            let count = CELLS as f64;
            let x = if self.closed[i] { x.rem_euclid(count) } else { x.clamp(0.0, count) };
            result[i] = low + x * step;
        }
        result
    }

    fn value(&self, p: Vec2) -> Result<f64> {
        let [u, v] = self.at(p);
        let normal = self.surface.normal(u, v);
        normal.map(|normal| normal.dot(self.pull)).ok_or_else(|| missing("the silhouette of a surface with a tip"))
    }

    /// Where the sign changes between two places; it differs at them.
    fn change(&self, mut a: Vec2, mut b: Vec2) -> Result<Vec2> {
        let above = self.value(a)? >= 0.0;
        for _ in 0..52 {
            let middle = (a + b) / 2.0;
            if (self.value(middle)? >= 0.0) == above { a = middle } else { b = middle }
        }
        Ok((a + b) / 2.0)
    }
}

pub(super) fn traced(surface: &SplineSurface, pull: Vec3) -> Result<Vec<Segment>> {
    let (u, v) = (surface.domain_u(), surface.domain_v());
    let count = CELLS as f64;
    let field = Field {
        surface,
        pull,
        low: Vec2::new(u.0, v.0),
        step: Vec2::new((u.1 - u.0) / count, (v.1 - v.0) / count),
        closed: [surface.is_closed_u(), surface.is_closed_v()],
    };
    let mut result = Vec::new();
    for (chain, closed) in chains(&field)? {
        // The way along the chain up to every place
        let mut far = vec![0.0];
        for pair in chain.windows(2) {
            far.push(far[far.len() - 1] + (pair[1] - pair[0]).length());
        }
        let whole = far[far.len() - 1];
        if whole < 1e-6 {
            continue;
        }
        let (first, last) = (chain[0], chain[chain.len() - 1]);
        let place = |t: f64| -> Result<Vec3> {
            let uv = if !closed && t <= 0.0 {
                first
            } else if !closed && t >= 1.0 {
                last
            } else {
                let i = far.partition_point(|x| *x <= t * whole).clamp(1, chain.len() - 1);
                let part = if far[i] > far[i - 1] { (t * whole - far[i - 1]) / (far[i] - far[i - 1]) } else { 0.0 };
                let p = chain[i - 1] + (chain[i] - chain[i - 1]) * part;
                // The direction of a longer stretch: single places can lie on one another
                let (a, b) = (chain[i.saturating_sub(3)], chain[(i + 2).min(chain.len() - 1)]);
                across(&field, p, b - a)?
            };
            let [u, v] = field.at(uv);
            Ok(surface.point(u, v))
        };
        result.push(fitted(closed, place)?);
    }
    Ok(result)
}

/// The place on the silhouette across a chain beside p.
fn across(field: &Field, p: Vec2, along: Vec2) -> Result<Vec2> {
    let size = along.length();
    if size < 1e-12 {
        return Ok(p);
    }
    let out = Vec2::new(-along.y / size, along.x / size);
    for reach in [0.05, 0.2, 0.5, 1.0, 2.0] {
        let (a, b) = (p - out * reach, p + out * reach);
        if (field.value(a)? >= 0.0) != (field.value(b)? >= 0.0) {
            return field.change(a, b);
        }
    }
    Err(missing("a silhouette that turns back within a small part of a surface"))
}

/// The places where the sign changes on the grid, joined through the cells; a closed chain ends where it began, maybe a
/// whole turn further.
fn chains(field: &Field) -> Result<Vec<(Vec<Vec2>, bool)>> {
    let mut values = vec![0.0; (CELLS + 1) * (CELLS + 1)];
    let node = |i: usize, j: usize| i * (CELLS + 1) + j;
    for i in 0..=CELLS {
        for j in 0..=CELLS {
            values[node(i, j)] = field.value(Vec2::new(i as f64, j as f64))?;
        }
    }
    if values.iter().all(|value| value.abs() < NONE) {
        return Ok(Vec::new());
    }
    let none = |i: usize, j: usize| values[node(i, j)].abs() < NONE;
    let above = |i: usize, j: usize| values[node(i, j)] >= NONE;
    // The same way has one name on both sides of the seam
    let named = |i: usize, j: usize, along: bool| -> Way {
        let i = if field.closed[0] && i == CELLS { 0 } else { i };
        let j = if field.closed[1] && j == CELLS { 0 } else { j };
        (i, j, along)
    };
    let mut joined: BTreeMap<Way, Vec<Way>> = BTreeMap::new();
    for i in 0..CELLS {
        for j in 0..CELLS {
            let corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            if corners.iter().all(|(i, j)| none(*i, *j)) {
                return Err(missing("the silhouette of a surface that stands along the direction in one part"));
            }
            let ways = [named(i, j, true), named(i + 1, j, false), named(i, j + 1, true), named(i, j, false)];
            let sides = corners.map(|(i, j)| above(i, j));
            let changes: Vec<usize> = (0..4).filter(|k| sides[*k] != sides[(k + 1) % 4]).collect();
            let pairs: Vec<[usize; 2]> = match changes[..] {
                [a, b] => vec![[a, b]],
                [..] if changes.len() == 4 => {
                    // Two lines go through the cell: the middle says which corners belong together
                    let middle = field.value(Vec2::new(i as f64 + 0.5, j as f64 + 0.5))? >= NONE;
                    if middle == sides[0] { vec![[0, 1], [2, 3]] } else { vec![[3, 0], [1, 2]] }
                }
                _ => Vec::new(),
            };
            for [a, b] in pairs {
                joined.entry(ways[a]).or_default().push(ways[b]);
                joined.entry(ways[b]).or_default().push(ways[a]);
            }
        }
    }
    let place = |(i, j, along): Way| {
        let from = Vec2::new(i as f64, j as f64);
        let to = if along { Vec2::new(from.x + 1.0, from.y) } else { Vec2::new(from.x, from.y + 1.0) };
        let next = if along { (i + 1, j) } else { (i, j + 1) };
        // An end on the line itself counts as below
        if none(i, j) && above(next.0, next.1) {
            return Ok(from);
        }
        if none(next.0, next.1) && above(i, j) {
            return Ok(to);
        }
        field.change(from, to)
    };
    let mut result = Vec::new();
    // Open chains first: they begin on the border of the surface
    let ends: Vec<Way> = joined.iter().filter(|(_, next)| next.len() == 1).map(|(way, _)| *way).collect();
    let all: Vec<Way> = joined.keys().copied().collect();
    let mut done: BTreeMap<Way, bool> = BTreeMap::new();
    for first in ends.into_iter().chain(all) {
        if done.contains_key(&first) {
            continue;
        }
        let mut chain = vec![place(first)?];
        let mut now = first;
        done.insert(first, true);
        let closed = loop {
            let next = joined.get(&now).and_then(|next| next.iter().find(|way| !done.contains_key(way)).copied());
            let Some(next) = next else {
                break chain.len() > 2 && joined.get(&now).is_some_and(|next| next.contains(&first));
            };
            done.insert(next, true);
            let last = chain[chain.len() - 1];
            chain.push(beside(field, place(next)?, last));
            now = next;
        };
        if closed {
            let last = chain[chain.len() - 1];
            chain.push(beside(field, chain[0], last));
        }
        if chain.len() > 1 {
            result.push((chain, closed));
        }
    }
    if result.iter().any(|(chain, _)| chain.iter().any(|p| !(p.x.is_finite() && p.y.is_finite()))) {
        return Err(Error::broken("a silhouette without places"));
    }
    Ok(result)
}

/// The same place on the grid of a closed surface, on the turn that is nearest to another one.
fn beside(field: &Field, p: Vec2, last: Vec2) -> Vec2 {
    let count = CELLS as f64;
    let near = |x: f64, last: f64, closed: bool| if closed { x - ((x - last) / count).round() * count } else { x };
    Vec2::new(near(p.x, last.x, field.closed[0]), near(p.y, last.y, field.closed[1]))
}
