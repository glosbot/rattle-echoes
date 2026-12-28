// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The smoothest spline that meets given conditions: a thin plate that bends as little as it can (J. Duchon, Splines
//! minimizing rotation-invariant semi-norms in Sobolev spaces, 1977), here as a spline of degree 5 with even knots.
//!
//! The conditions are kept by the method of multipliers (M. R. Hestenes, 1969): what a round misses is asked for once more
//! in the next one. So they are met as well as the spline can, and need no weight that would spoil the digits.

use crate::SplineSurface;
use crate::spline::basis::shares;
use crate::spline::curve::GAUSS;
use num::{Error, Result, Vec3};
use std::collections::HashMap;

pub(super) const DEGREE: usize = 5;
const WIDE: usize = DEGREE + 1;
/// All points of the net that count in one cell.
const ALL: usize = WIDE * WIDE;
/// How much a condition counts beside the bending in one round, on a grid of eight cells.
const HEAVY: f64 = 1e8;
/// How stiff the plate is outside of the border while the equations are solved. The rounds take its pull away again.
const OUTSIDE: f64 = 1e-6;
const ROUNDS: usize = 40;

/// What the plate keeps small: the integral of the squares of all its derivatives of this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Energy {
    /// It bends little.
    Bending,
    /// It changes its bending little. For borders where the curvature is given.
    Change,
}

impl Energy {
    /// The derivatives whose squares are added, and how often each counts.
    fn orders(self) -> &'static [([usize; 2], f64)] {
        match self {
            Energy::Bending => &[([2, 0], 1.0), ([1, 1], 2.0), ([0, 2], 1.0)],
            Energy::Change => &[([3, 0], 1.0), ([2, 1], 3.0), ([1, 2], 3.0), ([0, 3], 1.0)],
        }
    }
}

/// A rectangle of even cells. The unit of u and v is the millimetre, nearly.
#[derive(Clone, Debug)]
pub(super) struct Grid {
    /// From where to where, along u and along v.
    pub range: [(f64, f64); 2],
    /// How many cells there are along u and along v.
    pub cells: [usize; 2],
}

/// One equation: a sum of derivatives of the plate at a place is `value`.
#[derive(Clone, Debug)]
pub(super) struct Want {
    pub at: [f64; 2],
    /// How often it is derived by u and by v, and the factor.
    pub parts: Vec<([usize; 2], f64)>,
    pub value: Vec3,
    /// How much it counts beside the others: its share of the length of the border.
    pub weight: f64,
}

/// The points of a net over a grid. Outside of the grid it goes on for as many cells as the degree needs.
#[derive(Clone, Debug)]
pub(super) struct Sheet {
    pub grid: Grid,
    pub net: Vec<Vec3>,
}

/// A condition as shares of the points of one cell.
struct Row {
    cell: [usize; 2],
    shares: [f64; ALL],
    value: Vec3,
    weight: f64,
}

/// The derivatives up to the third of the functions of one direction, at a place `x` from 0 to 1 of a cell of width `h`.
fn functions(x: f64, h: f64) -> [[f64; WIDE]; 4] {
    let knots: [f64; 2 * WIDE] = std::array::from_fn(|i| i as f64 - DEGREE as f64);
    let rows: [_; 4] = shares(&knots, DEGREE, DEGREE, x);
    std::array::from_fn(|order| std::array::from_fn(|j| rows[order][j] / h.powi(order as i32)))
}

impl Grid {
    /// A grid whose cells are nearly squares, `most` of them along the longer side.
    pub fn new(range: [(f64, f64); 2], most: usize) -> Grid {
        let [long_u, long_v] = range.map(|(from, to)| to - from);
        let cell = long_u.max(long_v) / most as f64;
        let count = |long: f64| ((long / cell - 1e-9).ceil() as usize).max(most.div_ceil(4)).max(2);
        Grid { range, cells: [count(long_u), count(long_v)] }
    }

    pub fn width(&self, axis: usize) -> f64 {
        (self.range[axis].1 - self.range[axis].0) / self.cells[axis] as f64
    }

    fn count(&self, axis: usize) -> usize {
        self.cells[axis] + DEGREE
    }

    /// The longer side.
    fn size(&self) -> f64 {
        self.range.iter().map(|(from, to)| to - from).fold(0.0, f64::max)
    }

