// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A solar cooker: sunlight that a parabolic dish reflects into a small receiver.

use super::Beams;
use crate::draw::{at, block, border, line, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
    cut,
    inspect::{Meet, Passes, Subject},
    solid::{Revolve, revolve, sphere},
    topology,
};
use std::f64::consts::TAU;
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "solar_dish",
    name: "Solar cooker with a parabolic dish",
    about: "Parallel rays of the sun meet a dish whose section is a parabola. At the first place that each ray meets, \
            the direction of the face turns it back, and all of them arrive in one point, where the receiver hangs. One \
            more ray through the side of the dish lists the four faces that it meets on its way.",
    look_at: "Tilt the sun and the rays miss the receiver: a dish has to follow the sun. A shorter focal length makes a \
              deeper dish. The green and red balls show where the probe ray goes into the wall and comes out.",
    variants: &["all faces that a ray meets, in order, exactly"],
    settings: &[
        Setting::length("focus", "Focal length", 40.0, 32.0, 60.0),
        Setting::count("rays", "Rays of the sun", 8, 4, 14),
        Setting::angle("sun", "Sun off the axis", 0.0, 0.0, 6.0),
    ],
    build,
};

/// The radius of the dish, the thickness of its wall measured along the axis, and the radius of the receiver.
const RIM: f64 = 60.0;
const WALL: f64 = 5.0;
const RECEIVER: f64 = 5.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (focus, sun) = (values.number("focus")?, values.angle("sun")?);
    let rays = values.count("rays")?;
    let deep = RIM * RIM / (4.0 * focus);

    stage.step("Dish", "The outline is an exact parabola, turned about its axis.");
    let dish = dish(&mut stage.shapes, deep)?;
    let receiver = sphere(&mut stage.shapes, Vec3::Z * focus, RECEIVER)?;

    stage.step("Sunlight", "Each ray asks for its first place and the direction of the face there, and turns back.");
    let way = Vec3::new(sun.sin(), 0.0, -sun.cos());
    let faces = topology(&stage.shapes, &dish)?;
    let mirror = Subject::new(&stage.shapes, &dish, &faces)?;
    let ball = topology(&stage.shapes, &receiver)?;
    let catch = Subject::new(&stage.shapes, &receiver, &ball)?;
    let mut beams = Vec::new();
    let mut caught = 0;
    let mut crossing = 0.0;
    for k in 0..rays {
        let x = (RIM - 6.0) * (2.0 * f64::from(k) / f64::from(rays - 1) - 1.0);
        // The same height over the dish for every ray, also when the sun is off the axis.
        let target = Vec3::new(x, 0.0, x * x / (4.0 * focus));
        let origin = target - way * (100.0 / sun.cos());
        let hit = mirror.first(origin, way)?.ok_or_else(|| Error::broken("a ray missed the dish"))?;
        let (t, spot) = hit;
        let back = way - spot.normal * (2.0 * way.dot(spot.normal));
        let end = catch.first(spot.point, back)?;
        let long = end.as_ref().map_or(focus + 25.0, |(far, _)| *far);
        caught += u32::from(end.is_some());
        if sun == 0.0 {
            // Where the reflected ray crosses the axis: at the focus.
            let to_axis = -spot.point.x / back.x;
            crossing = spot.point.z + back.z * to_axis;
        }
        beams.push(line(origin, origin + way * t)?);
        beams.push(line(spot.point, spot.point + back * long)?);
    }
    let level = 0.4 * deep;
    let origin = Vec3::new(-RIM - 15.0, 0.0, level);
    let probe = mirror.ray(origin, Vec3::X)?;
    drop((mirror, catch));
    stage.note("Rays that reach the receiver", f64::from(caught), "");
    if sun == 0.0 {
        stage.proof("Height where the last ray crosses the axis", crossing, "mm", focus);
    }

    stage.step("Probe", "A ray through the wall meets the dish four times: outside, inside, inside, outside.");
    let places: Vec<&Meet> = probe.iter().filter(|meet| meet.passes != Passes::Touches).collect();
    stage.note("Faces met by the probe", places.len() as f64, "");
    // By hand: the parabola at this height, and the one that lies the wall's thickness below.
    let reach = |z: f64| (4.0 * focus * z).sqrt();
    stage.proof("Probe enters the wall", places[0].t, "mm", RIM + 15.0 - reach(level + WALL));
    stage.proof("Probe leaves it on the inside", places[1].t, "mm", RIM + 15.0 - reach(level));
    stage.proof("Probe leaves the far side", places[3].t, "mm", RIM + 15.0 + reach(level + WALL));
    let mut marks = Beams::default();
    marks.add(origin, Vec3::X, 2.0 * RIM + 30.0, &probe)?;

    stage.step("Show", "The dish is cut open along the plane of the rays, so that the probe ray shows in its wall.");
    let front = block(
        &mut stage.shapes,
        Vec3::new(-RIM - 5.0, -RIM - 5.0, -WALL - 5.0),
        Vec3::new(RIM + 5.0, 0.0, deep + 5.0),
    )?;
    stage.before("Whole dish", dish.clone())?;
    let half = cut(&stage.shapes, &dish, &[&front])?;
    stage.show("Dish, back half", Look::Aluminium, half)?;
    let mut arms = Vec::new();
    for k in 0..3 {
        let a = TAU * f64::from(2 * k + 1) / 12.0;
        let rim = Vec3::new((RIM - 1.5) * a.cos(), (RIM - 1.5) * a.sin(), deep - 1.0);
        let end = Vec3::new((RECEIVER - 1.0) * a.cos(), (RECEIVER - 1.0) * a.sin(), focus);
        arms.push(rod(&mut stage.shapes, rim, end, 1.2)?);
    }
    stage.show("Arms", Look::Steel, together(&arms)?)?;
    stage.show("Receiver", Look::Copper, receiver)?;
    let sunlight = wires(&mut stage.shapes, &beams, 0.9)?;
    stage.show("Sunlight", Look::Yellow, sunlight)?;
    marks.show(stage, 1.2)
}

/// The dish: its inner face is the parabola z = r² / (4 f), its outer face the same one lower by the wall.
fn dish(shapes: &mut Shapes, deep: f64) -> Result<Body> {
    let parabola = |low: f64, back: bool| {
        let points = [at(0.0, low), at(RIM / 2.0, low), at(RIM, low + deep)];
        let curve = Spline {
            degree: 2,
            knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            points: points.to_vec(),
            weights: Vec::new(),
        };
        let (start, end) = if back { (1.0, 0.0) } else { (0.0, 1.0) };
        Segment { curve: Curve::Spline(Arc::new(curve)), start, end }
    };
    let outline = border([
        parabola(-WALL, false),
        line(at(RIM, deep - WALL), at(RIM, deep))?,
        parabola(0.0, true),
        line(at(0.0, 0.0), at(0.0, -WALL))?,
    ]);
    let place = Frame::new(Vec3::ZERO, -Vec3::Y, Vec3::X).ok_or_else(|| Error::broken("no plane"))?;
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    revolve(shapes, &Revolve { place, borders: &[outline], axis, start: 0.0, end: TAU, solid: true })
}
