// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Ropes through a bent sail: where each rope meets the cloth, the cloth gets a hole with a metal eye.

use crate::draw::{at, dots, line, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Result, Shapes, Vec3,
    curve::{
        Segment,
        crossing::{Area, Hit, curve_and_surface},
    },
    cut,
    file::faces::Piece,
    solid::torus,
    surface::{SplineSurface, Surface, stitch_pieces, thicken},
};
use std::f64::consts::TAU;
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "shade_sail",
    name: "Shade sail with ropes through it",
    about: "A model of a sail that gives shade, stretched between two high and two low corners. A tall mast stands in the \
            middle, and ropes run from its top through the cloth down to pegs in the ground. Nobody can say from a \
            drawing where a slanted rope meets a bent cloth: the operation finds each place, and there the cloth gets \
            its hole and a brass eye that lies flat on it.",
    look_at: "Follow a rope from the mast down through its brass eye. Change the height of the high corners, or how far \
              out the pegs stand: all holes move along with the ropes.",
    variants: &["all points where two curves, or a curve and a surface meet"],
    settings: &[
        Setting::count("ropes", "Ropes", 8, 3, 12),
        Setting::length("bend", "High and low corners, from the middle", 32.0, 0.0, 50.0),
        Setting::length("pegs", "Pegs, from the mast", 125.0, 95.0, 150.0),
        Setting::length("top", "Height of the mast", 200.0, 170.0, 230.0),
    ],
    build,
};

/// Half the side of the sail, the height of its middle, and the thickness of the cloth.
const HALF: f64 = 100.0;
const MIDDLE: f64 = 90.0;
const CLOTH: f64 = 1.2;
/// The eyes: from the middle to the middle of the metal, and half the thickness of the metal.
const EYE: f64 = 4.5;
const METAL: f64 = 1.3;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (bend, reach, top) = (values.number("bend")?, values.number("pegs")?, values.number("top")?);

    stage.step("Sail", "A cloth of 200 x 200 mm. Two corners are pulled up, two down, and its edges are cut hollow.");
    let surface = saddle(bend);
    let sail = cloth(&mut stage.shapes, &surface)?;
    stage.before("Sail without holes", sail.clone())?;

    stage.step("Mast and ropes", "All ropes run straight from the top of the mast to pegs in a circle on the ground.");
    let summit = Vec3::Z * top;
    let mast = line(Vec3::ZERO, summit)?;
    let count = values.count("ropes")?;
    let ropes = (0..count).map(|number| {
        let angle = TAU * (f64::from(number) + 0.5) / f64::from(count);
        line(summit, at(reach * angle.cos(), reach * angle.sin()))
    });
    let ropes = ropes.collect::<Result<Vec<_>>>()?;

    stage.step(
        "Where they meet",
        "Each rope and the mast are straight lines, the cloth is a surface: every line meets it once.",
    );
    let area = Area::whole(surface);
    let hits = [&ropes[..], std::slice::from_ref(&mast)].concat();
    let hits = hits.iter().map(|line| through(line, &area)).collect::<Result<Vec<_>>>()?;
    let places: Vec<Vec3> = hits.iter().map(|hit| hit.point).collect();
    let marks = dots(&mut stage.shapes, &places, 6.0)?;
    stage.tool("Places found", marks)?;
    // The cloth is z = middle + bend x y / half². With the rope in it that is a quadratic equation.
    let angle = TAU * 0.5 / f64::from(count);
    let (a, b) = (bend * (reach / HALF).powi(2) * angle.cos() * angle.sin(), top);
    let share = 2.0 * (top - MIDDLE) / (b + (b * b + 4.0 * a * (top - MIDDLE)).sqrt());
    stage.proof("Height where the first rope goes through", places[0].z, "mm", top * (1.0 - share));
    stage.note("Places found", hits.len() as f64, "");

    stage.step("Holes and eyes", "At each place a hole square to the cloth, and a ring of brass that lines it.");
    let (mut knives, mut eyes) = (Vec::new(), Vec::new());
    for hit in &hits {
        let normal = area.surface.normal(hit.u, hit.v).ok_or_else(|| Error::broken("the cloth has no front here"))?;
        // A little wider than the ring, so that the two do not touch.
        let wide = EYE + METAL + 0.1;
        knives.push(rod(&mut stage.shapes, hit.point - normal * 8.0, hit.point + normal * 8.0, wide)?);
        eyes.push(torus(&mut stage.shapes, &Axis { origin: hit.point, direction: normal }, EYE, METAL)?);
    }
    let sail = cut(&stage.shapes, &sail, &knives.iter().collect::<Vec<_>>())?;
    stage.show("Sail", Look::White, sail)?;
    stage.show("Eyes", Look::Brass, crate::draw::together(&eyes)?)?;

    stage.step("Poles", "The mast, the ropes, and a pole for each corner of the sail.");
    let mast = rod(&mut stage.shapes, Vec3::ZERO, summit, 2.6)?;
    stage.show("Mast", Look::Wood, mast)?;
    let lift = |x: f64, y: f64| Vec3::new(x * (HALF + 3.5), y * (HALF + 3.5), MIDDLE + bend * x * y + 8.0);
    let corners = [lift(1.0, 1.0), lift(-1.0, 1.0), lift(-1.0, -1.0), lift(1.0, -1.0)];
    let poles = corners.map(|tip| rod(&mut stage.shapes, at(tip.x, tip.y), tip, 3.0));
    let poles = poles.into_iter().collect::<Result<Vec<_>>>()?;
    stage.show("Poles", Look::Wood, crate::draw::together(&poles)?)?;
    let ground = rod(&mut stage.shapes, Vec3::Z * -6.0, Vec3::ZERO, 165.0)?;
    stage.show("Ground", Look::Green, ground)?;
    for (number, rope) in ropes.iter().enumerate() {
        let rope = rod(&mut stage.shapes, rope.start_point(), rope.end_point(), 0.9)?;
        stage.show(format!("Rope {}", number + 1), Look::Red, rope)?;
    }
    Ok(())
}

