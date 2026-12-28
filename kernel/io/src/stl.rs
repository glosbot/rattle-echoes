// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! STL files, the binary kind: triangles without names and looks. The format has no unit. The header says which one a file
//! is in, and the programs that slice for printing take millimetres.

use crate::{Error, Scene};
use geom::DISTANCE;
use num::Matrix;

/// An STL file in millimetres with all bodies in their places, as one heap of triangles. The same scene gives the same
/// bytes.
///
/// An error when the scene does not hold together, when there are more than 2^32 triangles, and when a body is so far from
/// the origin that it loses its shape. The numbers of the format have 32 bits, some seven digits: at 100 m a point moves by
/// up to 0.004 mm. That is an error from 0.002 mm on, unless it is less than a 100,000th of the size of the body.
pub fn write(scene: &Scene) -> Result<Vec<u8>, Error> {
    write_in(scene, "mm", 1.0)
}

/// The same in another unit, with its name for the header and its size in millimetres: `write_in(scene, "in", 25.4)`.
pub fn write_in(scene: &Scene, unit: &str, size: f64) -> Result<Vec<u8>, Error> {
    if !(size.is_finite() && size > 0.0) {
        return Err(Error::new(scene.name, format!("the unit {unit} of an STL file has no size")));
    }
    scene.check()?;
    let count: usize = scene.items.iter().map(|item| scene.parts[item.part].body.mesh.triangles.len()).sum();
    let Ok(count) = u32::try_from(count) else {
        return Err(Error::new(scene.name, "too many triangles for an STL file"));
    };
    let title = format!("{} {} units={unit}", scene.program, scene.name);
    let mut out: Vec<u8> = title.chars().map(|c| if c.is_ascii() { c as u8 } else { b'?' }).collect();
    out.resize(80, 0);
    out.extend_from_slice(&count.to_le_bytes());
    for item in &scene.items {
        let mesh = &scene.parts[item.part].body.mesh;
        let place = item.place.unwrap_or(Matrix::IDENTITY);
        // A mirror would turn the triangles inside out
        let mirrored = place.determinant() < 0.0;
        // How far a point moves at most, and the box of all points
        let (mut off, mut low, mut high) = (0f64, [f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for corners in &mesh.triangles {
            let mut points = corners.map(|corner| place.point(mesh.points[corner as usize]));
            if mirrored {
                points.swap(1, 2);
            }
            for p in points {
                for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                    off = off.max((v - f64::from((v / size) as f32) * size).abs());
                    (low[i], high[i]) = (low[i].min(v), high[i].max(v));
                }
            }
            let [a, b, c] = points;
            let normal = (b - a).cross(c - a);
            for v in [normal.unit().unwrap_or(normal), a / size, b / size, c / size] {
                for value in [v.x, v.y, v.z] {
                    let value = value as f32;
                    if !value.is_finite() {
                        return Err(Error::new(item.name, "a point is too far away for an STL file"));
                    }
                    out.extend_from_slice(&value.to_le_bytes());
                }
            }
            out.extend_from_slice(&[0; 2]);
        }
        let widest = (0..3).map(|i| high[i] - low[i]).fold(0.0, f64::max);
        if off > DISTANCE && off > 1e-5 * widest {
            let text = format!("it is so far away that its points move by {off:.4} mm in the 32 bits of an STL file");
            return Err(Error::new(item.name, text));
        }
    }
    Ok(out)
}
