// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A stair with its iron balustrade: a rail that runs round corners, and bars with a twist.

use crate::draw::{at, block, circle, level, line, polygon, raise, rectangle, rod, round_hole, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    join, measure, moved,
    solid::{PathCorners, Sweep, Ways, sweep, sweep_by},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "stair",
    name: "Model of a stair with an iron balustrade",
    about: "A model, one to ten, of a stair that turns at a landing. The hand rail is one tube carried along a single \
            path with a curl, slopes and corners. A second rail has its corners rounded, and three of the balusters \
            are square bars that turn on their way up.",
    look_at: "Follow the rail from the curl at the bottom to the top: at every corner the two runs meet in a mitre. \
              Compare that with the round corners of the grey rail, turn the copper bars more or less, and look into \
              the open upper end of the tube.",
    variants: &[
        "circle along a line, an arc or a spline",
        "path with sharp corners, mitred",
        "path with corners, cut half way",
        "path with corners rounded by the outline",
        "outline that turns on its way",
        "outline with holes",
    ],
    settings: &[
        Setting::angle("twist", "Turn of each baluster", 270.0, 0.0, 540.0),
        Setting::length("tube", "Diameter of the rail", 6.0, 4.5, 7.5),
        Setting::count("steps", "Risers in each flight", 5, 4, 7),
    ],
    build,
};

