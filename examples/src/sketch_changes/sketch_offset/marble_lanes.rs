// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A wooden board with three winding lanes for marbles, each with another kind of end.

use super::{OUTSIDE, drawn, plate};
use crate::draw::{at, level, raise, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Result, Vec3, cut, measure,
    sketch::{Corners, Curve, CurveKind, Drawing, Ends, outline_around},
    solid::sphere,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "marble_lanes",
    name: "Marble board with three lanes",
    about: "A small wooden game board with three winding lanes for marbles. Each lane is drawn as one smooth curve, \
            and the outline around it at half the width on both sides is the lane. The three lanes end flat, round \
            and square.",
    look_at: "The orange wires above the lanes are what was drawn. Compare the ends of the three lanes: the flat one \
              stops with the curve, the round and the square one reach half a width further.",
    variants: &["slot around a curve with flat, round and square ends", "to both sides at once"],
    settings: &[
        Setting::length("width", "Width of a lane", 9.0, 6.0, 12.0),
        Setting::length("depth", "Depth of a lane", 3.5, 2.0, 5.0),
        Setting::length("swing", "How far the lanes wind", 4.5, 1.5, 6.0),
    ],
    build,
};

/// Height of the board.
const HIGH: f64 = 8.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (width, depth, swing) = (values.number("width")?, values.number("depth")?, values.number("swing")?);

    stage.step("Board", "A wooden board of 80 x 66 mm and 8 mm high, with round corners.");
    let outline = rounded_rectangle(at(-40.0, -33.0), at(40.0, 33.0), 6.0)?;
    let board = raise(&mut stage.shapes, &level(0.0), &[outline], HIGH)?;
    stage.before("Board without lanes", board.clone())?;

    stage.step("Curves", "Three smooth curves through four places each. They are the middle lines of the lanes.");
    let mut drawing = Drawing::default();
    let mut middles = Vec::new();
    for x in [-25.0, 0.0, 25.0] {
        let places = [(0.0, -22.0), (1.0, -11.0), (-1.0, 11.0), (0.0, 22.0)];
        let points = places.iter().map(|&(side, y)| drawing.point(at(x + side * swing, y))).collect();
        let kind = CurveKind::Fitted { points, closed: false, directions: [None, None] };
        drawing.curves.push(Curve { kind, construction: false, reference: false });
        middles.push(drawing.curves.len() as u32 - 1);
    }
    let wire = drawn(&mut stage.shapes, &drawing, &middles, HIGH + 5.0, 0.8)?;
    stage.mark("Middle lines as drawn", wire)?;

    stage.step(
        "Outlines",
        format!("Around each curve an outline, {} mm to each side: flat, round, square ends.", width / 2.0),
    );
    let ends =
        [("Flat", Ends::Flat, Look::Blue), ("Round", Ends::Round, Look::Green), ("Square", Ends::Square, Look::Yellow)];
    let mut tools = Vec::new();
    let mut floors = Vec::new();
    let half = width / 2.0;
    let mut expected = Vec::new();
    for (&middle, (name, end, look)) in middles.iter().zip(ends) {
        let lane = outline_around(&mut drawing, &[middle], OUTSIDE, [half; 2], Corners::Round, end)?;
        tools.push(plate(&mut stage.shapes, &drawing, &lane, [HIGH - depth, HIGH + 1.0])?);
        floors.push((name, look, plate(&mut stage.shapes, &drawing, &lane, [HIGH - depth, HIGH - depth + 0.8])?));
        // A strip around a curve that bends less than its width has the area length times width, plus its ends.
        let extra = match end {
            Ends::Flat => 0.0,
            Ends::Round => PI * half * half,
            Ends::Square => width * width,
        };
        expected.push((name, drawing.segment(middle)?.length() * width + extra));
    }

    stage.step("Lanes", format!("The outlines are cut {depth} mm deep into the board and get a coloured floor."));
    let grooved = cut(&stage.shapes, &board, &[&tools[0], &tools[1], &tools[2]])?;
    stage.tool("What cuts the lanes", together(&tools)?)?;
    let gone = measure(&stage.shapes, &board)?.volume - measure(&stage.shapes, &grooved)?.volume;
    let all: f64 = expected.iter().map(|(_, area)| area).sum();
    stage.proof("Wood that the lanes take away", gone, "mm³", all * depth);
    stage.show("Board", Look::Wood, grooved)?;
    for ((name, look, floor), (_, area)) in floors.into_iter().zip(expected) {
        stage.proof(format!("Area of the {name} lane"), measure(&stage.shapes, &floor)?.volume / 0.8, "mm²", area);
        stage.show(format!("{name} ends: floor"), look, floor)?;
    }

    stage.step("Marbles", "One steel marble lies in each lane.");
    let ball = width / 2.0 - 0.6;
    let mut balls = Vec::new();
    for (&middle, share) in middles.iter().zip([0.25, 0.55, 0.8]) {
        let curve = drawing.segment(middle)?;
        let place = curve.curve.point(curve.at_length(curve.length() * share)?);
        balls.push(sphere(&mut stage.shapes, place + Vec3::new(0.0, 0.0, HIGH - depth + 0.8 + ball), ball)?);
    }
    stage.show("Marbles", Look::Steel, together(&balls)?)
}
