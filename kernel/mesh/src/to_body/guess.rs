// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! First guesses for a round surface through a flat patch and its neighbours.
//!
//! The flat sides between the circles of a turned surface are planes around a cone: the turn of their normals gives the
//! axis, and where the planes meet lies its tip. The corners seen from this axis then show the circle of a ring. Where a
//! mesh has no such rows, the bend of the skin at a place says where the axis can be.

use super::parts::Parts;
use super::round::{Kind, Round, ball, circle};
use super::small::axes;
use num::{Vec3, solve};

/// An axis: a place on it, and its direction.
type Line = (Vec3, Vec3);

/// So many neighbours of a patch are looked at.
const MOST: usize = 8;

/// The guesses for a patch, from the simplest kind on. `free` says which patches count.
pub fn guesses(parts: &Parts, patch: u32, free: &impl Fn(u32) -> bool) -> Vec<Round> {
    let all: Vec<u32> = parts.gentle(patch).filter(|&p| free(p)).collect();
    // A flat side has few neighbours, a face with roundings around it can have hundreds
    let beside: Vec<u32> = all.iter().step_by(all.len().div_ceil(MOST).max(1)).copied().collect();
    let mut found = Vec::new();
    let mut lines: Vec<Line> = Vec::new();
    let own = parts.normal(patch);
    for &other in &beside {
        let axis = own.cross(parts.normal(other));
        if axis.length() < 1e-4 {
            continue;
        }
        if let Some(round) = axis.unit().and_then(|axis| cylinder(parts, &[patch, other], axis)) {
            add_line(&mut lines, (round.at, round.axis));
            found.push(round);
        }
    }
    for (i, &one) in beside.iter().enumerate() {
        for &two in &beside[i + 1..] {
            if let Some(round) = cone(parts, patch, [one, two]) {
                let line = (round.at, round.axis);
                if add_line(&mut lines, line) {
                    found.push(round);
                }
            }
        }
    }
    let all: Vec<Vec3> = beside.iter().chain([&patch]).flat_map(|&p| parts.places(p)).collect();
    found.extend(ball(&all));
    for line in lines {
        rings(parts, patch, &beside, line, &mut found);
    }
    found.sort_by_key(|round| round.kind);
    found
}

/// Keeps a line that is not there yet.
fn add_line(lines: &mut Vec<Line>, (at, axis): Line) -> bool {
    let same = |(p, a): &Line| {
        let d = at - *p;
        a.cross(axis).length() < 1e-5 && (d - axis * d.dot(axis)).length() < 1e-5 * (1.0 + d.length())
    };
    let new = !lines.iter().any(same);
    if new {
        lines.push((at, axis));
    }
    new
}

/// The cylinder with this direction through the outermost corners of flat sides; what a cut has left in the middle of a
/// side does not lie on it.
fn cylinder(parts: &Parts, patches: &[u32], axis: Vec3) -> Option<Round> {
    let x = super::round::any_across(axis);
    let y = axis.cross(x);
    let ends = patches.iter().flat_map(|&patch| {
        let across = axis.cross(parts.normal(patch));
        let least =
            |sign: f64| parts.places(patch).min_by(|p, q| (sign * p.dot(across)).total_cmp(&(sign * q.dot(across))));
        [least(1.0), least(-1.0)]
    });
    let points: Vec<Vec3> = ends.flatten().collect();
    let first = *points.first()?;
    let flat: Vec<[f64; 2]> = points.iter().map(|p| [(*p - first).dot(x), (*p - first).dot(y)]).collect();
    let ([a, b], radius) = circle(&flat)?;
    Some(Round { kind: Kind::Cylinder, at: first + x * a + y * b, axis, radius, second: 0.0 })
}

/// The cone to which a patch and two neighbours belong, given from its tip.
fn cone(parts: &Parts, patch: u32, others: [u32; 2]) -> Option<Round> {
    let [n, a, b] = [patch, others[0], others[1]].map(|p| parts.normal(p));
    let axis = (a - n).cross(b - n);
    if axis.length() < 1e-9 {
        return None;
    }
    let axis = axis.unit()?;
    // The planes meet in the tip
    let middle = parts.middle(patch);
    let above = |p: u32| -parts.patches[p as usize].flat.above(middle);
    let rows = [n, a, b].map(|n| [n.x, n.y, n.z]);
    let [x, y, z] = solve(rows, [above(patch), above(others[0]), above(others[1])])?;
    let tip = middle + Vec3::new(x, y, z);
    let axis = if (middle - tip).dot(axis) < 0.0 { -axis } else { axis };
    let round = Round { kind: Kind::Cone, at: tip, axis, radius: 0.0, second: 0.0 };
    let slopes = parts.places(patch).map(|p| round.local(p)).map(|(_, far, height)| far.atan2(height));
    let second = slopes.fold(0.0, f64::max);
    let round = Round { second, ..round };
    round.is_sound().then_some(round)
}

