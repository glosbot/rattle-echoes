// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A stained glass window: whatever way the curves cross, each area between them is a pane.

use crate::draw::{at, raise, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Matrix, Result, Vec3,
    curve::Segment,
    sketch::{Area, Border, Corners, Curve, CurveKind, Drawing, areas, areas_together, offset_areas, shapes},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "stained_glass",
    name: "Stained glass window",
    about: "A church window with a sun over hills and a river. The sketch is only a frame, two circles, some rays and \
            some waves that cross each other as they like. Every area between them becomes a pane of glass, and what is \
            left between the panes is the lead that holds them.",
    look_at: "On the left the curves as they were drawn: rays and waves stick out of the frame, and that does no harm, \
              because loose ends enclose nothing. Change the number of rays and count the panes; let the panes float \
              out of the lead.",
    variants: &["lines", "arcs and circles", "splines", "holes in areas"],
    settings: &[
        Setting::count("rays", "Rays of the sun", 11, 5, 17),
        Setting::length("sun", "Radius of the sun", 52.0, 38.0, 64.0),
        Setting::length("lead", "Width of the lead", 5.0, 3.0, 7.0),
        Setting::length("float", "Panes in front of the lead", 0.0, 0.0, 60.0),
    ],
    build,
};

/// The width of the window, and how high its straight sides are.
const WIDE: f64 = 260.0;
const SIDE: f64 = 230.0;
/// The middle of the sun.
const SUN: Vec3 = Vec3::new(0.0, 232.0, 0.0);
/// The rays spread from the first angle to the last one, in degrees: a little more than half a turn.
const FIRST: f64 = -16.0;
const LAST: f64 = 196.0;
/// Heights of the four waves, from left to right: two banks of the river and two hills.
const WAVES: [[f64; 5]; 4] = [
    [28.0, 52.0, 40.0, 62.0, 34.0],
    [62.0, 34.0, 70.0, 88.0, 66.0],
    [92.0, 132.0, 104.0, 74.0, 96.0],
    [148.0, 96.0, 88.0, 140.0, 156.0],
];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (rays, sun, lead) = (values.count("rays")?, values.number("sun")?, values.number("lead")?);
    let half = WIDE / 2.0;

    stage.step("Sketch", "A pointed frame, 260 mm wide. Two circles, straight rays and four waves lie across it.");
    let mut sketch = Drawing::default();
    let [low, right, top, left, base] =
        [at(-half, 0.0), at(half, 0.0), at(0.0, SIDE + half * 3f64.sqrt()), at(-half, SIDE), at(half, SIDE)];
    shapes::line(&mut sketch, low, right)?;
    shapes::line(&mut sketch, right, base)?;
    shapes::line(&mut sketch, left, low)?;
    // Each side of the point is an arc around the foot of the other one.
    for (centre, start, end) in [(left, base, top), (base, top, left)] {
        shapes::arc_by_centre(&mut sketch, centre, start, end)?;
    }
    shapes::circle(&mut sketch, SUN, sun)?;
    shapes::circle(&mut sketch, SUN, sun * 0.55)?;
    // The rays begin in the sun and end outside of the frame.
    for number in 0..rays {
        let angle = (LAST + (FIRST - LAST) * f64::from(number) / f64::from(rays - 1)).to_radians();
        let way = at(angle.cos(), angle.sin());
        shapes::line(&mut sketch, SUN + way * (sun * 0.55 - 2.0), SUN + way * 236.0)?;
    }
    for wave in WAVES {
        let place = |(k, height)| at((k as f64 / 2.0 - 1.0) * (half + 14.0), height);
        let points = wave.into_iter().enumerate().map(place).map(|p| sketch.point(p)).collect();
        let kind = CurveKind::Fitted { points, closed: false, directions: [None; 2] };
        sketch.curves.push(Curve { kind, construction: false, reference: false });
    }
    // The sketch stands upright: its x runs to the right, its y upwards.
    let stand = |y: f64| Frame { origin: Vec3::Y * y, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let drawn =
        (0..sketch.curves.len() as u32).map(|number| sketch.segment(number)).collect::<Result<Vec<Segment>>>()?;
    let lines = wires(&mut stage.shapes, &drawn, 1.6)?;
    let beside = Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::X * (-1.62 * WIDE) };
    let lines = echoes_kernel::moved(&mut stage.shapes, &lines, &beside)?;
    stage.mark("Curves of the sketch", lines)?;

    stage.step("Areas", "Every area between the curves, however many sides it has. Together they fill the frame.");
    let found = areas(&sketch)?;
    let window = WIDE * SIDE + WIDE * WIDE * (PI / 3.0 - 3f64.sqrt() / 4.0);
    stage.note("Number of panes", found.len() as f64, "");
    stage.proof("All areas together", found.iter().map(|area| area.size).sum(), "mm²", window);

    stage.step(
        "Glass",
        format!("Each area, {} mm smaller all around, is a pane of 4 mm. Its colour is what it shows.", lead / 2.0),
    );
    let everything: Vec<usize> = (0..found.len()).collect();
    let rim = offset_areas(&areas_together(&sketch, &everything)?, 6.0, Corners::Sharp)?;
    let mut outline: Vec<Border> = rim.into_iter().flat_map(|area| area.borders).collect();
    let mut number = 0;
    for area in &found {
        let look = colour(area, sun, rays);
        for pane in offset_areas(std::slice::from_ref(area), -lead / 2.0, Corners::Sharp)? {
            // Splinters that nobody can cut stay lead.
            if pane.size < 40.0 {
                continue;
            }
            number += 1;
            let place = stand(-2.0 - values.number("float")?);
            let glass = raise(&mut stage.shapes, &place, &pane.borders, 4.0)?;
            stage.show(format!("Pane {number}"), look, glass)?;
            // Seen from the lead, a pane is a hole: the same border, walked the other way.
            outline.extend(
                pane.borders
                    .iter()
                    .map(|border| border.iter().rev().map(|(number, piece)| (*number, piece.reversed())).collect()),
            );
        }
    }

    stage.step("Lead", "One area with a hole for each pane: 8 mm deep, so that it stands out on both sides.");
    let grid = raise(&mut stage.shapes, &stand(0.0), &outline, 8.0)?;
    stage.show("Lead", Look::Black, grid)
}

/// What a pane shows, told by the place of its centre.
fn colour(area: &Area, sun: f64, rays: u32) -> Look {
    let way = area.centre - SUN;
    // The number of the gap between two rays. Angles are counted from straight down, where no ray is.
    let angle = (way.y.atan2(way.x).to_degrees() + 90.0).rem_euclid(360.0) - 90.0;
    let gap = ((angle - FIRST) / (LAST - FIRST) * f64::from(rays - 1)).floor();
    let even = gap.rem_euclid(2.0) == 0.0;
    if way.length() < sun * 0.55 {
        return Look::Yellow;
    }
    if way.length() < sun {
        return if even { Look::Red } else { Look::Brass };
    }
    // How many of the waves run below this place.
    let along = ((area.centre.x / (WIDE / 2.0 + 14.0) + 1.0) * 2.0).clamp(0.0, 3.999);
    let height = |wave: &&[f64; 5]| {
        let (left, share) = (along as usize, along.fract());
        wave[left] * (1.0 - share) + wave[left + 1] * share
    };
    match WAVES.iter().filter(|wave| height(wave) < area.centre.y).count() {
        1 => Look::Blue,
        3 => Look::Copper,
        4 if even => Look::White,
        4 => Look::Clear,
        _ => Look::Green,
    }
}
