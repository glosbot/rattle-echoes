// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A net of cubics in both directions that runs smoothly from cell to cell, and the one that lies nearest to given places
//! and bends least.
//!
//! Every node holds a place, its derivatives along u and v, and the mixed one (F. K. Bogner, R. L. Fox and L. A. Schmit,
//! The generation of interelement compatible stiffness and mass matrices, 1965). So a border is kept as it is by leaving
//! the values of its nodes alone.

use super::side::{Mark, shares};
use geom::SplineSurface;
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;

/// The values of a node: the place, along u, along v, and the mixed derivative.
type Node = [Vec3; 4];

/// The net. `nodes[i * v.len() + j]` stands at `u[i]` and `v[j]`.
#[derive(Clone, Debug)]
pub(super) struct Net {
    /// Where the nodes stand, in millimetres, nearly.
    pub u: Vec<f64>,
    pub v: Vec<f64>,
    /// It goes around: the last row along u is the first one again.
    pub around: bool,
    /// The end of v is one point, in which the surface has one tangent plane.
    pub pole: bool,
    nodes: Vec<Node>,
}

/// A place on the net: its cell, the parts of the cell before it, and how much it counts.
#[derive(Clone, Copy, Debug)]
pub(super) struct Spot {
    pub cell: [usize; 2],
    pub part: [f64; 2],
    pub weight: f64,
}

impl Net {
    /// Between four sides: along u at the start and the end of v, and along v at the start and the end of u (S. A. Coons,
    /// Surfaces for computer-aided design of space forms, 1967).
    pub fn between(u: Vec<f64>, v: Vec<f64>, along_u: [&[Mark]; 2], along_v: [&[Mark]; 2]) -> Net {
        let [wide, high] = [u[u.len() - 1], v[v.len() - 1]];
        let corner = |i: usize, j: usize| along_u[j][if i == 0 { 0 } else { u.len() - 1 }].0;
        let corners = [[corner(0, 0), corner(0, 1)], [corner(1, 0), corner(1, 1)]];
        let twist = (corners[1][1] - corners[1][0] - corners[0][1] + corners[0][0]) / (wide * high);
        let mut nodes = Vec::with_capacity(u.len() * v.len());
        for (i, &at_u) in u.iter().enumerate() {
            for (j, &at_v) in v.iter().enumerate() {
                let (s, t) = (at_u / wide, at_v / high);
                let mix = |a: Vec3, b: Vec3, x: f64| a * (1.0 - x) + b * x;
                let (low, top) = (along_u[0][i], along_u[1][i]);
                let (left, right) = (along_v[0][j], along_v[1][j]);
                let [first, last] = corners.map(|[a, b]| mix(a, b, t));
                let [near, far] = [mix(corners[0][0], corners[1][0], s), mix(corners[0][1], corners[1][1], s)];
                nodes.push([
                    mix(low.0, top.0, t) + mix(left.0, right.0, s) - mix(first, last, s),
                    mix(low.1, top.1, t) + (right.0 - left.0) / wide - (last - first) / wide,
                    (top.0 - low.0) / high + mix(left.1, right.1, s) - (far - near) / high,
                    (top.1 - low.1) / high + (right.1 - left.1) / wide - twist,
                ]);
            }
        }
        let mut net = Net { u, v, around: false, pole: false, nodes };
        net.hold(along_u, Some(along_v));
        net
    }

    /// Between two loops along u, straight from one to the other.
    pub fn ring(u: Vec<f64>, v: Vec<f64>, along_u: [&[Mark]; 2]) -> Net {
        let high = v[v.len() - 1];
        let mut nodes = Vec::with_capacity(u.len() * v.len());
        for (low, top) in along_u[0].iter().zip(along_u[1]) {
            for at in &v {
                let t = at / high;
                let mix = |a: Vec3, b: Vec3| a * (1.0 - t) + b * t;
                nodes.push([mix(low.0, top.0), mix(low.1, top.1), (top.0 - low.0) / high, (top.1 - low.1) / high]);
            }
        }
        let mut net = Net { u, v, around: true, pole: false, nodes };
        net.hold(along_u, None);
        net
    }