/// The rings around an axis through the patch and the next row on either side.
fn rings(parts: &Parts, patch: u32, beside: &[u32], (at, axis): Line, found: &mut Vec<Round>) {
    let line = Round { kind: Kind::Cylinder, at, axis, radius: 1.0, second: 0.0 };
    let seen = |p: Vec3| {
        let (_, far, height) = line.local(p);
        [far, height]
    };
    let apart = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let mut own: Vec<[f64; 2]> = Vec::new();
    for p in parts.places(patch).map(seen) {
        if own.iter().all(|q| apart(p, *q) > 4.0 * parts.near) {
            own.push(p);
        }
    }
    let [one, two] = own[..] else { return };
    let mut thirds: Vec<[f64; 2]> = Vec::new();
    for p in beside.iter().flat_map(|&other| parts.places(other)).map(seen) {
        if [one, two].iter().chain(&thirds).all(|q| apart(p, *q) > 4.0 * parts.near) {
            thirds.push(p);
        }
    }
    for third in thirds {
        let Some(([far, height], tube)) = circle(&[one, two, third]) else { continue };
        let round = Round { kind: Kind::Ring, at: at + axis * height, axis, radius: far, second: tube };
        if round.is_sound() && far > 0.01 * tube {
            found.push(round);
        }
    }
}

/// The normals of a wall change along its axis less than this part, squared, of what they change around it.
const LEAN: f64 = 1e-3;
/// So many points are enough to guess a surface.
const SAMPLE: usize = 40;

/// Cylinders and cones whose triangles lie as they came. Their normals hardly change along the axis: over more and more
/// neighbours this says where it points.
pub fn walls(parts: &Parts, patch: u32, free: &impl Fn(u32) -> bool) -> Vec<Round> {
    let mut found = Vec::new();
    for steps in [1, 2, 4, 10, 30] {
        let around = parts.around(patch, steps, free);
        if around.len() < 4 {
            continue;
        }
        let mean = around.iter().fold(Vec3::ZERO, |sum, &p| sum + parts.normal(p)) / around.len() as f64;
        let mut m = [[0.0; 3]; 3];
        around.iter().for_each(|&p| super::small::add_square(&mut m, parts.normal(p) - mean, 1.0));
        // Along the axis they change least; for a few neighbours of a cylinder hardly less than along their own mean
        let [(small, least), (large, next), _] = axes(m);
        if small > LEAN * large && around.len() >= 12 {
            // Bent in both directions
            break;
        }
        let mut corners: Vec<u32> = around.iter().flat_map(|&p| parts.corners[p as usize].iter().copied()).collect();
        corners.sort_unstable();
        corners.dedup();
        let points: Vec<Vec3> = corners.iter().map(|&c| parts.point(c)).collect();
        let some: Vec<Vec3> = points.iter().step_by(points.len().div_ceil(SAMPLE)).copied().collect();
        let level = (least - mean * (mean.dot(least) / mean.dot(mean))).unit();
        for axis in [Some(least), Some(next), level].into_iter().flatten() {
            let x = super::round::any_across(axis);
            let y = axis.cross(x);
            let first = points[0];
            let flat: Vec<[f64; 2]> = some.iter().map(|p| [(*p - first).dot(x), (*p - first).dot(y)]).collect();
            let Some(([a, b], radius)) = circle(&flat) else { continue };
            let round = Round { kind: Kind::Cylinder, at: first + x * a + y * b, axis, radius, second: 0.0 };
            let within = |round: &Round| points.iter().all(|p| round.beside(*p).0.abs() <= 3.0 * parts.near);
            found.extend(round.near(&some).filter(within));
            found.extend(roof(parts, patch, &around, axis).and_then(|round| round.near(&some)).filter(within));
        }
    }
    found
}

