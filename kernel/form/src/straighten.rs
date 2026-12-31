// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Making parts of a cage regular: flat, straight, cylindrical, round, smooth, evenly spaced, and a rim along a curve.

use crate::cage::{Cage, edge};
use crate::pull::chosen_points;
use geom::{Frame, Segment};
use num::{Error, Result, Vec3, solve};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;

/// The most rounds of `smoothen`.
const MOST_ROUNDS: u32 = 10_000;
/// The pass-band frequency of Taubin's two steps, see `smoothen`.
const PASS: f64 = 0.1;
/// Two directions that differ less than this in their eigenvalues are not told apart.
const SAME: f64 = 1e-9;
/// How near the ends of the pieces of a curve have to meet, in millimetres.
const JOINED: f64 = 1e-6;

/// The plane onto which `flatten` puts points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Onto {
    /// The plane through the origin of the frame with the normal z.
    Plane(Frame),
    /// The least-squares plane of the chosen points.
    Fit,
}

/// The line onto which `straighten` puts points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Straight {
    /// Through this point (millimetres) in this direction.
    Through {
        /// A point of the line.
        origin: Vec3,
        /// Its direction, of any length above 0.
        direction: Vec3,
    },
    /// The least-squares line of the chosen points.
    Fit,
}

/// The eigenvalues of a symmetric 3 by 3 matrix, the smallest first, and their directions of length 1, by the rotations
/// of C. Jacobi (1846).
pub(crate) fn eigen(mut a: [[f64; 3]; 3]) -> ([f64; 3], [Vec3; 3]) {
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..30 {
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            if a[p][q] == 0.0 {
                continue;
            }
            let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
            let t = theta.signum() / (theta.abs() + theta.hypot(1.0));
            let c = 1.0 / t.hypot(1.0);
            let s = t * c;
            for row in a.iter_mut().chain(v.iter_mut()) {
                (row[p], row[q]) = (c * row[p] - s * row[q], s * row[p] + c * row[q]);
            }
            let (first, second) = (a[p], a[q]);
            for k in 0..3 {
                a[p][k] = c * first[k] - s * second[k];
                a[q][k] = s * first[k] + c * second[k];
            }
        }
    }
    let mut all: [(f64, Vec3); 3] = std::array::from_fn(|i| (a[i][i], Vec3::new(v[0][i], v[1][i], v[2][i])));
    all.sort_by(|x, y| x.0.total_cmp(&y.0));
    (all.map(|x| x.0), all.map(|x| x.1))
}

/// The middle of the points and the eigen directions of their spread.
fn spread(points: &[Vec3]) -> (Vec3, [f64; 3], [Vec3; 3]) {
    let first = points[0];
    let sum = points.iter().fold(Vec3::ZERO, |s, p| s + (*p - first));
    let middle = first + sum / points.len() as f64;
    let mut matrix = [[0.0; 3]; 3];
    for p in points {
        let d = *p - middle;
        let d = [d.x, d.y, d.z];
        for i in 0..3 {
            for j in 0..3 {
                matrix[i][j] += d[i] * d[j];
            }
        }
    }
    let (values, vectors) = eigen(matrix);
    (middle, values, vectors)
}

/// The middle and the normal of the least-squares plane of the points.
fn best_plane(points: &[Vec3]) -> Result<(Vec3, Vec3)> {
    if points.len() < 3 {
        return Err(Error::refused("a plane is fitted to three points or more"));
    }
    let (middle, values, vectors) = spread(points);
    if !(values[1] > SAME * values[2]) {
        return Err(Error::refused("the chosen points lie on one line or in one place: they settle no plane"));
    }
    if values[1] - values[0] <= SAME * values[2] {
        return Err(Error::refused("no single plane fits the chosen points best"));
    }
    Ok((middle, vectors[0]))
}

fn places(cage: &Cage, points: &[u32]) -> Vec<Vec3> {
    points.iter().map(|i| cage.points[*i as usize]).collect()
}

/// The cage with the chosen points put straight onto a plane. Numbers, creases and corners stay. With `Onto::Fit`,
/// refused when the points settle no plane.
pub fn flatten(cage: &Cage, points: &[u32], onto: Onto) -> Result<Cage> {
    let chosen: Vec<u32> = chosen_points(cage, points)?.into_iter().collect();
    let (origin, normal) = match onto {
        Onto::Plane(frame) => {
            let normal = frame.z.unit().ok_or_else(|| Error::refused("the plane has no normal"))?;
            (frame.origin, normal)
        }
        Onto::Fit => best_plane(&places(cage, &chosen))?,
    };
    let mut result = cage.clone();
    for &i in &chosen {
        let p = cage.points[i as usize];
        result.points[i as usize] = p - normal * (p - origin).dot(normal);
    }
    result.check()?;
    Ok(result)
}

