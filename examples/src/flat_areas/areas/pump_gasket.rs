// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A gasket that fits because its shape comes from the face on which it lies.

use crate::draw::{arc, at, block, border, circle, level, line, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3, cut, join, moved,
    sketch::{Border, area_of_face},
    surface::Surface,
    topology,
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "pump_gasket",
    name: "Pump with a slanted cover",
    about: "A pump housing whose top is cut off at an angle. Nobody has to draw the gasket and the cover: the flat top \
            face gives its own outline as an area, with the chamber and the screw holes as holes in it. Round walls that \
            are cut at an angle give ellipses, and the gasket has exactly these.",
    look_at: "The red gasket floats between the housing and its cover. Change the slant or the chamber: the gasket and \
              the cover follow the face. Bring the distance to 0 to close the pump.",
    variants: &["the outline of a flat face as an area", "ellipses", "arcs and circles", "lines", "holes in areas"],
    settings: &[
        Setting::angle("slant", "Slant of the top", 20.0, 0.0, 30.0),
        Setting::length("chamber", "Radius of the chamber", 27.0, 21.0, 31.0),
        Setting::length("screw", "Diameter of the screw holes", 6.0, 4.0, 8.0),
        Setting::length("apart", "Distance between the parts", 32.0, 0.0, 50.0),
    ],
    build,
};

