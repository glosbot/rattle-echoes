// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A power bank: three radii along three directions, and at each upper corner a soft patch with a setback.

use super::round;
use crate::draw::{at, block, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3, cut,
    edge::{Radius, Rounding, Setback, fillet_soft},
    intersect, measure, moved, topology,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "power_bank",
    name: "Power bank with soft corners",
    about: "The case of a power bank. Its long edges, its short edges and its upright edges get three different radii. \
            Where three of them meet, no ball would fit all three: a soft patch takes its place. It begins at a \
            distance from the corner, the setback, and goes over into the three roundings and the three flat faces \
            without a kink. The bottom stays sharp, so that it stands well.",
    look_at: "Look at the near upper corner: one soft patch with six sides. Move the setback: the patch reaches farther \
              along the edges and the corner looks softer. The grey case behind has one radius everywhere, and its \
              corners are the plain part of a ball.",
    variants: &["corner of three as a soft patch (setback)"],
    settings: &[
        Setting::length("long", "Radius of the long edges", 4.0, 3.0, 6.0),
        Setting::length("short", "Radius of the short edges", 5.5, 3.5, 7.0),
        Setting::length("upright", "Radius of the upright edges", 9.0, 7.0, 10.0),
        Setting::length("setback", "Setback beyond where the other two roundings cross", 4.0, 2.0, 6.0),
    ],
    build,
};

/// Length, width and height of the case, which stands on height 0 around the z axis.
const SIZE: Vec3 = Vec3::new(104.0, 64.0, 28.0);

fn case(shapes: &mut Shapes) -> Result<Body> {
    block(shapes, Vec3::new(-SIZE.x / 2.0, -SIZE.y / 2.0, 0.0), Vec3::new(SIZE.x / 2.0, SIZE.y / 2.0, SIZE.z))
}

/// The upper edges and the upright ones soft, the case stands on its sharp lower rim: `radii` and `setbacks` are those of
/// the edges along x, y and z.
fn soften(shapes: &mut Shapes, body: &Body, radii: [f64; 3], setbacks: [f64; 3]) -> Result<Body> {
    let faces = topology(shapes, body)?;
    let mut edges = [Vec::new(), Vec::new(), Vec::new()];
    let mut own = Vec::new();
    for (number, edge) in (0..).zip(&faces.edges) {
        let Some(ends) = edge.corners else { continue };
        if ends.iter().all(|corner| faces.corners[*corner as usize].z < 1.0) {
            continue;
        }
        let way = faces.corners[ends[1] as usize] - faces.corners[ends[0] as usize];
        let axis = if way.x.abs() > 1.0 { 0 } else { usize::from(way.y.abs() <= 1.0) + 1 };
        edges[axis].push(number);
        // A setback only at the upper corners, where three roundings meet
        let upper = ends.into_iter().filter(|corner| faces.corners[*corner as usize].z > 1.0);
        own.extend(upper.map(|corner| Setback { edge: number, corner, distance: setbacks[axis] }));
    }
    let one = |(edges, radius): (Vec<u32>, f64)| Rounding { edges, radius: Radius::Constant(radius), smooth: false };
    let roundings: Vec<Rounding> = edges.into_iter().zip(radii).map(one).collect();
    fillet_soft(shapes, body, &faces, &roundings, &own)
}

