// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Points that are known exactly: the corners of the triangles on a fine grid of whole numbers, and the points where
//! lines and planes through such corners cross, as quotients of whole numbers.
//!
//! How large the numbers get, in binary digits: a corner 46, a difference 47, a normal 95, the distance number of a plane
//! 143. A point where a line meets a plane has 192 above and 144 below the fraction bar, one where three planes meet 336
//! and 288. To ask on which side of a line a point lies takes 336 + 336 + 288 + 3 = 963.

use super::int::{Int, determinant};
use num::Vec3;
use std::cmp::Ordering;
use std::collections::HashMap;

/// A corner lies at most 2^46 steps from the middle of all: a step is a 10^-13th part of the size of the whole.
const DIGITS: i32 = 46;
/// So far `near` can be beside the exact place, in steps. The quotient of two rounded numbers below 2^47 is right to
/// 2^47 * 4 * 2^-53 = 2^-4.
const BESIDE: f64 = 0.07;
/// The width of the cells in which points are looked up, in steps.
const CELL: f64 = 8.0;

/// A corner in steps of the grid.
pub type Whole = [i64; 3];

/// The place of a point.
#[derive(Clone)]
enum Exact {
    Whole(Whole),
    /// x, y and z above the fraction bar and what is below it, which is above 0.
    Ratio(Box<[Int; 4]>),
}

/// From millimetres to steps and back.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    middle: Vec3,
    /// Steps in a millimetre, a power of two.
    steps: f64,
}

impl Grid {
    /// The finest grid on which these points have few enough digits. They are finite.
    pub fn around(points: impl Iterator<Item = Vec3> + Clone) -> Grid {
        let low = points.clone().fold([f64::INFINITY; 3], |low, p| [low[0].min(p.x), low[1].min(p.y), low[2].min(p.z)]);
        let high = points.fold([f64::NEG_INFINITY; 3], |h, p| [h[0].max(p.x), h[1].max(p.y), h[2].max(p.z)]);
        let half = (0..3).map(|k| high[k] / 2.0 - low[k] / 2.0).fold(0.0, f64::max);
        // Sizes below this are no sizes: the steps of their grid would be more than a number holds. All corners are one.
        if !(half > 1e-100 && half.is_finite()) {
            return Grid {
                middle: if half <= 1e-100 { Vec3::new(low[0], low[1], low[2]) } else { Vec3::ZERO },
                steps: 1.0,
            };
        }
        // One power more than the size itself, so that rounding the middle does no harm
        let mut power = 0;
        let mut size = half;
        while size >= 1.0 {
            (size, power) = (size / 2.0, power + 1);
        }
        while size < 0.5 {
            (size, power) = (size * 2.0, power - 1);
        }
        let steps = 2f64.powi(DIGITS - 1 - power);
        // The middle is a point of the grid that has few digits, so that corners with few digits stay exact
        let coarse = 2f64.powi(power - 2);
        let round = |k: usize| ((high[k] / 2.0 + low[k] / 2.0) / coarse).round() * coarse;
        Grid { middle: Vec3::new(round(0), round(1), round(2)), steps }
    }

    /// The nearest point of the grid.
    pub fn whole(&self, p: Vec3) -> Whole {
        let p = (p - self.middle) * self.steps;
        [p.x, p.y, p.z].map(|x| x.round() as i64)
    }

    /// From steps to millimetres.
    pub fn place(&self, near: [f64; 3]) -> Vec3 {
        Vec3::new(near[0], near[1], near[2]) / self.steps + self.middle
    }
}

/// The plane of a triangle, with its normal to the side from which the corners run counter-clockwise.
#[derive(Clone)]
pub struct Plane {
    normal: [i128; 3],
    /// The normal times any point of the plane.
    at: Int,
    corner: Whole,
    /// The normal, rounded.
    pub near: [f64; 3],
}

/// The two axes that are left when one looks at a plane along the third one, in the order in which what runs
/// counter-clockwise around the normal runs so in them.
#[derive(Clone, Copy, Debug)]
pub struct Flat {
    pub u: usize,
    pub v: usize,
}

