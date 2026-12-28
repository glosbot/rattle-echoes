// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A little boat: eight loose surfaces sewn to one closed hull.

use super::sheets::{flat, shifted};
use crate::draw::{at, block, border, level, line, rod, rounded_rectangle, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Result, Vec3,
    curve::{Curve, Segment, Spline},
    measure, sketch,
    solid::{Extrude, extrude},
    surface::{ruled_between, stitch},
};
use std::f64::consts::PI;
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "dinghy",
    name: "Model boat sewn from its panels",
    about: "The hull of a model boat is cut as single panels: two bottom boards, two side boards, the stern, the bow, \
            the deck with its opening, and the walls and floor of the cockpit. Sewing joins them into one closed solid, \
            even though the deck was cut a little too small.",
    look_at: "Left the loose panels, right the sewn hull on its stand. Make the deck gap wider than the sewing limit: the \
              hull stays open, and every border without a partner turns into a red wire.",
    variants: &["to a closed solid, within a limit", "to an open surface body"],
    settings: &[
        Setting::length("gap", "Deck cut too small by", 0.5, 0.0, 1.5),
        Setting::length("limit", "Sewing limit: widest gap to close", 1.0, 0.0, 2.0),
        Setting::length("beam", "Width of the hull", 150.0, 130.0, 180.0),
        Setting::length("depth", "Depth of the cockpit", 24.0, 10.0, 32.0),
    ],
    build,
};

/// Length of the hull and height of the deck.
const LONG: f64 = 320.0;
const HIGH: f64 = 62.0;
/// The cockpit: from where to where, its half width and the radius of its corners.
const COCKPIT: [f64; 4] = [70.0, 175.0, 36.0, 14.0];

/// Heights and half widths of the keel, the chine and the deck edge, as the four points that pull each curve.
const KEEL: [f64; 4] = [14.0, -2.0, -2.0, 34.0];
const CHINE_HIGH: [f64; 4] = [24.0, 14.0, 18.0, 44.0];
const CHINE_WIDE: [f64; 4] = [0.78, 1.0, 0.82, 0.05];
const EDGE_WIDE: [f64; 4] = [0.84, 1.16, 0.96, 0.08];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let gap = values.number("gap")?;
    // A limit of 0 is not allowed: the smallest there is.
    let limit = values.number("limit")?.max(1e-6);
    let half = values.number("beam")? / 2.0;
    let depth = values.number("depth")?;

    stage.step(
        "Cut the panels",
        "Bottom and side boards are ruled between keel, chine and deck edge; stern, bow, deck and cockpit are flat.",
    );
    let panels = panels(stage, half, depth, gap)?;

    stage.step("Lay them out", "The loose panels, pulled apart so that each one can be seen.");
    let apart = [
        ("Bottom left", Vec3::new(0.0, -45.0, -35.0), Look::Blue),
        ("Bottom right", Vec3::new(0.0, 45.0, -35.0), Look::Blue),
        ("Side left", Vec3::new(0.0, -85.0, 0.0), Look::White),
        ("Side right", Vec3::new(0.0, 85.0, 0.0), Look::White),
        ("Stern", Vec3::new(-45.0, 0.0, 0.0), Look::Red),
        ("Bow", Vec3::new(45.0, 0.0, 0.0), Look::Red),
        ("Cockpit walls", Vec3::new(0.0, 0.0, 85.0), Look::Yellow),
        ("Cockpit floor", Vec3::new(0.0, 0.0, 40.0), Look::Green),
        ("Deck", Vec3::new(0.0, 0.0, 140.0), Look::Wood),
    ];
    for (panel, (name, by, look)) in panels.iter().zip(apart) {
        let loose = shifted(&mut stage.shapes, panel, by + Vec3::X * -(LONG + 90.0))?;
        stage.show(name, look, loose)?;
    }

    stage.step("Sew", format!("All nine are sewn at once. Borders up to {limit} mm apart become one edge."));
    let all: Vec<&Body> = panels.iter().collect();
    let made = stitch(&mut stage.shapes, &all, limit, true)?;
    let closed = made.bodies.len() == 1 && made.bodies[0].solid;
    stage.note("Widest gap that was closed", made.gap, "mm");
    stage.note("Borders left open", made.free.len() as f64, "");
    if closed {
        let size = measure(&stage.shapes, &made.bodies[0])?;
        stage.show("Sewn hull", Look::Wood, made.bodies[0].clone())?;
        stage.proof("Volume of the hull", size.volume, "mm³", volume(half, depth));
        stage.proof("Gap that was closed, as the deck was cut", made.gap, "mm", gap);
    } else {
        for (number, body) in made.bodies.iter().enumerate() {
            stage.show(format!("Sewn part {}", number + 1), Look::Wood, body.clone())?;
        }
        let red = wires(&mut stage.shapes, &made.free, 3.0)?;
        stage.show("Borders without a partner", Look::Red, red)?;
        let floor = measure(&stage.shapes, &panels[7])?.area;
        let [from, to, wide, round] = COCKPIT;
        stage.proof("Area of the cockpit floor", floor, "mm²", (to - from) * 2.0 * wide - (4.0 - PI) * round * round);
    }

    stage.step("Fit out", "A mast with its collar, a rudder and two blocks as a stand. None of them is sewn.");
    let shapes = &mut stage.shapes;
    let foot = |z: f64| Vec3::new(215.0, 0.0, z);
    let collar = rod(shapes, foot(HIGH), foot(HIGH + 8.0), 9.0)?;
    let mast = rod(shapes, foot(HIGH + 8.0), foot(HIGH + 170.0), 3.5)?;
    let boom = rod(shapes, Vec3::new(105.0, 0.0, HIGH + 55.0), Vec3::new(211.0, 0.0, HIGH + 55.0), 2.5)?;
    stage.show("Collar", Look::Brass, collar)?;
    stage.show("Mast", Look::Aluminium, mast)?;
    stage.show("Boom", Look::Aluminium, boom)?;
    let blade = block(&mut stage.shapes, Vec3::new(-24.0, -2.0, -2.0), Vec3::new(-4.0, 2.0, HIGH + 6.0))?;
    let tiller = block(&mut stage.shapes, Vec3::new(-20.0, -2.5, HIGH + 6.0), Vec3::new(32.0, 2.5, HIGH + 11.0))?;
    stage.show("Rudder", Look::Red, blade)?;
    stage.show("Tiller", Look::Brass, tiller)?;
    let mut blocks = Vec::new();
    for x in [60.0, 210.0] {
        blocks.push(block(&mut stage.shapes, Vec3::new(x, -40.0, -30.0), Vec3::new(x + 14.0, 40.0, -6.0))?);
    }
    stage.show("Stand", Look::Grey, together(&blocks)?)
}

