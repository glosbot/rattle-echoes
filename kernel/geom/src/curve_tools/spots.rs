// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The search for all places where the way between two shapes is square to both.
//!
//! Such a place is a root of as many equations as there are parameters: the way between the two points times the
//! derivative of a point by each parameter. Over a cell, a box of parameters, the hull of the control points bounds each
//! of them; a cell in which one of them cannot be 0 is dropped, the others are halved. Newton's method finds the root in
//! what is left. Around a root the derivatives of the equations hardly change, so that there is no second one: cells
//! inside such a box are dropped as well.
//!
//! Where the shapes run side by side, all places of a line or an area are roots. There the cells are cut a few times and
//! each gives one example.

use crate::spline::net::Piece;
use crate::spline::search::ways;
use num::{Error, Result, Vec3};

/// Pairs of cells that are looked at before the search gives up: some seconds.
const MOST: usize = 6_000_000;
/// So often each side is halved where the shapes run side by side.
const EXAMPLES: usize = 5;
/// Smaller cells are not cut, in millimetres.
const SMALL: f64 = 1e-7;

/// The point of a side with its derivatives: by u, by v, by u twice, by both, by v twice.
pub type Values = [Vec3; 6];

/// One smooth piece of a side with what gives its points, also a little outside.
pub struct Patch<'a> {
    pub piece: Piece,
    pub at: Box<dyn Fn([f64; 2]) -> Values + 'a>,
}

/// A place where the way between both sides is square to all parameters that can move.
#[derive(Clone, Copy, Debug)]
pub struct Root {
    /// u and v on both sides.
    pub at: [f64; 4],
    /// Which place it is exactly, rounding does not tell: the equations hardly change around it.
    pub blurred: bool,
    /// The place is one of a line or an area in which the distance stays the same.
    pub level: bool,
}

/// Two pieces and what moves on them.
pub struct Pair<'a> {
    sides: [&'a Patch<'a>; 2],
    /// The parameters that move: 0 and 1 belong to the first side, 2 and 3 to the second.
    free: Vec<usize>,
    window: [f64; 4],
    /// Millimetres for each parameter, over the whole piece.
    speeds: [f64; 4],
}

type Matrix = [[f64; 4]; 4];

