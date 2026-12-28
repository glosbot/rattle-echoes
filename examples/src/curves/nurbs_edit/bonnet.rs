// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A car bonnet drawn as one NURBS surface, then given more control points without moving it.

use super::{net, sheet};
use crate::draw::{arrow, at, block, border, line, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::{Curve, Segment},
    surface::SplineSurface,
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "bonnet",
    name: "Car bonnet and its control net",
    about: "A bonnet is one smooth surface, shaped by a net of control points. A designer who wants to change a small \
            spot first needs more points there: adding knots or raising the degree gives a finer net and leaves every \
            point of the surface where it was. The nose is cut off where the front panel begins, and the surface \
            falls into the Bezier patches between its knots, shown as panels.",
    look_at: "The orange net floats above the bonnet: each bead is a control point. Add knots and the net gets finer \
              and the panels more, while the shape does not move. Switch on the first net to compare.",
    variants: &[
        "points, derivatives, cut, reversed, with more knots, with a higher degree",
        "into Bezier pieces and back",
    ],
    settings: &[
        Setting::count("knots", "Knots added each way", 1, 0, 3),
        Setting::count("degree", "Degree", 3, 3, 4),
        Setting::factor("nose", "Part cut off at the nose", 0.05, 0.0, 0.2),
    ],
    build,
};

/// The rows of the net, from nose to windscreen: how far back, and how high. The front row hangs down, which rounds the
/// nose.
const ROWS: [[f64; 2]; 5] = [[0.0, -14.0], [16.0, 8.0], [50.0, 17.0], [88.0, 21.0], [122.0, 24.0]];
/// The columns of the net from left to right: where, and how much higher than at the sides.
const COLUMNS: [[f64; 2]; 5] = [[-66.0, 0.0], [-40.0, 11.0], [0.0, 13.0], [40.0, 11.0], [66.0, 0.0]];
/// How high the net floats above the surface.
const LIFT: Vec3 = Vec3::new(0.0, 0.0, 24.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step(
        "The drawn surface",
        "A surface of degree 3 from a net of five points across and five from nose to back.",
    );
    let mut points = Vec::new();
    for [x, crown] in COLUMNS {
        for [y, height] in ROWS {
            points.push(Vec3::new(x, y, height + crown));
        }
    }
    let knots = vec![0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0];
    let (knots_u, knots_v) = (knots.clone(), knots);
    let drawn = SplineSurface { degree_u: 3, degree_v: 3, knots_u, knots_v, points, weights: Vec::new() };
    drawn.check().map_err(Error::refused)?;
    let first = net(&mut stage.shapes, &lifted(&drawn), drawn.count_v(), 3.2, 0.9)?;
    stage.before("First control net", first)?;

    stage.step(
        "More control points",
        "Knots are added halfway between the old ones and the degree is raised. The shape stays.",
    );
    let (knots, degree) = (values.count("knots")?, values.count("degree")? as usize);
    let mut fine = drawn.raised(degree, degree);
    // New knots halfway between old ones.
    for t in [0.25, 0.75, 0.625].into_iter().take(knots as usize) {
        fine = fine.with_knot_u(t, 1).with_knot_v(t, 1);
    }

    stage.step("Cut the nose off", "The front part is cut away for the grille; the parameters keep their meaning.");
    let (u, v) = (fine.domain_u(), fine.domain_v());
    let cut = fine.piece(u, (values.number("nose")?, v.1));

    stage.step("Panels", "The surface falls apart into its Bezier patches, one between each pair of knots.");
    let patches = cut.beziers()?;
    for (i, row) in patches.iter().enumerate() {
        for (j, patch) in row.iter().enumerate() {
            let skin = sheet(&mut stage.shapes, patch.clone(), 0.01)?;
            let look = if (i + j) % 2 == 0 { Look::Red } else { Look::White };
            stage.show(format!("Panel {} {}", i + 1, j + 1), look, skin)?;
        }
    }

    front_end(stage, &cut)?;

    stage.step("Control net", "The net of the finished surface, moved up: beads are points, rods join neighbours.");
    let beads = net(&mut stage.shapes, &lifted(&cut), cut.count_v(), 3.2, 0.9)?;
    stage.mark("Control net", beads)?;

    stage.step("Directions", "From the derivatives of the surface: arrows that stand square on it along the middle.");
    let (low, high) = cut.domain_v();
    let mut arrows = Vec::new();
    for number in 0..5 {
        let t = low + (high - low) * f64::from(number) / 4.0;
        let normal = cut.normal(0.5, t).ok_or_else(|| Error::argument("no direction there"))?;
        let foot = cut.point(0.5, t);
        arrows.push(arrow(&mut stage.shapes, foot + normal * 1.0, foot + normal * 17.0, 1.4)?);
    }
    let arrows = together(&arrows)?;
    stage.mark("Directions of the surface", arrows)?;

    stage.note("Control points, first", drawn.points.len() as f64, "");
    stage.note("Control points, now", cut.points.len() as f64, "");
    stage.proof("Farthest move of any point of the surface", moved(&drawn, &cut), "mm", 0.0);
    let turned = cut.reversed_u();
    let opposite = (0..=20).map(|k| {
        let t = low + (high - low) * f64::from(k) / 20.0;
        let (one, other) = (cut.normal(u.0, t), turned.normal(u.1, t));
        one.zip(other).map_or(1.0, |(one, other)| (one + other).length())
    });
    stage.proof("Turned over, the direction is the opposite one (difference)", opposite.fold(0.0, f64::max), "", 0.0);
    Ok(())
}

