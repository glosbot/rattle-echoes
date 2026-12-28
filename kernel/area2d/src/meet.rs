// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where two curves cross or touch.

use crate::flat::{Flat, Shape};
use geom::Segment;
use geom::crossing::{self, curve_and_curve};
use num::Vec2;

/// Curves, and how far apart they may be where they meet.
pub struct Meet<'a> {
    curves: &'a [Flat<'a>],
    touch: f64,
    /// Those that `geom` had to look at, in the size in which its limit is `touch`.
    scaled: Vec<Option<Segment>>,
}

impl<'a> Meet<'a> {
    pub fn new(curves: &'a [Flat<'a>], touch: f64) -> Meet<'a> {
        Meet { curves, touch, scaled: vec![None; curves.len()] }
    }

    /// Calls `found` with a parameter of each of two curves wherever they cross or touch each other from beside, but
    /// not at their ends. Of ellipses and splines that lie on each other for a while also where this begins and ends.
    pub fn pair(&mut self, i: usize, j: usize, found: &mut impl FnMut(f64, f64)) -> Result<(), &'static str> {
        let (one, other) = (&self.curves[i], &self.curves[j]);
        if !matches!((one.shape, other.shape), (Shape::Arc(_), _) | (_, Shape::Arc(_))) {
            meet(one, other, self.touch, found);
            return Ok(());
        }
        if apart(&one.hull(), &other.hull(), self.touch) || part_ways(one, other) {
            return Ok(());
        }
        let scale = crossing::TOUCH / self.touch;
        for k in [i, j] {
            self.scaled[k].get_or_insert_with(|| self.curves[k].segment(scale));
        }
        let [Some(a), Some(b)] = [&self.scaled[i], &self.scaled[j]] else { return Ok(()) };
        let common = curve_and_curve(a, b)?;
        // Of a line the parameter is its length.
        let back = |flat: &Flat, t: f64| if let Shape::Line { .. } = flat.shape { t / scale } else { t };
        let mut inside = |t: f64, u: f64| {
            if one.start < t && t < one.end && other.start < u && u < other.end {
                found(t, u);
            }
        };
        for place in common.places {
            inside(back(one, place.t), back(other, place.other_t));
        }
        for t in common.along.into_iter().flat_map(|(from, to)| [from, to]) {
            let t = back(one, t);
            inside(t, other.nearest(one.point(t)));
        }
        Ok(())
    }
}

/// Is there a line between two shapes without dents that keeps them more than `touch` apart?
fn apart(one: &[Vec2; 4], other: &[Vec2; 4], touch: f64) -> bool {
    let farthest = |corners: &[Vec2; 4], out: Vec2| corners.iter().fold(f64::NEG_INFINITY, |m, p| m.max(p.dot(out)));
    let beyond = |one: &[Vec2; 4], other: &[Vec2; 4]| {
        (0..4).filter_map(|i| (one[(i + 1) % 4] - one[i]).unit()).any(|side| {
            let out = Vec2::new(-side.y, side.x);
            // Whichever way the corners run.
            [out, -out].iter().any(|&out| -farthest(other, -out) - farthest(one, out) > touch)
        })
    };
    beyond(one, other) || beyond(other, one)
}

/// Do two pieces leave the same point in directions that have nothing in common? Then they never meet again.
fn part_ways(one: &Flat, other: &Flat) -> bool {
    // The middle of the directions, seen from the start or from the end, and how far the others lie from it.
    let leaving = |flat: &Flat, end: usize| {
        let (ahead, spread) = match flat.shape {
            Shape::Line { direction, .. } => (direction, 0.0),
            Shape::Arc(arc) => (arc.ahead, arc.spread),
            Shape::Circle { .. } => return None,
        };
        Some((if end == 0 { ahead } else { -ahead }, spread))
    };
    let (ends, others) = (one.ends(), other.ends());
    (0..4).any(|k| {
        let (i, j) = (k / 2, k % 2);
        ends[i] == others[j]
            && leaving(one, i).zip(leaving(other, j)).is_some_and(|((a, spread), (b, other_spread))| {
                a.cross(b).atan2(a.dot(b)).abs() > spread + other_spread + 0.01
            })
    })
}

