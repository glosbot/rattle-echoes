// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The big front wheel of a bicycle drive, cut from plate: teeth and spokes are arcs, and the chain lies on it.

use super::{area, border_of, file_of, read};
use crate::draw::{arc, at, border, circle, line, raise, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Frame, Result, Vec3, curve, measure, sketch::Border};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "chain_ring",
    name: "Bicycle chain ring",
    about: "The toothed wheel at the pedals, cut from 3 mm aluminium. Each tooth gap is an exact arc for the roller \
            of the chain and each tooth tip is another arc. The wheel on the screen is made from the outlines read \
            out of the written DXF file.",
    look_at: "Look closely at the teeth and at the rollers that sit in the gaps. The arcs of the file stay exact \
              circles. Change the number of teeth and the spokes.",
    variants: &["write closed outlines with exact arcs"],
    settings: &[
        Setting::count("teeth", "Teeth", 36, 30, 48),
        Setting::count("spokes", "Spokes", 5, 3, 6),
        Setting::switch("chain", "Chain on the wheel", true),
    ],
    build,
};

/// From roller to roller, the radius of a roller and of its seat, and the thickness of the plate.
const PITCH: f64 = 12.7;
const ROLLER: f64 = 3.8;
const SEAT: f64 = 3.9;
const PLATE: f64 = 3.0;

/// A point at this distance and angle from the middle.
fn polar(radius: f64, angle: f64) -> Vec3 {
    at(radius * angle.cos(), radius * angle.sin())
}

/// The circle through three points, as the arc from the first over the second to the third, counter-clockwise.
fn through(a: Vec3, b: Vec3, c: Vec3) -> curve::Segment {
    let (u, v) = (b - a, c - a);
    let turn = 2.0 * (u.x * v.y - u.y * v.x);
    let x = (v.y * u.dot(u) - u.y * v.dot(v)) / turn;
    let y = (u.x * v.dot(v) - v.x * u.dot(u)) / turn;
    let centre = a + at(x, y);
    let angle = |p: Vec3| (p.y - centre.y).atan2(p.x - centre.x);
    let start = angle(a);
    arc(centre, (a - centre).length(), start, start + (angle(c) - start).rem_euclid(TAU))
}

/// The toothed edge, counter-clockwise: the seat of each roller, then the tip up to the next seat.
fn toothed(teeth: u32, pitch_radius: f64) -> Border {
    let step = TAU / f64::from(teeth);
    let mut pieces = Vec::new();
    for k in 0..teeth {
        let angle = step * f64::from(k);
        let open = PI * 0.39;
        let seat = arc(polar(pitch_radius, angle), SEAT, angle + PI + open, angle + PI - open);
        let next = arc(polar(pitch_radius, angle + step), SEAT, angle + step + PI + open, angle + step + PI - open);
        let tip = polar(pitch_radius + 1.5, angle + step / 2.0);
        let top = through(seat.end_point(), tip, next.start_point());
        pieces.extend([seat, top]);
    }
    border(pieces)
}

/// A window between two spokes, clockwise: two arcs around the middle and two straight sides.
fn window(inner: f64, outer: f64, from: f64, to: f64) -> Result<Border> {
    let middle = Vec3::ZERO;
    Ok(border([
        line(polar(outer, from), polar(inner, from))?,
        arc(middle, inner, from, to),
        line(polar(inner, to), polar(outer, to))?,
        arc(middle, outer, to, from),
    ]))
}

