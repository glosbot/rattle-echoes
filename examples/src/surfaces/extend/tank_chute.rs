// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A feed chute and an exhaust duct of a tank: their plates grow until they end on the round tank and under the roof.

use crate::draw::{circle, level, raise, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Vec3,
    curve::Segment,
    measure,
    solid::cuboid,
    surface::{Beyond, Surface, extend_to, offset},
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "tank_chute",
    name: "Tank with chute and duct",
    about: "Only short stubs are drawn for the chute into a round tank and for the duct from its lid. Their plates then \
            grow until they arrive: the chute at the curved wall of the tank, the duct at the slanted roof above. Each \
            new border lies exactly in the face that it grew up to.",
    look_at: "The red lines are where the stubs ended. The chute does not run at the middle of the tank, so its two \
              side plates arrive at different lengths. Move it aside, tilt it, or slope the roof.",
    variants: &["up to a given face"],
    settings: &[
        Setting::length("aside", "Chute off the middle of the tank", 25.0, 0.0, 35.0),
        Setting::angle("fall", "Fall of the chute", 28.0, 15.0, 35.0),
        Setting::angle("roof", "Slope of the roof", 22.0, 8.0, 30.0),
    ],
    build,
};

/// Radius and height of the tank; where the chute begins, its half width and the height of its sides.
const TANK: f64 = 80.0;
const TALL: f64 = 150.0;
const START: f64 = 200.0;
const HALF: f64 = 30.0;
const SIDES: f64 = 28.0;
const STUB: f64 = 35.0;
/// The duct: where its middle lies, its half width, and how high the roof is over the middle of the tank.
const DUCT: f64 = -25.0;
const WIDE: f64 = 22.0;
const ROOF: f64 = 130.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (aside, fall, roof) = (values.number("aside")?, values.angle("fall")?, values.angle("roof")?);
    let top = TALL / 2.0;

    stage.step("Tank", format!("A round tank of {} mm across.", 2.0 * TANK));
    let tank = raise(&mut stage.shapes, &level(-top), &[circle(Vec3::ZERO, TANK)], TALL)?;
    stage.show("Tank", Look::Grey, tank)?;

    stage.step("Stubs", "Floor and sides of a short chute, and the four plates of a short duct on the lid.");
    let down = Vec3::new(-fall.cos(), 0.0, -fall.sin());
    let up = Vec3::new(-fall.sin(), 0.0, fall.cos());
    let origin = Vec3::new(START, aside, 45.0);
    let frame = Frame { origin: origin + down * (STUB / 2.0) + up * (SIDES / 2.0), x: down, y: -Vec3::Y, z: up };
    let trough = cuboid(&mut stage.shapes, &frame, Vec3::new(STUB, 2.0 * HALF, SIDES))?;
    let chute = plates(stage, &trough, |centre| {
        let out = centre - frame.origin;
        // The floor and the two sides; not the lid and not the two ends
        out.dot(down).abs() < 0.1 && out.dot(up) < 0.1
    })?;
    stage.before("Stub of the chute", chute.clone())?;
    let frame = Frame { origin: Vec3::new(DUCT, 0.0, top + 10.0), ..Frame::WORLD };
    let box_ = cuboid(&mut stage.shapes, &frame, Vec3::new(2.0 * WIDE, 2.0 * WIDE, 20.0))?;
    let duct = plates(stage, &box_, |centre| (centre.z - frame.origin.z).abs() < 0.1)?;
    stage.before("Stub of the duct", duct.clone())?;

    stage.step("Roof", "The slanted roof over the tank; its lower face is the one the duct grows up to.");
    let lean = Vec3::new(roof.sin(), 0.0, roof.cos());
    let along = Vec3::new(roof.cos(), 0.0, -roof.sin());
    let under = Vec3::new(0.0, 0.0, top + ROOF);
    let place = Frame { origin: under + lean * 3.0 - along * 10.0, x: along, y: Vec3::Y, z: lean };
    let slab = cuboid(&mut stage.shapes, &place, Vec3::new(150.0, 130.0, 6.0))?;
    stage.show("Roof", Look::Clear, slab)?;

    stage.step("Chute grows", "Each of the three plates goes on until it meets the wall of the tank.");
    let wall = Surface::Cylinder { frame: Frame::WORLD, radius: TANK };
    let end = origin + down * STUB;
    let (long, marks) = grown(stage, &chute, &wall, |m| (m - end).dot(down).abs() < 0.1)?;
    let area = chute_area(aside, fall);
    stage.proof("Area of the chute", measure(&stage.shapes, &long)?.area, "mm²", area);
    stage.show("Chute", Look::Yellow, long)?;

    stage.step("Duct grows", "All four plates of the duct go on up to the plane of the roof.");
    let plane = Surface::Plane { frame: Frame { origin: under, x: along, y: Vec3::Y, z: lean } };
    let (long, more) = grown(stage, &duct, &plane, |m| (m.z - top - 20.0).abs() < 0.1)?;
    // Four equal plates: together as much as the way around times the height over the middle of the duct
    let height = ROOF - DUCT * roof.tan();
    stage.proof("Area of the duct", measure(&stage.shapes, &long)?.area, "mm²", 8.0 * WIDE * height);
    stage.show("Duct", Look::Blue, long)?;
    let all: Vec<Segment> = marks.into_iter().chain(more).collect();
    let marks = wires(&mut stage.shapes, &all, 3.0)?;
    stage.mark("Where the stubs ended", together(&[marks])?)
}

/// The faces of a box with these centres, as a surface body.
fn plates(stage: &mut Stage, body: &Body, choose: impl Fn(Vec3) -> bool) -> Result<Body> {
    let parts = topology(&stage.shapes, body)?;
    let faces: Vec<u32> = (0..).zip(&parts.faces).filter(|(_, face)| choose(face.centre)).map(|(i, _)| i).collect();
    offset(&mut stage.shapes, body, &parts, &faces, 0.0)
}

/// The surface with the free edges whose middle passes the test grown up to `to`, and these edges as they were.
fn grown(stage: &mut Stage, sheet: &Body, to: &Surface, choose: impl Fn(Vec3) -> bool) -> Result<(Body, Vec<Segment>)> {
    let parts = topology(&stage.shapes, sheet)?;
    let (mut edges, mut before) = (Vec::new(), Vec::new());
    for (number, edge) in (0..).zip(&parts.edges) {
        let curve = &edge.curve;
        if edge.faces.len() == 1 && choose(curve.curve.point((curve.start + curve.end) / 2.0)) {
            edges.push(number);
            before.push(Segment { curve: curve.curve.clone(), start: curve.start, end: curve.end });
        }
    }
    let grown = extend_to(&mut stage.shapes, sheet, &parts, &edges, to, Beyond::Surface)?;
    Ok((grown, before))
}

/// By hand: a plate at the distance y from the middle plane of the tank meets its wall at x = √(r² - y²). The floor is
/// that way summed over its width; a side plate, whose upper points start further back, over its height.
fn chute_area(aside: f64, fall: f64) -> f64 {
    let wall = |y: f64| (TANK * TANK - y * y).sqrt();
    // The integral of the above from 0 to y
    let sum = |y: f64| (y * wall(y) + TANK * TANK * (y / TANK).asin()) / 2.0;
    let (one, two) = (aside - HALF, aside + HALF);
    let floor = 2.0 * HALF * START - (sum(two) - sum(one));
    let side = |y: f64| SIDES * (START - wall(y)) - SIDES * SIDES * fall.sin() / 2.0;
    (floor + side(one) + side(two)) / fall.cos()
}
