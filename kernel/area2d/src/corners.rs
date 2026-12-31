// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Borders whose pieces nearly meet get pieces that meet.

use crate::Border;
use crate::flat::flat;
use crate::flat::sound;
use geom::{Curve, Segment, angle_near};
use num::{Error, Matrix, Result, Vec2, Vec3};
use std::sync::Arc;

/// The largest gap that is closed, in millimetres. Curves that another program calls joined can lie this far apart.
pub const OPEN: f64 = 5e-5;
/// Ends this close together are one point, in millimetres.
pub const SAME: f64 = 1e-9;
/// Where curves cross no farther away than this, in millimetres, it does not matter what else lies there.
const NEAR: f64 = 1e-4;
/// No end moves farther than this along its curve, in millimetres.
pub const FAR: f64 = 3e-3;
/// Crossings this close together are one, in millimetres, and so are distances to them.
const NEAR_BY: f64 = 1e-6;

/// The same border with ends that meet: between a piece and the next one, and between the last and the first, there is
/// no gap of more than 1e-9 mm. All pieces lie in the plane z = 0, and their numbers stay.
///
/// A gap of up to 0.00005 mm is closed where the two curves cross, if that is less than 0.0001 mm away: only the ends of
/// the pieces change, which may lead a little beyond the ends that they had. Curves at a small angle, like a line and the
/// arc that it touches, meet farther away. They are followed for up to 0.003 mm, if no other piece of the border comes
/// near on that way. Such curves can cross on both sides of the gap: then the corner is where the two pieces do not cross
/// a second time, and where that is so in both places, the nearer one. The areas on both sides of the two curves get the
/// same corner. Curves that only run beside each other do not meet. There one of the two pieces changes by at most
/// 0.00005 mm so that it ends where the other one begins: a line rather than a spline, a spline rather than an arc, and
/// of two of a kind the longer one. Its other end stays.
///
/// Refused: a larger gap, with its size, and a border without curves.
pub fn closed(border: &[(u32, Segment)]) -> Result<Border> {
    if border.is_empty() {
        return Err(Error::refused("a border of a flat area has no curves"));
    }
    border.iter().try_for_each(|(_, segment)| sound(segment))?;
    let mut border = border.to_vec();
    let count = border.len();
    for i in 0..count {
        let next = (i + 1) % count;
        let gap = gap(&border[i].1, &border[next].1);
        if gap <= SAME {
            continue;
        }
        let open = || Error::refused(format!("a border of a flat area is open, by {gap} mm"));
        if gap.is_nan() || gap > OPEN {
            return Err(open());
        }
        let curves = [&border[i].1.curve, &border[next].1.curve];
        let given = Near::new(curves, [border[i].1.end, border[next].1.start]);
        // A piece that is shorter than its way to the corner would turn round.
        let is_kept = |near: &Near| {
            let is_kept = |piece: &Segment, start: f64, end: f64| (piece.end - piece.start) * (end - start) > 0.0;
            if next == i {
                return is_kept(&border[i].1, near.t[1], near.t[0]);
            }
            let (one, other) = (&border[i].1, &border[next].1);
            is_kept(one, one.start, near.t[0]) && is_kept(other, near.t[1], other.end)
        };
        // Nothing else within the circle around the way there.
        let is_free = |near: &Near| {
            let way = near.at[0] - given.at[0];
            if way.length() <= NEAR {
                return true;
            }
            let middle = given.at[0] + way / 2.0;
            let middle = Vec3::new(middle.x, middle.y, 0.0);
            let others = (0..count).filter(|&k| k != i && k != next).map(|k| &border[k].1);
            let away = |piece: &Segment| (piece.curve.point(piece.nearest(middle)) - middle).length();
            others.map(away).all(|away| away > way.length() / 2.0 + gap)
        };
        let crossings = given.crossings(curves);
        // Behind the right corner both pieces go through that one too, and the border crosses itself.
        let is_first = |near: &Near| {
            let on = |t: f64, start: f64, end: f64| (t - start) * (end - t) > 0.0;
            let (start, end) = (border[i].1.start, border[next].1.end);
            next == i
                || !crossings.iter().any(|other| {
                    (other.at[0] - near.at[0]).length() > NEAR_BY
                        && on(other.t[0], start, near.t[0])
                        && on(other.t[1], near.t[1], end)
                })
        };
        let limit = if next == i { NEAR } else { FAR };
        let right = crossings.iter().filter(|near| near.is_within(limit, curves, given.t));
        let right = right.filter(|near| is_kept(near) && is_free(near) && is_first(near));
        if let Some(near) = given.nearest_of(right) {
            (border[i].1.end, border[next].1.start) = (near.t[0], near.t[1]);
        } else {
            let (one, other) = (&border[i].1, &border[next].1);
            let rank = |piece: &Segment| match piece.curve {
                Curve::Line { .. } => 0,
                Curve::Spline(_) => 1,
                _ => 2,
            };
            let first = rank(one).cmp(&rank(other)).then(other.length().total_cmp(&one.length())).is_le();
            let change_one = || Some((i, led_to(one, 1, other.start_point())?));
            let change_other = || Some((next, led_to(other, 0, one.end_point())?));
            let changed = if first { change_one().or_else(change_other) } else { change_other().or_else(change_one) };
            let (place, piece) = changed.ok_or_else(open)?;
            border[place].1 = piece;
        }
    }
    for i in 0..count {
        let gap = gap(&border[i].1, &border[(i + 1) % count].1);
        if gap.is_nan() || gap > SAME {
            return Err(Error::refused(format!("a border of a flat area stays open, by {gap} mm")));
        }
    }
    Ok(border)
}

