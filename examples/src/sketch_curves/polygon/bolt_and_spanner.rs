// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bolt, a washer, a nut and a ring spanner: one polygon around a circle gives the head, the nut and the spanner.

use crate::draw::{self, circle, level, raise, rod, round_hole, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Result, Vec3, common,
    curve::Segment,
    cut, join, measure,
    sketch::{
        Border, Drawing, areas,
        shapes::{Size, polygon},
    },
    solid::{End, cone},
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "bolt_and_spanner",
    name: "Bolt, nut and spanner",
    about: "A screw joint pulled apart. The bolt head, the nut and the hole of the spanner come from the same regular \
            polygon around a circle, so the circle is the width across the flat sides: the number that names a spanner.",
    look_at: "The orange wires at the top are the sketch: the sides of the polygon touch the circle in their middles. Change \
              the number of sides and head, nut and spanner stay a fit.",
    variants: &["around or inside a circle, any number of sides"],
    settings: &[
        Setting::choice("thread", "Thread", &["M12", "M10", "M8"]),
        Setting::count("sides", "Sides of the head and nut", 6, 4, 8),
        Setting::length("apart", "Distance between the parts", 16.0, 8.0, 26.0),
        Setting::angle("turn", "Turn of the nut and spanner", 20.0, -40.0, 70.0),
    ],
    build,
};