impl<'a> Pair<'a> {
    pub fn new(sides: [&'a Patch<'a>; 2]) -> Pair<'a> {
        let mut pair = Pair { sides, free: Vec::new(), window: [0.0; 4], speeds: [1.0; 4] };
        for (k, patch) in sides.iter().enumerate() {
            let ((u, v), w) = (patch.piece.extent(), patch.piece.window);
            (pair.window[2 * k], pair.window[2 * k + 1]) = (w[0], w[2]);
            for (i, count, long) in [(0, patch.piece.count_u, u), (1, patch.piece.count_v, v)] {
                if count > 1 {
                    pair.free.push(2 * k + i);
                    pair.speeds[2 * k + i] = long.max(1e-12) / (w[2 * i + 1] - w[2 * i]);
                }
            }
        }
        pair
    }

    fn values(&self, at: &[f64; 4]) -> [Values; 2] {
        [(self.sides[0].at)([at[0], at[1]]), (self.sides[1].at)([at[2], at[3]])]
    }

    /// The equations and their derivatives, each parameter measured in millimetres.
    fn equations(&self, at: &[f64; 4]) -> ([f64; 4], Matrix, f64) {
        let [a, b] = self.values(at);
        let way = a[0] - b[0];
        let ahead = |i: usize| if i < 2 { a[1 + i] } else { -b[i - 1] } / self.speeds[i];
        let mut result = ([0.0; 4], [[0.0; 4]; 4], way.length());
        for &i in &self.free {
            result.0[i] = way.dot(ahead(i));
            for &j in &self.free {
                let mut sum = ahead(i).dot(ahead(j));
                if (i < 2) == (j < 2) {
                    let bend = 3 + i % 2 + j % 2;
                    let second = if i < 2 { a[bend] } else { -b[bend] };
                    sum += way.dot(second) / (self.speeds[i] * self.speeds[j]);
                }
                result.1[i][j] = sum;
            }
        }
        result
    }

    /// Follows the equations from a place to a root: with Newton's method, and where that goes nowhere downhill on the
    /// squares of what is missing.
    fn root(&self, start: [f64; 4]) -> Option<Root> {
        let mut at = start;
        let size = |value: &[f64; 4]| value.iter().fold(0.0f64, |most, x| most.max(x.abs()));
        let (mut value, mut matrix, mut distance) = self.equations(&at);
        let mut far = size(&value);
        for _ in 0..60 {
            let small = 1e-13 * (1.0 + distance + self.sides[0].piece.net[0].point().length());
            if far <= small {
                break;
            }
            let mut moved = false;
            for damping in [0.0, 1e-6, 1e-3, 0.1, 10.0] {
                let Some(step) = solve(&matrix, &value, &self.free, damping) else { continue };
                let mut next = at;
                for &i in &self.free {
                    next[i] -= step[i] / self.speeds[i];
                }
                if !(self.off(&next) <= 1.0) {
                    continue;
                }
                let found = self.equations(&next);
                if size(&found.0) < far {
                    moved = true;
                    at = next;
                    (value, matrix, distance) = found;
                    far = size(&value);
                    break;
                }
            }
            if !moved {
                break;
            }
        }
        // As far as rounding lets it come
        let near = 1e-9 * (1.0 + distance) + 1e-13 * self.sides[0].piece.net[0].point().length();
        (far <= near && self.off(&at) <= 1e-9).then(|| Root {
            at,
            blurred: weakest(&matrix, &self.free) < 1e-6,
            level: false,
        })
    }

    /// Whether there are other roots a little beside this one, at other points: `step` millimetres away in one of the
    /// parameters, the way back leads to a new one.
    fn goes_on(&self, root: &Root, step: f64) -> bool {
        let here = self.values(&root.at);
        self.free.iter().any(|&i| {
            [step, -step].into_iter().any(|step| {
                let mut at = root.at;
                at[i] += step / self.speeds[i];
                let Some(other) = self.root(at) else { return false };
                let there = self.values(&other.at);
                let moved = (0..2).map(|k| (there[k][0] - here[k][0]).length()).fold(0.0, f64::max);
                other.blurred && moved > 0.2 * step.abs() && moved < 5.0 * step.abs()
            })
        })
    }

    /// Does no small step from a place inside both pieces bring them nearer to each other? On a border only the steps
    /// into the piece count.
    pub fn is_lowest(&self, at: &[f64; 4]) -> bool {
        let (value, matrix, distance) = self.equations(at);
        let nothing = 1e-9 * (1.0 + self.sides[0].piece.net[0].point().length()) + 1e-7 * distance;
        let mut level = Vec::new();
        for &i in &self.free {
            let (low, high) = self.ends(i);
            let edge = 1e-9 * (high - low);
            let (first, last) = (at[i] <= low + edge, at[i] >= high - edge);
            let rises = |sign: f64| sign * value[i] >= -nothing;
            if !((last || rises(1.0)) && (first || rises(-1.0))) {
                return false;
            }
            if value[i].abs() <= nothing {
                level.push(i);
            }
        }
        let own = eigenvalues(&matrix, &level);
        level.iter().all(|&i| own[i] >= -1e-7)
    }

    /// How far a place lies outside of the pieces, as a part of their windows.
    fn off(&self, at: &[f64; 4]) -> f64 {
        let part = |&i: &usize| {
            let (low, high) = self.ends(i);
            (low - at[i]).max(at[i] - high).max(0.0) / (high - low)
        };
        self.free.iter().map(part).fold(0.0, f64::max)
    }

    fn ends(&self, i: usize) -> (f64, f64) {
        let window = &self.sides[i / 2].piece.window;
        (window[2 * (i % 2)], window[2 * (i % 2) + 1])
    }

    /// How far around a root there is no other one, in millimetres of each parameter: half of the box in whose corners the
    /// derivatives are still nearly the same.
    fn alone(&self, root: &Root, start: f64) -> f64 {
        let (_, middle, _) = self.equations(&root.at);
        let mut size = start;
        for _ in 0..40 {
            let fine = (0..1usize << self.free.len()).all(|corner| {
                let mut at = root.at;
                for (k, &i) in self.free.iter().enumerate() {
                    at[i] += if corner >> k & 1 == 0 { size } else { -size } / self.speeds[i];
                }
                let (_, there, _) = self.equations(&at);
                // What is left of middle⁻¹ there - 1, row by row
                self.free.iter().all(|&j| {
                    let mut column = [0.0; 4];
                    self.free.iter().for_each(|&i| column[i] = there[i][j] - middle[i][j]);
                    solve(&middle, &column, &self.free, 0.0)
                        .is_some_and(|x| x.iter().map(|x| x.abs()).sum::<f64>() < 0.5 / self.free.len() as f64)
                })
            });
            if fine {
                return size * 0.5;
            }
            size *= 0.5;
        }
        0.0
    }
}

