// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a million triangles cost. The test is left out unless one asks for it: `--test million --release -- --ignored --nocapture`.

use body::{Shapes, cut};
use feature::cuboid;
use geom::Frame;
use lattice::{Skin, Wall, mesh, skin};
use num::Vec3;
use std::time::Instant;

/// The most memory that this program had so far, in megabytes, where the computer tells it.
fn memory() -> f64 {
    let text = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = text.lines().find(|line| line.starts_with("VmHWM")).unwrap_or("");
    line.split_whitespace().nth(1).and_then(|n| n.parse::<f64>().ok()).unwrap_or(f64::NAN) / 1024.0
}

#[test]
#[ignore = "it measures times, takes about a minute and some gigabytes"]
fn a_million_triangles() {
    let function = skin(Skin::Gyroid, Vec3::new(10.0, 10.0, 10.0), Wall::Thick(1.0)).unwrap();
    let far = Vec3::new(20.0, 20.0, 20.0);
    let start = Instant::now();
    let told = |what: &str, count: usize| {
        println!(
            "TIME {what} | {count} triangles | {:.1} s so far | {:.0} MB",
            start.elapsed().as_secs_f64(),
            memory()
        );
    };
    let made = mesh(&function, far * -1.0, far, 0.35, 0.02).unwrap();
    told("mesh", made.triangles.len());
    assert!(made.triangles.len() >= 1_000_000, "{}", made.triangles.len());
    made.check().unwrap();
    told("check", made.triangles.len());
    let mut shapes = Shapes::default();
    let body = made.body(&mut shapes).unwrap();
    told("body", body.mesh.triangles.len());
    let frame = Frame { origin: Vec3::new(0.0, -30.0, 0.0), ..Frame::WORLD };
    let front = cuboid(&mut shapes, &frame, Vec3::new(60.0, 60.0, 60.0)).unwrap();
    let half = cut(&shapes, &body, &[&front]).unwrap();
    told("cut in two halves, one kept", half.mesh.triangles.len());
    half.mesh.check().unwrap();
    let parts = vec![io::Part { name: "gyroid", body: &body, look: None, faces: Vec::new() }];
    let items = vec![io::Item { name: "gyroid", part: 0, place: None }];
    let scene = io::Scene { name: "gyroid", program: "test", shapes: &shapes, looks: Vec::new(), parts, items };
    let bytes = io::stl::write(&scene).unwrap();
    told(&format!("STL, {} MB", bytes.len() / 1_000_000), body.mesh.triangles.len());
    let bytes = io::threemf::write(&scene, &[]).unwrap();
    told(&format!("3MF, {} MB", bytes.len() / 1_000_000), body.mesh.triangles.len());
}
