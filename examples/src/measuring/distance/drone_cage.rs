// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A small drone in a cage of wire: which rotor comes nearest to a wire, and where?

use super::{Known, asked};
use crate::draw::{at, circle, dots, level, raise, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    join,
    measures::{Quantity, Thing, farthest},
    moved,
    solid::{Revolve, revolve, sphere, torus},
    turn,
};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "drone_cage",
    name: "Drone in a cage of wire",
    about: "A small drone flies inside a ball of wires, so that its rotors hurt nobody. The discs are the room in \
            which the blades turn. The operation measures from every disc, a body, to the middle line of every wire, an edge, and gives the smallest distance \
            and its two places. The thick orange bar connects them; that rotor is yellow and that wire red. The largest \
            distance can be asked as well: the thin blue bar goes from the far rim of one rotor to that of the opposite one.",
    look_at: "Push the drone to the side or turn it, and the bar jumps to the pair that is nearest then. Larger rotors \
              make the gap smaller.",
    variants: &["between bodies, faces, edges, points", "the largest distance between two things"],
    settings: &[
        Setting::length("aside", "Drone pushed to the front", 10.0, 0.0, 14.0),
        Setting::angle("turned", "Drone turned by", 20.0, 0.0, 90.0),
        Setting::length("rotor", "Radius of the rotors", 34.0, 24.0, 36.0),
        Setting::count("wires", "Upright wires", 10, 6, 16),
    ],
    build,
};

/// The ball on which the upright wires lie, half their thickness, and how far up and down they go.
const BALL: f64 = 146.0;
const WIRE: f64 = 2.0;
const REACH: f64 = 1.15;
/// From the middle of the drone to that of each rotor, the height of the rotors, and the thickness of their discs.
const ARM: f64 = 78.0;
const HIGH: f64 = 18.0;
const DISC: f64 = 4.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (rotor, count) = (values.number("rotor")?, values.count("wires")?);
    stage.step("Cage", format!("{count} upright wires on a ball, and five level rings around them, welded to them."));
    let ways: Vec<f64> = (0..count).map(|number| TAU * f64::from(number) / f64::from(count)).collect();
    let (mut cage, mut lines) = (Vec::new(), Vec::new());
    for way in &ways {
        let out = Vec3::new(way.cos(), way.sin(), 0.0);
        let frame = Frame::new(Vec3::ZERO, out.cross(Vec3::Z), out).ok_or_else(|| Error::broken("no plane"))?;
        let bow = Segment { curve: Curve::Circle { frame, radius: BALL }, start: -REACH, end: REACH };
        // A small circle turned around the middle of the ball
        let section = Frame::new(Vec3::ZERO, Vec3::Z, out).ok_or_else(|| Error::broken("no plane"))?;
        let wire = Revolve {
            place: section,
            borders: &[circle(at(BALL, 0.0), WIRE)],
            axis: Axis { origin: Vec3::ZERO, direction: frame.z },
            start: -REACH,
            end: REACH,
            solid: true,
        };
        cage.push(revolve(&mut stage.shapes, &wire)?);
        lines.push(bow);
    }
    let upright = cage.len();
    for up in [-REACH, -REACH / 2.0, 0.0, REACH / 2.0, REACH] {
        let around = Axis { origin: Vec3::Z * (OUTER * up.sin()), direction: Vec3::Z };
        cage.push(torus(&mut stage.shapes, &around, OUTER * up.cos(), WIRE)?);
        lines.push(circle_at(around.origin, OUTER * up.cos()));
    }

    stage
        .step("Drone", "A body with a camera, four arms with motors, and two runners. Above each motor turns a rotor.");
    let around = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, values.angle("turned")?)?;
    let place = Matrix { origin: Vec3::new(0.0, -values.number("aside")?, 0.0), ..around };
    let hubs = [0.0, 1.0, 2.0, 3.0].map(|number| {
        let way = FRAC_PI_4 + number * FRAC_PI_2;
        at(way.cos(), way.sin()) * ARM + Vec3::Z * HIGH
    });
    let mut discs = Vec::new();
    for hub in hubs {
        let disc = rod(&mut stage.shapes, hub, hub + Vec3::Z * DISC, rotor)?;
        discs.push(moved(&mut stage.shapes, &disc, &place)?);
    }

    stage.step(
        "Ask for the distances",
        "Every disc is asked for its distance to the line in the middle of every wire. The smallest one counts, less half of the thickness of the wire.",
    );
    let (mut best, mut pair) = ((f64::MAX, [Vec3::ZERO; 2]), [0; 2]);
    for (number, disc) in discs.iter().enumerate() {
        let disc = Known::new(&stage.shapes, disc)?;
        for (wire, line) in lines.iter().enumerate() {
            let line = Thing::Edge(line.clone());
            let found = asked(&disc.whole(&stage.shapes), &line, Quantity::Distance)?;
            if found.0 < best.0 {
                (best, pair) = (found, [number, wire]);
            }
        }
    }
    // The lines run through the middle of the wires
    let gap = best.0 - WIRE;
    let by_hand = hubs.map(|hub| to_wires(place.point(hub), rotor, &ways)).into_iter().fold(f64::MAX, f64::min);
    stage.proof("Smallest distance from a rotor to a wire", gap, "mm", by_hand);
    let [one, two] = best.1;
    let two = one + (two - one) * (gap / best.0);
    let mut bar = vec![dots(&mut stage.shapes, &[one, two], 8.0)?];
    if (one - two).length() > 8.0 {
        let half = (two - one) / 2.0;
        let short = half * (1.0 - 4.1 / half.length());
        bar.push(rod(&mut stage.shapes, one + half - short, one + half + short, 2.4)?);
    }
    stage.mark("Smallest distance", together(&bar)?)?;

    stage.step(
        "Ask for the largest distance",
        "Two opposite discs: from rim to rim, from the top of one to the bottom of the other.",
    );
    let (first, third) = (Known::new(&stage.shapes, &discs[0])?, Known::new(&stage.shapes, &discs[2])?);
    let wide = farthest(&first.whole(&stage.shapes), &third.whole(&stage.shapes), &Matrix::IDENTITY)?;
    let expected = (2.0 * (ARM + rotor)).hypot(DISC);
    stage.proof("Largest distance between two opposite rotors", wide.distance, "mm", expected);
    let bar = rod(&mut stage.shapes, wide.points[0], wide.points[1], 1.0)?;

    stage.step("Colours", "The nearest rotor is yellow and the nearest wire red.");
    stage.show("Largest distance", Look::Blue, bar)?;
    stage.show("Nearest rotor", Look::Yellow, discs.remove(pair[0]))?;
    stage.show("Nearest wire", Look::Red, cage.remove(pair[1]))?;
    let rings = cage.split_off(if pair[1] < upright { upright - 1 } else { upright });
    stage.show("Upright wires", Look::Steel, together(&cage)?)?;
    stage.show("Level rings", Look::Steel, together(&rings)?)?;
    stage.show("Room of the other rotors", Look::Clear, together(&discs)?)?;
    for (name, look, body) in drone(&mut stage.shapes, &hubs, rotor)? {
        let body = moved(&mut stage.shapes, &body, &place)?;
        stage.show(name, look, body)?;
    }
    Ok(())
}

