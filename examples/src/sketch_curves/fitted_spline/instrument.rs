// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A small stringed instrument: the outline of its body is one closed spline through fourteen points.

use super::{along, miss, placed, put, wire};
use crate::draw::{at, block, circle, dots, level, polygon, raise, rod, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Result, Vec3, cut, join, measure,
    sketch::{Area, CurveKind, Drawing, areas, shapes},
};

pub(super) const EXAMPLE: Example = Example {
    key: "instrument",
    name: "Small stringed instrument",
    about: "A travel instrument with a shape of its own. The whole outline of its body is one closed spline through \
            fourteen points; back, sides and top all come from it. The sound hole, bridge and neck complete it.",
    look_at: "The orange curve above the instrument is the bare outline with the fourteen points it runs through. Narrow the waist \
              and see how only the curve near those points changes.",
    variants: &["closed"],
    settings: &[
        Setting::length("waist", "How deep the waist goes in", 8.0, 0.0, 14.0),
        Setting::length("depth", "Depth of the body", 26.0, 18.0, 34.0),
        Setting::length("hole", "Radius of the sound hole", 17.0, 10.0, 22.0),
    ],
    build,
};

/// The thickness of back and top, and of the sides.
const PLATE: f64 = 2.0;
const SIDE: f64 = 2.5;
/// Where the nut lies, and the sound hole.
const NUT: f64 = 300.0;
const HOLE_AT: f64 = 108.0;
/// The number of the point in the middle of the neck end.
const SEAM: usize = 7;