    /// The cell of a place and where in it the place lies.
    fn cell(&self, axis: usize, t: f64) -> (usize, f64) {
        let place = (t - self.range[axis].0) / self.width(axis);
        let cell = (place.max(0.0) as usize).min(self.cells[axis] - 1);
        (cell, place - cell as f64)
    }

    /// The parts of a short straight line, each in a cell of its own.
    fn split(&self, a: [f64; 2], b: [f64; 2]) -> Vec<([f64; 2], [f64; 2])> {
        let mut shares = vec![0.0, 1.0];
        for axis in 0..2 {
            let place = |t: f64| (t - self.range[axis].0) / self.width(axis);
            let (from, to) = (place(a[axis]), place(b[axis]));
            let (low, high) = (from.min(to).floor() as i64 + 1, from.max(to).ceil() as i64);
            shares.extend((low..high).map(|line| (line as f64 - from) / (to - from)));
        }
        shares.sort_by(f64::total_cmp);
        let at = |t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        shares.windows(2).filter(|pair| pair[0] < pair[1]).map(|pair| (at(pair[0]), at(pair[1]))).collect()
    }

    fn row(&self, want: &Want) -> Row {
        let ((i, x), (j, y)) = (self.cell(0, want.at[0]), self.cell(1, want.at[1]));
        let (along, across) = (functions(x, self.width(0)), functions(y, self.width(1)));
        let mut row = Row { cell: [i, j], shares: [0.0; ALL], value: want.value, weight: want.weight };
        for &([du, dv], factor) in &want.parts {
            for a in 0..WIDE {
                for b in 0..WIDE {
                    row.shares[a * WIDE + b] += factor * along[du][a] * across[dv][b];
                }
            }
        }
        row
    }

    /// The number of a point in the equations. Neighbours across the shorter side are next to each other.
    fn number(&self, i: usize, j: usize) -> usize {
        if self.count(0) >= self.count(1) { i * self.count(1) + j } else { j * self.count(0) + i }
    }

    fn numbers(&self, cell: [usize; 2]) -> [usize; ALL] {
        std::array::from_fn(|k| self.number(cell[0] + k / WIDE, cell[1] + k % WIDE))
    }

    /// A sheet very near to a function: it has the same Taylor series up to the fifth order. Only places on the grid are
    /// asked.
    pub fn near(&self, place: &dyn Fn(f64, f64) -> Vec3) -> Result<Sheet> {
        let local = settled()?;
        let places = |axis: usize| -> Vec<f64> {
            let (from, to) = self.range[axis];
            let count = DEGREE * self.cells[axis];
            (0..=count).map(|k| if k == count { to } else { from + (to - from) * k as f64 / count as f64 }).collect()
        };
        // Each point follows from the six places in one cell; one in the middle of its reach settles it best
        let from = |axis: usize, i: usize| {
            let cell = i.saturating_sub(DEGREE / 2).min(self.cells[axis] - 1);
            (DEGREE * cell, local[i - cell])
        };
        let (us, vs) = (places(0), places(1));
        let given: Vec<Vec3> = us.iter().flat_map(|&u| vs.iter().map(move |&v| place(u, v))).collect();
        let sum = |parts: [Vec3; WIDE], shares: [f64; WIDE]| {
            parts.iter().zip(shares).fold(Vec3::ZERO, |sum, (p, share)| sum + *p * share)
        };
        let (nu, nv) = (self.count(0), self.count(1));
        let mut half = Vec::with_capacity(nu * vs.len());
        for i in 0..nu {
            let (start, shares) = from(0, i);
            half.extend((0..vs.len()).map(|j| sum(std::array::from_fn(|k| given[(start + k) * vs.len() + j]), shares)));
        }
        let mut net = Vec::with_capacity(nu * nv);
        for i in 0..nu {
            for j in 0..nv {
                let (start, shares) = from(1, j);
                net.push(sum(std::array::from_fn(|k| half[i * vs.len() + start + k]), shares));
            }
        }
        Ok(Sheet { grid: self.clone(), net })
    }
}

