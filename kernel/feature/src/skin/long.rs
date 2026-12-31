// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves that follow a motion which is only known place by place, in few and long steps of degree 5.
//!
//! Degree 3 needs very many steps along a path that was computed itself, as one beside a spline or on a wall: it has
//! hundreds of knots and bends a little more and less all the time.

use super::curves::FOLLOW;
use geom::Spline;
use num::{Error, Result, Vec3};

/// So many times a step is halved before the motion counts as no smooth one.
pub(crate) const DEEPEST: u32 = 14;
/// A motion that needs more steps of degree 3 than this is tried with degree 5.
const MANY: usize = 100;
/// A step of degree 5 goes over so many stops at most.
const LONG: usize = 32;
/// Where the outline changes its speed at a stop by less than this part of it, both sides get the speed between them. A
/// path that was computed bends a little differently before and behind each knot. Whether that is close enough is measured.
const STEADY: f64 = 0.01;
/// No outline counts as smaller than this, in millimetres.
const SMALL: f64 = 1e-3;

/// The origin, x and y of the plane of an outline, and with a taper how fast x and y grow because of it.
pub(crate) type Pose = Vec<Vec3>;

/// One step: its ends, and the control points of every curve, one more than its degree.
pub(crate) struct Step {
    pub from: f64,
    pub to: f64,
    pub nets: Vec<Vec<Vec3>>,
}

/// A place, the motion there and how fast it goes.
pub(crate) type Node = (f64, Pose, Pose);

/// How fast a motion goes at a place, from places on the inner side of `ends` when it is one of them.
pub(crate) fn speed(pose: &impl Fn(f64) -> Result<Pose>, v: f64, ends: (f64, f64)) -> Result<Pose> {
    let h = 1e-3 * (ends.1 - ends.0);
    let (places, shares): (Vec<f64>, Vec<f64>) = if v - ends.0 >= 2.0 * h && ends.1 - v >= 2.0 * h {
        (vec![-2.0, -1.0, 1.0, 2.0], vec![1.0 / 12.0, -8.0 / 12.0, 8.0 / 12.0, -1.0 / 12.0])
    } else {
        let side = if v - ends.0 < 2.0 * h { 1.0 } else { -1.0 };
        // The five point formula to one side
        let shares = [-25.0 / 12.0, 4.0, -3.0, 4.0 / 3.0, -0.25];
        ((0..5).map(|i| side * i as f64).collect(), shares.iter().map(|share| share * side).collect())
    };
    let mut sum: Pose = Vec::new();
    for (place, share) in places.iter().zip(&shares) {
        let there = pose(v + place * h)?;
        sum.resize(there.len(), Vec3::ZERO);
        for (sum, there) in sum.iter_mut().zip(&there) {
            *sum = *sum + *there * (share / h);
        }
    }
    Ok(sum)
}

/// The point of a curve with these control points, between 0 and 1.
pub(crate) fn bent(net: &[Vec3], t: f64) -> Vec3 {
    let mut net = net.to_vec();
    while net.len() > 1 {
        net = net.windows(2).map(|two| two[0] + (two[1] - two[0]) * t).collect();
    }
    net[0]
}

/// Control points of degree 5 with the places and speeds at both ends, and the places after a third and two thirds.
fn five(one: &Node, two: &Node, inner: [&Pose; 2], i: usize) -> Vec<Vec3> {
    let fifth = (two.0 - one.0) / 5.0;
    let mut net = vec![one.1[i], one.1[i] + one.2[i] * fifth, Vec3::ZERO, Vec3::ZERO];
    net.extend([two.1[i] - two.2[i] * fifth, two.1[i]]);
    // The third and the fourth point have the shares 80 / 243 and 40 / 243 after a third, and the other way round after two
    let [a, b] = [inner[0][i] - bent(&net, 1.0 / 3.0), inner[1][i] - bent(&net, 2.0 / 3.0)];
    net[2] = (a * 2.0 - b) * (243.0 / 120.0);
    net[3] = (b * 2.0 - a) * (243.0 / 120.0);
    net
}

/// Whether curves with these control points are close enough to the motion at a place, `part` of a step.
pub(crate) fn is_close(nets: &[Vec<Vec3>], part: f64, there: &Pose, reach: f64) -> bool {
    let off = |i: usize| (bent(&nets[i], part) - there[i]).length() * if i == 0 { 1.0 } else { reach };
    (0..nets.len()).map(off).sum::<f64>() <= FOLLOW / 2.0
}