/// Solves the equations of the free parameters. With damping the step is shorter and always leads downhill.
fn solve(matrix: &Matrix, value: &[f64; 4], free: &[usize], damping: f64) -> Option<[f64; 4]> {
    let n = free.len();
    let mut rows = [[0.0; 5]; 4];
    for (i, &p) in free.iter().enumerate() {
        for (j, &q) in free.iter().enumerate() {
            rows[i][j] = if damping == 0.0 {
                matrix[p][q]
            } else {
                free.iter().map(|&k| matrix[k][p] * matrix[k][q]).sum::<f64>() + if i == j { damping } else { 0.0 }
            };
        }
        rows[i][4] = if damping == 0.0 { value[p] } else { free.iter().map(|&k| matrix[k][p] * value[k]).sum() };
    }
    for i in 0..n {
        let best = (i..n).fold(i, |best, k| if rows[k][i].abs() > rows[best][i].abs() { k } else { best });
        rows.swap(i, best);
        if rows[i][i].abs() < 1e-14 {
            return None;
        }
        for k in i + 1..n {
            let factor = rows[k][i] / rows[i][i];
            for j in i..5 {
                rows[k][j] -= factor * rows[i][j];
            }
        }
    }
    let mut result = [0.0; 4];
    for i in (0..n).rev() {
        let known: f64 = (i + 1..n).map(|j| rows[i][j] * result[free[j]]).sum();
        result[free[i]] = (rows[i][4] - known) / rows[i][i];
    }
    Some(result)
}

/// The smallest of the numbers by which the matrix stretches a direction (its eigenvalues without signs), after Jacobi.
fn weakest(matrix: &Matrix, free: &[usize]) -> f64 {
    let own = eigenvalues(matrix, free);
    free.iter().map(|&i| own[i].abs()).fold(f64::INFINITY, f64::min)
}

/// The eigenvalues of a symmetric matrix, in the rows of the free parameters.
fn eigenvalues(matrix: &Matrix, free: &[usize]) -> [f64; 4] {
    let mut m = *matrix;
    for _ in 0..30 {
        let mut rest = 0.0f64;
        for (k, &p) in free.iter().enumerate() {
            for &q in &free[k + 1..] {
                rest = rest.max(m[p][q].abs());
                if m[p][q] == 0.0 {
                    continue;
                }
                let turn = 0.5 * (2.0 * m[p][q]).atan2(m[q][q] - m[p][p]);
                let (sin, cos) = turn.sin_cos();
                for &i in free {
                    (m[i][p], m[i][q]) = (cos * m[i][p] - sin * m[i][q], sin * m[i][p] + cos * m[i][q]);
                }
                for &i in free {
                    (m[p][i], m[q][i]) = (cos * m[p][i] - sin * m[q][i], sin * m[p][i] + cos * m[q][i]);
                }
            }
        }
        if rest < 1e-15 {
            break;
        }
    }
    std::array::from_fn(|i| m[i][i])
}

struct Cell {
    pieces: [Piece; 2],
    halved: [usize; 2],
}

impl Cell {
    /// Can the way between both be square to every parameter?
    fn may_hold(&self) -> bool {
        let hulls = [self.pieces[0].hull(), self.pieces[1].hull()];
        for piece in &self.pieces {
            for (along_u, count) in [(true, piece.count_u), (false, piece.count_v)] {
                if count == 1 {
                    continue;
                }
                let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
                for way in ways(piece, along_u) {
                    let reach = |hull: &[Vec3]| {
                        hull.iter()
                            .map(|p| p.dot(way))
                            .fold((f64::INFINITY, f64::NEG_INFINITY), |r, x| (r.0.min(x), r.1.max(x)))
                    };
                    let (a, b) = (reach(&hulls[0]), reach(&hulls[1]));
                    low = low.min(a.0 - b.1);
                    high = high.max(a.1 - b.0);
                    if low <= 0.0 && high >= 0.0 {
                        break;
                    }
                }
                let slack = 1e-15 * (low.abs() + high.abs());
                if low > slack || high < -slack {
                    return false;
                }
            }
        }
        true
    }

