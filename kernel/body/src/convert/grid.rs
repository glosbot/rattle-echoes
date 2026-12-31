// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces cut along lines of a fixed u or v.
//!
//! 1. Every edge gets corners where a line crosses it, for both faces beside it.
//! 2. The lines divide the parameters of the surface into cells, each a rectangle. In a cell the border of the face comes
//!    in chains: each enters the cell on one of its sides and leaves it on one. From where a chain leaves, the border of the
//!    new face goes on along the sides of the cell, counter-clockwise, up to where the next chain enters (Weiler and
//!    Atherton, 1977). What lies between two corners on a line becomes an edge, the same for the cells on both sides.
//! 3. A cell that no edge enters belongs to the face as a whole or not at all: its neighbours know.
//!
//! Where a surface comes back to itself there has to be a line, or a cell would be no rectangle. A line that nobody asked for
//! is taken out again at the end, and the faces beside it become one.

use super::chart::{Chart, Walk, round};
use super::plan::Plan;
use super::split::split;
use crate::exact::{Body, Edge, Loop};
use crate::faces::borders;
use geom::Surface;
use num::{Error, Result};
use std::collections::BTreeSet;

/// A place this close to a line or to a corner, in millimetres, is on it: ten times what edges may lie beside surfaces.
pub(super) const NEAR: f64 = 1e-5;

/// Where the faces of a body are cut: for each face values of u and values of v.
pub(super) type Cuts = Vec<[Vec<f64>; 2]>;

/// The body with its faces cut, and for each new face the number of the old one. Faces without a cut stay as they are, but
/// for new corners on edges that a neighbour cuts, and at the parameters that `extra` has for each edge.
pub(super) fn cut(body: &Body, cuts: &Cuts, extra: &[Vec<f64>]) -> Result<(Body, Vec<u32>)> {
    let near = NEAR.max(2.0 * body.gap);
    let is_cut: Vec<bool> = cuts.iter().map(|cuts| cuts.iter().any(|own| !own.is_empty())).collect();
    // The surfaces first: they are the same after the edges have got their corners
    let surfaces: Vec<Surface> = body.faces.iter().map(|face| face.surface.clone()).collect();
    let charts: Vec<Option<Chart>> =
        surfaces.iter().zip(&is_cut).map(|(surface, cut)| cut.then(|| Chart::new(surface))).collect();
    let body = at_tips(&split(body, extra, &vec![false; body.corners.len()], near)?, &charts, near)?;
    let loops = borders(&body)?;
    let mut plans: Vec<Option<Plan>> = Vec::with_capacity(charts.len());
    let mut stops = vec![Vec::new(); body.edges.len()];
    let mut held = vec![false; body.corners.len()];
    for (number, chart) in charts.iter().enumerate() {
        let Some(chart) = chart else {
            plans.push(None);
            continue;
        };
        let walks: Vec<Vec<Walk>> =
            loops[number].iter().map(|sides| round(chart, &body, sides, near)).collect::<Result<_>>()?;
        let plan = Plan::new(chart, &body, &walks, &cuts[number], near);
        for walk in walks.iter().flatten() {
            for t in plan.crossings(&body, walk)? {
                stops[walk.side.edge as usize].push(t);
            }
            let edge = &body.edges[walk.side.edge as usize];
            for (corner, (_, at)) in [(edge.start, walk.first()), (edge.end, walk.last())] {
                held[corner as usize] |= [0, 1].iter().any(|&axis| plan.on(axis, *at).is_some());
            }
        }
        plans.push(Some(plan));
    }
    let mut body = split(&body, &stops, &held, near)?;
    let loops = borders(&body)?;
    let (mut faces, mut from) = (Vec::new(), Vec::new());
    for (number, plan) in plans.iter().enumerate() {
        let found = match plan {
            Some(plan) => plan
                .faces(&mut body, number, &loops[number])
                .map_err(|error| Error { text: format!("face {number}: {}", error.text), ..error })?,
            None => vec![body.faces[number].clone()],
        };
        from.extend(vec![number as u32; found.len()]);
        faces.extend(found);
    }
    for shell in &mut body.shells {
        let own: BTreeSet<u32> = shell.faces.iter().copied().collect();
        shell.faces = (0..faces.len() as u32).filter(|&face| own.contains(&from[face as usize])).collect();
    }
    body.faces = faces;
    Ok((without_rest(body), from))
}

/// The body with a corner wherever an edge goes through a point in which one of the surfaces beside it shrinks.
pub(super) fn at_tips(body: &Body, charts: &[Option<Chart>], near: f64) -> Result<Body> {
    let mut stops = vec![Vec::new(); body.edges.len()];
    for (face, chart) in body.faces.iter().zip(charts) {
        let Some(chart) = chart else { continue };
        for border in &face.loops {
            let Loop::Edges(sides) = border else { continue };
            for side in sides {
                let edge = &body.edges[side.edge as usize];
                for tip in &chart.tips {
                    let t = edge.curve.nearest(tip.point);
                    if (edge.curve.curve.point(t) - tip.point).length() <= near {
                        stops[side.edge as usize].push(t);
                    }
                }
            }
        }
    }
    split(body, &stops, &vec![false; body.corners.len()], near)
}

/// The same without edges and corners that nothing uses.
pub(super) fn without_rest(mut body: Body) -> Body {
    let mut edge_of = vec![u32::MAX; body.edges.len()];
    let mut corner_of = vec![u32::MAX; body.corners.len()];
    let (mut edges, mut corners) = (Vec::new(), Vec::new());
    let mut place = |corner: u32| {
        let own = &mut corner_of[corner as usize];
        if *own == u32::MAX {
            corners.push(body.corners[corner as usize]);
            *own = corners.len() as u32 - 1;
        }
        *own
    };
    for border in body.faces.iter_mut().flat_map(|face| &mut face.loops) {
        match border {
            Loop::Corner(corner) => *corner = place(*corner),
            Loop::Edges(sides) => {
                for side in sides {
                    let own = &mut edge_of[side.edge as usize];
                    if *own == u32::MAX {
                        let edge = &body.edges[side.edge as usize];
                        edges.push(Edge { curve: edge.curve.clone(), start: place(edge.start), end: place(edge.end) });
                        *own = edges.len() as u32 - 1;
                    }
                    side.edge = *own;
                }
            }
        }
    }
    Body { edges, corners, ..body }
}

impl Walk {
    fn first(&self) -> &(f64, [f64; 2]) {
        if self.side.forward { &self.places[0] } else { &self.places[self.places.len() - 1] }
    }

    fn last(&self) -> &(f64, [f64; 2]) {
        if self.side.forward { &self.places[self.places.len() - 1] } else { &self.places[0] }
    }
}
