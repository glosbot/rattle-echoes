// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A padded case for a flask: the wall lies outside the mesh, cut into two halves.

use crate::meshes::mesh_boolean::facet::{halves, ngon, painted, rings};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::meshes::{
    to_body::flat,
    wall::{Corners, Wall, wall},
};
use echoes_kernel::{Error, Frame, Matrix, Result, Vec2, Vec3, measure, moved};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "case",
    name: "Padded case for a flask",
    about: "A glass flask travels in a foam case that follows its shape. The mesh of the flask gets a wall outside, \
            which leaves a hollow exactly as large as the flask, and a plane through its axis makes two halves. \
            The outer edges are round or sharp.",
    look_at: "The flask lies in the lower half; the upper half lies beside it and shows the hollow that fits over it. \
              The red sections show the even thickness. Switch the corners to see round or sharp edges.",
    variants: &["wall of a given thickness inside or outside a mesh"],
    settings: &[
        Setting::length("padding", "Thickness of the foam", 6.0, 4.0, 10.0),
        Setting::switch("sharp", "Sharp outer corners", false),
        Setting::count("sides", "Facets around the flask", 20, 12, 32),
    ],
    build,
};

/// The flask in half section, upwards: (distance of the flat sides from the axis, height).
const PROFILE: [(f64, f64); 8] =
    [(0.0, 0.0), (22.0, 0.0), (22.0, 58.0), (9.0, 73.0), (9.0, 90.0), (11.5, 95.0), (11.5, 104.0), (0.0, 104.0)];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (thick, sharp, sides) = (values.number("padding")?, values.is_on("sharp")?, values.count("sides")?);
    stage.step("Flask", "A flask of flat triangles: body, shoulder, neck and cap.");
    let n = f64::from(sides);
    let ring = |&(a, z): &(f64, f64)| ngon(Vec3::Z * z, a / (PI / n).cos(), sides, PI / n);
    let outline: Vec<_> = PROFILE[1..PROFILE.len() - 1].iter().map(ring).collect();
    let flask = rings(&mut stage.shapes, &outline)?;
    stage.before("Flask alone", flask.clone())?;

    stage.step("Wall outside", "A second skin runs around the flask at the thickness of the foam.");
    let corners = if sharp { Corners::Sharp } else { Corners::Round };
    let made = wall(&flask.mesh, &Wall::outside(thick, corners, 0.2))?;
    let case = flat(&mut stage.shapes, &made.mesh, 1e-6)?;
    let [inside, foam] = [&flask, &case].map(|body| measure(&stage.shapes, body).map(|s| s.volume));
    let (inside, foam) = (inside?, foam?);
    let outer = made.outer.ok_or_else(|| Error::broken("no skin outside"))?;
    stage.note("Thinnest place of the foam", outer[0], "mm");
    stage.note("Farthest place of the outer skin", outer[1], "mm");
    stage.note("Volume of the flask", inside, "mm³");
    if sharp {
        // Flat sides moved out and met again are a body of the same kind, with a mitred outline.
        let expected = n * (PI / n).tan() * (squares(&mitred(thick)) - squares(&points()));
        stage.proof("Foam between the two mitred outlines", foam, "mm³", expected);
    } else {
        stage.note("Foam", foam, "mm³");
    }

    stage.step("Two halves", "A plane through the axis of the flask halves the case.");
    // The flask is laid along x, so that the case lies on the table.
    let lay = Matrix { x: -Vec3::Z, y: Vec3::Y, z: Vec3::X, origin: Vec3::X * -52.0 };
    let laid = moved(&mut stage.shapes, &case, &lay)?;
    let flask = moved(&mut stage.shapes, &flask, &lay)?;
    let [lower, upper] = halves(&mut stage.shapes, &laid, &Frame::WORLD)?;
    for half in [&lower, &upper] {
        half.mesh.check().map_err(Error::broken)?;
    }
    let [low, high] = [&lower, &upper].map(|body| measure(&stage.shapes, body).map(|s| s.volume));
    stage.proof("Both halves", low? + high?, "mm³", foam);

    stage.step("Open", "The upper half is turned over and laid beside the lower one, with the flask in its bed.");
    let section = |m: Vec3, n: Vec3| n.z.abs() > 0.999 && m.z.abs() < 1e-6;
    stage.show("Lower half", Look::Black, painted(&lower, |m, n| !section(m, n)))?;
    stage.show("Section, lower", Look::Red, painted(&lower, section))?;
    stage.show("Flask", Look::Green, flask)?;
    let over = Matrix { x: Vec3::X, y: -Vec3::Y, z: -Vec3::Z, origin: Vec3::Y * (2.0 * (22.0 + thick) + 14.0) };
    let upper = moved(&mut stage.shapes, &upper, &over)?;
    stage.show("Upper half", Look::Grey, painted(&upper, |m, n| !section(m, n)))?;
    stage.show("Section, upper", Look::Red, painted(&upper, section))
}

fn points() -> Vec<Vec2> {
    PROFILE.iter().map(|&(a, z)| Vec2::new(a, z)).collect()
}

/// The outline of the flask with every side moved out by the distance and neighbours met again; the ends stay on the axis.
fn mitred(by: f64) -> Vec<Vec2> {
    let points = points();
    let sides: Vec<(Vec2, Vec2)> = points
        .windows(2)
        .map(|ends| {
            let way = ends[1] - ends[0];
            let out = Vec2::new(way.y, -way.x) * (1.0 / way.length());
            (ends[0] + out * by, way)
        })
        .collect();
    let meet = |(p, u): (Vec2, Vec2), (q, v): (Vec2, Vec2)| {
        let turn = u.x * v.y - u.y * v.x;
        let along = ((q - p).x * v.y - (q - p).y * v.x) / turn;
        p + u * along
    };
    let mut made = vec![Vec2::new(0.0, -by)];
    made.extend(sides.windows(2).map(|pair| meet(pair[0], pair[1])));
    made.push(Vec2::new(0.0, points[points.len() - 1].y + by));
    made
}

/// The integral of the square of the distance over the height, along an outline that goes upwards.
fn squares(outline: &[Vec2]) -> f64 {
    let part = |e: &[Vec2]| (e[1].y - e[0].y) * (e[0].x * e[0].x + e[0].x * e[1].x + e[1].x * e[1].x) / 3.0;
    outline.windows(2).map(part).sum()
}
