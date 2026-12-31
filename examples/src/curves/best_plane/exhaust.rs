// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bent exhaust pipe that is only a solid: its middle line gives the bending table, the flanges and the heat wrap.

use crate::draw::{circle, dots, line, raise, round_hole, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Error, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment},
    helpers::{centre_of_curve, middle_line, plane_across},
    hole::{Depth, Hole, hole},
    measure, moved,
    solid::{PathCorners, Pipe, PipeSection, pipe},
    surface::Surface,
    topology, turn,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "exhaust",
    name: "Exhaust pipe, read back",
    about: "A bent pipe comes as a finished solid, as from a file without history. Its middle line is found as straight \
            pieces and arcs, which give the bending table. Flanges are set across its ends and a heat wrap is run \
            along the line, over both bends.",
    look_at: "Behind the pipe lies the line that was found in it, with a ball at every joint and at the centre of every \
              bend. Change the angles, the radius or the turn of the second bend and read the notes.",
    variants: &["middle line of a body that looks like a pipe"],
    settings: &[
        Setting::angle("first", "First bend", 55.0, 30.0, 90.0),
        Setting::angle("second", "Second bend", 45.0, 30.0, 90.0),
        Setting::angle("twist", "Second bend turned around the pipe by", 120.0, 0.0, 180.0),
        Setting::length("radius", "Radius of the bends", 35.0, 28.0, 50.0),
    ],
    build,
};