/// Going and rise of a step, width of the stair, and height of the rail above the line of the noses.
const GOING: f64 = 28.0;
const RISE: f64 = 17.5;
const WIDE: f64 = 100.0;
const HIGH: f64 = 90.0;
/// How far the rail lies inside the outer edge, the radius of its curl and half the side of a bar.
const IN: f64 = 6.0;
const CURL: f64 = 14.0;
const BAR: f64 = 1.1;
/// The length of the turned part of a baluster.
const TURNED: f64 = 30.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let steps = values.count("steps")?;
    let n = f64::from(steps);
    let tube = values.number("tube")?;
    // Where the first flight ends and the outer edge of the second one is.
    let (turn, edge) = ((n - 1.0) * GOING, (n - 1.0) * GOING + WIDE);
    let (rail_x, rail_y) = (edge - IN, IN);

    stage.step("Stair", format!("Two flights of {steps} risers and a landing, 100 mm wide."));
    let stair = stair(&mut stage.shapes, steps)?;
    stage.show("Stair", Look::Grey, stair)?;

    stage.step(
        "Hand rail",
        format!(
            "A tube of {tube} mm with a wall of 0.6 mm along one path: an arc for the curl, then straight runs. At each \
             corner the walls of the two runs are cut half way between them."
        ),
    );
    let low = RISE + HIGH;
    let top = n * RISE + HIGH;
    let upper = top + n * RISE;
    let points = [
        Vec3::new(-8.0, rail_y, low),
        Vec3::new(0.0, rail_y, low),
        Vec3::new(turn, rail_y, top),
        Vec3::new(rail_x, rail_y, top),
        Vec3::new(rail_x, WIDE - GOING, top),
        Vec3::new(rail_x, WIDE - GOING + n * GOING, upper),
        Vec3::new(rail_x, WIDE - GOING + n * GOING + 35.0, upper),
    ];
    let frame = Frame::new(Vec3::new(-8.0, rail_y - CURL, low), -Vec3::Z, -Vec3::Y).ok_or_else(plane)?;
    let curl = Segment { curve: Curve::Circle { frame, radius: CURL }, start: 0.0, end: PI };
    let mut path = vec![curl];
    for pair in points.windows(2) {
        path.push(line(pair[0], pair[1])?);
    }
    let place = Frame::new(path[0].start_point(), -Vec3::X, Vec3::Y).ok_or_else(plane)?;
    let outline = [circle(Vec3::ZERO, tube / 2.0), round_hole(Vec3::ZERO, tube / 2.0 - 0.6)];
    let step =
        Sweep { place, borders: &outline, path: &path, keeps_direction: false, twist: 0.0, scale: 1.0, solid: true };
    let rail = sweep(&mut stage.shapes, &step)?;
    let length = PI * CURL + points.windows(2).map(|p| (p[1] - p[0]).length()).sum::<f64>();
    let ring = PI * ((tube / 2.0).powi(2) - (tube / 2.0 - 0.6).powi(2));
    let volume = measure(&stage.shapes, &rail)?.volume;
    stage.note("Length of the path", length, "mm");
    // A mitre takes from one side of the path what it adds to the other one.
    stage.proof("Volume of the rail", volume, "mm³", ring * length);
    let wire = wires(&mut stage.shapes, &path, 0.8)?;
    stage.tool("Path of the rail", wire)?;
    stage.show("Hand rail", Look::Brass, rail)?;

    inner(stage, steps, tube)?;

    let twist = values.angle("twist")?;
    stage.step(
        "Balusters",
        format!(
            "Square bars of 2.2 mm. In their middle the square turns by {} degrees on its way up.",
            twist.to_degrees().round()
        ),
    );
    let slope = RISE / GOING;
    // How far the underside of a sloping rail lies under its middle.
    let under = tube / 2.0 * (1.0 + slope * slope).sqrt() - 0.2;
    // Plain lower and upper ends and the turned middles lie apart from each other, so nothing has to be joined.
    let (mut ends, mut middles) = (Vec::new(), Vec::new());
    let (stepped, landed) = (HIGH + GOING * slope * 0.5 - under, HIGH - tube / 2.0 + 0.2);
    let first = baluster(stage, stepped, twist)?;
    let level = baluster(stage, landed, twist)?;
    let mut places = Vec::new();
    for i in 0..steps - 1 {
        let along = GOING * (f64::from(i) + 0.5);
        places.push((&first, Vec3::new(along, rail_y, RISE * f64::from(i + 1)), stepped));
        places.push((&first, Vec3::new(rail_x, WIDE + along, (n + f64::from(i + 1)) * RISE), stepped));
    }
    for i in 1..=2 {
        let share = f64::from(i) / 3.0;
        places.push((&level, Vec3::new(turn + share * (rail_x - turn), rail_y, n * RISE), landed));
        places.push((&level, Vec3::new(rail_x, rail_y + share * (WIDE - GOING - rail_y), n * RISE), landed));
    }
    // Three bars are turned, the others stay straight: enough to see it, and quick to make.
    let chosen = [0, places.len() / 2, places.len() - 1];
    let square = [rectangle(at(-BAR, -BAR), at(BAR, BAR))?];
    for (i, (bar, place, height)) in places.into_iter().enumerate() {
        if chosen.contains(&i) {
            ends.push(put(stage, &bar[0], place)?);
            middles.push(put(stage, &bar[1], place)?);
        } else {
            ends.push(raise(&mut stage.shapes, &Frame { origin: place, ..Frame::WORLD }, &square, height)?);
        }
    }
    let ends = together(&ends)?;
    stage.show("Straight bars and ends", Look::Black, ends)?;
    let middles = together(&middles)?;
    stage.show("Turned middles", Look::Copper, middles)?;

    stage.step("Posts", "Round posts carry the curl and the corner of the landing.");
    let foot = Vec3::new(0.0, rail_y - CURL, 0.0);
    let newel = rod(&mut stage.shapes, foot + Vec3::Y * CURL, Vec3::new(0.0, rail_y, low - tube / 2.0 + 0.2), 3.2)?;
    let corner = Vec3::new(rail_x, rail_y, n * RISE);
    let second = rod(&mut stage.shapes, corner, corner + Vec3::Z * (HIGH - tube / 2.0 + 0.2), 3.2)?;
    let posts = together(&[newel, second])?;
    stage.show("Posts", Look::Black, posts)?;

    Ok(())
}

