// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The letters C, A and D, for Coded Agentic Design, as solid bodies: `cargo run --example letters`.

use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    edge::{Bevel, BevelSize, chamfer},
    sketch::{self, Curve, CurveKind, Drawing},
    solid::{Extrude, extrude},
    topology,
};

/// How high and how thick the letters are, how wide their strokes, and what is taken from the edges in front, in mm.
pub const HEIGHT: f64 = 100.0;
pub const DEPTH: f64 = 30.0;
pub const STROKE: f64 = 27.0;
pub const BEVEL: f64 = 2.0;
/// How far the C is open, in degrees up and down from its middle.
pub const OPEN: f64 = 42.0;

/// One side of an outline: straight on to a point, or along an arc around a centre, counter-clockwise or back.
enum To {
    Line(f64, f64),
    Arc { centre: (f64, f64), end: (f64, f64) },
    Back { centre: (f64, f64), end: (f64, f64) },
}
use To::{Arc, Back, Line};

/// Adds a closed outline to the drawing. The last side has to lead back to where the first one begins.
fn outline(drawing: &mut Drawing, begin: (f64, f64), sides: &[To]) {
    let mut point = |(x, y): (f64, f64)| drawing.point(Vec3::new(x, y, 0.0));
    let first = point(begin);
    let (mut from, mut kinds) = (first, Vec::new());
    for side in sides {
        let end = match side {
            Line(x, y) => (*x, *y),
            Arc { end, .. } | Back { end, .. } => *end,
        };
        let to = if end == begin { first } else { point(end) };
        kinds.push(match side {
            Line(..) => CurveKind::Line { start: from, end: to },
            Arc { centre, .. } => CurveKind::Arc { centre: point(*centre), start: from, end: to },
            Back { centre, .. } => CurveKind::Arc { centre: point(*centre), start: to, end: from },
        });
        from = to;
    }
    drawing.curves.extend(kinds.into_iter().map(|kind| Curve { kind, construction: false, reference: false }));
}

/// A ring that is open towards the right.
fn c(drawing: &mut Drawing) {
    let (sin, cos) = OPEN.to_radians().sin_cos();
    let at = |radius: f64, side: f64| (radius * cos, radius * sin * side);
    let (wide, narrow) = (HEIGHT / 2.0, HEIGHT / 2.0 - STROKE + 4.0);
    let sides = [
        Arc { centre: (0.0, 0.0), end: at(wide, -1.0) },
        Line(at(narrow, -1.0).0, at(narrow, -1.0).1),
        Back { centre: (0.0, 0.0), end: at(narrow, 1.0) },
        Line(at(wide, 1.0).0, at(wide, 1.0).1),
    ];
    outline(drawing, at(wide, 1.0), &sides);
}

/// Two legs with a flat top and a bar between them.
fn a(drawing: &mut Drawing) {
    let half = HEIGHT / 2.0;
    let (foot, top) = (48.0, 17.0);
    // How far a leg leans for each millimetre up.
    let lean = (foot - top) / HEIGHT;
    let inside = |y: f64| foot - STROKE - 1.0 - lean * (y + half);
    let (bar, hole) = ((-half + 17.0, -half + 37.0), 24.0);
    let sides = [
        Line(-inside(-half), -half),
        Line(-inside(bar.0), bar.0),
        Line(inside(bar.0), bar.0),
        Line(inside(-half), -half),
        Line(foot, -half),
        Line(top, half),
        Line(-top, half),
        Line(-foot, -half),
    ];
    outline(drawing, (-foot, -half), &sides);
    let (wide, narrow) = (inside(bar.1), inside(hole).max(2.0));
    let eye = [Line(wide, bar.1), Line(narrow, hole), Line(-narrow, hole), Line(-wide, bar.1)];
    outline(drawing, (-wide, bar.1), &eye);
}

/// A straight back and a half circle, one inside of the other.
fn d(drawing: &mut Drawing) {
    let half = HEIGHT / 2.0;
    for (left, radius) in [(-44.0, half), (-44.0 + STROKE, half - STROKE + 4.0)] {
        let sides = [
            Line(-6.0, -radius),
            Arc { centre: (-6.0, 0.0), end: (-6.0, radius) },
            Line(left, radius),
            Line(left, -radius),
        ];
        outline(drawing, (left, -radius), &sides);
    }
}

/// The three letters side by side. They stand on the plane z = -50 and look towards -y.
pub fn letters(shapes: &mut Shapes) -> Result<[Body; 3]> {
    let mut made = Vec::new();
    for (letter, x) in [(c as fn(&mut Drawing), -101.0), (a, -10.0), (d, 92.0)] {
        let mut drawing = Drawing::default();
        letter(&mut drawing);
        let areas = sketch::areas(&drawing)?;
        let area = areas.iter().max_by(|a, b| a.size.total_cmp(&b.size)).ok_or(Error::broken("an empty letter"))?;
        let place = Frame { origin: Vec3::X * x, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let plan = Extrude { place, borders: &area.borders, start: 0.0, end: DEPTH, taper: [0.0; 2], solid: true };
        let body = extrude(shapes, &plan)?;

        let faces = topology(shapes, &body)?;
        let front = |p: Vec3| (p.y + DEPTH).abs() < 1e-6;
        let rim = (0..).zip(&faces.edges).filter(|(_, e)| front(e.curve.start_point()) && front(e.curve.end_point()));
        let edges = rim.map(|(number, _)| number).collect();
        made.push(chamfer(shapes, &body, &faces, &[Bevel { edges, size: BevelSize::Equal(BEVEL) }])?);
    }
    <[Body; 3]>::try_from(made).map_err(|_| Error::broken("these are not three letters"))
}

fn main() -> Result<()> {
    let mut shapes = Shapes::default();
    for (name, letter) in ["C", "A", "D"].iter().zip(letters(&mut shapes)?) {
        println!("{name}: {:.3} mm³", echoes_kernel::measure(&shapes, &letter)?.volume);
    }
    Ok(())
}