/// The same for lines and circles.
fn meet(one: &Flat, other: &Flat, touch: f64, found: &mut impl FnMut(f64, f64)) {
    let mut inside = |t: f64, u: f64| {
        if one.start < t && t < one.end && other.start < u && u < other.end {
            found(t, u);
        }
    };
    match (one.shape, other.shape) {
        (Shape::Line { origin: a, direction: d }, Shape::Line { origin: b, direction: e }) => {
            let sine = d.cross(e);
            if sine != 0.0 {
                // Lines that nearly lie on each other cross somewhere. The foot makes it the same place on both.
                let t = (b - a).cross(e) / sine;
                inside(t, other.foot(one.point(t)));
            }
        }
        (Shape::Line { origin, direction }, Shape::Circle { centre, radius, .. }) => {
            line_and_circle(origin, direction, centre, radius, touch, &mut |t| inside(t, other.foot(one.point(t))));
        }
        (Shape::Circle { centre, radius, .. }, Shape::Line { origin, direction }) => {
            line_and_circle(origin, direction, centre, radius, touch, &mut |u| inside(one.foot(other.point(u)), u));
        }
        (Shape::Circle { centre: a, radius: r, .. }, Shape::Circle { centre: b, radius: s, .. }) => {
            circles(a, r, b, s, touch, &mut |p| inside(one.foot(p), other.foot(p)));
        }
        (Shape::Arc(_), _) | (_, Shape::Arc(_)) => {}
    }
}

fn line_and_circle(origin: Vec2, direction: Vec2, centre: Vec2, radius: f64, touch: f64, found: &mut impl FnMut(f64)) {
    let foot = (centre - origin).dot(direction);
    let height = direction.cross(centre - origin).abs();
    if (height - radius).abs() <= touch {
        found(foot);
    } else if height < radius {
        let half = ((radius - height) * (radius + height)).sqrt();
        found(foot - half);
        found(foot + half);
    }
}

fn circles(a: Vec2, r: f64, b: Vec2, s: f64, touch: f64, found: &mut impl FnMut(Vec2)) {
    let between = (b - a).length();
    let Some(toward) = (b - a).unit().filter(|_| between + (r - s).abs() > touch) else {
        // The same circle, or one around the other with the same centre.
        return;
    };
    if (between - (r + s)).abs() <= touch {
        found(a + toward * r);
    } else if (between - (r - s).abs()).abs() <= touch {
        // The smaller one touches the larger one from inside.
        found(if r > s { a + toward * r } else { b - toward * s });
    } else if between < r + s && between > (r - s).abs() {
        let along = (between + (r - s) * (r + s) / between) / 2.0;
        let half = ((r - along) * (r + along)).max(0.0).sqrt();
        let beside = Vec2::new(-toward.y, toward.x) * half;
        found(a + toward * along + beside);
        found(a + toward * along - beside);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test::Random;
    use std::f64::consts::TAU;

    fn curve(random: &mut Random) -> Flat<'static> {
        let direction = |random: &mut Random| {
            let (sin, cos) = (random.unit() * TAU).sin_cos();
            Vec2::new(cos, sin)
        };
        let start = random.unit() * TAU - 3.0;
        let end = start + if random.below(5) == 0 { TAU } else { random.unit() * TAU };
        let shape = if random.below(2) == 0 {
            Shape::Line { origin: random.point(10.0), direction: direction(random) }
        } else {
            let x = direction(random);
            let y = if random.below(2) == 0 { Vec2::new(-x.y, x.x) } else { Vec2::new(x.y, -x.x) };
            Shape::Circle { centre: random.point(10.0), radius: 0.5 + 5.0 * random.unit(), x, y }
        };
        Flat { shape, start, end }
    }

    /// Every crossing changes the side: between two neighbouring meeting points a curve stays on one side of the other.
    #[test]
    fn finds_every_crossing() {
        let mut random = Random::new(11);
        let mut count = 0;
        for _ in 0..4000 {
            let (one, other) = (curve(&mut random), curve(&mut random));
            let mut places = vec![one.start, one.end];
            places.extend([other.start, other.end].map(|u| one.nearest(other.point(u))));
            meet(&one, &other, 1e-5, &mut |t, u| {
                assert!((one.point(t) - other.point(u)).length() <= 1e-5 + 1e-12);
                places.push(t);
            });
            count += places.len() - 4;
            places.sort_by(f64::total_cmp);
            for pair in places.windows(2).filter(|pair| pair[1] - pair[0] > 1e-3) {
                // Next to the other curve, on which side? Beyond its ends there are no sides.
                let side = |i: i32| {
                    let p = one.point(pair[0] + (pair[1] - pair[0]) * i as f64 / 40.0);
                    let u = other.foot(p);
                    let near = other.start < u && u < other.end && (other.point(u) - p).length() < 0.2;
                    let step = other.point(u + 1e-3) - other.point(u - 1e-3);
                    if near { step.cross(p - other.point(u)).signum() } else { 0.0 }
                };
                for i in 1..39 {
                    assert!(side(i) * side(i + 1) >= 0.0, "{one:?} {other:?} {places:?}");
                }
            }
        }
        assert!(count > 500, "{count}");
    }
}
