// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A ferris wheel: what belongs to the wheel turns with it, and the cabins hang upright.

use crate::draw::{at, block, polygon, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3, join, measure,
    pattern::{circle, circle_level, copies, joined},
    solid::{End, Revolve, cone, revolve},
    turn,
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "ferris_wheel",
    name: "Ferris wheel",
    about: "Two patterns around the same axle. The spokes and pins turn with the wheel: each copy is turned as far as \
            it has gone around. The cabins are copies that keep their direction: they travel on the same circle and \
            always hang straight down, as the real ones do.",
    look_at: "The yellow cabin and the two yellow spokes are the ones that are drawn. Turn the wheel and watch: the \
              spokes lean, the cabins never do. Change the number of cabins.",
    variants: &["full turn, part of a turn, symmetric", "full turn", "copies that keep their direction"],
    settings: &[
        Setting::count("cabins", "Cabins", 10, 6, 16),
        Setting::angle("turn", "Turn of the wheel", 14.0, 0.0, 90.0),
        Setting::length("radius", "Radius of the wheel", 200.0, 170.0, 230.0),
    ],
    build,
};

/// From one face of a rim to the other.
const INNER: f64 = 27.0;
const OUTER: f64 = 33.0;
/// Radius of the hub, and how far the cabins hang below their pins.
const HUB: f64 = 22.0;
const HANG: f64 = 58.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let cabins = values.count("cabins")?;
    let (turned, radius) = (values.angle("turn")?, values.number("radius")?);
    let height = radius + 74.0;
    let axle = Axis { origin: Vec3::new(0.0, 0.0, height), direction: Vec3::Y };

    stage.step("Stand", "A plate, two pairs of slanted legs and the axle.");
    stand(stage, height)?;

    stage.step("Rims and hub", "Two rings, turned from a small rectangle, and the hub between them.");
    let mut rims = Vec::new();
    for side in [-1.0, 1.0] {
        let (near, far) = (side * INNER, side * OUTER);
        let (near, far) = (near.min(far), near.max(far));
        let corners = [at(radius - 5.0, near), at(radius + 5.0, near), at(radius + 5.0, far), at(radius - 5.0, far)];
        rims.push(wheel(&mut stage.shapes, height, &corners)?);
    }
    stage.show("Rims", Look::Blue, together(&rims)?)?;
    let hub = rod(&mut stage.shapes, axle.origin - Vec3::Y * 38.0, axle.origin + Vec3::Y * 38.0, HUB)?;
    stage.show("Hub", Look::Steel, hub)?;

    stage.step(
        "One spoke on each side",
        "A thin rod from the hub to each rim, straight up, then turned with the wheel.",
    );
    let start = turn(&axle, turned)?;
    let spoke_pair: Vec<Body> = [-30.0, 30.0]
        .iter()
        .map(|y| {
            let foot = axle.origin + Vec3::new(0.0, *y, HUB - 3.0);
            let tip = axle.origin + Vec3::new(0.0, *y, radius - 3.0);
            let rod = rod(&mut stage.shapes, foot, tip, 3.0)?;
            echoes_kernel::moved(&mut stage.shapes, &rod, &start)
        })
        .collect::<Result<_>>()?;
    stage.show("The spokes that are drawn", Look::Yellow, together(&spoke_pair)?)?;

    stage.step(
        "Spokes around the axle",
        format!(
            "A full turn shared by {cabins}: one pair every {:.1} degrees, each turned with it.",
            360.0 / f64::from(cabins)
        ),
    );
    let places = circle(&axle, cabins, TAU, false)?;
    let spokes = joined(&mut stage.shapes, &[&spoke_pair[0], &spoke_pair[1]], &places)?;
    let others = copies_without_first(&mut stage.shapes, &spoke_pair, &places)?;
    let one_pair = measure(&stage.shapes, &spoke_pair[0])?.volume + measure(&stage.shapes, &spoke_pair[1])?.volume;
    stage.proof("Volume of all spokes", measure(&stage.shapes, &spokes)?.volume, "mm³", f64::from(cabins) * one_pair);
    stage.show("Spokes", Look::Aluminium, others)?;

    stage.step("Pins", "One pin between the rims at the end of each spoke: the same pattern.");
    let top = axle.origin + Vec3::Z * radius;
    let pin = rod(&mut stage.shapes, top - Vec3::Y * 31.0, top + Vec3::Y * 31.0, 3.0)?;
    let pin = echoes_kernel::moved(&mut stage.shapes, &pin, &start)?;
    let pins = joined(&mut stage.shapes, &[&pin], &places)?;
    stage.show("Pins", Look::Black, pins)?;

    stage.step("One cabin", "A round tub with four posts and a pointed roof, hanging from the first pin.");
    let pin_point = start.point(top);
    let cabin = cabin(&mut stage.shapes, pin_point)?;
    stage.show("The cabin that is drawn", Look::Yellow, cabin.clone())?;

    stage.step(
        "Cabins that stay upright",
        format!("{cabins} places on the same circle, but the copies are only shifted, never turned."),
    );
    let level = circle_level(&axle, pin_point, cabins, TAU, false)?;
    let made = copies(&mut stage.shapes, &cabin, &level)?;
    let one = measure(&stage.shapes, &cabin)?;
    let hang = one.centre.z - pin_point.z;
    // Second way to the same: where the pins went, turned around the axle.
    let mut mean = 0.0;
    for (copy, place) in made.iter().zip(&places) {
        mean += measure(&stage.shapes, copy)?.centre.z - place.point(pin_point).z;
    }
    stage.proof("Middle of a cabin below its pin, mean of all", mean / f64::from(cabins), "mm", hang);
    let mut all = 0.0;
    let mut colours: [Vec<Body>; 3] = Default::default();
    for (number, copy) in made.into_iter().enumerate().skip(1) {
        all += measure(&stage.shapes, &copy)?.volume;
        colours[number % 3].push(copy);
    }
    stage.proof("Volume of the copies", all, "mm³", f64::from(cabins - 1) * one.volume);
    for (copies, (name, look)) in
        colours.iter().zip([("Red cabins", Look::Red), ("Green cabins", Look::Green), ("White cabins", Look::White)])
    {
        stage.show(name, look, together(copies)?)?;
    }
    stage.note("Cabins", f64::from(cabins), "");
    Ok(())
}