    /// Between a loop along u and a point, in which all lines along v end on the plane of the two directions `ways`.
    pub fn cap(u: Vec<f64>, v: Vec<f64>, along_u: &[Mark], centre: Vec3, ways: [Vec3; 2]) -> Net {
        let still: Vec<Mark> = vec![(centre, Vec3::ZERO); u.len()];
        let mut net = Net::ring(u, v, [along_u, &still]);
        net.pole = true;
        let (rows, count) = (net.u.len(), net.v.len());
        let (long, high) = (net.u[rows - 1], net.v[count - 1]);
        for i in 0..rows {
            // The last row is the first one, to the last digit
            let turn = TAU * if i + 1 == rows { 0.0 } else { net.u[i] / long };
            let (sin, cos) = turn.sin_cos();
            let node = &mut net.nodes[i * count + count - 1];
            node[2] = -(ways[0] * cos + ways[1] * sin) / high;
            node[3] = (ways[0] * sin - ways[1] * cos) * (TAU / long / high);
        }
        net
    }

    /// Writes the borders into their nodes to the last digit.
    fn hold(&mut self, along_u: [&[Mark]; 2], along_v: Option<[&[Mark]; 2]>) {
        let (rows, count) = (self.u.len(), self.v.len());
        for i in 0..rows {
            for (j, marks) in [0, count - 1].into_iter().zip(along_u) {
                self.nodes[i * count + j][0] = marks[i].0;
                self.nodes[i * count + j][1] = marks[i].1;
            }
        }
        for (i, marks) in [0, rows - 1].into_iter().zip(along_v.into_iter().flatten()) {
            for (j, mark) in marks.iter().enumerate() {
                // The corners have their places from the other sides
                if j > 0 && j + 1 < count {
                    self.nodes[i * count + j][0] = mark.0;
                }
                self.nodes[i * count + j][2] = mark.1;
            }
        }
    }

    pub fn cells(&self) -> [usize; 2] {
        [self.u.len() - 1, self.v.len() - 1]
    }

    /// How wide a cell is along u and along v.
    pub fn size(&self, cell: [usize; 2]) -> [f64; 2] {
        [self.u[cell[0] + 1] - self.u[cell[0]], self.v[cell[1] + 1] - self.v[cell[1]]]
    }

    /// The parameters of a spot.
    pub fn place(&self, spot: &Spot) -> (f64, f64) {
        let [wide, high] = self.size(spot.cell);
        (self.u[spot.cell[0]] + wide * spot.part[0], self.v[spot.cell[1]] + high * spot.part[1])
    }

    /// The place, and the derivatives along u and v.
    pub fn look(&self, spot: &Spot) -> [Vec3; 3] {
        let [wide, high] = self.size(spot.cell);
        let (along_u, along_v) = (shares(spot.part[0], wide), shares(spot.part[1], high));
        let mut found = [Vec3::ZERO; 3];
        for a in 0..4 {
            for b in 0..4 {
                let value =
                    self.nodes[(spot.cell[0] + a / 2) * self.v.len() + spot.cell[1] + b / 2][a % 2 + 2 * (b % 2)];
                for (own, [i, j]) in found.iter_mut().zip([[0, 0], [1, 0], [0, 1]]) {
                    *own = *own + value * (along_u[i][a] * along_v[j][b]);
                }
            }
        }
        found
    }