/// How the six points that count in a cell follow from the values at six even places of it.
fn settled() -> Result<[[f64; WIDE]; WIDE]> {
    let mut m: [[f64; WIDE]; WIDE] = std::array::from_fn(|k| functions(k as f64 / DEGREE as f64, 1.0)[0]);
    let mut own: [[f64; WIDE]; WIDE] = std::array::from_fn(|i| std::array::from_fn(|j| f64::from(u8::from(i == j))));
    for column in 0..WIDE {
        let largest = (column..WIDE).max_by(|&a, &b| m[a][column].abs().total_cmp(&m[b][column].abs()));
        let largest = largest.ok_or_else(|| Error::broken("a matrix without rows"))?;
        m.swap(column, largest);
        own.swap(column, largest);
        let pivot = m[column][column];
        for k in 0..WIDE {
            m[column][k] /= pivot;
            own[column][k] /= pivot;
        }
        for row in (0..WIDE).filter(|&row| row != column) {
            let factor = m[row][column];
            for k in 0..WIDE {
                m[row][k] -= factor * m[column][k];
                own[row][k] -= factor * own[column][k];
            }
        }
    }
    Ok(own)
}

impl Sheet {
    fn value(&self, row: &Row) -> Vec3 {
        let mut sum = Vec3::ZERO;
        for a in 0..WIDE {
            let start = (row.cell[0] + a) * self.grid.count(1) + row.cell[1];
            for (b, &p) in self.net[start..start + WIDE].iter().enumerate() {
                sum = sum + p * row.shares[a * WIDE + b];
            }
        }
        sum
    }

    /// The surface over the grid, with the parameters of the grid.
    pub fn surface(&self) -> SplineSurface {
        let knots = |axis: usize| -> Vec<f64> {
            let (from, to) = self.grid.range[axis];
            let cells = self.grid.cells[axis];
            let place = |k: usize| from + (to - from) * ((k as f64 - DEGREE as f64) / cells as f64);
            (0..cells + 2 * DEGREE + 1).map(|k| if k == cells + DEGREE { to } else { place(k) }).collect()
        };
        let whole = SplineSurface {
            degree_u: DEGREE,
            degree_v: DEGREE,
            knots_u: knots(0),
            knots_v: knots(1),
            points: self.net.clone(),
            weights: Vec::new(),
        };
        whole.piece(self.grid.range[0], self.grid.range[1])
    }
}

/// The area inside of a border, as a closed line of many short steps, each much shorter than a cell.
#[derive(Clone, Debug)]
pub(super) struct Region {
    pub border: Vec<[f64; 2]>,
}

impl Region {
    fn steps(&self) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
        (0..self.border.len()).map(|i| (self.border[i], self.border[(i + 1) % self.border.len()]))
    }

    /// Where the line with a fixed u is inside: from each first v to the second.
    fn ranges(&self, u: f64) -> Vec<(f64, f64)> {
        let mut crossings: Vec<f64> = self
            .steps()
            .filter(|(a, b)| (a[0] <= u) != (b[0] <= u))
            .map(|(a, b)| a[1] + (b[1] - a[1]) * ((u - a[0]) / (b[0] - a[0])))
            .collect();
        crossings.sort_by(f64::total_cmp);
        crossings.as_chunks::<2>().0.iter().map(|&[from, to]| (from, to)).collect()
    }
}

/// The places of Gauss' rule from 0 to 1, with their weights.
fn gauss() -> impl Iterator<Item = (f64, f64)> + Clone {
    GAUSS.iter().flat_map(|&(x, w)| [((1.0 - x) / 2.0, w / 2.0), ((1.0 + x) / 2.0, w / 2.0)])
}

/// Gauss' rule with three places from 0 to 1.
const THREE: [(f64, f64); 3] =
    [(0.112_701_665_379_258_3, 5.0 / 18.0), (0.5, 4.0 / 9.0), (0.887_298_334_620_741_7, 5.0 / 18.0)];

type Cell = Box<[[f64; ALL]; ALL]>;

/// Adds the energy at one place to the matrix of its cell.
fn add_energy(cell: &mut Cell, energy: Energy, (x, y): (f64, f64), h: [f64; 2], weight: f64) {
    let (along, across) = (functions(x, h[0]), functions(y, h[1]));
    for &([du, dv], factor) in energy.orders() {
        let row: [f64; ALL] = std::array::from_fn(|k| along[du][k / WIDE] * across[dv][k % WIDE]);
        for a in 0..ALL {
            let left = row[a] * weight * factor;
            for b in 0..ALL {
                cell[a][b] += left * row[b];
            }
        }
    }
}

