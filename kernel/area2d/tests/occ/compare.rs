// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Compares areas with those that OpenCascade found. The file that uses it also has the module `common`.
#![allow(dead_code)]

use crate::common::{along, beside, length_of};
use area2d::Area;
use geom::{Curve, Segment};
use num::{Vec2, Vec3};
use std::f64::consts::TAU;
use std::rc::Rc;

/// Of the size for sizes, of the length of the border for centres.
pub const LIMIT: f64 = 1e-6;
/// For lengths, in millimetres. Where curves touch, OpenCascade cuts them up to 3e-6 beside the exact point. This hardly
/// changes an area, but the length of its border by as much. Its own limit there is 1e-5.
const LENGTH_LIMIT: f64 = 1e-5;
/// Where no circle wider than this fits inside, in millimetres, is no area for us: points that near to each other count
/// as one. OpenCascade returns some of these as areas. They are on average no thicker than that.
const THIN: f64 = 1e-5;

pub struct Told {
    /// In square millimetres.
    pub size: f64,
    pub centre: [f64; 2],
    /// Of all loops, in millimetres.
    pub length: f64,
    pub loops: usize,
    /// Size and centre from the curves that OpenCascade returned, with a straight line over every gap between them. OpenCascade leaves
    /// gaps up to 0.00001 mm open, and what it measures then depends on where the area lies.
    pub closed: Option<(f64, [f64; 2])>,
}

/// Size and centre from the curves of the borders, with a straight line over every gap.
pub fn size_of(borders: &[Vec<Segment>]) -> (f64, [f64; 2]) {
    let flat = |p: Vec3| Vec2::new(p.x, p.y);
    let about = flat(borders[0][0].start_point());
    let (mut size, mut first) = (0.0, Vec2::ZERO);
    for border in borders {
        let mut last = flat(border[border.len() - 1].end_point());
        for piece in border {
            let start = flat(piece.start_point());
            let gap = (last - about).cross(start - about) / 2.0;
            let (own, moment) = beside(piece, about);
            size += gap + own;
            first = first + (last - about + start - about) * (gap / 3.0) + moment;
            last = flat(piece.end_point());
        }
    }
    let centre = about + first / size;
    (size, [centre.x, centre.y])
}

/// The distance of a point from a whole curve, and the direction in which it grows.
fn off(curve: &Curve, p: Vec2) -> (f64, Vec2) {
    match curve {
        Curve::Line { origin, direction } => {
            let out = Vec2::new(-direction.y, direction.x);
            ((p - Vec2::new(origin.x, origin.y)).dot(out), out)
        }
        Curve::Circle { frame, radius } => {
            let from = p - Vec2::new(frame.origin.x, frame.origin.y);
            (from.length() - radius, from / from.length())
        }
        curve => {
            let [foot, way, _] = curve.derivatives(curve.nearest(Vec3::new(p.x, p.y, 0.0)));
            let out = Vec2::new(-way.y, way.x) / way.length();
            ((p - Vec2::new(foot.x, foot.y)).dot(out), out)
        }
    }
}