/// The same for the surface that the outline leaves behind. Where the plane of the outline leans a little too much, its points
/// lie farther along on their way, and that is no other surface but for the part by which they move aside there. A path
/// that was computed leans at its knots many times more than it is off.
fn is_same_surface(nets: &[Vec<Vec3>], part: f64, there: &Pose, reach: f64) -> bool {
    let speed = |net: &Vec<Vec3>| (bent(&net[1..], part) - bent(&net[..net.len() - 1], part)) * (net.len() - 1) as f64;
    let along = speed(&nets[0]);
    let Some(way) = along.unit() else { return is_close(nets, part, there, reach) };
    let aside = |v: Vec3| (v - way * v.dot(way)).length();
    let sideways: f64 = nets[1..].iter().map(|net| aside(speed(net)) * reach).sum::<f64>() / along.length();
    let mut off = (bent(&nets[0], part) - there[0]).length();
    for (net, there) in nets[1..].iter().zip(&there[1..]) {
        let gap = (bent(net, part) - *there) * reach;
        // What is left of a leaning plane beside its first order is the square of the angle
        off += aside(gap) + gap.dot(way).abs() * sideways.min(1.0) + gap.dot(gap) / reach.max(SMALL);
    }
    off <= FOLLOW / 2.0
}

pub(crate) fn too_rough() -> Error {
    Error::refused(format!("the way of the outline cannot be followed within {FOLLOW} mm"))
}

/// The curves over 0 to 1 in steps of degree 5, with common knots, when degree 3 needs `short` steps, those are many, and
/// this leaves at most two thirds of their control points. The motion is smooth between the `stops`. `reach` is the
/// greatest distance of the outline from the origin of its plane.
pub(crate) fn fewer(
    pose: &impl Fn(f64) -> Result<Pose>,
    stops: &[f64],
    reach: f64,
    short: usize,
) -> Result<Option<Vec<Spline>>> {
    if short <= MANY {
        return Ok(None);
    }
    // The short steps are there already, so what cannot be followed this way stays with them
    let steps = long_steps(pose, stops, reach);
    let Ok(steps) = steps else { return Ok(None) };
    // A step of degree 5 has twice as many new control points
    if steps.len() * 3 < short { joined(&steps).map(Some) } else { Ok(None) }
}

/// Numbers of stops from 0 to `last`, close to each other at both ends and up to `LONG` apart between them. In a corner of the
/// path the skin is cut, and small pieces beside it keep its facets there small.
fn graded(last: usize) -> Vec<usize> {
    let mut near = vec![0];
    let mut step = 1;
    while near[near.len() - 1] + step <= last / 2 {
        near.push(near[near.len() - 1] + step);
        step = (2 * step).min(LONG);
    }
    let far: Vec<usize> = near.iter().rev().map(|i| last - i).collect();
    near.extend(far);
    near.dedup();
    near
}

/// Steps of degree 5, each over as many stops as it can. At a stop the motion is mostly only a little less smooth than
/// elsewhere: a curve that was computed has one at every knot.
fn long_steps(pose: &impl Fn(f64) -> Result<Pose>, stops: &[f64], reach: f64) -> Result<Vec<Step>> {
    // How fast it goes before and behind each stop: the same, unless it has a corner or changes its speed at once there
    let mut speeds: Vec<[Pose; 2]> = Vec::with_capacity(stops.len());
    for (i, &v) in stops.iter().enumerate() {
        let span = |i: usize| (stops[i], stops[i + 1]);
        let before = speed(pose, v, span(i.max(1) - 1))?;
        let behind = speed(pose, v, span(i.min(stops.len() - 2)))?;
        let size = |i: usize, way: Vec3| way.length() * if i == 0 { 1.0 } else { reach };
        let jump: f64 = before.iter().zip(&behind).enumerate().map(|(i, (a, b))| size(i, *a - *b)).sum();
        let same = jump <= STEADY * (before[0].length() + behind[0].length()) / 2.0;
        let middle: Pose = before.iter().zip(&behind).map(|(a, b)| (*a + *b) / 2.0).collect();
        speeds.push(if same { [middle.clone(), middle] } else { [before, behind] });
    }
    let mut steps: Vec<Step> = Vec::new();
    let last = stops.len() - 1;
    for ends in graded(last).windows(2) {
        // From one stop to another one, or a part between two stops that are neighbours
        let (first, end) = (ends[0], ends[1]);
        let node = |i: usize, side: usize| -> Result<Node> { Ok((stops[i], pose(stops[i])?, speeds[i][side].clone())) };
        let mut open = vec![((first, end), node(first, 1)?, node(end, 0)?, 0)];
        while let Some(((i, j), one, two, depth)) = open.pop() {
            let at = |part: f64| pose(one.0 + (two.0 - one.0) * part);
            let inner = [at(1.0 / 3.0)?, at(2.0 / 3.0)?];
            let nets: Vec<Vec<Vec3>> = (0..one.1.len()).map(|i| five(&one, &two, [&inner[0], &inner[1]], i)).collect();
            let mut looks = vec![1.0 / 6.0, 0.5, 5.0 / 6.0];
            if j - i > 1 {
                let between = (2 * i + 1..2 * j).map(|k| (stops[k / 2] + stops[k.div_ceil(2)]) / 2.0);
                looks.extend(between.map(|v| (v - one.0) / (two.0 - one.0)));
            }
            let mut close = true;
            for part in looks {
                close = close && is_same_surface(&nets, part, &at(part)?, reach);
            }
            if close {
                steps.push(Step { from: one.0, to: two.0, nets });
            } else if j - i > 1 {
                let half = (i + j) / 2;
                open.push(((half, j), node(half, 1)?, two, depth));
                open.push(((i, half), one, node(half, 0)?, depth));
            } else if depth == DEEPEST {
                return Err(too_rough());
            } else {
                let v = (one.0 + two.0) / 2.0;
                let half: Node = (v, pose(v)?, speed(pose, v, (stops[i], stops[j]))?);
                open.push(((i, j), half.clone(), two, depth + 1));
                open.push(((i, j), one, half, depth + 1));
            }
        }
    }
    Ok(steps)
}

