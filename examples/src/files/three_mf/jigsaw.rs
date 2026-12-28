// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A jigsaw puzzle for a printer: every piece is an object with its own name, wooden sides and a painted top face.

use super::{looks, number, read::read, seen, seen_object};
use crate::draw::{at, level, polygon, raise, rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Matrix, Result, Vec3, file, moved, topology};

pub(super) const EXAMPLE: Example = Example {
    key: "jigsaw",
    name: "Jigsaw puzzle",
    about: "A small puzzle with a picture of a house, a meadow, the sky and the sun. Each piece is one object with a \
            name; its sides are wooden and its single top face has a colour of its own. One piece is placed above the \
            others. The puzzle on the screen is put together from the places and colours read out of the file.",
    look_at: "Lift the loose piece higher and see its tabs and sockets. Choose another one, or cut the picture into \
              more pieces. The pieces still fill the same rectangle exactly.",
    variants: &["write with names and colours"],
    settings: &[
        Setting::count("columns", "Pieces across", 4, 2, 5),
        Setting::count("rows", "Pieces up", 3, 2, 4),
        Setting::count("loose", "Which piece is lifted", 2, 1, 4),
        Setting::length("lift", "How high it is lifted", 28.0, 8.0, 45.0),
    ],
    build,
};

/// Side and thickness of a piece.
const SIDE: f64 = 40.0;
const THICK: f64 = 6.0;
/// The way of a cut with a tab: along the side and outwards, as shares of the side.
const TAB: [[f64; 2]; 10] = [
    [0.36, 0.0],
    [0.41, 0.05],
    [0.36, 0.13],
    [0.38, 0.21],
    [0.45, 0.26],
    [0.55, 0.26],
    [0.62, 0.21],
    [0.64, 0.13],
    [0.59, 0.05],
    [0.64, 0.0],
];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (columns, rows) = (values.count("columns")?, values.count("rows")?);
    let lift = values.number("lift")?;
    let loose = (values.count("loose")? - 1).min(columns * rows - 1) as usize;
    let count = (columns * rows) as usize;

    stage.step("Cut the pieces", "Neighbours share one cut: what sticks out of the one is missing in the other.");
    let mut names = Vec::new();
    let mut pieces = Vec::new();
    let mut colours = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            let outline = [polygon(&outline(column, row, columns, rows))?];
            pieces.push(raise(&mut stage.shapes, &level(0.0), &outline, THICK)?);
            names.push(format!("Piece {}{}", char::from(b'A' + column as u8), row + 1));
            colours.push(picture(column, row, columns, rows));
        }
    }
    let size = at(f64::from(columns) * SIDE, f64::from(rows) * SIDE);
    let tray = tray(stage, size)?;

    stage.step("Write the 3MF file", "Each piece with its name, the top face in its colour, the loose one lifted.");
    let mut parts = Vec::new();
    for ((name, piece), colour) in names.iter().zip(&pieces).zip(&colours) {
        let faces = topology(&stage.shapes, piece)?;
        let top = |face: &echoes_kernel::Face| {
            face.triangles.iter().all(|t| {
                piece.mesh.triangles[*t as usize]
                    .iter()
                    .all(|c| (piece.mesh.points[*c as usize].z - THICK).abs() < 1e-9)
            })
        };
        let painted = (0..).zip(&faces.faces).filter(|(_, face)| top(face)).map(|(k, _)| (k, number(*colour)));
        parts.push(file::Part { name, body: piece, look: Some(number(Look::Wood)), faces: painted.collect() });
    }
    parts.push(file::Part { name: "Tray", body: &tray, look: Some(number(Look::Black)), faces: Vec::new() });
    let up = Matrix { origin: Vec3::Z * lift, ..Matrix::IDENTITY };
    let items = parts.iter().enumerate().map(|(k, part)| file::Item {
        name: part.name,
        part: k,
        place: (k == loose).then_some(up),
    });
    let items = items.collect();
    let scene =
        file::Scene { name: "Jigsaw puzzle", program: "rattle", shapes: &stage.shapes, looks: looks(), parts, items };
    let file = file::threemf::write(&scene, &[("Description", "Printable jigsaw puzzle")])?;

    stage.step("Read the file back", "The model is read from the archive: every piece, its triangles and its place.");
    let model = read(&file)?;
    stage.note("Size of the file", file.len() as f64, "bytes");
    stage.note("Triangles in the file", model.triangles() as f64, "");
    stage.proof("Objects in the file", model.objects.len() as f64, "", count as f64 + 1.0);
    let named: Vec<_> = names.iter().map(|name| model.named(name)).collect::<Result<_>>()?;
    let area = count as f64 * SIDE * SIDE;
    // Tabs and sockets cancel each other: together the pieces are the plain rectangle.
    stage.proof("Volume of all pieces", named.iter().map(|piece| piece.volume()).sum(), "mm³", area * THICK);
    stage.proof("Painted area", named.iter().map(|piece| piece.painted_area()).sum(), "mm²", area);
    stage.proof("Height of the loose piece in the file", model.items[loose].1.origin.z, "mm", lift);

    stage.step("The puzzle", "Every piece at the place and in the colours that the file gives.");
    for (k, piece) in named.iter().enumerate() {
        let place = model.items[k].1;
        let body = moved(&mut stage.shapes, &pieces[k], &place)?;
        stage.show(piece.name.clone(), seen_object(&model, piece), body)?;
        let paint = piece.paint(&mut stage.shapes, &place, 0.4)?;
        let colour = piece.triangles.iter().find_map(|triangle| triangle.1);
        stage.show(format!("{}: top face", piece.name), seen(&model, colour), paint)?;
    }
    let object = model.named("Tray")?;
    stage.show("Tray", seen_object(&model, object), tray)
}

