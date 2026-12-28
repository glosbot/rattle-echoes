// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A turned vase whose profile is split into Bezier pieces: every piece turns into one coloured ring.

use super::{net, sheet};
use crate::draw::wires;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment, Spline},
    moved,
    surface::{SplineSurface, thicken},
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "vase",
    name: "Vase in Bezier pieces",
    about: "The outline of a vase is one smooth spline. It splits into Bezier pieces, each with only four control points, \
            and each piece turned around the axis is a ring of the vase. Joined again, the pieces give back the very \
            curve they came from.",
    look_at: "Every colour is one Bezier piece; the control points of each stand beside the vase. Pull the rings apart \
              with the gap, and turn the opening to see the wall from inside.",
    variants: &["into Bezier pieces and back", "circles, ellipses, extruded and revolved surfaces as NURBS"],
    settings: &[
        Setting::length("gap", "Gap between the rings", 7.0, 0.0, 16.0),
        Setting::angle("open", "Opening cut into the vase", 100.0, 30.0, 180.0),
        Setting::length("belly", "Radius of the belly", 38.0, 30.0, 46.0),
        Setting::length("wall", "Wall", 2.5, 1.5, 4.0),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (belly, gap) = (values.number("belly")?, values.number("gap")?);
    let outline =
        [(21.0, 0.0), (belly - 3.0, 14.0), (belly, 34.0), (25.0, 60.0), (14.0, 80.0), (15.0, 95.0), (23.0, 108.0)];
    let outline: Vec<Vec3> = outline.iter().map(|(r, z)| Vec3::new(*r, 0.0, *z)).collect();
    stage.step("Outline", "A spline through seven points: the radius of the vase at seven heights.");
    let curve = Spline::through(&outline, None, None).map_err(Error::refused)?;

    stage.step("Bezier pieces", "Split at its knots into pieces that have only their own four control points.");
    let pieces = curve.beziers()?;

    // The opening looks towards the viewer.
    let open = values.angle("open")?;
    let from = (-66.0_f64).to_radians() + open / 2.0;
    let to = from + std::f64::consts::TAU - open;
    let looks = [Look::Blue, Look::White, Look::Brass, Look::White, Look::Green];
    for (number, piece) in pieces.iter().enumerate() {
        let lift = Vec3::new(0.0, 0.0, gap * number as f64);
        stage.step(
            format!("Ring {}", number + 1),
            "The piece turns around the upright axis into an exact NURBS surface, which gets its wall inwards.",
        );
        let surface = SplineSurface::revolved(piece, &Frame::WORLD, from, to);
        let skin = sheet(&mut stage.shapes, surface, 0.006)?;
        let ring = thicken(&mut stage.shapes, &skin, -values.number("wall")?, false)?;
        let ring = shifted(stage, &ring, lift)?;
        stage.show(format!("Ring {}", number + 1), looks[number % looks.len()], ring)?;

        // The same piece with its control points, drawn flat beside the vase.
        let aside = lift + Vec3::new(-2.0 * belly - 8.0, 0.0, 0.0);
        let points: Vec<Vec3> = piece.points.iter().map(|point| *point + aside).collect();
        let beads = net(&mut stage.shapes, &points, points.len(), 3.0, 0.7)?;
        stage.mark(format!("Control points of piece {}", number + 1), beads)?;
        let line = wire(&Spline { points, ..piece.clone() });
        let line = wires(&mut stage.shapes, [&line], 2.2)?;
        stage.show(format!("Piece {}", number + 1), looks[number % looks.len()], line)?;
    }

    stage.step("Joined again", "The pieces go back into one spline, which loses every knot that it does not need.");
    let joined = Spline::from_beziers(&pieces)?;
    let aside = Vec3::new(-2.0 * belly - 41.0, 0.0, 0.0);
    let line = wire(&joined.moved(&Matrix { origin: aside, ..Matrix::IDENTITY }));
    let line = wires(&mut stage.shapes, [&line], 2.2)?;
    stage.before("The whole outline", line)?;

    stage.note("Bezier pieces", pieces.len() as f64, "");
    let own: usize = pieces.iter().map(|piece| piece.points.len()).sum();
    stage.note("Control points of all pieces", own as f64, "");
    stage.proof("Control points after joining", joined.points.len() as f64, "", curve.points.len() as f64);
    stage.proof("Farthest move after splitting and joining", curve.most_apart(&joined)?, "mm", 0.0);
    Ok(())
}

fn wire(spline: &Spline) -> Segment {
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline.clone())), start, end }
}

fn shifted(stage: &mut Stage, body: &Body, by: Vec3) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY })
}
