// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cylinders, cones, balls and rings, and the ones that lie nearest to points.

use geom::{Frame, Surface};
use num::{Vec3, solve};

/// The kinds of round surfaces, the simplest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Cylinder,
    Cone,
    Ball,
    Ring,
}

/// A round surface. Every kind has a place and an axis; that of a ball does not count.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    pub kind: Kind,
    /// On the axis; of a ball and a ring the middle.
    pub at: Vec3,
    /// With length 1.
    pub axis: Vec3,
    /// The radius; of a cone the one at `at`, of a ring the one of its middle line.
    pub radius: f64,
    /// Of a cone the angle between wall and axis, of a ring the radius of the tube.
    pub second: f64,
}

/// So many numbers say which round surface it is: the place, two turns of the axis, two sizes.
const COUNT: usize = 7;

impl Round {
    /// Where a point is, seen from the axis: outwards, the distance from the axis, the height along it.
    pub fn local(&self, p: Vec3) -> (Vec3, f64, f64) {
        let d = p - self.at;
        let height = d.dot(self.axis);
        let out = d - self.axis * height;
        let far = out.length();
        let out = if far > 0.0 { out / far } else { any_across(self.axis) };
        (out, far, height)
    }

    /// How far a point lies outside of the surface, and the way out there.
    pub fn beside(&self, p: Vec3) -> (f64, Vec3) {
        let (out, far, height) = self.local(p);
        match self.kind {
            Kind::Cylinder => (far - self.radius, out),
            Kind::Cone => {
                let (sin, cos) = self.second.sin_cos();
                ((far - self.radius) * cos - height * sin, out * cos - self.axis * sin)
            }
            Kind::Ball => {
                let d = p - self.at;
                (d.length() - self.radius, d.unit().unwrap_or(Vec3::Z))
            }
            Kind::Ring => {
                let d = out * (far - self.radius) + self.axis * height;
                (d.length() - self.second, d.unit().unwrap_or(out))
            }
        }
    }

    /// How the distance of a point changes with the numbers of the surface; `turns` are two directions square to the axis.
    fn row(&self, p: Vec3, turns: [Vec3; 2]) -> [f64; COUNT] {
        let (_, normal) = self.beside(p);
        let (out, far, height) = self.local(p);
        let along = normal.dot(self.axis);
        // Of a cylinder and a cone the place moves only square to the axis
        let place = match self.kind {
            Kind::Cylinder | Kind::Cone => self.axis * along - normal,
            Kind::Ball | Kind::Ring => -normal,
        };
        let lever = if self.kind == Kind::Ball { 0.0 } else { along * far - normal.dot(out) * height };
        let (one, two) = match self.kind {
            Kind::Cylinder | Kind::Ball => (-1.0, 0.0),
            Kind::Cone => {
                let (sin, cos) = self.second.sin_cos();
                (-cos, -(far - self.radius) * sin - height * cos)
            }
            Kind::Ring => (-normal.dot(out), -1.0),
        };
        [place.x, place.y, place.z, lever * out.dot(turns[0]), lever * out.dot(turns[1]), one, two]
    }

    /// The square of the distance of a point from the tip of a cone, along the axis as the wall sees it.
    fn at_tip(&self, p: Vec3) -> f64 {
        let (_, far, height) = self.local(p);
        let (sin, cos) = self.second.sin_cos();
        far * far + (self.radius * cos + height * sin).powi(2)
    }

    /// The parts of this distance, and how they change with the numbers of the cone.
    fn tip_rows(&self, p: Vec3, turns: [Vec3; 2]) -> [([f64; COUNT], f64); 3] {
        let d = p - self.at;
        let height = d.dot(self.axis);
        let (sin, cos) = self.second.sin_cos();
        let [x, y] = turns;
        [
            ([-x.x, -x.y, -x.z, -height, 0.0, 0.0, 0.0], d.dot(x)),
            ([-y.x, -y.y, -y.z, 0.0, -height, 0.0, 0.0], d.dot(y)),
            ([0.0, 0.0, 0.0, 0.0, 0.0, -cos, self.radius * sin - height * cos], -self.radius * cos - height * sin),
        ]
    }

