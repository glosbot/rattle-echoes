// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::help::*;
use body::{Body, Shapes, topology};
use feature::surface::{Cutter, Keep, Untrim, trim, unstitch, untrim};
use feature::{End, Knife, cone, sphere, split};
use geom::{Frame, SplineSurface, Surface};
use num::{Fault, Result, Vec3};
use std::f64::consts::{PI, TAU};

fn back(shapes: &mut Shapes, sheet: &Body, face: u32, what: &Untrim) -> Result<Body> {
    let parts = topology(shapes, sheet)?;
    untrim(shapes, sheet, &parts, face, what)
}

#[test]
fn holes_go() {
    let mut shapes = Shapes::default();
    let holes = [circle([2.0, 2.0], 1.0), circle([6.0, 3.0], 1.0)];
    let sheet = flat(&mut shapes, Frame::WORLD, &rectangle([0.0, 0.0], [8.0, 5.0]), &holes);
    let all = back(&mut shapes, &sheet, 0, &Untrim::Holes).expect("both");
    area(&shapes, &all, 40.0);
    let one = back(&mut shapes, &sheet, 0, &Untrim::HolesAt(&[at(6.0, 3.0, 0.0)])).expect("one");
    area(&shapes, &one, 40.0 - PI);
    near(size(&shapes, &one).0.centre.x, (160.0 - 2.0 * PI) / (40.0 - PI), 1e-7);
    refused(back(&mut shapes, &sheet, 0, &Untrim::HolesAt(&[at(0.0, 3.0, 0.0)])), "not that of a hole");
    refused(back(&mut shapes, &sheet, 0, &Untrim::HolesAt(&[at(f64::NAN, 3.0, 0.0)])), "not a number");
    refused(back(&mut shapes, &all, 0, &Untrim::Holes), "no such border");
    refused(back(&mut shapes, &sheet, 7, &Untrim::Holes), "no face 7");
}

#[test]
fn all_borders_go() {
    let mut shapes = Shapes::default();
    let disc = flat(&mut shapes, Frame::WORLD, &circle([1.0, 2.0], 3.0), &[]);
    let square = back(&mut shapes, &disc, 0, &Untrim::All { beyond: 0.0 }).expect("a square");
    area(&shapes, &square, 36.0);
    let more = back(&mut shapes, &disc, 0, &Untrim::All { beyond: 0.5 }).expect("a larger one");
    area(&shapes, &more, 49.0);
    refused(back(&mut shapes, &disc, 0, &Untrim::All { beyond: -1.0 }), "0 or more");
    // A cone does not go on behind its tip: along the axis 1 is left above, and 2 are asked for
    let end = |radius: f64, z: f64| End { centre: at(0.0, 0.0, z), radius };
    let solid = cone(&mut shapes, end(3.0, 0.0), end(0.5, 5.0)).expect("a cone");
    let parts = topology(&shapes, &solid).expect("faces");
    let side = (0..3).find(|i| !matches!(shapes.surfaces[parts.faces[*i].surface as usize], Surface::Plane { .. }));
    let wall = unstitch(&mut shapes, &solid, &parts, &[side.expect("a wall") as u32]).expect("the wall").remove(0);
    let whole = back(&mut shapes, &wall, 0, &Untrim::All { beyond: 1.25f64.sqrt() * 2.0 }).expect("up to the tip");
    // Below it ends 2 deeper at the radius 4, above in the tip at the height 6: the wall has the slope 1 : 2
    area(&shapes, &whole, PI * 4.0 * 4.0 * 5.0f64.sqrt());
    // A solid, and a face with a neighbour
    refused(untrim(&mut shapes, &solid, &parts, 0, &Untrim::All { beyond: 0.0 }), "solid");
    let walls = raised(&mut shapes, Frame::WORLD, rectangle([0.0, 0.0], [8.0, 5.0]), 4.0, false);
    refused(back(&mut shapes, &walls, 0, &Untrim::All { beyond: 0.0 }), "another face");
}