/// Size of an area and length of its border, when each corner lies exactly where the curves before and after it cross.
/// Tells who is right when OpenCascade differs. `None` when curves do not cross near a corner.
fn exact(area: &Area) -> Option<[f64; 2]> {
    let (mut size, mut length) = (0.0, 0.0);
    let first = area.borders[0][0].1.start_point();
    let about = Vec2::new(first.x, first.y);
    for border in &area.borders {
        let mut corners = Vec::new();
        for (i, (_, piece)) in border.iter().enumerate() {
            let before = &border[(i + border.len() - 1) % border.len()].1;
            let given = Vec2::new(piece.start_point().x, piece.start_point().y);
            let away = |p: Vec2| off(&before.curve, p).0.abs().max(off(&piece.curve, p).0.abs());
            let mut corner = given;
            if away(given) > 1e-12 {
                // Newton's method, from a little further along the border: where a line grazes a circle, the two
                // crossings lie on either side of the given corner.
                let way = piece.end - piece.start;
                let part = (0.005 / length_of(piece)).min(0.5);
                let next = piece.curve.point(piece.start + way * part);
                corner = Vec2::new(next.x, next.y);
                for _ in 0..50 {
                    let ((one, a), (other, b)) = (off(&before.curve, corner), off(&piece.curve, corner));
                    corner = corner - Vec2::new(one * b.y - other * a.y, other * a.x - one * b.x) / a.cross(b);
                }
                if !(away(corner) <= 1e-12 && (corner - given).length() < 0.01) {
                    return None;
                }
            }
            corners.push(corner);
        }
        for (i, (_, piece)) in border.iter().enumerate() {
            let (a, b) = (corners[i], corners[(i + 1) % border.len()]);
            size += (a - about).cross(b - about) / 2.0;
            match &piece.curve {
                Curve::Circle { frame, radius } => {
                    let centre = Vec2::new(frame.origin.x, frame.origin.y);
                    let turn = (a - centre).cross(b - centre).atan2((a - centre).dot(b - centre));
                    let about_turn = (piece.end - piece.start) * frame.z.z;
                    let turn = turn + TAU * ((about_turn - turn) / TAU).round();
                    // Between the arc and its chord; for small angles by the series, where turn - sin(turn) loses digits.
                    let t = turn * turn;
                    let bow = if t < 1e-2 {
                        turn * t / 6.0 * (1.0 - t / 20.0 * (1.0 - t / 42.0 * (1.0 - t / 72.0)))
                    } else {
                        turn - turn.sin()
                    };
                    size += radius * radius / 2.0 * bow;
                    length += radius * turn.abs();
                }
                Curve::Line { .. } => length += (b - a).length(),
                curve => {
                    let at = |p: Vec2, near: f64| angle_near(curve, curve.nearest(Vec3::new(p.x, p.y, 0.0)), near);
                    // Between the curve and its chord. A closed curve begins where it ends.
                    let ends = [at(a, piece.start), at(b, piece.end)];
                    along(curve, ends[0], ends[1], |p, way, share| {
                        size += (p - a).cross(way) * share / 2.0;
                        length += way.length() * share.abs();
                    });
                }
            }
        }
    }
    Some([size, length])
}

/// The parameter `t` or the same place in another turn, whichever is nearer.
pub fn angle_near(curve: &Curve, t: f64, near: f64) -> f64 {
    let period = match curve {
        Curve::Spline(spline) if spline.is_closed() => spline.domain().1 - spline.domain().0,
        curve => curve.period().unwrap_or(f64::INFINITY),
    };
    if period.is_finite() { t + ((near - t) / period).round() * period } else { t }
}

/// What two answers have to do with each other.
#[derive(Default)]
pub struct Outcome {
    /// The largest differences of size, centre and length.
    pub worst: [f64; 3],
    /// Areas that OpenCascade gets wrong by more than the limits, and the largest error of a size.
    pub wrong: usize,
    pub most: f64,
    /// Areas of OpenCascade that we leave out, on average thinner than `THIN`.
    pub thin: usize,
}