/// The points of the outline, seen from above: the tail at x = 0, the neck at x = 180. `inwards` moves them in by the
/// wall, for the inner outline.
fn outline(waist: f64, inwards: f64) -> Vec<Vec3> {
    let points = [
        (0.0, 0.0),
        (16.0, -46.0),
        (56.0, -61.0),
        (98.0, -46.0),
        (124.0, -40.0 + waist),
        (156.0, -40.0),
        (181.0, -15.0),
        (183.0, 0.0),
        (181.0, 15.0),
        (154.0, 36.0),
        (122.0, 37.0 - waist),
        (90.0, 47.0),
        (46.0, 58.0),
        (12.0, 38.0),
    ];
    let middle = at(95.0, 0.0);
    points
        .iter()
        .map(|&(x, y)| {
            let p = at(x, y);
            let way = p - middle;
            p - way * (inwards / way.length())
        })
        .collect()
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (waist, depth, hole) = (values.number("waist")?, values.number("depth")?, values.number("hole")?);
    let points = outline(waist, 0.0);
    let top = PLATE + depth;

    stage.step("Outline", "One closed spline through fourteen points; it goes on smoothly where it closes.");
    let mut sketch = Drawing::default();
    let numbers: Vec<u32> = points.iter().map(|p| sketch.point(*p)).collect();
    let round = put(&mut sketch, CurveKind::Fitted { points: numbers.clone(), closed: true, directions: [None, None] });
    let curve = sketch.segment(round)?;
    stage.proof("1 mm and the largest miss of a point", 1.0 + miss(&curve, &points), "mm", 1.0);
    let body = areas(&sketch)?.into_iter().next().ok_or_else(|| Error::broken("the outline is not closed"))?;
    // Green's theorem: the area is the integral of x dy around the curve.
    let green = along(&curve, &|p, way| p.x * way.y).abs();
    stage.proof("Area of the outline", body.size, "mm²", green);

    let beside = |p: Vec3| Vec3::new(p.x + 40.0, 30.0, p.y + 170.0);
    let shown = placed(&curve, &beside)?;
    let line = wire(&mut stage.shapes, &shown, 2.4)?;
    stage.mark("The bare outline", line)?;
    let shown: Vec<Vec3> = points.iter().map(|p| beside(*p)).collect();
    let balls = dots(&mut stage.shapes, &shown, 8.0)?;
    stage.mark("Points the curve runs through", balls)?;

    stage.step(
        "Back",
        "The back is the whole area, in two halves with a seam along the middle, as instrument makers do.",
    );
    let whole = halves(&sketch, &numbers, None)?;
    let mut volume = 0.0;
    for (name, half) in ["Back, near half", "Back, far half"].into_iter().zip(&whole) {
        let back = raise(&mut stage.shapes, &level(0.0), &half.borders, PLATE)?;
        volume += measure(&stage.shapes, &back)?.volume;
        stage.show(name, Look::Wood, back)?;
    }
    stage.proof("Volume of the back", volume, "mm³", PLATE * green);

    stage.step("Sides", "The sides are the ring between two such splines, also in two halves.");
    let mut ring = sketch.clone();
    let inner: Vec<u32> = outline(waist, SIDE).iter().map(|p| ring.point(*p)).collect();
    put(&mut ring, CurveKind::Fitted { points: inner.clone(), closed: true, directions: [None, None] });
    for (name, rib) in ["Side, near half", "Side, far half"].into_iter().zip(&ribs(&ring, &numbers, &inner)?) {
        let side = raise(&mut stage.shapes, &level(PLATE), &rib.borders, depth)?;
        stage.show(name, Look::Brass, side)?;
    }

    stage.step("Top", format!("The same area once more, with a sound hole of {hole} mm and a ring around it."));
    let lid = halves(&sketch, &numbers, Some(hole))?;
    for (name, half) in ["Top, near half", "Top, far half"].into_iter().zip(&lid) {
        let plate = raise(&mut stage.shapes, &level(top), &half.borders, PLATE)?;
        stage.show(name, Look::Yellow, plate)?;
    }
    let face = top + PLATE;
    let ring = [circle(at(HOLE_AT, 0.0), hole + 5.0), round_hole(at(HOLE_AT, 0.0), hole + 2.0)];
    let ring = raise(&mut stage.shapes, &level(face), &ring, 0.6)?;
    stage.show("Ring", Look::Black, ring)?;

    stage.step("Neck", "The neck ends at the body; a fingerboard with frets lies on it and reaches over the top.");
    let bar = block(&mut stage.shapes, Vec3::new(160.0, -11.0, top - 14.0), Vec3::new(NUT, 11.0, face))?;
    let mut neck = bar;
    for half in &whole {
        let filled = raise(&mut stage.shapes, &level(0.0), &half.borders, face)?;
        neck = cut(&stage.shapes, &neck, &[&filled])?;
    }
    let head = [at(NUT, -11.0), at(NUT + 14.0, -18.0), at(NUT + 52.0, -16.0), at(NUT + 52.0, 16.0)];
    let head: Vec<Vec3> = head.into_iter().chain([at(NUT + 14.0, 18.0), at(NUT, 11.0)]).collect();
    let head = raise(&mut stage.shapes, &level(face - 10.0), &[polygon(&head)?], 10.0)?;
    let neck = join(&stage.shapes, &[&neck, &head])?;
    stage.show("Neck", Look::Wood, neck)?;
    let board = block(&mut stage.shapes, Vec3::new(142.0, -11.0, face), Vec3::new(NUT, 11.0, face + 2.0))?;
    stage.show("Fingerboard", Look::Black, board)?;
    // Each fret shortens the string by the same ratio, a twelfth of an octave. The bridge is the other end.
    let bridge = 62.0;
    let mut frets = Vec::new();
    for number in 1..=12 {
        let x = bridge + (NUT - bridge) * 2f64.powf(-f64::from(number) / 12.0);
        if x > 143.0 {
            let low = Vec3::new(x - 0.6, -11.0, face + 2.0);
            frets.push(block(&mut stage.shapes, low, Vec3::new(x + 0.6, 11.0, face + 2.8))?);
        }
    }
    stage.show("Frets", Look::Steel, together(&frets)?)?;
    let nut = block(&mut stage.shapes, Vec3::new(NUT, -11.0, face), Vec3::new(NUT + 4.0, 11.0, face + 4.0))?;
    stage.show("Nut", Look::White, nut)?;

    stage.step("Bridge and strings", "Four strings run from the bridge to the nut.");
    let saddle = block(&mut stage.shapes, Vec3::new(bridge - 7.0, -20.0, face), Vec3::new(bridge, 20.0, face + 5.0))?;
    stage.show("Bridge", Look::Black, saddle)?;
    let mut strings = Vec::new();
    let mut pegs = Vec::new();
    for (number, y) in [-7.5, -2.5, 2.5, 7.5].into_iter().enumerate() {
        let from = Vec3::new(bridge, y, face + 4.5);
        strings.push(rod(&mut stage.shapes, from, Vec3::new(NUT, y, face + 3.8), 0.5)?);
        let spot = Vec3::new(NUT + 24.0 + 7.0 * (number % 2) as f64 * 2.0, y * 1.6, face);
        pegs.push(rod(&mut stage.shapes, spot, spot + Vec3::Z * 7.0, 2.6)?);
    }
    stage.show("Strings", Look::Steel, together(&strings)?)?;
    stage.show("Tuning pegs", Look::Aluminium, together(&pegs)?)?;
    Ok(())
}

/// The two halves of the outline: a straight seam from the tail to the middle of the neck end divides it, and a sound
/// hole is cut out where one is asked for.
fn halves(outline: &Drawing, points: &[u32], hole: Option<f64>) -> Result<Vec<Area>> {
    let mut sketch = outline.clone();
    put(&mut sketch, CurveKind::Line { start: points[0], end: points[SEAM] });
    if let Some(radius) = hole {
        shapes::circle(&mut sketch, at(HOLE_AT, 0.0), radius)?;
    }
    // The two large areas; what is left are the halves of the hole.
    let mut found = areas(&sketch)?;
    found.sort_by(|a, b| b.size.total_cmp(&a.size));
    found.truncate(2);
    found.sort_by(|a, b| a.centre.y.total_cmp(&b.centre.y));
    Ok(found)
}

/// The two halves of the ring between the outer and the inner outline, cut at the seam.
fn ribs(ring: &Drawing, outer: &[u32], inner: &[u32]) -> Result<Vec<Area>> {
    let mut sketch = ring.clone();
    for end in [0, SEAM] {
        put(&mut sketch, CurveKind::Line { start: outer[end], end: inner[end] });
    }
    // The two small areas; the large one is the room inside.
    let mut found = areas(&sketch)?;
    found.sort_by(|a, b| a.size.total_cmp(&b.size));
    found.truncate(2);
    found.sort_by(|a, b| a.centre.y.total_cmp(&b.centre.y));
    Ok(found)
}