pub(crate) fn joined(steps: &[Step]) -> Result<Vec<Spline>> {
    let last = steps.last().ok_or_else(|| Error::broken("a motion without a step"))?;
    let (count, degree) = (last.nets.len(), last.nets[0].len() - 1);
    // Where the motion changes its speed at once the curves have a corner of their net
    let smooth = |pair: &[Step]| {
        (0..count).all(|i| {
            let ways = [
                (pair[0].nets[i][degree] - pair[0].nets[i][degree - 1]) / (pair[0].to - pair[0].from),
                (pair[1].nets[i][1] - pair[1].nets[i][0]) / (pair[1].to - pair[1].from),
            ];
            (ways[0] - ways[1]).length() <= 1e-6 * (ways[0].length() + ways[1].length()) + 1e-9
        })
    };
    let creases: Vec<bool> = steps.windows(2).map(|pair| !smooth(pair)).collect();
    let mut knots = vec![0.0; degree + 1];
    for (step, crease) in steps.iter().zip(&creases) {
        knots.extend(vec![step.to; if *crease { degree } else { degree - 1 }]);
    }
    knots.extend(vec![1.0; degree + 1]);
    let curve = |i: usize| {
        let mut points = vec![steps[0].nets[i][0]];
        for (k, step) in steps.iter().enumerate() {
            points.extend_from_slice(&step.nets[i][1..degree]);
            if creases.get(k).is_some_and(|crease| *crease) {
                points.push(step.nets[i][degree]);
            }
        }
        points.push(last.nets[i][degree]);
        let curve = Spline { degree, knots: knots.clone(), points, weights: Vec::new() };
        curve.check().map_err(|why| Error::broken(format!("the way of the outline: {why}")))?;
        Ok(curve)
    };
    (0..count).map(curve).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The plane of an outline along a circle of 10 mm that rises 5 mm, square to its axis.
    fn rising(v: f64) -> Result<Pose> {
        let (sin, cos) = (std::f64::consts::TAU * v).sin_cos();
        Ok(vec![Vec3::new(10.0 * cos, 10.0 * sin, 5.0 * v), Vec3::new(cos, sin, 0.0), Vec3::Z])
    }

    #[test]
    fn long_steps_stay_on_the_way() {
        let stops: Vec<f64> = (0..=500).map(|i| f64::from(i) / 500.0).collect();
        let curves = fewer(&rising, &stops, 2.0, 500).unwrap().unwrap();
        assert_eq!(curves.len(), 3);
        assert!(curves.iter().all(|curve| curve.degree == 5 && curve.points.len() < 500));
        for i in 0..=5000 {
            let v = f64::from(i) / 5000.0;
            let there = rising(v).unwrap();
            let off = |k: usize| (curves[k].point(v) - there[k]).length();
            // A plane that leans moves the outline along its way. That may be more, and is no other surface
            assert!(
                off(0) <= FOLLOW && 2.0 * off(1) <= 10.0 * FOLLOW && off(2) <= FOLLOW,
                "{v}: {} {}",
                off(0),
                off(1)
            );
        }
    }

    #[test]
    fn few_steps_stay_as_they_are() {
        assert!(fewer(&rising, &[0.0, 1.0], 2.0, MANY).unwrap().is_none());
        // Without long steps that are much fewer nothing is won
        assert!(fewer(&rising, &[0.0, 1.0], 2.0, MANY + 1).unwrap().is_some());
    }

    #[test]
    fn stops_lie_close_at_both_ends() {
        assert_eq!(graded(1), [0, 1]);
        assert_eq!(graded(2), [0, 1, 2]);
        assert_eq!(graded(7), [0, 1, 3, 4, 6, 7]);
        assert_eq!(graded(1010).last(), Some(&1010));
        assert!(graded(1010).windows(2).all(|two| two[0] < two[1]));
    }
}
