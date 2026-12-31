// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Every file that we write is right for other programs: the inputs that once gave a wrong, an invalid or a heavy file,
//! each as small as it is known, and random bodies. `judge.py` beside this file lets OpenCascade read them.

#[path = "../write/across.rs"]
#[allow(dead_code)]
mod across;
mod back;
#[path = "../write/bodies.rs"]
#[allow(dead_code)]
mod bodies;
mod cases;
mod grooves;
mod make;
mod notes_a;
mod notes_b;
mod notes_c;
mod notes_d;
mod one_curve;
mod random;
mod seen;

use body::Shapes;
use std::path::PathBuf;

/// What `examples/made/faults` once told about: files that OpenCascade read as something else. Now each is written without a
/// note, so no edge is 0.001 mm beside its faces and corners, no face needs a seam that is missing, and the writer finds
/// no face that others read as another part of its surface. OpenCascade has judged the same files, see
/// `cases/judged/step-faults.md`.
#[test]
fn repaired_files_have_no_notes_and_come_back() {
    let names = [
        // An ellipse or a closed spline whose beginning lies on the wall that is left
        "bow across the start",
        "disk with start",
        "spline disk with start",
        "common halves keep start",
        "common spline keeps start",
        "wall cut at -35",
        "band 1",
        "open tube",
        "half horn",
        "half dish",
        "raised sheets",
        // Closed splines, and arcs whose centre lies across the axis
        "grooved ball",
        "lemon",
        "apple",
        // Rods into a ring
        "wheel with 4 rods",
        "ring with three bars",
        // A border that leaves a corner along the seam, and a hole too small for a pole
        "eye",
        "half eye",
        "open pit",
        "ball with string",
        "cap and ring turned",
        "ball and plate",
        "ball and plate turned",
        "half egg",
        // A ball at the end of a rod
        "domed grip plain",
        "domed grip flat",
        "bent wire 0.3",
        "bent wire 1.2",
        // The ends of a thread, where flank, crest and chamfer lean almost the same way
        "threaded pin",
        "fading thread",
        "run out bolt 3.5",
        "unc rod 20",
        "joint nut",
        "joint bolt",
    ];
    let mut wrong = Vec::new();
    for name in names {
        let (_, make) = cases::all().into_iter().find(|(other, _)| *other == name).unwrap();
        let mut shapes = Shapes::default();
        let body = make(&mut shapes);
        match seen::written(&shapes, &body) {
            Ok(file) => {
                let back = file.comes_back();
                if !file.notes.is_empty() || back.is_err() {
                    wrong.push(format!("{name}: {:?} {back:?}", file.notes));
                }
            }
            Err(why) => wrong.push(format!("{name}: {why}")),
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A rod with a ball of its own size at its end. The ball's poles lay on the circle in which both touch, and the border came
/// out in 40 to 200 edges, with crumbs of faces, for these sizes and others.
#[test]
fn a_ball_at_the_end_of_a_rod_has_one_border() {
    use num::Vec3;
    use std::f64::consts::PI;
    for way in [Vec3::X, Vec3::new(0.6, 0.8, 0.0)] {
        for r in [8.0, 15.0, 18.0, 30.0, 40.0] {
            let mut shapes = Shapes::default();
            let end = way * (3.0 * r);
            let rod = make::rod(&mut shapes, Vec3::ZERO, end, r);
            let ball = feature::sphere(&mut shapes, end, r).unwrap();
            let (rod_size, ball_size) = (3.0 * PI * r * r * r, 4.0 / 3.0 * PI * r * r * r);
            let bodies = [
                ("joined", body::join(&shapes, &[&rod, &ball]).unwrap(), 3, rod_size + ball_size / 2.0),
                ("turned round", body::join(&shapes, &[&ball, &rod]).unwrap(), 3, rod_size + ball_size / 2.0),
                ("cut", body::cut(&shapes, &rod, &[&ball]).unwrap(), 3, rod_size - ball_size / 2.0),
                ("common", body::intersect(&shapes, &rod, &ball).unwrap(), 2, ball_size / 2.0),
            ];
            for (name, body, faces, volume) in bodies {
                let (topology, size) = body::examine(&shapes, &body).unwrap();
                let size = size.unwrap();
                let found = (topology.faces.len(), topology.edges.len());
                assert_eq!(found, (faces, faces - 1), "{name}, {way:?}, {r}");
                assert!((size.volume - volume).abs() < 1e-7 * volume, "{name}, {way:?}, {r}: {}", size.volume);
                assert!(seen::written(&shapes, &body).unwrap().notes.is_empty(), "{name}, {way:?}, {r}");
            }
        }
    }
}

/// A wire of straight pieces with a ball at each bend, joined one after the other. Rod, ball and rod meet in two points of
/// their borders, where no face got a corner: most sizes had crumbs of faces there and up to 118 edges. A few other bends
/// still have one edge too many (2 mm, 0.2 rad).
#[test]
fn a_bent_wire_has_one_border_at_each_bend() {
    use num::Vec3;
    use std::f64::consts::PI;
    for r in [0.565, 1.0, 2.0, 5.0] {
        for bend in [0.1f64, 0.3, 0.5, 1.2] {
            let mut shapes = Shapes::default();
            let way = |i: usize| (bend * i as f64).sin_cos();
            let way = |i: usize| Vec3::new(way(i).1, way(i).0, 0.1).unit().unwrap();
            let mut at = way(0) * (4.0 * r);
            let mut wire = make::rod(&mut shapes, Vec3::ZERO, at, r);
            let mut volume = 20.0 * PI * r * r * r;
            for i in 1..5 {
                let ball = feature::sphere(&mut shapes, at, r).unwrap();
                wire = body::join(&shapes, &[&wire, &ball]).unwrap();
                let next = at + way(i) * (4.0 * r);
                let rod = make::rod(&mut shapes, at, next, r);
                wire = body::join(&shapes, &[&wire, &rod]).unwrap();
                at = next;
                // Outside a slice of the ball, inside the two rods are in each other
                let angle = way(i - 1).dot(way(i)).acos();
                volume += 2.0 / 3.0 * r * r * r * (angle - 2.0 * (angle / 2.0).tan());
            }
            let (topology, size) = body::examine(&shapes, &wire).unwrap();
            let size = size.unwrap();
            assert_eq!((topology.faces.len(), topology.edges.len()), (11, 14), "{r} {bend}");
            assert!((size.volume - volume).abs() < 1e-6 * volume, "{r} {bend}: {} {volume}", size.volume);
            // The corner lies where the surfaces touch, so it can be a little along them
            assert!(seen::written(&shapes, &wire).unwrap().gap().0 < 3e-3, "{r} {bend}");
        }
    }
}

/// A loose face in the plane of the lid of a block has its corner 0.007 mm beside that of the block. The corner of the block
/// was laid there, too: what a surface body stores for its free border counted for every body in that plane.
#[test]
fn a_loose_face_in_the_same_plane_moves_no_corner() {
    use num::Vec3;
    let mut shapes = Shapes::default();
    let block = make::block(&mut shapes, Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0));
    let lid = geom::Surface::Plane { frame: geom::Frame { origin: Vec3::Z * 10.0, ..geom::Frame::WORLD } };
    let number = shapes.number(lid);
    let corners = [Vec3::new(9.995, 9.995, 10.0), Vec3::new(0.0, 9.0, 10.0), Vec3::new(9.0, 0.0, 10.0)];
    for (from, to) in [(0, 1), (1, 2), (2, 0)] {
        let curve = make::line(corners[from], corners[to]);
        shapes.borders.push(body::Border { surfaces: [number; 2], curve });
    }
    let found = body::topology(&shapes, &block).unwrap();
    assert!(
        found.corners.iter().all(|p| [p.x, p.y, p.z].iter().all(|x| *x == 0.0 || *x == 10.0)),
        "{:?}",
        found.corners
    );
    assert!(seen::written(&shapes, &block).unwrap().notes.is_empty());
}

/// A tube along a curve that was computed itself: beside a spline, or wrapped around a wall. Its surface once had 3,300 and
/// 3,850 rows of control points, one step of degree 3 for each small wobble of the curve; the files had 3.4 MB and 8.3 MB.
#[test]
fn tubes_along_computed_curves_have_light_files() {
    for (name, most) in [
        ("beside rod", 300_000),
        ("beside rod 6", 300_000),
        ("beside rod -6", 300_000),
        ("balcony groove", 4_000_000),
        ("spline plate", 100_000),
    ] {
        let (_, make) = cases::all().into_iter().find(|(other, _)| *other == name).unwrap();
        let mut shapes = Shapes::default();
        let body = make(&mut shapes);
        let file = seen::written(&shapes, &body).unwrap();
        assert!(file.bytes.len() < most, "{name}: {} bytes", file.bytes.len());
        assert!(file.notes.is_empty(), "{name}: {:?}", file.notes);
        file.comes_back().unwrap();
    }
}

/// Writes every case to the folder STEP_FOLDER, for `judge.py`. STEP_ONLY picks those with this word in their name.
#[test]
#[ignore = "needs a folder in STEP_FOLDER"]
fn for_the_judge() {
    let folder = PathBuf::from(std::env::var("STEP_FOLDER").unwrap());
    let only = std::env::var("STEP_ONLY").unwrap_or_default();
    for (name, make) in cases::all().into_iter().filter(|(name, _)| name.contains(&only)) {
        // A case that panics is written down and the next one runs
        let one = || one(&folder, name, make);
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(one)).is_err() {
            println!("{name}: WRONG, it panics");
        }
    }
}

fn one(folder: &std::path::Path, name: &str, make: fn(&mut Shapes) -> body::Body) {
    let mut shapes = Shapes::default();
    let begun = std::time::Instant::now();
    let body = make(&mut shapes);
    let made = begun.elapsed().as_secs_f64();
    let begun = std::time::Instant::now();
    match seen::written(&shapes, &body) {
        Ok(file) => {
            let written = begun.elapsed().as_secs_f64();
            let size = file.bytes.len() / 1000;
            let (gap, _) = file.gap();
            println!(
                "{name}: made in {made:.1} s, written in {written:.1} s, {size} kB, gap {gap:.1e} {:?}",
                file.notes
            );
            file.keep(folder, name);
            let begun = std::time::Instant::now();
            match file.comes_back() {
                Ok(()) => println!("    comes back in {:.1} s", begun.elapsed().as_secs_f64()),
                Err(why) => println!("    WRONG when read again: {why}"),
            }
        }
        Err(why) => println!("{name}: WRONG, not written: {why}"),
    }
}

/// Builds the bodies of files again that are there already: the paths in STEP_FILES, with spaces between them.
/// STEP_ONLY picks those with this word in their name.
#[test]
#[ignore = "needs files in STEP_FILES"]
fn files_come_back() {
    let only = std::env::var("STEP_ONLY").unwrap_or_default();
    for path in std::env::var("STEP_FILES").unwrap().split_whitespace() {
        let step = io::step::read(&std::fs::read(path).unwrap()).unwrap();
        for product in &step.model.products {
            for exact in product.bodies.iter().filter(|exact| exact.name.contains(&only)) {
                let begun = std::time::Instant::now();
                let mut shapes = Shapes::default();
                let what = body::faces::body(&mut shapes, exact).map(|body| {
                    let size = body::measure(&shapes, &body).map(|size| (size.volume, size.area));
                    // Written once more, it says what is not exact
                    let again = seen::written(&shapes, &body).map(|file| file.notes);
                    format!("{size:?}, {} triangles, again {again:?}", body.mesh.triangles.len())
                });
                println!("{} | {} | {what:?}, {:.1} s", path, exact.name, begun.elapsed().as_secs_f64());
            }
        }
    }
}
