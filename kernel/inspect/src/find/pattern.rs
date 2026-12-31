// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Equal holes, the patterns that they form, and holes that lie on one axis.

use super::holes::{Bottom, Hole, Step};
use super::look::{Line, SAME};
use num::Vec3;
use std::f64::consts::TAU;

/// Places of holes agree within this, in millimetres.
const PLACE: f64 = 1e-3;

/// How equal holes are laid out. All points are the mouths, in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pattern {
    /// In a line with equal steps: `start + step * i` for `i` below `count`.
    Row {
        /// The first place.
        start: Vec3,
        /// From one to the next.
        step: Vec3,
        /// How many.
        count: usize,
    },
    /// `start + first * i + second * j` with `i` below `counts[0]` and `j` below `counts[1]`.
    Grid {
        /// A corner of the grid.
        start: Vec3,
        /// The one step.
        first: Vec3,
        /// The other step.
        second: Vec3,
        /// How many along `first` and along `second`.
        counts: [usize; 2],
    },
    /// On a circle around `centre` in the plane square to the holes; `even` when the angles between them are equal.
    Circle {
        /// The centre of the circle, at the height of the mouths.
        centre: Vec3,
        /// Of the circle.
        radius: f64,
        /// How many.
        count: usize,
        /// Whether the angles between neighbours are equal.
        even: bool,
    },
}

/// Holes of one shape and direction.
#[derive(Clone, Debug, PartialEq)]
pub struct HoleGroup {
    /// Their numbers in the list, in rising order.
    pub holes: Vec<usize>,
    /// `None` for one hole alone, for holes whose mouths do not lie at one height and for any other layout.
    pub pattern: Option<Pattern>,
}

/// The holes that are alike, in the order of their first members: the same steps and bottom (to 0.0001 mm and rad), with
/// axes in the same direction. A layout is a row when it can be one, else a full grid, else a circle: a square of four is
/// a grid, three holes form a circle only when evenly spaced.
pub fn hole_groups(holes: &[Hole]) -> Vec<HoleGroup> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, hole) in holes.iter().enumerate() {
        match groups.iter_mut().find(|g| alike(&holes[g[0]], hole)) {
            Some(group) => group.push(i),
            None => groups.push(vec![i]),
        }
    }
    let with = |members: Vec<usize>| {
        let pattern = pattern(&members.iter().map(|&i| &holes[i]).collect::<Vec<_>>());
        HoleGroup { holes: members, pattern }
    };
    groups.into_iter().map(with).collect()
}

/// The groups of two or more holes on one line, in either direction, each in rising order: the two lugs of a fork that one
/// pin goes through.
pub fn aligned(holes: &[Hole]) -> Vec<Vec<usize>> {
    let line = |h: &Hole| Line { origin: h.axis.origin, dir: h.axis.direction };
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, hole) in holes.iter().enumerate() {
        match groups.iter_mut().find(|g| line(&holes[g[0]]).same(&line(hole))) {
            Some(group) => group.push(i),
            None => groups.push(vec![i]),
        }
    }
    groups.retain(|g| g.len() > 1);
    groups
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < SAME
}

fn alike(a: &Hole, b: &Hole) -> bool {
    let bottom = match (a.bottom, b.bottom) {
        (Bottom::Tip(x), Bottom::Tip(y)) => near(x, y),
        (x, y) => x == y,
    };
    let step = |pair: (&Step, &Step)| match pair {
        (Step::Cylinder { diameter: a, depth: b }, Step::Cylinder { diameter: c, depth: d }) => {
            near(*a, *c) && near(*b, *d)
        }
        (Step::Ball { diameter: a, depth: b }, Step::Ball { diameter: c, depth: d }) => near(*a, *c) && near(*b, *d),
        (Step::Ring { outer: a, inner: b }, Step::Ring { outer: c, inner: d }) => near(*a, *c) && near(*b, *d),
        (Step::Cone { from: a, to: b, depth: c, .. }, Step::Cone { from: d, to: e, depth: f, .. }) => {
            near(*a, *d) && near(*b, *e) && near(*c, *f)
        }
        (Step::Rounding { radius: a, from: b, to: c, .. }, Step::Rounding { radius: d, from: e, to: f, .. }) => {
            near(*a, *d) && near(*b, *e) && near(*c, *f)
        }
        _ => false,
    };
    bottom
        && a.axis.direction.cross(b.axis.direction).length() < 1e-5
        && a.axis.direction.dot(b.axis.direction) > 0.0
        && near(a.depth, b.depth)
        && a.steps.len() == b.steps.len()
        && a.steps.iter().zip(&b.steps).all(step)
}

