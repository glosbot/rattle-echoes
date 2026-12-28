// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A cam with a roller follower: four arcs, each going on from the one before.

use crate::draw::{at, block, border, circle, dots, level, line, raise, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Error, Frame, Matrix, Result, Vec3,
    curve::{self, Segment},
    cut, join, measure, moved,
    sketch::{Drawing, areas, shapes},
    turn,
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "cam",
    name: "Cam with a roller follower",
    about: "A cam turns a round movement into an up and down one. Its outline is one arc around the shaft, two long \
            flanks and a nose, each going on from the one before without a corner, so that the roller runs on it \
            without a jolt. The top of the back plate is an arc through three points.",
    look_at: "Turn the cam: the roller stays on the outline, lifts the rod and squeezes the rings of the spring. The \
              orange sketch on the left is the outline with the centres of the base arc and the nose.",
    variants: &["by centre, start and angle", "through three points", "going on from a curve without a corner"],
    settings: &[
        Setting::angle("turn", "Turn of the cam", 40.0, 0.0, 360.0),
        Setting::length("lift", "Lift of the follower", 14.0, 6.0, 16.0),
        Setting::length("nose", "Radius of the nose", 7.0, 5.0, 10.0),
        Setting::length("flank", "Radius of the flanks", 70.0, 50.0, 120.0),
    ],
    build,
};

