// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A carafe: foot, belly and neck of its outline are flowing curves between lines and arcs, turned around its axis.

use crate::draw::{arc, at, block, border, line, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Error, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment, Smooth, blend},
    cut, join, moved,
    solid::{PathCorners, Pipe, PipeSection, Revolve, pipe, revolve},
};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "carafe",
    name: "Carafe with a handle",
    about: "The outline of a carafe is drawn as a flat floor, the arc of the belly and the straight neck. Joining curves \
            flow from one to the next with the same bend, so that light slides over the glass without a break. The \
            outline is turned around the axis. The handle is one curve from the neck to the belly that only goes on in \
            the same direction.",
    look_at: "The copy at the right is cut open, with the outline in orange beside it: floor, arc and neck in the \
              places where the dots are, joining curves between them. Change the pull at the shoulder and at the foot.",
    variants: &["same bend at both ends (G2)", "same direction at both ends (G1)"],
    settings: &[
        Setting::factor("shoulder", "Pull at the shoulder", 1.0, 0.8, 1.4),
        Setting::factor("foot", "Pull at the foot", 0.9, 0.7, 1.1),
        Setting::factor("grip", "Pull of the handle", 1.2, 0.9, 1.5),
        Setting::length("wall", "Thickness of the glass", 2.5, 1.5, 3.5),
    ],
    build,
};

/// The belly: the centre of its arc (radius, height) and its radius; then the neck.
const MIDDLE: (f64, f64) = (8.0, 46.0);
const BELLY: f64 = 46.0;
const NECK: f64 = 17.0;
const NECK_FROM: f64 = 132.0;
const TOP: f64 = 172.0;

fn join_pieces(one: (&Segment, bool), other: (&Segment, bool), smooth: Smooth, pull: f64) -> Result<Segment> {
    let curve = blend(one, other, [smooth; 2], [pull; 2])?;
    let (start, end) = curve.domain();
    Ok(Segment { curve: Curve::Spline(Arc::new(curve)), start, end })
}

