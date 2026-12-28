// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A sailing dinghy: the sail is one surface cut into cloths and battens, the second half of the hull is the first one
//! mirrored and turned round.

use super::{curve, directions, rim, sheet};
use crate::draw::{arrow, at, block, polygon, raise, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3, moved,
    surface::{SplineSurface, Surface},
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "dinghy",
    name: "Sailing dinghy with a sail sewn from cloths",
    about: "A small boat with a mainsail that is made as sails are sewn: from cloths, with thin wooden battens in the \
            seams. The sail is designed as one smooth surface. The operation cuts out each cloth and batten, so that \
            their edges fit exactly. The near half of the hull is the far half mirrored, then turned round in one \
            direction, so that its front looks outwards again.",
    look_at: "Open the gap to see that the pieces are one surface taken apart. The arrows on the hull show the two \
              directions of each half and, in yellow, the front of each half.",
    variants: &["cut to a range, split", "swap or reverse the directions"],
    settings: &[
        Setting::count("cloths", "Cloths from foot to head", 5, 3, 7),
        Setting::factor("seam", "Upright seam, share from the mast", 0.45, 0.25, 0.75),
        Setting::length("camber", "Fullness of the sail", 24.0, 8.0, 34.0),
        Setting::length("gap", "Gap between the pieces of sail", 2.0, 0.0, 9.0),
    ],
    build,
};

/// The mast stands here, along x; the boom is at this height.
const MAST: f64 = 30.0;
const BOOM: f64 = 66.0;
/// Half the width of a batten, in the direction up the sail, as a share of the sail.
const BATTEN: f64 = 0.008;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let cloths = values.count("cloths")?;
    let (seam, camber, gap) = (values.number("seam")?, values.number("camber")?, values.number("gap")?);

    stage.step("One sail", "A surface of 250 mm height, straight along the mast, rounded at the free edge, and full.");
    let sail = sail_surface(camber);
    let rim = rim(&sail);
    let rim = wires(&mut stage.shapes, &rim, 1.5)?;
    stage.tool("Outline of the sail as one surface", rim)?;

    stage.step(
        "Cut into cloths",
        "Split at equal steps from foot to head. A narrow range at each seam is cut out as a batten, the rest of each \
         cloth is split again along the upright seam.",
    );
    let mut rest = sail.clone();
    let mut pieces = 0.0;
    let mut forward = Vec::new();
    let mut aft = Vec::new();
    let mut battens = Vec::new();
    for number in 0..cloths {
        let top = f64::from(number + 1) / f64::from(cloths);
        let cloth = if number + 1 < cloths {
            let (cloth, above) = rest.split_v(top);
            rest = above;
            cloth
        } else {
            rest.clone()
        };
        let (mut low, mut high) = cloth.domain_v();
        if number + 1 < cloths {
            high -= BATTEN;
            let batten = sail.piece((0.0, 1.0), (top - BATTEN, top + BATTEN));
            pieces += area(&batten);
            let body = sheet(&mut stage.shapes, batten)?;
            battens.push(lifted(&mut stage.shapes, &body, (f64::from(number) + 0.5) * gap, 0.0)?);
        }
        if number > 0 {
            low += BATTEN;
        }
        let (front, back) = cloth.piece((0.0, 1.0), (low, high)).split_u(seam);
        pieces += area(&front) + area(&back);
        let up = f64::from(number) * gap;
        let front = sheet(&mut stage.shapes, front)?;
        forward.push(lifted(&mut stage.shapes, &front, up, 0.0)?);
        let back = sheet(&mut stage.shapes, back)?;
        let back = lifted(&mut stage.shapes, &back, up, -gap)?;
        aft.push((number, back));
    }
    stage.proof("Area of all cloths and battens", pieces, "mm²", area(&sail));
    stage.show("Cloths at the mast", Look::White, together(&forward)?)?;
    for (number, back) in aft {
        let look = if number % 2 == 0 { Look::Red } else { Look::White };
        stage.show(format!("Cloth {} at the free edge", number + 1), look, back)?;
    }
    stage.show("Battens", Look::Wood, together(&battens)?)?;

    stage.step(
        "Two halves of the hull",
        "The far half is drawn. The near one is its mirror image, whose front looks into the boat, so it is turned \
         round lengthwise.",
    );
    let port = hull_half();
    let mirror = Matrix { y: -Vec3::Y, ..Matrix::IDENTITY };
    let mirrored = port.moved(&mirror);
    let starboard = mirrored.reversed_u();
    for (name, half) in [("Hull, far half", &port), ("Hull, near half", &starboard)] {
        let skin = sheet(&mut stage.shapes, half.clone())?;
        stage.show(name, Look::Blue, skin)?;
    }
    let middle = starboard.point(0.5, 0.6);
    let outward = starboard.normal(0.5, 0.6).ok_or_else(|| Error::broken("the hull has no front here"))?;
    stage.note("Outward part of the front of the turned half", -outward.y, "");
    let inward = mirrored.normal(0.5, 0.6).ok_or_else(|| Error::broken("the hull has no front here"))?;
    stage.proof("Front before and after turning, together", (inward + outward).length(), "", 0.0);
    for (name, half) in [("far", &port), ("near", &starboard)] {
        let (u, v) = if name == "far" { (0.2, 0.98) } else { (0.45, 0.65) };
        directions(stage, &format!("{name} half"), half, (u, v), 40.0)?;
    }
    let lost = arrow(&mut stage.shapes, middle, middle + inward * 30.0, 2.0)?;
    stage.tool("Front of the mirror image before it is turned", lost)?;

    stage.step("Transom, rails and seat", "A flat stern between the two halves, a wooden rail on each, and a seat.");
    // The stern of the half is flat: its outline and the mirrored one close a flat board
    let stern = port.line_at_u(1.0);
    let side = |i: u32| stern.point(f64::from(i) / 12.0);
    let outline = (0..=12).map(side).chain((1..=12).rev().map(|i| mirror.point(side(i))));
    let outline: Vec<Vec3> = outline.map(|p| at(p.y, p.z)).collect();
    let back = Frame { origin: Vec3::new(-129.5, 0.0, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let transom = raise(&mut stage.shapes, &back, &[polygon(&outline)?], 3.0)?;
    stage.show("Transom", Look::Wood, transom)?;
    for (name, half) in [("Rail, far side", &port), ("Rail, near side", &starboard)] {
        let top = curve(half.line_at_v(1.0));
        let rail = wires(&mut stage.shapes, std::iter::once(&top), 4.5)?;
        stage.show(name, Look::Wood, rail)?;
    }
    let seat = block(&mut stage.shapes, Vec3::new(-55.0, -42.0, 25.0), Vec3::new(-38.0, 42.0, 29.0))?;
    stage.show("Seat", Look::Wood, seat)?;

    stage.step("Mast and boom", "The mast is stepped in the bow third, the boom holds the foot of the sail.");
    let height = 325.0 + f64::from(cloths - 1) * gap;
    let mast = rod(&mut stage.shapes, Vec3::new(MAST, 0.0, -2.0), Vec3::new(MAST, 0.0, height), 3.0)?;
    stage.show("Mast", Look::Aluminium, mast)?;
    let end = Vec3::new(-122.0 - gap, 0.0, BOOM - 4.0);
    let boom = rod(&mut stage.shapes, Vec3::new(MAST - 3.2, 0.0, BOOM - 4.0), end, 2.6)?;
    stage.show("Boom", Look::Aluminium, boom)
}

fn lifted(shapes: &mut Shapes, body: &Body, up: f64, along: f64) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: Vec3::new(along, 0.0, up), ..Matrix::IDENTITY })
}

