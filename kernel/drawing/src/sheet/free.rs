// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Finds a free place on the sheet for a group of boxes.

use super::rect::Rect;
use num::Vec2;

/// How far a group stays from the frame, in millimetres.
pub const CLEAR: f64 = 5.0;
/// How far a group stays from what is on the sheet already, in millimetres.
const APART: f64 = 3.0;

/// How far the boxes have to be moved so that all lie in `space`, [`CLEAR`] from its border, and none comes within 3 mm
/// of one of `taken`. Of the places that are tried, the one nearest to the middle of the space; `None` when none is
/// free. The boxes keep their places among each other. Tried are the middle and the sides of the space and every place at
/// which a box touches a taken one.
pub fn free_place(boxes: &[Rect], space: Rect, taken: &[Rect]) -> Option<Vec2> {
    free_place_near(boxes, space, taken, space.centre(), CLEAR)
}

/// As [`free_place`], with the middle of the group as near to `target` as possible, and `clear` millimetres from the
/// border of the space.
pub fn free_place_near(boxes: &[Rect], space: Rect, taken: &[Rect], target: Vec2, clear: f64) -> Option<Vec2> {
    let group = boxes.iter().skip(1).fold(*boxes.first()?, |all, one| all.join(one));
    let inner = space.grown(-clear);
    let low = inner.low - group.low;
    let high = inner.high - group.high;
    if low.x > high.x + 1e-9 || low.y > high.y + 1e-9 {
        return None;
    }
    let near = target - group.centre();
    let middle = Vec2::new(near.x.max(low.x).min(high.x), near.y.max(low.y).min(high.y));
    let mut xs = vec![middle.x, low.x, high.x];
    let mut ys = vec![middle.y, low.y, high.y];
    for one in boxes {
        for other in taken {
            xs.extend([other.low.x - APART - one.high.x, other.high.x + APART - one.low.x]);
            ys.extend([other.low.y - APART - one.high.y, other.high.y + APART - one.low.y]);
        }
    }
    let within = |values: &mut Vec<f64>, from: f64, to: f64, near: f64| {
        values.retain(|v| *v >= from - 1e-9 && *v <= to + 1e-9);
        values.sort_by(|a, b| (a - near).abs().total_cmp(&(b - near).abs()).then(a.total_cmp(b)));
        values.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    };
    within(&mut xs, low.x, high.x, middle.x);
    within(&mut ys, low.y, high.y, middle.y);
    let grown: Vec<Rect> = taken.iter().map(|t| t.grown(APART - 1e-3)).collect();
    let mut best: Option<(f64, Vec2)> = None;
    for &x in &xs {
        for &y in &ys {
            let by = Vec2::new(x, y);
            let far = (by - middle).length();
            if best.is_some_and(|(found, _)| found <= far) {
                continue;
            }
            if boxes.iter().all(|b| grown.iter().all(|t| !b.moved(by).overlaps(t))) {
                best = Some((far, by));
            }
        }
    }
    best.map(|(_, by)| by)
}