    /// How slow a parameter becomes inside, at worst: its speed at a node as a part of the mean one between the nodes
    /// beside it.
    pub fn slowest(&self) -> f64 {
        let (rows, count) = (self.u.len(), self.v.len());
        let node = |i: usize, j: usize| &self.nodes[i * count + j];
        let part = |way: Vec3, from: &Node, to: &Node, long: f64| way.length() * long / (to[0] - from[0]).length();
        let mut slowest = f64::INFINITY;
        for j in 1..count - 1 {
            for i in usize::from(!self.around)..rows - 1 {
                // On a ring the row before the first is the last but one
                let before = if i == 0 { rows - 2 } else { i - 1 };
                let wide =
                    self.u[i + 1] - self.u[i] + if i == 0 { self.u[rows - 1] } else { self.u[i] } - self.u[before];
                slowest = slowest.min(part(node(i, j)[1], node(before, j), node(i + 1, j), wide)).min(part(
                    node(i, j)[2],
                    node(i, j - 1),
                    node(i, j + 1),
                    self.v[j + 1] - self.v[j - 1],
                ));
            }
        }
        slowest
    }

    /// The same surface as a spline of degree 3 with double knots.
    pub fn surface(&self) -> SplineSurface {
        let knots = |nodes: &[f64]| {
            let last = nodes.len() - 1;
            let mut knots = Vec::with_capacity(2 * nodes.len() + 4);
            for (i, &at) in nodes.iter().enumerate() {
                knots.extend(vec![at; if i == 0 || i == last { 4 } else { 2 }]);
            }
            knots
        };
        // The points before and behind a node lie a third of a cell away from it
        let steps = |nodes: &[f64], i: usize| {
            let before = if i == 0 { 0.0 } else { (nodes[i - 1] - nodes[i]) / 3.0 };
            [before, if i + 1 == nodes.len() { 0.0 } else { (nodes[i + 1] - nodes[i]) / 3.0 }]
        };
        let mut points = Vec::with_capacity(4 * self.nodes.len());
        for i in 0..self.u.len() {
            for a in steps(&self.u, i) {
                for j in 0..self.v.len() {
                    let [place, u, v, both] = self.nodes[i * self.v.len() + j];
                    points.extend(steps(&self.v, j).map(|b| place + u * a + v * b + both * (a * b)));
                }
            }
        }
        SplineSurface {
            degree_u: 3,
            degree_v: 3,
            knots_u: knots(&self.u),
            knots_v: knots(&self.v),
            points,
            weights: Vec::new(),
        }
    }

    /// Whether a value of a node belongs to the border.
    fn is_held(&self, i: usize, j: usize, value: usize) -> bool {
        let on_u = (j == 0 || j + 1 == self.v.len()) && value < 2;
        let on_v = !self.around && (i == 0 || i + 1 == self.u.len()) && value.is_multiple_of(2);
        on_u || on_v || (self.pole && j + 1 == self.v.len())
    }
}

/// The equations of a net for one stiffness, solved up to the right side.
pub(super) struct Plate {
    /// The row of each value of each node, four for a node.
    numbers: Vec<usize>,
    /// The factor of the matrix, row by row up to the diagonal.
    rows: Vec<f64>,
    width: usize,
    spots: Vec<Spot>,
    /// What the borders give to the right side.
    start: Vec<Vec3>,
    held: Vec<bool>,
}

/// The places and weights of the rule of Gauss with four points, on a piece from 0 to 1.
const GAUSS: [(f64, f64); 4] = [
    (0.069_431_844_202_973_71, 0.173_927_422_568_726_93),
    (0.330_009_478_207_571_87, 0.326_072_577_431_273_07),
    (0.669_990_521_792_428_1, 0.326_072_577_431_273_07),
    (0.930_568_155_797_026_3, 0.173_927_422_568_726_93),
];

/// The products of the cubics of a piece, and of their first and second derivatives, integrated over it.
fn products(wide: f64) -> [[[f64; 4]; 4]; 3] {
    let mut sums = [[[0.0; 4]; 4]; 3];
    for (x, weight) in GAUSS {
        let rows = shares(x, wide);
        for (sum, row) in sums.iter_mut().zip(&rows) {
            for (line, a) in sum.iter_mut().zip(row) {
                for (value, b) in line.iter_mut().zip(row) {
                    *value += weight * wide * a * b;
                }
            }
        }
    }
    sums
}

