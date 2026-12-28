// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A guitar body traced from an old one: many measured points, and the smooth curve laid near them.

use super::whole;
use crate::draw::{block, dots, raise, rod, round_hole, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Error, Frame, Matrix, Result, Vec3, curve::Spline, examine};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "guitar",
    name: "Guitar body from traced points",
    about: "The outline of an old guitar is traced as many single points, each a little off. A smooth curve is laid \
            near them that misses none by more than the tolerance, and the new body is cut along it. A small tolerance \
            follows every slip of the hand, a larger one gives fewer control points and a calm edge.",
    look_at: "The drawing on the left shows what goes in and what comes out: the shaky traced points as orange beads, \
              the smooth blue curve among them and its few control points in black. The guitar on the right is cut \
              along that curve. Open the tolerance and the curve gets calmer.",
    variants: &["curve near many points, within a tolerance"],
    settings: &[
        Setting::length("tolerance", "Tolerance", 3.0, 2.0, 6.0),
        Setting::count("points", "Traced points", 44, 32, 60),
        Setting::length("scatter", "Scatter of the points", 2.5, 0.0, 3.5),
    ],
    build,
};

/// Half the outline from the bottom to the neck: half the width and the height.
const HALF: [[f64; 2]; 12] = [
    [34.0, 3.0],
    [55.0, 18.0],
    [64.0, 42.0],
    [59.0, 67.0],
    [44.0, 88.0],
    [39.0, 106.0],
    [46.0, 126.0],
    [50.0, 144.0],
    [46.0, 162.0],
    [34.0, 176.0],
    [18.0, 184.0],
    [11.0, 185.0],
];
/// Depth of the body and the sound hole.
const DEPTH: f64 = 22.0;
/// Where the drawing of the points stands, beside the guitar.
const ASIDE: Vec3 = Vec3::new(-158.0, -10.0, 40.0);
const HOLE: (f64, f64) = (118.0, 16.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (tolerance, count) = (values.number("tolerance")?, values.count("points")?);
    let scatter = values.number("scatter")?;
    // The outline is drawn in x and y; `upright` stands it up with the front towards the viewer.
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let stand = |p: Vec3, out: f64| Vec3::new(p.x, -out, p.y);

    let mut corners = vec![Vec3::new(0.0, 0.0, 0.0)];
    corners.extend(HALF.iter().map(|[x, y]| Vec3::new(*x, *y, 0.0)));
    corners.push(Vec3::new(0.0, 185.0, 0.0));
    corners.extend(HALF.iter().rev().map(|[x, y]| Vec3::new(-x, *y, 0.0)));
    let old = Spline::through_closed(&corners).map_err(Error::refused)?;

    stage.step("Traced points", format!("{count} points around the old body, each up to {scatter} mm off."));
    let (first, last) = old.domain();
    let mut points = Vec::new();
    for number in 0..count {
        let t = first + (last - first) * f64::from(number) / f64::from(count);
        let [point, way, _] = old.derivatives(t);
        let out = way.cross(Vec3::Z).unit().ok_or_else(|| Error::argument("the outline stands still"))?;
        // A fixed, irregular slip, the same every time.
        let slip = (f64::from(number) * 12.9898).sin() * 43758.5453;
        points.push(point + out * (scatter * (2.0 * (slip - slip.floor()) - 1.0)));
    }
    // The drawing stands beside the guitar.
    let marks: Vec<Vec3> = points.iter().map(|p| stand(*p, 0.0) + ASIDE).collect();
    let marks = dots(&mut stage.shapes, &marks, 6.5)?;
    stage.mark("Traced points", marks)?;

    stage.step("Curve near the points", format!("A closed curve of degree 3 that misses no point by {tolerance} mm."));
    let fit = Spline::near_points(&points, true, [None, None], tolerance)?;
    let curve = fit.curve;

    let line = whole(curve.moved(&Matrix { origin: ASIDE, ..upright_matrix() }));
    let line = wires(&mut stage.shapes, [&line], 2.6)?;
    stage.show("Curve near the points", Look::Blue, line)?;
    // In front of the wire, so that the beads of the control points are seen whole.
    let poles = &curve.points[..curve.points.len() - 1];
    let poles: Vec<Vec3> = poles.iter().map(|p| stand(*p, 8.0) + ASIDE).collect();
    let mut beads = vec![dots(&mut stage.shapes, &poles, 4.0)?];
    for (from, to) in poles.iter().zip(poles.iter().cycle().skip(1)) {
        // A thin side of the control polygon, ending before the beads.
        let way = (*to - *from).unit().ok_or_else(|| Error::argument("two control points at one place"))?;
        beads.push(rod(&mut stage.shapes, *from + way * 2.5, *to - way * 2.5, 0.35)?);
    }
    let poles = together(&beads)?;
    stage.show("Control points", Look::Black, poles)?;

    stage.step("Body", "The curve closes the outline of the body; the sound hole is left open.");
    let borders =
        [std::iter::once((0, whole(curve.clone()))).collect(), round_hole(Vec3::new(0.0, HOLE.0, 0.0), HOLE.1)];
    let body = raise(&mut stage.shapes, &upright, &borders, DEPTH)?;
    let volume = examine(&stage.shapes, &body)?.1?.volume;
    stage.show("Body", Look::Wood, body)?;

    stage.step("Neck and strings", "What makes it a guitar: neck, head, frets, bridge and six strings.");
    let neck = block(&mut stage.shapes, Vec3::new(-10.0, -DEPTH, 186.0), Vec3::new(10.0, -DEPTH + 9.0, 292.0))?;
    stage.show("Neck", Look::Copper, neck)?;
    let head = block(&mut stage.shapes, Vec3::new(-15.0, -DEPTH + 1.0, 292.5), Vec3::new(15.0, -DEPTH + 8.0, 330.0))?;
    stage.show("Head", Look::Wood, head)?;
    let bridge = block(&mut stage.shapes, Vec3::new(-24.0, -DEPTH - 4.0, 52.0), Vec3::new(24.0, -DEPTH - 0.1, 60.0))?;
    let (mut frets, mut pegs, mut strings) = (Vec::new(), Vec::new(), Vec::new());
    for number in 1..=8 {
        let z = 292.0 - 190.0 * (1.0 - 2.0_f64.powf(-f64::from(number) / 12.0));
        let (low, high) = (Vec3::new(-10.0, -DEPTH - 1.2, z), Vec3::new(10.0, -DEPTH - 0.1, z + 1.4));
        frets.push(block(&mut stage.shapes, low, high)?);
    }
    for side in [-1.0, 1.0] {
        for row in 0..3 {
            let z = 300.0 + 11.0 * f64::from(row);
            let (from, to) = (Vec3::new(side * 15.5, -DEPTH + 4.5, z), Vec3::new(side * 23.0, -DEPTH + 4.5, z));
            pegs.push(rod(&mut stage.shapes, from, to, 2.8)?);
        }
    }
    for number in 0..6 {
        let x = -7.5 + 3.0 * f64::from(number);
        let (from, to) = (Vec3::new(x, -DEPTH - 5.3, 56.0), Vec3::new(x, -DEPTH - 2.6, 292.0));
        strings.push(rod(&mut stage.shapes, from, to, 1.0)?);
    }
    stage.show("Bridge", Look::Black, bridge)?;
    stage.show("Frets", Look::Brass, together(&frets)?)?;
    stage.show("Tuning pegs", Look::Aluminium, together(&pegs)?)?;
    stage.show("Strings", Look::Steel, together(&strings)?)?;

    let through = Spline::through_closed(&points).map_err(Error::refused)?;
    let line = whole(through.moved(&Matrix { origin: ASIDE, ..upright_matrix() }));
    let line = wires(&mut stage.shapes, [&line], 0.8)?;
    stage.before("Curve through every point", line)?;

    stage.note("Control points through every point", through.points.len() as f64, "");
    stage.note("Control points of the near curve", curve.points.len() as f64, "");
    // A second way: search the nearest place of the curve for every traced point.
    let far = points.iter().map(|p| (curve.point(curve.nearest(*p)) - *p).length()).fold(0.0, f64::max);
    stage.proof("Farthest traced point from the curve", fit.distance, "mm", far);
    stage.proof("Volume of the body", volume, "mm³", DEPTH * (area_of(&curve).abs() - PI * HOLE.1 * HOLE.1));
    Ok(())
}

/// Stands the x and y of a drawing upright, with its front towards the viewer.
fn upright_matrix() -> Matrix {
    Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::ZERO }
}

/// The area inside a closed curve in the xy plane: half the integral of x dy - y dx, by Gauss on every piece.
fn area_of(curve: &Spline) -> f64 {
    let offset = 0.6_f64.sqrt() / 2.0;
    let part = |t: f64| {
        let [p, d, _] = curve.derivatives(t);
        (p.x * d.y - p.y * d.x) / 2.0
    };
    // Three places are exact for the degree 5 of this product.
    let piece = |pair: &[f64]| {
        let (middle, h) = ((pair[0] + pair[1]) / 2.0, pair[1] - pair[0]);
        (5.0 * part(middle - h * offset) + 8.0 * part(middle) + 5.0 * part(middle + h * offset)) * h / 18.0
    };
    curve.knots.windows(2).filter(|pair| pair[1] > pair[0]).map(piece).sum()
}
