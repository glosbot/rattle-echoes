// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How a plane follows a bent piece of a path: curves of degree 3 whose steps are halved until they are close enough, or
//! longer ones of degree 5 where that takes very many.

use super::curves::{FOLLOW, cubic};
use super::long::{Pose, fewer};
use super::motion::{plane, turned_by};
use geom::Spline;
use num::{Error, Matrix, Result, Vec3};

/// How exactly the turn of the plane is known in each quarter of a step, in millimetres at the edge of the outline.
const EXACT: f64 = 1e-10;

/// More steps than this between two knots of a path mean that it is no smooth curve.
const MOST: usize = 4096;

/// The origin and the axes of the plane, as seen from the point of the path. Their size and twist are not in them.
type Arms = [Vec3; 3];

/// How a plane is carried along one piece of a path.
pub(crate) struct Walk {
    /// Otherwise it keeps its direction in space.
    pub turns: bool,
    /// By how much it turns around the path on the way, and its size at both ends. Both change evenly with the length.
    pub twist: f64,
    pub sizes: [f64; 2],
    pub length: f64,
    /// The greatest distance of the outline from the origin of its plane.
    pub reach: f64,
}

/// A place of the path: the point, the direction, and how fast both change.
struct Place {
    point: Vec3,
    way: Vec3,
    speed: f64,
    bend: Vec3,
}

fn place(path: &Spline, v: f64) -> Option<Place> {
    let [point, first, second] = path.derivatives(v);
    let way = first.unit()?;
    let speed = first.length();
    Some(Place { point, way, speed, bend: (second - way * second.dot(way)) / speed })
}

/// What a walk leaves behind between two places of the path.
struct Stretch {
    /// The origin and the axes at both ends, and the control points between them.
    ends: [Arms; 2],
    inner: [Vec<Vec3>; 3],
    /// The arms at the start of each step and at the end, and how much of the path lies behind it.
    marks: Vec<Mark>,
}

/// The arms at a place of the path, and how much of it lies behind.
#[derive(Clone, Copy)]
struct Mark {
    at: f64,
    arms: Arms,
    passed: f64,
}

impl Walk {
    /// The origin and the axes of the plane along the smooth parts of the path, and the plane at its end. The plane has
    /// its size of the start there.
    pub fn along(&self, parts: &[Spline], from: &Matrix) -> Result<([Spline; 3], Matrix)> {
        let mut arms = [from.origin - parts[0].point(0.0), from.x, from.y];
        let mut passed = 0.0;
        let mut knots = vec![0.0; 2];
        let mut points: [Vec<Vec3>; 3] = Default::default();
        let mut marks: Vec<Mark> = Vec::new();
        let mut all_stops = vec![0.0];
        for part in parts {
            let mut stops = part.knots.clone();
            stops.dedup();
            // The speed can change between two parts, so the curves have a corner of their net there
            knots.push(stops[0]);
            for (i, ends) in stops.windows(2).enumerate() {
                let mut steps = 1;
                let stretch = loop {
                    if let Some(stretch) = self.stretch(part, (ends[0], ends[1]), steps, arms, passed) {
                        break stretch;
                    }
                    steps *= 2;
                    if steps > MOST {
                        return Err(Error::limit(format!("the path is too rough to be followed within {FOLLOW} mm")));
                    }
                };
                for (k, points) in points.iter_mut().enumerate() {
                    if i == 0 {
                        points.push(stretch.ends[0][k]);
                    }
                    points.extend(&stretch.inner[k]);
                    if ends[1] == 1.0 {
                        points.push(stretch.ends[1][k]);
                    }
                }
                knots.extend((1..=steps).flat_map(|n| [ends[0] + (ends[1] - ends[0]) * n as f64 / steps as f64; 2]));
                if let Some((end, before)) = stretch.marks.split_last() {
                    marks.extend(before);
                    (arms, passed) = (end.arms, end.passed);
                }
                all_stops.push(ends[1]);
            }
        }
        knots.insert(0, 0.0);
        knots.extend([1.0; 2]);
        let last =
            place(&parts[parts.len() - 1], 1.0).ok_or_else(|| Error::refused("the path stands still at its end"))?;
        let [origin, x, y] = arms.map(|arm| turned_by(last.way, self.twist, arm));
        let end = plane(last.point + origin, x, y);
        let pose = |v: f64| self.at(parts, &marks, v);
        if let Some(curves) = fewer(&pose, &all_stops, self.reach, marks.len())?
            && let Ok(curves) = <[Spline; 3]>::try_from(curves)
        {
            return Ok((curves, end));
        }
        let curves = points.map(|points| Spline { degree: 3, knots: knots.clone(), points, weights: Vec::new() });
        for curve in &curves {
            curve.check().map_err(|why| Error::broken(format!("the way of the outline: {why}")))?;
        }
        Ok((curves, end))
    }