    fn size(&self, side: usize) -> f64 {
        let (u, v) = self.pieces[side].extent();
        u.max(v)
    }
}

/// All roots of the pairs of pieces, each in the inside of the pieces or on their border. `seen` counts the cells over
/// several calls.
pub fn roots(sides: [&Patch; 2], seen: &mut usize) -> Result<Vec<Root>> {
    let pair = Pair::new(sides);
    if pair.free.is_empty() {
        return Ok(vec![Root { at: pair.window, blurred: false, level: false }]);
    }
    // The bounds of far places lose nothing when they count from one of them
    let origin = sides[0].piece.net[0].point();
    let near = |piece: &Piece| {
        let mut piece = piece.clone();
        piece.net.iter_mut().for_each(|q| q.p = q.p - origin * q.w);
        piece
    };
    let first = Cell { pieces: [near(&sides[0].piece), near(&sides[1].piece)], halved: [0; 2] };
    let mut whole = first.size(0).max(first.size(1));
    if whole == 0.0 {
        whole = 1.0;
    }
    let mut result: Vec<Root> = Vec::new();
    // Roots that are alone, with the box around each in which there is no other one
    let mut alone: Vec<([f64; 4], [f64; 4])> = Vec::new();
    let mut waiting = vec![first];
    while let Some(cell) = waiting.pop() {
        *seen += 1;
        if *seen > MOST {
            return Err(Error::refused("the two shapes run too closely side by side to find all nearest places"));
        }
        let reach = |i: usize| {
            let w = &cell.pieces[i / 2].window;
            (w[2 * (i % 2)], w[2 * (i % 2) + 1])
        };
        let inside = |(at, half): &([f64; 4], [f64; 4])| {
            pair.free.iter().all(|&i| {
                let (low, high) = reach(i);
                low >= at[i] - half[i] && high <= at[i] + half[i]
            })
        };
        if alone.iter().any(inside) || !cell.may_hold() {
            continue;
        }
        let depth = cell.halved[0] + cell.halved[1];
        let mut middle = pair.window;
        for &i in &pair.free {
            let (low, high) = reach(i);
            middle[i] = (low + high) * 0.5;
        }
        let cell_size = cell.size(0).max(cell.size(1));
        if depth % 2 == 0 || cell_size < 1e-3 {
            let holds = |root: &Root, by: f64| {
                pair.free.iter().all(|&i| {
                    let (low, high) = reach(i);
                    root.at[i] >= low - by * (high - low) && root.at[i] <= high + by * (high - low)
                })
            };
            if let Some(root) = pair.root(middle) {
                if !root.blurred {
                    let is_new = alone.iter().all(|(at, half)| {
                        pair.free.iter().any(|&i| (at[i] - root.at[i]).abs() > half[i].max(1e-9 / pair.speeds[i]))
                    });
                    if is_new {
                        let size = pair.alone(&root, whole);
                        alone.push((root.at, pair.speeds.map(|speed| size / speed)));
                        result.push(root);
                        // Perhaps the cell lies around it now
                        waiting.push(cell);
                        continue;
                    }
                } else if holds(&root, 0.6) && (0..2).all(|k| cell.size(k) <= whole / (1 << EXAMPLES) as f64) {
                    let level = pair.goes_on(&root, 0.01 * whole);
                    result.push(Root { level, ..root });
                    continue;
                }
            }
        }
        if cell_size < SMALL {
            // Nothing says that there is no place here, and smaller cells cannot be told apart
            result.push(Root { at: middle, blurred: true, level: false });
            continue;
        }
        let side = usize::from(cell.size(1) > cell.size(0));
        let Cell { pieces: [a, b], halved } = cell;
        let mut next = halved;
        next[side] += 1;
        let halves = if side == 0 { a.clone().halves() } else { b.clone().halves() };
        for half in halves {
            let pieces = if side == 0 { [half, b.clone()] } else { [a.clone(), half] };
            waiting.push(Cell { pieces, halved: next });
        }
    }
    Ok(result)
}
