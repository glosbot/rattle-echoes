// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A hot air balloon: its envelope is one thin surface, divided into coloured panels.

use crate::draw::{arc, at, border, circle, level, line, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Vec3, cut, measure, moved,
    solid::{Extrude, Revolve, extrude, revolve},
    split::{Knife, split},
    surface::{Cutter, divided},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "balloon",
    name: "Hot air balloon",
    about: "The envelope is a surface without thickness: a ball on top that runs smoothly into a cone. A level plane \
            divides it into two bands, a round upright surface takes off the crown, and planes through the axis cut the \
            bands into panels of two colours.",
    look_at: "Change the number of panels and pull them apart to see that every one is a surface of its own. Switch on \
              the whole envelope and the surface that cuts out the crown.",
    variants: &["a surface body by a plane or another surface", "by a plane"],
    settings: &[
        Setting::count("panels", "Pairs of panels", 5, 2, 7),
        Setting::length("crown", "Radius of the crown", 22.0, 12.0, 32.0),
        Setting::length("band", "Height of the level cut below the middle", 8.0, -15.0, 20.0),
        Setting::length("apart", "Room between the parts", 1.5, 0.0, 8.0),
    ],
    build,
};

/// Radius of the ball, the height of its middle, and the radius of the mouth.
const RADIUS: f64 = 50.0;
const MIDDLE: f64 = 108.0;
const MOUTH: f64 = 13.0;
/// How far below the middle of the ball the cone begins, as an angle.
const LOWER: f64 = 35.0 * PI / 180.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (pairs, crown) = (values.count("panels")?, values.number("crown")?);
    let (band, apart) = (values.number("band")?, values.number("apart")?);

    stage.step("Envelope", "An arc and the straight line that continues it, turned around the upright axis.");
    let centre = at(0.0, MIDDLE);
    let turn = at(centre.x + RADIUS * LOWER.cos(), centre.y - RADIUS * LOWER.sin());
    let long = (turn.x - MOUTH) / LOWER.sin();
    let mouth = at(MOUTH, turn.y - long * LOWER.cos());
    // In the plane of the outline y is the height.
    let outline = border([line(mouth, turn)?, arc(centre, RADIUS, -LOWER, FRAC_PI_2)]);
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let borders = [outline];
    let step = Revolve { place, borders: &borders, axis, start: 0.0, end: TAU, solid: false };
    let envelope = revolve(&mut stage.shapes, &step)?;
    stage.before("Whole envelope", envelope.clone())?;
    let whole = measure(&stage.shapes, &envelope)?.area;

    stage.step("Two bands", format!("A level plane {band} mm below the middle of the ball divides the surface."));
    let plane = Frame { origin: Vec3::Z * (MIDDLE - band), ..Frame::WORLD };
    let parts = split(&mut stage.shapes, &envelope, Knife::Plane(&plane))?;
    let (mut upper, mut lower) = (None, None);
    for part in parts {
        let high = measure(&stage.shapes, &part)?.centre.z > MIDDLE - band;
        *if high { &mut upper } else { &mut lower } = Some(part);
    }
    let (upper, lower) = upper.zip(lower).ok_or_else(|| Error::broken("the plane did not divide the envelope"))?;

    stage.step("Crown", format!("An upright round surface of {crown} mm radius divides the top from the upper band."));
    let ring = [circle(Vec3::ZERO, crown)];
    let tube =
        Extrude { place: level(MIDDLE + 10.0), borders: &ring, start: 0.0, end: RADIUS, taper: [0.0; 2], solid: false };
    let tube = extrude(&mut stage.shapes, &tube)?;
    stage.tool("Surface around the crown", tube.clone())?;
    let parts = split(&mut stage.shapes, &upper, Knife::Body { body: &tube, extend: false })?;
    stage.proof("Parts of the upper band", parts.len() as f64, "", 2.0);
    let mut sized = Vec::new();
    for part in parts {
        sized.push((measure(&stage.shapes, &part)?.centre.z, part));
    }
    sized.sort_by(|a, b| b.0.total_cmp(&a.0));
    let [top, rest] = <[(f64, Body); 2]>::try_from(sized).map_err(|_| Error::broken("not two parts"))?;
    let (top, rest) = (top.1, rest.1);
    // A cap of a ball has the area of its height around the ball.
    let height = RADIUS - (RADIUS * RADIUS - crown * crown).sqrt();
    let cap = TAU * RADIUS * height;
    let mut areas = measure(&stage.shapes, &top)?.area;
    stage.proof("Area of the crown", areas, "mm²", cap);

    stage.step("Panels", format!("Planes through the axis cut both bands into {} panels each.", 2 * pairs));
    let start = PI / f64::from(2 * pairs) + 0.2;
    // All planes work at once.
    let mut planes = Vec::new();
    for plane in 0..pairs {
        let angle = start + f64::from(plane) * PI / f64::from(pairs);
        let normal = Vec3::new(-angle.sin(), angle.cos(), 0.0);
        planes.push(Frame::around(Vec3::ZERO, normal).ok_or_else(|| Error::argument("a plane without a normal"))?);
    }
    let knives: Vec<Cutter> = planes.iter().map(Cutter::Plane).collect();
    let mut panels = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for (number, body) in [rest, lower].into_iter().enumerate() {
        let parts: Vec<Body> =
            divided(&mut stage.shapes, &body, &knives)?.into_iter().map(|piece| piece.body).collect();
        stage.proof(format!("Panels of band {}", number + 1), parts.len() as f64, "", f64::from(2 * pairs));
        for part in parts {
            let size = measure(&stage.shapes, &part)?;
            areas += size.area;
            let out = Vec3::new(size.centre.x, size.centre.y, 0.0).unit().unwrap_or(Vec3::X);
            // Which of the panels it is, counted around the axis, decides its colour.
            let angle = (size.centre.y.atan2(size.centre.x) - start).rem_euclid(TAU);
            let odd = (angle / (PI / f64::from(pairs))) as u32 % 2;
            let away = Matrix { origin: out * apart, ..Matrix::IDENTITY };
            panels[2 * number + odd as usize].push(moved(&mut stage.shapes, &part, &away)?);
        }
    }
    stage.proof("Area of all parts together", areas, "mm²", whole);
    let up = Matrix { origin: Vec3::Z * (2.0 * apart), ..Matrix::IDENTITY };
    let top = moved(&mut stage.shapes, &top, &up)?;
    stage.show("Crown", Look::Blue, top)?;
    let names = [
        ("Upper red panels", Look::Red),
        ("Upper white panels", Look::White),
        ("Lower yellow panels", Look::Yellow),
        ("Lower blue panels", Look::Blue),
    ];
    for ((name, look), parts) in names.into_iter().zip(panels) {
        stage.show(name, look, together(&parts)?)?;
    }

    stage.step("Basket", "A round basket on four ropes.");
    let basket = rod(&mut stage.shapes, Vec3::ZERO, Vec3::Z * 16.0, 13.0)?;
    let room = rod(&mut stage.shapes, Vec3::Z * 2.0, Vec3::Z * 20.0, 11.0)?;
    let basket = cut(&stage.shapes, &basket, &[&room])?;
    stage.show("Basket", Look::Wood, basket)?;
    let mut ropes = Vec::new();
    for corner in 0..4 {
        let angle = f64::from(corner) * FRAC_PI_2 + 0.5;
        let way = Vec3::new(angle.cos(), angle.sin(), 0.0);
        let low = way * 12.0 + Vec3::Z * 16.0;
        ropes.push(rod(&mut stage.shapes, low, way * MOUTH + Vec3::Z * mouth.y, 0.6)?);
    }
    stage.show("Ropes", Look::Black, together(&ropes)?)
}
