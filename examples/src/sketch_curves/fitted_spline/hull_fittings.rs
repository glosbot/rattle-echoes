// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What is built into the boat of `hull.rs` besides its frames and gunwale: planking, floor boards, benches and stand.

use super::hull::{LENGTH, STATIONS, THICK, half};
use super::through;
use crate::draw::{arrow, at, block, line, together};
use echoes_kernel::{Body, Result, Shapes, Vec3, curve::Segment, sketch};

/// How far out a curve of a frame is at a height, found by halving.
fn out_at(curve: &Segment, height: f64) -> f64 {
    let (mut low, mut high) = (curve.start, curve.end);
    for _ in 0..60 {
        let middle = (low + high) / 2.0;
        if curve.curve.point(middle).y < height { low = middle } else { high = middle }
    }
    curve.curve.point(low).x
}

/// The cross section of the planking at one frame: a band just outside the frame, from the keel to the deck edge.
pub(super) fn planking(width: f64, depth: f64, flare: f64) -> Result<sketch::Border> {
    let ways = half(width, depth, flare).1;
    let curve = |out: f64, down: f64| {
        let points = [
            at(2.0, -down),
            at(0.55 * width + out, 0.12 * depth - 0.7 - down),
            at(0.92 * width + out, 0.48 * depth - 0.3 - down / 3.0),
            at(width + out, depth),
        ];
        through(&points, false, &ways)
    };
    let (inner, outer) = (curve(0.8, 0.2)?, curve(2.2, 1.6)?);
    let top = line(inner.end_point(), outer.end_point())?;
    let bottom = line(outer.start_point(), inner.start_point())?;
    let back = Segment { start: outer.end, end: outer.start, ..outer };
    Ok(vec![(0, inner), (1, top), (2, back), (3, bottom)])
}

/// The closed curve of the deck edge seen from above (x along the boat), inwards by `inset`, with the directions at the
/// stern and the bow.
pub(super) fn deck(beam: f64, inset: f64, bow: f64) -> (Vec<Vec3>, Vec<Option<Vec3>>) {
    let side: Vec<Vec3> = STATIONS.iter().map(|&(x, half)| at(x + THICK / 2.0, half * beam - inset)).collect();
    let mut points = vec![at(inset, 0.0)];
    points.extend(side.iter().map(|p| at(p.x, -p.y)));
    points.push(at(LENGTH - inset * 1.4, 0.0));
    points.extend(side.iter().rev());
    let mut ways = vec![None; points.len()];
    ways[0] = Some(-Vec3::Y);
    // The curve comes to the bow from the right side and leaves it on the left.
    ways[1 + side.len()] = Some(Vec3::new(bow.cos(), bow.sin(), 0.0));
    (points, ways)
}

/// Three strips along the boat that lie on the flat floor of the frames.
pub(super) fn floor_boards(shapes: &mut Shapes, floor: f64, beam: f64) -> Result<Body> {
    let mut boards = Vec::new();
    for (from, to) in [(-7.5, -3.0), (-2.2, 2.2), (3.0, 7.5)] {
        let low = Vec3::new(14.0, from * beam, floor);
        boards.push(block(shapes, low, Vec3::new(145.0, to * beam, floor + 1.5))?);
    }
    together(&boards)
}

/// Three benches. Each leans on the front of a frame and ends just inside the narrower of the two frames beside it.
pub(super) fn benches(shapes: &mut Shapes, stations: &[f64], inner: &[Segment], height: f64) -> Result<Body> {
    let mut benches = Vec::new();
    for number in [1, 3, 5] {
        let from = stations[number] + THICK;
        let share = |x: f64| (x - stations[number]) / (stations[number + 1] - stations[number]);
        let (here, next) = (out_at(&inner[number], height), out_at(&inner[number + 1], height));
        let width = (here + (next - here) * share(from)).min(here + (next - here) * share(from + 10.0)) - 0.6;
        let low = Vec3::new(from, -width, height);
        benches.push(block(shapes, low, Vec3::new(from + 10.0, width, height + 2.0))?);
    }
    together(&benches)
}

/// Two keel blocks on a base board. Each block reaches up to the lowest place of the keel above it.
pub(super) fn stand(shapes: &mut Shapes, keel: &Segment) -> Result<Body> {
    let low = |from: f64, to: f64| {
        let points = (0..=2000).map(|i| keel.curve.point(keel.start + (keel.end - keel.start) * f64::from(i) / 2000.0));
        points.filter(|p| p.x >= from && p.x <= to).map(|p| p.y).fold(0.0, f64::min)
    };
    let mut parts = vec![block(shapes, Vec3::new(22.0, -18.0, -19.0), Vec3::new(134.0, 18.0, -15.0))?];
    for x in [32.0, 112.0] {
        let top = low(x, x + 9.0);
        parts.push(block(shapes, Vec3::new(x, -9.0, -15.0), Vec3::new(x + 9.0, 9.0, top))?);
    }
    echoes_kernel::join(shapes, &[&parts[0], &parts[1], &parts[2]])
}

/// The two directions of the gunwale, as arrows just above the wood.
pub(super) fn bow_and_stern_arrows(shapes: &mut Shapes, height: f64, bow: f64) -> Result<Body> {
    let lift = Vec3::Z * height;
    let tip = Vec3::new(LENGTH, 0.0, 0.0) + lift;
    let ahead = Vec3::new(bow.cos(), bow.sin(), 0.0);
    let pointers = [arrow(shapes, tip, tip + ahead * 30.0, 1.8)?, arrow(shapes, lift, lift - Vec3::Y * 30.0, 1.8)?];
    together(&pointers)
}
