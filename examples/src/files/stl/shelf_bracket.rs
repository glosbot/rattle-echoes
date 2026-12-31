// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A shelf on two brackets that came as an STL file in inches, and got their screw holes here.

use super::{Triangle, edges};
use crate::draw::block;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Matrix, Result, Shapes, Vec3,
    file::{Unit, stl},
    hole::{Depth, Hole, Mouth, hole},
    join, measure, meshes, moved, topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "shelf_bracket",
    name: "Shelf brackets from an old file",
    about: "All that is left of a shelf bracket is an STL file in inches, with three bodies that only overlap. It is read, \
            its triangles become flat faces again, the three bodies one solid, and that gets the screw holes that it never \
            had. An STL file alone cannot be drilled.",
    look_at: "The grey bracket is the old one, with the sides of its triangles; the blue one beside it shows the new holes. Choose whether the old file is text or binary: the result \
              is the same. Change the depth of the shelf and the screws.",
    variants: &["read, binary and text"],
    settings: &[
        Setting::choice("form", "The old file is", &["text", "binary"]),
        Setting::length("depth", "Length of the arm", 180.0, 130.0, 240.0),
        Setting::length("screw", "Diameter of the screws", 5.0, 3.5, 6.0),
        Setting::count("screws", "Screws in the wall plate", 3, 2, 3),
        Setting::switch("shelf", "Shelf", true),
    ],
    build,
};

/// The width of the bracket, how thick its plates are, and how high the one on the wall is.
const WIDE: f64 = 38.0;
const THICK: f64 = 8.0;
const HIGH: f64 = 150.0;

/// A prism over an outline in the plane of y and z, as triangles in inches: two for each side, and a fan for each end.
fn prism(outline: &[[f64; 2]], wide: f64) -> Vec<[Vec3; 3]> {
    let at = |i: usize, x: f64| {
        let [y, z] = outline[i % outline.len()];
        Vec3::new(x, y, z) * (1.0 / 25.4)
    };
    let half = wide / 2.0;
    let mut all = Vec::new();
    for i in 0..outline.len() {
        let [a, b, c, d] = [at(i, -half), at(i + 1, -half), at(i + 1, half), at(i, half)];
        all.extend([[a, b, c], [a, c, d]]);
        if i > 0 && i + 1 < outline.len() {
            all.extend([[at(0, half), at(i, half), at(i + 1, half)], [at(0, -half), at(i + 1, -half), at(i, -half)]]);
        }
    }
    all
}

/// The file as an old program wrote it: with large letters, powers of ten, and normals that are all zero.
fn old_text(bodies: &[(&str, Vec<[Vec3; 3]>)]) -> Vec<u8> {
    let mut text = String::new();
    for (name, triangles) in bodies {
        text += &format!("SOLID {name}\r\n");
        for corners in triangles {
            text += " FACET NORMAL 0 0 0\r\n  OUTER LOOP\r\n";
            for p in corners {
                text += &format!("   VERTEX {:.9E} {:.9E} {:.9E}\r\n", p.x, p.y, p.z);
            }
            text += "  ENDLOOP\r\n ENDFACET\r\n";
        }
        text += &format!("ENDSOLID {name}\r\n");
    }
    text.into_bytes()
}

