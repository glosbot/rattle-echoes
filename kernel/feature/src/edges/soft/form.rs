// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The formula of a soft corner of three roundings.
//!
//! Its parameters lie in a regular hexagon with sides of length 1, whose sides are in turn an arc across a rounding and
//! a line on a face. `d_i` is the distance from side `i` and h = √3/2 the distance of the sides from the middle. Beside
//! side `i` the place along it is s = d_(i-1) / (d_(i-1) + d_(i+1)), from 0 to 1, because side `i-1` begins it.
//!
//! Each side has a ribbon that leaves it along its neighbour, with k = 1/h:
//!
//! - an arc P(s) across a rounding: R = P + d (g(s) e + k s (1-s) (1-2s) P'(s)), where e is the direction of the edge
//!   towards the corner and g goes from one end to the other as smoothly as 3s² - 2s³;
//! - a line C(s) on a face: R = C + d T(s) + d² Q(s), all of it in the face.
//!
//! T, Q and the ends of g are such that two ribbons beside each other agree at their common corner up to the second
//! derivatives: T = k P', T' = k C' and Q = k²/2 P'' of the arc that ends there. Then
//!
//!   S = Σ w_i R_i + Π (d_i / h)² q,   w_i = Π_(j≠i) d_j⁴ / Σ_l Π_(j≠l) d_j⁴
//!
//! goes through all six lines and has the tangent planes of the roundings and faces along them, because everything but
//! the ribbon of a side vanishes there at least like d². The polynomial q of degree 4 makes the patch fair: among all of
//! them it is the one with the least ∫ S_xx² + 2 S_xy² + S_yy² over the hexagon, taken as a sum of second differences.
//!
//! Known as Gregory's patch (weights with squares of distances) with side-vertex ribbons after Charrot and Gregory, A
//! pentagonal surface patch for computer aided geometric design (1984), and as a setback vertex blend after Várady and
//! Rockwood (1997). The fair term and the powers are chosen.

use super::line::Line;
use num::{Vec2, Vec3, solve};

/// The distance of the sides from the middle.
pub(super) const HALF: f64 = 0.866_025_403_784_438_6;
/// How many polynomials up to the degree 4 there are.
const COUNT: usize = 15;
/// The grid for the integral divides the sides of the hexagon into so many steps.
const STEPS: i32 = 40;

/// How a patch leaves one of its sides.
#[derive(Debug)]
enum Ribbon {
    Round { line: Line, along: Vec3, speeds: [f64; 2] },
    Flat { line: Line, ways: [Vec3; 2], twists: [Vec3; 2], bends: [Vec3; 2] },
}

fn soft(s: f64) -> f64 {
    s * s * (3.0 - 2.0 * s)
}

impl Ribbon {
    fn line(&self) -> &Line {
        match self {
            Ribbon::Round { line, .. } | Ribbon::Flat { line, .. } => line,
        }
    }

    fn at(&self, s: f64, d: f64) -> Vec3 {
        match self {
            Ribbon::Round { line, along, speeds } => {
                let speed = speeds[0] + (speeds[1] - speeds[0]) * soft(s);
                let turn = s * (1.0 - s) * (1.0 - 2.0 * s) / HALF;
                line.point(s) + (*along * speed + line.derivative(s, 1) * turn) * d
            }
            Ribbon::Flat { line, ways, twists, bends } => {
                let share = soft(s);
                let mix = |ends: &[Vec3; 2]| ends[0] * (1.0 - share) + ends[1] * share;
                let twist = twists[0] * (s * (1.0 - s) * (1.0 - s)) - twists[1] * (s * s * (1.0 - s));
                line.point(s) + (mix(ways) + twist) * d + mix(bends) * (d * d)
            }
        }
    }
}

/// The formula with its numbers.
#[derive(Debug)]
pub(super) struct Form {
    ribbons: Vec<Ribbon>,
    fair: [Vec3; COUNT],
}

/// The corners of the hexagon, from (1, 0) to the left.
pub(super) fn corner(k: usize) -> Vec2 {
    [(1.0, 0.0), (0.5, HALF), (-0.5, HALF), (-1.0, 0.0), (-0.5, -HALF), (0.5, -HALF)].map(|(x, y)| Vec2::new(x, y))
        [k % 6]
}

fn distances(q: Vec2) -> [f64; 6] {
    [0, 1, 2, 3, 4, 5].map(|k| {
        let middle = (corner(k) + corner(k + 1)) * (0.5 / HALF);
        HALF - middle.dot(q)
    })
}

/// The polynomials of the fair term.
fn powers(q: Vec2) -> [f64; COUNT] {
    let vanish = distances(q).iter().map(|d| (d / HALF) * (d / HALF)).product::<f64>();
    let mut all = [0.0; COUNT];
    let mut k = 0;
    for a in 0..=4 {
        for b in 0..=4 - a {
            all[k] = vanish * q.x.powi(a) * q.y.powi(b);
            k += 1;
        }
    }
    all
}