/// Floor, foot curve, belly arc, shoulder curve and neck of one side of the glass, upwards: `inside` is how far it lies
/// inside the outer side.
fn side(inside: f64, shoulder: f64, foot: f64) -> Result<[Segment; 5]> {
    let low = if inside > 0.0 { inside + 1.0 } else { 0.0 };
    let floor = line(at(0.0, low), at(14.0, low))?;
    let centre = at(MIDDLE.0, MIDDLE.1);
    let belly = arc(centre, BELLY - inside, -45f64.to_radians(), 15f64.to_radians());
    let neck = line(at(NECK - inside, NECK_FROM), at(NECK - inside, TOP))?;
    let base = join_pieces((&floor, true), (&belly, false), Smooth::Bend, foot)?;
    let up = join_pieces((&belly, true), (&neck, false), Smooth::Bend, shoulder)?;
    Ok([floor, base, belly, up, neck])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (shoulder, foot) = (values.number("shoulder")?, values.number("foot")?);
    let (grip, wall) = (values.number("grip")?, values.number("wall")?);

    stage.step("Outline", "Floor, belly arc and neck, joined by two curves with the same bend (G2), inside and out.");
    let outer = side(0.0, shoulder, foot)?;
    let inner = side(wall, shoulder, foot)?;
    proofs(stage, &outer)?;
    let lip = arc(at(NECK - wall / 2.0, TOP), wall / 2.0, 0.0, PI);
    let axis = line(at(0.0, wall + 1.0), at(0.0, 0.0))?;
    let mut pieces = outer.to_vec();
    pieces.push(lip);
    pieces.extend(inner.iter().rev().map(Segment::reversed));
    pieces.push(axis);
    let thinnest = (0..5).flat_map(|i| (0..=40).map(move |j| (i, j))).map(|(i, j): (usize, i32)| {
        let p = outer[i].curve.point(outer[i].start + (outer[i].end - outer[i].start) * f64::from(j) / 40.0);
        let each = inner.iter().map(|q| (q.curve.point(q.nearest(p)) - p).length());
        each.fold(f64::MAX, f64::min)
    });
    let thinnest = thinnest.fold(f64::MAX, f64::min);
    stage.note("Thinnest glass", thinnest, "mm");

    stage.step("Turn", "The closed outline is turned once around the axis.");
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let step = Revolve {
        place,
        borders: &[border(pieces.clone())],
        axis: Axis { origin: Vec3::ZERO, direction: Vec3::Z },
        start: 0.0,
        end: TAU,
        solid: true,
    };
    let glass = revolve(&mut stage.shapes, &step)?;
    stage.note("Volume of the glass, by its outline", turned(&pieces), "mm³");

    stage.step("Handle", "One curve from the neck to the belly, same direction at both ends (G1), as a round rod.");
    let neck = line(at(NECK - wall / 2.0, 160.0), at(NECK + 5.0, 160.0))?;
    let belly_at = MIDDLE.0 + BELLY - wall / 2.0;
    let end = line(at(belly_at + 6.0, MIDDLE.1), at(belly_at, MIDDLE.1))?;
    let bow = join_pieces((&neck, true), (&end, false), Smooth::Direction, grip)?;
    let upright = Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::ZERO };
    let path = [neck, bow, end];
    let rod =
        Pipe { path: &path, section: PipeSection::Round, size: 9.0, wall: None, corners: PathCorners::Cut, part: 1.0 };
    let handle = pipe(&mut stage.shapes, &rod)?;
    let handle = moved(&mut stage.shapes, &handle, &upright)?;
    let whole = join(&stage.shapes, &[&glass, &handle])?;
    stage.show("Carafe", Look::Clear, whole)?;

    stage.step("Cut open", "A copy of the turned glass without its front half, and its outline beside it.");
    let front = block(&mut stage.shapes, Vec3::new(-80.0, -80.0, -5.0), Vec3::new(80.0, 0.0, 200.0))?;
    let half = cut(&stage.shapes, &glass, &[&front])?;
    let aside = Matrix { origin: Vec3::X * 140.0, ..Matrix::IDENTITY };
    let half = moved(&mut stage.shapes, &half, &aside)?;
    stage.show("Carafe, cut open", Look::Blue, half)?;
    let flat = wires(&mut stage.shapes, &outer, 1.4)?;
    let beside = Matrix { origin: Vec3::X * 215.0, ..upright };
    let flat = moved(&mut stage.shapes, &flat, &beside)?;
    stage.mark("Outline", flat)?;
    let joints = [&outer[1], &outer[3]].map(|c| [c.start_point(), c.end_point()]);
    let joints: Vec<Vec3> = joints.iter().flatten().map(|p| beside.point(*p)).collect();
    let dots = crate::draw::dots(&mut stage.shapes, &joints, 4.0)?;
    stage.mark("Joints", dots)
}

/// Direction and curvature at the four joints of the outer outline, against those of the floor, the arc and the neck.
fn proofs(stage: &mut Stage, outer: &[Segment; 5]) -> Result<()> {
    let [floor, base, belly, up, neck] = outer;
    let joints = [
        ("floor", floor, floor.end, base, base.start, 0.0),
        ("belly below", belly, belly.start, base, base.end, 1.0 / BELLY),
        ("belly above", belly, belly.end, up, up.start, 1.0 / BELLY),
        ("neck", neck, neck.start, up, up.end, 0.0),
    ];
    for (name, one, s, other, t, curvature) in joints {
        let heading = |c: &Segment, t: f64| c.curve.tangent(t).ok_or_else(|| Error::broken("no direction"));
        let gap = (heading(one, s)? - heading(other, t)?).length();
        stage.proof(format!("Change of direction at the {name}"), gap, "", 0.0);
        let [_, d1, d2] = other.curve.derivatives(t);
        let bend = d1.cross(d2).length() / d1.length().powi(3);
        stage.proof(format!("Curvature of the joining curve at the {name}"), bend, "", curvature);
    }
    Ok(())
}

/// The volume that a closed outline sweeps in one turn: pi times the integral of r² dz around it, by Simpson's rule.
fn turned(pieces: &[Segment]) -> f64 {
    let mut sum = 0.0;
    for piece in pieces {
        let step = (piece.end - piece.start) / 400.0;
        for i in 0..=400 {
            let [p, way, _] = piece.curve.derivatives(piece.start + step * f64::from(i));
            let weight = if i == 0 || i == 400 {
                1.0
            } else if i % 2 == 1 {
                4.0
            } else {
                2.0
            };
            sum += weight * p.x * p.x * way.y * step / 3.0;
        }
    }
    PI * sum
}