#[test]
fn balls_and_splines_come_back_whole() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, Vec3::ZERO, 5.0).expect("a ball");
    let parts = topology(&shapes, &ball).expect("a ball");
    let skin = unstitch(&mut shapes, &ball, &parts, &[]).expect("its skin").remove(0);
    let place = level(3.0);
    let cap = trim(&mut shapes, &skin, &[Cutter::Plane(&place)], &Keep::Front).expect("a cap");
    let whole = back(&mut shapes, &cap, 0, &Untrim::All { beyond: 0.0 }).expect("a ball");
    area(&shapes, &whole, 100.0 * PI);
    // A saddle z = x y / 4 with a hole: the area without it is a double integral
    let corners = [at(0.0, 0.0, 0.0), at(0.0, 4.0, 0.0), at(4.0, 0.0, 0.0), at(4.0, 4.0, 4.0)];
    let knots = vec![0.0, 0.0, 1.0, 1.0];
    let saddle = SplineSurface {
        degree_u: 1,
        degree_v: 1,
        knots_u: knots.clone(),
        knots_v: knots,
        points: corners.to_vec(),
        weights: Vec::new(),
    };
    let piece = body::faces::Piece::whole(saddle).expect("a piece");
    let sheet = feature::surface::stitch_pieces(&mut shapes, &[piece], 1e-6, false).expect("a sheet").bodies.remove(0);
    let full = size(&shapes, &sheet).0.area;
    let drill = raised(&mut shapes, level(-5.0), circle([2.0, 2.0], 1.0), 20.0, true);
    let holed = trim(&mut shapes, &sheet, &[Cutter::Body(&drill)], &Keep::Outside).expect("a hole");
    // Over the hole: the middle of sqrt(1 + (x² + y²) / 16) in rings around (2, 2)
    let (rings, turns) = (200, 400);
    let lost: f64 = (0..rings * turns)
        .map(|i| {
            let (r, t) =
                ((f64::from(i % rings) + 0.5) / f64::from(rings), TAU * f64::from(i / rings) / f64::from(turns));
            let (x, y) = (2.0 + r * t.cos(), 2.0 + r * t.sin());
            (1.0 + (x * x + y * y) / 16.0).sqrt() * r
        })
        .sum::<f64>()
        * TAU
        / f64::from(rings * turns);
    near(size(&shapes, &holed).0.area, full - lost, 2e-5);
    for what in [Untrim::Holes, Untrim::All { beyond: 0.0 }] {
        let again = back(&mut shapes, &holed, 0, &what).expect("without the hole");
        near(size(&shapes, &again).0.area, full, 1e-6);
    }
    let error = back(&mut shapes, &holed, 0, &Untrim::All { beyond: 1.0 }).expect_err("beyond its end");
    assert_eq!(error.fault, Fault::Missing);
}

#[test]
fn sheets_are_split() {
    let mut shapes = Shapes::default();
    let tube = raised(&mut shapes, Frame::WORLD, circle([0.0, 0.0], 5.0), 8.0, false);
    // Across: the lower part lies on the back of the plane and comes first
    let place = level(3.0);
    let parts = split(&mut shapes, &tube, Knife::Plane(&place)).expect("two tubes");
    assert_eq!(parts.len(), 2);
    area(&shapes, &parts[0], TAU * 15.0);
    area(&shapes, &parts[1], TAU * 25.0);
    // Lengthwise and by another sheet
    let place = plane(Vec3::ZERO, Vec3::X);
    let halves = split(&mut shapes, &tube, Knife::Plane(&place)).expect("two halves");
    assert_eq!(halves.len(), 2);
    halves.iter().for_each(|half| area(&shapes, half, PI * 40.0));
    let wall = raised(&mut shapes, level(-1.0), lines(&[[-9.0, 0.0], [9.0, 0.0]], false), 10.0, false);
    let halves = split(&mut shapes, &tube, Knife::Body { body: &wall, extend: false }).expect("two halves");
    assert_eq!(halves.len(), 2);
    halves.iter().for_each(|half| area(&shapes, half, PI * 40.0));
    // One that ends inside divides nothing
    let short = raised(&mut shapes, level(-1.0), lines(&[[0.0, 0.0], [9.0, 0.0]], false), 5.0, false);
    refused(split(&mut shapes, &tube, Knife::Body { body: &short, extend: false }), "ends inside");
}
