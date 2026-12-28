// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Curves thrown straight down: circles on a flat card become the spots of a round shell.

use super::{cord, curves, drawn};
use crate::draw::{arc, at, circle, level, line, raise, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Result, Shapes, Vec3,
    curve::Segment,
    cut, intersect,
    solid::sphere,
    surface::Surface,
    topology,
    view::{Throw, project_on},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "ladybird",
    name: "Ladybird with thrown spots",
    about: "A toy ladybird of painted wood. The line between the wings, the collar and seven round spots are drawn on a flat \
            card. From there they fall straight down onto the round shell, and black cords lie where they land.",
    look_at: "Look straight from above: every spot is a true circle and lies under its circle on the card. From the side the \
              outer spots are long, because the shell is steep there. Move the spots further out and watch them stretch.",
    variants: &["along a direction"],
    settings: &[
        Setting::length("spot", "Radius of the spots", 4.5, 2.5, 5.5),
        Setting::length("out", "Outer spots, distance from the middle", 18.0, 14.0, 21.0),
        Setting::length("cord", "Thickness of the cords", 1.2, 0.8, 2.0),
        Setting::length("card", "Height of the card", 48.0, 38.0, 65.0),
    ],
    build,
};

/// The radius of the shell, and where it is cut off below.
const SHELL: f64 = 30.0;
const LOW: f64 = 3.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (spot, out, thick) = (values.number("spot")?, values.number("out")?, values.number("cord")?);

    stage.step("Shell", "The upper part of a ball with a radius of 30 mm.");
    let shell = dome(&mut stage.shapes, SHELL)?;
    stage.before("Shell without lines", shell.clone())?;

    stage.step("Drawing", format!("One line, one arc and seven circles with a radius of {spot} mm on a clear card."));
    let places = [
        at(0.0, -13.0),
        at(-out * 0.62, -7.0),
        at(out * 0.62, -7.0),
        at(-out, 5.0),
        at(out, 5.0),
        at(-9.0, 18.0),
        at(9.0, 18.0),
    ];
    let circles: Vec<Segment> = places.iter().map(|place| arc(*place, spot, 0.0, TAU)).collect();
    let collar = arc(at(0.0, -50.0), 28.0, 0.75, TAU / 2.0 - 0.75);
    // The seam between the wings begins behind the spot in the middle.
    let seam = line(at(0.0, spot + 0.9 * thick - 13.0), at(0.0, 35.0))?;
    let lines = [collar, seam];
    let card = level(values.number("card")?);
    let paper = raise(&mut stage.shapes, &card, &[rounded_rectangle(at(-33.0, -36.0), at(33.0, 36.0), 4.0)?], -1.0)?;
    stage.show("Card", Look::Clear, paper)?;
    let all: Vec<Segment> = circles.iter().chain(&lines).cloned().collect();
    let ink = drawn(&mut stage.shapes, &card, &all, 0.9)?;
    stage.mark("Drawing on the card", ink)?;

    stage.step("Throw", "Every curve falls straight down onto the round face. What misses the shell is left out.");
    let faces = topology(&stage.shapes, &shell)?;
    let is_round =
        |face: &echoes_kernel::Face| matches!(stage.shapes.surfaces[face.surface as usize], Surface::Sphere { .. });
    let round: Vec<u32> =
        (0..).zip(&faces.faces).filter(|(_, face)| is_round(face)).map(|(number, _)| number).collect();
    let down = Throw::Along(-Vec3::Z);
    let mut cords = Vec::new();
    let mut from_above = 0.0;
    for (number, curve) in all.iter().enumerate() {
        let found = project_on(&stage.shapes, (&shell, &faces), Some(&round), std::slice::from_ref(curve), down)?;
        for curve in curves(&found.wires) {
            if number == 3 {
                stage.note("One outer spot, length around it on the shell", curve.length(), "mm");
                from_above = seen_from_above(&curve);
            }
            cords.push(cord(&mut stage.shapes, &curve, thick, |p| p * (1.0 / p.length()))?);
        }
    }
    stage.proof("The same spot seen from above, length around it", from_above, "mm", TAU * spot);

    stage.step(
        "Paint",
        "Black cords lie on the shell where the curves landed, and the spots inside of them are painted black.",
    );
    stage.show("Shell", Look::Red, shell)?;
    let above = dome(&mut stage.shapes, SHELL + 0.4)?;
    let below = dome(&mut stage.shapes, SHELL + 0.02)?;
    // The middle of a cord lies a little further out than the curve that it touches.
    let more = 1.0 + (thick / 2.0 + 0.01) / SHELL;
    let mut spots = Vec::new();
    for place in places {
        let inside = circle(place * more, spot * more - thick / 2.0 - 0.02);
        let column = raise(&mut stage.shapes, &level(LOW + 1.0), &[inside], 40.0)?;
        let cap = intersect(&stage.shapes, &column, &above)?;
        spots.push(cut(&stage.shapes, &cap, &[&below])?);
    }
    stage.show("Spots", Look::Black, together(&spots)?)?;
    stage.show("Cords", Look::Black, together(&cords)?)?;

    stage.step("Head and legs", "A black head with white eyes, two feelers and six legs.");
    let middle = Vec3::new(0.0, -29.0, 9.0);
    let head = sphere(&mut stage.shapes, middle, 10.0)?;
    let room = dome(&mut stage.shapes, SHELL + 0.1)?;
    let head = cut(&stage.shapes, &head, &[&room])?;
    let mut black = Vec::new();
    let mut white = Vec::new();
    for side in [-1.0, 1.0] {
        let eye = sphere(&mut stage.shapes, middle + Vec3::new(side * 5.5, -6.5, 4.5), 2.6)?;
        white.push(cut(&stage.shapes, &eye, &[&head])?);
        let tip = middle + Vec3::new(side * 9.0, -9.0, 15.0);
        black.push(rod(&mut stage.shapes, middle + Vec3::new(side * 3.7, -3.7, 8.7), tip, 0.6)?);
        black.push(sphere(&mut stage.shapes, tip + Vec3::Z * 1.8, 1.7)?);
        for y in [-15.0, 0.0, 15.0] {
            let hip = Vec3::new(side * 19.0, y, LOW - 1.6);
            let foot = Vec3::new(side * 34.0, y * 1.35, -4.0);
            black.push(rod(&mut stage.shapes, hip, foot, 1.4)?);
        }
    }
    stage.show("Head", Look::Black, head)?;
    stage.show("Eyes", Look::White, together(&white)?)?;
    stage.show("Feelers and legs", Look::Black, together(&black)?)
}

/// The part of a ball above the plane on which the shell ends.
fn dome(shapes: &mut Shapes, radius: f64) -> Result<Body> {
    let ball = sphere(shapes, Vec3::ZERO, radius)?;
    let room = raise(shapes, &level(LOW), &[circle(Vec3::ZERO, 50.0)], 50.0)?;
    intersect(shapes, &ball, &room)
}

/// The length of a curve seen from above, in many short steps.
fn seen_from_above(curve: &Segment) -> f64 {
    const STEPS: u32 = 50_000;
    let place = |step: u32| {
        let p = curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(step) / f64::from(STEPS));
        at(p.x, p.y)
    };
    (0..STEPS).map(|step| (place(step + 1) - place(step)).length()).sum()
}
