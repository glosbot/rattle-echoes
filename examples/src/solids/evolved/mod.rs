// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Outline carried around another outline.

mod baking_tin;
mod house;
mod picture_frame;

use crate::draw::{arc, at, border, line, raise};
use crate::{Example, Look, Stage};
use echoes_kernel::{Frame, Result, Vec3, sketch::Border};
use std::f64::consts::{PI, TAU};

pub(super) const ABOUT: &str = "Carries one cross-section all the way around a flat outline: its x leads away from \
                                the outline, its y is up. In the corners the walls meet, so a frame or a moulding \
                                comes out closed.";

pub(super) const EXAMPLES: &[Example] = &[picture_frame::EXAMPLE, house::EXAMPLE, baking_tin::EXAMPLE];

/// The next point of a cross-section: straight there, or around a middle, the shorter way.
#[derive(Clone, Copy)]
enum To {
    Line(f64, f64),
    Arc(f64, f64, [f64; 2]),
}

/// A cross-section with its area and its first moment about the outline, which is the area times the distance of its
/// centre of gravity. Both follow from the corners and arcs alone.
struct Section {
    border: Border,
    area: f64,
    moment: f64,
}

/// A closed cross-section that goes counter-clockwise from a first point. `scale` makes all of it larger.
fn section(first: [f64; 2], way: &[To], scale: f64) -> Result<Section> {
    let point = |p: [f64; 2]| at(p[0] * scale, p[1] * scale);
    let mut here = point(first);
    let mut pieces = Vec::new();
    let (mut area, mut moment) = (0.0, 0.0);
    for to in way.iter().copied().chain([To::Line(first[0], first[1])]) {
        let (next, middle) = match to {
            To::Line(x, y) => (point([x, y]), None),
            To::Arc(x, y, middle) => (point([x, y]), Some(point(middle))),
        };
        // The straight piece between the two points, as in the shoelace sum.
        let cross = here.x * next.y - next.x * here.y;
        area += cross / 2.0;
        moment += (here.x + next.x) * cross / 6.0;
        if let Some(middle) = middle {
            let angle = |p: Vec3| (p.y - middle.y).atan2(p.x - middle.x);
            let radius = (here - middle).length();
            let mut turn = (angle(next) - angle(here)).rem_euclid(TAU);
            if turn > PI {
                turn -= TAU;
            }
            // The slice between the arc and its chord, and how far its centre of gravity lies from the middle.
            let slice = radius * radius / 2.0 * (turn - turn.sin());
            let far = 4.0 * radius * (turn / 2.0).sin().abs().powi(3) / (3.0 * (turn.abs() - turn.abs().sin()));
            area += slice;
            moment += slice * (middle.x + far * (angle(here) + turn / 2.0).cos());
            pieces.push(arc(middle, radius, angle(here), angle(here) + turn));
        } else if (next - here).length() > 1e-9 {
            pieces.push(line(here, next)?);
        }
        here = next;
    }
    Ok(Section { border: border(pieces), area, moment })
}

/// The cross-section itself as a thin red plate, standing upright at a place, so that one sees it from the front.
fn sample(stage: &mut Stage, section: &Section, place: Vec3) -> Result<()> {
    let upright = Frame { origin: place, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let plate = raise(&mut stage.shapes, &upright, std::slice::from_ref(&section.border), 2.0)?;
    stage.show("Cross-section", Look::Red, plate)
}
