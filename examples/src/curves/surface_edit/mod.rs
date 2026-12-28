// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Spline surfaces cut, refined, turned round, made longer and shifted.

mod bonnet;
mod dinghy;
mod front;
mod roofs;

use crate::draw::{arrow, at, line};
use crate::{Example, Look, Stage};
use echoes_kernel::{
    Body, Error, Result, Shapes,
    curve::{self, Curve, Segment},
    file::faces::Piece,
    surface::{SplineSurface, Surface, stitch_pieces, thicken},
};
use std::f64::consts::PI;
use std::sync::Arc;

pub(super) const ABOUT: &str = "Changes a spline surface: cuts a range out of it or splits it, gives it a finer net of \
                                points without moving it, turns its two directions, makes it longer at a border, or \
                                makes a second surface at a fixed distance.";

pub(super) const EXAMPLES: &[Example] = &[dinghy::EXAMPLE, bonnet::EXAMPLE, roofs::EXAMPLE];

/// A piece of surface as a body without thickness.
fn sheet(shapes: &mut Shapes, surface: SplineSurface) -> Result<Body> {
    Ok(stitch_pieces(shapes, &[Piece::whole(surface)?], 1e-6, false)?.bodies.remove(0))
}

/// Arrows along u (red), along v (green) and along the front (yellow) of a surface, a little in front of it.
fn directions(stage: &mut Stage, name: &str, surface: &SplineSurface, at: (f64, f64), long: f64) -> Result<()> {
    let surface = Surface::Spline(Arc::new(surface.clone()));
    let (point, normal) = surface.point_and_normal(at.0, at.1);
    let normal = normal.ok_or_else(|| Error::broken("the surface has no front here"))?;
    let steps = surface.derivatives(at.0, at.1);
    let from = point + normal * 5.0;
    for (way, to, look) in [("u", steps.u, Look::Red), ("v", steps.v, Look::Green), ("front", normal, Look::Yellow)] {
        let to = from + to.unit().ok_or_else(|| Error::broken("a direction without length"))? * long;
        let arrow = arrow(&mut stage.shapes, from, to, 2.4)?;
        stage.show(format!("Direction {way}, {name}"), look, arrow)?;
    }
    Ok(())
}

/// The four borders of a surface as curves.
fn rim(surface: &SplineSurface) -> Vec<Segment> {
    let (u, v) = (surface.domain_u(), surface.domain_v());
    let lines = [surface.line_at_u(u.0), surface.line_at_u(u.1), surface.line_at_v(v.0), surface.line_at_v(v.1)];
    lines.into_iter().map(curve).collect()
}

fn curve(spline: curve::Spline) -> Segment {
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

/// The upper half of a cylinder around x, 18 mm wide, with a thickness.
fn half_round(shapes: &mut Shapes, surface: Surface, thickness: f64) -> Result<Body> {
    let rim = [at(0.0, 0.0), at(PI, 0.0), at(PI, 18.0), at(0.0, 18.0)];
    let rim = [line(rim[0], rim[1])?, line(rim[1], rim[2])?, line(rim[2], rim[3])?, line(rim[3], rim[0])?];
    let piece = Piece::outlined(surface, &rim, &[])?;
    let sheet = stitch_pieces(shapes, &[piece], 1e-6, false)?.bodies.remove(0);
    thicken(shapes, &sheet, thickness, false)
}
