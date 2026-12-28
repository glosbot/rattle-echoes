// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A coat rack: four hooks begin as the same short bent wire, and each tip goes on in another way.

use crate::draw::{polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline, curve_tools::Extend},
    join,
    solid::{PathCorners, Pipe, PipeSection, pipe, sphere},
};
use std::sync::Arc;
pub(super) const EXAMPLE: Example = Example {
    key: "coat_rack",
    name: "Coat rack with four hooks",
    about: "Four wire hooks on a wooden board. All begin as the same short bent wire. The red part is what the \
            operation added: the first goes on straight, the second on a circle, the third as the wire itself bends, \
            and the fourth up to a pin on the board.",
    look_at: "Compare the red tips from left to right. Switch on the yellow ring: the second tip runs on the circle \
              that the wire has at its end. Change the length of the red pieces or the height of the pin.",
    variants: &["straight, round, as it bends, up to a point"],
    settings: &[
        Setting::length("added", "Length of the added pieces", 40.0, 10.0, 48.0),
        Setting::length("dip", "How far the start wire dips", 22.0, 16.0, 28.0),
        Setting::length("pin", "Height of the pin for the fourth hook", 40.0, 30.0, 46.0),
        Setting::choice(
            "smooth",
            "What the fourth hook keeps at the joint",
            &["direction and bend", "direction only", "also how the bend changes"],
        ),
    ],
    build,
};

/// Wire thickness, knob radius and where the hooks stand along the board.
const WIRE: f64 = 7.0;
const KNOB: f64 = 5.5;
const PLACES: [f64; 4] = [-93.0, -31.0, 31.0, 93.0];

/// The board: `out` points away from its front, `side` runs along it.
#[derive(Clone, Copy)]
struct Wall {
    out: Vec3,
    side: Vec3,
}

impl Wall {
    /// A point by its place along the board, its distance from the front and its height.
    fn at(self, along: f64, out: f64, up: f64) -> Vec3 {
        self.side * along + self.out * out + Vec3::Z * up
    }
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (added, dip, pin) = (values.number("added")?, values.number("dip")?, values.number("pin")?);
    let order = match values.choice("smooth")? {
        "direction only" => 1,
        "also how the bend changes" => 3,
        _ => 2,
    };
    // Turned, so that one sees the hooks from the side as well.
    let turn = (-12f64).to_radians();
    let out = Vec3::new(turn.cos(), turn.sin(), 0.0);
    let wall = Wall { out, side: Vec3::Z.cross(out) };

    stage.step("Board", "A wooden board of 250 x 95 x 18 mm with a round brass plate for each hook.");
    let outline = polygon(&[
        wall.at(-125.0, 0.0, 0.0),
        wall.at(125.0, 0.0, 0.0),
        wall.at(125.0, -18.0, 0.0),
        wall.at(-125.0, -18.0, 0.0),
    ])?;
    let level = Frame { origin: Vec3::Z * -40.0, ..Frame::WORLD };
    let board = raise(&mut stage.shapes, &level, &[outline], 95.0)?;
    stage.show("Board", Look::Wood, board)?;
    let mut plates = Vec::new();
    for along in PLACES {
        plates.push(rod(&mut stage.shapes, wall.at(along, 0.0, 0.0), wall.at(along, 3.0, 0.0), 9.0)?);
    }
    plates.push(rod(&mut stage.shapes, wall.at(PLACES[3], 0.0, pin), wall.at(PLACES[3], 3.0, pin), 7.0)?);
    stage.show("Plates", Look::Brass, crate::draw::together(&plates)?)?;

    stage.step(
        "The same wire four times",
        format!("A wire of {WIRE} mm that leaves the board, dips {dip} mm and turns up. Its end still points up."),
    );
    let starts = PLACES.map(|along| start_wire(wall, along, dip));
    for (number, start) in starts.iter().enumerate() {
        let body = wire(&mut stage.shapes, start)?;
        stage.show(format!("Start wire {}", number + 1), Look::Steel, body)?;
    }

    // The bend at the end of a cubic curve, from its last three points: two thirds of the distance of the third to the
    // line of the last edge, divided by the square of that edge.
    let points = corners(wall, PLACES[1], dip);
    let edge = points[3] - points[2];
    let bend = 2.0 / 3.0 * edge.cross(points[2] - points[1]).length() / edge.length().powi(3);
    let radius = 1.0 / bend;

