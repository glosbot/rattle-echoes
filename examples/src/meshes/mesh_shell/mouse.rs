// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A computer mouse for the printer: a solid mesh gets a wall inside, then openings for the wheel and the drain.

use crate::draw::{arc, line, rod};
use crate::meshes::mesh_boolean::facet::{ball, block, halves, ngon, painted, rings};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::meshes::{
    to_body::flat,
    wall::{Wall, wall},
};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Mesh, Result, Shapes, Vec3, cut, measure, moved,
    solid::{PathCorners, Pipe, PipeSection, pipe},
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "mouse",
    name: "Computer mouse printed hollow",
    about: "The shape of a computer mouse is modelled as one solid mesh of triangles. A wall inside turns it into a shell \
            of even thickness, which prints faster and leaves room for the electronics. A wheel slot and a drain hole \
            underneath open the shell.",
    look_at: "The mouse on the left is cut open: the red section shows the wall, equally thick all around. Change \
              the thickness and see how much weight the hollow saves.",
    variants: &["wall of a given thickness inside or outside a mesh"],
    settings: &[
        Setting::length("wall", "Thickness of the wall", 2.0, 1.2, 4.0),
        Setting::length("drain", "Diameter of the drain hole", 10.0, 6.0, 16.0),
        Setting::length("wheel", "Width of the wheel", 7.0, 5.0, 9.0),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Model", "A solid mouse: a ball of triangles, stretched, high at the palm and flat underneath.");
    let solid = mouse(&mut stage.shapes)?;
    stage.before("Solid mouse", solid.clone())?;

    let thick = values.number("wall")?;
    stage.step("Wall inside", "The skin stays; a second skin runs at the wall thickness inside it.");
    let made = wall(&solid.mesh, &Wall::inside(thick, 0.15))?;
    let shell = flat(&mut stage.shapes, &made.mesh, 1e-6)?;
    let full = measure(&stage.shapes, &solid)?.volume;
    let left = measure(&stage.shapes, &shell)?.volume;
    let inner = made.inner.ok_or_else(|| Error::broken("no skin inside"))?;
    stage.note("Thinnest place of the wall", inner[0], "mm");
    stage.note("Thickest place of the wall", inner[1], "mm");
    stage.note("Hollows", made.hollows as f64, "");
    // PLA weighs 1.24 g per cubic centimetre.
    stage.note("Weight solid", full * 1.24e-3, "g");
    stage.note("Weight saved", (full - left) * 1.24e-3, "g");
    // The triangles below the step are the mouse that went in.
    stage.proof("Outer skin is the mouse as it was", outer_volume(&made.mesh, made.step), "mm³", full);

    stage.step("Openings", "A slot for the wheel is cut into the top and a drain hole into the bottom.");
    let wide = values.number("wheel")?;
    let low = Vec3::new(13.0, -wide / 2.0 - 1.0, 14.0);
    let slot = block(&mut stage.shapes, low, Vec3::new(33.0, wide / 2.0 + 1.0, 50.0))?;
    let r = values.number("drain")? / 2.0;
    let ring = |z: f64| ngon(Vec3::new(-20.0, 0.0, z), r, 24, PI / 24.0);
    let drain = rings(&mut stage.shapes, &[ring(-20.0), ring(-2.0)])?;
    let open = cut(&stage.shapes, &shell, &[&slot, &drain])?;
    stage.show("Mouse shell", Look::White, open.clone())?;

    stage.step("Wheel and cable", "A wheel on an axle that sits in the side walls, and a short cable at the front.");
    let shapes = &mut stage.shapes;
    let disc = |y: f64, r: f64| ngon(Vec3::Z * y, r, 24, 0.0);
    let wheel = rings(shapes, &[disc(-wide / 2.0, 9.0), disc(wide / 2.0, 9.0)])?;
    // Made upright, then turned about x so that the axle runs across the mouse.
    let seat = Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::new(23.0, 0.0, 24.0) };
    let wheel = moved(shapes, &wheel, &seat)?;
    // Each end of the axle stops just under the outer skin, so it sits in the wall and does not show.
    let [near, far] = [-1.0, 1.0].map(|side| side * (skin(&solid.mesh, side, 23.0, 25.2) - 0.2));
    let axle = rod(shapes, Vec3::new(23.0, near, 24.0), Vec3::new(23.0, far, 24.0), 1.2)?;
    // The cable leaves the nose and curls away to the side.
    let straight = line(Vec3::new(53.6, 0.0, 0.0), Vec3::new(68.0, 0.0, 0.0))?;
    let curl = arc(Vec3::new(68.0, 16.0, 0.0), 16.0, -FRAC_PI_2, FRAC_PI_2 * 1.6);
    let cable = pipe(
        shapes,
        &Pipe {
            path: &[straight, curl],
            section: PipeSection::Round,
            size: 4.4,
            wall: None,
            corners: PathCorners::Cut,
            part: 1.0,
        },
    )?;
    stage.show("Wheel", Look::Black, wheel)?;
    stage.show("Axle", Look::Steel, axle)?;
    stage.show("Cable", Look::Black, cable)?;

    stage.step("Cut open", "A copy without its front half shows the wall and the hollow.");
    let plane = Frame { origin: Vec3::ZERO, x: Vec3::Z, y: Vec3::X, z: Vec3::Y };
    let [_, back] = halves(&mut stage.shapes, &open, &plane)?;
    let back = moved(&mut stage.shapes, &back, &Matrix { origin: Vec3::X * -130.0, ..Matrix::IDENTITY })?;
    let section = |m: Vec3, n: Vec3| n.y < -0.999 && m.y.abs() < 1e-6;
    stage.show("Section of the wall", Look::Red, painted(&back, section))?;
    stage.show("Cut open", Look::White, painted(&back, |m, n| !section(m, n)))
}

/// How far the skin of a mesh lies from the middle plane at a place, to one side.
fn skin(mesh: &Mesh, side: f64, x: f64, z: f64) -> f64 {
    let mut far = 0.0f64;
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| mesh.points[i as usize]);
        let cross = |p: Vec3, q: Vec3| (q.x - p.x) * (z - p.z) - (q.z - p.z) * (x - p.x);
        let parts = [cross(b, c), cross(c, a), cross(a, b)];
        let sum: f64 = parts.iter().sum();
        if sum.abs() > 1e-9 && parts.iter().all(|part| part * sum >= 0.0) {
            far = far.max(side * (parts[0] * a.y + parts[1] * b.y + parts[2] * c.y) / sum);
        }
    }
    far
}

/// Volume inside the triangles that the wall left as they were.
fn outer_volume(mesh: &Mesh, step: u32) -> f64 {
    let six = mesh.triangles.iter().zip(&mesh.surfaces).filter(|(_, s)| **s < step).map(|(t, _)| {
        let [a, b, c] = t.map(|i| mesh.points[i as usize]);
        a.dot(b.cross(c))
    });
    six.sum::<f64>() / 6.0
}

/// 55 mm long to each side; narrower and lower towards the front, flat underneath.
fn mouse(shapes: &mut Shapes) -> Result<Body> {
    let mut ball = ball(shapes, Vec3::ZERO, 3, |_| 1.0)?;
    for p in &mut ball.mesh.points {
        let q = *p;
        let height = if q.z > 0.0 { 34.0 * (1.0 - 0.2 * q.x) } else { 9.0 };
        *p = Vec3::new(55.0 * q.x, 30.0 * q.y * (1.0 - 0.12 * q.x), height * q.z);
    }
    flat(shapes, &ball.mesh, 1e-6)
}
