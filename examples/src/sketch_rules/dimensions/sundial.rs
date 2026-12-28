// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A garden sundial: every hour line stands at an angle that the dial's latitude gives, at the corner under the pointer.

use super::{dimension_line, drawing, flat};
use crate::draw::{at, block, border, circle, level, line, raise, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec2, Vec3,
    sketch::solver::{Along, Constraint, Entity, Size, Sketch},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "sundial",
    name: "Garden sundial",
    about: "A sundial on a stone column. The hour lines stand at angles that depend on where on earth it stands, and \
            each is a dimension at the corner under the pointer. The pointer itself is sized along its own slope and \
            by its angle to the dial.",
    look_at: "The sheet lying beside it shows the rough drawing: ten rays and the pointer's triangle. Move it north \
              or south with the latitude and watch the hour lines spread and the pointer rise.",
    variants: &["angle", "angle at a corner", "distance along any direction", "distance from a line"],
    settings: &[
        Setting::angle("latitude", "Latitude of the place", 48.0, 25.0, 65.0),
        Setting::length("reach", "Length of the hour lines", 46.0, 42.0, 55.0),
        Setting::length("style", "Length of the pointer's edge", 36.0, 28.0, 40.0),
    ],
    build,
};

const HOURS: [i32; 10] = [-5, -4, -3, -2, -1, 1, 2, 3, 4, 5];

struct Dial {
    sketch: Sketch,
    /// The ends of the hour lines, in the order of `HOURS`, and the noon point.
    ends: Vec<usize>,
    noon: usize,
    across: usize,
}

/// The flat drawing of the dial by eye: the centre, the line to the east and the rays.
fn rough_dial() -> Dial {
    let mut sketch = Sketch::default();
    let centre = sketch.fixed_point(0.0, 0.0);
    let east = sketch.fixed_point(30.0, 0.0);
    let across = sketch.line(centre, east);
    let noon = sketch.point(3.0, 39.0);
    sketch.line(centre, noon);
    let ends: Vec<usize> = HOURS
        .iter()
        .map(|&hour| {
            let turn = f64::from(hour) * 0.24 + f64::from(hour % 3) * 0.05;
            let length = 40.0 + f64::from((hour * 7).rem_euclid(5)) * 3.0;
            let end = sketch.point(length * turn.sin(), length * turn.cos());
            sketch.line(centre, end);
            end
        })
        .collect();
    Dial { sketch, ends, noon, across }
}

