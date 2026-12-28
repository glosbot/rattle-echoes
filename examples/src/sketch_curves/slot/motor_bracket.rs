// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A motor bracket that can be tilted and slid: every way of moving is a slot.

use super::{bent_area, largest, screw, sketch_wires, straight_area};
use crate::draw::{arc, at, level, raise, rod, rounded_rectangle, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Shapes, Vec3,
    curve::Segment,
    cut, join, measure, moved,
    sketch::{Drawing, shapes},
    turn,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "motor_bracket",
    name: "Adjustable motor bracket",
    about: "A motor that drives a belt must be moved until the belt is tight. Here it tilts about one screw while the \
            three other screws and the shaft run in slots that are bent about that screw. The base slides on straight \
            slots. The orange sketch on the left is what the upright plate was made from.",
    look_at: "Move the tilt and watch the screws travel along their bent slots. Move the slide and the whole bracket \
              runs under the two screws in the base, which stay in the board.",
    variants: &[
        "straight: by the centres, by the middle, by the whole length",
        "bent along an arc: by three points, by the centre",
    ],
    settings: &[
        Setting::angle("tilt", "Tilt of the motor", 5.0, -8.0, 8.0),
        Setting::length("slide", "Slide of the bracket", 6.0, -14.0, 14.0),
        Setting::length("screw", "Width of the screw slots", 5.5, 5.2, 7.0),
    ],
    build,
};

