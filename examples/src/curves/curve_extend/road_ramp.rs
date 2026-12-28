// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A ramp of a road bridge: its drawn centre line stops short, and the operation leads it up to the main road.

use crate::draw::{polygon, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
    solid::{Stand, Sweep, Ways, sweep_by},
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "road_ramp",
    name: "Ramp up to a road bridge",
    about: "A road on pillars, and a ramp that climbs up to it from the ground. The drawn centre line of the ramp ends \
            short of the bridge. The operation adds the missing piece up to the point where the joining lane begins, so \
            that it starts exactly as the drawn ramp ends and arrives along the road.",
    look_at: "The red deck is what was added. Change where the drawn ramp stops, or the height of the bridge: the red \
              piece follows. Switch on the yellow line to see the drawn centre line alone.",
    variants: &["straight, round, as it bends, up to a point"],
    settings: &[
        Setting::length("height", "Height of the bridge deck", 40.0, 30.0, 55.0),
        Setting::length("stop", "Where the drawn ramp stops, along the road", -35.0, -70.0, -20.0),
        Setting::choice("smooth", "What the added piece keeps", &["direction and bend", "direction only"]),
    ],
    build,
};

/// Half the width of the main road and of the ramp, the thickness of a deck and the line of the joining lane.
const ROAD: f64 = 22.0;
const RAMP: f64 = 13.0;
const DECK: f64 = 5.0;
const LANE: f64 = -(ROAD + RAMP);
const END: f64 = 190.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (height, stop) = (values.number("height")?, values.number("stop")?);
    let order = if values.choice("smooth")? == "direction only" { 1 } else { 2 };

    stage.step("Bridge", format!("A straight road with its deck {height} mm above the ground."));
    let ground = polygon(&[
        at(-185.0, -150.0, 0.0),
        at(END + 5.0, -150.0, 0.0),
        at(END + 5.0, 45.0, 0.0),
        at(-185.0, 45.0, 0.0),
    ])?;
    let ground = raise(&mut stage.shapes, &Frame { origin: Vec3::Z * -4.0, ..Frame::WORLD }, &[ground], 4.0)?;
    stage.show("Ground", Look::Green, ground)?;
    let main = straight(at(-180.0, 0.0, height), at(END, 0.0, height));
    let body = deck(&mut stage.shapes, &main, -ROAD, ROAD, -DECK, 0.0)?;
    stage.show("Main road", Look::Black, body)?;
    let kerb = deck(&mut stage.shapes, &main, -ROAD, 3.0 - ROAD, 0.0, 4.0)?;
    stage.show("Far kerb", Look::White, kerb)?;
    let mut dashes = Vec::new();
    for number in 0..9 {
        let x = -170.0 + 40.0 * f64::from(number);
        let line = straight(at(x, 0.0, height), at(x + 18.0, 0.0, height));
        dashes.push(deck(&mut stage.shapes, &line, -1.2, 1.2, 0.0, 0.5)?);
    }
    stage.show("Lane marks", Look::White, together(&dashes)?)?;

    stage.step("Drawn ramp", "The centre line starts on the ground, turns and climbs, and stops short of the bridge.");
    // It ends heading towards the line along which it has to arrive.
    let last = Vec3::new(stop, -72.0, height * 0.6);
    let heading = Vec3::new(0.0, LANE - last.y, height - last.z) * (1.0 / 75.0);
    let heading = Vec3::new((1.0 - heading.dot(heading)).sqrt(), heading.y, heading.z);
    let drawn = bezier(vec![at(-170.0, -125.0, DECK), at(-110.0, -125.0, DECK), last - heading * 60.0, last]);
    let body = deck(&mut stage.shapes, &drawn, -RAMP, RAMP, -DECK, 0.0)?;
    stage.show("Ramp", Look::Grey, body)?;
    let edges = kerbs(&mut stage.shapes, &drawn)?;
    stage.show("Ramp kerbs", Look::White, edges)?;
    let thin = crate::draw::wires(&mut stage.shapes, [&drawn], 1.2)?;
    stage.tool("Drawn centre line", thin)?;

    stage.step(
        "Up to a point",
        "The centre line is led on to the start of the joining lane. The point is chosen so that it arrives along the road.",
    );
    // Further along the road the piece arrives with less of a turn: halve the range until it arrives straight.
    let (mut low, mut high) = (stop + 40.0, END - 40.0);
    for _ in 0..40 {
        let middle = (low + high) / 2.0;
        let piece = drawn.extension_to(true, at(middle, LANE, height), order)?;
        let [_, way, _] = piece.curve.derivatives(piece.end);
        if way.y > 0.0 { low = middle } else { high = middle }
    }
    let goal = at(low, LANE, height);
    let added = drawn.extension_to(true, goal, order)?;
    let [_, way, _] = added.curve.derivatives(added.end);
    let way = way.unit().ok_or_else(|| Error::broken("the piece stands still"))?;
    stage.proof("Sideways part of the direction on arrival", way.y, "", 0.0);
    stage.proof("Turn of direction at the joint", turned(&drawn, &added)?, "", 0.0);
    if order == 2 {
        stage.proof("Bend where the added piece begins", bend(&added, added.start), "", bend(&drawn, drawn.end));
    } else {
        // With the direction alone the piece is a parabola: its middle point lies half the straight way ahead.
        let long = (goal - last).length();
        let middle = last + heading * (long / 2.0);
        let half = (last + middle * 2.0 + goal) * 0.25;
        let found = added.curve.point((added.start + added.end) / 2.0);
        stage.proof("Middle of the added piece, along the road", found.x, "mm", half.x);
    }
    stage.note("Place along the road where the ramp arrives", goal.x, "mm");
    stage.note("Length of the added centre line", added.length(), "mm");
    let body = deck(&mut stage.shapes, &added, -RAMP, RAMP, -DECK, 0.0)?;
    stage.show("Added ramp", Look::Red, body)?;
    let edges = kerbs(&mut stage.shapes, &added)?;
    stage.show("Added kerbs", Look::White, edges)?;

    stage.step("Joining lane and pillars", "The lane runs on beside the main road, and pillars carry the decks.");
    let lane = straight(goal, at(END, LANE, height));
    let body = deck(&mut stage.shapes, &lane, -RAMP, RAMP, -DECK, 0.0)?;
    stage.show("Joining lane", Look::Black, body)?;
    let kerb = deck(&mut stage.shapes, &lane, RAMP - 3.0, RAMP, 0.0, 4.0)?;
    stage.show("Lane kerb", Look::White, kerb)?;
    let mut pillars = Vec::new();
    for x in [-140.0, -55.0, 30.0, 115.0, 175.0] {
        pillars.push(rod(&mut stage.shapes, at(x, 12.0, 0.0), at(x, 12.0, height - DECK), 7.0)?);
    }
    let under =
        [(&drawn, (drawn.start + drawn.end) * 0.62), (&drawn, drawn.end), (&added, (added.start + added.end) * 0.5)];
    for (curve, t) in under {
        let [point, way, _] = curve.curve.derivatives(t);
        let slope = way.z.abs() / way.x.hypot(way.y);
        let top = point.z - DECK - 6.0 * slope - 0.3;
        if top > 2.0 {
            pillars.push(rod(&mut stage.shapes, at(point.x, point.y, 0.0), at(point.x, point.y, top), 6.0)?);
        }
    }
    pillars.push(rod(&mut stage.shapes, at(140.0, LANE, 0.0), at(140.0, LANE, height - DECK), 6.0)?);
    stage.show("Pillars", Look::Aluminium, together(&pillars)?)?;
    Ok(())
}

