// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A remote control shaped like a pebble: its back is one free face, and every mark is pressed onto that face.

use crate::draw::{at, border, circle, line, polygon, rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Face, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
    deform::{Emboss, Stamp, emboss},
    relief::{Relief, Seat},
    sketch::{Area, Border},
    solid::{Loft, Section, loft},
    surface::Surface,
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "remote",
    name: "Remote control for a gate",
    about: "The case is a smooth pebble: a loft through five outlines. Onto its free back go a raised arrow, the button \
            that opens the gate, a sunk line that parts it from the front, and sunk dimples for the thumb. Seen from \
            where each mark sits, its lengths and directions are true.",
    look_at: "Turn it and look along its back: the marks follow the curve, the dimples are equally deep and the top of the \
              arrow bends with the case. Change their size and number, or how high the arrow stands.",
    variants: &["on a free face"],
    settings: &[
        Setting::length("dimple", "Diameter of the thumb dimples", 2.5, 1.8, 3.2),
        Setting::count("dimples", "Thumb dimples", 3, 2, 4),
        Setting::length("depth", "Depth of the dimples and the line", 0.6, 0.4, 1.0),
        Setting::length("arrow", "Height of the arrow", 0.8, 0.4, 1.4),
    ],
    build,
};

/// The outlines of the loft: place along the case, half width and height.
const SECTIONS: [[f64; 3]; 5] =
    [[-23.0, 8.0, 6.0], [-14.0, 12.0, 10.0], [-2.0, 13.0, 11.0], [11.0, 12.0, 9.5], [23.0, 8.0, 5.5]];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (dimple, count) = (values.number("dimple")?, values.count("dimples")?);
    let (depth, arrow) = (values.number("depth")?, values.number("arrow")?);

    stage.step("Body", "A loft through five outlines, each a flat floor and one curve over it.");
    let plain = body(&mut stage.shapes)?;
    stage.before("Smooth body", plain.clone())?;

    stage.step("Line and dimples", format!("A slot 1.2 mm wide and {count} thumb dimples before it, {depth} mm deep."));
    let mut marks = vec![rectangle(at(-3.6, -8.0), at(-2.4, 8.0))?];
    let pitch = dimple + 1.2;
    marks.extend((0..count).map(|i| {
        let y = (f64::from(i) - f64::from(count - 1) / 2.0) * pitch;
        circle(at(3.0, y), dimple / 2.0)
    }));
    let done = pressed(stage, &plain, (12.5, 0.0), &marks, depth, Relief::Cut)?;

    stage.step("Arrow", format!("An arrow that points to the back, {arrow} mm high."));
    let head =
        [at(-6.0, 0.0), at(-0.5, -5.0), at(-0.5, -2.0), at(6.0, -2.0), at(6.0, 2.0), at(-0.5, 2.0), at(-0.5, 5.0)];
    let done = pressed(stage, &done, (-6.0, 0.0), &[polygon(&head)?], arrow, Relief::Raised)?;
    stage.show("Remote control", Look::Blue, done)
}

/// One stamp on the free face: every border is an area of its own, seated above this point of the floor.
fn pressed(
    stage: &mut Stage,
    body: &Body,
    (x, y): (f64, f64),
    borders: &[Border],
    height: f64,
    relief: Relief,
) -> Result<Body> {
    let faces = topology(&stage.shapes, body)?.faces;
    let free = |face: &Face| matches!(stage.shapes.surfaces[face.surface as usize], Surface::Spline(_));
    let face = faces.iter().position(free).ok_or_else(|| Error::broken("the face to emboss is missing"))?;
    let surface = &stage.shapes.surfaces[faces[face].surface as usize];
    // The point of the face above the wanted point of the floor, found by walking towards it.
    let mut point = Vec3::new(x, y, 40.0);
    for _ in 0..40 {
        let foot = surface.nearest(point);
        let found = surface.point_and_normal(foot.u, foot.v).0;
        point = Vec3::new(x, y, found.z);
    }
    let foot = surface.nearest(point);
    let face = face as u32;
    let seat = Seat { point: surface.point_and_normal(foot.u, foot.v).0, direction: Vec3::X };
    let areas: Vec<Area> = borders
        .iter()
        .map(|border| Area { place: Frame::WORLD, borders: vec![border.clone()], size: 0.0, centre: Vec3::ZERO })
        .collect();
    let stamp = Stamp::Areas { areas: &areas, height, slope: 0.0 };
    Ok(emboss(&mut stage.shapes, body, &Emboss { face, seat, stamp, relief }, 0.002)?.body)
}

fn body(shapes: &mut Shapes) -> Result<Body> {
    let mut places = Vec::new();
    for [x, w, h] in SECTIONS {
        let place = Frame::new(Vec3::new(x, 0.0, 0.0), Vec3::X, Vec3::Y).ok_or_else(|| Error::broken("a station"))?;
        let points = [at(w, 0.0), at(0.86 * w, 0.66 * h), at(0.0, h), at(-0.86 * w, 0.66 * h), at(-w, 0.0)];
        let curve = Spline::through_with(&points, false, &[None; 5])?;
        let (start, end) = curve.domain();
        let top = Segment { curve: Curve::Spline(curve.into()), start, end };
        places.push((place, vec![border([top, line(at(-w, 0.0), at(w, 0.0))?])]));
    }
    let sections: Vec<Section> = places.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    loft(shapes, &Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true })
}
