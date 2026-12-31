// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The outline of a gasket from a file that holds splines only: its lines, circles and ellipses are found again.

use crate::draw::{arc, at, border, dots, level, line, raise, round_hole, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    convert::{self, recognise},
    curve::{Curve, Segment, Spline},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "gasket_file",
    name: "Gasket from a spline file",
    about: "A cutting machine needs lines and circles, but the file of this gasket holds splines only. Each curve is \
            compared with a line, a circle and an ellipse. The answer comes with a proven distance, and a curve that is \
            none of them stays a spline.",
    look_at: "The wire above the gasket shows what was found: blue lines, green circles with a dot at the centre, red \
              ellipses. Black is the hand-drawn belly at the front: allow a larger distance, and it counts as one \
              of them, too.",
    variants: &["a NURBS curve that is a line, circle or ellipse"],
    settings: &[
        Setting::factor("within", "Distance allowed in mm", 0.05, 0.05, 1.0),
        Setting::length("belly", "Height of the drawn belly", 9.0, 5.0, 12.0),
        Setting::length("wide", "Half the width of the oval ports", 15.0, 11.0, 17.0),
    ],
    build,
};

/// Half the length and half the depth of the gasket, radius of its corners, thickness, and how high the wires float.
const LONG: f64 = 70.0;
const DEEP: f64 = 34.0;
const CORNER: f64 = 12.0;
const THICK: f64 = 2.0;
const ABOVE: f64 = 16.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (within, belly, wide) = (values.number("within")?, values.number("belly")?, values.number("wide")?);

    stage.step("Gasket", "Lines and arcs around, oval ports, a round one between them and holes for screws.");
    let (x, y) = (LONG - CORNER, DEEP - CORNER);
    let corner = |sx: f64, sy: f64, from: f64| arc(at(sx * x, sy * y), CORNER, from, from + FRAC_PI_2);
    // Drawn by hand through five places: nearly an arc
    let places = [(-32.0, 0.0), (-17.0, 0.84), (0.0, 1.0), (17.0, 0.68), (32.0, 0.0)];
    let places = places.map(|(x, share)| at(x, -DEEP - belly * share));
    let drawn = Spline::through(&places, None, None).map_err(Error::argument)?;
    let (start, end) = drawn.domain();
    let drawn = Segment { curve: Curve::Spline(Arc::new(drawn)), start, end };
    let outline = border([
        line(at(-x, -DEEP), places[0])?,
        drawn,
        line(places[4], at(x, -DEEP))?,
        corner(1.0, -1.0, -FRAC_PI_2),
        line(at(LONG, -y), at(LONG, y))?,
        corner(1.0, 1.0, 0.0),
        line(at(x, DEEP), at(-x, DEEP))?,
        corner(-1.0, 1.0, FRAC_PI_2),
        line(at(-LONG, y), at(-LONG, -y))?,
        corner(-1.0, -1.0, PI),
    ]);
    let oval = |x: f64| {
        let frame = Frame { origin: at(x, 2.0), ..Frame::WORLD };
        // The longer radius runs along y
        let frame = Frame { x: Vec3::Y, y: -Vec3::X, ..frame };
        border([Segment { curve: Curve::Ellipse { frame, major: 21.0, minor: wide }, start: TAU, end: 0.0 }])
    };
    let mut borders = vec![outline, oval(-34.0), oval(34.0), round_hole(at(0.0, 2.0), 13.0)];
    borders.extend([(x, y), (-x, y), (x, -y), (-x, -y)].map(|(x, y)| round_hole(at(x, y), 4.5)));
    borders.extend([round_hole(at(0.0, 26.0), 4.5), round_hole(at(0.0, -24.0), 4.5)]);
    let gasket = raise(&mut stage.shapes, &level(0.0), &borders, THICK)?;
    stage.show("Gasket", Look::Aluminium, gasket.clone())?;

    stage.step("Curves of the file", "All edges as splines, the way the file has them.");
    let file = convert::splines(&convert::exact(&stage.shapes, &gasket)?)?;
    let top = |edge: &&echoes_kernel::file::exact::Edge| {
        let own = &edge.curve;
        [0.0, 0.3, 1.0].iter().all(|t| (own.curve.point(own.start + (own.end - own.start) * t).z - THICK).abs() < 1e-9)
    };
    let curves: Vec<Segment> = file.edges.iter().filter(top).map(|edge| edge.curve.clone()).collect();

    stage.step("Recognised", "Each curve gets the simplest name that fits within the distance.");
    let mut found = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    let (mut centres, mut farthest, mut screws, mut ports) = (Vec::new(), 0.0f64, 0, 0);
    let up = Vec3::Z * ABOVE;
    for curve in &curves {
        let known = recognise::curve(curve, within)?;
        farthest = known.as_ref().map_or(farthest, |known| farthest.max(known.gap));
        let shape = known.map_or_else(|| curve.clone(), |known| known.shape);
        let kind = match &shape.curve {
            Curve::Line { .. } => 0,
            Curve::Circle { frame, radius } => {
                screws += usize::from((radius - 4.5).abs() < 1e-6);
                centres.push(frame.origin + up);
                1
            }
            Curve::Ellipse { frame, major, .. } => {
                ports += usize::from((major - 21.0).abs() < 1e-6);
                centres.push(frame.origin + up);
                2
            }
            Curve::Spline(_) => 3,
        };
        let raised = echoes_kernel::Matrix { origin: up, ..echoes_kernel::Matrix::IDENTITY };
        found[kind].push(shape.moved(&raised).ok_or_else(|| Error::broken("a curve that cannot be moved"))?);
    }
    let names =
        [("Lines", Look::Blue), ("Circles", Look::Green), ("Ellipses", Look::Red), ("Still a spline", Look::Black)];
    for ((name, look), curves) in names.into_iter().zip(&found) {
        if !curves.is_empty() {
            let wire = wires(&mut stage.shapes, curves, 1.6)?;
            stage.show(name, look, wire)?;
        }
    }
    // Centres of the belly may lie far away: only those above the gasket are shown
    centres.retain(|p| p.x.abs() < LONG && p.y.abs() < DEEP);
    let points = dots(&mut stage.shapes, &centres, 3.0)?;
    stage.show("Centres", Look::Mark, points)?;

    stage.proof("Lines", found[0].len() as f64, "", 5.0);
    stage.proof("Oval ports, 42 mm long", ports as f64, "", 2.0);
    stage.proof("Screw holes of 9 mm", screws as f64, "", 6.0);
    stage.note("Circles and arcs", found[1].len() as f64, "");
    stage.note("Curves that stay splines", found[3].len() as f64, "");
    stage.note("Farthest from its spline", farthest, "mm");
    Ok(())
}