fn at(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn straight(from: Vec3, to: Vec3) -> Segment {
    bezier(vec![from, to])
}

/// A curve from its points, from parameter 0 to 1.
fn bezier(points: Vec<Vec3>) -> Segment {
    let degree = points.len() - 1;
    let mut knots = vec![0.0; degree + 1];
    knots.extend(vec![1.0; degree + 1]);
    let spline = Spline { degree, knots, points, weights: Vec::new() };
    Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
}

/// How much a curve bends at a parameter: 1 over the radius of its circle there.
fn bend(curve: &Segment, t: f64) -> f64 {
    let [_, way, more] = curve.curve.derivatives(t);
    way.cross(more).length() / way.length().powi(3)
}

/// The sine of the angle between the direction at the end of one piece and at the start of the next.
fn turned(first: &Segment, next: &Segment) -> Result<f64> {
    let one = first.curve.tangent(first.end).ok_or_else(|| Error::broken("no direction"))?;
    let two = next.curve.tangent(next.start).ok_or_else(|| Error::broken("no direction"))?;
    Ok(one.cross(two).length())
}

/// A flat strip along a centre line, from `left` to `right` of it and from `low` to `high` above it, always level.
fn deck(shapes: &mut Shapes, path: &Segment, left: f64, right: f64, low: f64, high: f64) -> Result<Body> {
    let way = path.curve.tangent(path.start).ok_or_else(|| Error::broken("a road without a direction"))?;
    let across = way.cross(Vec3::Z).unit().ok_or_else(|| Error::broken("a road that goes straight up"))?;
    let place = Frame::new(path.start_point(), way, across).ok_or_else(|| Error::broken("no plane"))?;
    let flat = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    let up = place.y.z.signum();
    let mut corners = [flat(left, low * up), flat(right, low * up), flat(right, high * up), flat(left, high * up)];
    if up < 0.0 {
        corners.reverse();
    }
    let borders = [polygon(&corners)?];
    let sweep = Sweep {
        place,
        borders: &borders,
        path: std::slice::from_ref(path),
        keeps_direction: false,
        twist: 0.0,
        scale: 1.0,
        solid: true,
    };
    sweep_by(shapes, &sweep, &Ways { stand: Stand::Upright(Vec3::Z), ..Ways::default() })
}

/// The two raised edges of the ramp.
fn kerbs(shapes: &mut Shapes, path: &Segment) -> Result<Body> {
    let one = deck(shapes, path, -RAMP, 3.0 - RAMP, 0.0, 4.0)?;
    let two = deck(shapes, path, RAMP - 3.0, RAMP, 0.0, 4.0)?;
    together(&[one, two])
}
