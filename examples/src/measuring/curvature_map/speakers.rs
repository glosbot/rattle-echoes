// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Two small speakers that look alike until stripes are reflected in them: one with plain roundings, one with smooth ones.

use super::{one, painted};
use crate::draw::{at, border, circle, level, line, raise, rectangle, rounded_rectangle, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
    cut,
    inspect::{Level, Smooth, Stripes, Subject},
    moved,
    sketch::Border,
    topology,
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "speakers",
    name: "Two speakers under striped light",
    about: "Lacquer shows every border between two faces. Left the corners are plain round roundings: they go on in one \
            direction, but the bend starts at once. Right they begin to bend slowly. The stripes are what a polished \
            body would mirror of a room with striped walls.",
    look_at: "Follow a stripe from the front around a corner. On the left it gets a sharp corner of its own where the \
              rounding begins, on the right it flows. Yellow lines mark borders at which the bend jumps, green ones those \
              at which it goes on.",
    variants: &["draft angle, bend and smoothness of borders over a whole body"],
    settings: &[
        Setting::length("radius", "Radius of the corners", 12.0, 8.0, 15.0),
        Setting::count("stripes", "Stripes in the room", 36, 16, 48),
        Setting::angle("light", "Turn of the light", 20.0, 0.0, 60.0),
    ],
    build,
};

/// Half the width and depth, and the height of a speaker.
const HALF: (f64, f64) = (30.0, 27.0);
const HIGH: f64 = 96.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let radius = values.number("radius")?;
    let light = values.angle("light")?;
    let stripes = Stripes {
        eye: Vec3::new(0.5, -1.0, 0.35),
        axis: Vec3::new(light.cos(), 0.3, light.sin()),
        count: f64::from(values.count("stripes")?),
    };

    stage.step("Boxes", "Two boxes, 60 x 54 x 96 mm.");
    let outline = rectangle(at(-HALF.0, -HALF.1), at(HALF.0, HALF.1))?;
    let sharp = raise(&mut stage.shapes, &level(0.0), &[outline], HIGH)?;
    stage.before("Box with sharp edges", sharp)?;

    let mut jumps = Vec::new();
    for (name, smooth, x) in [("plain", false, -42.0), ("smooth", true, 42.0)] {
        stage.step(
            format!("Four corners, {name}"),
            if smooth {
                "These curves begin as flat as the walls and bend more and more."
            } else {
                "Pieces of a cylinder: from the first place on they bend with their radius."
            },
        );
        let round = rounded(&mut stage.shapes, radius, smooth)?;
        let body = with_cones(&mut stage.shapes, &round)?;
        let place = Matrix { origin: Vec3::X * x, ..Matrix::IDENTITY };
        let body = moved(&mut stage.shapes, &body, &place)?;
        let faces = topology(&stage.shapes, &body)?;
        let subject = Subject::new(&stage.shapes, &body, &faces)?;
        // Between two limits lies one stripe; every second one is dark.
        let limits: Vec<f64> = (1..values.count("stripes")?).map(f64::from).collect();
        let bands = subject.bands(5.0, &limits, |spot| Ok(Some(stripes.at(spot)?)))?;
        let (mut dark, mut bright) = (Vec::new(), Vec::new());
        for (number, band) in bands.bodies.into_iter().enumerate() {
            if number % 2 == 0 { dark.push(band) } else { bright.push(band) }
        }
        let (mut tangent, mut bends, mut jump) = (Vec::<Segment>::new(), Vec::new(), 0.0f64);
        for seam in subject.seams()? {
            let curve = faces.edges[seam.edge as usize].curve.clone();
            match seam.level(&Smooth::default()) {
                Level::Tangent => tangent.push(curve),
                Level::Bends => bends.push(curve),
                _ => continue,
            }
            jump = jump.max(seam.jump.and_then(|jump| jump.jump()).unwrap_or(0.0));
        }
        jumps.push(jump);
        let pieces = vec![
            (format!("Dark stripes, {name}"), Look::Black, one(dark)),
            (format!("Bright stripes, {name}"), Look::White, one(bright)),
        ];
        painted(stage, pieces, Vec3::ZERO)?;
        for (curves, look, what) in
            [(tangent, Look::Yellow, "the bend jumps"), (bends, Look::Green, "the bend goes on")]
        {
            if !curves.is_empty() {
                let lines = wires(&mut stage.shapes, &curves, 0.9)?;
                stage.show(format!("Borders where {what}, {name}"), look, lines)?;
            }
        }
        stage.before(format!("Speaker, {name}"), body)?;
    }
    let [plain, smooth] = jumps[..] else { return Err(Error::broken("there are two speakers")) };
    stage.proof("Jump of the bend, plain", plain, "1/mm", 1.0 / radius);
    stage.proof("Jump of the bend, smooth", smooth, "1/mm", 0.0);
    Ok(())
}

/// The box with four upright corners that are round, or that begin and end without a bend.
fn rounded(shapes: &mut Shapes, radius: f64, smooth: bool) -> Result<Body> {
    let far = at(HALF.0, HALF.1);
    let outline = if smooth { easy(far, radius)? } else { rounded_rectangle(-far, far, radius)? };
    raise(shapes, &level(0.0), &[outline], HIGH)
}

/// A rectangle whose corners are curves of degree 5. At both ends three of their points lie on the straight side, so that
/// the bend begins with 0 there.
fn easy(far: Vec3, radius: f64) -> Result<Border> {
    let corner = |sign: (f64, f64)| {
        let at = |x: f64, y: f64| at(sign.0 * (far.x - x), sign.1 * (far.y - y));
        let (far, middle, near) = (1.6 * radius, 0.9 * radius, 0.25 * radius);
        let points = vec![at(0.0, far), at(0.0, middle), at(0.0, near), at(near, 0.0), at(middle, 0.0), at(far, 0.0)];
        // Counter-clockwise: from the upright side to the level one only where both signs are the same.
        if sign.0 == sign.1 { points } else { points.into_iter().rev().collect() }
    };
    let corners = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(corner);
    let mut pieces = Vec::new();
    for (i, points) in corners.iter().enumerate() {
        let next = corners[(i + 1) % 4][0];
        let knots = [vec![0.0; 6], vec![1.0; 6]].concat();
        let spline = Spline { degree: 5, knots, points: points.clone(), weights: Vec::new() };
        pieces.push(Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 });
        pieces.push(line(points[5], next)?);
    }
    Ok(border(pieces))
}

/// Two round recesses in the front for the membranes.
fn with_cones(shapes: &mut Shapes, body: &Body) -> Result<Body> {
    let front =
        echoes_kernel::Frame { origin: Vec3::new(0.0, -HALF.1 - 1.0, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let front = echoes_kernel::Frame { origin: front.origin + Vec3::Y * 6.0, ..front };
    let low = raise(shapes, &front, &[circle(at(0.0, 31.0), 9.0)], 20.0)?;
    let high = raise(shapes, &front, &[circle(at(0.0, 70.0), 6.0)], 20.0)?;
    cut(shapes, body, &[&low, &high])
}