/// The cone with this axis whose tip is the place nearest to the planes of all these patches.
fn roof(parts: &Parts, patch: u32, around: &[u32], axis: Vec3) -> Option<Round> {
    let middle = parts.middle(patch);
    let mut m = [[0.0; 3]; 3];
    let mut right = Vec3::ZERO;
    for &p in around {
        let flat = parts.patches[p as usize].flat;
        super::small::add_square(&mut m, flat.normal, 1.0);
        right = right - flat.normal * flat.above(middle);
    }
    let [x, y, z] = solve(m, [right.x, right.y, right.z])?;
    let tip = middle + Vec3::new(x, y, z);
    let axis = if (middle - tip).dot(axis) < 0.0 { -axis } else { axis };
    let lean = around.iter().map(|&p| parts.normal(p).dot(axis)).sum::<f64>() / around.len() as f64;
    let round = Round { kind: Kind::Cone, at: tip, axis, radius: 0.0, second: lean.abs().min(1.0).asin() };
    round.is_sound().then_some(round)
}

/// So many numbers has a skin of the third degree over a plane.
const TERMS: usize = 10;

/// Rings that bend at a patch as the skin does there. The circle around the axis has its middle, seen along the normal, on
/// the axis; what is left open is one angle.
pub fn bent_rings(parts: &Parts, patch: u32, free: &impl Fn(u32) -> bool) -> Vec<Round> {
    let mut corners: Vec<u32> =
        parts.around(patch, 2, free).iter().flat_map(|&p| parts.corners[p as usize].iter().copied()).collect();
    corners.sort_unstable();
    corners.dedup();
    if corners.len() < TERMS + 3 {
        return Vec::new();
    }
    let points: Vec<Vec3> = corners.iter().map(|&c| parts.point(c)).collect();
    let (middle, normal) = (parts.middle(patch), parts.normal(patch));
    let x = super::round::any_across(normal);
    let y = normal.cross(x);
    let size = points.iter().map(|p| (*p - middle).length()).fold(1e-9, f64::max);
    let (mut m, mut right) = ([[0.0; TERMS]; TERMS], [0.0; TERMS]);
    for p in &points {
        let d = (*p - middle) / size;
        let (u, v, w) = (d.dot(x), d.dot(y), d.dot(normal));
        let row = [1.0, u, v, u * u / 2.0, u * v, v * v / 2.0, u * u * u, u * u * v, u * v * v, v * v * v];
        for i in 0..TERMS {
            right[i] += row[i] * w;
            for j in 0..TERMS {
                m[i][j] += row[i] * row[j];
            }
        }
    }
    let Some(skin) = solve(m, right) else { return Vec::new() };
    let Some(up) = (normal - x * skin[1] - y * skin[2]).unit() else { return Vec::new() };
    let place = middle + normal * (skin[0] * size);
    // The bends along the two main directions, in 1/mm
    let bends = axes([[skin[3], skin[4], 0.0], [skin[4], skin[5], 0.0], [0.0, 0.0, 1e30]]);
    let bends = [bends[0], bends[1]].map(|(bend, way)| (bend / size, x * way.x + y * way.y));
    let mut best: Vec<(f64, Round)> = Vec::new();
    for [(tube, way), (other, _)] in [[bends[0], bends[1]], [bends[1], bends[0]]] {
        if tube.abs() < 1e-6 / size || other.abs() < 1e-3 * tube.abs() {
            continue;
        }
        let (on_axis, in_tube) = (place + up / other, place + up / tube);
        for step in 0..12 {
            let (sin, cos) = (f64::from(step) * std::f64::consts::PI / 12.0).sin_cos();
            let Some(axis) = (way * cos + up * sin).unit() else { continue };
            let at = on_axis + axis * (in_tube - on_axis).dot(axis);
            let radius = (in_tube - at).length();
            let round = Round { kind: Kind::Ring, at, axis, radius, second: 1.0 / tube.abs() };
            let far = points.iter().map(|p| round.beside(*p).0.powi(2)).sum::<f64>();
            if round.is_sound() && far.is_finite() {
                best.push((far, round));
            }
        }
    }
    best.sort_by(|a, b| a.0.total_cmp(&b.0));
    best.truncate(3);
    let near = |(_, round): (f64, Round)| round.near(&points);
    let within = |round: &Round| points.iter().all(|p| round.beside(*p).0.abs() <= 3.0 * parts.near);
    best.into_iter().filter_map(near).filter(within).collect()
}