fn gap(one: &Segment, next: &Segment) -> f64 {
    (next.start_point() - one.end_point()).length()
}

/// The same piece with its start (0) or its end (1) in another point, which is near. The other end stays, and no point
/// moves by more than `OPEN`; `None` when this cannot be.
fn led_to(piece: &Segment, end: usize, to: Vec3) -> Option<Segment> {
    let ends = [piece.start_point(), piece.end_point()];
    if let Curve::Spline(spline) = &piece.curve {
        let (low, high) = (piece.start.min(piece.end), piece.start.max(piece.end));
        let mut spline = spline.piece(low, high);
        let is_last = (end == 1) == (piece.start < piece.end);
        *if is_last { spline.points.last_mut() } else { spline.points.first_mut() }? = to;
        return Some(Segment { curve: Curve::Spline(Arc::new(spline)), ..*piece });
    }
    // Turned around the other end, and stretched.
    let (fixed, moving) = (flat(ends[1 - end]), flat(ends[end]));
    let (from, way) = (moving - fixed, flat(to) - fixed);
    let square = from.dot(from);
    let (along, across) = (from.dot(way) / square, from.cross(way) / square);
    let turn = |p: Vec2| Vec2::new(p.x * along - p.y * across, p.x * across + p.y * along);
    let step = (0..=8).fold(0.0, |most: f64, i| {
        let p = flat(piece.curve.point(piece.start + (piece.end - piece.start) * i as f64 / 8.0)) - fixed;
        most.max((turn(p) - p).length())
    });
    let origin = fixed - turn(fixed);
    let matrix = Matrix {
        x: Vec3::new(along, across, 0.0),
        y: Vec3::new(-across, along, 0.0),
        z: Vec3::new(0.0, 0.0, along.hypot(across)),
        origin: Vec3::new(origin.x, origin.y, 0.0),
    };
    // Rounding makes the last digit larger.
    if step <= OPEN * (1.0 + 1e-6) { piece.moved(&matrix) } else { None }
}

/// A place on each of two curves, near each other.
#[derive(Clone, Copy)]
pub struct Near {
    pub t: [f64; 2],
    pub at: [Vec2; 2],
    pub gap: f64,
}

impl Near {
    pub fn new(curves: [&Curve; 2], t: [f64; 2]) -> Near {
        let at = [0, 1].map(|k| flat(curves[k].point(t[k])));
        Near { t, at, gap: (at[1] - at[0]).length() }
    }