/// Adds the energy of a narrow strip at `x`, from the lower side of the cell up to `y`.
fn add_strip(cell: &mut Cell, energy: Energy, x: f64, y: f64, h: [f64; 2], weight: f64) {
    let along = functions(x, h[0]);
    let mut across = [[[0.0; WIDE]; WIDE]; 4];
    for (t, share) in gauss() {
        let rows = functions(y * t, h[1]);
        for (sums, row) in across.iter_mut().zip(&rows) {
            for a in 0..WIDE {
                for b in 0..WIDE {
                    sums[a][b] += row[a] * row[b] * share * y;
                }
            }
        }
    }
    for &([du, dv], factor) in energy.orders() {
        for a in 0..ALL {
            let left = along[du][a / WIDE] * weight * factor;
            for b in 0..ALL {
                cell[a][b] += left * along[du][b / WIDE] * across[dv][a % WIDE][b % WIDE];
            }
        }
    }
}

fn empty_cell() -> Cell {
    Box::new([[0.0; ALL]; ALL])
}

/// The bending of the cells: one matrix for all whole cells, and one for each that the border cuts.
struct Stiffness {
    whole: Cell,
    cut: HashMap<[usize; 2], Cell>,
    inside: Vec<bool>,
}

impl Stiffness {
    fn new(grid: &Grid, region: Option<&Region>, energy: Energy) -> Stiffness {
        let h = [grid.width(0), grid.width(1)];
        let order = if energy == Energy::Bending { 2 } else { 3 };
        // So that the numbers do not depend on the unit
        let scale = h[0] * h[1] * grid.size().powi(2 * order - 2);
        let mut whole = empty_cell();
        for (x, one) in gauss() {
            for (y, two) in gauss() {
                add_energy(&mut whole, energy, (x, y), h, scale * one * two);
            }
        }
        let [nu, nv] = grid.cells;
        let mut inside = vec![true; nu * nv];
        let mut cut: HashMap<[usize; 2], Cell> = HashMap::new();
        if let Some(region) = region {
            for (a, b) in region.steps() {
                let range = |axis: usize| {
                    let (low, high) = (a[axis].min(b[axis]), a[axis].max(b[axis]));
                    grid.cell(axis, low).0..=grid.cell(axis, high).0
                };
                for i in range(0) {
                    for j in range(1) {
                        cut.entry([i, j]).or_insert_with(empty_cell);
                    }
                }
            }
            for i in 0..nu {
                let middle = region.ranges(grid.range[0].0 + h[0] * (i as f64 + 0.5));
                for j in 0..nv {
                    let v = grid.range[1].0 + h[1] * (j as f64 + 0.5);
                    inside[i * nv + j] = middle.iter().any(|&(from, to)| from < v && v < to);
                }
            }
            let mut below: Vec<usize> = Vec::new();
            for (a, b) in region.steps() {
                for (a, b) in grid.split(a, b) {
                    let half = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
                    let ((i, _), (j, _)) = (grid.cell(0, half[0]), grid.cell(1, half[1]));
                    below.clear();
                    below.extend((0..=j).filter(|&row| cut.contains_key(&[i, row])));
                    let at = |t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                    for (t, share) in THREE {
                        let [u, v] = at(t);
                        let x = (u - grid.range[0].0) / h[0] - i as f64;
                        let y = (v - grid.range[1].0) / h[1] - j as f64;
                        // With the inside on the left, what lies below a step to the left counts, below one to the right not
                        let weight = scale * share * (a[0] - b[0]) / h[0];
                        for &row in &below {
                            if let Some(cell) = cut.get_mut(&[i, row]) {
                                add_strip(cell, energy, x, if row == j { y } else { 1.0 }, h, weight);
                            }
                        }
                    }
                }
            }
        }
        Stiffness { whole, cut, inside }
    }

    /// The matrix of a cell inside of the border, if any of it lies there.
    fn of(&self, grid: &Grid, cell: [usize; 2]) -> Option<&Cell> {
        let own = self.cut.get(&cell);
        own.or_else(|| self.inside[cell[0] * grid.cells[1] + cell[1]].then_some(&self.whole))
    }
}