/// The side of the pointer by eye: its foot, the end of its base and its tip.
fn rough_pointer() -> Sketch {
    let mut sketch = Sketch::default();
    let foot = sketch.fixed_point(0.0, 0.0);
    let back = sketch.point(30.0, 4.0);
    let tip = sketch.point(27.0, 25.0);
    for (from, to) in [(foot, back), (back, tip), (foot, tip)] {
        sketch.line(from, to);
    }
    sketch
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (latitude, reach, style) = (values.angle("latitude")?, values.number("reach")?, values.number("style")?);
    let radius = reach + 9.0;

    stage.step("Rough drawing", "The rays of the hours and the side of the pointer, drawn by eye on a sheet.");
    let (drawn, pointer) = (rough_dial(), rough_pointer());
    let beside = Vec3::new(radius + 66.0, -14.0, -46.0);
    let lying = |origin: Vec3| Matrix { origin, ..Matrix::IDENTITY };
    let sheet = rounded_rectangle(at(-48.0, -40.0), at(48.0, 62.0), 5.0)?;
    let sheet = raise(&mut stage.shapes, &Frame { origin: beside - Vec3::Z * 2.3, ..Frame::WORLD }, &[sheet], 1.2)?;
    stage.show("Sheet with the rough drawing", Look::White, sheet)?;
    let rays = drawing(stage, &drawn.sketch, &lying(beside + Vec3::new(0.0, 4.0, 0.0)), 0.9)?;
    let side = drawing(stage, &pointer, &lying(beside + Vec3::new(-14.0, -34.0, 0.0)), 0.9)?;
    stage.mark("Rays as they were drawn", rays)?;
    stage.mark("Pointer as it was drawn", side)?;
    let before = drawing(stage, &drawn.sketch, &lying(Vec3::new(0.0, 0.0, 8.0)), 0.6)?;
    stage.before("Rays as they were drawn, above the dial", before)?;

    stage.step(
        "Hour angles",
        format!("Each ray is turned from noon by the angle for latitude {:.0} degrees.", latitude.to_degrees()),
    );
    let mut dial = rough_dial();
    let sketch = &mut dial.sketch;
    let circle_curve = sketch.circle(0, reach);
    sketch.constrain(Constraint::Vertical(1));
    sketch.dimension(Size::Offset { line: dial.across, to: Entity::Point(dial.noon) }, reach);
    sketch.constrain(Constraint::Coincident(dial.noon, Entity::Curve(circle_curve)));
    let shadow = |hour: i32| {
        let turn = f64::from(hour.abs()) * PI / 12.0;
        (latitude.sin() * turn.sin()).atan2(turn.cos())
    };
    for (&end, &hour) in dial.ends.iter().zip(&HOURS) {
        sketch.constrain(Constraint::Coincident(end, Entity::Curve(circle_curve)));
        sketch.dimension(Size::AngleAt { corner: 0, from: dial.noon, to: end }, shadow(hour));
    }
    let state = sketch.solve().map_err(Error::from)?;
    let places: Vec<Vec2> = dial.ends.iter().map(|&end| sketch.points[end].at).collect();
    for (hour, place) in [(1, places[5]), (3, places[7]), (5, places[9])] {
        let name = format!("End of the line {hour} hours after noon, to the east");
        stage.proof(name, place.x, "mm", reach * shadow(hour).sin());
    }
    stage.proof("Directions that can still move", state.free as f64, "", 0.0);

    stage.step("Pointer", format!("The edge is {style} mm along its slope, which is the latitude."));
    let mut side = rough_pointer();
    side.constrain(Constraint::Horizontal(0));
    side.constrain(Constraint::Vertical(1));
    side.dimension(Size::Distance { from: 0, to: 2, along: Along::Direction(latitude) }, style);
    side.dimension(Size::Angle { one: 0, two: 2, turned: false }, latitude);
    side.solve().map_err(Error::from)?;
    let tip = side.points[2].at;
    stage.proof("Height of the tip", tip.y, "mm", style * latitude.sin());
    stage.proof("Length of the base", side.points[1].at.x, "mm", style * latitude.cos());

    stage.step("Stone dial", "A round stone plate on a column with a square foot.");
    let plate = raise(&mut stage.shapes, &level(-5.0), &[circle(Vec3::ZERO, radius)], 5.0)?;
    stage.show("Dial", Look::White, plate)?;
    let column = rod(&mut stage.shapes, Vec3::new(0.0, 0.0, -40.0), Vec3::new(0.0, 0.0, -5.05), 14.0)?;
    stage.show("Column", Look::Grey, column)?;
    let foot = block(&mut stage.shapes, Vec3::new(-24.0, -24.0, -47.5), Vec3::new(24.0, 24.0, -40.05))?;
    stage.show("Foot", Look::Grey, foot)?;

    stage.step(
        "Lines and pointer",
        "The solved rays are raised on the plate as dark strips; the brass pointer stands at noon.",
    );
    let mut strips = Vec::new();
    for (place, &hour) in places.iter().zip(&HOURS).chain([(&dial.sketch.points[dial.noon].at, &0)]) {
        let way = *place * (1.0 / reach);
        let from = if hour == 0 { tip.x + 1.5 } else { 14.0 };
        let aside = Vec2::new(-way.y, way.x) * 0.45;
        let corners = [way * from + aside, way * from - aside, way * reach - aside, way * reach + aside];
        let outline = crate::draw::polygon(&corners.map(flat))?;
        strips.push(raise(&mut stage.shapes, &level(0.05), &[outline], 0.7)?);
    }
    stage.show("Hour lines", Look::Black, together(&strips)?)?;
    let mut studs = Vec::new();
    for place in places.iter().chain([&dial.sketch.points[dial.noon].at]) {
        let out = *place * ((reach + 4.0) / reach);
        studs.push(raise(&mut stage.shapes, &level(0.05), &[circle(flat(out), 1.6)], 1.2)?);
    }
    stage.show("Studs", Look::Brass, together(&studs)?)?;
    let corners = [at(0.0, 0.0), at(side.points[1].at.x, 0.0), flat(tip)];
    let outline = border((0..3).map(|i| line(corners[i], corners[(i + 1) % 3])).collect::<Result<Vec<_>>>()?);
    let plane = Frame { origin: Vec3::new(-0.8, 0.0, 0.05), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let pointer = raise(&mut stage.shapes, &plane, &[outline], 1.6)?;
    stage.show("Pointer", Look::Brass, pointer)?;

    stage.step("Sizes on the drawing", "Lines with tips show the height of the tip and the length of the noon line.");
    let lines = [
        dimension_line(stage, Vec3::new(-4.0, tip.x, 0.0), Vec3::new(-4.0, tip.x, tip.y))?,
        dimension_line(stage, Vec3::new(radius + 4.0, 0.0, 0.0), Vec3::new(radius + 4.0, reach, 0.0))?,
    ];
    stage.mark("Dimension lines", together(&lines)?)
}
