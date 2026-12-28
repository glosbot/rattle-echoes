// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A round window of stone and glass: one spoke and one round pane are drawn, rules turn and repeat them.

use super::rose_window_sketch::{centre, rough, rules};
use super::{drawing, flat, pt};
use crate::draw::{circle, polygon, raise, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Vec2, Vec3,
    sketch::solver::{Shape, Size},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "rose_window",
    name: "Round stone window",
    about: "A small round window with a stone rim, stone spokes from a many-cornered hub and a round coloured pane \
            between each two spokes. Only one spoke and one pane are drawn; the other spokes are turned copies of the \
            first, and the panes are a ring of copies.",
    look_at: "The orange drawing floating at the left shows the rough start: a lopsided hub and a slanting spoke. \
              Change the number of panes from five to eight and everything spreads out evenly again.",
    variants: &[
        "polygon",
        "turned copy",
        "ring of copies",
        "concentric",
        "concentric, with a gap",
        "offset, one or two sides",
        "offset of lines and arcs",
        "points level or upright to each other",
    ],
    settings: &[
        Setting::count("panes", "Panes around the hub", 6, 5, 8),
        Setting::length("radius", "Radius of the window", 62.0, 55.0, 70.0),
        Setting::length("rim", "Width of the stone rim", 8.0, 7.0, 10.0),
        Setting::length("bar", "Width of a spoke", 4.0, 3.0, 5.0),
        Setting::factor("size", "Size of the panes", 0.85, 0.6, 0.95),
    ],
    build,
};

/// The width of the lead around a pane.
pub(super) const LEAD: f64 = 1.6;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let count = values.count("panes")? as usize;
    let (radius, rim) = (values.number("radius")?, values.number("rim")?);
    let (bar, size) = (values.number("bar")?, values.number("size")?);
    let out = 0.6 * radius;
    // The largest pane that leaves room for the lead beside the spokes and inside the rim.
    let room = (out * (PI / count as f64).sin() - bar / 2.0).min(radius - rim - out) - LEAD - 0.4;
    let pane = size * room;

    stage.step("Rough drawing", "Two circles off centre, a lopsided hub, one slanting spoke and panes of all sizes.");
    let drawn = rough(count, radius, pane);
    let standing = |x: f64, y: f64| Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::new(x, y, 0.0) };
    let shown = drawing(stage, &drawn.sketch, &standing(-2.0 * radius - 26.0, 0.0), 1.1)?;
    stage.mark("Rough drawing", shown)?;
    let before = drawing(stage, &drawn.sketch, &standing(0.0, 14.0), 0.7)?;
    stage.before("Rough drawing behind the window", before)?;

    stage.step("Rules", format!("A hub with {count} corners, one upright spoke turned and a pane repeated around."));
    let mut window = rough(count, radius, pane);
    rules(&mut window, radius, rim, bar, pane);
    let sketch = &mut window.sketch;
    let state = sketch.solve().map_err(Error::from)?;
    let point = |i: usize| sketch.points[i].at;
    let round = |turns: f64, far: f64| Vec2::new((PI / 2.0 + turns).cos(), (PI / 2.0 + turns).sin()) * far;
    let step = TAU / count as f64;
    let inner_radius = sketch.measure(&Size::Radius(window.inner)).map_err(Error::refused)?;
    stage.proof("Radius inside the rim", inner_radius, "mm", radius - rim);
    let last = window.corners[count - 1];
    let corner = round(step * (count - 1) as f64, 0.24 * radius);
    stage.proof("Last hub corner off its place", (point(last) - corner).length(), "mm", 0.0);
    let turned = window.sides[1][1];
    // The spoke ends on the rim, straight above the middle; its sides end at the same height.
    let expected = (radius - rim).hypot(bar / 2.0);
    stage.proof("Top of a turned side from the middle", point(turned).length(), "mm", expected);
    let far = centre(sketch, window.panes[count - 1]);
    let place = round(step * (count as f64 - 0.5), out);
    stage.proof("Last pane off its place in the ring", (point(far) - place).length(), "mm", 0.0);
    stage.note("Radius of a pane", pane, "mm");
    stage.note("Directions that can still move", state.free as f64, "");

    stage.step("Stone", "Rim, hub and spokes as one piece of stone.");
    let upright = |depth: f64| Frame { origin: Vec3::new(0.0, depth, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let outer = [circle(Vec3::ZERO, radius), round_hole(Vec3::ZERO, radius - rim)];
    let mut pieces: Vec<Body> = vec![raise(&mut stage.shapes, &upright(0.0), &outer, 7.0)?];
    let hub: Vec<Vec3> = window.corners.iter().map(|&c| flat(point(c))).collect();
    let mut hub_line = hub.clone();
    hub_line.reverse();
    let ccw = if (hub[1] - hub[0]).cross(hub[2] - hub[0]).z > 0.0 { hub } else { hub_line };
    pieces.push(raise(&mut stage.shapes, &upright(0.0), &[polygon(&ccw)?], 7.0)?);
    for side in &window.sides {
        let [a, b, c, d] = side.map(|p| flat(point(p)));
        let mut around = [a, c, d, b];
        if (c - a).cross(d - a).z < 0.0 {
            around.reverse();
        }
        pieces.push(raise(&mut stage.shapes, &upright(0.0), &[polygon(&around)?], 7.0)?);
    }
    let stone = echoes_kernel::join(&stage.shapes, &pieces.iter().collect::<Vec<_>>())?;
    stage.show("Stone", Look::Grey, stone)?;

    stage
        .step("Glass", "A clear pane behind, coloured round panes in lead rings on it and a brass rose in the middle.");
    let back = raise(&mut stage.shapes, &upright(1.8), &[circle(Vec3::ZERO, radius - 1.0)], 1.6)?;
    stage.show("Clear pane", Look::Clear, back)?;
    let mut lead = Vec::new();
    let mut glass: [Vec<Body>; 3] = Default::default();
    for (k, (&one, &ring)) in window.panes.iter().zip(&window.leads).enumerate() {
        let Shape::Circle { radius: within, .. } = sketch.curves[one].shape else { continue };
        let Shape::Circle { radius: around, .. } = sketch.curves[ring].shape else { continue };
        let c = pt(sketch, centre(sketch, one));
        let band = [circle(c, around), round_hole(c, within)];
        lead.push(raise(&mut stage.shapes, &upright(0.1), &band, 4.5)?);
        let disc = raise(&mut stage.shapes, &upright(0.1), &[circle(c, within - 0.05)], 2.0)?;
        glass[k % 3].push(disc);
    }
    stage.show("Lead rings", Look::Black, together(&lead)?)?;
    for (bodies, (name, look)) in
        glass.into_iter().zip([("Red glass", Look::Red), ("Blue glass", Look::Blue), ("Yellow glass", Look::Yellow)])
    {
        if !bodies.is_empty() {
            stage.show(name, look, together(&bodies)?)?;
        }
    }
    let rose = [circle(Vec3::ZERO, 0.13 * radius), round_hole(Vec3::ZERO, 0.05 * radius)];
    let rose = raise(&mut stage.shapes, &upright(-7.1), &rose, 2.0)?;
    stage.show("Brass rose", Look::Brass, rose)
}
