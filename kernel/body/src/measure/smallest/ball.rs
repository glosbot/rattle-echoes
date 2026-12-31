// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The smallest ball around bodies.

use super::cloud::Cloud;
use super::support::Reach;
use num::{Result, Vec3, solve};

/// At most so many rounds of adding exact places.
const ROUNDS: usize = 60;

/// A ball around bodies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ball {
    /// Its middle.
    pub centre: Vec3,
    /// In mm. It holds the exact bodies.
    pub radius: f64,
    /// No ball around the bodies has a smaller radius: that of the smallest ball around some of their places. The
    /// two differ by less than 1e-6 mm.
    pub least: f64,
}

#[derive(Clone, Copy)]
struct Round {
    centre: Vec3,
    radius: f64,
}

impl Round {
    fn holds(&self, p: Vec3, slack: f64) -> bool {
        (p - self.centre).length() <= self.radius + slack
    }

    /// The smallest ball with all of these points on it, `None` when they lie so that there is none.
    fn on(points: &[Vec3]) -> Option<Round> {
        let a = points[0];
        let rest: Vec<Vec3> = points[1..].iter().map(|&p| p - a).collect();
        let offset = match rest[..] {
            [] => Vec3::ZERO,
            [u] => u / 2.0,
            [u, v] => {
                let [s, t] = solve([[u.dot(u), u.dot(v)], [u.dot(v), v.dot(v)]], [u.dot(u) / 2.0, v.dot(v) / 2.0])?;
                u * s + v * t
            }
            [u, v, w] => {
                let rows = [[u.x, u.y, u.z], [v.x, v.y, v.z], [w.x, w.y, w.z]];
                let [x, y, z] = solve(rows, [u.dot(u) / 2.0, v.dot(v) / 2.0, w.dot(w) / 2.0])?;
                Vec3::new(x, y, z)
            }
            _ => return None,
        };
        let centre = a + offset;
        let radius = points.iter().fold(0.0f64, |r, &p| r.max((p - centre).length()));
        Some(Round { centre, radius })
    }

    /// The smallest ball that holds these points, at most four, which has some of them on it.
    fn around(points: &[Vec3], slack: f64) -> Round {
        let mut best = Round { centre: points[0], radius: f64::INFINITY };
        for set in 1u32..1 << points.len() {
            let chosen: Vec<Vec3> = (0..points.len()).filter(|i| set >> i & 1 == 1).map(|i| points[i]).collect();
            if let Some(ball) = Round::on(&chosen)
                && ball.radius < best.radius
                && points.iter().all(|&p| ball.holds(p, slack))
            {
                best = ball;
            }
        }
        best
    }
}

/// The smallest ball around the points (Welzl 1991, in its four loops); the points should come in a mixed order.
fn welzl(points: &[Vec3], slack: f64) -> Round {
    let mut ball = Round { centre: points[0], radius: 0.0 };
    for i in 1..points.len() {
        if ball.holds(points[i], slack) {
            continue;
        }
        ball = Round { centre: points[i], radius: 0.0 };
        for j in 0..i {
            if ball.holds(points[j], slack) {
                continue;
            }
            ball = Round::around(&[points[i], points[j]], slack);
            for k in 0..j {
                if ball.holds(points[k], slack) {
                    continue;
                }
                ball = Round::around(&[points[i], points[j], points[k]], slack);
                for l in 0..k {
                    if !ball.holds(points[l], slack) {
                        ball = Round::around(&[points[i], points[j], points[k], points[l]], slack);
                    }
                }
            }
        }
    }
    ball
}

/// The same points in a mixed order, always the same one (a linear congruential generator with a fixed seed).
pub(super) fn mixed<T: Clone>(points: &[T]) -> Vec<T> {
    let mut result = points.to_vec();
    let mut state = 0x2545_f491_4f6c_dd1du64;
    for i in (1..result.len()).rev() {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        result.swap(i, ((state >> 33) % (i as u64 + 1)) as usize);
    }
    result
}

impl Reach<'_> {
    /// The smallest ball that holds the exact bodies, its radius right to 1e-6 mm.
    pub fn smallest_ball(&self) -> Result<Ball> {
        let cloud = Cloud::new(self)?;
        let mut points = mixed(&cloud.points);
        let slack = 1e-11 * self.size;
        let mut last = Ball { centre: Vec3::ZERO, radius: f64::INFINITY, least: 0.0 };
        for _ in 0..ROUNDS {
            let inner = welzl(&points, slack);
            let far = self.farthest(inner.centre)?;
            if far.distance < last.radius {
                last = Ball { centre: inner.centre, radius: far.distance.max(inner.radius), least: last.least };
            }
            last.least = last.least.max(inner.radius.min(far.distance));
            if last.radius - last.least <= 1e-9 * self.size {
                break;
            }
            // In front, where the loops take it up first.
            points.insert(0, far.place);
        }
        if last.radius - last.least > 1e-6 {
            return Err(num::Error::limit("the smallest ball was not found to 1e-6 mm"));
        }
        Ok(last)
    }
}
