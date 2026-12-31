// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A cast pipe elbow whose sand core has moved: where the wall is thinnest, and what is left there.

use super::painted;
use crate::draw::{arrow, block, circle, dots, raise, rod, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3, cut,
    inspect::{Spot, Subject, Walls},
    join, moved,
    solid::torus_slice,
    topology,
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "elbow",
    name: "Cast pipe elbow with a moved core",
    about: "The hollow of a cast elbow comes from a core of sand. When the hot metal lifts it, the wall gets thinner \
            above and thicker below. The thickness is measured all over the skin, and from the thinnest places the search \
            goes on to the very thinnest one.",
    look_at: "Red is thinner than allowed, yellow is close to it, green is enough; the grey flanges are not measured. The part that is cut open shows \
              the same wall from the side. An arrow points at the thinnest place. Lift the core and watch the red grow.",
    variants: &["thinnest wall"],
    settings: &[
        Setting::length("lift", "How far the core has moved up", 1.5, 0.0, 2.5),
        Setting::length("wall", "Wall as it was drawn", 5.0, 4.0, 7.0),
        Setting::length("least", "Thinnest wall allowed", 4.0, 2.5, 5.0),
        Setting::choice("by", "Measured with", &["a ball in the wall", "a ray straight back"]),
    ],
    build,
};

/// The bend of the pipe, its outer radius, and the flanges: radius, thickness, circle of the screws.
const BEND: f64 = 52.0;
const PIPE: f64 = 20.0;
const FLANGE: f64 = 42.0;
const THICK: f64 = 9.0;
const SCREWS: f64 = 31.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (lift, wall, least) = (values.number("lift")?, values.number("wall")?, values.number("least")?);
    let by = if values.choice("by")? == "a ball in the wall" { Walls::Ball } else { Walls::Ray };

    stage.step("Core", format!("The core makes the hollow of the pipe. It has moved up by {lift} mm."));
    let place = |z: f64| Frame { origin: Vec3::Z * z, ..Frame::WORLD };
    let core = channel(&mut stage.shapes, &place(lift), PIPE - wall)?;
    stage.tool("Core", core.clone())?;

    stage.step("Casting", "A quarter of a ring between two flanges with four screw holes each.");
    let shapes = &mut stage.shapes;
    let pipe = torus_slice(shapes, &place(0.0), BEND, PIPE, FRAC_PI_2)?;
    let ends = [
        // Both flanges stand on the ends of the bend and look away from it.
        Frame { origin: Vec3::X * BEND, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y },
        Frame { origin: Vec3::Y * BEND, x: Vec3::Y, y: -Vec3::Z, z: -Vec3::X },
    ];
    let mut flanges = Vec::new();
    for end in ends {
        let mut borders = vec![circle(Vec3::ZERO, FLANGE)];
        for i in 0..4 {
            let angle = TAU * (f64::from(i) + 0.5) / 4.0;
            borders.push(round_hole(Vec3::new(SCREWS * angle.cos(), SCREWS * angle.sin(), 0.0), 3.2));
        }
        let low = Frame { origin: end.origin - end.z, ..end };
        flanges.push(raise(shapes, &low, &borders, THICK + 1.0)?);
    }
    let raw = join(shapes, &[&pipe, &flanges[0], &flanges[1]])?;
    let body = cut(shapes, &raw, &[&core])?;

    stage.step("Measure the wall", format!("Everywhere on the skin. Less than {least} mm is not allowed."));
    let faces = topology(&stage.shapes, &body)?;
    let subject = Subject::new(&stage.shapes, &body, &faces)?;
    let thick = |spot: &Spot| {
        // The pipe only: beyond this begin the flanges, which are thicker.
        if spot.point.x < 1.0 + 1e-6 || spot.point.y < 1.0 + 1e-6 {
            return Ok(None);
        }
        let wall = subject.wall(spot, by)?.filter(|wall| wall.turn >= Subject::TURN);
        Ok(wall.map(|wall| wall.thickness))
    };
    let bands = subject.bands(1.8, &[least, least + 1.0], thick)?;
    let thinnest = subject.thinnest(by, 3.0, Subject::TURN, 1, 10.0)?;
    let thinnest = thinnest.first().ok_or_else(|| Error::broken("a pipe without a wall"))?;
    let (amount, inner, outer) = {
        let ends = [thinnest.spot.point, thinnest.other];
        let high = if ends[0].z.abs() > ends[1].z.abs() { ends } else { [ends[1], ends[0]] };
        (thinnest.thickness, high[1], high[0])
    };
    let map = subject.map(4.0, None, thick)?;
    let share = 100.0 * map.area_between(0.0, least) / map.area();

    let mut names = ["Too thin", "Close to it", "Thick enough"].into_iter().zip([Look::Red, Look::Yellow, Look::Green]);
    let mut pieces = Vec::new();
    for band in bands.bodies {
        let (name, look) = names.next().ok_or_else(|| Error::broken("a band without a name"))?;
        pieces.push((name.to_owned(), look, band));
    }
    pieces.push(("Flanges, not measured".to_owned(), Look::Grey, bands.without));
    painted(stage, pieces, Vec3::ZERO)?;
    let away = (outer - inner).unit().ok_or_else(|| Error::broken("a wall without a direction"))?;
    let sign = arrow(&mut stage.shapes, outer + away * 26.0, outer + away * 0.6, 2.4)?;
    stage.mark("The thinnest place", sign)?;

    stage.step("Cut open", "The same casting beside it, cut through the middle of the bend.");
    let shapes = &mut stage.shapes;
    let far = Vec3::new(200.0, 200.0, 200.0);
    let half = block(shapes, -far, Vec3::new(200.0, 0.0, 200.0))?;
    let slope = std::f64::consts::FRAC_PI_4;
    let turned = Matrix {
        x: Vec3::new(slope.cos(), slope.sin(), 0.0),
        y: Vec3::new(-slope.sin(), slope.cos(), 0.0),
        z: Vec3::Z,
        origin: Vec3::ZERO,
    };
    let half = moved(shapes, &half, &turned)?;
    let open = cut(shapes, &body, &[&half])?;
    let open = moved(shapes, &open, &Matrix { origin: Vec3::new(-88.0, 34.0, 0.0), ..Matrix::IDENTITY })?;
    stage.show("Elbow, cut open", Look::Steel, open)?;
    let both = dots(&mut stage.shapes, &[inner, outer], 1.2)?;
    stage.tool("Both ends of the thinnest wall", both)?;

    stage.proof("Thinnest wall", amount, "mm", wall - lift);
    stage.note("Part of the pipe that is too thin", share, "%");
    Ok(())
}

/// The hollow of the pipe: the bend, and straight ends that go through the flanges.
fn channel(shapes: &mut Shapes, place: &Frame, radius: f64) -> Result<Body> {
    let bend = torus_slice(shapes, place, BEND, radius, FRAC_PI_2)?;
    let far = THICK + 5.0;
    let (one, two) = (place.origin + Vec3::X * BEND, place.origin + Vec3::Y * BEND);
    let one = rod(shapes, one, one - Vec3::Y * far, radius)?;
    let two = rod(shapes, two, two - Vec3::X * far, radius)?;
    join(shapes, &[&bend, &one, &two])
}