/// The same with numbers of 32 bits: 80 bytes of anything, how many triangles, and 50 bytes for each.
fn old_numbers(bodies: &[(&str, Vec<[Vec3; 3]>)]) -> Vec<u8> {
    let mut data = b"bracket, inches".to_vec();
    data.resize(80, 0);
    let count: usize = bodies.iter().map(|body| body.1.len()).sum();
    data.extend((count as u32).to_le_bytes());
    for corners in bodies.iter().flat_map(|body| &body.1) {
        data.extend([0; 12]);
        for number in corners.iter().flat_map(|p| [p.x, p.y, p.z]) {
            data.extend((number as f32).to_le_bytes());
        }
        data.extend([0; 2]);
    }
    data
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (depth, screw) = (values.number("depth")?, values.number("screw")?);
    let plate = [[0.0, 0.0], [THICK, 0.0], [THICK, HIGH], [0.0, HIGH]];
    let arm = [[1.0, HIGH - THICK], [depth, HIGH - THICK], [depth, HIGH], [1.0, HIGH]];
    let rib = [
        [THICK - 2.0, 12.0],
        [THICK + 4.0, 12.0],
        [depth - 14.0, HIGH - THICK + 2.0],
        [THICK - 2.0, HIGH - THICK + 2.0],
    ];
    let bodies = [("plate", prism(&plate, WIDE)), ("arm", prism(&arm, WIDE)), ("rib", prism(&rib, THICK))];

    let is_text = values.choice("form")? == "text";
    let data = if is_text { old_text(&bodies) } else { old_numbers(&bodies) };
    stage.step(
        "Read the old file",
        format!("{} bytes with {} triangles in inches.", data.len(), bodies.iter().map(|b| b.1.len()).sum::<usize>()),
    );
    let model = stl::read_in(&data, Unit::Inch)?;
    let read = model.joined()?;
    stage.proof("Triangles in the file", read.triangles.len() as f64, "", 36.0);
    let sizes = [plate, arm].map(|p| (p[2][0] - p[0][0]) * (p[2][1] - p[0][1]) * WIDE);
    let slope = (rib[1][0] - rib[0][0] + rib[2][0] - rib[3][0]) / 2.0 * (rib[2][1] - rib[1][1]) * THICK;
    let bounds = model.bounds().map_or(Vec3::ZERO, |[low, high]| high - low);
    stage.proof("Length of the arm in the file", bounds.y, "mm", depth);

    // The wall is behind, so that one looks at the front of the shelf
    let turned = |x: f64| Matrix { origin: Vec3::X * x, x: -Vec3::X, y: -Vec3::Y, z: Vec3::Z };
    let beside = turned(-420.0);
    let corners: Vec<Triangle> = read.corners().map(|t| t.map(|p| beside.point(p))).collect();
    let sides = edges(&mut stage.shapes, &corners, 1.2)?;
    stage.mark("Triangles of the old file", sides)?;

    stage.step("One solid", "Every plane of the file becomes one flat face, and the three bodies grow together.");
    let mut parts = Vec::new();
    for part in apart(&read.mesh()) {
        parts.push(meshes::to_body::flat(&mut stage.shapes, &part, 1e-4)?);
    }
    let volume = parts.iter().map(|part| Ok(measure(&stage.shapes, part)?.volume)).sum::<Result<f64>>()?;
    stage.proof("Volume of the three bodies", volume, "mm³", sizes[0] + sizes[1] + slope);
    let bracket = join(&stage.shapes, &parts.iter().collect::<Vec<_>>())?;
    let old = moved(&mut stage.shapes, &bracket, &beside)?;
    stage.show("Old bracket", Look::Grey, old)?;

    stage.step("Drill it", format!("Countersunk holes for {screw} mm screws, in the wall plate and in the arm."));
    let drilled = drill(&mut stage.shapes, &bracket, values, depth)?;
    for (name, place) in [("New bracket", -300.0), ("Left bracket", -120.0), ("Right bracket", 180.0)] {
        let one = moved(&mut stage.shapes, &drilled, &turned(place))?;
        stage.show(name, Look::Blue, one)?;
    }

    if values.is_on("shelf")? {
        stage.step("Shelf", "A board of 20 mm lies on both arms.");
        let (low, high) = (Vec3::new(-200.0, -depth - 15.0, HIGH), Vec3::new(260.0, 0.0, HIGH + 20.0));
        let board = block(&mut stage.shapes, low, high)?;
        stage.show("Shelf", Look::Wood, board)?;
    }
    Ok(())
}

/// The bodies of a file whose names were lost: twelve triangles each.
fn apart(mesh: &echoes_kernel::Mesh) -> Vec<echoes_kernel::Mesh> {
    let one = |triangles: &[[u32; 3]]| echoes_kernel::Mesh {
        points: mesh.points.clone(),
        triangles: triangles.to_vec(),
        surfaces: vec![u32::MAX; triangles.len()],
    };
    mesh.triangles.chunks(12).map(one).collect()
}

fn drill(shapes: &mut Shapes, bracket: &Body, values: &Values, depth: f64) -> Result<Body> {
    let screw = values.number("screw")?;
    let mouth = Mouth::Sink { diameter: 2.0 * screw, angle: std::f64::consts::FRAC_PI_2, recess: 0.0 };
    let kind = Hole { mouth, ..Hole::new(screw + 0.5, Depth::Through) };
    // Beside the rib, which stands in the middle
    let on = |x: f64, y: f64, z: f64, direction: Vec3| Axis { origin: Vec3::new(x, y, z), direction };
    let screws = values.count("screws")?;
    let side = |i: u32| if i.is_multiple_of(2) { 11.5 } else { -11.5 };
    let step = (HIGH - 50.0) / f64::from(screws - 1);
    let wall: Vec<Axis> = (0..screws).map(|i| on(side(i), THICK, 20.0 + step * f64::from(i), -Vec3::Y)).collect();
    let board = [on(11.5, depth * 0.4, HIGH - THICK, Vec3::Z), on(-11.5, depth * 0.8, HIGH - THICK, Vec3::Z)];
    let faces = topology(shapes, bracket)?;
    let once = hole(shapes, bracket, &faces, &wall, &kind)?;
    let faces = topology(shapes, &once)?;
    hole(shapes, &once, &faces, &board, &kind)
}
