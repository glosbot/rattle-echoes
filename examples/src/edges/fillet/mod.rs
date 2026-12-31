// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Round edges.

mod bracket;
mod cheese;
mod controller;
mod cross_handle;
mod dial;
mod fence;
mod lever;
mod log_wedge;
mod pan_lid;
mod pen_stand;
mod power_bank;
mod recorder;
mod remote;
mod soap_dish;
mod stop_bar;
mod tab_lid;
mod wall_tray;
mod wrist_rest;

use crate::Example;
use echoes_kernel::{
    Body, Result, Shapes, Topology, Vec3,
    edge::{Radius, Rounding, fillet},
    topology,
};

pub(super) const ABOUT: &str = "Rolls a ball along the edges that you choose and makes them round: outer edges lose \
                                material, inner ones get some. The radius can be the same everywhere or change on the way.";

pub(super) const EXAMPLES: &[Example] = &[
    bracket::EXAMPLE,
    controller::EXAMPLE,
    soap_dish::EXAMPLE,
    cross_handle::EXAMPLE,
    dial::EXAMPLE,
    tab_lid::EXAMPLE,
    pen_stand::EXAMPLE,
    wrist_rest::EXAMPLE,
    recorder::EXAMPLE,
    fence::EXAMPLE,
    lever::EXAMPLE,
    cheese::EXAMPLE,
    power_bank::EXAMPLE,
    remote::EXAMPLE,
    stop_bar::EXAMPLE,
    pan_lid::EXAMPLE,
    wall_tray::EXAMPLE,
    log_wedge::EXAMPLE,
];

/// The edges whose middle this function chooses.
fn edges(faces: &Topology, choose: impl Fn(Vec3) -> bool) -> Vec<u32> {
    let middle = |edge: &echoes_kernel::Edge| edge.curve.curve.point((edge.curve.start + edge.curve.end) / 2.0);
    (0..).zip(&faces.edges).filter(|(_, edge)| choose(middle(edge))).map(|(number, _)| number).collect()
}

/// One step that rounds groups of edges, each with its own radius.
fn round(shapes: &mut Shapes, body: &Body, groups: &[(&dyn Fn(Vec3) -> bool, f64)]) -> Result<Body> {
    let faces = topology(shapes, body)?;
    let one = |(choose, radius): &(&dyn Fn(Vec3) -> bool, f64)| Rounding {
        edges: edges(&faces, choose),
        radius: Radius::Constant(*radius),
        smooth: false,
    };
    fillet(shapes, body, &faces, &groups.iter().map(one).collect::<Vec<_>>(), true)
}

/// Whether two sizes are the same.
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// What a ball of this radius takes away along 1 mm of a square edge, and how far the middle of that lies from both faces.
fn corner(radius: f64) -> (f64, f64) {
    let quarter = std::f64::consts::FRAC_PI_4;
    ((1.0 - quarter) * radius * radius, radius * (5.0 / 6.0 - quarter) / (1.0 - quarter))
}