impl Plane {
    /// `None` when the corners lie on one line.
    pub fn through([a, b, c]: [Whole; 3]) -> Option<Plane> {
        let [p, q] = [b, c].map(|end| [0, 1, 2].map(|k| i128::from(end[k] - a[k])));
        Plane::with(a, [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]])
    }

    /// The plane that holds the line from `a` to `b` and the direction of an axis.
    fn along(a: Whole, b: Whole, axis: usize) -> Option<Plane> {
        let p = [0, 1, 2].map(|k| i128::from(b[k] - a[k]));
        let mut normal = [0; 3];
        normal[(axis + 1) % 3] = -p[(axis + 2) % 3];
        normal[(axis + 2) % 3] = p[(axis + 1) % 3];
        Plane::with(a, normal)
    }

    fn with(corner: Whole, normal: [i128; 3]) -> Option<Plane> {
        if normal == [0; 3] {
            return None;
        }
        let parts = [0, 1, 2].map(|k| Int::from(normal[k]).times(&Int::from(i128::from(corner[k]))));
        let at = parts[0].plus(&parts[1]).plus(&parts[2]);
        Some(Plane { normal, at, corner, near: normal.map(|n| n as f64) })
    }

    /// How one looks at it: along the axis to which it is most nearly square.
    pub fn flat(&self) -> Flat {
        let size = self.normal.map(i128::unsigned_abs);
        let axis = if size[0] >= size[1] && size[0] >= size[2] { 0 } else { 1 + usize::from(size[2] > size[1]) };
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        if self.normal[axis] > 0 { Flat { u, v } } else { Flat { u: v, v: u } }
    }

    /// On which side a corner lies: `Greater` where the normal points.
    pub fn side(&self, p: Whole) -> Ordering {
        let d = [0, 1, 2].map(|k| (p[k] - self.corner[k]) as f64 * self.near[k]);
        let sum = d[0] + d[1] + d[2];
        if sum.abs() > 1e-15 * (d[0].abs() + d[1].abs() + d[2].abs()) {
            return if sum > 0.0 { Ordering::Greater } else { Ordering::Less };
        }
        self.height(p).sign()
    }

    fn height(&self, p: Whole) -> Int {
        let parts = [0, 1, 2].map(|k| Int::from(self.normal[k]).times(&Int::from(i128::from(p[k] - self.corner[k]))));
        parts[0].plus(&parts[1]).plus(&parts[2])
    }

    /// Whether the normals look to the same half of space (`Greater`), are square, or look apart.
    pub fn facing(&self, other: &Plane) -> Ordering {
        let d = [0, 1, 2].map(|k| self.near[k] * other.near[k]);
        let sum = d[0] + d[1] + d[2];
        if sum.abs() > 1e-15 * (d[0].abs() + d[1].abs() + d[2].abs()) {
            return if sum > 0.0 { Ordering::Greater } else { Ordering::Less };
        }
        let parts = [0, 1, 2].map(|k| Int::from(self.normal[k]).times(&Int::from(other.normal[k])));
        parts[0].plus(&parts[1]).plus(&parts[2]).sign()
    }

    /// The largest part of the direction in which two planes cross: its axis, and whether it is above or below 0. `None`
    /// for planes that run beside each other. The direction is the product of this normal and the other one.
    pub fn crossing(&self, other: &Plane) -> Option<(usize, Ordering)> {
        let (a, b) = (&self.near, &other.near);
        let mut best: Option<(f64, usize, Ordering)> = None;
        for k in 0..3 {
            let (i, j) = ((k + 1) % 3, (k + 2) % 3);
            let (left, right) = (a[i] * b[j], a[j] * b[i]);
            let part = left - right;
            if part.abs() > 1e-15 * (left.abs() + right.abs()) && best.is_none_or(|(most, ..)| part.abs() > most) {
                best = Some((part.abs(), k, if part > 0.0 { Ordering::Greater } else { Ordering::Less }));
            }
        }
        if let Some((_, axis, sign)) = best {
            return Some((axis, sign));
        }
        (0..3).find_map(|k| {
            let (i, j) = ((k + 1) % 3, (k + 2) % 3);
            let part = |i: usize, j: usize| Int::from(self.normal[i]).times(&Int::from(other.normal[j]));
            let sign = part(i, j).minus(&part(j, i)).sign();
            sign.is_ne().then_some((k, sign))
        })
    }
}

