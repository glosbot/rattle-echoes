// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A flat face of a body, turned around one of its edges.

use crate::{judged::compare, ours, outline::outline};
use body::{Shapes, cut, join, topology};
use feature::{Extrude, extrude, revolve_face};
use geom::Frame;
use num::Vec3;

#[test]
fn face() {
    compare("revolve_face", |case| {
        let mut shapes = Shapes::default();
        let (plan, height) = (outline(&case.rows("plan")), case.number("height"));
        let raised = Extrude {
            place: Frame::WORLD,
            borders: std::slice::from_ref(&plan),
            start: 0.0,
            end: height,
            taper: [0.0; 2],
            solid: true,
        };
        let block = extrude(&mut shapes, &raised)?;
        let parts = topology(&shapes, &block)?;
        // The upper face, and its edge over the chosen piece of the plan.
        let up = |p: Vec3| (p.z - height).abs() < 1e-6;
        let face = parts.faces.iter().position(|f| up(f.centre)).expect("an upper face") as u32;
        let (_, own) = &plan[case.number("edge") as usize];
        let middle = own.curve.point((own.start + own.end) / 2.0) + Vec3::Z * height;
        let edge = parts
            .edges
            .iter()
            .position(|e| (e.curve.curve.point((e.curve.start + e.curve.end) / 2.0) - middle).length() < 1e-6);
        let edge = edge.expect("an edge there") as u32;
        let angles = case.two("angles").map(f64::to_radians);
        let lifted = revolve_face(&mut shapes, &parts, face, edge, angles)?;
        let body = match case.number("body") as i32 {
            0 => lifted,
            1 => join(&shapes, &[&block, &lifted])?,
            _ => cut(&shapes, &block, &[&lifted])?,
        };
        ours::body(&shapes, &body)
    });
}
