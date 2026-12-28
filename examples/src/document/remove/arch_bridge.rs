// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A stone arch that is built over a wooden frame, and the frame is taken out at the end.

use crate::draw::{arc, at, block, border, line, polygon, raise, rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Frame, Result, Vec3, cut, measure};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "arch_bridge",
    name: "Stone bridge and its wooden frame",
    about: "Stones of an arch do not hold before the last one is in, so masons lay them on a wooden frame. The design works \
            in the same order: frame, stones, road. Then one step takes the frame out, and nothing else changes, because \
            the stones have already got their shape.",
    look_at: "The wooden frame below the arch is gone, and the stones hold. Switch the removal off, and it is back. It \
              is also among the bodies from before, where it can be shown at any time.",
    variants: &["body or component"],
    settings: &[
        Setting::count("stones", "Stones in the arch", 13, 7, 21),
        Setting::length("span", "Width of the opening", 120.0, 80.0, 160.0),
        Setting::length("width", "Width of the road", 46.0, 30.0, 70.0),
        Setting::switch("taken", "Frame taken out", true),
    ],
    build,
};

/// The thickness of the arch, the joint between two stones, and the height of the piers.
const THICK: f64 = 16.0;
const JOINT: f64 = 0.8;
const PIER: f64 = 22.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (inner, width) = (values.number("span")? / 2.0, values.number("width")?);
    let outer = inner + THICK;
    // The bridge is drawn from the front: x to the right, y up, and pushed to the back.
    let front = Frame { origin: Vec3::Y * width, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };

    stage.step("Piers", "Two blocks that carry the arch.");
    for (name, side) in [("Left pier", -1.0), ("Right pier", 1.0)] {
        let (low, high) = ((inner - 4.0) * side, (outer + 14.0) * side);
        let outline = rectangle(at(low.min(high), -PIER), at(low.max(high), -JOINT))?;
        let pier = raise(&mut stage.shapes, &front, &[outline], width)?;
        stage.show(name, Look::Grey, pier)?;
    }

    stage
        .step("Wooden frame", "Three ribs with planks on them. Their upper side is the shape on which the stones lie.");
    let mut wood = Vec::new();
    let under = inner - JOINT - 5.0;
    for place in [0.1, 0.5, 0.9] {
        let thick = 5.0;
        let rib = Frame { origin: Vec3::Y * (width * place + thick / 2.0), ..front };
        let half = border([arc(Vec3::ZERO, under, 0.0, PI), line(at(-under, 0.0), at(under, 0.0))?]);
        let opening = polygon(&[at(-under * 0.6, 8.0), at(0.0, under * 0.8), at(under * 0.6, 8.0)])?;
        wood.push(raise(&mut stage.shapes, &rib, &[half, opening], thick)?);
    }
    let planks = 24;
    for number in 0..planks {
        let turn = PI * (f64::from(number) + 0.5) / f64::from(planks);
        let (sin, cos) = turn.sin_cos();
        let half = PI * under / f64::from(planks) * 0.42;
        let place = Frame {
            origin: Vec3::new(under * cos, width, under * sin),
            x: Vec3::new(sin, 0.0, -cos),
            y: Vec3::new(cos, 0.0, sin),
            z: -Vec3::Y,
        };
        wood.push(raise(&mut stage.shapes, &place, &[rectangle(at(-half, 0.3), at(half, 4.6))?], width)?);
    }
    let frame = crate::draw::together(&wood)?;
    stage.show("Wooden frame", Look::Wood, frame)?;

    let stones = values.count("stones")?;
    stage.step(
        "Stones",
        format!("{stones} stones from pier to pier, the last one in the middle. Joints of {JOINT} mm."),
    );
    let mut volume = 0.0;
    let part = PI / f64::from(stones);
    for number in 0..stones {
        // The joint is as wide outside as inside, so its angle differs on both sides.
        let ends = |radius: f64| {
            let gap = (JOINT / 2.0 / radius).asin();
            (part * f64::from(number) + gap, part * f64::from(number + 1) - gap)
        };
        let ((a, b), (c, d)) = (ends(outer), ends(inner));
        let round = |radius: f64, angle: f64| at(radius * angle.cos(), radius * angle.sin());
        let outline = border([
            arc(Vec3::ZERO, outer, a, b),
            line(round(outer, b), round(inner, d))?,
            arc(Vec3::ZERO, inner, d, c),
            line(round(inner, c), round(outer, a))?,
        ]);
        let stone = raise(&mut stage.shapes, &front, &[outline], width)?;
        volume += measure(&stage.shapes, &stone)?.volume;
        let look = if 2 * number + 1 == stones { Look::Red } else { Look::White };
        stage.show(format!("Stone {}", number + 1), look, stone)?;
    }
    // The half ring without its joints, which are strips of the same width everywhere.
    let ring = |radius: f64| {
        let half = JOINT / 2.0;
        radius * radius * (PI / 2.0 - f64::from(stones) * (half / radius).asin())
            - f64::from(stones) * half * (radius * radius - half * half).sqrt()
    };
    stage.proof("Volume of all stones", volume, "mm³", (ring(outer) - ring(inner)) * width);

    stage.step("Road", "A slab over the arch, with room for the stones below it.");
    let road = road(stage, &front, inner, width)?;
    stage.show("Road", Look::Aluminium, road)?;

    if values.is_on("taken")? {
        stage.step(
            "Take the frame out",
            "The arch carries itself now. The frame leaves the design, and the way below is free.",
        );
        stage.remove("Wooden frame")?;
    }
    Ok(())
}

/// The slab: a little wider than the arch, and hollow where the arch is.
fn road(stage: &mut Stage, front: &Frame, inner: f64, width: f64) -> Result<Body> {
    let (outer, long) = (inner + THICK, inner + THICK + 14.0);
    let slab = block(&mut stage.shapes, Vec3::new(-long, 0.0, outer - 7.0), Vec3::new(long, width, outer + 7.0))?;
    let room = raise(&mut stage.shapes, front, &[crate::draw::circle(Vec3::ZERO, outer + JOINT)], width)?;
    cut(&stage.shapes, &slab, &[&room])
}
