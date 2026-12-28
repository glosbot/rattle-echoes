// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A geodesic glass house: an octahedron split into triangles, pushed out to a ball, every strut a face by its corners.

use super::faceted::{Face, outward, volume};
use crate::draw::{block, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Result, Shapes, Vec3, measure, surface::sew};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "dome",
    name: "Geodesic glass house",
    about: "A dome of triangles on a ring. The whole frame is one sewn solid: every triangle is a face with a triangle \
            hole, once outside and once inside, and narrow faces line the holes. The panes and the plants are sewn too.",
    look_at: "Look through the panes at the plants; one pane is left out as a door, behind the red mat. Change how \
              finely the dome is divided, and every corner is worked out anew.",
    variants: &["corners and faces given"],
    settings: &[
        Setting::count("divide", "Triangles along each edge", 3, 2, 5),
        Setting::length("radius", "Radius of the dome", 200.0, 150.0, 250.0),
        Setting::factor("strut", "Width of the struts, as a share of a triangle", 0.15, 0.1, 0.3),
        Setting::length("depth", "Depth of the frame", 8.0, 4.0, 14.0),
    ],
    build,
};

type Triangle = [Vec3; 3];
const AXES: [Vec3; 4] = [Vec3::X, Vec3::Y, Vec3 { x: -1.0, y: 0.0, z: 0.0 }, Vec3 { x: 0.0, y: -1.0, z: 0.0 }];

/// The four upper faces of an octahedron, split into `divide` rows of triangles and pushed out to the ball.
fn triangles(divide: u32, radius: f64) -> Vec<Triangle> {
    let n = f64::from(divide);
    let mut all = Vec::new();
    for (a, b) in AXES.iter().zip(AXES.iter().cycle().skip(1)) {
        let point = |i: u32, j: u32| {
            let p = *a * (f64::from(divide - i - j) / n) + *b * (f64::from(i) / n) + Vec3::Z * (f64::from(j) / n);
            p * (radius / p.length())
        };
        for i in 0..divide {
            for j in 0..divide - i {
                all.push([point(i, j), point(i + 1, j), point(i, j + 1)]);
                if i + j + 1 < divide {
                    all.push([point(i + 1, j), point(i + 1, j + 1), point(i, j + 1)]);
                }
            }
        }
    }
    all
}

fn middle(t: &Triangle) -> Vec3 {
    (t[0] + t[1] + t[2]) * (1.0 / 3.0)
}

fn shrunk(t: &Triangle, by: f64) -> Triangle {
    let m = middle(t);
    t.map(|p| m + (p - m) * by)
}

/// The faces of the frame: outside, inside, around every hole and along the foot.
fn frame(all: &[Triangle], open: f64, inner: f64) -> Vec<Face> {
    let mut faces = Vec::new();
    for t in all {
        let hole = shrunk(t, open);
        let m = middle(t);
        faces.push(outward(vec![t.to_vec(), hole.to_vec()], Vec3::ZERO));
        let (t_in, hole_in) = (t.map(|p| p * inner), hole.map(|p| p * inner));
        faces.push(outward(vec![t_in.to_vec(), hole_in.to_vec()], m * (2.0 * inner)));
        for k in 0..3 {
            let next = (k + 1) % 3;
            let (a, b) = (hole[k], hole[next]);
            let beside = (t[k] + t[next]) * (0.25 * (1.0 + inner));
            faces.push(outward(vec![vec![a, b, b * inner, a * inner]], beside));
            let (a, b) = (t[k], t[next]);
            if a.z.abs() < 1e-9 && b.z.abs() < 1e-9 {
                faces.push(outward(vec![vec![a, b, b * inner, a * inner]], m * (0.5 * (1.0 + inner))));
            }
        }
    }
    faces
}

/// A pane: a flat triangular plate inside its hole.
fn pane(shapes: &mut Shapes, t: &Triangle, open: f64, inner: f64) -> Result<Body> {
    let glass = shrunk(t, open * 0.97);
    let depth = 1.0 - inner;
    let (out, deep) = (glass.map(|p| p * (1.0 - 0.3 * depth)), glass.map(|p| p * (1.0 - 0.6 * depth)));
    let centre = middle(t) * (1.0 - 0.45 * depth);
    let mut faces = vec![outward(vec![out.to_vec()], centre), outward(vec![deep.to_vec()], centre)];
    for k in 0..3 {
        let next = (k + 1) % 3;
        faces.push(outward(vec![vec![out[k], out[next], deep[next], deep[k]]], centre));
    }
    sew(shapes, &faces)
}

/// A plate with as many corners as the foot of the dome, optionally with a hole, from one height to another.
fn plate(shapes: &mut Shapes, outer: &[Vec3], hole: Option<&[Vec3]>, low: f64, high: f64) -> Result<Body> {
    let lift = |ring: &[Vec3], z: f64| ring.iter().map(|p| Vec3::new(p.x, p.y, z)).collect::<Vec<_>>();
    let centre = Vec3::new(0.0, 0.0, (low + high) / 2.0);
    let mut faces = Vec::new();
    for z in [low, high] {
        let mut face = vec![lift(outer, z)];
        face.extend(hole.map(|ring| lift(ring, z)));
        faces.push(outward(face, centre));
    }
    for (ring, away) in [(Some(outer), true), (hole, false)] {
        let Some(ring) = ring else { continue };
        for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            let (below, above) = (lift(&[*a, *b], low), lift(&[*a, *b], high));
            let wall = vec![below[0], below[1], above[1], above[0]];
            let middle = (*a + *b) * 0.5;
            let inside = if away { centre } else { middle * 2.0 + Vec3::Z * centre.z };
            faces.push(outward(vec![wall], inside));
        }
    }
    sew(shapes, &faces)
}