/// Symmetric equations in which each unknown is bound only to its near neighbours, solved after Cholesky.
struct Band {
    /// The part up to the diagonal, row by row, `width + 1` numbers each.
    rows: Vec<f64>,
    width: usize,
}

impl Band {
    fn new(count: usize, width: usize) -> Band {
        Band { rows: vec![0.0; count * (width + 1)], width }
    }

    fn add(&mut self, a: usize, b: usize, value: f64) {
        if b <= a {
            self.rows[a * (self.width + 1) + b + self.width - a] += value;
        }
    }

    fn settle(&mut self) -> Result<()> {
        let (w, stride) = (self.width, self.width + 1);
        let count = self.rows.len() / stride;
        for i in 0..count {
            let (before, own) = self.rows.split_at_mut(i * stride);
            let own = &mut own[..stride];
            let first = i.saturating_sub(w);
            for j in first..i {
                let other = &before[j * stride..(j + 1) * stride];
                // Both rows begin somewhere; what both have lies before column j
                let start = first.max(j.saturating_sub(w));
                let a = &own[start + w - i..j + w - i];
                let b = &other[start + w - j..w];
                let sum = a.iter().zip(b).fold(0.0, |sum, (x, y)| sum + x * y);
                own[j + w - i] = (own[j + w - i] - sum) / other[w];
            }
            let sum: f64 = own[first + w - i..w].iter().map(|x| x * x).sum();
            let left = own[w] - sum;
            if left.is_nan() || left <= 1e-14 * own[w] {
                return Err(Error::refused("the conditions leave the surface open; give more points or a border"));
            }
            own[w] = left.sqrt();
        }
        Ok(())
    }

    fn solve(&self, right: &mut [Vec3]) {
        let (w, stride) = (self.width, self.width + 1);
        for i in 0..right.len() {
            let row = &self.rows[i * stride..(i + 1) * stride];
            let mut value = right[i];
            for j in i.saturating_sub(w)..i {
                value = value - right[j] * row[j + w - i];
            }
            right[i] = value / row[w];
        }
        for i in (0..right.len()).rev() {
            let row = &self.rows[i * stride..(i + 1) * stride];
            right[i] = right[i] / row[w];
            let value = right[i];
            for j in i.saturating_sub(w)..i {
                right[j] = right[j] - value * row[j + w - i];
            }
        }
    }
}

/// A plate whose equations are ready to be solved.
pub(super) struct Plate {
    grid: Grid,
    stiffness: Stiffness,
}

impl Plate {
    pub fn new(grid: Grid, region: Option<&Region>, energy: Energy) -> Plate {
        let stiffness = Stiffness::new(&grid, region, energy);
        Plate { grid, stiffness }
    }

    /// The equations with `stiff` times the bending.
    fn band(&self, rows: &[Row], stiff: f64, heavy: f64) -> Result<Band> {
        let grid = &self.grid;
        let short = grid.count(0).min(grid.count(1));
        let mut band = Band::new(grid.count(0) * grid.count(1), DEGREE * short + DEGREE);
        let mut put = |cell: [usize; 2], matrix: &Cell, factor: f64| {
            let numbers = grid.numbers(cell);
            for (a, line) in numbers.iter().zip(matrix.iter()) {
                for (b, value) in numbers.iter().zip(line) {
                    band.add(*a, *b, value * factor);
                }
            }
        };
        for i in 0..grid.cells[0] {
            for j in 0..grid.cells[1] {
                if let Some(matrix) = self.stiffness.of(grid, [i, j]) {
                    put([i, j], matrix, stiff);
                }
                if !self.stiffness.inside[i * grid.cells[1] + j] || self.stiffness.cut.contains_key(&[i, j]) {
                    put([i, j], &self.stiffness.whole, stiff * OUTSIDE);
                }
            }
        }
        for row in rows {
            let numbers = grid.numbers(row.cell);
            for (a, one) in numbers.iter().zip(&row.shares) {
                let left = one * row.weight * heavy;
                if left != 0.0 {
                    for (b, two) in numbers.iter().zip(&row.shares) {
                        band.add(*a, *b, left * two);
                    }
                }
            }
        }
        band.settle()?;
        Ok(band)
    }

