// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Straight lines that touch curves.

use super::{Sampled, Thing, Touch, check, flat, left, level, touch_at};
use geom::Segment;
use num::{Error, Result, Vec3, root_of_system, solve};

/// Two answers whose places on the curves differ by less than this, in millimetres, are one.
const MERGE: f64 = 2e-5;

/// What a line has to do. A line has two free numbers, and each demand takes one.
#[derive(Clone, Copy, Debug)]
pub enum LineDemand<'a> {
    /// It touches the curve, which counts as a whole like in [`Demand::Touches`](super::Demand::Touches).
    Touches(&'a Segment),
    /// It goes through the point.
    Passes(Vec3),
    /// It runs in this direction or against it, for example along or across another line. The length does not matter.
    Along(Vec3),
}

/// A line without ends that does all that was asked.
#[derive(Clone, Debug, PartialEq)]
pub struct Tangent {
    /// The place that belongs to the first demand that has one: where it touches, or the given point.
    pub point: Vec3,
    /// With length 1. It leads from the place of the first demand to that of the second when both have one, otherwise it
    /// is the given direction.
    pub direction: Vec3,
    /// Where it touches: one place for each `LineDemand::Touches`, in their order.
    pub touches: Vec<Touch>,
}

/// All lines that fulfil two demands, in the order of the angle of their directions. None is an empty list and no error.
/// Where two circles touch, the line between them touches both in the same place; its direction is then along that line.
///
/// Refused: other than two demands, a line that shall touch a line, two directions, twice the same point or circle.
/// Missing: curves that leave a plane parallel to that of the sketch, or lie at different heights.
pub fn lines(demands: &[LineDemand]) -> Result<Vec<Tangent>> {
    let [one, two] = demands else {
        return Err(Error::refused(format!("a line needs two demands, and there are {}", demands.len())));
    };
    let mut height = None;
    let ends = [End::of(one, &mut height)?, End::of(two, &mut height)?];
    let z = height.unwrap_or(0.0);
    let mut found = match &ends {
        [End::Curve(curve), other] => searched(curve, other)?,
        [other, End::Curve(curve)] => searched(curve, other)?,
        [End::Along(way), End::Round(p, radius)] | [End::Round(p, radius), End::Along(way)] => {
            let side = left(*way) * *radius;
            if *radius == 0.0 { vec![(*p, *way)] } else { vec![(*p + side, *way), (*p - side, *way)] }
        }
        [End::Along(_), End::Along(_)] => return Err(Error::refused("two directions settle no line")),
        [End::Round(p, a), End::Round(q, b)] => between((*p, *a), (*q, *b))?,
    };
    let mut lines: Vec<Tangent> = Vec::new();
    for (point, way) in found.drain(..) {
        let way = oriented(&ends, point, way);
        let place = |end: &End| end.place(point, way).map(|p| Vec3 { z, ..p });
        let touches =
            [one, two].into_iter().zip(&ends).enumerate().filter_map(|(number, (demand, end))| match demand {
                LineDemand::Touches(piece) => Some(touch_at(number, piece, place(end)?)),
                _ => None,
            });
        let touches: Vec<Touch> = touches.collect();
        let point = place(&ends[0]).or(place(&ends[1])).unwrap_or(point);
        let same = |other: &Tangent| {
            (other.point - point).length() <= MERGE
                && other.direction.cross(way).length() <= 1e-7
                && other.touches.iter().zip(&touches).all(|(a, b)| (a.point - b.point).length() <= MERGE)
        };
        if !lines.iter().any(same) {
            lines.push(Tangent { point, direction: way, touches });
        }
    }
    let step = |x: f64| (x * 1e7).round();
    let angle = |line: &Tangent| step(line.direction.y.atan2(line.direction.x));
    lines.sort_by(|a, b| {
        let places = step(a.point.x).total_cmp(&step(b.point.x)).then(step(a.point.y).total_cmp(&step(b.point.y)));
        angle(a).total_cmp(&angle(b)).then(places)
    });
    Ok(lines)
}

