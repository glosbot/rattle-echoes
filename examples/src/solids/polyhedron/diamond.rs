// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A round brilliant: 57 facets and the girdle, every one given by its corners.

use super::faceted::{Face, outward, volume};
use crate::draw::{dots, line, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Matrix, Result, Shapes, Vec3, cut, measure, moved,
    solid::{End, PathCorners, Pipe, PipeSection, cone, pipe, torus},
    surface::sew,
    topology,
};
use std::f64::consts::{SQRT_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "diamond",
    name: "Brilliant-cut diamond in a claw ring",
    about: "The classic round brilliant: table, eight star facets, eight kites, sixteen small facets to the girdle and \
            twenty-four below it. Each facet is a face given by its corners, and sewn together they are one solid stone.",
    look_at: "Count the facets on the big stone; the Technical view draws their edges. The frame beside it shows the \
              corners as dots and the sides as wires: that is all the operation was given. Change the angles and watch \
              every facet tilt.",
    variants: &["corners and faces given"],
    settings: &[
        Setting::factor("table", "Width of the table, as a share of the stone", 0.55, 0.45, 0.65),
        Setting::angle("crown", "Slope of the facets above the girdle", 35.0, 28.0, 40.0),
        Setting::angle("pavilion", "Slope of the facets below the girdle", 41.0, 38.0, 45.0),
        Setting::length("girdle", "Thickness of the girdle", 2.0, 1.0, 4.0),
    ],
    build,
};

/// The radius of the stone.
const R: f64 = 40.0;

/// A point at an angle in steps of 22.5 degrees, at a radius and a height.
fn at(step: u32, radius: f64, z: f64) -> Vec3 {
    let angle = TAU * f64::from(step % 16) / 16.0;
    Vec3::new(radius * angle.cos(), radius * angle.sin(), z)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let table = values.number("table")? * R;
    let (up, down) = (values.angle("crown")?.tan(), values.angle("pavilion")?.tan());
    let half = values.number("girdle")? / 2.0;
    let faces = facets(table, up, down, half);

    stage.step(
        "Corners",
        format!(
            "Eight of the table, star points and girdle points around, and the point at the bottom: {} faces.",
            faces.len()
        ),
    );
    let stone = sew(&mut stage.shapes, &faces)?;
    let sizes = measure(&stage.shapes, &stone)?;
    stage.step("Sew", "The faces that share corners close up into one solid stone.");
    stage.proof("Volume of the stone", sizes.volume, "mm³", volume(&faces));
    let count = topology(&stage.shapes, &stone)?.faces.len();
    stage.proof("Faces: table, 56 facets and 16 of the girdle", count as f64, "", 73.0);
    let flat = faces.first().map_or(0.0, |face| table_area(&face[0]));
    stage.proof("Area of the table", flat, "mm²", 2.0 * SQRT_2 * table * table);

    stage.step("Corners and sides", "Beside the ring: the corners as dots and the sides of the faces as thin wires.");
    let beside = Vec3::new(-2.3 * R, 20.0, 0.0);
    let (corners, sides) = skeleton(&mut stage.shapes, &faces, beside)?;
    stage.mark("Corners", corners)?;
    stage.mark("Sides of the faces", sides)?;

    stage.step("Ring", "Four claws on a small collet hold the stone by its girdle; a band goes around the finger.");
    let lean = 4.0_f64.to_radians();
    let tip = Matrix {
        x: Vec3::X,
        y: Vec3::new(0.0, lean.cos(), lean.sin()),
        z: Vec3::new(0.0, -lean.sin(), lean.cos()),
        origin: Vec3::new(R * 0.4, -10.0, 0.0),
    };
    let ring = mount(&mut stage.shapes, &stone, half, down)?;
    let shown = moved(&mut stage.shapes, &stone, &tip)?;
    stage.show("Stone", Look::White, shown)?;
    for (name, look, body) in ring {
        let body = moved(&mut stage.shapes, &body, &tip)?;
        stage.show(name, look, body)?;
    }
    Ok(())
}

