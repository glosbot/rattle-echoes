// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bridge with three arches between the same kind of ends, each with another fullness.

use super::shown;
use crate::draw::{at, block, border, dots, line, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Matrix, Result, Vec3,
    curve::{Conic, Segment, Whole},
    join, measure,
    sketch::{Drawing, shapes},
};

pub(super) const EXAMPLE: Example = Example {
    key: "arch_bridge",
    name: "Bridge with three arches",
    about: "All three arches start upright at the piers and are level at the crown. Only their fullness differs: the \
            low one is a piece of an ellipse, the middle one a parabola and the full one a hyperbola.",
    look_at: "Above every arch floats its sketch: the two halves of the curve and the tangents that meet at a corner. \
              The dot shows how far the curve reaches into the corner. Move a fullness and watch.",
    variants: &["by two ends, their tangents and a fullness (rho)", "by its fullness: ellipse, parabola, hyperbola"],
    settings: &[
        Setting::factor("low", "Fullness of the left arch", 0.25, 0.15, 0.4),
        Setting::factor("full", "Fullness of the right arch", 0.65, 0.6, 0.85),
        Setting::length("crown", "Height of the arches", 68.0, 50.0, 74.0),
    ],
    build,
};

/// Half the width of an opening, the height where the arches begin, the width of a pier, and the depth of the bridge.
const HALF: f64 = 38.0;
const SPRING: f64 = 16.0;
const PIER: f64 = 18.0;
const DEPTH: f64 = 44.0;
const DECK: f64 = 92.0;
const RING: f64 = 6.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let crown = values.number("crown")?;
    let fullness = [values.number("low")?, 0.5, values.number("full")?];
    let step = 2.0 * HALF + PIER;
    let middles = [-step, 0.0, step];
    let width = 1.5 * step + PIER / 2.0;
    let front = Frame { origin: Vec3::Y * DEPTH, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let upright = Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::ZERO };

    stage.step(
        "Arches",
        "Each half of an arch is a conic from the pier to the crown, with a corner above the pier where its two \
         tangents meet.",
    );
    let mut curves = vec![];
    // The outline of the wall from left to right along the ground: the arches are part of it.
    let mut along = vec![];
    let mut ground = -width;
    let mut rings = vec![];
    for (number, (middle, rho)) in middles.into_iter().zip(fullness).enumerate() {
        let mut sketch = Drawing::default();
        let top = at(middle, crown);
        let ends = [-1.0, 1.0].map(|side| at(middle + side * HALF, SPRING));
        let corners = [-1.0, 1.0].map(|side| at(middle + side * HALF, crown));
        let left = shapes::conic(&mut sketch, ends[0], top, corners[0], rho)?;
        let right = shapes::conic(&mut sketch, top, ends[1], corners[1], rho)?;
        let halves = [sketch.segment(left)?, sketch.segment(right)?];
        let kind = Conic::new(ends[0], corners[0], top, rho)?;
        let name = match kind.whole()? {
            Whole::Ellipse(_) => "ellipse",
            Whole::Parabola(..) => "parabola",
            Whole::Hyperbola(..) => "hyperbola",
        };
        stage.note(format!("Arch {} is a piece of this kind: {name}", number + 1), rho, "");
        along.extend([line(at(ground, 0.0), at(middle - HALF, 0.0))?, line(at(middle - HALF, 0.0), ends[0])?]);
        along.extend(stones(&halves[0]));
        along.extend(stones(&halves[1]));
        along.push(line(ends[1], at(middle + HALF, 0.0))?);
        ground = middle + HALF;
        if rho == 0.5 {
            let opening = border([
                line(at(middle - HALF, 0.0), at(middle + HALF, 0.0))?,
                line(at(middle + HALF, 0.0), ends[1])?,
                reversed(&halves[1]),
                reversed(&halves[0]),
                line(ends[0], at(middle - HALF, 0.0))?,
            ]);
            let cutter = raise(&mut stage.shapes, &front, &[opening], DEPTH)?;
            // Under a parabola lie five sixths of the rectangle around it above the piers.
            let size = 2.0 * HALF * (SPRING + 5.0 / 6.0 * (crown - SPRING));
            let volume = measure(&stage.shapes, &cutter)?.volume;
            stage.proof("Volume of the opening under the parabola", volume, "mm³", size * DEPTH);
        }
        let shoulder = halves[0].curve.point(0.5);
        let reach = (shoulder - (ends[0] + top) * 0.5).length() / (corners[0] - (ends[0] + top) * 0.5).length();
        stage.proof(format!("Share of the way into the corner, arch {}", number + 1), reach, "", rho);
        // The stones around the opening lie between the same two conics and two that are 6 mm further out.
        let wide = [-1.0, 1.0].map(|side| at(middle + side * (HALF + RING), SPRING));
        let high = at(middle, crown + RING);
        let out = [-1.0, 1.0].map(|side| at(middle + side * (HALF + RING), crown + RING));
        let mut band = Drawing::default();
        let up = shapes::conic(&mut band, wide[0], high, out[0], rho)?;
        let down = shapes::conic(&mut band, high, wide[1], out[1], rho)?;
        let inside = halves.iter().flat_map(stones);
        let outside = [band.segment(up)?, band.segment(down)?];
        for (low, high) in inside.zip(outside.iter().flat_map(stones)) {
            let stone = border([
                low.clone(),
                line(low.end_point(), high.end_point())?,
                reversed(&high),
                line(high.start_point(), low.start_point())?,
            ]);
            rings.push(raise(&mut stage.shapes, &Frame { origin: Vec3::ZERO, ..front }, &[stone], 3.0)?);
        }
        curves.push((halves, ends, corners, top, shoulder));
    }
    stage.step("Wall", "One outline that follows the ground and the arches, as high as the deck and 44 mm deep.");
    along.extend([
        line(at(ground, 0.0), at(width, 0.0))?,
        line(at(width, 0.0), at(width, DECK))?,
        line(at(width, DECK), at(-width, DECK))?,
        line(at(-width, DECK), at(-width, 0.0))?,
    ]);
    let wall = raise(&mut stage.shapes, &front, &[border(along)], DEPTH)?;
    stage.show("Wall with arches", Look::Grey, wall)?;
    stage.show("Arch stones", Look::White, together(&rings)?)?;

    stage.step("Deck", "A road slab with a railing, and the river under the arches.");
    let road =
        block(&mut stage.shapes, Vec3::new(-width - 4.0, -4.0, DECK), Vec3::new(width + 4.0, DEPTH + 4.0, DECK + 5.0))?;
    stage.show("Road", Look::Black, road)?;
    let mut rail = vec![];
    for y in [-1.0, DEPTH + 1.0] {
        for post in 0..=12 {
            let x = -width + 2.0 * width * f64::from(post) / 12.0;
            rail.push(rod(&mut stage.shapes, Vec3::new(x, y, DECK + 5.0), Vec3::new(x, y, DECK + 14.0), 1.4)?);
        }
        rail.push(rod(&mut stage.shapes, Vec3::new(-width, y, DECK + 15.0), Vec3::new(width, y, DECK + 15.0), 1.6)?);
    }
    let posts: Vec<_> = rail.iter().collect();
    stage.show("Railing", Look::Steel, join(&stage.shapes, &posts)?)?;
    let river =
        block(&mut stage.shapes, Vec3::new(-width - 4.0, -30.0, -8.0), Vec3::new(width + 4.0, DEPTH + 30.0, -0.05))?;
    stage.show("River", Look::Blue, river)?;

    // The sketches float above the arches that they made.
    let lift = Matrix { origin: Vec3::Z * (DECK + 8.0), ..upright };
    let mut bent = vec![];
    let mut thin = vec![];
    let mut marks = vec![];
    for (halves, ends, corners, top, shoulder) in curves {
        bent.extend(halves);
        for side in 0..2 {
            thin.push(line(ends[side], corners[side])?);
            thin.push(line(corners[side], top)?);
        }
        marks.extend([ends[0], ends[1], top, shoulder].map(|p| lift.point(p)));
    }
    shown(stage, "Conics of the arches", &bent, &lift, 2.0)?;
    shown(stage, "Tangents", &thin, &lift, 0.8)?;
    let marks = dots(&mut stage.shapes, &marks, 4.0)?;
    stage.mark("Ends, crowns and shoulders", marks)
}

/// Half an arch in four pieces of the same curve, one for each stone.
fn stones(half: &Segment) -> Vec<Segment> {
    let at = |number: i32| half.start + (half.end - half.start) * f64::from(number) / 4.0;
    (0..4).map(|n| Segment { curve: half.curve.clone(), start: at(n), end: at(n + 1) }).collect()
}

/// The same curve walked the other way.
fn reversed(piece: &Segment) -> Segment {
    Segment { curve: piece.curve.clone(), start: piece.end, end: piece.start }
}