fn pattern(holes: &[&Hole]) -> Option<Pattern> {
    let first = holes.first()?;
    let way = first.axis.direction;
    let height = first.axis.origin.dot(way);
    if holes.len() < 2 || holes.iter().any(|h| (h.axis.origin.dot(way) - height).abs() > PLACE) {
        return None;
    }
    let places: Vec<Vec3> = holes.iter().map(|h| h.axis.origin).collect();
    row(&places).or_else(|| grid(&places)).or_else(|| circle(&places, way))
}

fn row(places: &[Vec3]) -> Option<Pattern> {
    let away = |p: Vec3| (p - places[0]).length();
    let far = *places.iter().max_by(|a, b| away(**a).total_cmp(&away(**b)))?;
    let end = *places.iter().max_by(|a, b| (**a - far).length().total_cmp(&(**b - far).length()))?;
    // Begin at the end that comes first, so that the same holes give the same row.
    let (start, stop) = if (end.x, end.y, end.z) < (far.x, far.y, far.z) { (end, far) } else { (far, end) };
    let count = places.len();
    let step = (stop - start) / (count - 1) as f64;
    let along = |i: usize| start + step * i as f64;
    let filled = (0..count).all(|i| places.iter().any(|p| (*p - along(i)).length() < PLACE));
    filled.then_some(Pattern::Row { start, step, count })
}

fn grid(places: &[Vec3]) -> Option<Pattern> {
    let count = places.len();
    if count < 4 {
        return None;
    }
    let mut order: Vec<Vec3> = places.to_vec();
    order.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)).then(a.z.total_cmp(&b.z)));
    for &start in &order {
        let mut others: Vec<Vec3> = order.iter().map(|&p| p - start).filter(|v| v.length() > PLACE).collect();
        others.sort_by(|a, b| a.length().total_cmp(&b.length()));
        for (i, &first) in others.iter().take(4).enumerate() {
            for &second in others.iter().skip(i + 1).take(12) {
                if first.cross(second).length() < 1e-3 * first.length() * second.length() {
                    continue;
                }
                if let Some(counts) = lattice(&order, start, first, second) {
                    return Some(Pattern::Grid { start, first, second, counts });
                }
            }
        }
    }
    None
}

/// The numbers of steps when the points fill the whole lattice from `start` with these two steps.
fn lattice(places: &[Vec3], start: Vec3, first: Vec3, second: Vec3) -> Option<[usize; 2]> {
    let (a, b, c) = (first.dot(first), first.dot(second), second.dot(second));
    let below = a * c - b * b;
    let mut cells = std::collections::BTreeSet::new();
    let mut counts = [0usize; 2];
    for &p in places {
        let off = p - start;
        let (x, y) = (off.dot(first), off.dot(second));
        let (i, j) = (((x * c - y * b) / below).round(), ((y * a - x * b) / below).round());
        if i < 0.0
            || j < 0.0
            || (start + first * i + second * j - p).length() > PLACE
            || !cells.insert([i as i64, j as i64])
        {
            return None;
        }
        counts = [counts[0].max(i as usize + 1), counts[1].max(j as usize + 1)];
    }
    (counts[0] > 1 && counts[1] > 1 && counts[0] * counts[1] == places.len()).then_some(counts)
}

fn circle(places: &[Vec3], way: Vec3) -> Option<Pattern> {
    let count = places.len();
    if count < 3 {
        return None;
    }
    let a = places[0];
    // The circle through the first three that do not lie in a line.
    let (u, v) = (places[1] - a, places[2] - a);
    let normal = u.cross(v);
    let size = normal.dot(normal);
    if size <= 1e-12 * u.dot(u) * v.dot(v) {
        return None;
    }
    let centre = a + (v.cross(normal) * u.dot(u) - u.cross(normal) * v.dot(v)) / (2.0 * size);
    let radius = (a - centre).length();
    if places.iter().any(|p| ((*p - centre).length() - radius).abs() > PLACE) {
        return None;
    }
    let x = (a - centre).unit()?;
    let y = way.cross(x);
    let mut angles: Vec<f64> =
        places.iter().map(|p| (*p - centre).dot(y).atan2((*p - centre).dot(x)).rem_euclid(TAU)).collect();
    angles.sort_by(f64::total_cmp);
    let step = TAU / count as f64;
    let even = (0..count).all(|i| {
        let gap = (angles[(i + 1) % count] - angles[i]).rem_euclid(TAU);
        (gap - step).abs() * radius < PLACE
    });
    (even || count > 3).then_some(Pattern::Circle { centre, radius, count, even })
}
