// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An oval mirror: the width of the glass and the length of its brass edge are given, and the solver finds the height.

use super::{dimension_line, drawing, flat, oval, standing, upright};
use crate::draw::{border, circle, raise, rod, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Result, Vec2, Vec3,
    curve::Segment,
    sketch::{
        Border,
        solver::{Constraint, Dimension, Entity, Shape, Size, Sketch},
    },
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "oval_mirror",
    name: "Oval mirror",
    about: "An oval mirror in a wooden frame. The brass strip around the glass is bought by the metre, so its length \
            is a dimension, and the solver finds the radius of the oval that makes it fit. The hook is placed by its \
            shortest way to the glass.",
    look_at: "The orange oval floating at the left was drawn askew. Make the strip longer and the mirror grows taller \
              while its width stays; the lines with tips show the two radii and the longest way from the hook.",
    variants: &[
        "the two radii of an ellipse",
        "length of any curve",
        "shortest distance to a curve",
        "longest distance to a curve",
        "only measuring (driven)",
    ],
    settings: &[
        Setting::length("width", "Width of the glass", 64.0, 50.0, 76.0),
        Setting::length("strip", "Length of the brass strip", 290.0, 270.0, 330.0),
        Setting::length("hook", "Shortest way from the hook to the glass", 24.0, 20.0, 30.0),
        Setting::length("frame", "Width of the wooden frame", 12.0, 8.0, 14.0),
    ],
    build,
};

/// The drawing by eye: a slanting oval, a line from its middle upwards and the place of the hook at its end.
fn rough() -> Sketch {
    let mut sketch = Sketch::default();
    let centre = sketch.fixed_point(0.0, 0.0);
    let hook = sketch.point(6.0, 72.0);
    sketch.curve(Shape::Ellipse { centre, direction: 1.15, first: 47.0, second: 40.0, ends: None });
    sketch.line(centre, hook);
    sketch
}

/// The way around an ellipse with these half axes, added up over many small pieces.
fn way_around(a: f64, b: f64) -> f64 {
    const STEPS: u32 = 4000;
    let piece = |k: u32| {
        let t = TAU * (f64::from(k) + 0.5) / f64::from(STEPS);
        (a * t.sin()).hypot(b * t.cos())
    };
    (0..STEPS).map(piece).sum::<f64>() * TAU / f64::from(STEPS)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (width, strip) = (values.number("width")?, values.number("strip")?);
    let (hook, frame) = (values.number("hook")?, values.number("frame")?);
    let half = width / 2.0;

    stage.step("Rough drawing", "A slanting oval and the place of the hook, drawn by eye.");
    let drawn = rough();
    let shown = drawing(stage, &drawn, &standing(Vec3::new(-104.0, 0.0, 0.0)), 1.1)?;
    stage.mark("Rough drawing", shown)?;
    let before = drawing(stage, &drawn, &standing(Vec3::new(0.0, 6.0, 0.0)), 0.8)?;
    stage.before("Rough drawing behind the mirror", before)?;

    stage.step("Sizes", format!("The glass is {width} mm wide, and the strip around it {strip} mm long."));
    let mut sketch = rough();
    let (oval_curve, hook_point) = (0, 1);
    sketch.constrain(Constraint::Vertical(oval_curve));
    sketch.constrain(Constraint::VerticalPoints(hook_point, 0));
    sketch.dimension(Size::SecondRadius(oval_curve), half);
    sketch.dimension(Size::Length(oval_curve), strip);
    let near = Size::Reach { from: Entity::Point(hook_point), from_far: false, to: oval_curve, far: false };
    sketch.dimension(near, hook);
    let farthest = Size::Reach { from: Entity::Point(hook_point), from_far: false, to: oval_curve, far: true };
    for size in [farthest, Size::FirstRadius(oval_curve)] {
        sketch.dimensions.push(Dimension { size, value: 0.0, driving: false });
    }
    let state = sketch.solve().map_err(Error::from)?;
    let tall = sketch.measure(&Size::FirstRadius(oval_curve)).map_err(Error::refused)?;
    let hook_at = sketch.points[hook_point].at.y;
    stage.note("Half height that the solver found", tall, "mm");
    stage.proof("Length around the glass, added up in small pieces", way_around(half, tall), "mm", strip);
    stage.proof("Height of the hook above the middle", hook_at, "mm", tall + hook);
    let longest = sketch.measure(&farthest).map_err(Error::refused)?;
    stage.proof("Longest way from the hook to the glass", longest, "mm", 2.0 * tall + hook);
    stage.proof("Directions that can still move", state.free as f64, "", 0.0);

    stage.step("Outer oval", format!("A second oval with both radii {frame} mm larger is the outside of the frame."));
    let centre = 0;
    let outer = sketch.curve(Shape::Ellipse { centre, direction: FRAC_PI_2, first: 50.0, second: 40.0, ends: None });
    sketch.constrain(Constraint::Vertical(outer));
    sketch.dimension(Size::FirstRadius(outer), tall + frame);
    sketch.dimension(Size::SecondRadius(outer), half + frame);
    sketch.solve().map_err(Error::from)?;

    stage.step("Mirror", "The wooden frame, the glass in it and the brass strip on its inner edge.");
    let wood = ring(oval(Vec3::ZERO, FRAC_PI_2, tall + frame, half + frame), oval(Vec3::ZERO, FRAC_PI_2, tall, half));
    let wood = raise(&mut stage.shapes, &upright(0.0), &wood, 8.0)?;
    stage.show("Frame", Look::Wood, wood)?;
    let glass = border([oval(Vec3::ZERO, FRAC_PI_2, tall - 0.2, half - 0.2)]);
    let glass = raise(&mut stage.shapes, &upright(-0.1), &[glass], 2.0)?;
    stage.show("Glass", Look::Aluminium, glass)?;
    let band =
        ring(oval(Vec3::ZERO, FRAC_PI_2, tall + 0.6, half + 0.6), oval(Vec3::ZERO, FRAC_PI_2, tall - 1.8, half - 1.8));
    let band = raise(&mut stage.shapes, &upright(-8.05), &band, 1.4)?;
    stage.show("Brass strip", Look::Brass, band)?;

    stage.step("Hook", "A brass eye on a short stem above the frame.");
    let eye = Vec2::new(0.0, hook_at);
    let loop_ = [circle(flat(eye), 5.0), round_hole(flat(eye), 2.8)];
    let loop_ = raise(&mut stage.shapes, &upright(-2.0), &loop_, 3.0)?;
    stage.show("Eye", Look::Brass, loop_)?;
    let stem =
        rod(&mut stage.shapes, Vec3::new(0.0, -3.5, tall + frame + 0.1), Vec3::new(0.0, -3.5, hook_at - 5.05), 1.4)?;
    stage.show("Stem", Look::Brass, stem)?;

    stage.step("Sizes on the drawing", "Lines with tips show both radii and the longest way from the hook.");
    let y = -11.0;
    let lines = [
        dimension_line(stage, Vec3::new(1.0, y, 0.0), Vec3::new(half, y, 0.0))?,
        dimension_line(stage, Vec3::new(0.0, y, 1.0), Vec3::new(0.0, y, tall))?,
        dimension_line(stage, Vec3::new(half + frame + 9.0, y, hook_at), Vec3::new(half + frame + 9.0, y, -tall))?,
    ];
    stage.mark("Dimension lines", together(&lines)?)
}

/// The area between two ovals.
fn ring(outer: Segment, inner: Segment) -> [Border; 2] {
    [border([outer]), border([Segment { start: inner.end, end: inner.start, ..inner }])]
}