impl Form {
    /// Side `2k` is the arc across the rounding `k`, which the patch leaves in the direction `along[k]`, and side
    /// `2k + 1` the line on the face behind it. `None` if the numbers give no fair patch.
    pub fn new(arcs: [Line; 3], lines: [Line; 3], along: [Vec3; 3]) -> Option<Form> {
        let mut ribbons = Vec::new();
        for k in 0..3 {
            let (before, next) = (&lines[(k + 2) % 3], &arcs[(k + 1) % 3]);
            let speeds = [before.derivative(1.0, 1).length() / HALF, lines[k].derivative(0.0, 1).length() / HALF];
            let own = &arcs[k];
            ribbons.push(Ribbon::Round { line: own.clone(), along: along[k], speeds });
            ribbons.push(Ribbon::Flat {
                line: lines[k].clone(),
                ways: [own.derivative(1.0, 1) * (-1.0 / HALF), next.derivative(0.0, 1) * (1.0 / HALF)],
                twists: [0.0, 1.0].map(|s| lines[k].derivative(s, 1) * (1.0 / HALF)),
                bends: [own.derivative(1.0, 2), next.derivative(0.0, 2)].map(|bend| bend * (0.5 / HALF / HALF)),
            });
        }
        let mut form = Form { ribbons, fair: [Vec3::ZERO; COUNT] };
        form.fair = form.fairest()?;
        Some(form)
    }

    pub fn line(&self, side: usize) -> &Line {
        self.ribbons[side].line()
    }

    pub fn at(&self, q: Vec2) -> Vec3 {
        powers(q).iter().zip(&self.fair).fold(self.plain(q), |sum, (power, share)| sum + *share * *power)
    }

    /// Without the fair term.
    fn plain(&self, q: Vec2) -> Vec3 {
        let all = distances(q);
        let mut weights = [1.0; 6];
        for (k, weight) in weights.iter_mut().enumerate() {
            for (other, d) in all.iter().enumerate() {
                if other != k {
                    *weight *= d.powi(4);
                }
            }
        }
        let sum: f64 = weights.iter().sum();
        if sum < 1e-60 {
            // A corner of the hexagon, where two distances are 0
            let near = (0..6).min_by(|a, b| (corner(*a) - q).length().total_cmp(&(corner(*b) - q).length()));
            return self.line(near.unwrap_or(0)).point(0.0);
        }
        let mut place = Vec3::ZERO;
        for (k, ribbon) in self.ribbons.iter().enumerate() {
            let (before, behind) = (all[(k + 5) % 6], all[(k + 1) % 6]);
            place = place + ribbon.at(before / (before + behind), all[k]) * (weights[k] / sum);
        }
        place
    }

    /// The numbers of the fair term, from second differences in the three directions of a grid of triangles that has all
    /// symmetries of the hexagon. With their sizes a, b and c, S_xx² + 2 S_xy² + S_yy² is
    /// 4/3 (a² + b² + c²) - 2/9 (a + b + c)².
    fn fairest(&self) -> Option<[Vec3; COUNT]> {
        let width = 2 * STEPS + 1;
        let at = |i: i32, j: i32| ((j + STEPS) * width + i + STEPS) as usize;
        let mut known = Vec::new();
        for j in -STEPS..=STEPS {
            for i in -STEPS..=STEPS {
                let place =
                    Vec2::new(f64::from(i) + f64::from(j) / 2.0, f64::from(j) * HALF) * (1.0 / f64::from(STEPS));
                let inside = (i + j).abs() <= STEPS;
                known.push(if inside { (powers(place), self.plain(place)) } else { ([0.0; COUNT], Vec3::ZERO) });
            }
        }
        let mut matrix = [[0.0; COUNT]; COUNT];
        let mut right = [[0.0; COUNT]; 3];
        let mut add = |own: &[f64; COUNT], there: Vec3, counts: f64| {
            for a in 0..COUNT {
                for b in 0..COUNT {
                    matrix[a][b] += counts * own[a] * own[b];
                }
                for (right, there) in right.iter_mut().zip([there.x, there.y, there.z]) {
                    right[a] -= counts * own[a] * there;
                }
            }
        };
        for j in 1 - STEPS..STEPS {
            for i in (1 - STEPS..STEPS).filter(|i| (i + j).abs() < STEPS) {
                let middle = &known[at(i, j)];
                let mut whole = ([0.0; COUNT], Vec3::ZERO);
                for (x, y) in [(1, 0), (0, 1), (-1, 1)] {
                    let (one, other) = (&known[at(i + x, j + y)], &known[at(i - x, j - y)]);
                    let mut own = [0.0; COUNT];
                    for a in 0..COUNT {
                        own[a] = one.0[a] + other.0[a] - 2.0 * middle.0[a];
                        whole.0[a] += own[a];
                    }
                    let there = one.1 + other.1 - middle.1 * 2.0;
                    whole.1 = whole.1 + there;
                    add(&own, there, 4.0 / 3.0);
                }
                add(&whole.0, whole.1, -2.0 / 9.0);
            }
        }
        let [x, y, z] = right.map(|right| solve(matrix, right));
        let (x, y, z) = (x?, y?, z?);
        let mut fair = [Vec3::ZERO; COUNT];
        for k in 0..COUNT {
            fair[k] = Vec3::new(x[k], y[k], z[k]);
        }
        Some(fair)
    }
}