/// The pivot screw, in x and height on the upright plate, the spacing of the motor screws, and the plate thickness.
const PIVOT: (f64, f64) = (-23.5, 36.5);
const PITCH: f64 = 47.0;
const WALL: f64 = 6.0;
/// The farthest the motor tilts either way.
const SWING: f64 = 8.0 * PI / 180.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (tilt, slide, width) = (values.angle("tilt")?, values.number("slide")?, values.number("screw")?);
    // The upright plate faces the front: its sketch has x across and y up.
    let upright = Frame { origin: Vec3::Y * WALL, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let pivot = at(PIVOT.0, PIVOT.1);
    let turned = |x: f64, y: f64, angle: f64| {
        let (s, c) = angle.sin_cos();
        pivot + at(x * c - y * s, x * s + y * c)
    };

    stage.step(
        "Sketch of the upright",
        "The outline, one round hole for the pivot screw, three slots bent about it by its centre, and a wide slot for \
         the shaft bent through three points.",
    );
    let mut sketch = Drawing::default();
    sketch.trace(&[rounded_rectangle(at(-45.0, 2.0), at(45.0, 100.0), 6.0)?]);
    shapes::circle(&mut sketch, pivot, width / 2.0)?;
    let mut slots = 0.0;
    for (x, y) in [(PITCH, 0.0), (0.0, PITCH), (PITCH, PITCH)] {
        let begin = turned(x, y, -SWING);
        shapes::slot_bent(&mut sketch, pivot, begin, 2.0 * SWING, width)?;
        slots += bent_area(x.hypot(y), 2.0 * SWING, width);
    }
    // The shaft is half a pitch across and up from the pivot.
    let half = PITCH / 2.0;
    let way = [-SWING, 0.0, SWING].map(|angle| turned(half, half, angle));
    shapes::slot_along(&mut sketch, way[0], way[1], way[2], 31.0)?;
    slots += bent_area(half.hypot(half), 2.0 * SWING, 31.0);
    show_sketch(stage, &sketch, &pivot, &way)?;

    stage.step("Upright", "The area of the sketch with all its holes, pushed out to a plate of 6 mm.");
    let plate = raise(&mut stage.shapes, &upright, &largest(&sketch)?, WALL)?;
    let outline = 90.0 * 98.0 - (4.0 - PI) * 36.0;
    let volume = measure(&stage.shapes, &plate)?.volume;
    stage.proof("Volume of the upright", volume, "mm³", (outline - PI / 4.0 * width * width - slots) * WALL);

    stage.step(
        "Base",
        "Two straight slots by the centres of their ends let the bracket slide. A window for the cable is given by its \
         middle, two slots for straps by their whole length.",
    );
    let mut floor = Drawing::default();
    floor.trace(&[rounded_rectangle(at(-60.0, -42.0), at(60.0, 60.0), 8.0)?]);
    let travel = 40.0;
    for x in [-51.0, 51.0] {
        shapes::slot(&mut floor, at(x, -32.0), at(x, -32.0 + travel), 6.5)?;
    }
    shapes::slot_about(&mut floor, at(0.0, -28.0), at(18.0, -28.0), 9.0)?;
    for x in [-30.0, 30.0] {
        shapes::slot_overall(&mut floor, at(x - 10.0, 50.0), at(x + 10.0, 50.0), 5.0)?;
    }
    let base = raise(&mut stage.shapes, &level(0.0), &largest(&floor)?, 8.0)?;
    let holes = 2.0 * straight_area(travel, 6.5) + straight_area(36.0, 9.0) + 2.0 * straight_area(15.0, 5.0);
    let volume = measure(&stage.shapes, &base)?.volume;
    stage.proof("Volume of the base", volume, "mm³", (120.0 * 102.0 - (4.0 - PI) * 64.0 - holes) * 8.0);
    let ribs = gussets(&mut stage.shapes)?;
    let bracket = join(&stage.shapes, &[&base, &plate, &ribs[0], &ribs[1]])?;
    let slid = Matrix { origin: Vec3::Y * slide, ..Matrix::IDENTITY };
    let bracket = moved(&mut stage.shapes, &bracket, &slid)?;
    stage.show("Bracket", Look::Blue, bracket)?;

    stage.step("Motor", "Its shaft sits in the wide slot and its screws in the narrow ones. It turns about the pivot.");
    let axis = Axis { origin: Vec3::new(PIVOT.0, 0.0, PIVOT.1), direction: -Vec3::Y };
    let spin = turn(&axis, tilt)?;
    let place = |shapes: &mut Shapes, body: &Body| {
        let body = moved(shapes, body, &spin)?;
        moved(shapes, &body, &slid)
    };
    let shaft = Vec3::new(PIVOT.0 + half, 0.0, PIVOT.1 + half);
    let screws: Vec<Vec3> = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
        .map(|(a, b)| Vec3::new(PIVOT.0 + a * PITCH, 0.0, PIVOT.1 + b * PITCH))
        .to_vec();
    for (name, look, body) in motor(&mut stage.shapes, shaft, &screws)? {
        let body = place(&mut stage.shapes, &body)?;
        stage.show(name, look, body)?;
    }
    let heads = screws.iter().map(|at| screw(&mut stage.shapes, *at, -Vec3::Y, 2.5, 12.0));
    let heads = together(&heads.collect::<Result<Vec<_>>>()?)?;
    let heads = place(&mut stage.shapes, &heads)?;
    stage.show("Motor screws", Look::Steel, heads)?;

    stage.step("Board", "The screws of the base stay in this board when the bracket slides.");
    let fixed = [Vec3::new(-51.0, -12.0, 8.0), Vec3::new(51.0, -12.0, 8.0)];
    let outline = rounded_rectangle(at(-74.0, -36.0), at(74.0, 14.0), 4.0)?;
    let board = raise(&mut stage.shapes, &level(-16.0), &[outline], 16.0)?;
    let drills = fixed.iter().map(|top| rod(&mut stage.shapes, *top - Vec3::Z * 20.0, *top, 3.05));
    let drills = drills.collect::<Result<Vec<_>>>()?;
    let board = cut(&stage.shapes, &board, &drills.iter().collect::<Vec<_>>())?;
    stage.show("Board", Look::Wood, board)?;
    let long: Result<Vec<Body>> = fixed.iter().map(|at| screw(&mut stage.shapes, *at, Vec3::Z, 3.0, 20.0)).collect();
    stage.show("Screws in the board", Look::Steel, together(&long?)?)?;
    stage.note("Shaft moves along its slot", half.hypot(half) * tilt, "mm");
    Ok(())
}

