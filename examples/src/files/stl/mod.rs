// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! STL.

mod coat_hook;
mod gear_units;
mod hand_bell;
mod planter;
mod shelf_bracket;

use crate::Example;
use crate::draw::{line, wires};
use echoes_kernel::{Body, Error, Matrix, Result, Shapes, Vec3, file};

pub(super) const ABOUT: &str = "Writes the triangles of bodies into an STL file, the usual input of a 3D printer, as \
                                numbers or as text and as fine as one wants, and reads such files. They know no colours, \
                                and their unit stands only in the header.";

pub(super) const EXAMPLES: &[Example] =
    &[coat_hook::EXAMPLE, planter::EXAMPLE, gear_units::EXAMPLE, hand_bell::EXAMPLE, shelf_bracket::EXAMPLE];

/// A triangle as three corners.
type Triangle = [Vec3; 3];

/// One body to be written.
fn scene<'a>(shapes: &'a Shapes, body: &'a Body) -> file::Scene<'a> {
    file::Scene {
        name: "print",
        program: "rattle",
        shapes,
        looks: Vec::new(),
        parts: vec![file::Part { name: "print", body, look: None, faces: Vec::new() }],
        items: vec![file::Item { name: "print", part: 0, place: None }],
    }
}

/// The STL file of one body, in the unit with this size in millimetres.
fn file_of(shapes: &Shapes, body: &Body, unit: &str, size: f64) -> Result<Vec<u8>> {
    Ok(file::stl::write_in(&scene(shapes, body), unit, size)?)
}

/// What a slicer reads out of the bytes: 80 bytes of header, the number of triangles, and 50 bytes for each of them
/// with its normal, its three corners as 32-bit numbers and two spare bytes.
fn read(data: &[u8]) -> Result<Vec<Triangle>> {
    let wrong = || Error::argument("the STL file is cut off");
    let count = u32::from_le_bytes(data.get(80..84).ok_or_else(wrong)?.try_into().map_err(|_| wrong())?);
    let rest = &data[84..];
    if rest.len() != 50 * count as usize {
        return Err(wrong());
    }
    let number = |bytes: &[u8]| f64::from(f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]));
    let records = rest.as_chunks::<50>().0.iter();
    let corner = |record: &[u8], i: usize| {
        let at = 12 + 12 * i;
        Vec3::new(number(&record[at..]), number(&record[at + 4..]), number(&record[at + 8..]))
    };
    Ok(records.map(|record| [0, 1, 2].map(|i| corner(record, i))).collect())
}

/// The volume inside closed triangles: each one spans a pyramid to one common point.
fn volume(triangles: &[Triangle]) -> f64 {
    let apex = triangles.first().map_or(Vec3::ZERO, |t| t[0]);
    triangles.iter().map(|[a, b, c]| (*a - apex).dot((*b - apex).cross(*c - apex)) / 6.0).sum()
}

/// The same for the triangles that the kernel holds, before anything is written.
fn mesh_volume(body: &Body) -> f64 {
    let mesh = &body.mesh;
    let corner = |i: u32| mesh.points[i as usize];
    volume(&mesh.triangles.iter().map(|t| t.map(corner)).collect::<Vec<_>>())
}

/// The body that a printer gets: every corner is taken from the file, times `scale` and moved by `shift`. The file has
/// its triangles in the order of the kernel, so they keep their faces and no line is drawn between flat strips of one
/// round face.
fn body_of(
    shapes: &mut Shapes,
    original: &Body,
    triangles: &[Triangle],
    number: f64,
    scale: f64,
    shift: Vec3,
) -> Result<Body> {
    if triangles.len() != original.mesh.triangles.len() {
        return Err(Error::argument("the file has another number of triangles"));
    }
    // `number` times the original is where the corners go; the faces of the body follow.
    let place = echoes_kernel::scale(Vec3::ZERO, number)?.then(&Matrix { origin: shift, ..Matrix::IDENTITY });
    let mut body = echoes_kernel::moved(shapes, original, &place)?;
    for (corners, triangle) in original.mesh.triangles.iter().zip(triangles) {
        for (&corner, point) in corners.iter().zip(triangle) {
            body.mesh.points[corner as usize] = *point * scale + shift;
        }
    }
    Ok(body)
}

/// Each side of the triangles once, as a wire.
fn edges(shapes: &mut Shapes, triangles: &[Triangle], thickness: f64) -> Result<Body> {
    let mut sides: Vec<(Vec3, Vec3)> = Vec::new();
    for t in triangles {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if !sides.iter().any(|&(c, d)| {
                ((a - c).length() < 1e-3 && (b - d).length() < 1e-3)
                    || ((a - d).length() < 1e-3 && (b - c).length() < 1e-3)
            }) {
                sides.push((a, b));
            }
        }
    }
    let lines = sides.iter().map(|&(a, b)| line(a, b)).collect::<Result<Vec<_>>>()?;
    wires(shapes, &lines, thickness)
}
