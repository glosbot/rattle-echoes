// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A solar cooker: a parabolic dish that throws all sunlight onto the pot in its focus.

use super::shown;
use crate::draw::{at, border, dots, level, line, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::{Conic, Parabola, Segment, Whole},
    cut, moved,
    sketch::{Drawing, shapes},
    solid::{Revolve, revolve, sphere},
    turn,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "solar_cooker",
    name: "Solar cooker",
    about: "Every ray that comes in along the axis of a parabola is mirrored through one point, its focus. A pot stands \
            there and gets the light of the whole dish. The dish is a parabola turned about its axis, with a quarter \
            left out so that the rays can be seen.",
    look_at: "Follow an orange ray down to the mirror and on into the pot: all meet in one dot. Change the focal length \
              and the dish gets flatter or deeper, and the pot moves with the focus. The sketch beside it is the \
              same curve drawn by its ends, tangents and fullness.",
    variants: &["by two ends, their tangents and a fullness (rho)", "parabola and hyperbola as curves of their own"],
    settings: &[
        Setting::length("focal", "Focal length", 42.0, 36.0, 70.0),
        Setting::length("rim", "Radius of the dish", 90.0, 70.0, 100.0),
        Setting::angle("tilt", "Tilt towards the sun", 20.0, 0.0, 35.0),
    ],
    build,
};