impl Plate {
    /// Weighs the bending, times `stiff`, against the squares of the distances at the spots.
    pub fn new(net: &Net, stiff: f64, spots: Vec<Spot>) -> Result<Plate> {
        let [cells_u, cells_v] = net.cells();
        let (count_u, count_v) = (if net.around { cells_u } else { cells_u + 1 }, cells_v + 1);
        // Counted across the shorter way, so that the numbers of neighbours lie close. A ring is laid flat for it.
        let across = count_u.min(count_v);
        let flat = |i: usize| {
            if !net.around {
                i
            } else if 2 * i < count_u {
                2 * i
            } else {
                2 * (count_u - i) - 1
            }
        };
        let number = |i: usize, j: usize| if across == count_v { flat(i) * across + j } else { j * across + flat(i) };
        let mut numbers = Vec::with_capacity(4 * net.nodes.len());
        let mut held = vec![false; 4 * count_u * count_v];
        for i in 0..=cells_u {
            for j in 0..count_v {
                for value in 0..4 {
                    let own = 4 * number(i % count_u, j) + value;
                    held[own] = net.is_held(i, j, value);
                    numbers.push(own);
                }
            }
        }
        let mut plate = Plate { numbers, rows: Vec::new(), width: 0, spots, start: vec![Vec3::ZERO; held.len()], held };
        for i in 0..cells_u {
            for j in 0..cells_v {
                let own = plate.own(net, [i, j]);
                let (low, high) = own.iter().fold((usize::MAX, 0), |(low, high), at| (low.min(*at), high.max(*at)));
                plate.width = plate.width.max(high - low);
            }
        }
        plate.rows = vec![0.0; plate.held.len() * (plate.width + 1)];
        for i in 0..cells_u {
            let along_u = products(net.size([i, 0])[0]);
            for j in 0..cells_v {
                let along_v = products(net.size([i, j])[1]);
                let bend = |[a, b]: [usize; 2], [c, d]: [usize; 2]| {
                    let part = |u: usize, v: usize| along_u[u][a][c] * along_v[v][b][d];
                    stiff * (part(2, 0) + 2.0 * part(1, 1) + part(0, 2))
                };
                plate.add(net, [i, j], &bend);
            }
        }
        for spot in plate.spots.clone() {
            let [wide, high] = net.size(spot.cell);
            let (along_u, along_v) = (shares(spot.part[0], wide)[0], shares(spot.part[1], high)[0]);
            let share = |[a, b]: [usize; 2]| along_u[a] * along_v[b];
            plate.add(net, spot.cell, &|one, two| spot.weight * share(one) * share(two));
        }
        for (own, _) in plate.held.clone().iter().enumerate().filter(|(_, held)| **held) {
            plate.rows[own * (plate.width + 1) + plate.width] = 1.0;
        }
        plate.settle()?;
        Ok(plate)
    }

    /// The rows of the sixteen values of a cell: four along u for each of the four along v.
    fn own(&self, net: &Net, cell: [usize; 2]) -> [usize; 16] {
        std::array::from_fn(|k| self.numbers[4 * at(net, cell, k) + kind(k)])
    }

    /// Adds the products of one cell. What a border holds goes to the right side.
    fn add(&mut self, net: &Net, cell: [usize; 2], value: &dyn Fn([usize; 2], [usize; 2]) -> f64) {
        let own = self.own(net, cell);
        for (k, &row) in own.iter().enumerate().filter(|(_, row)| !self.held[**row]) {
            for (l, &column) in own.iter().enumerate() {
                if self.held[column] {
                    let known = net.nodes[at(net, cell, l)][kind(l)];
                    self.start[row] = self.start[row] - known * value([k / 4, k % 4], [l / 4, l % 4]);
                } else if column <= row {
                    self.rows[row * (self.width + 1) + column + self.width - row] +=
                        value([k / 4, k % 4], [l / 4, l % 4]);
                }
            }
        }
    }