/// All points of an arrangement. Each place is there once.
pub struct Places {
    pub grid: Grid,
    exact: Vec<Exact>,
    /// The places in steps, rounded; exact for a corner.
    pub near: Vec<[f64; 3]>,
    /// The numbers of the points in a cell. Only asked, never walked through, so their order counts for nothing.
    cells: HashMap<[i64; 3], Vec<u32>>,
}

impl Places {
    pub fn new(grid: Grid) -> Places {
        Places { grid, exact: Vec::new(), near: Vec::new(), cells: HashMap::new() }
    }

    /// The number of a corner.
    pub fn corner(&mut self, whole: Whole) -> u32 {
        self.number(Exact::Whole(whole), whole.map(|x| x as f64))
    }

    /// The corner with this number, if it is one.
    pub fn whole(&self, number: u32) -> Option<Whole> {
        match &self.exact[number as usize] {
            Exact::Whole(whole) => Some(*whole),
            Exact::Ratio(_) => None,
        }
    }

    /// The place in millimetres, rounded.
    pub fn place(&self, number: u32) -> Vec3 {
        self.grid.place(self.near[number as usize])
    }

    /// Where the line through two corners meets a plane. `None` when it runs beside it.
    pub fn on_plane(&mut self, a: Whole, b: Whole, plane: &Plane) -> Option<u32> {
        // a + (b - a) t with t = -height(a) / (height(b) - height(a))
        let (from, to) = (plane.height(a), plane.height(b));
        let below = to.minus(&from);
        if below.is_zero() {
            return None;
        }
        let part = from.negated();
        let above = [0, 1, 2]
            .map(|k| Int::from(i128::from(a[k])).times(&below).plus(&Int::from(i128::from(b[k] - a[k])).times(&part)));
        Some(self.ratio(above, below))
    }

    /// Where two lines in one plane cross that is looked at in this way. The lines go through two corners each.
    pub fn on_line(&mut self, [a, b]: [Whole; 2], [c, d]: [Whole; 2], flat: Flat) -> Option<u32> {
        let plane = Plane::along(c, d, 3 - flat.u - flat.v)?;
        self.on_plane(a, b, &plane)
    }

    /// Where three planes meet. `None` when they have no single point in common.
    pub fn on_planes(&mut self, planes: [&Plane; 3]) -> Option<u32> {
        let rows = planes.map(|plane| plane.normal.map(Int::from));
        let below = determinant([0, 1, 2].map(|i| [&rows[i][0], &rows[i][1], &rows[i][2]]));
        if below.is_zero() {
            return None;
        }
        let above = [0, 1, 2].map(|k| {
            determinant([0, 1, 2].map(|i| [0, 1, 2].map(|j| if j == k { &planes[i].at } else { &rows[i][j] })))
        });
        Some(self.ratio(above, below))
    }

    fn ratio(&mut self, above: [Int; 3], below: Int) -> u32 {
        let turned = below.sign().is_lt();
        let [x, y, z, w] = [above[0], above[1], above[2], below].map(|part| if turned { part.negated() } else { part });
        let (low, low_power) = w.split();
        let near = [x, y, z].map(|part| {
            let (high, power) = part.split();
            high / low * 2f64.powi(power - low_power)
        });
        self.number(Exact::Ratio(Box::new([x, y, z, w])), near)
    }

