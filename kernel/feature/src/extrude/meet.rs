// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where two sides of an outline would touch each other on their way.
//!
//! Two sides that move square to their curves touch, away from their ends, on a line that is square to both curves. So
//! the places are known before anything moves: the points of two curves whose outsides look in opposite directions
//! along the line between them.

use super::side::{Kind, Side, flat};
use geom::Curve;
use num::{Vec2, solve};

/// Two sides that touch, if both are still there.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Contact {
    pub sides: [usize; 2],
    /// The parameters of the place.
    pub at: [f64; 2],
    pub height: f64,
    /// They touch all along, as two parallel lines do. The parameter of the second one falls while the first one rises,
    /// by so much for each step of it.
    pub along: Option<f64>,
}

/// Places on each of two curves between which the shortest ways are looked for.
const LOOK: usize = 96;

/// All contacts of two sides above their own height, up to `top`. The two can be the same one.
pub(crate) fn contacts(sides: &[Side], [i, j]: [usize; 2], top: f64, found: &mut Vec<Contact>) {
    let (a, b) = (&sides[i], &sides[j]);
    let speed = a.speed + b.speed;
    if speed == 0.0 || (i == j && a.kind != Kind::Free) {
        return;
    }
    let mut add = |u: f64, v: f64, along: Option<f64>| {
        let height = (b.own(v)[0] - a.own(u)[0]).dot(a.out(u)) / speed;
        if height > 0.0 && height <= top {
            found.push(Contact { sides: [i, j], at: [u, v], height, along });
        }
    };
    let angle = |side: &Side, out: Vec2| {
        let Curve::Circle { frame, .. } = &side.curve else { return 0.0 };
        let way = out * side.turn();
        let [x, y] = [flat(frame.x), flat(frame.y)].map(|axis| way.dot(axis));
        y.atan2(x) * side.sense
    };
    match (&a.curve, &b.curve) {
        (Curve::Line { .. }, Curve::Line { .. }) => {
            let (out, other) = (a.out(0.0), b.out(0.0));
            let long = (a.span[1] - a.span[0]).max(b.span[1] - b.span[0]);
            if out.dot(other) < 0.0 && out.cross(other).abs() * long < 1e-8 {
                let u = a.span[0];
                let v = (a.own(u)[0] - b.own(0.0)[0]).dot(b.direction(0.0));
                add(u, v, Some(-1.0));
            }
        }
        (Curve::Line { .. }, Curve::Circle { frame, .. }) => {
            let u = (flat(frame.origin) - a.own(0.0)[0]).dot(a.direction(0.0));
            add(u, angle(b, -a.out(0.0)), None);
        }
        (Curve::Circle { frame, .. }, Curve::Line { .. }) => {
            let v = (flat(frame.origin) - b.own(0.0)[0]).dot(b.direction(0.0));
            add(angle(a, -b.out(0.0)), v, None);
        }
        (Curve::Circle { frame, .. }, Curve::Circle { frame: other, .. }) => {
            let way = flat(other.origin) - flat(frame.origin);
            if way.length() < 1e-8 {
                if a.turn() != b.turn() {
                    let u = a.span[0];
                    add(u, angle(b, -a.out(u)), Some(-1.0));
                }
            } else if let Some(out) = way.unit() {
                for out in [out, -out] {
                    add(angle(a, out), angle(b, -out), None);
                }
            }
        }
        _ => {
            for [u, v] in nearest(a, b, i == j) {
                add(u, v, None);
            }
        }
    }
}

/// Places of two curves that are nearer to each other than all places around them, with a line between them that is
/// square to both.
fn nearest(a: &Side, b: &Side, same: bool) -> Vec<[f64; 2]> {
    let places = |side: &Side| -> Vec<(f64, Vec2)> {
        let step = (side.span[1] - side.span[0]) / LOOK as f64;
        (0..=LOOK).map(|i| side.span[0] + step * i as f64).map(|u| (u, side.own(u)[0])).collect()
    };
    let (one, two) = (places(a), places(b));
    let far = |i: usize, j: usize| (one[i].1 - two[j].1).length();
    let mut found: Vec<[f64; 2]> = Vec::new();
    for i in 0..=LOOK {
        for j in 0..=LOOK {
            if same && j <= i + 1 {
                continue;
            }
            // Each looks to the other side than the other one
            if a.out(one[i].0).dot(b.out(two[j].0)) > -0.5 {
                continue;
            }
            let own = far(i, j);
            let around = |i: usize, j: usize| far(i, j) >= own;
            let least = (i == 0 || around(i - 1, j))
                && (i == LOOK || around(i + 1, j))
                && (j == 0 || around(i, j - 1))
                && (j == LOOK || around(i, j + 1));
            if !least {
                continue;
            }
            if let Some(place) = settle(a, b, [one[i].0, two[j].0]) {
                let near = |old: &[f64; 2]| {
                    ((old[0] - place[0]) * a.size).abs() < 1e-6 && ((old[1] - place[1]) * b.size).abs() < 1e-6
                };
                if !found.iter().any(near) {
                    found.push(place);
                }
            }
        }
    }
    found
}

/// Newton's method for the place where the line between two curves is square to both.
fn settle(a: &Side, b: &Side, start: [f64; 2]) -> Option<[f64; 2]> {
    let mut at = start;
    for _ in 0..40 {
        let ([p, pu, puu], [q, qv, qvv]) = (a.own(at[0]), b.own(at[1]));
        let way = p - q;
        let matrix = [[pu.dot(pu) + way.dot(puu), -pu.dot(qv)], [pu.dot(qv), way.dot(qvv) - qv.dot(qv)]];
        let step = solve(matrix, [-way.dot(pu), -way.dot(qv)])?;
        at = [at[0] + step[0], at[1] + step[1]];
        let inside = |u: f64, side: &Side| {
            let room = (side.span[1] - side.span[0]) * 0.1;
            u > side.span[0] - room && u < side.span[1] + room
        };
        if !inside(at[0], a) || !inside(at[1], b) {
            return None;
        }
        if (step[0] * a.size).abs() + (step[1] * b.size).abs() < 1e-13 * (1.0 + p.length()) {
            break;
        }
    }
    (a.out(at[0]).dot(b.out(at[1])) < -1.0 + 1e-9).then_some(at)
}