/// The table, then the facets above the girdle, the girdle, and the facets below it.
fn facets(table: f64, up: f64, down: f64, half: f64) -> Vec<Face> {
    let top = half + (R - table) * up;
    // The star points lie between the kites, on their planes.
    let star = (table + R) / 2.0;
    let between = (TAU / 16.0).cos();
    let star_z = half + (R - star * between) * up;
    let main = R * 0.45;
    let main_z = -half - (R - main * between) * down;
    let point = Vec3::new(0.0, 0.0, -half - R * down);

    let mut faces: Vec<Face> = vec![vec![(0..8).map(|k| at(2 * k, table, top)).collect()]];
    for k in 0..8 {
        let step = 2 * k;
        let (t, next) = (at(step, table, top), at(step + 2, table, top));
        let (s, before) = (at(step + 1, star, star_z), at(step + 15, star, star_z));
        let (m, m_before) = (at(step + 1, main, main_z), at(step + 15, main, main_z));
        let girdle = |n: u32, z: f64| at(step + n, R, z);
        faces.push(vec![vec![t, next, s]]);
        faces.push(vec![vec![t, before, girdle(0, half), s]]);
        faces.push(vec![vec![s, girdle(0, half), girdle(1, half)]]);
        faces.push(vec![vec![s, girdle(1, half), girdle(2, half)]]);
        faces.push(vec![vec![point, m_before, girdle(0, -half), m]]);
        faces.push(vec![vec![m, girdle(0, -half), girdle(1, -half)]]);
        faces.push(vec![vec![m, girdle(1, -half), girdle(2, -half)]]);
        for n in 0..2 {
            faces.push(vec![vec![girdle(n, -half), girdle(n + 1, -half), girdle(n + 1, half), girdle(n, half)]]);
        }
    }
    let inside = Vec3::new(0.0, 0.0, 0.0);
    faces.into_iter().map(|face| outward(face, inside)).collect()
}

/// The area of the table by its corners.
fn table_area(ring: &[Vec3]) -> f64 {
    let twice: f64 = ring.iter().zip(ring.iter().cycle().skip(1)).map(|(a, b)| a.x * b.y - b.x * a.y).sum();
    (twice / 2.0).abs()
}

/// The corners as dots and the sides of the faces as wires, at another place.
fn skeleton(shapes: &mut Shapes, faces: &[Face], beside: Vec3) -> Result<(Body, Body)> {
    let mut corners: Vec<Vec3> = Vec::new();
    let mut sides: Vec<(Vec3, Vec3)> = Vec::new();
    for face in faces {
        for (a, b) in face[0].iter().zip(face[0].iter().cycle().skip(1)) {
            if !corners.iter().any(|p| (*p - *a).length() < 0.1) {
                corners.push(*a);
            }
            if !sides.iter().any(|(c, d)| (*c - *b).length() < 0.1 && (*d - *a).length() < 0.1) {
                sides.push((*a, *b));
            }
        }
    }
    let points: Vec<Vec3> = corners.iter().map(|p| *p + beside).collect();
    let lines = sides.iter().map(|(a, b)| line(*a + beside, *b + beside)).collect::<Result<Vec<_>>>()?;
    Ok((dots(shapes, &points, 2.4)?, wires(shapes, &lines, 0.5)?))
}

/// The plate under the stone, its claws and the band, each with a seat where the stone is.
fn mount(shapes: &mut Shapes, stone: &Body, half: f64, down: f64) -> Result<Vec<(&'static str, Look, Body)>> {
    let low = -half - R * down * 0.75 - 4.0;
    // A plate under the stone; every claw stands on it, so nothing has to be joined.
    let plate = End { centre: Vec3::new(0.0, 0.0, low - 5.0), radius: R * 0.42 };
    let collet = cone(shapes, plate, End { centre: Vec3::new(0.0, 0.0, low), radius: R * 0.42 })?;
    // The stone is cut out of the plate and the claws, so that each has a real seat for it.
    let collet = cut(shapes, &collet, &[stone])?;
    let mut claws = Vec::new();
    for k in 0..4 {
        // Up from the plate, out below the facets to beside the girdle, then in over the rim.
        let step = 4 * k + 2;
        let foot = at(step, R * 0.3, low);
        let knee = at(step, R + 4.0, -half - 1.0);
        let end = at(step, R * 0.93, half + 5.0);
        let path =
            [line(foot, at(step, R * 0.3, low + 3.0))?, line(at(step, R * 0.3, low + 3.0), knee)?, line(knee, end)?];
        let wire = Pipe {
            path: &path,
            section: PipeSection::Round,
            size: 5.0,
            wall: None,
            corners: PathCorners::Cut,
            part: 1.0,
        };
        let claw = pipe(shapes, &wire)?;
        claws.push(cut(shapes, &claw, &[stone])?);
    }
    // The band hangs below the collet, in the plane across the view.
    let centre = Vec3::new(0.0, 0.0, low - 5.0 - 4.0 - R * 0.95);
    let band = torus(shapes, &Axis { origin: centre, direction: Vec3::Y }, R * 0.95, 4.0)?;
    Ok(vec![
        ("Plate", Look::Aluminium, collet),
        ("Claws", Look::Aluminium, together(&claws)?),
        ("Band", Look::Brass, band),
    ])
}