fn drawing(teeth: u32, spokes: u32) -> Result<(Vec<Border>, f64)> {
    let pitch_radius = PITCH / (2.0 * (PI / f64::from(teeth)).sin());
    let mut all = vec![toothed(teeth, pitch_radius), round_hole(Vec3::ZERO, 14.0)];
    let step = TAU / f64::from(spokes);
    for k in 0..spokes {
        let angle = step * f64::from(k) + PI / 2.0;
        all.push(round_hole(polar(23.0, angle), 4.0));
        let (from, to) = (angle + 0.18, angle + step - 0.18);
        all.push(window(32.0, pitch_radius - 11.0, from, to)?);
    }
    Ok((all, pitch_radius))
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (teeth, spokes) = (values.count("teeth")?, values.count("spokes")?);
    stage.step("Draw the wheel", format!("{teeth} teeth for a chain of {PITCH} mm, {spokes} spokes."));
    let (borders, pitch_radius) = drawing(teeth, spokes)?;
    stage.note("Radius through the roller centres", pitch_radius, "mm");

    stage.step("Write the DXF file", "The toothed edge, the hub, five screw holes and the windows, all closed.");
    let file = file_of(&borders)?;
    let outlines = read(&file)?;
    stage.note("Size of the file", file.len() as f64, "bytes");
    let arcs = outlines.iter().flatten().filter(|corner| corner.1 != 0.0).count();
    stage.note("Arcs in the file", arcs as f64, "");

    stage.step("Cut the wheel", "The outlines read from the file, standing upright, 3 mm thick.");
    let cut = outlines.iter().map(|one| border_of(one, Vec3::ZERO)).collect::<Result<Vec<_>>>()?;
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let ring = raise(&mut stage.shapes, &upright, &cut, PLATE)?;
    // A second way to the same area: the kernel measures the body that was drawn, the file is summed by hand.
    let drawn = raise(&mut stage.shapes, &upright, &borders, PLATE)?;
    let exact = measure(&stage.shapes, &drawn)?.volume / PLATE;
    stage.proof("Area in the file", outlines.iter().map(area).sum(), "mm²", exact);
    stage.show("Chain ring", Look::Aluminium, ring)?;

    stage.step("Hub", "The axle of the pedals with its five screws.");
    let hub = [circle(Vec3::ZERO, 13.5), round_hole(Vec3::ZERO, 7.0)];
    let ahead = Frame { origin: Vec3::new(0.0, 4.0, 0.0), ..upright };
    let hub = raise(&mut stage.shapes, &ahead, &hub, 14.0)?;
    stage.show("Axle", Look::Steel, hub)?;
    let heads = (0..spokes).map(|k| {
        let spot = polar(23.0, TAU * f64::from(k) / f64::from(spokes) + PI / 2.0);
        let face = Frame { origin: Vec3::new(0.0, -PLATE, 0.0), ..upright };
        raise(&mut stage.shapes, &face, &[circle(spot, 6.0), round_hole(spot, 2.5)], 2.5)
    });
    let heads = together(&heads.collect::<Result<Vec<_>>>()?)?;
    stage.show("Screws", Look::Black, heads)?;

    if values.is_on("chain")? {
        stage.step("Chain", "Rollers in the upper gaps, and two ends that hang down.");
        chain(stage, teeth, pitch_radius)?;
    }
    Ok(())
}

/// The joints of the chain: on the wheel over the upper half, then straight down on both sides.
fn joints(teeth: u32, radius: f64) -> Vec<Vec3> {
    let step = TAU / f64::from(teeth);
    let last = teeth / 2;
    let mut all: Vec<Vec3> = (0..5).rev().map(|i| polar(radius, 0.0) - Vec3::Y * (PITCH * f64::from(i + 1))).collect();
    all.extend((0..=last).map(|k| polar(radius, step * f64::from(k))));
    let end = polar(radius, step * f64::from(last));
    let down = polar(1.0, step * f64::from(last) + PI / 2.0);
    all.extend((1..=5).map(|i| end + down * (PITCH * f64::from(i))));
    all
}

/// The outline of one side plate between two joints.
fn link(from: Vec3, to: Vec3) -> Result<[Border; 3]> {
    let way = (to - from).y.atan2((to - from).x);
    let end = 4.4;
    let (left, right) = (way + PI / 2.0, way - PI / 2.0);
    let outline = border([
        line(from + polar(end, right), to + polar(end, right))?,
        arc(to, end, right, right + PI),
        line(to + polar(end, left), from + polar(end, left))?,
        arc(from, end, left, left + PI),
    ]);
    Ok([outline, round_hole(from, 1.9), round_hole(to, 1.9)])
}

fn chain(stage: &mut Stage, teeth: u32, radius: f64) -> Result<()> {
    let joints = joints(teeth, radius);
    // Along y: the front of the wheel is at -3, its back at 0.
    let plane = |y: f64| Frame { origin: Vec3::new(0.0, y, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let (mut rollers, mut pins) = (Vec::new(), Vec::new());
    let (mut inner, mut outer): (Vec<Body>, Vec<Body>) = (Vec::new(), Vec::new());
    for &joint in &joints {
        rollers.push(raise(&mut stage.shapes, &plane(0.7), &[circle(joint, ROLLER), round_hole(joint, 1.9)], 4.4)?);
        pins.push(raise(&mut stage.shapes, &plane(3.4), &[circle(joint, 1.8)], 9.8)?);
    }
    for (number, pair) in joints.windows(2).enumerate() {
        let shape = link(pair[0], pair[1])?;
        let (list, sides) = if number % 2 == 0 { (&mut inner, [0.8, -4.4]) } else { (&mut outer, [2.0, -5.6]) };
        for y in sides {
            list.push(raise(&mut stage.shapes, &plane(y + 1.1), &shape, 1.1)?);
        }
    }
    stage.show("Rollers", Look::Brass, together(&rollers)?)?;
    stage.show("Pins", Look::Steel, together(&pins)?)?;
    stage.show("Inner plates", Look::Black, together(&inner)?)?;
    stage.show("Outer plates", Look::Red, together(&outer)?)
}