/// The sketch of the upright, floating to the left of the bracket, with the dots and arcs that place its slots.
fn show_sketch(stage: &mut Stage, sketch: &Drawing, pivot: &Vec3, way: &[Vec3; 3]) -> Result<()> {
    let aside = Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::new(-135.0, 0.0, 0.0) };
    sketch_wires(stage, "Sketch of the upright", sketch, &aside, 1.3)?;
    let reach = 2.0_f64.sqrt() * PITCH / 2.0;
    let paths = [(PITCH, 0.0), (PITCH, PI / 2.0), (PITCH * 2.0_f64.sqrt(), PI / 4.0), (reach, PI / 4.0)];
    let paths: Vec<Segment> = paths.iter().map(|&(r, a)| arc(*pivot, r, a - 1.4 * SWING, a + 1.4 * SWING)).collect();
    let thin = wires(&mut stage.shapes, &paths, 0.6)?;
    let thin = moved(&mut stage.shapes, &thin, &aside)?;
    stage.mark("Middle lines of the bent slots", thin)?;
    let points: Vec<Vec3> = [*pivot, way[0], way[1], way[2]].map(|p| aside.point(p)).to_vec();
    let balls = crate::draw::dots(&mut stage.shapes, &points, 3.5)?;
    stage.mark("Pivot and three points of the shaft slot", balls)
}

/// Two triangular ribs that hold the upright to the base.
fn gussets(shapes: &mut Shapes) -> Result<Vec<Body>> {
    let corners = [at(WALL, 8.0), at(42.0, 8.0), at(WALL, 62.0)];
    let outline = crate::draw::polygon(&corners)?;
    [39.0, -45.0]
        .iter()
        .map(|&x| {
            let side = Frame { origin: Vec3::X * x, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
            raise(shapes, &side, std::slice::from_ref(&outline), WALL)
        })
        .collect()
}

/// The motor behind the plate, its boss in the shaft slot and its pulley in front.
fn motor(shapes: &mut Shapes, shaft: Vec3, screws: &[Vec3]) -> Result<Vec<(&'static str, Look, Body)>> {
    let y = |v: f64| Vec3::new(shaft.x, v, shaft.z);
    let square = |shapes: &mut Shapes, from: f64, to: f64, radius: f64| -> Result<Body> {
        let face = Frame { origin: y(to), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let outline = rounded_rectangle(at(-30.0, -30.0), at(30.0, 30.0), radius)?;
        raise(shapes, &face, &[outline], to - from)
    };
    let cap = square(shapes, WALL, 14.0, 5.0)?;
    let boss = rod(shapes, y(3.0), y(WALL), 15.0)?;
    let front = join(shapes, &[&cap, &boss])?;
    let holes: Result<Vec<Body>> =
        screws.iter().map(|at| rod(shapes, *at + Vec3::Y * 5.0, *at + Vec3::Y * 13.0, 2.6)).collect();
    let holes = holes?;
    let front = cut(shapes, &front, &holes.iter().collect::<Vec<_>>())?;
    let stator = square(shapes, 14.0, 44.0, 9.0)?;
    let rear = square(shapes, 44.0, 52.0, 5.0)?;
    let axle = rod(shapes, y(-24.0), y(3.0), 4.0)?;
    let core = rod(shapes, y(-20.0), y(-7.0), 10.0)?;
    let inner = rod(shapes, y(-22.0), y(-19.0), 14.0)?;
    let outer = rod(shapes, y(-9.0), y(-6.0), 14.0)?;
    let pulley = join(shapes, &[&core, &inner, &outer])?;
    let bore = rod(shapes, y(-30.0), y(0.0), 4.05)?;
    let pulley = cut(shapes, &pulley, &[&bore])?;
    Ok(vec![
        ("Motor front", Look::Aluminium, front),
        ("Motor stator", Look::Black, stator),
        ("Motor back", Look::Aluminium, rear),
        ("Shaft", Look::Steel, axle),
        ("Pulley", Look::Brass, pulley),
    ])
}