    /// Splits the matrix into a triangle and its mirror image (A.-L. Cholesky).
    fn settle(&mut self) -> Result<()> {
        let (w, stride) = (self.width, self.width + 1);
        for i in 0..self.held.len() {
            let (before, own) = self.rows.split_at_mut(i * stride);
            let own = &mut own[..stride];
            let first = i.saturating_sub(w);
            for j in first..i {
                let other = &before[j * stride..(j + 1) * stride];
                let start = first.max(j.saturating_sub(w));
                let (a, b) = (&own[start + w - i..j + w - i], &other[start + w - j..w]);
                let sum = product(a, b);
                own[j + w - i] = (own[j + w - i] - sum) / other[w];
            }
            let sum = product(&own[first + w - i..w], &own[first + w - i..w]);
            let left = own[w] - sum;
            if left.is_nan() || left <= 1e-15 * own[w] {
                return Err(Error::limit("the equations of the surface lose their digits"));
            }
            own[w] = left.sqrt();
        }
        Ok(())
    }

    /// Lays the net at the places that are wanted for the spots, one for each.
    pub fn lay(&self, net: &mut Net, wanted: &[Vec3]) {
        let mut right = self.start.clone();
        for (spot, place) in self.spots.iter().zip(wanted) {
            let [wide, high] = net.size(spot.cell);
            let (along_u, along_v) = (shares(spot.part[0], wide)[0], shares(spot.part[1], high)[0]);
            for (k, &row) in self.own(net, spot.cell).iter().enumerate().filter(|(_, row)| !self.held[**row]) {
                right[row] = right[row] + *place * (spot.weight * along_u[k / 4] * along_v[k % 4]);
            }
        }
        let (w, stride) = (self.width, self.width + 1);
        for i in 0..right.len() {
            let row = &self.rows[i * stride..(i + 1) * stride];
            let first = i.saturating_sub(w);
            let sum = right[first..i].iter().zip(&row[first + w - i..w]).fold(right[i], |sum, (p, x)| sum - *p * *x);
            right[i] = sum / row[w];
        }
        for i in (0..right.len()).rev() {
            let row = &self.rows[i * stride..(i + 1) * stride];
            right[i] = right[i] / row[w];
            let value = right[i];
            let first = i.saturating_sub(w);
            for (p, x) in right[first..i].iter_mut().zip(&row[first + w - i..w]) {
                *p = *p - value * *x;
            }
        }
        for (k, &row) in self.numbers.iter().enumerate().filter(|(_, row)| !self.held[**row]) {
            net.nodes[k / 4][k % 4] = right[row];
        }
    }
}

/// The node of the k-th value of a cell.
fn at(net: &Net, cell: [usize; 2], k: usize) -> usize {
    (cell[0] + k / 8) * net.v.len() + cell[1] + k % 4 / 2
}

/// Which of the four values of its node the k-th value of a cell is.
fn kind(k: usize) -> usize {
    k / 4 % 2 + 2 * (k % 2)
}

/// The sum of the products, eight at a time: this is where the time goes.
fn product(a: &[f64], b: &[f64]) -> f64 {
    let mut sums = [0.0; 8];
    let (whole_a, rest_a) = a.split_at(a.len() / 8 * 8);
    let (whole_b, rest_b) = b.split_at(a.len() / 8 * 8);
    for (x, y) in whole_a.chunks_exact(8).zip(whole_b.chunks_exact(8)) {
        for (sum, (x, y)) in sums.iter_mut().zip(x.iter().zip(y)) {
            *sum += x * y;
        }
    }
    sums.iter().sum::<f64>() + rest_a.iter().zip(rest_b).map(|(x, y)| x * y).sum::<f64>()
}