    /// Is this place no farther away than `limit`? Not another place of the same curve that comes back.
    fn is_within(&self, limit: f64, curves: [&Curve; 2], t: [f64; 2]) -> bool {
        [0, 1].iter().all(|&k| {
            let away = |t: f64| (flat(curves[k].point(t)) - self.at[k]).length();
            away(t[k]) <= limit && away((t[k] + self.t[k]) / 2.0) <= limit
        })
    }

    /// The next step of Newton's method on the way to where the curves cross. `None` when they run side by side.
    fn step(&self, [one, other]: [&Curve; 2], [s, t]: [f64; 2]) -> Option<[f64; 2]> {
        let ([p, v, _], [q, w, _]) = (one.derivatives(s), other.derivatives(t));
        let (gap, v, w) = (flat(q - p), flat(v), flat(w));
        let cross = v.cross(w);
        if gap == Vec2::ZERO || cross.abs() <= 1e-9 * v.length() * w.length() {
            return None;
        }
        Some([within(one, s + gap.cross(w) / cross, self.t[0]), within(other, t + gap.cross(v) / cross, self.t[1])])
    }

    /// Where the curves cross within `NEAR`, or come nearest to each other as far as this is easy to tell.
    pub fn nearest(self, curves: [&Curve; 2]) -> Near {
        let [one, other] = curves;
        let [s, t] = self.t;
        let mut best = self;
        let mut look = |t: [f64; 2]| {
            let next = Near::new(curves, t);
            if next.gap < best.gap && self.is_within(NEAR, curves, t) {
                best = next;
            }
        };
        let foot = |curve: &Curve, p: Vec2, t: f64| within(curve, curve.nearest(Vec3::new(p.x, p.y, 0.0)), t);
        look([s, foot(other, self.at[0], t)]);
        look([foot(one, self.at[1], s), t]);
        let mut t = self.t;
        for _ in 0..20 {
            let Some(next) = self.step(curves, t) else { break };
            t = next;
            look(t);
        }
        best
    }

    /// The places where the curves cross, up to twice as far away as an end may move. Beside a place where they nearly
    /// touch there may be one on either side, which is found by coming from beyond it.
    pub fn crossings(self, curves: [&Curve; 2]) -> Vec<Near> {
        let [one, other] = curves;
        let step = 2.0 * FAR / one.derivatives(self.t[0])[1].length();
        let mut places = Vec::from_iter(Some(self.nearest(curves)).filter(|near| near.gap <= SAME));
        for step in [0.0, step, -step] {
            let s = within(one, self.t[0] + step, self.t[0]);
            let mut t = [s, within(other, other.nearest(one.point(s)), self.t[1])];
            for _ in 0..30 {
                match self.step(curves, t) {
                    Some(next) => t = next,
                    None => break,
                }
            }
            let found = Near::new(curves, t);
            let is_new = |known: &Near| (known.at[0] - found.at[0]).length() > NEAR_BY;
            if found.gap <= SAME && self.is_within(2.0 * FAR, curves, t) && places.iter().all(is_new) {
                places.push(found);
            }
        }
        places
    }

    /// The nearest of these places. Of two that are equally far away the choice depends on where they are, not on which
    /// curve comes first: a neighbour has the same curves in the other order.
    fn nearest_of<'a>(&self, places: impl Iterator<Item = &'a Near>) -> Option<Near> {
        let middle = (self.at[0] + self.at[1]) / 2.0;
        let away = |near: &Near| (near.at[0] - middle).length();
        // Lines at such an angle are rare in drawings, so two places seldom have the same rank.
        let rank = |near: &Near| near.at[0].x + near.at[0].y / 3.0;
        places.copied().reduce(|best, near| {
            let farther = away(&near) - away(&best);
            let is_better = if farther.abs() <= NEAR_BY { rank(&near) < rank(&best) } else { farther < 0.0 };
            if is_better { near } else { best }
        })
    }
}

/// The parameter in the turn around `near`. A spline ends where its knots end; other curves go on.
fn within(curve: &Curve, t: f64, near: f64) -> f64 {
    match curve {
        Curve::Spline(spline) => t.clamp(spline.domain().0, spline.domain().1),
        _ if curve.period().is_some() => angle_near(t, near),
        _ => t,
    }
}