/// An icosahedron: twelve corners on a ball, twenty triangles. It serves as a bush.
fn bush(shapes: &mut Shapes, at: Vec3, size: f64) -> Result<Body> {
    let ring = |k: u32, z: f64, turn: f64| {
        let angle = TAU * (f64::from(k) + turn) / 5.0;
        at + Vec3::new(angle.cos(), angle.sin(), z) * (size * 2.0 / 5.0_f64.sqrt())
    };
    let (top, bottom, mut faces) = (at + Vec3::Z * size, at - Vec3::Z * size, Vec::new());
    for k in 0..5 {
        let (a, b) = (ring(k, 0.5, 0.0), ring(k + 1, 0.5, 0.0));
        let (c, d) = (ring(k, -0.5, 0.5), ring(k + 1, -0.5, 0.5));
        for triangle in [[top, a, b], [a, c, b], [b, c, d], [bottom, d, c]] {
            faces.push(outward(vec![triangle.to_vec()], at));
        }
    }
    sew(shapes, &faces)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (divide, radius) = (values.count("divide")?, values.number("radius")?);
    let open = 1.0 - values.number("strut")?;
    let inner = 1.0 - values.number("depth")? / radius;
    let all = triangles(divide, radius);

    stage.step(
        "Frame",
        format!(
            "{} triangles. Each is a face outside and one inside, with a hole, and three walls line it.",
            all.len()
        ),
    );
    let faces = frame(&all, open, inner);
    let dome = sew(&mut stage.shapes, &faces)?;
    let volume_dome = measure(&stage.shapes, &dome)?.volume;
    stage.proof("Frame, by pyramids over its faces", volume_dome, "mm³", volume(&faces));
    // Every face of a triangle is seen from the middle of the ball as a pyramid; the walls of the holes are in line
    // with it and count nothing.
    let seen: f64 = all.iter().map(|t| t[0].dot((t[1] - t[0]).cross(t[2] - t[0])).abs() / 6.0).sum();
    stage.proof(
        "Frame, by the pyramids of the ball",
        volume_dome,
        "mm³",
        seen * (1.0 - inner.powi(3)) * (1.0 - open * open),
    );
    stage.show("Frame", Look::White, dome)?;

    stage.step("Panes", "A thin plate of glass in every hole but one at the front, which is the way in.");
    let door = Vec3::new(radius * 0.15, -radius, 0.0);
    let far = |t: &Triangle| (middle(t) - door).length();
    let nearest = all.iter().map(far).fold(f64::INFINITY, f64::min);
    let mut panes = Vec::new();
    for t in all.iter().filter(|t| far(t) > nearest + 0.01) {
        panes.push(pane(&mut stage.shapes, t, open, inner)?);
    }
    stage.show("Panes", Look::Clear, together(&panes)?)?;

    stage.step("Foot", "A ring under the dome with a floor inside, both from corners.");
    let foot: Vec<Vec3> = (0..4 * divide)
        .map(|k| {
            // The corners of the lowest row of triangles.
            let (a, b) = (AXES[(k / divide) as usize], AXES[(k / divide + 1) as usize % 4]);
            let i = f64::from(k % divide) / f64::from(divide);
            let p = a * (1.0 - i) + b * i;
            p * (radius / p.length())
        })
        .collect();
    let scaled = |by: f64| foot.iter().map(|p| *p * by).collect::<Vec<_>>();
    let ring = plate(&mut stage.shapes, &scaled(1.08), Some(&scaled(inner - 0.02)), -16.0, 0.0)?;
    stage.show("Ring", Look::Grey, ring)?;
    let floor = plate(&mut stage.shapes, &scaled(inner - 0.03), None, -16.0, -6.0)?;
    stage.show("Floor", Look::Wood, floor)?;
    let (low, high) = (Vec3::new(-0.2, -1.45, 0.0) * radius, Vec3::new(0.2, -1.12, 0.0) * radius);
    let mat = block(&mut stage.shapes, low - Vec3::Z * 16.0, high - Vec3::Z * 12.0)?;
    stage.show("Mat before the door", Look::Red, mat)?;

    stage.step("Plants", "Five bushes of twenty triangles each.");
    let places = [(-0.45, 0.2, 0.17), (0.3, 0.35, 0.22), (0.45, -0.15, 0.12), (-0.15, -0.35, 0.09), (0.0, 0.05, 0.14)];
    let mut bushes = Vec::new();
    for (x, y, size) in places {
        let at = Vec3::new(x * radius, y * radius, size * radius - 6.0);
        bushes.push(bush(&mut stage.shapes, at, size * radius)?);
    }
    stage.show("Bushes", Look::Green, together(&bushes)?)
}
