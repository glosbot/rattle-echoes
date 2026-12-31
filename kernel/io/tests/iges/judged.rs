// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the tests with judges have in common: files, and the body that is in one.

use crate::judged::{Case, Ours};
use crate::ours;
use body::{Body, Shapes};
use io::exact::Model;
use num::{Error, Matrix};
use std::path::{Path, PathBuf};

/// A file of the tests, by its name from the folder of the crate.
pub fn path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(name)
}

pub fn bytes(name: &str) -> Vec<u8> {
    std::fs::read(path(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// All bodies of a model at their places as one, for the comparison.
pub fn measured(case: &Case, model: &Model) -> num::Result<Ours> {
    let mut shapes = Shapes::default();
    let mut all = Body { mesh: body::Mesh::default(), solid: true };
    for placed in model.placed(1000).ok_or_else(|| Error::refused("too many parts"))? {
        let one = body::faces::body(&mut shapes, placed.body)?;
        let one = feature::moved(&mut shapes, &one, &placed.place)?;
        all.solid &= one.solid;
        let (first, mesh) = (all.mesh.points.len() as u32, &mut all.mesh);
        mesh.points.extend(one.mesh.points);
        mesh.triangles.extend(one.mesh.triangles.iter().map(|t| t.map(|p| p + first)));
        mesh.surfaces.extend(one.mesh.surfaces);
    }
    let mut found = ours::body(&shapes, &all)?;
    // `body::measure` takes the box of the facets; this one is that of the exact faces, as other judged tests use it
    let parts = body::topology(&shapes, &all)?;
    let mut sides = [f64::INFINITY; 6];
    for face in 0..parts.faces.len() {
        let one = body::measure::Patch::new(&shapes, &all.mesh, &parts, face)?.bounds(&Matrix::IDENTITY)?;
        let reach = [one.min.x, one.min.y, one.min.z, -one.max.x, -one.max.y, -one.max.z];
        sides = std::array::from_fn(|i| sides[i].min(reach[i]));
    }
    let [a, b, c, d, e, f] = sides;
    for value in found.values.iter_mut().filter(|value| value.0 == "box") {
        value.1 = vec![a, b, c, -d, -e, -f];
    }
    // Each of our bodies has its own edge where two touch; OpenCascade counts it once
    let without: &[&str] = match &case.name[..] {
        "touching" | "touching_solids" => &["edges"],
        // The kernel has no ellipsoid: it is made of eight spline faces
        "egg" => &["faces", "edges"],
        _ => &[],
    };
    Ok(Ours { without, ..found })
}

/// Length, centre and box of curves.
#[allow(dead_code)]
pub fn curves(wires: &[io::iges::Wire]) -> Ours {
    let all: Vec<_> = wires.iter().flat_map(|wire| &wire.curves).collect();
    let (mut length, mut sum) = (0.0, num::Vec3::ZERO);
    for curve in &all {
        // Simpson's rule on 1000 pieces of the parameter
        let long = (curve.end - curve.start) / 1000.0;
        let part = |i: i32, half: f64| {
            let [p, way, _] = curve.curve.derivatives(curve.start + long * (f64::from(i) + half));
            (p, way.length() * long.abs())
        };
        for i in 0..1000 {
            for (half, weight) in [(0.0, 1.0), (0.5, 4.0), (1.0, 1.0)] {
                let (p, speed) = part(i, half);
                length += speed * weight / 6.0;
                sum = sum + p * (speed * weight / 6.0);
            }
        }
    }
    let bounds = body::measure::Bounds::of_curves(all).unwrap();
    let list = |p: num::Vec3| vec![p.x, p.y, p.z];
    let values = [
        ("length", vec![length]),
        ("centre", list(sum / length)),
        ("box", [list(bounds.min), list(bounds.max)].concat()),
    ];
    Ours { values: values.map(|(name, value)| (name.to_string(), value)).to_vec(), ..Ours::default() }
}

/// Whether the file that lies beside the tests, which OpenCascade has read, is still what we write: the same words, and
/// numbers that differ in their last digits only, as they do between computers. `JUDGED_RENEW=1` in the environment writes it
/// again; then the judges have to look at it again too.
#[allow(dead_code)]
pub fn is_still(name: &str, now: &[u8]) {
    if std::env::var("JUDGED_RENEW").is_ok() {
        std::fs::create_dir_all(path(name).parent().unwrap()).unwrap();
        std::fs::write(path(name), now).unwrap();
    }
    let kept = bytes(name);
    let words = |bytes: &[u8]| -> Vec<String> {
        let text = String::from_utf8(bytes.to_vec()).unwrap();
        // The numbers of IGES run up to column 64 and over the ends of lines
        let is_iges = name.ends_with(".igs");
        let lines = text.lines().map(|line| if is_iges { line.get(..64).unwrap_or(line) } else { line });
        let joined: Vec<&str> = lines.collect();
        let joined = joined.join(if is_iges { " " } else { "\n" });
        joined.split([' ', ',', ';', '\n']).filter(|word| !word.is_empty()).map(String::from).collect()
    };
    let (kept, now) = (words(&kept), words(now));
    let near = |a: &String, b: &String| match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(a), Ok(b)) => (a - b).abs() <= 1e-9 * (1.0 + a.abs()),
        _ => a == b,
    };
    let apart = kept.iter().zip(&now).position(|(a, b)| !near(a, b));
    assert!(
        apart.is_none(),
        "{name} is no longer what is written: {} was {}",
        now[apart.unwrap()],
        kept[apart.unwrap()]
    );
    assert_eq!(kept.len(), now.len(), "{name} is no longer what is written");
}