/// The cage with the chosen points put straight onto a line. With `even`, they are also spaced evenly between the
/// outermost two of them, in the order in which they lie along the line (by number where two lie together).
pub fn straighten(cage: &Cage, points: &[u32], line: Straight, even: bool) -> Result<Cage> {
    let chosen: Vec<u32> = chosen_points(cage, points)?.into_iter().collect();
    let (origin, direction) = match line {
        Straight::Through { origin, direction } => {
            let direction = direction.unit().ok_or_else(|| Error::refused("the line has no direction"))?;
            (origin, direction)
        }
        Straight::Fit => {
            if chosen.len() < 2 {
                return Err(Error::refused("a line is fitted to two points or more"));
            }
            let (middle, values, vectors) = spread(&places(cage, &chosen));
            if !(values[2] > 0.0 && values[2] - values[1] > SAME * values[2]) {
                return Err(Error::refused("no single line fits the chosen points best"));
            }
            (middle, vectors[2])
        }
    };
    let mut along: Vec<(f64, u32)> =
        chosen.iter().map(|&i| ((cage.points[i as usize] - origin).dot(direction), i)).collect();
    if even {
        along.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let (first, last) = (along[0].0, along[along.len() - 1].0);
        let steps = along.len().saturating_sub(1).max(1) as f64;
        for (k, item) in along.iter_mut().enumerate() {
            item.0 = first + (last - first) * (k as f64 / steps);
        }
    }
    let mut result = cage.clone();
    for (t, i) in along {
        result.points[i as usize] = origin + direction * t;
    }
    result.check()?;
    Ok(result)
}

/// The cage with the chosen points moved straight away from or towards the z axis of `axis`, to `radius`
/// millimetres from it, or to the mean of their distances when no radius is given. A point on the axis is refused.
pub fn cylindrify(cage: &Cage, points: &[u32], axis: &Frame, radius: Option<f64>) -> Result<Cage> {
    let chosen = chosen_points(cage, points)?;
    let along = axis.z.unit().ok_or_else(|| Error::refused("the axis has no direction"))?;
    if radius.is_some_and(|r| !(r > 0.0 && r.is_finite())) {
        return Err(Error::refused("a radius has to be above 0 and finite"));
    }
    let mut parts = Vec::new();
    for &i in &chosen {
        let d = cage.points[i as usize] - axis.origin;
        let foot = along * d.dot(along);
        let out = d - foot;
        let far = out.length();
        if !(far > 1e-12 * d.length()) {
            return Err(Error::refused(format!("point {i} lies on the axis")));
        }
        parts.push((i, foot, out / far, far));
    }
    let radius = radius.unwrap_or_else(|| parts.iter().map(|p| p.3).sum::<f64>() / parts.len() as f64);
    let mut result = cage.clone();
    for (i, foot, out, _) in parts {
        result.points[i as usize] = axis.origin + foot + out * radius;
    }
    result.check()?;
    Ok(result)
}

/// The cage with the points of a loop, given in their order around it, put onto a circle at even angles. The plane is
/// the least-squares plane, the circle the least-squares circle in it (I. Kåsa, 1976), and the first angle is the one
/// that moves the points least in angle.
pub fn round_loop(cage: &Cage, points: &[u32]) -> Result<Cage> {
    let chosen = chosen_points(cage, points)?;
    if chosen.len() != points.len() {
        return Err(Error::refused("a loop names a point twice"));
    }
    let at = places(cage, points);
    let (middle, normal) = best_plane(&at)?;
    let x = at.iter().map(|p| *p - middle).map(|d| d - normal * d.dot(normal));
    let x = x.max_by(|a, b| a.length().total_cmp(&b.length())).and_then(Vec3::unit);
    let x = x.ok_or_else(|| Error::refused("the loop has no size"))?;
    let y = normal.cross(x);
    let flat: Vec<[f64; 2]> = at.iter().map(|p| [(*p - middle).dot(x), (*p - middle).dot(y)]).collect();
    // x² + y² = 2 a x + 2 b y + c, least squares
    let mut matrix = [[0.0; 3]; 3];
    let mut right = [0.0; 3];
    for [u, v] in &flat {
        let row = [2.0 * u, 2.0 * v, 1.0];
        for i in 0..3 {
            for j in 0..3 {
                matrix[i][j] += row[i] * row[j];
            }
            right[i] += row[i] * (u * u + v * v);
        }
    }
    let [a, b, c] = solve(matrix, right).ok_or_else(|| Error::refused("the loop settles no circle"))?;
    let radius = (c + a * a + b * b).sqrt();
    if !(radius > 0.0 && radius.is_finite()) {
        return Err(Error::refused("the loop settles no circle"));
    }
    let n = flat.len();
    let area: f64 = (0..n).map(|i| flat[i][0] * flat[(i + 1) % n][1] - flat[i][1] * flat[(i + 1) % n][0]).sum();
    if area.abs() <= SAME * radius * radius {
        return Err(Error::refused("the loop does not go around: its points are not in their order"));
    }
    let turn = area.signum() * TAU / n as f64;
    // The mean of what is left of each angle after its step
    let (mut sin, mut cos) = (0.0, 0.0);
    for (i, [u, v]) in flat.iter().enumerate() {
        let rest = (v - b).atan2(u - a) - turn * i as f64;
        sin += rest.sin();
        cos += rest.cos();
    }
    let first = sin.atan2(cos);
    let centre = middle + x * a + y * b;
    let mut result = cage.clone();
    for (i, &p) in points.iter().enumerate() {
        let angle = first + turn * i as f64;
        result.points[p as usize] = centre + (x * angle.cos() + y * angle.sin()) * radius;
    }
    result.check()?;
    Ok(result)
}