/// The surface between four corners at the heights middle + bend and middle - bend in turn.
fn saddle(bend: f64) -> Surface {
    let corner = |x: f64, y: f64| Vec3::new(x * HALF, y * HALF, MIDDLE + bend * x * y);
    let knots = vec![0.0, 0.0, 1.0, 1.0];
    Surface::Spline(Arc::new(SplineSurface {
        degree_u: 1,
        degree_v: 1,
        knots_u: knots.clone(),
        knots_v: knots,
        points: vec![corner(-1.0, -1.0), corner(-1.0, 1.0), corner(1.0, -1.0), corner(1.0, 1.0)],
        weights: Vec::new(),
    }))
}

/// The piece of the surface inside four hollow edges, which are drawn in its u and v, with a thickness.
fn cloth(shapes: &mut Shapes, surface: &Surface) -> Result<Body> {
    let hollow = 0.1;
    let edges = [
        [at(0.0, 0.0), at(0.5, hollow), at(1.0, 0.0)],
        [at(1.0, 0.0), at(1.0 - hollow, 0.5), at(1.0, 1.0)],
        [at(1.0, 1.0), at(0.5, 1.0 - hollow), at(0.0, 1.0)],
        [at(0.0, 1.0), at(hollow, 0.5), at(0.0, 0.0)],
    ];
    let edges = edges.into_iter().map(Segment::arc_through).collect::<Result<Vec<_>>>()?;
    let piece = Piece::outlined(surface.clone(), &edges, &[])?;
    let sheet = stitch_pieces(shapes, &[piece], 1e-6, false)?.bodies.remove(0);
    // Half of it to each side.
    thicken(shapes, &sheet, CLOTH / 2.0, true)
}

/// The one place where a line goes through the cloth.
fn through(line: &Segment, area: &Area) -> Result<Hit> {
    let found = curve_and_surface(line, area).map_err(Error::refused)?;
    match found.places[..] {
        [hit] => Ok(hit),
        _ => Err(Error::broken(format!("a rope meets the cloth in {} places", found.places.len()))),
    }
}