/// What makes it read as a car: the front panel with grille, lamps and bumper, the wings at the sides and two wheels.
fn front_end(stage: &mut Stage, bonnet: &SplineSurface) -> Result<()> {
    let nose = bonnet.line_at_v(bonnet.domain_v().0);
    let (left, right) = nose.domain();
    let (first, last) = (nose.point(left), nose.point(right));
    let (front, top) = (first.y, first.z - 3.0);
    stage.step("Front end", "A front panel that follows the nose curve, grille, lamps, bumper, wings and two wheels.");
    // The nose curve, a little lower, closes the outline of the panel at the top.
    let mut upright = nose.clone();
    upright.points = nose.points.iter().map(|p| Vec3::new(p.x, p.z - 1.0, 0.0)).collect();
    let curve = Segment { curve: Curve::Spline(Arc::new(upright)), start: left, end: right };
    let (low_left, low_right) = (at(first.x, -40.0), at(last.x, -40.0));
    let outline = border([
        line(low_left, low_right)?,
        line(low_right, curve.end_point())?,
        Segment { start: right, end: left, ..curve.clone() },
        line(curve.start_point(), low_left)?,
    ]);
    let back = Vec3::new(0.0, front + 11.0, 0.0);
    let place = Frame { origin: back, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let panel = raise(&mut stage.shapes, &place, &[outline], 8.0)?;
    let mut wings = Vec::new();
    // Each wing is closed at the top by the side edge of the bonnet, a little lower, so it fits under it.
    let side = bonnet.line_at_u(bonnet.domain_u().0);
    let (near, far) = side.domain();
    // From a little behind the front panel to the windscreen.
    let behind = side.nearest(Vec3::new(-66.0, front + 14.0, top));
    let mut along = side.piece(behind.max(near), far);
    along.points = along.points.iter().map(|p| Vec3::new(p.y, p.z - 1.0, 0.0)).collect();
    let (start, end) = along.domain();
    let edge_curve = Segment { curve: Curve::Spline(Arc::new(along)), start, end };
    for x in [-66.0, 60.0] {
        let (first, last) = (edge_curve.start_point(), edge_curve.end_point());
        let outline = border([
            line(at(first.x, -13.0), at(last.x, -13.0))?,
            line(at(last.x, -13.0), last)?,
            Segment { start: edge_curve.end, end: edge_curve.start, ..edge_curve.clone() },
            line(first, at(first.x, -13.0))?,
        ]);
        let place = Frame { origin: Vec3::X * x, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
        wings.push(raise(&mut stage.shapes, &place, &[outline], 6.0)?);
    }
    stage.show("Front panel", Look::Red, panel)?;
    stage.show("Wings", Look::Red, together(&wings)?)?;

    let mut slats = Vec::new();
    for number in 0..4 {
        let z = -30.0 + 5.5 * f64::from(number);
        let (low, high) = (Vec3::new(-24.0, front, z), Vec3::new(24.0, front + 2.5, z + 2.5));
        slats.push(block(&mut stage.shapes, low, high)?);
    }
    stage.show("Grille", Look::Black, together(&slats)?)?;
    let bumper = block(&mut stage.shapes, Vec3::new(-60.0, front - 4.0, -44.0), Vec3::new(60.0, front + 2.5, -36.0))?;
    stage.show("Bumper", Look::Aluminium, bumper)?;

    let (mut lamps, mut tyres, mut hubs) = (Vec::new(), Vec::new(), Vec::new());
    for side in [-1.0, 1.0] {
        let lamp = Vec3::new(side * 39.0, front, -19.0);
        lamps.push(rod(&mut stage.shapes, lamp - Vec3::Y * 1.0, lamp + Vec3::Y * 2.5, 8.5)?);
        let wheel = Vec3::new(side * 62.0, 52.0, -38.0);
        let out = Vec3::X * side;
        tyres.push(rod(&mut stage.shapes, wheel - out * 8.0, wheel + out * 10.0, 23.0)?);
        hubs.push(rod(&mut stage.shapes, wheel + out * 10.5, wheel + out * 12.5, 11.0)?);
    }
    stage.show("Lamps", Look::Yellow, together(&lamps)?)?;
    stage.show("Tyres", Look::Black, together(&tyres)?)?;
    stage.show("Hubs", Look::Aluminium, together(&hubs)?)
}

fn lifted(surface: &SplineSurface) -> Vec<Vec3> {
    surface.points.iter().map(|point| *point + LIFT).collect()
}

/// The largest distance between the two surfaces at equal parameters, over a grid on the part that both have.
fn moved(old: &SplineSurface, new: &SplineSurface) -> f64 {
    let ((a, b), (c, d)) = (new.domain_u(), new.domain_v());
    let mut most: f64 = 0.0;
    for i in 0..=30 {
        for j in 0..=30 {
            let (u, v) = (a + (b - a) * f64::from(i) / 30.0, c + (d - c) * f64::from(j) / 30.0);
            most = most.max((old.point(u, v) - new.point(u, v)).length());
        }
    }
    most
}
