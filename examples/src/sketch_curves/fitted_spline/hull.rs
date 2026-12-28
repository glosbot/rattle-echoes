// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The frames of a model boat: each frame and the gunwale are splines through points, with directions where the shape
//! has to run a certain way.

use super::hull_fittings::{benches, bow_and_stern_arrows, deck, floor_boards, planking, stand};
use super::{miss, placed, put, through, wire};
use crate::draw::{arrow, at, dots, level, raise, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::Segment,
    sketch::{CurveKind, Drawing, areas},
    solid::{Loft, Section, loft},
};

pub(super) const EXAMPLE: Example = Example {
    key: "hull",
    name: "Frames of a model boat",
    about: "A small boat hull on its stand, planked on the far side only, so that one sees inside. Each frame is made of \
            splines through a few points, with a direction where the curve has to run a certain way. The gunwale is one \
            closed spline with a direction at bow and stern.",
    look_at: "Above the boat are the frame curves drawn over each other, as boat builders draw them, with their points \
              and the given directions. Turn the arrows at the bow or at the deck edge and watch the curves follow.",
    variants: &["closed with a given direction", "open with directions at any point"],
    settings: &[
        Setting::angle("flare", "Lean of a frame at the deck edge", 8.0, -12.0, 30.0),
        Setting::angle("bow", "Direction at the bow, from the middle line", 65.0, 35.0, 90.0),
        Setting::length("depth", "Depth of the hull", 40.0, 30.0, 48.0),
        Setting::factor("beam", "Width of the hull", 1.0, 0.8, 1.25),
    ],
    build,
};

/// Where the frames stand along the boat, and half their width at the deck.
pub(super) const STATIONS: [(f64, f64); 7] =
    [(14.0, 21.0), (34.0, 28.0), (56.0, 33.0), (78.0, 36.0), (100.0, 34.0), (122.0, 29.0), (142.0, 20.0)];
/// The length of the deck, the thickness of a frame, the width of the wood of frame and gunwale, and the height of the
/// floor above the keel.
pub(super) const LENGTH: f64 = 176.0;
pub(super) const THICK: f64 = 3.0;
const WOOD: f64 = 4.5;
const FLOOR: f64 = 6.0;

/// The outer curve of the right half of a frame, in its own plane (x across, y up): the points and the directions.
pub(super) fn half(width: f64, depth: f64, flare: f64) -> ([Vec3; 4], [Option<Vec3>; 4]) {
    let points = [at(0.0, 0.0), at(0.55 * width, 0.12 * depth), at(0.92 * width, 0.48 * depth), at(width, depth)];
    let lean = Vec3::new(flare.sin(), flare.cos(), 0.0);
    (points, [Some(Vec3::X), None, None, Some(lean)])
}