/// The second rail, on the inner side: here the tube turns round each corner on its outer side.
fn inner(stage: &mut Stage, steps: u32, tube: f64) -> Result<()> {
    let n = f64::from(steps);
    let turn = (n - 1.0) * GOING;
    stage.step(
        "Inner rail",
        "A second rail beside the wall side. Its corners are rounded: compare them with the mitres.",
    );
    let (low, top) = (RISE + HIGH, n * RISE + HIGH);
    let (near, far) = (WIDE - IN, turn + IN);
    let points = [
        Vec3::new(0.0, near, low),
        Vec3::new(turn, near, top),
        Vec3::new(far, near, top),
        Vec3::new(far, WIDE, top),
        Vec3::new(far, WIDE + (n - 1.0) * GOING, top + n * RISE),
    ];
    let path = points.windows(2).map(|p| line(p[0], p[1])).collect::<Result<Vec<_>>>()?;
    let way = (points[1] - points[0]).unit().ok_or_else(plane)?;
    let place = Frame::new(points[0], way, Vec3::Y).ok_or_else(plane)?;
    let outline = [circle(Vec3::ZERO, tube / 2.5)];
    let step =
        Sweep { place, borders: &outline, path: &path, keeps_direction: false, twist: 0.0, scale: 1.0, solid: true };
    let ways = Ways { corners: PathCorners::Rounded, ..Ways::default() };
    let rail = sweep_by(&mut stage.shapes, &step, &ways)?;
    let length: f64 = points.windows(2).map(|p| (p[1] - p[0]).length()).sum();
    stage.note("Length of the inner rail", length, "mm");
    let mut posts = Vec::new();
    for (x, tread) in [(GOING * 0.5, RISE), (turn + IN, n * RISE)] {
        let foot = Vec3::new(x, near, tread);
        let high = if x < turn { low + x * RISE / GOING } else { top };
        posts.push(rod(&mut stage.shapes, foot, Vec3::new(x, near, high - tube / 2.5), 1.6)?);
    }
    let last = Vec3::new(far, WIDE + (n - 1.5) * GOING, (2.0 * n - 1.0) * RISE);
    let share = (n - 1.5) / (n - 1.0);
    posts.push(rod(&mut stage.shapes, last, Vec3::new(far, last.y, top + share * n * RISE - tube / 2.5), 1.6)?);
    stage.show("Inner rail", Look::Steel, rail)?;
    stage.show("Posts of the inner rail", Look::Black, together(&posts)?)
}

/// A square bar of this height that stands at the origin: its two straight ends, and the turned middle between them.
fn baluster(stage: &mut Stage, height: f64, twist: f64) -> Result<[Body; 2]> {
    let (straight, long) = ((height - TURNED) / 2.0, TURNED);
    let square = [rectangle(at(-BAR, -BAR), at(BAR, BAR))?];
    let low = raise(&mut stage.shapes, &Frame::WORLD, &square, straight)?;
    let high = raise(&mut stage.shapes, &level(height - straight), &square, straight)?;
    let path = [line(Vec3::Z * straight, Vec3::Z * (height - straight))?];
    let step = Sweep {
        place: level(straight),
        borders: &square,
        path: &path,
        keeps_direction: false,
        twist,
        scale: 1.0,
        solid: true,
    };
    let middle = sweep(&mut stage.shapes, &step)?;
    // Turning a square around its middle does not change its volume.
    let name = "Volume of the turned part of one baluster";
    if !stage.notes().iter().any(|note| note.name == name) {
        // The twisted walls follow their true shape within 0.00001 mm, so the last digits differ: no proof here.
        let volume = measure(&stage.shapes, &middle)?.volume;
        stage.note(name, volume, "mm³");
        stage.note("The same as a straight bar", 4.0 * BAR * BAR * long, "mm³");
    }
    Ok([together(&[low, high])?, middle])
}

fn put(stage: &mut Stage, body: &Body, to: Vec3) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: to, ..Matrix::IDENTITY })
}

/// The two flights and the landing as one solid, the underside of each flight sloping.
fn stair(shapes: &mut Shapes, steps: u32) -> Result<Body> {
    let n = f64::from(steps);
    let turn = (n - 1.0) * GOING;
    // The steps as seen from the side, from the foot of a flight: along and up.
    let side = |flat: f64| {
        let mut corners = vec![at(0.0, 0.0)];
        for i in 0..steps - 1 {
            corners.push(at(GOING * f64::from(i), RISE * f64::from(i + 1)));
            corners.push(at(GOING * f64::from(i + 1), RISE * f64::from(i + 1)));
        }
        corners.push(at(turn, n * RISE));
        corners.push(at(turn + flat, n * RISE));
        corners.push(at(turn + flat, n * RISE - 20.0));
        corners.push(at(turn, n * RISE - 20.0));
        corners.push(at(GOING * 1.2, 0.0));
        corners.reverse();
        corners
    };
    let front = Frame::new(Vec3::new(0.0, WIDE, 0.0), -Vec3::Y, Vec3::X).ok_or_else(plane)?;
    let one = raise(shapes, &front, &[polygon(&side(WIDE))?], WIDE)?;
    let left = Frame::new(Vec3::new(turn, WIDE, n * RISE), Vec3::X, Vec3::Y).ok_or_else(plane)?;
    let two = raise(shapes, &left, &[polygon(&side(35.0 + GOING))?], WIDE)?;
    let pillar = block(shapes, Vec3::new(turn + 30.0, 30.0, 0.0), Vec3::new(turn + 70.0, 70.0, n * RISE - 20.0))?;
    join(shapes, &[&one, &two, &pillar])
}

fn plane() -> Error {
    Error::broken("a plane without a direction")
}