/// Two ports in the near end, a button in the front and four small lamps on top.
fn fittings(stage: &mut Stage, body: &Body) -> Result<Body> {
    let shapes = &mut stage.shapes;
    let (end, front, top) = (SIZE.x / 2.0, -SIZE.y / 2.0, SIZE.z);
    let face = Frame { origin: Vec3::X * (end - 8.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let wide = rounded_rectangle(at(-16.0, 10.5), at(-2.0, 17.5), 1.0)?;
    let small = rounded_rectangle(at(4.0, 12.0), at(14.0, 16.0), 1.8)?;
    let mut holes = vec![
        crate::draw::raise(shapes, &face, &[wide], 10.0)?,
        crate::draw::raise(shapes, &face, &[small], 10.0)?,
        rod(shapes, Vec3::new(14.0, front - 1.0, 14.0), Vec3::new(14.0, front + 2.0, 14.0), 4.5)?,
    ];
    let lamps = [0.0, 6.0, 12.0, 18.0].map(|x| Vec3::new(8.0 + x, -16.0, top));
    for lamp in lamps {
        holes.push(rod(shapes, lamp - Vec3::Z * 1.5, lamp + Vec3::Z, 1.6)?);
    }
    let body = cut(shapes, body, &holes.iter().collect::<Vec<_>>())?;
    let tongue = block(shapes, Vec3::new(end - 8.0, -14.5, 11.8), Vec3::new(end - 1.0, -3.5, 14.0))?;
    stage.show("Tongue of the large port", Look::Blue, tongue)?;
    let shapes = &mut stage.shapes;
    let button = rod(shapes, Vec3::new(14.0, front + 2.0, 14.0), Vec3::new(14.0, front - 0.6, 14.0), 3.8)?;
    stage.show("Button", Look::Grey, button)?;
    let mut lit = Vec::new();
    for lamp in lamps {
        lit.push(rod(&mut stage.shapes, lamp - Vec3::Z * 1.5, lamp - Vec3::Z * 0.3, 1.6)?);
    }
    stage.show("Lamps", Look::Green, together(&lit)?)?;
    Ok(body)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let radii = [values.number("long")?, values.number("short")?, values.number("upright")?];
    let extra = values.number("setback")?;
    let [a, b, c] = radii;
    // On each edge the lines of contact of the other two roundings cross it at the larger of their radii
    let setbacks = [b.max(c) + extra, a.max(c) + extra, a.max(b) + extra];

    stage.step("Block", "A block of 104 x 64 x 28 mm.");
    let sharp = case(&mut stage.shapes)?;
    stage.before("Block with sharp edges", sharp.clone())?;

    stage.step(
        "Soft corners",
        format!(
            "{a} mm on the long edges, {b} mm on the short ones, {c} mm on the upright ones. The patches begin \
             {:.1}, {:.1} and {:.1} mm from the corners.",
            setbacks[0], setbacks[1], setbacks[2]
        ),
    );
    let soft = soften(&mut stage.shapes, &sharp, radii, setbacks)?;
    // Between the setbacks each rounding is a plain quarter round: a slice there has a cross-section known by hand.
    let sizes = [SIZE.x, SIZE.y, SIZE.z];
    for (axis, name) in ["long", "short", "upright"].into_iter().enumerate() {
        let (mut low, mut high) = (Vec3::new(-SIZE.x, -SIZE.y, -1.0), Vec3::new(SIZE.x, SIZE.y, SIZE.z + 1.0));
        // Along x and y there is a patch at both ends and one upper edge on each side; upright there is one at the top.
        let left = if axis < 2 { sizes[axis] - 2.0 * setbacks[axis] } else { sizes[2] - setbacks[2] - 1.0 };
        let rounded = if axis < 2 { 2.0 } else { 4.0 };
        match axis {
            0 => (low.x, high.x) = (-left / 2.0, left / 2.0),
            1 => (low.y, high.y) = (-left / 2.0, left / 2.0),
            _ => (low.z, high.z) = (1.0, SIZE.z - setbacks[2]),
        }
        let slab = block(&mut stage.shapes, low, high)?;
        let slice = intersect(&stage.shapes, &soft, &slab)?;
        let around = SIZE.x * SIZE.y * SIZE.z / sizes[axis];
        let by_hand = left * (around - rounded * (1.0 - PI / 4.0) * radii[axis] * radii[axis]);
        let volume = measure(&stage.shapes, &slice)?.volume;
        stage.proof(format!("Slice between the setbacks of the {name} edges"), volume, "mm³", by_hand);
    }
    let faces = topology(&stage.shapes, &soft)?.faces.len();
    stage.proof("Faces: 6 flat, 8 roundings and 4 patches", faces as f64, "", 18.0);

    stage.step("Fittings", "Two ports, a button and four lamps, all in the flat faces.");
    let body = fittings(stage, &soft)?;
    stage.show("Case", Look::White, body)?;

    stage
        .step("Ball corners behind", "The same block with one radius on these edges: its corners are parts of a ball.");
    let mean = ((a + b + c) / 3.0 * 2.0).round() / 2.0;
    let sharp = case(&mut stage.shapes)?;
    let ball = round(&mut stage.shapes, &sharp, &[(&|p: Vec3| p.z > 1.0, mean)])?;
    let to = Matrix { origin: Vec3::Y * (SIZE.y + 22.0), ..Matrix::IDENTITY };
    let ball = moved(&mut stage.shapes, &ball, &to)?;
    stage.show("Case with ball corners, behind", Look::Grey, ball)
}