/// The U of one frame: outer and inner curve of both halves, the floor and the two tops. Returns the outer and the inner
/// curve of the right half.
fn frame_outline(sketch: &mut Drawing, width: f64, depth: f64, flare: f64) -> Result<[Segment; 2]> {
    let (outer, ways) = half(width, depth, flare);
    let inner = [at(0.4 * width, FLOOR), at(0.92 * width - WOOD, 0.48 * depth + 1.8), at(width - WOOD, depth)];
    let inner_ways = [Some(Vec3::X), None, ways[3]];
    let mirror = |p: Vec3| Vec3::new(-p.x, p.y, 0.0);
    let right = [through(&outer, false, &ways)?, through(&inner, false, &inner_ways)?];
    // The points and directions of the left half are those of the right one, mirrored. It sets off the other way.
    let left = [
        through(&outer.map(mirror), false, &ways.map(|way| way.map(mirror)))?,
        through(&inner.map(mirror), false, &inner_ways.map(|way| way.map(mirror)))?,
    ];
    let keel = sketch.point(outer[0]);
    let floor = [inner[0], mirror(inner[0])].map(|p| sketch.point(p));
    for (side, curves) in [right.clone(), left].into_iter().enumerate() {
        let tops = curves.clone().map(|curve| sketch.point(curve.end_point()));
        let [outside, inside] = curves;
        put(sketch, CurveKind::Exact { curve: outside, start: keel, end: tops[0] });
        put(sketch, CurveKind::Exact { curve: inside, start: floor[side], end: tops[1] });
        put(sketch, CurveKind::Line { start: tops[0], end: tops[1] });
    }
    put(sketch, CurveKind::Line { start: floor[0], end: floor[1] });
    Ok(right)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (flare, bow) = (values.angle("flare")?, values.angle("bow")?);
    let (depth, beam) = (values.number("depth")?, values.number("beam")?);

    stage.step("Frames", "Seven open frames, each of splines with directions, mirrored, with a flat floor.");
    let mut frames = Vec::new();
    let mut inner = Vec::new();
    let mut bands = Vec::new();
    let mut bare = Vec::new();
    let mut shown_points = Vec::new();
    let mut largest = 0.0f64;
    // The frame curves over each other, seen from the front, above the model.
    let aside = |p: Vec3| Vec3::new(2.0 * p.x + 88.0, 0.0, 2.0 * p.y + 78.0);
    for (number, &(x, width)) in STATIONS.iter().enumerate() {
        let width = width * beam;
        let mut sketch = Drawing::default();
        let [outside, inside] = frame_outline(&mut sketch, width, depth, flare)?;
        let area = areas(&sketch)?.into_iter().next().ok_or_else(|| Error::broken("a frame is not closed"))?;
        let upright = Frame { origin: Vec3::X * x, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
        frames.push(raise(&mut stage.shapes, &upright, &area.borders, THICK)?);
        let (points, _) = half(width, depth, flare);
        largest = largest.max(miss(&outside, &points));
        inner.push(inside);
        let middle = Frame { origin: Vec3::X * (x + THICK / 2.0), ..upright };
        bands.push((middle, planking(width, depth, flare)?));
        // Aft frames on the left side of the drawing, forward ones on the right, the middle one on both.
        let signs: &[f64] = match number {
            0..3 => &[-1.0],
            3 => &[-1.0, 1.0],
            _ => &[1.0],
        };
        for &sign in signs {
            let place = |p: Vec3| aside(Vec3::new(sign * p.x, p.y, 0.0));
            bare.push(wire(&mut stage.shapes, &placed(&outside, &place)?, 1.4)?);
            shown_points.extend(points[1..].iter().map(|p| place(*p)));
        }
    }
    shown_points.push(aside(Vec3::ZERO));
    stage.proof("1 mm and the largest miss of a point of a frame", 1.0 + largest, "mm", 1.0);
    stage.show("Frames", Look::Wood, together(&frames)?)?;
    stage.mark("Frame curves", together(&bare)?)?;
    let balls = dots(&mut stage.shapes, &shown_points, 3.6)?;
    stage.mark("Points of the frames", balls)?;
    let (points, ways) = half(36.0 * beam, depth, flare);
    let mut pointers = Vec::new();
    for (point, way) in points.iter().zip(&ways) {
        if let Some(way) = way {
            pointers.push(arrow(&mut stage.shapes, aside(*point), aside(*point + *way * 12.0), 2.0)?);
        }
    }
    stage.mark("Directions of the middle frame", together(&pointers)?)?;

    stage.step("Planking and boards", "A skin through the frames on the far side, floor boards and three benches.");
    let sections: Vec<Section> =
        bands.iter().map(|(place, border)| Section { place: *place, borders: std::slice::from_ref(border) }).collect();
    let skin = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true };
    let skin = loft(&mut stage.shapes, &skin)?;
    stage.show("Planking", Look::White, skin)?;
    let boards = floor_boards(&mut stage.shapes, FLOOR, beam)?;
    stage.show("Floor boards", Look::Yellow, boards)?;
    let benches = benches(&mut stage.shapes, &STATIONS.map(|station| station.0), &inner, 0.6 * depth)?;
    stage.show("Benches", Look::Yellow, benches)?;

    stage.step(
        "Gunwale",
        "A ring of wood in four pieces along the deck edge: one closed spline with a direction at bow and stern.",
    );
    let mut sketch = Drawing::default();
    let mut curves = Vec::new();
    for inset in [0.0, WOOD] {
        let (points, ways) = deck(beam, inset, bow);
        let curve = through(&points, true, &ways)?;
        let start = sketch.point(points[0]);
        put(&mut sketch, CurveKind::Exact { curve: curve.clone(), start, end: start });
        curves.push((curve, points));
    }
    stage.proof(
        "1 mm and the largest miss of a point of the gunwale",
        1.0 + miss(&curves[0].0, &curves[0].1),
        "mm",
        1.0,
    );
    // Joints at stern, bow and amidships cut the ring into four pieces of wood, as a boat builder scarfs it together.
    for number in [0, 4, 8, 12] {
        let ends = [sketch.point(curves[0].1[number]), sketch.point(curves[1].1[number])];
        put(&mut sketch, CurveKind::Line { start: ends[0], end: ends[1] });
    }
    // The four small areas; the large one is the room inside.
    let mut pieces = areas(&sketch)?;
    pieces.sort_by(|a, b| a.size.total_cmp(&b.size));
    for (number, piece) in (1..=4).zip(&pieces) {
        let rail = raise(&mut stage.shapes, &level(depth), &piece.borders, THICK)?;
        stage.show(format!("Gunwale, piece {number}"), Look::Red, rail)?;
    }
    let pointers = bow_and_stern_arrows(&mut stage.shapes, depth + THICK + 2.0, bow)?;
    stage.mark("Directions of the gunwale", pointers)?;

    stage.step("Keel", "A plate under the frames that rises into the stem at the bow.");
    // Its lower edge is a spline with directions at both ends: flat at the stern, steep at the bow.
    let edge = [at(4.0, -7.0), at(90.0, -8.0), at(140.0, -5.0), at(166.0, 10.0), at(174.0, depth)];
    let steep = [Some(Vec3::X), None, None, None, Some(Vec3::new(0.2, 1.0, 0.0))];
    let curve = through(&edge, false, &steep)?;
    let mut keel = Drawing::default();
    let (start, end) = (keel.point(edge[0]), keel.point(edge[4]));
    put(&mut keel, CurveKind::Exact { curve: curve.clone(), start, end });
    // Back along the top: down the inside of the stem and aft under the frames.
    let corners = [at(166.0, depth), at(160.0, 14.0), at(146.0, 0.0), at(4.0, 0.0)];
    let mut last = end;
    for corner in corners {
        let next = keel.point(corner);
        put(&mut keel, CurveKind::Line { start: last, end: next });
        last = next;
    }
    put(&mut keel, CurveKind::Line { start: last, end: start });
    let area = areas(&keel)?.into_iter().next().ok_or_else(|| Error::broken("the keel is not closed"))?;
    let upright = Frame { origin: Vec3::Y * (THICK / 2.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let plate = raise(&mut stage.shapes, &upright, &area.borders, THICK)?;
    stage.show("Keel", Look::Blue, plate)?;
    stage.step("Stand", "Two blocks on a board carry the keel.");
    let carrier = stand(&mut stage.shapes, &curve)?;
    stage.show("Stand", Look::Grey, carrier)?;
    Ok(())
}