/// The radius of the base arc and of the roller, and how thick the cam is.
const BASE: f64 = 22.0;
const ROLLER: f64 = 8.0;
const THICK: f64 = 10.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (angle, lift) = (values.angle("turn")?, values.number("lift")?);
    let (nose, flank) = (values.number("nose")?, values.number("flank")?);
    // The centre of the nose above the shaft, and that of the flank on the right: it lies on the left.
    let high = BASE + lift - nose;
    let fy = (high * high + (flank - BASE).powi(2) - (flank - nose).powi(2)) / (2.0 * high);
    let fx = -((flank - BASE).powi(2) - fy * fy).sqrt();
    let (right, top) = (at(fx, fy), at(0.0, high));
    let on_base = -right * (BASE / right.length());
    let on_nose = top + (top - right) * (nose / (top - right).length());
    let mirror = |p: Vec3| at(-p.x, p.y);

    stage.step("Base arc", "Around the shaft, from the foot of one flank to the foot of the other.");
    let mut sketch = Drawing::default();
    let start = mirror(on_base);
    let sweep = (on_base.y.atan2(on_base.x) - start.y.atan2(start.x)).rem_euclid(TAU);
    let base = shapes::arc_swept(&mut sketch, Vec3::ZERO, start, sweep)?;

    stage.step(
        "Flanks and nose",
        "Each arc goes on from the end of the last one in the same direction, to a given end.",
    );
    let up = shapes::arc_onwards(&mut sketch, base, on_base, on_nose)?;
    let over = shapes::arc_onwards(&mut sketch, up, on_nose, mirror(on_nose))?;
    let down = shapes::arc_onwards(&mut sketch, over, mirror(on_nose), start)?;
    let pieces = [base, up, over, down].map(|n| sketch.segment(n));
    let pieces = pieces.into_iter().collect::<Result<Vec<_>>>()?;
    let curve::Curve::Circle { radius, frame } = pieces[3].curve else {
        return Err(Error::broken("a flank is an arc"));
    };
    stage.proof("Radius of the second flank", radius, "mm", flank);
    stage.proof("Its centre to the right of the shaft", frame.origin.x, "mm", -fx);

    // Where the roller rests: it moves on the line above the shaft, which in the cam's own sketch lies at this angle.
    let look = at((FRAC_PI_2 - angle).cos(), (FRAC_PI_2 - angle).sin());
    let rounds = [
        (Vec3::ZERO, BASE, start, on_base),
        (right, flank, on_base, on_nose),
        (top, nose, on_nose, mirror(on_nose)),
        (mirror(right), flank, mirror(on_nose), start),
    ];
    let height = rest(look, &rounds).ok_or_else(|| Error::refused("the roller finds no place on the cam"))?;
    let centre = look * height;
    let away = pieces.iter().map(|p| distance(p, centre)).fold(f64::MAX, f64::min);
    stage.proof("Distance from the roller's centre to the outline", away, "mm", ROLLER);
    stage.note("Lift of the follower at this turn", height - BASE - ROLLER, "mm");

    stage.step("Cam", "The area inside the four arcs, 10 mm thick, with a bore and a groove for the key.");
    // The sketch stands upright: x across and y up. The cam lies between y = 0 and THICK.
    let face = Frame { origin: Vec3::Y * THICK, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let found = areas(&sketch)?.into_iter().next().ok_or_else(|| Error::refused("the outline is open"))?;
    let plate = raise(&mut stage.shapes, &face, &found.borders, THICK)?;
    let volume = measure(&stage.shapes, &plate)?.volume;
    stage.note("Volume of the cam without its bore", volume, "mm³");
    let along = |p: Vec3, from: f64, to: f64| (Vec3::new(p.x, from, p.y), Vec3::new(p.x, to, p.y));
    let (a, b) = along(Vec3::ZERO, -1.0, 12.0);
    let bore = rod(&mut stage.shapes, a, b, 8.05)?;
    let groove = block(&mut stage.shapes, Vec3::new(-2.55, -1.0, 6.0), Vec3::new(2.55, 12.0, 10.6))?;
    let plate = cut(&stage.shapes, &plate, &[&bore, &groove])?;
    let spin = turn(&Axis { origin: Vec3::ZERO, direction: -Vec3::Y }, angle)?;
    let plate = moved(&mut stage.shapes, &plate, &spin)?;
    stage.show("Cam", Look::Brass, plate)?;
    let (a, b) = along(Vec3::ZERO, -5.0, 24.0);
    let axle = rod(&mut stage.shapes, a, b, 8.0)?;
    let slot = block(&mut stage.shapes, Vec3::new(-2.5, -6.0, 5.9), Vec3::new(2.5, 30.0, 12.0))?;
    let axle = cut(&stage.shapes, &axle, &[&slot])?;
    let key = block(&mut stage.shapes, Vec3::new(-2.5, -3.0, 5.9), Vec3::new(2.5, 11.0, 10.5))?;
    let axle = moved(&mut stage.shapes, &axle, &spin)?;
    let key = moved(&mut stage.shapes, &key, &spin)?;
    stage.show("Shaft", Look::Steel, axle)?;
    stage.show("Key", Look::Copper, key)?;

    follower(stage, height)?;

    stage.step("Back plate", "Its top is an arc through three points. It carries the shaft and the guide of the rod.");
    let mut back = Drawing::default();
    shapes::arc(&mut back, at(45.0, 100.0), at(0.0, 124.0), at(-45.0, 100.0))?;
    shapes::outline(&mut back, &[at(-45.0, 100.0), at(-45.0, -42.0), at(45.0, -42.0), at(45.0, 100.0)], false)?;
    shapes::circle(&mut back, Vec3::ZERO, 8.05)?;
    let found = areas(&back)?.into_iter().max_by_key(|area| area.borders.len());
    let found = found.ok_or_else(|| Error::refused("the plate is open"))?;
    let behind = Frame { origin: Vec3::Y * 18.0, ..face };
    let plate = raise(&mut stage.shapes, &behind, &found.borders, 6.0)?;
    stage.show("Back plate", Look::Grey, plate)?;
    let guide = block(&mut stage.shapes, Vec3::new(-16.0, -3.0, 82.0), Vec3::new(16.0, 12.0, 96.0))?;
    let (a, b) = (Vec3::new(0.0, 5.0, 70.0), Vec3::new(0.0, 5.0, 110.0));
    let hole = rod(&mut stage.shapes, a, b, 4.05)?;
    let guide = cut(&stage.shapes, &guide, &[&hole])?;
    stage.show("Guide", Look::Blue, guide)?;

    // The sketch floats to the left, turned like the cam: centres, joints and the radii to them.
    let upright = Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::ZERO };
    let aside = Matrix { origin: Vec3::new(-100.0, 0.0, 10.0), ..Matrix::IDENTITY };
    let shown = |p: Vec3| aside.point(spin.point(upright.point(p)));
    let spokes = [(Vec3::ZERO, on_base), (Vec3::ZERO, start), (top, on_nose), (top, mirror(on_nose))];
    let spokes = spokes.map(|(a, b)| line(a, b)).into_iter().collect::<Result<Vec<Segment>>>()?;
    for (name, curves, thickness) in [("Outline of the cam", &pieces, 1.4), ("Radii", &spokes, 0.5)] {
        let flat = wires(&mut stage.shapes, curves, thickness)?;
        let flat = moved(&mut stage.shapes, &flat, &upright)?;
        let flat = moved(&mut stage.shapes, &flat, &spin)?;
        let flat = moved(&mut stage.shapes, &flat, &aside)?;
        stage.mark(name, flat)?;
    }
    let points = [Vec3::ZERO, top, on_base, start, on_nose, mirror(on_nose)].map(shown);
    let points = dots(&mut stage.shapes, &points, 3.8)?;
    stage.mark("Centres and joints", points)
}