fn circle_at(centre: Vec3, radius: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: level(centre.z), radius }, start: 0.0, end: TAU }
}

/// The level rings touch the upright wires from outside, almost.
const OUTER: f64 = BALL + 2.0 * WIRE + 0.05;

/// The smallest distance from the rim of a disc to the wires, by hand: many places on the rim, then the best one better.
fn to_wires(hub: Vec3, rotor: f64, ways: &[f64]) -> f64 {
    let from = |p: Vec3| {
        let upright = ways.iter().map(|way| {
            let out = Vec3::new(way.cos(), way.sin(), 0.0);
            let up = p.z.atan2(p.dot(out)).clamp(-REACH, REACH);
            (out * (BALL * up.cos()) + Vec3::Z * (BALL * up.sin()) - p).length()
        });
        let rings = [-REACH, -REACH / 2.0, 0.0, REACH / 2.0, REACH].into_iter();
        let rings = rings.map(|up| (p.x.hypot(p.y) - OUTER * up.cos()).hypot(p.z - OUTER * up.sin()));
        upright.chain(rings).fold(f64::MAX, f64::min) - WIRE
    };
    // The disc is flat, so its upper rim is as near as anything in it when the wires lean inwards above
    let rim = |way: f64| from(hub + Vec3::new(rotor * way.cos(), rotor * way.sin(), DISC));
    let step = TAU / 2000.0;
    let mut best = f64::MAX;
    for number in 0..2000 {
        let middle = step * f64::from(number);
        if rim(middle) > rim(middle - step) || rim(middle) > rim(middle + step) {
            continue;
        }
        let (mut low, mut high) = (middle - step, middle + step);
        for _ in 0..80 {
            let third = (high - low) / 3.0;
            if rim(low + third) < rim(high - third) { high -= third } else { low += third }
        }
        best = best.min(rim((low + high) / 2.0));
    }
    best
}

fn drone(shapes: &mut Shapes, hubs: &[Vec3; 4], rotor: f64) -> Result<Vec<(&'static str, Look, Body)>> {
    let corner = at(30.0, 24.0);
    let mut parts = vec![raise(shapes, &level(-12.0), &[rounded_rectangle(-corner, corner, 12.0)?], 22.0)?];
    for hub in hubs {
        let foot = Vec3::new(hub.x, hub.y, 0.0);
        parts.push(rod(shapes, Vec3::ZERO, foot, 4.0)?);
        parts.push(rod(shapes, foot - Vec3::Z * 7.0, foot + Vec3::Z * (HIGH - 4.0), 8.0)?);
    }
    let hull = join(shapes, &parts.iter().collect::<Vec<_>>())?;
    let mut blades = Vec::new();
    for (number, hub) in hubs.iter().enumerate() {
        let far = at(rotor - 1.0, 3.5);
        let blade = raise(shapes, &level(HIGH + 1.0), &[rounded_rectangle(-far, far, 3.4)?], 2.0)?;
        let around = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 0.4 + 0.9 * number as f64)?;
        blades.push(moved(shapes, &blade, &Matrix { origin: at(hub.x, hub.y), ..around })?);
    }
    let mut runners = Vec::new();
    for y in [-20.0, 20.0] {
        let bar = rod(shapes, Vec3::new(-42.0, y, -36.0), Vec3::new(42.0, y, -36.0), 2.5)?;
        let legs = [-18.0, 18.0].map(|x| rod(shapes, Vec3::new(x, y, -36.0), Vec3::new(x, y * 0.8, -12.0), 2.0));
        let [one, two] = legs;
        runners.push(join(shapes, &[&bar, &one?, &two?])?);
    }
    let eye = sphere(shapes, Vec3::new(0.0, -20.0, -16.0), 8.0)?;
    Ok(vec![
        ("Drone", Look::Green, hull),
        ("Blades", Look::Black, together(&blades)?),
        ("Runners", Look::Black, together(&runners)?),
        ("Camera", Look::Blue, eye),
    ])
}