/// One demand, ready for the work, in z = 0.
enum End {
    /// A circle, or a point when the radius is 0.
    Round(Vec3, f64),
    Curve(Box<Sampled>),
    Along(Vec3),
}

impl End {
    fn of(demand: &LineDemand, height: &mut Option<f64>) -> Result<End> {
        match demand {
            LineDemand::Touches(piece) => {
                check(piece)?;
                level(height, piece.start_point())?;
                match Thing::of(piece) {
                    Thing::Circle(centre, radius) => Ok(End::Round(centre, radius)),
                    Thing::Curve(curve) => Ok(End::Curve(curve)),
                    _ => Err(Error::refused("a line touches another line nowhere, or everywhere")),
                }
            }
            LineDemand::Passes(p) => {
                level(height, *p)?;
                Ok(End::Round(flat(*p), 0.0))
            }
            LineDemand::Along(way) => {
                let way = flat(*way).unit().filter(|_| way.z == 0.0);
                Ok(End::Along(
                    way.ok_or_else(|| Error::refused("a line needs a direction in the plane of the sketch"))?,
                ))
            }
        }
    }

    /// Where a line through a point touches this one.
    fn place(&self, point: Vec3, way: Vec3) -> Option<Vec3> {
        match self {
            End::Round(p, _) => Some(point + way * (*p - point).dot(way)),
            End::Curve(curve) => {
                let normal = left(way);
                let off = |t: f64| (flat(curve.curve.point(t)) - point).dot(normal).abs();
                let touching = curve.turning(|own| (own.point - point).dot(normal)).into_iter();
                let t = touching.map(|(i, _)| level_at(curve, i, normal)).min_by(|a, b| off(*a).total_cmp(&off(*b)))?;
                Some(flat(curve.curve.point(t)))
            }
            End::Along(_) => None,
        }
    }
}

/// The direction as the caller gets it.
fn oriented(ends: &[End; 2], point: Vec3, way: Vec3) -> Vec3 {
    if let Some(End::Along(given)) = ends.iter().find(|end| matches!(end, End::Along(_))) {
        return *given;
    }
    let along = |end: &End| end.place(point, way).map_or(0.0, |p| p.dot(way));
    let (from, to) = (along(&ends[0]), along(&ends[1]));
    if to < from - MERGE / 100.0 { -way } else { way }
}

/// Lines that touch two circles, each given by a place on it and a direction. A circle can be a point.
fn between((p, a): (Vec3, f64), (q, b): (Vec3, f64)) -> Result<Vec<(Vec3, Vec3)>> {
    let apart = p - q;
    let far = apart.length();
    if far <= 1e-12 * (a + b + p.length()) {
        return if a == b {
            Err(Error::refused("a point or circle given twice settles no line"))
        } else {
            Ok(Vec::new())
        };
    }
    let along = apart / far;
    let mut found = Vec::new();
    for other in if b == 0.0 || a == 0.0 { vec![b] } else { vec![b, -b] } {
        // The normal m of the line has m (p - q) = a - other.
        let share = (a - other) / far;
        let rest = 1.0 - share * share;
        if rest < -1e-12 {
            continue;
        }
        let side = rest.max(0.0).sqrt();
        for sign in if side < 1e-7 { vec![1.0] } else { vec![1.0, -1.0] } {
            let normal = along * share + left(along) * (side * sign);
            // The line lies on the side of the first circle to which -normal points.
            found.push((p - normal * a, -left(normal)));
        }
    }
    Ok(found)
}

/// The parameter near a sample at which the curve runs across `normal`.
fn level_at(curve: &Sampled, sample: usize, normal: Vec3) -> f64 {
    let mut t = curve.places[sample].t;
    for _ in 0..50 {
        let [_, way, bend] = curve.curve.derivatives(t);
        let steep = bend.dot(normal);
        let step = if steep != 0.0 { -way.dot(normal) / steep } else { 0.0 };
        let next = curve.keep(t + step.clamp(-curve.reach(sample), curve.reach(sample)));
        let done = (next - t).abs() <= 1e-16 * (1.0 + t.abs());
        t = next;
        if done {
            break;
        }
    }
    t
}