    /// The number of a place, a new one if it was not there.
    fn number(&mut self, exact: Exact, near: [f64; 3]) -> u32 {
        // The cells in which the same place can have been put
        let range = near.map(|x| [((x - 2.0 * BESIDE) / CELL).floor(), ((x + 2.0 * BESIDE) / CELL).floor()]);
        for i in 0..8 {
            let pick = [i & 1, i >> 1 & 1, i >> 2];
            if (0..3).any(|k| pick[k] == 1 && range[k][0] == range[k][1]) {
                continue;
            }
            let cell = [0, 1, 2].map(|k| range[k][pick[k]] as i64);
            for &number in self.cells.get(&cell).into_iter().flatten() {
                if same(&self.exact[number as usize], &self.near[number as usize], &exact, &near) {
                    return number;
                }
            }
        }
        let number = self.exact.len() as u32;
        self.exact.push(exact);
        self.near.push(near);
        self.cells.entry(near.map(|x| (x / CELL).floor() as i64)).or_default().push(number);
        number
    }

    /// Which of two points comes first along an axis.
    pub fn order(&self, a: u32, b: u32, axis: usize) -> Ordering {
        if a == b {
            return Ordering::Equal;
        }
        let (p, q) = (self.near[a as usize][axis], self.near[b as usize][axis]);
        if (p - q).abs() > 2.0 * BESIDE {
            return p.total_cmp(&q);
        }
        let ([p, over_p], [q, over_q]) = (self.part(a, axis), self.part(b, axis));
        p.times(&over_q).minus(&q.times(&over_p)).sign()
    }

    /// Do three points of a plane turn counter-clockwise (`Greater`), clockwise, or do they lie on a line?
    pub fn turn(&self, flat: Flat, [a, b, c]: [u32; 3]) -> Ordering {
        let at = |i: u32| (self.near[i as usize][flat.u], self.near[i as usize][flat.v]);
        let (p, q, r) = (at(a), at(b), at(c));
        let (x, y) = ((q.0 - p.0, q.1 - p.1), (r.0 - p.0, r.1 - p.1));
        let (left, right) = (x.0 * y.1, x.1 * y.0);
        let sum = left - right;
        let sizes = x.0.abs() + x.1.abs() + y.0.abs() + y.1.abs();
        if sum.abs() > 2.0 * BESIDE * (sizes + 1.0) + 1e-15 * (left.abs() + right.abs()) {
            return if sum > 0.0 { Ordering::Greater } else { Ordering::Less };
        }
        if a == b || b == c || c == a {
            return Ordering::Equal;
        }
        if let [Exact::Whole(p), Exact::Whole(q), Exact::Whole(r)] = [a, b, c].map(|i| &self.exact[i as usize]) {
            let way = |to: &Whole, axis: usize| i128::from(to[axis] - p[axis]);
            return (way(q, flat.u) * way(r, flat.v)).cmp(&(way(q, flat.v) * way(r, flat.u)));
        }
        let rows = [a, b, c].map(|i| {
            let [u, w] = self.part(i, flat.u);
            [u, self.part(i, flat.v)[0], w]
        });
        determinant([0, 1, 2].map(|i| [&rows[i][0], &rows[i][1], &rows[i][2]])).sign()
    }

    /// A coordinate, above and below the fraction bar.
    fn part(&self, number: u32, axis: usize) -> [Int; 2] {
        match &self.exact[number as usize] {
            Exact::Whole(whole) => [Int::from(i128::from(whole[axis])), Int::from(1)],
            Exact::Ratio(parts) => [parts[axis], parts[3]],
        }
    }
}