/// A curve along the boat: x grows evenly from the stern to the bow.
fn along(wide: [f64; 4], high: [f64; 4]) -> Segment {
    let points = (0..4).map(|i| Vec3::new(LONG * i as f64 / 3.0, wide[i], high[i])).collect();
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    let spline = Spline { degree: 3, knots, points, weights: Vec::new() };
    Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
}

/// The nine panels, in the order in which they are sewn. The first of two borders gives the edge its shape.
fn panels(stage: &mut Stage, half: f64, depth: f64, gap: f64) -> Result<Vec<Body>> {
    let shapes = &mut stage.shapes;
    let keel = along([0.0; 4], KEEL);
    let chine = |side: f64| along(CHINE_WIDE.map(|w| side * w * half), CHINE_HIGH);
    let edge = |side: f64, less: f64| along(EDGE_WIDE.map(|w| side * (w * half - less)), [HIGH; 4]);
    let mut panels = vec![
        ruled_between(shapes, &chine(-1.0), &keel)?,
        ruled_between(shapes, &keel, &chine(1.0))?,
        ruled_between(shapes, &edge(-1.0, 0.0), &chine(-1.0))?,
        ruled_between(shapes, &chine(1.0), &edge(1.0, 0.0))?,
    ];
    // Stern and bow are flat: the ends of the five curves.
    for end in [0, 3] {
        let x = LONG * end as f64 / 3.0;
        let p = |y: f64, z: f64| Vec3::new(x, y, z);
        let (c, e) = (CHINE_WIDE[end] * half, EDGE_WIDE[end] * half);
        let mut corners = [p(0.0, KEEL[end]), p(c, CHINE_HIGH[end]), p(e, HIGH), p(-e, HIGH), p(-c, CHINE_HIGH[end])];
        if end == 0 {
            corners.reverse();
        }
        panels.push(super::sheets::plate(shapes, &corners)?);
    }
    let [from, to, wide, round] = COCKPIT;
    let opening =
        |more: f64| rounded_rectangle(at(from - more, -wide - more), at(to + more, wide + more), round + more);
    let walls = Extrude {
        place: level(HIGH - depth),
        borders: &[opening(0.0)?],
        start: 0.0,
        end: depth,
        taper: [0.0; 2],
        solid: false,
    };
    panels.push(extrude(shapes, &walls)?);
    let sides = |b: sketch::Border| -> Vec<Segment> { b.into_iter().map(|(_, side)| side).collect() };
    panels.push(flat(shapes, level(HIGH - depth), &sides(opening(0.0)?), &[])?);
    // The deck: a little narrower than the hull, and its opening a little wider than the cockpit.
    let flat_edge = |side: f64| along(EDGE_WIDE.map(|w| side * (w * half - gap)), [0.0; 4]);
    let (right, left) = (flat_edge(-1.0), flat_edge(1.0));
    let across = |x: f64, end: usize| {
        let w = EDGE_WIDE[end] * half - gap;
        line(at(x, -w), at(x, w))
    };
    let bow = across(LONG, 3)?;
    let stern = across(0.0, 0)?.reversed();
    let outline = sides(border([right, bow, left.reversed(), stern]));
    panels.push(flat(shapes, level(HIGH), &outline, &[sides(opening(gap)?)])?);
    Ok(panels)
}

/// The volume of the hull, worked out from its curves: at every x the cut through the hull is a polygon of five
/// corners, and the cockpit is a round-cornered box.
fn volume(half: f64, depth: f64) -> f64 {
    let pull = |p: [f64; 4], t: f64| {
        let u = 1.0 - t;
        u * u * u * p[0] + 3.0 * u * u * t * p[1] + 3.0 * u * t * t * p[2] + t * t * t * p[3]
    };
    let cut = |t: f64| {
        let chine = pull(CHINE_WIDE, t) * half;
        let edge = pull(EDGE_WIDE, t) * half;
        chine * (HIGH - pull(KEEL, t)) + edge * (HIGH - pull(CHINE_HIGH, t))
    };
    // Gauss with five places is exact for the powers that come up here.
    let places = [
        (0.0, 0.568_888_888_888_889),
        (0.538_469_310_105_683, 0.478_628_670_499_366),
        (-0.538_469_310_105_683, 0.478_628_670_499_366),
        (0.906_179_845_938_664, 0.236_926_885_056_189),
        (-0.906_179_845_938_664, 0.236_926_885_056_189),
    ];
    let hull: f64 = places.iter().map(|(x, weight)| weight / 2.0 * cut((x + 1.0) / 2.0)).sum::<f64>() * LONG;
    let [from, to, wide, round] = COCKPIT;
    hull - ((to - from) * 2.0 * wide - (4.0 - PI) * round * round) * depth
}
