// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An oil tank: ports placed with planes that touch its round faces, and its axes and centres.

use crate::draw::{arc, border, circle, dots, line, raise, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Vec3,
    curve::Curve,
    cut,
    helpers::{axis_of, axis_square_to, centre_of, centre_of_curve, plane_beside, touching, touching_at_angle},
    join, moved,
    solid::{Revolve, half_space, revolve, torus},
    surface::Surface,
    topology,
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "oil_tank",
    name: "Oil tank with its ports",
    about: "A welded tank of a cone, a shell and a dome. A plane that touches the shell at an angle carries the filler \
            port, one that touches the cone the drain, and one that touches the dome at a point the breather nozzle. \
            The axes of its round faces and the centres of dome, ring and flange are found from the faces.",
    look_at: "The tank is cut open beside the whole one. Turn the filler port around the shell, tilt the nozzle over \
              the dome, or move the stiffening ring: every port stands square to the wall where it sits.",
    variants: &[
        "plane touching a round face, at an angle or at a point",
        "axis of a cylinder, cone or ring",
        "point at a corner, where two edges, three planes, or an edge and a plane meet; centre of a circle, ball or ring",
    ],
    settings: &[
        Setting::angle("around", "Filler port, angle around the shell", 0.0, -50.0, 50.0),
        Setting::length("height", "Height of the filler port", 68.0, 62.0, 75.0),
        Setting::angle("tilt", "Nozzle, tilt from the top of the dome", 22.0, 0.0, 28.0),
        Setting::length("ring", "Height of the stiffening ring", 112.0, 100.0, 118.0),
    ],
    build,
};