/// Lines that touch a curve and do something else, searched from every sample of the curve as in `search`.
fn searched(curve: &Sampled, other: &End) -> Result<Vec<(Vec3, Vec3)>> {
    let mut found = Vec::new();
    let things = [Some(curve), if let End::Curve(other) = other { Some(&**other) } else { None }];
    for (number, place) in curve.places.iter().enumerate() {
        // The samples of the other curve at which it is farthest from the line, or the side of the circle.
        let choices: Vec<(usize, f64)> = match other {
            End::Curve(other) => {
                let away = other.turning(|own| (own.point - place.point).dot(place.normal));
                away.into_iter().map(|(sample, _)| (sample, 0.0)).collect()
            }
            End::Round(_, radius) if *radius == 0.0 => vec![(0, 0.0)],
            End::Round(_, radius) => vec![(0, *radius), (0, -radius)],
            End::Along(_) => vec![(0, 0.0)],
        };
        for (sample, side) in choices {
            found.extend(near(things, other, [number, sample], side));
        }
    }
    Ok(found)
}

/// The line near a sample. The unknowns are the ways along both curves from their samples, in millimetres.
fn near(curves: [Option<&Sampled>; 2], other: &End, samples: [usize; 2], side: f64) -> Option<(Vec3, Vec3)> {
    let curve = curves[0]?;
    let start = curve.places[samples[0]];
    // A place, the direction with length 1, and how that turns with one step of the unknown.
    let at = |curve: &Sampled, sample: usize, x: f64| {
        let place = curve.places[sample];
        let [point, way, bend] = curve.curve.derivatives(curve.keep(place.t + x / place.speed));
        let (way, bend) = (flat(way), flat(bend));
        let speed = way.length();
        let turn = way.cross(bend).z / (speed * speed) / place.speed;
        (flat(point), way.unit().unwrap_or(Vec3::ZERO), turn, speed / place.speed)
    };
    let size = curve.places.iter().fold(1.0, |size: f64, p| size.max((p.point - start.point).length()));
    let functions = |x: [f64; 2]| {
        let (p, way, turn, _) = at(curve, samples[0], x[0]);
        let normal = left(way);
        match (other, curves[1]) {
            (End::Along(given), _) => {
                ([way.cross(*given).z * size, x[1]], [[-turn * way.dot(*given) * size, 0.0], [0.0, 1.0]])
            }
            (End::Round(q, _), _) => {
                let away = *q - p;
                ([away.dot(normal) - side, x[1]], [[-turn * away.dot(way), 0.0], [0.0, 1.0]])
            }
            (End::Curve(_), Some(second)) => {
                let (q, other_way, other_turn, moved) = at(second, samples[1], x[1]);
                let away = q - p;
                let across = way.cross(other_way).z;
                let values = [away.dot(normal), across * size];
                let bent = way.dot(other_way) * size;
                (values, [[-turn * away.dot(way), other_way.dot(normal) * moved], [-turn * bent, other_turn * bent]])
            }
            _ => ([1.0, 1.0], [[0.0; 2]; 2]),
        }
    };
    let (values, slopes) = functions([0.0; 2]);
    let (before, after) = (samples[0].max(1) - 1, (samples[0] + 1).min(curve.places.len() - 1));
    let step = [before, after].map(|i| (curve.places[i].point - start.point).length());
    if solve(slopes, values).is_some_and(|way| way[0].abs() > 4.0 * step[0].max(step[1])) {
        return None;
    }
    let bounds = [0, 1].map(|i| match curves[i] {
        Some(curve) if !curve.closed => {
            let place = curve.places[samples[i]];
            ((curve.low - place.t) * place.speed, (curve.high - place.t) * place.speed)
        }
        _ => (f64::NEG_INFINITY, f64::INFINITY),
    });
    let answer = root_of_system(functions, [0.0; 2], bounds, 1e-10 * (size + 1e-3 * start.point.length()))?;
    let (p, way, ..) = at(curve, samples[0], answer[0]);
    Some((p, way))
}
