// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Files of five million triangles, for the clock: `cargo test --release -p io --test large_meshes -- --ignored --nocapture`.

use io::{Error, Model, Triangles, Unit, amf, glb, obj, off, ply, stl, threemf};
use num::Vec3;
use std::time::Instant;

/// A closed ring with waves on it: `around` times `along` squares of two triangles.
fn ring(around: u32, along: u32) -> Model {
    let angle = |i: u32, count: u32| std::f64::consts::TAU * f64::from(i) / f64::from(count);
    let mut part = Triangles { name: "ring".into(), ..Triangles::default() };
    for i in 0..along {
        let (sin, cos) = angle(i, along).sin_cos();
        for k in 0..around {
            let (up, out) = angle(k, around).sin_cos();
            let thick = 20.0 + (12.0 * angle(i, along)).sin();
            let far = 80.0 + thick * out;
            part.points.push(Vec3::new(far * cos, far * sin, thick * up));
        }
    }
    let at = |i: u32, k: u32| (i % along) * around + k % around;
    for i in 0..along {
        for k in 0..around {
            let [a, b, c, d] = [at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1)];
            part.triangles.extend([[a, b, c], [a, c, d]]);
        }
    }
    Model::one(part)
}

fn clock(name: &str, model: &Model, write: impl Fn(&Model) -> Vec<u8>, read: impl Fn(&[u8]) -> Result<Model, Error>) {
    let start = Instant::now();
    let data = write(model);
    let written = start.elapsed();
    let start = Instant::now();
    let back = read(&data).unwrap();
    let taken = start.elapsed();
    let megabytes = data.len() as f64 / 1e6;
    println!("{name:<12} {megabytes:>6.0} MB, written in {written:>7.2?}, read in {taken:>7.2?}");
    let (ours, theirs) = (&model.parts[0], &back.parts[0]);
    assert_eq!((ours.points.len(), ours.triangles.len()), (theirs.points.len(), theirs.triangles.len()));
    assert!((ours.volume() - theirs.volume()).abs() < 1e-5 * ours.volume());
}

#[test]
#[ignore = "takes about a minute and 8 GB of memory"]
fn five_million_triangles() {
    let model = &ring(1000, 2500);
    assert_eq!(model.count(), 5_000_000);
    let mm = Unit::Millimeter;
    let options = |text| stl::Options { text, ..stl::Options::default() };
    clock("STL", model, |m| stl::write_model(m, &options(false)).unwrap(), stl::read);
    clock("STL as text", model, |m| stl::write_model(m, &options(true)).unwrap(), stl::read);
    clock("PLY", model, |m| ply::write(m, mm, ply::Form::Binary).unwrap(), |data| ply::read(data, mm));
    clock("PLY as text", model, |m| ply::write(m, mm, ply::Form::Text).unwrap(), |data| ply::read(data, mm));
    clock("OFF", model, |m| off::write(m, mm).unwrap(), |data| off::read(data, mm));
    clock("OBJ", model, |m| obj::write(m, mm, "").unwrap().object, |data| obj::read(data, mm, &|_| None));
    clock("AMF", model, |m| amf::write(m, mm, false).unwrap(), amf::read);
    clock("AMF packed", model, |m| amf::write(m, mm, true).unwrap(), amf::read);
    clock("3MF", model, |m| threemf::write_model(m, mm).unwrap(), threemf::read);
    clock("GLB", model, |m| glb::write_model(m, glb::Form::Binary).unwrap(), |data| glb::read(data, &|_| None));
    clock("glTF", model, |m| glb::write_model(m, glb::Form::Text).unwrap(), |data| glb::read(data, &|_| None));
}
