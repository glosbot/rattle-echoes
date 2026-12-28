// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Surface through points or curves.

mod bottle;
mod deck;
mod egg_tray;
mod mask;
mod mouse;

use crate::Example;
use echoes_kernel::{
    Body, Error, Result, Shapes, Vec3,
    file::faces::Piece,
    surface::{
        SplineSurface, Surface,
        patches::{Pairing, ruled},
        stitch_pieces,
    },
};
use std::sync::Arc;

pub(super) const ABOUT: &str = "Lays one smooth surface through a grid of points or a net of curves, near a function, or \
                                near points that lie without any order.";

pub(super) const EXAMPLES: &[Example] =
    &[deck::EXAMPLE, bottle::EXAMPLE, egg_tray::EXAMPLE, mouse::EXAMPLE, mask::EXAMPLE];

/// A whole spline surface as a surface body with exact borders.
fn sheet(shapes: &mut Shapes, surface: &SplineSurface) -> Result<Body> {
    let piece = Piece::whole(surface.clone())?;
    let sewn = stitch_pieces(shapes, &[piece], 1e-6, false)?;
    sewn.bodies.into_iter().next().ok_or_else(|| Error::broken("a surface without a body"))
}

/// The solid between two surfaces that are made alike: a straight wall goes from each border of the one to the same
/// border of the other, and all of them are sewn together.
fn between(shapes: &mut Shapes, front: &SplineSurface, back: &SplineSurface) -> Result<Body> {
    let (front, back) = (Piece::whole(front.clone())?, Piece::whole(back.clone())?);
    let mut walls = Vec::new();
    for (one, other) in front.borders.iter().flatten().zip(back.borders.iter().flatten()) {
        walls.push(Piece::whole(ruled(one, other, Pairing::Parameter)?)?);
    }
    walls.extend([front, back]);
    let sewn = stitch_pieces(shapes, &walls, 1e-6, true)?;
    let body = sewn.bodies.into_iter().next().filter(|body| body.solid);
    body.ok_or_else(|| Error::broken("the surfaces do not close a solid"))
}

/// The same surface at another place.
fn shifted(surface: &SplineSurface, by: Vec3) -> SplineSurface {
    let mut moved = surface.clone();
    moved.points.iter_mut().for_each(|p| *p = *p + by);
    moved
}

/// The greatest distance of any of these points from the surface.
fn farthest(surface: &SplineSurface, points: &[Vec3]) -> f64 {
    let surface = Surface::Spline(Arc::new(surface.clone()));
    points.iter().map(|&p| surface.nearest(p).distance.abs()).fold(0.0, f64::max)
}