/// Half the distance between the two shafts, the radius of the housing around each, and its height in the middle.
const HALF: f64 = 20.0;
const OUTER: f64 = 42.0;
const HIGH: f64 = 74.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (slant, chamber, screw) = (values.angle("slant")?, values.number("chamber")?, values.number("screw")?);

    stage.step("Housing", "An oval chamber for two rotors, in a housing with a foot and two pipe ends.");
    let mut parts = vec![raise(&mut stage.shapes, &level(0.0), &[oval(OUTER)?], 110.0)?];
    parts.push(block(&mut stage.shapes, Vec3::new(-76.0, -34.0, 0.0), Vec3::new(76.0, 34.0, 10.0))?);
    parts.push(rod(&mut stage.shapes, Vec3::new(0.0, -54.0, 26.0), Vec3::new(0.0, 54.0, 26.0), 12.0)?);
    for y in [-51.0, 51.0] {
        parts.push(rod(&mut stage.shapes, Vec3::new(0.0, y - 3.0, 26.0), Vec3::new(0.0, y + 3.0, 26.0), 17.0)?);
    }
    let solid = join(&stage.shapes, &parts.iter().collect::<Vec<_>>())?;
    let mut holes = Vec::new();
    holes.push(raise(&mut stage.shapes, &level(10.0), &[oval(chamber)?], 120.0)?);
    holes.push(rod(&mut stage.shapes, Vec3::new(0.0, -80.0, 26.0), Vec3::new(0.0, 80.0, 26.0), 9.0)?);
    for (x, y) in [(-68.0, -26.0), (68.0, -26.0), (-68.0, 26.0), (68.0, 26.0)] {
        holes.push(rod(&mut stage.shapes, Vec3::new(x, y, -1.0), Vec3::new(x, y, 11.0), 3.5)?);
    }

    stage.step(
        "Slanted top",
        format!("Cut off at {:.0} degrees. The screw holes stand square on the new face.", slant.to_degrees()),
    );
    // The plane of the top, with its x axis across the pump: it falls towards the front.
    let top = Frame::new(Vec3::Z * HIGH, Vec3::new(0.0, -slant.sin(), slant.cos()), Vec3::X);
    let top = top.ok_or_else(|| Error::broken("the plane of the top"))?;
    holes.push(raise(&mut stage.shapes, &top, &[circle(Vec3::ZERO, 200.0)], 200.0)?);
    // Between the chamber and the outside, whatever the size of the chamber is.
    let ring = (chamber + OUTER) / 2.0;
    let corner = ring * std::f64::consts::FRAC_1_SQRT_2;
    let stretch = 1.0 / slant.cos();
    let places = [
        at(-HALF - ring, 0.0),
        at(HALF + ring, 0.0),
        at(-HALF - corner, corner * stretch),
        at(HALF + corner, corner * stretch),
        at(-HALF - corner, -corner * stretch),
        at(HALF + corner, -corner * stretch),
    ];
    for place in places {
        let tip = top.point(place - Vec3::Z * 14.0);
        holes.push(rod(&mut stage.shapes, tip, top.point(place + Vec3::Z), screw / 2.0)?);
    }
    let housing = cut(&stage.shapes, &solid, &holes.iter().collect::<Vec<_>>())?;
    stage.show("Housing", Look::Blue, housing.clone())?;
    for (number, x) in [-HALF, HALF].into_iter().enumerate() {
        // The front of the top is lower the more it is slanted; the shafts stay below it.
        let shaft = rod(&mut stage.shapes, Vec3::new(x, 0.0, 10.0), Vec3::new(x, 0.0, 66.0), 6.0)?;
        let drum = rod(&mut stage.shapes, Vec3::new(x, 0.0, 12.0), Vec3::new(x, 0.0, 52.0), HALF - 0.5)?;
        let rotor = join(&stage.shapes, &[&shaft, &drum])?;
        stage.show(format!("Rotor {}", number + 1), Look::Steel, rotor)?;
    }

    stage.step(
        "Outline of the face",
        "The top face as an area: one outer border, and holes for the chamber and the screws.",
    );
    let faces = topology(&stage.shapes, &housing)?;
    let is_top = |face: &echoes_kernel::Face| match &stage.shapes.surfaces[face.surface as usize] {
        Surface::Plane { frame } => {
            frame.z.cross(top.z).length() < 1e-9 && (frame.origin - top.origin).dot(top.z).abs() < 1e-6
        }
        _ => false,
    };
    let face = faces.faces.iter().position(is_top).ok_or_else(|| Error::broken("the housing has no top"))?;
    let (place, area) = area_of_face(&stage.shapes, &faces, face as u32)?;
    // Seen from above the top is an oval inside of another one. On the slanted face both are longer by the same factor.
    // The screw holes are square to it and stay round.
    let seen = |radius: f64| PI * radius * radius + 4.0 * HALF * radius;
    let screws = 6.0 * PI * screw * screw / 4.0;
    stage.proof("Area of the gasket", area.size, "mm²", (seen(OUTER) - seen(chamber)) * stretch - screws);

    stage.step("Gasket", "The area pushed up by 2 mm: paper between the housing and the cover.");
    let apart = values.number("apart")?;
    let gasket = raise(&mut stage.shapes, &place, &area.borders, 2.0)?;
    let gasket = lifted(&mut stage.shapes, &gasket, top.z * apart)?;
    stage.show("Gasket", Look::Red, gasket)?;

    stage.step("Cover", "The same area without its largest hole, that of the chamber, 9 mm thick and with a rib.");
    let round = |hole: &&Border| hole.len() == 1;
    let borders: Vec<Border> =
        area.borders[..1].iter().chain(area.borders[1..].iter().filter(round)).cloned().collect();
    let above = Frame { origin: place.origin + top.z * 2.0, ..place };
    let plate = raise(&mut stage.shapes, &above, &borders, 9.0)?;
    let foot = Frame { origin: top.point(Vec3::Z * 2.0), ..top };
    let rib = raise(&mut stage.shapes, &foot, &[oval(12.0)?], 16.0)?;
    let cover = join(&stage.shapes, &[&plate, &rib])?;
    let cover = lifted(&mut stage.shapes, &cover, top.z * (2.0 * apart))?;
    stage.show("Cover", Look::Aluminium, cover)
}

/// Two half circles around the shafts and the straight sides between them.
fn oval(radius: f64) -> Result<Border> {
    Ok(border([
        line(at(-HALF, -radius), at(HALF, -radius))?,
        arc(at(HALF, 0.0), radius, -FRAC_PI_2, FRAC_PI_2),
        line(at(HALF, radius), at(-HALF, radius))?,
        arc(at(-HALF, 0.0), radius, FRAC_PI_2, 3.0 * FRAC_PI_2),
    ]))
}

fn lifted(shapes: &mut Shapes, body: &Body, way: Vec3) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: way, ..Matrix::IDENTITY })
}
