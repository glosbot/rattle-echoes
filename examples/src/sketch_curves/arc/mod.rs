// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Arc.

mod cam;
mod carabiner;
mod garden_door;

use crate::Example;
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    sketch::{self, Border, CurveKind},
    solid::{PathCorners, Pipe, PipeSection, pipe},
};

pub(super) const ABOUT: &str = "Draws a piece of a circle: by its centre, through three points, onwards from another curve \
                                without a corner, or standing off the plane of the sketch.";

pub(super) const EXAMPLES: &[Example] = &[carabiner::EXAMPLE, cam::EXAMPLE, garden_door::EXAMPLE];

/// The size between an arc and its chord, from the radius and half of the chord.
fn segment(radius: f64, chord: f64) -> f64 {
    radius * radius * (chord / radius).asin() - chord * (radius * radius - chord * chord).sqrt()
}

/// The pieces of a path in the sketch plane, stood upright in front of the door.
fn stood(path: &Border) -> Vec<Segment> {
    path.iter()
        .map(|(_, piece)| {
            let up = |p: Vec3| Vec3::new(p.x, p.z, p.y);
            match &piece.curve {
                Curve::Line { origin, direction } => {
                    Segment { curve: Curve::Line { origin: up(*origin), direction: up(*direction) }, ..piece.clone() }
                }
                Curve::Circle { frame, radius } => {
                    let frame = Frame { origin: up(frame.origin), x: up(frame.x), y: up(frame.y), z: -up(frame.z) };
                    Segment { curve: Curve::Circle { frame, radius: *radius }, ..piece.clone() }
                }
                _ => piece.clone(),
            }
        })
        .collect()
}

fn exact(points: &mut Vec<Vec3>, curve: Segment) -> sketch::Curve {
    let start = points.len() as u32;
    points.extend([curve.start_point(), curve.end_point()]);
    sketch::Curve { kind: CurveKind::Exact { curve, start, end: start + 1 }, construction: false, reference: false }
}

fn tube(shapes: &mut Shapes, path: &[Segment], size: f64) -> Result<Body> {
    let step = Pipe { path, section: PipeSection::Round, size, wall: None, corners: PathCorners::Cut, part: 1.0 };
    pipe(shapes, &step)
}