    /// The origin and the axes at a place of the whole piece, carried on from the mark before it.
    fn at(&self, parts: &[Spline], marks: &[Mark], v: f64) -> Result<Pose> {
        let still = || Error::refused("the path stands still at one of its places");
        let mark = marks[marks.partition_point(|mark| mark.at <= v).max(1) - 1];
        let part = &parts[parts.partition_point(|part| part.domain().1 <= mark.at).min(parts.len() - 1)];
        let arms = self.carried(part, mark.arms, mark.at, v).ok_or_else(still)?;
        let passed = mark.passed + part.length(mark.at, v);
        let pose = self.pose(&place(part, v).ok_or_else(still)?, arms, passed);
        Ok(pose.map(|(value, _)| value).to_vec())
    }

    /// One curve of degree 3 for each of the even steps. None when they are more than `FOLLOW` off.
    fn stretch(
        &self,
        path: &Spline,
        (from, to): (f64, f64),
        steps: usize,
        mut arms: Arms,
        mut passed: f64,
    ) -> Option<Stretch> {
        let quarter = |n: usize| if n == 4 * steps { to } else { from + (to - from) * n as f64 / (4 * steps) as f64 };
        let mut now = self.pose(&place(path, from)?, arms, passed);
        let first = now.map(|(value, _)| value);
        let mut inner: [Vec<Vec3>; 3] = Default::default();
        let third = (to - from) / (3 * steps) as f64;
        let mut marks = Vec::with_capacity(steps + 1);
        for i in 0..steps {
            marks.push(Mark { at: quarter(4 * i), arms, passed });
            let mut poses = vec![now];
            for n in 4 * i..4 * i + 4 {
                arms = self.carried(path, arms, quarter(n), quarter(n + 1))?;
                passed += path.length(quarter(n), quarter(n + 1));
                poses.push(self.pose(&place(path, quarter(n + 1))?, arms, passed));
            }
            let piece = |k: usize| {
                let ((start, leave), (end, enter)) = (poses[0][k], poses[4][k]);
                [start, start + leave * third, end - enter * third, end]
            };
            let pieces = [piece(0), piece(1), piece(2)];
            for (n, pose) in poses.iter().enumerate().take(4).skip(1) {
                let off = |k: usize| (cubic(&pieces[k], n as f64 / 4.0) - pose[k].0).length();
                if off(0) + self.reach * (off(1) + off(2)) > FOLLOW {
                    return None;
                }
            }
            for (all, piece) in inner.iter_mut().zip(&pieces) {
                all.extend(&piece[1..3]);
            }
            now = poses[4];
        }
        marks.push(Mark { at: to, arms, passed });
        Some(Stretch { ends: [first, now.map(|(value, _)| value)], inner, marks })
    }

    /// The origin and the axes at a place of the path, and how fast they move there.
    fn pose(&self, at: &Place, arms: Arms, passed: f64) -> [(Vec3, Vec3); 3] {
        let [small, large] = self.sizes;
        let (share, pace) = (passed / self.length, at.speed / self.length);
        let size = small + (large - small) * share;
        let [origin, x, y] = arms.map(|arm| {
            let arm = turned_by(at.way, self.twist * share, arm) * size;
            let spin = at.way * (self.twist * pace) + if self.turns { at.way.cross(at.bend) } else { Vec3::ZERO };
            (arm, spin.cross(arm) + arm * ((large - small) * pace / size))
        });
        [(at.point + origin.0, at.way * at.speed + origin.1), x, y]
    }

    /// The arms at another place of the path. They follow its direction, but never turn around it.
    fn carried(&self, path: &Spline, arms: Arms, from: f64, to: f64) -> Option<Arms> {
        if !self.turns {
            return Some(arms);
        }
        let mut last: Option<Arms> = None;
        let mut steps = 1;
        while steps <= MOST {
            let mut next = arms;
            let mut here = place(path, from)?;
            for i in 1..=steps {
                let there = place(path, if i == steps { to } else { from + (to - from) * i as f64 / steps as f64 })?;
                next = reflected(next, &here, &there);
                here = there;
            }
            let off = |k: usize| last.map_or(f64::INFINITY, |last| (last[k] - next[k]).length());
            if off(0) + self.reach * (off(1) + off(2)) <= EXACT {
                return Some(next);
            }
            last = Some(next);
            steps *= 2;
        }
        None
    }
}

/// Two mirrors take one place of a path into the next one, and all directions with it. On a path in a plane that is
/// exact, elsewhere the error falls with the fourth power of the step. After Wang, Jüttler, Zheng and Liu,
/// "Computation of Rotation Minimizing Frames", 2008.
fn reflected(arms: Arms, from: &Place, to: &Place) -> Arms {
    let mirror = |v: Vec3, normal: Vec3| {
        let square = normal.dot(normal);
        if square > 0.0 { v - normal * (2.0 * normal.dot(v) / square) } else { v }
    };
    let first = to.point - from.point;
    let second = to.way - mirror(from.way, first);
    arms.map(|arm| mirror(mirror(arm, first), second))
}