/// Radius of the shell, of the dome, and the thickness of the wall.
const SHELL: f64 = 55.0;
const DOME: f64 = 80.0;
const WALL: f64 = 3.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (around, height) = (values.angle("around")?, values.number("height")?);
    let (tilt, ring_at) = (values.angle("tilt")?, values.number("ring")?);

    stage
        .step("Tank", "The wall of a cone, a cylinder and a dome, 3 mm thick, drawn as one outline and turned around.");
    let hollow = vessel(stage)?;
    let parts = topology(&stage.shapes, &hollow)?;
    let surfaces: Vec<Surface> =
        parts.faces.iter().map(|face| stage.shapes.surfaces[face.surface as usize].clone()).collect();
    // The outer faces: the ones that go through the outline at these places
    let outer = |p: Vec3| {
        let through = |surface: &&Surface| surface.nearest(p).distance.abs() < 1e-6;
        surfaces.iter().find(through).ok_or_else(|| Error::broken("a face of the tank is missing"))
    };
    let barrel = outer(Vec3::new(SHELL, 0.0, 90.0))?;
    let funnel = outer(Vec3::new((22.0 + SHELL) / 2.0, 0.0, 20.0))?;
    let lid = outer(Vec3::new(0.0, 0.0, 135.0 - (DOME * DOME - SHELL * SHELL).sqrt() + DOME))?;

    stage.step("Ring", "A stiffening ring of 8 mm that lies around the shell.");
    let ring = torus(&mut stage.shapes, &Axis { origin: Vec3::Z * ring_at, direction: Vec3::Z }, SHELL + 4.0, 4.0)?;
    let tube = topology(&stage.shapes, &ring)?.faces.first().map(|face| face.surface as usize);
    let tube = stage.shapes.surfaces[tube.ok_or_else(|| Error::broken("a ring without a face"))?].clone();

    stage.step("Axes", "The axis of the cylinder, of the cone and of the ring are one line.");
    let axes = [axis_of(barrel)?, axis_of(funnel)?, axis_of(&tube)?];
    for (name, axis) in ["cylinder", "cone", "ring"].iter().zip(&axes) {
        let off = axis.direction.cross(Vec3::Z).length() + axis.origin.x.hypot(axis.origin.y);
        stage.proof(format!("Axis of the {name} beside the upright line"), off, "mm", 0.0);
    }
    let middle = wires(&mut stage.shapes, &[line(Vec3::Z * -15.0, Vec3::Z * 190.0)?], 1.4)?;
    stage.mark("Common axis", middle)?;

    stage.step("Filler port", "A boss on the plane that touches the shell at this angle.");
    let turn = axes[0].direction.z.signum();
    let touch = touching_at_angle(barrel, Vec3::X, around * turn)?;
    let port = Frame { origin: touch.origin + Vec3::Z * (height - touch.origin.z), ..touch };
    let (filler_boss, filler) = boss(stage, &port, 13.0, 8.0)?;

    stage.step("Drain", "A smaller boss on the plane that touches the cone, opposite the filler.");
    let touch = touching_at_angle(funnel, Vec3::X, (around + PI) * turn)?;
    let up = if touch.y.z > 0.0 { touch.y } else { -touch.y };
    let drain = Frame { origin: touch.origin + up * ((20.0 - touch.origin.z) / up.z), ..touch };
    let (drain_boss, outlet) = boss(stage, &drain, 9.0, 7.0)?;

    stage.step("Breather nozzle", "A nozzle with a flange on the plane that touches the dome at a point.");
    let centre = centre_of(lid)?;
    let azimuth = around + PI;
    let point = centre + Vec3::new(tilt.sin() * azimuth.cos(), tilt.sin() * azimuth.sin(), tilt.cos()) * 200.0;
    let touch = touching(lid, point)?;
    stage.proof("Point where the plane touches, from the centre", (touch.origin - centre).length(), "mm", DOME);
    let base = plane_beside(&touch, -6.0)?;
    let neck = raise(&mut stage.shapes, &base, &[circle(Vec3::ZERO, 12.0)], 30.0)?;
    let top = plane_beside(&touch, 24.0)?;
    let flange = raise(&mut stage.shapes, &top, &[circle(Vec3::ZERO, 20.0)], 6.0)?;
    let mouth = plane_beside(&touch, 30.0)?;
    stage.step("Weld and drill", "All ports are joined to the tank at once, and the three bores are cut at once.");
    let tank = join(&stage.shapes, &[&hollow, &filler_boss, &drain_boss, &neck, &flange])?;
    let mut drills = Vec::new(); // each from a mouth to a little behind the inner end of its boss
    let bores = [(filler, port.z, 16.0, 15.0), (outlet, drain.z, 15.0, 8.0), (mouth.origin, touch.z, 38.0, 16.0)];
    for (top, out, depth, bore) in bores {
        drills.push(rod(&mut stage.shapes, top + out, top - out * depth, bore / 2.0)?);
    }
    let tank = cut(&stage.shapes, &tank, &drills.iter().collect::<Vec<_>>())?;
    let normal: Axis = axis_square_to(lid, point)?;
    let off = (centre - normal.origin).cross(normal.direction).length();
    stage.proof("Axis of the nozzle beside the centre of the dome", off, "mm", 0.0);

    stage.step("Centres", "The centre of the dome, of the ring, and of the circle around the flange.");
    let ring_centre = centre_of(&tube)?;
    stage.proof("Height of the centre of the ring", ring_centre.z, "mm", ring_at);
    let faces = topology(&stage.shapes, &tank)?;
    let rim = faces.edges.iter().find(|edge| match &edge.curve.curve {
        Curve::Circle { radius, .. } => (radius - 20.0).abs() < 1e-6 && (centre_off(&edge.curve.curve, &mouth)) < 1.0,
        _ => false,
    });
    let rim = rim.ok_or_else(|| Error::broken("the flange has no rim"))?;
    let rim_centre = centre_of_curve(&rim.curve.curve)?;
    stage.proof("Centre of the flange rim beside the drill", (rim_centre - mouth.origin).length(), "mm", 0.0);
    let aside = Vec3::new(175.0, 0.0, 0.0);
    let centres = [centre, ring_centre, rim_centre];
    let both: Vec<Vec3> = centres.iter().copied().chain(centres.iter().map(|p| *p + aside)).collect();
    let balls = dots(&mut stage.shapes, &both, 7.0)?;
    stage.mark("Centres", balls)?;
    let long = wires(
        &mut stage.shapes,
        &[
            line(centre, mouth.origin + touch.z * 16.0)?,
            line(filler - port.z * 25.0, filler + port.z * 20.0)?,
            line(outlet - drain.z * 22.0, outlet + drain.z * 18.0)?,
        ],
        1.2,
    )?;
    stage.mark("Axes of the ports", long)?;

    stage.step("Cut open", "The tank cut along its axis and the filler port, beside the whole one.");
    let side = Vec3::new(-around.sin(), around.cos(), 0.0);
    let knife = Frame::new(Vec3::ZERO, side, Vec3::Z).ok_or_else(|| Error::broken("no knife"))?;
    let front = half_space(&mut stage.shapes, &knife, &[&tank])?;
    let half = cut(&stage.shapes, &tank, &[&front])?;
    let half_ring = cut(&stage.shapes, &ring, &[&front])?;
    let half_ring = moved(&mut stage.shapes, &half_ring, &Matrix { origin: aside, ..Matrix::IDENTITY })?;
    stage.show("Ring, cut open", Look::Black, half_ring)?;
    stage.show("Stiffening ring", Look::Black, ring)?;
    let aside = Matrix { origin: aside, ..Matrix::IDENTITY };
    let half = moved(&mut stage.shapes, &half, &aside)?;
    stage.show("Tank", Look::Aluminium, tank)?;
    stage.show("Tank, cut open", Look::Blue, half)
}