    /// Takes from `right` how much the plate resists.
    fn resist(&self, net: &[Vec3], stiff: f64, right: &mut [Vec3]) {
        let grid = &self.grid;
        for i in 0..grid.cells[0] {
            for j in 0..grid.cells[1] {
                let Some(matrix) = self.stiffness.of(grid, [i, j]) else { continue };
                let numbers = grid.numbers([i, j]);
                let own: [Vec3; ALL] = std::array::from_fn(|k| net[(i + k / WIDE) * grid.count(1) + j + k % WIDE]);
                for (a, line) in numbers.iter().zip(matrix.iter()) {
                    let sum = own.iter().zip(line).fold(Vec3::ZERO, |sum, (p, value)| sum + *p * *value);
                    right[*a] = right[*a] - sum * stiff;
                }
            }
        }
    }

    fn step(&self, sheet: &mut Sheet, band: &Band, mut right: Vec<Vec3>) {
        band.solve(&mut right);
        let (nu, nv) = (self.grid.count(0), self.grid.count(1));
        for i in 0..nu {
            for j in 0..nv {
                sheet.net[i * nv + j] = sheet.net[i * nv + j] + right[self.grid.number(i, j)];
            }
        }
    }

    fn pull(&self, rows: &[Row], misses: &[Vec3], heavy: f64, right: &mut [Vec3]) {
        for (row, miss) in rows.iter().zip(misses) {
            for (a, share) in self.grid.numbers(row.cell).iter().zip(&row.shares) {
                right[*a] = right[*a] + *miss * (share * row.weight * heavy);
            }
        }
    }

    /// The sheet that bends least away from `base` and meets the conditions as well as the grid allows.
    pub fn exactly(&self, base: &Sheet, wants: &[Want]) -> Result<Sheet> {
        let mut rows: Vec<Row> = wants.iter().map(|want| self.grid.row(want)).collect();
        for row in &mut rows {
            row.value = row.value - base.value(row);
        }
        // On finer cells the plate gets stiffer, and each condition stands for a shorter piece
        let heavy = HEAVY * (self.grid.cells[0].max(self.grid.cells[1]) as f64 / 8.0).powi(4);
        let band = self.band(&rows, 1.0, heavy)?;
        let mut added = Sheet { grid: self.grid.clone(), net: vec![Vec3::ZERO; base.net.len()] };
        let mut pulls = vec![Vec3::ZERO; rows.len()];
        let size = rows.iter().map(|row| row.value.length()).fold(0.0, f64::max);
        let mut before = f64::INFINITY;
        for _ in 0..ROUNDS {
            let misses: Vec<Vec3> =
                rows.iter().zip(&pulls).map(|(row, pull)| row.value - added.value(row) + *pull).collect();
            let mut right = vec![Vec3::ZERO; added.net.len()];
            self.pull(&rows, &misses, heavy, &mut right);
            self.resist(&added.net, 1.0, &mut right);
            let old = added.net.clone();
            self.step(&mut added, &band, right);
            for (row, pull) in rows.iter().zip(&mut pulls) {
                *pull = *pull + row.value - added.value(row);
            }
            let moved = added.net.iter().zip(&old).map(|(a, b)| (*a - *b).length()).fold(0.0, f64::max);
            if moved <= 1e-13 * size || (moved <= 1e-9 * size && moved >= 0.5 * before) {
                break;
            }
            before = moved;
        }
        for (own, base) in added.net.iter_mut().zip(&base.net) {
            *own = *own + *base;
        }
        Ok(added)
    }

    /// The sheet that weighs its bending away from `base`, times `stiff`, against the squares of what it misses.
    pub fn nearly(&self, base: &Sheet, wants: &[Want], stiff: f64) -> Result<Sheet> {
        let rows: Vec<Row> = wants.iter().map(|want| self.grid.row(want)).collect();
        let misses: Vec<Vec3> = rows.iter().map(|row| row.value - base.value(row)).collect();
        let band = self.band(&rows, stiff, 1.0)?;
        let mut sheet = base.clone();
        let mut right = vec![Vec3::ZERO; sheet.net.len()];
        self.pull(&rows, &misses, 1.0, &mut right);
        self.step(&mut sheet, &band, right);
        Ok(sheet)
    }
}