fn area(surface: &SplineSurface) -> f64 {
    Surface::Spline(Arc::new(surface.clone())).area(surface.domain_u(), surface.domain_v())
}

/// u runs from the mast to the free edge, v from the boom to the head. Four points each way.
fn sail_surface(camber: f64) -> SplineSurface {
    // For each row of points: its height, where the free edge lies, and its share of the fullness
    let rows = [(BOOM, -116.0, 0.0), (150.0, -112.0, 1.0), (236.0, -74.0, 0.8), (318.0, 6.0, 0.2)];
    let luff = MAST - 3.8;
    let mut points = Vec::new();
    for column in 0..4 {
        for &(height, leech, full) in &rows {
            let x = luff + (leech - luff) * f64::from(column) / 3.0;
            let out = [0.0, 1.0, 0.75, 0.0][column as usize];
            points.push(Vec3::new(x, full * camber * out, height));
        }
    }
    cubic(4, 4, points)
}

/// The far half: u runs from the bow to the stern, v from the keel to the rail.
fn hull_half() -> SplineSurface {
    let sections = [
        [(130.0, 0.0, 14.0), (138.0, 0.0, 23.0), (143.0, 0.0, 33.0), (147.0, 0.0, 45.0)],
        [(96.0, 0.0, 1.0), (99.0, 18.0, 5.0), (101.0, 27.0, 25.0), (103.0, 29.0, 41.0)],
        [(20.0, 0.0, -7.0), (20.0, 36.0, -5.0), (20.0, 56.0, 12.0), (20.0, 50.0, 36.0)],
        [(-62.0, 0.0, -2.0), (-62.0, 36.0, 0.0), (-62.0, 53.0, 16.0), (-62.0, 48.0, 36.0)],
        [(-128.0, 0.0, 10.0), (-128.0, 26.0, 12.0), (-128.0, 40.0, 22.0), (-128.0, 38.0, 39.0)],
    ];
    let points = sections.iter().flatten().map(|&(x, y, z)| Vec3::new(x, y, z)).collect();
    cubic(5, 4, points)
}

/// A surface of degree 3 whose knots are spread evenly.
fn cubic(count_u: usize, count_v: usize, points: Vec<Vec3>) -> SplineSurface {
    let knots = |count: usize| {
        let inner = (1..count - 3).map(move |i| i as f64 / (count - 3) as f64);
        [0.0; 4].into_iter().chain(inner).chain([1.0; 4]).collect()
    };
    SplineSurface {
        degree_u: 3,
        degree_v: 3,
        knots_u: knots(count_u),
        knots_v: knots(count_v),
        points,
        weights: Vec::new(),
    }
}