fn centre_off(curve: &Curve, place: &Frame) -> f64 {
    centre_of_curve(curve).map_or(f64::INFINITY, |centre| (centre - place.origin).length())
}

/// The wall of the tank: its outline on one side of the axis, turned once around.
fn vessel(stage: &mut Stage) -> Result<Body> {
    let flat = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let at = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    // The centre of the dome, and the inner wall: the cone moved in by the thickness
    let low = 135.0 - (DOME * DOME - SHELL * SHELL).sqrt();
    let slope = at(SHELL - 22.0, 40.0) * (1.0 / (SHELL - 22.0).hypot(40.0));
    let start = at(22.0, 0.0) + at(-slope.y, slope.x) * WALL;
    let on_cone = |t: f64| start + slope * t;
    let bottom = on_cone((WALL - start.y) / slope.y);
    let knee = on_cone((SHELL - WALL - start.x) / slope.x);
    let inner = DOME - WALL;
    let shoulder = at(SHELL - WALL, low + (inner * inner - (SHELL - WALL).powi(2)).sqrt());
    let outline = border([
        line(at(0.0, 0.0), at(22.0, 0.0))?,
        line(at(22.0, 0.0), at(SHELL, 40.0))?,
        line(at(SHELL, 40.0), at(SHELL, 135.0))?,
        arc(at(0.0, low), DOME, (135.0 - low).atan2(SHELL), FRAC_PI_2),
        line(at(0.0, low + DOME), at(0.0, low + inner))?,
        arc(at(0.0, low), inner, FRAC_PI_2, (shoulder.y - low).atan2(shoulder.x)),
        line(shoulder, knee)?,
        line(knee, bottom)?,
        line(bottom, at(0.0, WALL))?,
        line(at(0.0, WALL), at(0.0, 0.0))?,
    ]);
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let step = Revolve { place: flat, borders: &[outline], axis, start: 0.0, end: TAU, solid: true };
    revolve(&mut stage.shapes, &step)
}

/// A boss that stands on a touching plane. Gives it and the point of its axis at its top; the axis is that of its round
/// face.
fn boss(stage: &mut Stage, on: &Frame, radius: f64, out: f64) -> Result<(Body, Vec3)> {
    let base = plane_beside(on, -6.0)?;
    let lump = raise(&mut stage.shapes, &base, &[circle(Vec3::ZERO, radius)], 6.0 + out)?;
    let parts = topology(&stage.shapes, &lump)?;
    let mut round = parts.faces.iter().map(|face| &stage.shapes.surfaces[face.surface as usize]);
    let round = round.find(|s| matches!(s, Surface::Cylinder { .. }));
    let axis = axis_of(round.ok_or_else(|| Error::broken("a boss without a round face"))?)?;
    stage.proof("Axis of the boss beside the normal of the plane", axis.direction.cross(on.z).length(), "", 0.0);
    Ok((lump, on.origin + on.z * out))
}
