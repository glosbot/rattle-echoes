// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `edge`: rounding and bevelling.

use crate::fix::{BAD, Fix, NAN, Table, either};
use body::Body;
use feature::{
    Bevel, BevelSize, Radius, Rounding, chamfer, chosen, fillet, fillet_and_rules, tangent_chain, tangent_run,
};
use num::Result;

fn round(f: &mut Fix, edges: &[u32], radius: Radius, ball: bool) -> Result<()> {
    let roundings = [Rounding { edges: edges.to_vec(), radius, smooth: false }];
    let body = fillet(&mut f.shapes, &f.block, &f.parts, &roundings, ball);
    either(f, body, |body: &Body| vec![body])
}

fn bevel(f: &mut Fix, edges: &[u32], size: BevelSize) -> Result<()> {
    let bevels = [Bevel { edges: edges.to_vec(), size }];
    let body = chamfer(&mut f.shapes, &f.block, &f.parts, &bevels);
    either(f, body, |body: &Body| vec![body])
}

#[test]
fn rounding_and_bevelling() {
    let mut table = Table(Vec::new());
    table.add("fillet, ordinary", "", |f| round(f, &[0], Radius::Constant(2.0), false));
    table.add("chamfer, ordinary", "", |f| bevel(f, &[0], BevelSize::Equal(2.0)));
    table.each("fillet radius", "radius", &BAD, |f, r| round(f, &[0], Radius::Constant(r), false));
    table.each("fillet radius", "?", &[1e-300, 1e-7, 1000.0], |f, r| round(f, &[0], Radius::Constant(r), true));
    table.each("chamfer width", "?", &BAD, |f, a| bevel(f, &[0], BevelSize::Equal(a)));
    table.each("chamfer second", "?", &BAD, |f, b| {
        bevel(f, &[0], BevelSize::Two { first: 1.0, second: b, flipped: false })
    });
    table.each("chamfer angle", "?", &BAD, |f, angle| {
        bevel(f, &[0], BevelSize::Angle { first: 1.0, angle, flipped: true })
    });
    for list in [vec![], vec![(0.0, NAN)], vec![(NAN, 1.0)], vec![(0.0, -1.0)], vec![(2.0, 1.0)], vec![(0.5, 1.0); 2]] {
        table.add(format!("fillet along {list:?}"), "?", move |f| round(f, &[0], Radius::Along(list.clone()), false));
    }
    table.add("fillet, no rounding", "?", |f| {
        let body = fillet(&mut f.shapes, &f.block, &f.parts, &[], false);
        either(f, body, |body: &Body| vec![body])
    });
    table.add("chamfer, no bevel", "?", |f| {
        let body = chamfer(&mut f.shapes, &f.block, &f.parts, &[]);
        either(f, body, |body: &Body| vec![body])
    });
    for edges in [vec![], vec![0, 0], vec![12], vec![u32::MAX]] {
        let e = edges.clone();
        let word = if edges.iter().any(|edge| *edge >= 12) { "edge" } else { "?" };
        table.add(format!("fillet edges {edges:?}"), word, move |f| round(f, &e, Radius::Constant(1.0), false));
        let e = edges.clone();
        table.add(format!("chamfer edges {edges:?}"), word, move |f| bevel(f, &e, BevelSize::Equal(1.0)));
        let e = edges.clone();
        table.add(format!("tangent_chain {edges:?}"), word, move |f| tangent_chain(&f.shapes, &f.parts, &e).map(drop));
        let e = edges.clone();
        table.add(format!("chosen {edges:?}"), word, move |f| {
            let roundings = [Rounding { edges: e.clone(), radius: Radius::Constant(1.0), smooth: false }];
            chosen(&f.shapes, &f.parts, &roundings).map(drop)
        });
        table.add(format!("fillet_and_rules {edges:?}"), word, move |f| {
            let roundings = [Rounding { edges: edges.clone(), radius: Radius::Constant(1.0), smooth: false }];
            let (body, _) = fillet_and_rules(&mut f.shapes, &f.block, &f.parts, &roundings, false);
            either(f, body, |body: &Body| vec![body])
        });
    }
    table.each("tangent_run", "edge", &[12.0, 4e9], |f, edge| tangent_run(&f.shapes, &f.parts, edge as u32).map(drop));
    table.add("fillet of a sheet", "?", |f| {
        let roundings = [Rounding { edges: vec![0], radius: Radius::Constant(1.0), smooth: false }];
        let body = fillet(&mut f.shapes, &f.sheet, &f.sheet_parts, &roundings, false);
        either(f, body, |body: &Body| vec![body])
    });
    table.add("fillet of another table", "?", |f| {
        let roundings = [Rounding { edges: vec![0], radius: Radius::Constant(1.0), smooth: false }];
        let body = fillet(&mut f.shapes, &f.other, &f.other_parts, &roundings, false);
        either(f, body, |body: &Body| vec![body])
    });
    table.add("chamfer with the faces of another body", "?", |f| {
        let bevels = [Bevel { edges: vec![0], size: BevelSize::Equal(1.0) }];
        let body = chamfer(&mut f.shapes, &f.bar, &f.parts, &bevels);
        either(f, body, |body: &Body| vec![body])
    });
    table.run();
}