/// The thickness of the mirror, the height of its ball joint over the ground and that of the start of the rays.
const SKIN: f64 = 3.0;
const JOINT: f64 = 95.0;
const RAYS: f64 = 105.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (focal, rim, tilt) = (values.number("focal")?, values.number("rim")?, values.angle("tilt")?);
    let depth = rim * rim / (4.0 * focal);
    // The parabola opens upwards in the plane of its profile: x is the distance from the axis, y the height.
    let frame = |low: f64| Frame { origin: at(0.0, low), x: Vec3::Y, y: Vec3::X, z: -Vec3::Z };
    let mirror = Parabola::new(frame(0.0), focal)?;

    stage.step("Profile", "A parabola with its tip on the axis, and the same one 3 mm lower for the back.");
    let back = Parabola::new(frame(-SKIN), focal)?;
    let outline = border([
        back.piece(0.0, rim)?,
        line(at(rim, depth - SKIN), at(rim, depth))?,
        mirror.piece(rim, 0.0)?,
        line(at(0.0, 0.0), at(0.0, -SKIN))?,
    ]);

    stage.step("Dish", "The profile turned three quarters of the way about the axis.");
    // The place of the profile: across is x, up is z.
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let borders = [outline];
    let step = Revolve { place, borders: &borders, axis, start: 0.0, end: 1.5 * PI, solid: true };
    let dish = revolve(&mut stage.shapes, &step)?;

    stage.step("Rays", "Sunlight along the axis hits the mirror and is thrown into the focus.");
    let focus = mirror.focus();
    let upright = Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::ZERO };
    let mut rays: Vec<Segment> = vec![];
    let mut crossing = focal;
    for share in [-0.9, -0.62, -0.34, 0.34, 0.62, 0.9] {
        let hit = mirror.point(share * rim);
        // Mirrored at the tangent, the ray that falls straight down leaves in this direction.
        let along = mirror.derivatives(share * rim)[1];
        let along = along / along.length();
        let off = at(0.0, -1.0);
        let out = along * (2.0 * off.dot(along)) - off;
        crossing = hit.y - out.y * hit.x / out.x;
        rays.push(line(at(hit.x, RAYS), hit)?);
        rays.push(line(hit, focus)?);
    }
    stage.proof("Height at which a mirrored ray crosses the axis", crossing, "mm", focal);

    stage.step("Pot and stand", "A clear pot around the focus, held from the rim, and a post under a ball joint.");
    let seat = JOINT + 8.0 + SKIN;
    let low = Vec3::Z * (focal - 9.0);
    let pot = rod(&mut stage.shapes, low, low + Vec3::Z * 19.0, 11.0)?;
    let inside = rod(&mut stage.shapes, low + Vec3::Z * 2.0, low + Vec3::Z * 22.0, 9.0)?;
    let pot = cut(&stage.shapes, &pot, &[&inside])?;
    // A straight rod from the rim: it stays above the mirror, which curves away below it.
    let from = Vec3::new(-rim + 1.5, 0.0, depth + 2.2);
    let holder = rod(&mut stage.shapes, from, Vec3::new(-12.3, 0.0, focal - 4.0), 2.0)?;
    let pivot = Vec3::Z * (-SKIN - 7.05);
    let spin = turn(&Axis { origin: pivot, direction: Vec3::X }, tilt)?;
    let lift = Matrix { origin: Vec3::Z * seat, ..Matrix::IDENTITY };
    let tipped = |shapes: &mut Shapes, body: &Body| {
        let body = moved(shapes, body, &spin)?;
        moved(shapes, &body, &lift)
    };
    let parts =
        [("Mirror dish", Look::Aluminium, dish), ("Pot", Look::Clear, pot), ("Pot holder", Look::Steel, holder)];
    for (name, look, body) in parts {
        let body = tipped(&mut stage.shapes, &body)?;
        stage.show(name, look, body)?;
    }
    let ball = lift.point(pivot);
    let joint = sphere(&mut stage.shapes, ball, 7.0)?;
    stage.show("Ball joint", Look::Brass, joint)?;
    let post = rod(&mut stage.shapes, at(0.0, 0.0), ball - Vec3::Z * 6.9, 5.0)?;
    let plate = raise(&mut stage.shapes, &level(-8.0), &[crate::draw::circle(Vec3::ZERO, 50.0)], 8.0)?;
    stage.show("Stand", Look::Black, echoes_kernel::join(&stage.shapes, &[&post, &plate])?)?;
    let flat = crate::draw::wires(&mut stage.shapes, &rays, 1.2)?;
    let flat = moved(&mut stage.shapes, &flat, &upright)?;
    let flat = tipped(&mut stage.shapes, &flat)?;
    stage.mark("Rays of the sun", flat)?;
    let spot = dots(&mut stage.shapes, &[upright.point(focus)], 6.0)?;
    let spot = tipped(&mut stage.shapes, &spot)?;
    stage.mark("Focus", spot)?;

    // Beside it, the same curve drawn as a conic: two ends, the point where their tangents meet, and a half.
    let (from, to, apex) = (at(-rim, depth), at(rim, depth), at(0.0, -depth));
    let mut sketch = Drawing::default();
    let arc = shapes::conic(&mut sketch, from, to, apex, 0.5)?;
    let Whole::Parabola(whole, _) = Conic::new(from, apex, to, 0.5)?.whole()? else {
        return Err(Error::broken("a fullness of one half is a parabola"));
    };
    stage.proof("Focal length of the conic with a fullness of one half", whole.focal, "mm", focal);
    shapes::line(&mut sketch, from, apex)?;
    shapes::line(&mut sketch, apex, to)?;
    let curves = (0..sketch.curves.len()).map(|n| sketch.segment(n as u32)).collect::<Result<Vec<_>>>()?;
    let aside = Matrix { origin: Vec3::new(-2.0 * rim - 25.0, 0.0, seat + 20.0), ..upright };
    shown(stage, "Conic with its tangents", &[curves[arc as usize].clone()], &aside, 2.2)?;
    shown(stage, "Tangents", &curves[1..], &aside, 0.9)?;
    let marks = [from, to, apex, focus].map(|p| aside.point(p));
    let marks = together(&[dots(&mut stage.shapes, &marks[..3], 4.5)?, dots(&mut stage.shapes, &marks[3..], 7.0)?])?;
    stage.mark("Ends, meeting point and focus", marks)
}