/// What differs, or how much.
pub fn compare(ours: &[Area], told: &[Rc<Told>]) -> Result<Outcome, String> {
    let sum = |sizes: &mut dyn Iterator<Item = f64>| sizes.sum::<f64>();
    let mut told: Vec<&Told> = told.iter().map(|t| &**t).collect();
    // Only as many as we have less, and the thinnest ones.
    let width = |t: &Told| 2.0 * t.size / t.length;
    told.sort_by(|a, b| width(b).total_cmp(&width(a)));
    let all = told.len();
    while told.len() > ours.len() && told.last().is_some_and(|t| width(t) <= THIN) {
        told.pop();
    }
    if ours.len() != told.len() {
        let (one, other) = (sum(&mut ours.iter().map(|a| a.size)), sum(&mut told.iter().map(|a| a.size)));
        return Err(format!("{} areas, OpenCascade {}; together {one}, OpenCascade {other}", ours.len(), told.len()));
    }
    let mut outcome = Outcome { thin: all - told.len(), ..Outcome::default() };
    let mut free = told;
    for area in ours {
        let around: f64 = area.borders.iter().flatten().map(|(_, piece)| length_of(piece)).sum();
        let differences = |t: &Told| {
            let off = (area.centre.x - t.centre[0]).hypot(area.centre.y - t.centre[1]);
            [(area.size - t.size).abs() / t.size, off / around, (around - t.length).abs()]
        };
        let sum = |t: &Told| differences(t).iter().sum::<f64>();
        let nearest = (0..free.len()).min_by(|&i, &j| sum(free[i]).total_cmp(&sum(free[j]))).unwrap();
        let told = free.swap_remove(nearest);
        let off = differences(told);
        if area.borders.len() != told.loops {
            return Err(format!("size {}: {} loops, OpenCascade {}", area.size, area.borders.len(), told.loops));
        }
        if off[0] <= LIMIT && off[1] <= LIMIT && off[2] <= LENGTH_LIMIT {
            outcome.worst = std::array::from_fn(|i| outcome.worst[i].max(off[i]));
        } else if told.closed.is_some_and(|(size, centre)| {
            let beside = (area.centre.x - centre[0]).hypot(area.centre.y - centre[1]);
            (area.size - size).abs() <= LIMIT * size && beside <= LIMIT * around && off[2] <= LENGTH_LIMIT
        }) || exact(area).is_some_and(|[size, length]| {
            // Where a border ends in a tip between nearly parallel curves, a corner may lie anywhere along the tip. This
            // changes the length, but not the size.
            (area.size - size).abs() <= LIMIT * size && (around - length).abs().min(off[2]) <= LENGTH_LIMIT
        }) {
            outcome.wrong += 1;
            outcome.most = outcome.most.max(off[0]);
        } else {
            return Err(format!(
                "size {}, centre {:?}: size, centre and length differ by {off:?}",
                area.size, area.centre
            ));
        }
    }
    Ok(outcome)
}

/// Counts what many comparisons gave.
#[derive(Default)]
pub struct Tally {
    pub same: usize,
    pub areas: usize,
    /// Drawings for which OpenCascade had no answer.
    pub without: usize,
    pub different: usize,
    /// Where OpenCascade left neighbours apart that were to be joined, and ours are right.
    pub apart: usize,
    pub all: Outcome,
}

impl Tally {
    /// Compares one answer. `name` says where the drawing is, for the message.
    pub fn add(&mut self, name: &str, ours: num::Result<Vec<Area>>, told: &[Rc<Told>]) {
        match ours.map_err(|error| error.to_string()).and_then(|ours| compare(&ours, told)) {
            Ok(outcome) => {
                self.same += 1;
                self.areas += told.len();
                self.count(&outcome);
            }
            Err(what) => {
                self.different += 1;
                println!("{name}: {what}");
            }
        }
    }

    /// Adds another count.
    pub fn and(mut self, other: Tally) -> Tally {
        self.same += other.same;
        self.areas += other.areas;
        self.without += other.without;
        self.different += other.different;
        self.apart += other.apart;
        self.count(&other.all);
        self
    }

    fn count(&mut self, outcome: &Outcome) {
        self.all.worst = std::array::from_fn(|i| self.all.worst[i].max(outcome.worst[i]));
        self.all.wrong += outcome.wrong;
        self.all.most = self.all.most.max(outcome.most);
        self.all.thin += outcome.thin;
    }

    pub fn print(&self, name: &str) {
        let Tally { same, areas, without, different, apart, all } = self;
        println!(
            "{name}: {same} drawings with {areas} areas agree: size {:.0e}, centre {:.0e}, length {:.0e} mm; \
             {different} differ; {} areas wrong in OpenCascade, by up to {:.0e}, checked with exact corners or closed \
             gaps; {} thinner than 1e-5 mm only in OpenCascade; {without} without an answer of OpenCascade; {apart} \
             where OpenCascade left neighbours apart",
            all.worst[0], all.worst[1], all.worst[2], all.wrong, all.most, all.thin
        );
    }
}