/// The colour of a piece in the picture: a cloud and the sun in the sky, a house and a tree on the meadow.
fn picture(column: u32, row: u32, columns: u32, rows: u32) -> Look {
    let cloud = (row + 1 == rows && column == 0) || (row == 1 && column == 1 && rows > 2);
    if row == 0 {
        if column == 1 { Look::Red } else { Look::Green }
    } else if row + 1 == rows && column + 1 == columns {
        Look::Yellow
    } else if cloud {
        Look::White
    } else {
        Look::Blue
    }
}

/// The corners of one piece, counter-clockwise: bottom, right side, top, left side.
fn outline(column: u32, row: u32, columns: u32, rows: u32) -> Vec<Vec3> {
    // A cut at the border of the puzzle is straight; inside, its tab points one way or the other in turn.
    let way = |a: u32, b: u32, last: u32| {
        if a == 0 || a == last {
            0.0
        } else if (a + b).is_multiple_of(2) {
            1.0
        } else {
            -1.0
        }
    };
    let cut = |from: Vec3, along: Vec3, out: Vec3, way: f64| {
        let mut points = vec![from];
        if way != 0.0 {
            points.extend(TAB.iter().map(|[u, v]| from + along * (u * SIDE) + out * (v * SIDE * way)));
        }
        points.push(from + along * SIDE);
        points
    };
    let corner = |a: u32, b: u32| at(f64::from(a) * SIDE, f64::from(b) * SIDE);
    let below = cut(corner(column, row), Vec3::X, Vec3::Y, way(row, column, rows));
    let right = cut(corner(column + 1, row), Vec3::Y, Vec3::X, way(column + 1, row, columns));
    let mut above = cut(corner(column, row + 1), Vec3::X, Vec3::Y, way(row + 1, column, rows));
    let mut left = cut(corner(column, row), Vec3::Y, Vec3::X, way(column, row, columns));
    above.reverse();
    left.reverse();
    // Each side ends where the next one begins.
    [below, right, above, left].iter().flat_map(|side| side[..side.len() - 1].to_vec()).collect()
}

/// A shallow tray around the solved puzzle.
fn tray(stage: &mut Stage, size: Vec3) -> Result<Body> {
    let outer = rectangle(at(-9.0, -9.0), size + at(9.0, 9.0))?;
    let bottom = raise(&mut stage.shapes, &level(-3.0), std::slice::from_ref(&outer), 3.0)?;
    let inner = [at(-1.0, -1.0), at(-1.0, size.y + 1.0), size + at(1.0, 1.0), at(size.x + 1.0, -1.0)];
    let inner = polygon(&inner)?.into_iter().map(|(k, piece)| (k + 8, piece)).collect();
    let rim = raise(&mut stage.shapes, &level(0.0), &[outer, inner], 4.0)?;
    echoes_kernel::join(&stage.shapes, &[&bottom, &rim])
}