/// The cage with the chosen points smoothed: in each of the `rounds` all of them at once go the part `strength`
/// (above 0, at most 1) of the way to the mean of their neighbours. A point of the rim of an open cage looks at its
/// neighbours on the rim only. With `keep_volume` each round is followed by a step the other way, a little longer
/// (G. Taubin, 1995, pass band 0.1), so that the body hardly shrinks. Points that are not chosen stay.
pub fn smoothen(cage: &Cage, points: &[u32], strength: f64, rounds: u32, keep_volume: bool) -> Result<Cage> {
    let chosen = chosen_points(cage, points)?;
    if !(strength > 0.0 && strength <= 1.0) {
        return Err(Error::refused("the strength of smoothing is above 0 and at most 1"));
    }
    if rounds == 0 {
        return Err(Error::refused("smoothing needs at least one round"));
    }
    if rounds > MOST_ROUNDS {
        return Err(Error::limit(format!("more than {MOST_ROUNDS} rounds of smoothing")));
    }
    let mut all: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut rim: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for ([a, b], faces) in cage.edge_faces() {
        for (from, to) in [(a, b), (b, a)] {
            all.entry(from).or_default().push(to);
            if faces.len() == 1 {
                rim.entry(from).or_default().push(to);
            }
        }
    }
    let back = strength / (PASS * strength - 1.0);
    let steps: &[f64] = if keep_volume { &[strength, back] } else { &[strength] };
    let mut result = cage.clone();
    for _ in 0..rounds {
        for &factor in steps {
            let old = result.points.clone();
            for &i in &chosen {
                let near = rim.get(&i).unwrap_or(&all[&i]);
                let p = old[i as usize];
                let sum = near.iter().fold(Vec3::ZERO, |s, j| s + (old[*j as usize] - p));
                result.points[i as usize] = p + sum * (factor / near.len() as f64);
            }
        }
    }
    result.check()?;
    Ok(result)
}

/// The cage with the points of a chain spaced evenly along the straight ways between them. A chain that ends with its
/// first point is closed: that point stays, the others are spaced around. Else both ends stay. The points between move
/// along the old chain, so its corners are cut.
pub fn even_spacing(cage: &Cage, chain: &[u32]) -> Result<Cage> {
    let chosen = chosen_points(cage, chain)?;
    let closed = chain.len() > 1 && chain.first() == chain.last();
    if chain.len() < 3 {
        return Err(Error::refused("a chain to space evenly has three points or more"));
    }
    if chosen.len() + usize::from(closed) != chain.len() {
        return Err(Error::refused("a chain names a point twice"));
    }
    let at = places(cage, chain);
    let mut lengths = vec![0.0];
    for pair in at.windows(2) {
        lengths.push(lengths[lengths.len() - 1] + (pair[1] - pair[0]).length());
    }
    let whole = lengths[lengths.len() - 1];
    if !(whole > 0.0) {
        return Err(Error::refused("the chain has no length"));
    }
    let mut result = cage.clone();
    let steps = chain.len() - 1;
    for k in 1..steps {
        let want = whole * k as f64 / steps as f64;
        let after = lengths.partition_point(|l| *l < want).clamp(1, steps);
        let span = lengths[after] - lengths[after - 1];
        let share = if span > 0.0 { (want - lengths[after - 1]) / span } else { 0.0 };
        result.points[chain[k] as usize] = at[after - 1] + (at[after] - at[after - 1]) * share;
    }
    result.check()?;
    Ok(result)
}

