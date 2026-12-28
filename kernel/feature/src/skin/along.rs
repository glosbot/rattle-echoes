// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The lines of a loft that run from section to section, piecewise of degree 3 with a known direction at every stop.

use num::Vec3;

/// A point of a line, and how it moves there per unit of v.
pub(super) type Pose = (Vec3, Vec3);

/// The line through points at their places. In each point it has the direction of the parabola through the point and its
/// two neighbours, at the ends that of the parabola through the last three points: so do Fusion's lofts, right to
/// 1e-12 mm. Two points give a line. `around` leads it back to the first point at the last place.
pub(super) fn across(points: &[Vec3], places: &[f64], around: bool) -> Vec<Pose> {
    let count = places.len();
    let at = |i: usize| points[i % points.len()];
    let step = |i: usize| places[i + 1] - places[i];
    let slope = |i: usize| (at(i + 1) - at(i)) / step(i);
    if count == 2 {
        return vec![(at(0), slope(0)), (at(1), slope(0))];
    }
    let between = |one: usize, two: usize| (slope(one) * step(two) + slope(two) * step(one)) / (step(one) + step(two));
    let mut ways: Vec<Vec3> = (1..count - 1).map(|i| between(i - 1, i)).collect();
    let (first, last) = if around {
        (between(count - 2, 0), between(count - 2, 0))
    } else {
        (slope(0) * 2.0 - ways[0], slope(count - 2) * 2.0 - ways[count - 3])
    };
    ways.insert(0, first);
    ways.push(last);
    ways.into_iter().enumerate().map(|(i, way)| (at(i), way)).collect()
}

/// The same for a line that comes from another one and goes over into a third one, as those of a closed loft do whose
/// outline comes back turned: `before` and `behind` are the points of those lines one section further.
pub(super) fn passing(points: &[Vec3], places: &[f64], before: Vec3, behind: Vec3) -> Vec<Pose> {
    let last = places.len() - 1;
    let long = places[last] - places[0];
    let points: Vec<Vec3> = [before].into_iter().chain(points.iter().copied()).chain([behind]).collect();
    let mut wide = vec![places[last - 1] - long];
    wide.extend_from_slice(places);
    wide.push(places[1] + long);
    across(&points, &wide, false)[1..=last + 1].to_vec()
}

/// Lengths of a path that rise from place to place, as evenly as the lines of the loft run. They never go back.
/// `around` a closed path the last length is the whole one, and the start is reached as fast as it is left.
pub(super) fn paced(lengths: &[f64], places: &[f64], around: bool) -> Vec<Pose> {
    let points: Vec<Vec3> = lengths.iter().map(|&length| Vec3::X * length).collect();
    let last = lengths.len() - 1;
    let mut poses = if around && last > 1 {
        let whole = points[last];
        passing(&points, places, points[last - 1] - whole, points[1] + whole)
    } else {
        across(&points, places, false)
    };
    let slope = |i: usize| (lengths[i + 1] - lengths[i]) / (places[i + 1] - places[i]);
    for (i, pose) in poses.iter_mut().enumerate() {
        // Up to three times the slope beside it a curve of degree 3 only rises
        let before = if i > 0 { slope(i - 1) } else { f64::INFINITY };
        let behind = if i + 1 < places.len() { slope(i) } else { f64::INFINITY };
        pose.1.x = pose.1.x.clamp(0.0, 3.0 * before.min(behind));
    }
    if around {
        let least = poses[0].1.x.min(poses[last].1.x);
        (poses[0].1.x, poses[last].1.x) = (least, least);
    }
    poses
}

/// The line between its stops.
pub(super) fn between(poses: &[Pose], places: &[f64], v: f64) -> Pose {
    let next = places.partition_point(|&place| place <= v).clamp(1, places.len() - 1);
    let (from, to) = (places[next - 1], places[next]);
    let ((a, leave), (b, enter)) = (poses[next - 1], poses[next]);
    let long = to - from;
    let t = (v - from) / long;
    let way = b - a;
    let (leave, enter) = (leave * long, enter * long);
    let bend = leave + enter - way * 2.0;
    let turn = way * 3.0 - leave * 2.0 - enter;
    (a + (leave + (turn + bend * t) * t) * t, (leave + (turn * 2.0 + bend * (3.0 * t)) * t) / long)
}

/// The control points and the knots of the line through stops at places.
pub(super) fn net(poses: &[Pose], places: &[f64]) -> (Vec<Vec3>, Vec<f64>) {
    let last = places.len() - 1;
    let mut controls = vec![poses[0].0];
    let mut knots = vec![places[0]; 4];
    for i in 0..last {
        let third = (places[i + 1] - places[i]) / 3.0;
        controls.push(poses[i].0 + poses[i].1 * third);
        controls.push(poses[i + 1].0 - poses[i + 1].1 * third);
        if i + 1 < last {
            knots.extend([places[i + 1]; 2]);
        }
    }
    controls.push(poses[last].0);
    knots.extend([places[last]; 4]);
    (controls, knots)
}