/// A sharp corner as long as the circle allows: the edges of head and nut are turned off at this angle.
const BEVEL: f64 = PI / 6.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    // The diameter and the pitch of the thread, and the width across the flats of its head, in millimetres.
    let (name, d, pitch, width) = match values.choice("thread")? {
        "M12" => ("M12", 12.0, 1.75, 19.0),
        "M10" => ("M10", 10.0, 1.5, 17.0),
        _ => ("M8", 8.0, 1.25, 13.0),
    };
    let (sides, apart, turn) = (values.count("sides")?, values.number("apart")?, values.angle("turn")?);
    let half = width / 2.0;
    let around = Size::Around(half);
    // The area of a regular polygon around a circle of this radius.
    let area = f64::from(sides) * half * half * (PI / f64::from(sides)).tan();

    stage.step(
        "Polygon around a circle",
        format!("{sides} sides that touch a circle of {width} mm, the width of the spanner for an {name} thread."),
    );
    let mut sketch = Drawing::default();
    polygon(&mut sketch, Vec3::ZERO, sides, around, -FRAC_PI_2)?;
    let found = areas(&sketch)?;
    let shape = found.first().ok_or_else(|| Error::broken("no area"))?;
    stage.proof("Area of the polygon", shape.size, "mm²", area);
    let outline = shape.borders.clone();

    stage.step(
        "Bolt",
        format!("The polygon pushed up to a head, turned off at its corners, and a shank of {d} mm with rings that stand for the {name} thread."),
    );
    let (high, long) = (0.65 * d, 3.0 * d);
    let prism = raise(&mut stage.shapes, &level(0.0), &outline, high)?;
    stage.proof("Volume of the head before it is turned", measure(&stage.shapes, &prism)?.volume, "mm³", area * high);
    stage.before("Head before turning", prism.clone())?;
    let head = turned(stage, &prism, half, sides, [0.0, high], [false, true])?;
    let top = high + long;
    // Rings with slanted sides stand for the thread: they look like it and are cheap to make.
    let (crest, root) = (d / 2.0, d / 2.0 - 0.6 * pitch);
    let rings = (0.65 * long / pitch) as u32;
    let start = top - f64::from(rings) * pitch;
    let z = |h: f64| Vec3::Z * h;
    let end = |h: f64, radius: f64| End { centre: z(h), radius };
    let shank = rod(&mut stage.shapes, z(high - 0.5), z(start), crest)?;
    let mut pieces = vec![head, shank];
    for ring in 0..rings {
        let low = start + f64::from(ring) * pitch;
        pieces.push(cone(&mut stage.shapes, end(low, root), end(low + pitch / 2.0, crest))?);
        pieces.push(cone(&mut stage.shapes, end(low + pitch / 2.0, crest), end(low + pitch, root))?);
    }
    let bolt = join(&stage.shapes, &pieces.iter().collect::<Vec<_>>())?;
    stage.show("Bolt", Look::Steel, bolt)?;

    stage.step("Washer", "A flat ring under the nut.");
    let thick = 0.2 * d;
    let low = top + apart;
    let ring = [circle(Vec3::ZERO, d), round_hole(Vec3::ZERO, d / 2.0 + 0.4)];
    let washer = raise(&mut stage.shapes, &level(low), &ring, thick)?;
    stage.show("Washer", Look::Aluminium, washer)?;

    stage.step("Nut", "The same polygon again, turned off on both sides, with a countersunk hole in its middle.");
    let (bottom, height) = (low + thick + apart, 0.8 * d);
    let prism = raise(&mut stage.shapes, &level(bottom), &outline, height)?;
    let blank = turned(stage, &prism, half, sides, [bottom, bottom + height], [true, true])?;
    // The hole of the nut, with a countersink on both sides.
    let z = |h: f64| Vec3::Z * h;
    let end = |h: f64, radius: f64| End { centre: z(h), radius };
    let bore = d / 2.0 - 0.3 * pitch;
    let hole = rod(&mut stage.shapes, z(bottom - 1.0), z(bottom + height + 1.0), bore)?;
    let below = cone(&mut stage.shapes, end(bottom - 1.0, bore + 2.0), end(bottom + 1.0, bore))?;
    let over = cone(&mut stage.shapes, end(bottom + height - 1.0, bore), end(bottom + height + 1.0, bore + 2.0))?;
    let nut = cut(&stage.shapes, &blank, &[&hole, &below, &over])?;
    // The nut and the spanner are turned together about the axis of the bolt, so that they still fit.
    let swing = echoes_kernel::turn(&echoes_kernel::Axis { origin: Vec3::ZERO, direction: Vec3::Z }, turn)?;
    let nut = echoes_kernel::moved(&mut stage.shapes, &nut, &swing)?;
    stage.show("Nut", Look::Brass, nut)?;

    stage.step("Spanner", "A disc with the polygon as its hole, 0.2 mm wider all round than the nut, and a handle.");
    let mut jaw = Drawing::default();
    polygon(&mut jaw, Vec3::ZERO, sides, Size::Around(half + 0.2), -FRAC_PI_2)?;
    let hole: Vec<Border> = areas(&jaw)?.into_iter().flat_map(|a| a.borders).collect();
    let thick = 0.5 * d;
    let z = bottom + (height - thick) / 2.0;
    let disc = raise(&mut stage.shapes, &level(z), &[circle(Vec3::ZERO, width * 0.98)], thick)?;
    let reach = width * 4.6;
    let handle =
        [draw::rounded_rectangle(draw::at(width * 0.7, -width * 0.34), draw::at(reach, width * 0.34), width * 0.3)?];
    let handle = raise(&mut stage.shapes, &level(z), &handle, thick)?;
    let body = join(&stage.shapes, &[&disc, &handle])?;
    let mouth = raise(&mut stage.shapes, &level(z - 1.0), &hole, thick + 2.0)?;
    let eye = rod(
        &mut stage.shapes,
        Vec3::new(reach - width * 0.34, 0.0, z - 1.0),
        Vec3::new(reach - width * 0.34, 0.0, z + thick + 1.0),
        width * 0.17,
    )?;
    let spanner = cut(&stage.shapes, &body, &[&mouth, &eye])?;
    let spanner = echoes_kernel::moved(&mut stage.shapes, &spanner, &swing)?;
    stage.note("The spanner can be set on again after every", 360.0 / f64::from(sides), "deg");
    stage.show("Spanner", Look::Blue, spanner)?;

    stage.step("The sketch", "The circle and the polygon around it, above the nut.");
    let above = Vec3::Z * (bottom + height + apart + 8.0);
    let mut seen: Vec<Segment> = vec![draw::arc(above, half, 0.0, 2.0 * PI)];
    for number in 0..sketch.curves.len() as u32 {
        let side = sketch.segment(number)?;
        seen.push(draw::line(side.start_point() + above, side.end_point() + above)?);
    }
    seen.push(draw::line(above, above - Vec3::Y * half)?);
    let seen = wires(&mut stage.shapes, &seen, 0.7)?;
    let seen = echoes_kernel::moved(&mut stage.shapes, &seen, &swing)?;
    stage.mark("Polygon and its circle", seen)
}

/// The prism with its corners turned off at one or both ends: what a lathe leaves of it.
fn turned(
    stage: &mut Stage,
    prism: &Body,
    half: f64,
    sides: u32,
    [low, high]: [f64; 2],
    ends: [bool; 2],
) -> Result<Body> {
    let far = half / (PI / f64::from(sides)).cos() + 0.5;
    let rise = (far - half * 0.97) * BEVEL.tan();
    let z = |h: f64| Vec3::Z * h;
    let (from, to) = (if ends[0] { low + rise } else { low }, if ends[1] { high - rise } else { high });
    let mut pieces = vec![rod(&mut stage.shapes, z(from), z(to), far)?];
    for (end, near, base) in [(ends[0], low, from), (ends[1], high, to)] {
        if end {
            let small = End { centre: z(near), radius: half * 0.97 };
            let large = End { centre: z(base), radius: far };
            pieces.push(cone(&mut stage.shapes, small, large)?);
        }
    }
    let round = join(&stage.shapes, &pieces.iter().collect::<Vec<_>>())?;
    common(&stage.shapes, &[prism, &round])
}