/// Outer radius and wall of the pipe.
const PIPE: f64 = 10.0;
const WALL: f64 = 1.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (first, second) = (values.angle("first")?, values.angle("second")?);
    let (twist, radius) = (values.angle("twist")?, values.number("radius")?);

    stage.step("Finished pipe", "The solid as it came: 20 mm outside, 1.5 mm wall, two bends.");
    let made = tube(stage, &drawn(first, second, twist, radius)?, 2.0 * PIPE, WALL)?;
    stage.show("Exhaust pipe", Look::Steel, made.clone())?;

    stage.step("Middle line", "Found from the solid alone, from one flat end to the other.");
    let parts = topology(&stage.shapes, &made)?;
    let ends: Vec<u32> = (0..)
        .zip(&parts.faces)
        .filter(|(_, face)| matches!(stage.shapes.surfaces[face.surface as usize], Surface::Plane { .. }))
        .map(|(number, _)| number)
        .collect();
    let [one, two] = ends[..] else { return Err(Error::broken("a pipe with other than two flat ends")) };
    let (found, _) = middle_line(&stage.shapes, &made, &parts, [one, two])?;
    let long: f64 = found.iter().map(Segment::length).sum();
    let section = PI * (PIPE * PIPE - (PIPE - WALL) * (PIPE - WALL));
    stage.proof("Length of the middle line", long, "mm", measure(&stage.shapes, &made)?.volume / section);
    stage.proof("Pieces of the line", found.len() as f64, "", 5.0);
    let (mut centres, mut axes) = (Vec::new(), Vec::new());
    let mut bends = Vec::new();
    for piece in &found {
        match &piece.curve {
            Curve::Circle { frame, radius: found_radius } => {
                let number = bends.len() + 1;
                let angle = piece.length() / found_radius;
                stage.proof(format!("Bend {number}, radius"), *found_radius, "mm", radius);
                let asked = if number == 1 { first } else { second };
                stage.proof(format!("Bend {number}, angle"), angle.to_degrees(), "deg", asked.to_degrees());
                bends.push(frame.z * (piece.end - piece.start).signum());
                let centre = centre_of_curve(&piece.curve)?;
                centres.push(centre);
                axes.push(line(centre, piece.start_point())?);
                axes.push(line(centre, piece.end_point())?);
            }
            _ => stage.note("Straight piece", piece.length(), "mm"),
        }
    }
    if let [a, b] = bends[..] {
        let turned = a.dot(b).clamp(-1.0, 1.0).acos();
        stage.proof("Turn between the bend planes", turned.to_degrees(), "deg", twist.to_degrees());
    }

    stage.step("Flanges", "A flange across each end of the line, with four holes.");
    for (name, distance, back) in [("First flange", 0.0, true), ("Last flange", long, false)] {
        let across = plane_across(&found, distance)?;
        let start = if back { across.origin - across.z * 7.0 } else { across.origin };
        let on = Frame { origin: start, ..across };
        let rings = [circle(Vec3::ZERO, 22.0), round_hole(Vec3::ZERO, PIPE - WALL)];
        let plain = raise(&mut stage.shapes, &on, &rings, 7.0)?;
        let faces = topology(&stage.shapes, &plain)?;
        let spots: Vec<Axis> = (0..4)
            .map(|k| {
                let a = TAU * (f64::from(k) + 0.5) / 4.0;
                let origin = on.point(Vec3::new(16.0 * a.cos(), 16.0 * a.sin(), 7.0));
                Axis { origin, direction: -on.z }
            })
            .collect();
        let drilled = hole(&mut stage.shapes, &plain, &faces, &spots, &Hole::new(5.0, Depth::Through))?;
        stage.show(name, Look::Black, drilled)?;
    }

    stage.step("Heat wrap", "A clear wrap, 4 mm thick, along three pieces of the found line: bend, straight, bend.");
    let middle = found.get(1..4).ok_or_else(|| Error::broken("the line has too few pieces"))?;
    let wrap = tube(stage, middle, 2.0 * PIPE + 8.0, 4.0)?;
    stage.show("Heat wrap", Look::Clear, wrap)?;

    stage.step("Bending drawing", "The found line beside the pipe, with its joints and the centres of its bends.");
    let shift = Matrix { origin: Vec3::Y * 80.0, ..Matrix::IDENTITY };
    let wire = wires(&mut stage.shapes, &found, 3.0)?;
    let wire = moved(&mut stage.shapes, &wire, &shift)?;
    stage.show("Middle line found", Look::Red, wire)?;
    let mut joints: Vec<Vec3> = found.iter().map(Segment::start_point).collect();
    joints.extend(found.last().map(Segment::end_point));
    joints.extend(&centres);
    let balls = dots(&mut stage.shapes, &joints.iter().map(|p| shift.point(*p)).collect::<Vec<_>>(), 6.0)?;
    let radii = wires(&mut stage.shapes, &axes, 1.0)?;
    let radii = moved(&mut stage.shapes, &radii, &shift)?;
    stage.mark("Joints and centres", balls)?;
    stage.mark("Radii of the bends", radii)
}

/// The path with which the pipe was made: straight, bend, straight, bend, straight.
fn drawn(first: f64, second: f64, twist: f64, radius: f64) -> Result<Vec<Segment>> {
    let mut path = vec![line(Vec3::ZERO, Vec3::X * 40.0)?];
    let (mut at, mut way, mut up) = (Vec3::X * 40.0, Vec3::X, Vec3::Z);
    for (angle, around, straight) in [(first, 0.0, 45.0), (second, twist, 35.0)] {
        let side = turn(&Axis { origin: Vec3::ZERO, direction: way }, around)?.vector(up);
        let centre = at + side * radius;
        let frame = Frame::new(centre, way.cross(side), -side).ok_or_else(|| Error::broken("no bend"))?;
        let bend = Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: angle };
        at = bend.end_point();
        (way, up) = (way * angle.cos() + side * angle.sin(), side * angle.cos() - way * angle.sin());
        path.push(bend);
        path.push(line(at, at + way * straight)?);
        at = at + way * straight;
    }
    Ok(path)
}

fn tube(stage: &mut Stage, path: &[Segment], size: f64, wall: f64) -> Result<echoes_kernel::Body> {
    let step = Pipe { path, section: PipeSection::Round, size, wall: Some(wall), corners: PathCorners::Cut, part: 1.0 };
    pipe(&mut stage.shapes, &step)
}