fn same(a: &Exact, near_a: &[f64; 3], b: &Exact, near_b: &[f64; 3]) -> bool {
    if (0..3).any(|k| (near_a[k] - near_b[k]).abs() > 2.0 * BESIDE) {
        return false;
    }
    match (a, b) {
        (Exact::Whole(a), Exact::Whole(b)) => a == b,
        (Exact::Whole(whole), Exact::Ratio(parts)) | (Exact::Ratio(parts), Exact::Whole(whole)) => {
            (0..3).all(|k| Int::from(i128::from(whole[k])).times(&parts[3]).minus(&parts[k]).is_zero())
        }
        (Exact::Ratio(a), Exact::Ratio(b)) => (0..3).all(|k| a[k].times(&b[3]).minus(&b[k].times(&a[3])).is_zero()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> Grid {
        Grid::around([Vec3::new(-1.0, -1.0, -1.0), Vec3::new(1.0, 1.0, 1.0)].into_iter())
    }

    #[test]
    fn numbers_of_a_file_stay_exact_on_the_grid() {
        let points = [Vec3::new(0.1f32.into(), 1.0, -7.25), Vec3::new(100.3f32.into(), 33.3f32.into(), 0.0)];
        let grid = Grid::around(points.into_iter());
        for p in points {
            assert_eq!(grid.place(grid.whole(p).map(|x| x as f64)), p);
        }
    }

    #[test]
    fn one_point_made_in_three_ways_has_one_number() {
        let mut places = Places::new(grid());
        // The planes x = 1, y = 2 and x + y + z = 6 times three meet in (1, 2, 3)
        let x = Plane::through([[1, 0, 0], [1, 7, 0], [1, 0, 7]]).unwrap();
        let y = Plane::through([[0, 2, 0], [0, 2, 9], [7, 2, 0]]).unwrap();
        let slanted = Plane::through([[6, 0, 0], [0, 6, 0], [0, 0, 6]]).unwrap();
        let first = places.on_planes([&x, &y, &slanted]).unwrap();
        assert_eq!(first, places.on_plane([1, 2, -40], [1, 2, 50], &slanted).unwrap());
        assert_eq!(first, places.corner([1, 2, 3]));
        assert_eq!(places.near[first as usize], [1.0, 2.0, 3.0]);
        assert_ne!(first, places.on_plane([1, 2, -40], [1, 3, 50], &slanted).unwrap());
        assert_eq!(places.on_planes([&x, &x, &y]), None);
        assert_eq!(places.on_plane([0, 6, 0], [6, 0, 0], &slanted), None);
    }

    #[test]
    fn a_point_on_a_line_is_on_it_exactly() {
        let mut places = Places::new(grid());
        let far = 1i64 << 45;
        let ends = [[-far, 3, 0], [far - 1, far / 3, 5]];
        let plane = Plane::through([[7, 0, 0], [7, 1, 0], [11, 0, 1]]).unwrap();
        let [a, b] = ends.map(|end| places.corner(end));
        let on = places.on_plane(ends[0], ends[1], &plane).unwrap();
        let flat = Flat { u: 0, v: 1 };
        assert_eq!(places.turn(flat, [a, b, on]), Ordering::Equal);
        let [x, y, _] = places.near[on as usize].map(|x| x.round() as i64);
        let above = places.corner([x, y + 1, 0]);
        assert_eq!(places.turn(flat, [a, b, above]), Ordering::Greater);
        assert_eq!(places.turn(flat, [b, a, above]), Ordering::Less);
        assert_eq!(places.order(a, on, 0), Ordering::Less);
    }

    #[test]
    fn the_side_of_a_plane_and_how_two_planes_lie() {
        let level = Plane::through([[0, 0, 5], [9, 0, 5], [0, 9, 5]]).unwrap();
        assert_eq!(level.side([3, 3, 6]), Ordering::Greater);
        assert_eq!(level.side([1 << 45, -(1 << 45), 5]), Ordering::Equal);
        let upright = Plane::through([[0, 0, 0], [0, 9, 0], [0, 0, 9]]).unwrap();
        // z x x = y
        assert_eq!(level.crossing(&upright), Some((1, Ordering::Greater)));
        assert_eq!(level.crossing(&level), None);
        assert_eq!(level.facing(&upright), Ordering::Equal);
        assert!(Plane::through([[0, 0, 0], [1, 1, 1], [2, 2, 2]]).is_none());
        let flat = Plane::through([[0, 0, 5], [0, 9, 5], [9, 0, 5]]).unwrap().flat();
        assert_eq!((flat.u, flat.v), (1, 0));
    }
}
