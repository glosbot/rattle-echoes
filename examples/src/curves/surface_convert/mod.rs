// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Surfaces written as splines, and splines taken apart into Bezier patches.

mod lighthouse;
mod teapot;
mod turbine;

use crate::draw::{dots, rod, together};
use crate::{Look, Stage};
use echoes_kernel::{
    Body, Error, Result, Vec3,
    file::faces::Piece,
    surface::{SplineSurface, Surface, stitch_pieces},
};
use std::sync::Arc;

pub(super) const ABOUT: &str = "Writes a cylinder, cone, ball or ring as a spline surface with control points, without \
                                changing its shape, and takes any spline surface apart into Bezier patches and puts \
                                them together again.";

pub(super) const EXAMPLES: &[crate::Example] = &[lighthouse::EXAMPLE, teapot::EXAMPLE, turbine::EXAMPLE];

/// A piece of surface as a body without thickness.
fn sheet(stage: &mut Stage, surface: SplineSurface) -> Result<Body> {
    Ok(stitch_pieces(&mut stage.shapes, &[Piece::whole(surface)?], 1e-6, false)?.bodies.remove(0))
}

/// The control points of a surface as small balls, joined by thin bars to their neighbours: its net. The points stand
/// where `surface.points` says, moved by `shift`. Points that fall together are drawn once.
fn net(stage: &mut Stage, name: &str, surface: &SplineSurface, shift: Vec3, size: f64) -> Result<()> {
    let count_v = surface.count_v();
    let places: Vec<Vec3> = surface.points.iter().map(|&p| p + shift).collect();
    let mut points: Vec<Vec3> = Vec::new();
    let number: Vec<usize> = places
        .iter()
        .map(|&p| match points.iter().position(|q| (*q - p).length() < 1e-6) {
            Some(found) => found,
            None => {
                points.push(p);
                points.len() - 1
            }
        })
        .collect();
    let mut bars: Vec<(usize, usize)> = Vec::new();
    for i in 0..places.len() {
        let next = [(i + count_v < places.len()).then(|| i + count_v), ((i + 1) % count_v != 0).then(|| i + 1)];
        for other in next.into_iter().flatten() {
            let (a, b) = (number[i].min(number[other]), number[i].max(number[other]));
            if a != b && !bars.contains(&(a, b)) {
                bars.push((a, b));
            }
        }
    }
    let balls = dots(&mut stage.shapes, &points, size)?;
    stage.show(format!("Points of {name}"), Look::Black, balls)?;
    let mut rods = Vec::new();
    for (a, b) in bars {
        let way = (points[b] - points[a]).unit().ok_or_else(|| Error::broken("two points at one place"))?;
        let short = way * (size * 0.55);
        rods.push(rod(&mut stage.shapes, points[a] + short, points[b] - short, size * 0.14)?);
    }
    // In parts of a hundred bars at most, so that the STEP file stays small
    for (part, some) in rods.chunks(100).enumerate() {
        let some = together(some)?;
        stage.show(format!("Net of {name}, {}", part + 1), Look::Grey, some)?;
    }
    Ok(())
}

/// The same surface somewhere else.
fn moved(surface: &SplineSurface, by: Vec3) -> SplineSurface {
    SplineSurface { points: surface.points.iter().map(|&p| p + by).collect(), ..surface.clone() }
}

fn area(surface: &SplineSurface) -> f64 {
    Surface::Spline(Arc::new(surface.clone())).area(surface.domain_u(), surface.domain_v())
}