    /// The surface of this kind with the smallest sum of squares of the distances from the points, looked for from here on
    /// (Levenberg and Marquardt). `None` when the numbers lead nowhere.
    pub fn near(&self, points: &[Vec3]) -> Option<Round> {
        let mut best = *self;
        if self.kind != Kind::Ball && self.kind != Kind::Ring {
            // Turns around a place in the middle of the points do not move them far
            let middle = points.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / points.len().max(1) as f64;
            best = best.moved_along((middle - best.at).dot(best.axis));
        }
        let size = points.iter().map(|p| (*p - best.at).length()).fold(1e-9, f64::max);
        // Beside the tip of a cone the distance has a kink: such a point counts by its place square to the axis, too
        let is_tip = |p: &Vec3| self.kind == Kind::Cone && self.local(*p).1 < 1e-2 * size;
        let points: Vec<(Vec3, bool)> = points.iter().map(|p| (*p, is_tip(p))).collect();
        let sum = |round: &Round| {
            points.iter().map(|(p, tip)| if *tip { round.at_tip(*p) } else { round.beside(*p).0.powi(2) }).sum::<f64>()
        };
        let (mut least, mut damping) = (sum(&best), 1e-6);
        for _ in 0..40 {
            let x = any_across(best.axis);
            let turns = [x, best.axis.cross(x)];
            let mut matrix = [[0.0; COUNT]; COUNT];
            let mut right = [0.0; COUNT];
            let mut add = |mut row: [f64; COUNT], above: f64| {
                // Angles count as lengths at the far end
                row[3] /= size;
                row[4] /= size;
                if best.kind == Kind::Cone {
                    row[6] /= size;
                }
                for i in 0..COUNT {
                    right[i] -= row[i] * above;
                    for j in 0..COUNT {
                        matrix[i][j] += row[i] * row[j];
                    }
                }
            };
            for &(p, tip) in &points {
                if tip {
                    best.tip_rows(p, turns).into_iter().for_each(|(row, above)| add(row, above));
                } else {
                    add(best.row(p, turns), best.beside(p).0);
                }
            }
            let mut found = None;
            while damping < 1e6 {
                let mut damped = matrix;
                for (i, row) in damped.iter_mut().enumerate() {
                    row[i] += damping * row[i] + 1e-12 * points.len() as f64;
                }
                if let Some(step) = solve(damped, right) {
                    let next = best.stepped(step, turns, size);
                    let now = sum(&next);
                    if now.is_finite() && now <= least && next.is_sound() {
                        found = Some((next, now, step.iter().fold(0.0, |far: f64, x| far.max(x.abs()))));
                        break;
                    }
                }
                damping *= 10.0;
            }
            let Some((next, now, step)) = found else { break };
            (best, least, damping) = (next, now, (damping * 0.1).max(1e-14));
            if step <= 1e-14 * size {
                break;
            }
        }
        best.is_sound().then_some(best)
    }

    fn stepped(&self, step: [f64; COUNT], turns: [Vec3; 2], size: f64) -> Round {
        let tilt = (turns[0] * step[3] + turns[1] * step[4]) / size;
        let mut place = Vec3::new(step[0], step[1], step[2]);
        if matches!(self.kind, Kind::Cylinder | Kind::Cone) {
            // The equations say nothing about the way along the axis
            place = place - self.axis * place.dot(self.axis);
        }
        Round {
            at: self.at + place,
            axis: (self.axis + tilt).unit().unwrap_or(self.axis),
            radius: self.radius + step[5],
            second: self.second + if self.kind == Kind::Cone { step[6] / size } else { step[6] },
            ..*self
        }
    }