/// How far from the shaft the centre of the roller rests in this direction: the outline, moved out by the radius of the
/// roller, is again made of arcs about the same centres. Each arc runs counter-clockwise between its two ends.
fn rest(way: Vec3, rounds: &[(Vec3, f64, Vec3, Vec3)]) -> Option<f64> {
    rounds.iter().find_map(|&(centre, radius, from, to)| {
        let out = radius + ROLLER;
        let along = way.dot(centre);
        let far = along + (along * along - centre.dot(centre) + out * out).sqrt();
        let angle = |p: Vec3| (p - centre).y.atan2((p - centre).x);
        let turned = |p: Vec3| (angle(p) - angle(from)).rem_euclid(TAU);
        (turned(way * far) <= turned(to) + 1e-9).then_some(far)
    })
}

fn distance(piece: &Segment, p: Vec3) -> f64 {
    let t = piece.curve.nearest(p);
    let turn = (t - piece.start).rem_euclid(TAU);
    let foot = if turn <= piece.end - piece.start { t } else { piece.start };
    let ends = [piece.start_point(), piece.end_point()].map(|end| (p - end).length());
    (p - piece.curve.point(foot)).length().min(ends[0]).min(ends[1])
}

/// The roller in its fork on a rod that a spring of rings pushes down.
fn follower(stage: &mut Stage, height: f64) -> Result<()> {
    stage.step("Follower", "A roller in a fork on a rod. It rests where it touches the cam.");
    let y = |from: f64, z: f64| Vec3::new(0.0, from, z);
    let roller = rod(&mut stage.shapes, y(0.0, height), y(THICK, height), ROLLER)?;
    let pin_hole = rod(&mut stage.shapes, y(-6.0, height), y(14.0, height), 3.05)?;
    let roller = cut(&stage.shapes, &roller, &[&pin_hole])?;
    stage.show("Roller", Look::Black, roller)?;
    let pin = rod(&mut stage.shapes, y(-4.0, height), y(11.9, height), 3.0)?;
    stage.show("Pin", Look::Copper, pin)?;
    let front = block(&mut stage.shapes, Vec3::new(-4.0, -2.6, height - 4.0), Vec3::new(4.0, -0.2, height + 14.0))?;
    let rear = block(&mut stage.shapes, Vec3::new(-4.0, 10.2, height - 4.0), Vec3::new(4.0, 11.8, height + 14.0))?;
    let bridge = block(&mut stage.shapes, Vec3::new(-6.0, -2.6, height + 9.0), Vec3::new(6.0, 11.8, height + 14.0))?;
    let shaft = rod(&mut stage.shapes, y(5.0, height + 13.0), y(5.0, height + 90.0), 4.0)?;
    let collar = rod(&mut stage.shapes, y(5.0, height + 18.0), y(5.0, height + 21.0), 9.0)?;
    let bore = rod(&mut stage.shapes, y(-6.0, height), y(14.0, height), 3.0)?;
    let fork = join(&stage.shapes, &[&front, &rear, &bridge, &shaft, &collar])?;
    let fork = cut(&stage.shapes, &fork, &[&bore])?;
    stage.show("Fork and rod", Look::Aluminium, fork)?;
    let (low, up) = (height + 21.0, 82.0);
    let gap = (up - low) / 6.0;
    let mut rings = vec![];
    for number in 0..6 {
        let z = low + gap * (f64::from(number) + 0.5) - 1.0;
        let outline = [circle(at(0.0, 5.0), 7.5), border([crate::draw::arc(at(0.0, 5.0), 5.0, TAU, 0.0)])];
        rings.push(raise(&mut stage.shapes, &level(z), &outline, 2.0)?);
    }
    stage.show("Spring", Look::Red, together(&rings)?)
}