    stage.step("Straight", format!("The first tip goes on straight ahead for {added} mm."));
    let straight = starts[0].extension(true, added, Extend::Straight)?;
    stage.proof("First hook: length of the straight piece", straight.length(), "mm", added);
    stage.proof(
        "First hook: from the joint to the tip",
        (straight.end_point() - straight.start_point()).length(),
        "mm",
        added,
    );
    let body = tip(&mut stage.shapes, &straight)?;
    stage.show("Added straight", Look::Red, body)?;

    stage.step(
        "Round",
        format!("The second tip goes on for {added} mm on the circle that bends as the wire does at its end."),
    );
    let round = starts[1].extension(true, added, Extend::Round)?;
    if let Curve::Circle { radius: found, .. } = &round.curve {
        stage.proof("Second hook: radius of the added arc", *found, "mm", radius);
        let chord = 2.0 * radius * (added * bend / 2.0).sin();
        stage.proof(
            "Second hook: from the joint to the tip",
            (round.end_point() - round.start_point()).length(),
            "mm",
            chord,
        );
        let whole = Segment { curve: round.curve.clone(), start: 0.0, end: std::f64::consts::TAU };
        let ring = crate::draw::wires(&mut stage.shapes, [&whole], 1.0)?;
        stage.tool("Circle of the bend", ring)?;
    }
    let body = tip(&mut stage.shapes, &round)?;
    stage.show("Added round", Look::Red, body)?;

    stage.step(
        "As it bends",
        "The third tip goes on as the curve itself does: the same polynomial, only further. It curls back.",
    );
    let natural = starts[2].extension(true, added, Extend::Natural)?;
    let points = corners(wall, PLACES[2], dip);
    let off = (natural.end_point() - bezier(&points, natural.end)).length();
    stage.proof("Third hook: tip on the curve of the start wire", off, "mm", 0.0);
    stage.proof("Third hook: length of the added piece", walked(&points, 1.0, natural.end), "mm", added);
    let body = tip(&mut stage.shapes, &natural)?;
    stage.show("Added as it bends", Look::Red, body)?;

    stage.step(
        "Up to a point",
        format!("The fourth tip is led on to a pin {pin} mm above its plate, and closes the hook to a loop."),
    );
    let goal = wall.at(PLACES[3], 3.0, pin);
    let closing = starts[3].extension_to(true, goal, order)?;
    stage.proof("Fourth hook: height of the end", closing.end_point().z, "mm", pin);
    stage.note("Fourth hook: length of the added piece", closing.length(), "mm");
    let body = wire(&mut stage.shapes, &closing)?;
    stage.show("Added up to the pin", Look::Red, body)?;
    Ok(())
}

/// The four points that pull the start wire.
fn corners(wall: Wall, along: f64, dip: f64) -> [Vec3; 4] {
    [(3.0, 0.0), (28.0, -dip), (52.0, -dip), (58.0, -2.0)].map(|(out, up)| wall.at(along, out, up))
}

/// The short bent wire: one cubic curve from its four points, from parameter 0 to 1.
fn start_wire(wall: Wall, along: f64, dip: f64) -> Segment {
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    let spline = Spline { degree: 3, knots, points: corners(wall, along, dip).to_vec(), weights: Vec::new() };
    Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
}

/// A point of the cubic curve, also beyond its end, worked out apart from the kernel.
fn bezier(p: &[Vec3; 4], t: f64) -> Vec3 {
    let s = 1.0 - t;
    p[0] * s.powi(3) + p[1] * (3.0 * s * s * t) + p[2] * (3.0 * s * t * t) + p[3] * t.powi(3)
}

/// The length of the cubic curve between two parameters, by adding up many short straight ways.
fn walked(p: &[Vec3; 4], from: f64, to: f64) -> f64 {
    let step = (to - from) / 20_000.0;
    let at = |i: u32| bezier(p, from + step * f64::from(i));
    (0..20_000).map(|i| (at(i + 1) - at(i)).length()).sum()
}

/// A round wire along a curve.
fn wire(shapes: &mut Shapes, path: &Segment) -> Result<Body> {
    let wire = Pipe {
        path: std::slice::from_ref(path),
        section: PipeSection::Round,
        size: WIRE,
        wall: None,
        corners: PathCorners::Cut,
        part: 1.0,
    };
    pipe(shapes, &wire)
}

/// An added wire with a knob on its tip.
fn tip(shapes: &mut Shapes, path: &Segment) -> Result<Body> {
    let body = wire(shapes, path)?;
    let knob = sphere(shapes, path.end_point(), KNOB)?;
    join(shapes, &[&body, &knob])
}