    /// Whether there is such a surface.
    pub fn is_sound(&self) -> bool {
        let finite = self.at.is_finite() && self.axis.is_finite() && self.radius.is_finite() && self.second.is_finite();
        finite
            && match self.kind {
                Kind::Cylinder | Kind::Ball => self.radius > 0.0,
                Kind::Cone => self.radius >= 0.0 && self.second.abs() > 1e-4 && self.second.abs() < 1.565,
                Kind::Ring => self.radius > 0.0 && self.second > 0.0,
            }
    }

    /// The same cylinder or cone from another place on its axis. A cone keeps a radius from 0 on.
    pub fn moved_along(&self, by: f64) -> Round {
        match self.kind {
            Kind::Cylinder => Round { at: self.at + self.axis * by, ..*self },
            Kind::Cone => {
                let radius = self.radius + by * self.second.tan();
                let by = if radius < 0.0 { -self.radius / self.second.tan() } else { by };
                Round { at: self.at + self.axis * by, radius: radius.max(0.0), ..*self }
            }
            _ => *self,
        }
    }

    /// The surface with this place and these sizes.
    pub fn surface(&self) -> Option<Surface> {
        let frame = Frame::around(self.at, self.axis)?;
        let radius = self.radius;
        Some(match self.kind {
            Kind::Cylinder => Surface::Cylinder { frame, radius },
            Kind::Cone => Surface::Cone { frame, radius, half_angle: self.second },
            Kind::Ball => Surface::Sphere { frame, radius },
            Kind::Ring => Surface::Torus { frame, major: radius, minor: self.second },
        })
    }
}

/// A direction square to another one, always the same.
pub fn any_across(way: Vec3) -> Vec3 {
    let other = if way.x.abs() < 0.8 { Vec3::X } else { Vec3::Y };
    (other - way * way.dot(other)).unit().unwrap_or(Vec3::Z)
}

/// The circle nearest to points of a plane after Kåsa: its middle and radius. `None` for points on a line.
pub fn circle(points: &[[f64; 2]]) -> Option<([f64; 2], f64)> {
    let count = points.len() as f64;
    let [x, y] = points.iter().fold([0.0; 2], |sum, p| [sum[0] + p[0] / count, sum[1] + p[1] / count]);
    let (mut m, mut right) = ([[0.0; 3]; 3], [0.0; 3]);
    for p in points {
        let (a, b) = (p[0] - x, p[1] - y);
        let row = [a, b, 1.0];
        for i in 0..3 {
            right[i] += row[i] * (a * a + b * b);
            for j in 0..3 {
                m[i][j] += row[i] * row[j];
            }
        }
    }
    // Points on a line leave nothing of the second equation
    let spread = m[0][0] + m[1][1];
    if m[0][0] * m[1][1] - m[0][1] * m[0][1] <= 1e-12 * spread * spread {
        return None;
    }
    let [a, b, c] = solve(m, right)?;
    let (a, b) = (a / 2.0, b / 2.0);
    let square = c + a * a + b * b;
    (square > 0.0).then(|| ([a + x, b + y], square.sqrt()))
}