/// `count` places at even lengths on a chain of pieces; for a closed chain the end is not repeated.
fn along_curve(curve: &[Segment], count: usize, closed: bool) -> Result<Vec<Vec3>> {
    let lengths: Vec<f64> = curve.iter().map(Segment::length).collect();
    let whole: f64 = lengths.iter().sum();
    let steps = if closed { count } else { count - 1 };
    (0..count)
        .map(|k| {
            let mut want = whole * k as f64 / steps as f64;
            let mut piece = 0;
            while piece + 1 < curve.len() && want > lengths[piece] {
                want -= lengths[piece];
                piece += 1;
            }
            Ok(curve[piece].curve.point(curve[piece].at_length(want.min(lengths[piece]))?))
        })
        .collect()
}

/// The cage with the points of a rim moved so that the smooth border goes through evenly spaced places of a curve.
///
/// `rim` names rim points in their order, each joined to the next by an edge of the rim; a chain that ends with its
/// first point is a whole closed rim and needs a closed curve. The first point goes to the start of the curve. The
/// curve is one piece or several that follow each other (millimetres).
///
/// The border is the cubic spline of the rim points alone, so its place at a point b with the rim neighbours a and c is
/// (a + 4b + c) / 6; a point that is a sharp corner for ever, or where a sharp edge from inside ends, lies on the border
/// itself. At an end of an open chain the neighbour outside of the chain stays where it is. Between the places the border
/// follows the curve as a cubic spline does, not exactly. Points with a finite sharpness, and those where an edge of
/// finite sharpness from inside ends, are refused.
pub fn match_rim(cage: &Cage, rim: &[u32], curve: &[Segment]) -> Result<Cage> {
    let chosen = chosen_points(cage, rim)?;
    let closed = rim.len() > 1 && rim.first() == rim.last();
    let points = &rim[..rim.len() - usize::from(closed)];
    if points.len() < if closed { 3 } else { 2 } || chosen.len() != points.len() {
        return Err(Error::refused("a rim chain has two points or more, three when closed, and names none twice"));
    }
    let mut beside: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    let edges = cage.edge_faces();
    for (&[a, b], _) in edges.iter().filter(|(_, faces)| faces.len() == 1) {
        beside.entry(a).or_default().insert(b);
        beside.entry(b).or_default().insert(a);
    }
    if let Some(pair) = rim.windows(2).find(|w| edges.get(&edge(w[0], w[1])).map_or(0, Vec::len) != 1) {
        return Err(Error::refused(format!("the edge {}-{} is not at the rim", pair[0], pair[1])));
    }
    if let Some(p) = points.iter().find(|p| cage.corners.get(p).is_some_and(|s| s.is_finite())) {
        return Err(Error::refused(format!("point {p} has a finite sharpness: its place on the border is not known")));
    }
    if curve.is_empty() {
        return Err(Error::refused("no curve is given"));
    }
    if curve.iter().any(|s| !(s.start_point().is_finite() && s.end_point().is_finite() && s.length() > 0.0)) {
        return Err(Error::refused("a piece of the curve has no length"));
    }
    if curve.windows(2).any(|w| (w[0].end_point() - w[1].start_point()).length() > JOINED) {
        return Err(Error::refused("the pieces of the curve do not follow each other"));
    }
    let round = (curve[0].start_point() - curve[curve.len() - 1].end_point()).length() <= JOINED;
    if closed && !round {
        return Err(Error::refused("a closed rim needs a closed curve"));
    }
    // A sharp edge from inside that ends at a rim point holds the border there
    let mut held: BTreeSet<u32> = cage.corners.keys().copied().collect();
    for (ends, &sharpness) in &cage.creases {
        if edges.get(ends).map_or(0, Vec::len) != 2 {
            continue;
        }
        for &p in ends.iter().filter(|p| points.contains(p) && beside.contains_key(p)) {
            if sharpness.is_finite() {
                return Err(Error::refused(format!(
                    "a sharp edge of finite sharpness ends at point {p}: its place on the border is not known"
                )));
            }
            held.insert(p);
        }
    }
    let targets = along_curve(curve, points.len(), closed)?;
    let n = points.len();
    let neighbours = |k: usize| -> Option<[u32; 2]> {
        let p = points[k];
        if held.contains(&p) {
            return None;
        }
        let mut near = beside.get(&p)?.iter().copied();
        Some([near.next()?, near.next()?])
    };
    let mut result = cage.clone();
    // Each equation has 4/6 on its own point and 2/6 on the others: the sweeps gain a binary digit each at least
    for _ in 0..100 {
        for k in 0..n {
            result.points[points[k] as usize] = match neighbours(k) {
                Some([a, b]) => (targets[k] * 6.0 - result.points[a as usize] - result.points[b as usize]) / 4.0,
                None => targets[k],
            };
        }
    }
    result.check()?;
    Ok(result)
}