/// The copies of the pair without the first place, which is the drawn pair itself.
fn copies_without_first(shapes: &mut Shapes, pair: &[Body], places: &[echoes_kernel::Matrix]) -> Result<Body> {
    let mut all = Vec::new();
    for body in pair {
        all.extend(copies(shapes, body, &places[1..])?);
    }
    together(&all)
}

/// A ring turned around the axle from corners given as radius and place along the axle.
fn wheel(shapes: &mut Shapes, height: f64, corners: &[Vec3]) -> Result<Body> {
    let origin = Vec3::new(0.0, 0.0, height);
    let place = Frame { origin, ..Frame::WORLD };
    let axis = Axis { origin, direction: Vec3::Y };
    revolve(shapes, &Revolve { place, borders: &[polygon(corners)?], axis, start: 0.0, end: TAU, solid: true })
}

fn cabin(shapes: &mut Shapes, pin: Vec3) -> Result<Body> {
    let upright = Frame { origin: pin, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: pin, direction: Vec3::Z };
    let turned = |shapes: &mut Shapes, corners: &[Vec3]| {
        let borders = [polygon(corners)?];
        revolve(shapes, &Revolve { place: upright, borders: &borders, axis, start: 0.0, end: TAU, solid: true })
    };
    let low = -HANG;
    let tub = [
        at(0.0, low),
        at(20.0, low),
        at(24.0, low + 17.0),
        at(21.0, low + 17.0),
        at(17.5, low + 4.0),
        at(0.0, low + 4.0),
    ];
    let tub = turned(shapes, &tub)?;
    let roof = turned(shapes, &[at(0.0, -22.0), at(27.0, -22.0), at(27.0, -20.0), at(0.0, -9.0)])?;
    let mut parts = vec![tub, roof];
    for (x, y) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        let foot = pin + Vec3::new(x * 15.5, y * 15.5, low + 14.0);
        parts.push(rod(shapes, foot, foot + Vec3::Z * (-21.0 - low - 14.0), 1.8)?);
    }
    // The hanger ends around the pin.
    let hanger = rod(shapes, pin + Vec3::Z * -13.0, pin + Vec3::Z * -3.0, 2.5)?;
    parts.push(hanger);
    join(shapes, &parts.iter().collect::<Vec<_>>())
}

fn stand(stage: &mut Stage, height: f64) -> Result<()> {
    let shapes = &mut stage.shapes;
    let plate = block(shapes, Vec3::new(-190.0, -85.0, -10.0), Vec3::new(190.0, 85.0, 0.0))?;
    let deck = block(shapes, Vec3::new(-55.0, -38.0, 0.0), Vec3::new(55.0, 38.0, 8.0))?;
    let mut legs = Vec::new();
    for y in [-56.0, 56.0] {
        for x in [-130.0, 130.0] {
            let foot = Vec3::new(x, y, -2.0);
            let top = Vec3::new(x * 0.04, y, height);
            legs.push(cone(shapes, End { centre: foot, radius: 8.0 }, End { centre: top, radius: 6.0 })?);
        }
        let share = 90.0 / height;
        let out = 130.0 * (1.0 - share) + 130.0 * 0.04 * share;
        legs.push(rod(shapes, Vec3::new(-out, y, 90.0), Vec3::new(out, y, 90.0), 4.0)?);
        legs.push(rod(shapes, Vec3::new(0.0, y - 8.0, height), Vec3::new(0.0, y + 8.0, height), 13.0)?);
    }
    let axle = rod(shapes, Vec3::new(0.0, -68.0, height), Vec3::new(0.0, 68.0, height), 8.0)?;
    stage.show("Plate", Look::Green, plate)?;
    stage.show("Boarding deck", Look::Wood, deck)?;
    stage.show("Legs", Look::Steel, together(&legs)?)?;
    stage.show("Axle", Look::Black, axle)
}