/// The ball nearest to points in the same way.
pub fn ball(points: &[Vec3]) -> Option<Round> {
    let middle = points.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / points.len().max(1) as f64;
    let (mut m, mut right) = ([[0.0; 4]; 4], [0.0; 4]);
    let size = points.iter().map(|p| (*p - middle).length()).fold(0.0, f64::max);
    if size <= 0.0 {
        return None;
    }
    for p in points {
        let d = (*p - middle) / size;
        let row = [d.x, d.y, d.z, 1.0];
        for i in 0..4 {
            right[i] += row[i] * d.dot(d);
            for j in 0..4 {
                m[i][j] += row[i] * row[j];
            }
        }
    }
    let [a, b, c, d] = solve(m, right)?;
    let at = Vec3::new(a, b, c) / 2.0;
    let square = d + at.dot(at);
    let round = Round {
        kind: Kind::Ball,
        at: middle + at * size,
        axis: Vec3::Z,
        radius: square.max(0.0).sqrt() * size,
        second: 0.0,
    };
    (round.is_sound() && round.radius < 1e4 * size).then_some(round)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Points all over a piece of a surface.
    fn on(round: &Round, angles: f64) -> Vec<Vec3> {
        let surface = round.surface().unwrap();
        let place = |i: i32, j: i32| surface.point(f64::from(i) * angles / 9.0, f64::from(j) * 0.13 - 0.4);
        (0..10).flat_map(|i| (0..6).map(move |j| (i, j))).map(|(i, j)| place(i, j)).collect()
    }

    #[test]
    fn each_kind_is_found_again() {
        let axis = Vec3::new(1.0, 2.0, 3.0).unit().unwrap();
        for (kind, second) in
            [(Kind::Cylinder, 0.0), (Kind::Cone, 0.4), (Kind::Cone, -0.9), (Kind::Ball, 0.0), (Kind::Ring, 2.0)]
        {
            let round = Round { kind, at: Vec3::new(30.0, -20.0, 10.0), axis, radius: 5.0, second };
            let points = on(&round, 2.0);
            let tilt = if kind == Kind::Ball { Vec3::ZERO } else { Vec3::new(0.05, 0.03, -0.04) };
            let start = Round {
                at: round.at + Vec3::new(0.2, 0.3, -0.1),
                axis: (axis + tilt).unit().unwrap(),
                radius: 5.6,
                second: if second == 0.0 { 0.0 } else { second * 1.1 },
                kind,
            };
            let found = start.near(&points).unwrap();
            let far = points.iter().map(|p| found.beside(*p).0.abs()).fold(0.0, f64::max);
            assert!(far < 1e-9, "{kind:?} {far} {found:?}");
            let other = found.surface().unwrap();
            let beyond = round.surface().unwrap().point(3.0, 0.5);
            assert!(other.nearest(beyond).distance.abs() < 1e-7, "{kind:?}");
        }
    }

    #[test]
    fn circles_and_balls_through_points() {
        let points = [0.1, 0.5, 0.9, 1.3].map(|t: f64| [3.0 + 2.0 * t.cos(), 4.0 + 2.0 * t.sin()]);
        let (at, radius) = circle(&points).unwrap();
        assert!((at[0] - 3.0).abs() + (at[1] - 4.0).abs() + (radius - 2.0).abs() < 1e-9);
        assert!(circle(&[[0.0, 0.0], [1.0, 1.0], [2.0, 2.0]]).is_none());
        let round = Round { kind: Kind::Ball, at: Vec3::new(1.0, 2.0, 3.0), axis: Vec3::Z, radius: 7.0, second: 0.0 };
        assert!((ball(&on(&round, 1.0)).unwrap().radius - 7.0).abs() < 1e-9);
        assert!(ball(&[Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::new(1.0, 1.0, 0.0)]).is_none());
    }

    #[test]
    fn a_piece_of_a_cone_is_enough() {
        // An arc of 40 degrees, 1 mm high
        let axis = Vec3::new(1.0, 2.0, 3.0).unit().unwrap();
        let round = Round { kind: Kind::Cone, at: Vec3::new(1.0, 2.0, 0.0), axis, radius: 12.0, second: 0.7 };
        let surface = round.surface().unwrap();
        let points: Vec<Vec3> =
            (0..90).map(|i| surface.point(f64::from(i / 2) * 0.7 / 44.0, f64::from(i % 2))).collect();
        for off in [1e-6, 1e-4, 1e-2] {
            let tilted = (axis + Vec3::new(-2.0, 1.0, 1.0) * off).unit().unwrap();
            let start = Round { at: round.at + Vec3::X * off, axis: tilted, radius: 11.5, second: 0.72, ..round };
            let found = start.near(&points).unwrap();
            assert!((found.second - 0.7).abs() < 1e-9 && found.axis.cross(axis).length() < 1e-9, "{off} {found:?}");
        }
    }
}
