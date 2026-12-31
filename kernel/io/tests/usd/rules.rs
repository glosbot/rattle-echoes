// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the format asks for, and what the writer refuses.

use crate::bodies::{block, one, v};
use crate::reader::{Placed, Value, parse};
use body::{Body, Mesh, Shapes, topology};
use geom::{DISTANCE, Frame, Surface};
use io::exact::Color;
use io::zip::Archive;
use io::{Assembly, Item, Look, Part, Scene, Use, usd};
use num::{Matrix, Vec3};
use std::f64::consts::{PI, TAU};

fn look(name: &str, rgb: [f64; 3], opacity: f64) -> Look {
    Look { color: Color { name: name.into(), rgb, opacity }, metalness: 0.25, roughness: 0.5 }
}

fn scene<'a>(shapes: &'a Shapes, parts: Vec<Part<'a>>, items: Vec<Item<'a>>) -> Scene<'a> {
    let looks = vec![look("red \"matte\"", [1.0, 0.0, 0.5], 1.0), look("glass", [0.0, 0.2, 1.0], 0.5)];
    Scene { name: "test scene", program: "test 1", shapes, looks, parts, items }
}

fn plain<'a>(name: &'a str, body: &'a Body) -> Part<'a> {
    Part { name, body, look: None, faces: Vec::new() }
}

fn shift(x: f64, y: f64, z: f64) -> Option<Matrix> {
    Some(Matrix { origin: v(x, y, z), ..Matrix::IDENTITY })
}

fn read(data: &[u8]) -> Vec<Placed> {
    parse(std::str::from_utf8(data).unwrap()).meshes()
}

fn near(a: Vec3, b: Vec3, by: f64) -> bool {
    (a - b).length() <= by
}

#[test]
fn the_head_says_millimetres_and_z_up() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [1.0, 2.0, 3.0]).unwrap();
    let items = vec![Item { name: "a", part: 0, place: None }];
    let data = usd::write(&scene(&shapes, vec![plain("a", &body)], items)).unwrap();
    assert!(data.starts_with(b"#usda 1.0\n"));
    let layer = parse(std::str::from_utf8(&data).unwrap());
    let is = |key: &str, value: Value| assert_eq!(layer.metadata.get(key), Some(&value), "{key}");
    is("metersPerUnit", Value::Number(0.001));
    is("upAxis", Value::Text("Z".into()));
    is("defaultPrim", Value::Text("test_scene".into()));
    let mesh = &layer.meshes()[0];
    assert_eq!((mesh.subdivision.as_str(), mesh.double_sided), ("none", false));
    assert_eq!(mesh.extent, [Vec3::ZERO, v(1.0, 2.0, 3.0)]);
}

/// The sizes of the ten bodies by the usual formulas. Triangles lie within `DISTANCE` of the round face, so the volume
/// is within the area times that, and the area is a little smaller.
#[test]
fn triangles_have_the_sizes_of_the_formulas() {
    let square = 2.0 * (40.0 * 30.0 + 30.0 * 10.0 + 10.0 * 40.0);
    let slant = 12.0f64.hypot(20.0);
    let cases = [
        ("block", vec![40.0, 30.0, 10.0], 12000.0, square),
        ("holed", vec![40.0, 30.0, 10.0, 6.0, 14.0, 16.0], 12000.0 - PI * 360.0, square - 2.0 * PI * 36.0 + TAU * 60.0),
        ("cone", vec![8.0, 8.0, 25.0], PI * 1600.0, TAU * 8.0 * 33.0),
        ("cone", vec![12.0, 0.0, 20.0], PI * 960.0, PI * 12.0 * (12.0 + slant)),
        ("cone", vec![12.0, 5.0, 20.0], PI * 20.0 * 229.0 / 3.0, PI * (17.0 * 7.0f64.hypot(20.0) + 169.0)),
        ("ball", vec![15.0], 4500.0 * PI, 900.0 * PI),
        ("ring", vec![20.0, 6.0], 2.0 * PI * PI * 720.0, 4.0 * PI * PI * 120.0),
        ("hollow", vec![40.0, 40.0, 40.0, 15.0], 64000.0 - 4500.0 * PI, 9600.0 + 900.0 * PI),
        ("half_tube", vec![12.0, 30.0], f64::NAN, PI * 360.0),
        ("twisted", vec![20.0, 30.0, 40.0], 2000.0 * (4.0 + 2.0 * 40.0f64.to_radians().cos()), f64::NAN),
    ];
    for (name, sizes, volume, area) in cases {
        let mut shapes = Shapes::default();
        let body = one(&mut shapes, name, &sizes, Vec3::ZERO).unwrap();
        let items = vec![Item { name, part: 0, place: None }];
        let mesh = &read(&usd::write(&scene(&shapes, vec![plain(name, &body)], items)).unwrap())[0];
        let limit = mesh.area() * DISTANCE + 1e-3;
        assert!(volume.is_nan() || (mesh.volume() - volume).abs() < limit, "{name} {} {volume}", mesh.volume());
        assert!(area.is_nan() || (mesh.area() / area - 1.0).abs() < 1e-3, "{name} {} {area}", mesh.area());
        assert_eq!((mesh.is_closed(), mesh.double_sided), (body.solid, !body.solid), "{name}");
        // A normal has the length 1 and looks to the side of its triangle
        for (t, normals) in mesh.triangles.iter().zip(mesh.normals.chunks(3)) {
            let [a, b, c] = t.map(|corner| mesh.points[corner as usize]);
            let flat = (b - a).cross(c - a).unit().unwrap();
            for normal in normals {
                assert!((normal.length() - 1.0).abs() < 1e-5 && normal.dot(flat) > 0.9, "{name}: {normal:?}, {flat:?}");
            }
        }
    }
}

#[test]
fn the_normals_of_a_ball_come_from_its_middle() {
    let mut shapes = Shapes::default();
    let body = one(&mut shapes, "ball", &[15.0], v(3.0, 4.0, 5.0)).unwrap();
    let items = vec![Item { name: "ball", part: 0, place: None }];
    let mesh = &read(&usd::write(&scene(&shapes, vec![plain("ball", &body)], items)).unwrap())[0];
    assert_eq!(mesh.normals.len(), 3 * mesh.triangles.len());
    for (corner, normal) in mesh.triangles.iter().flatten().zip(&mesh.normals) {
        let out = (mesh.points[*corner as usize] - v(3.0, 4.0, 5.0)) / 15.0;
        assert!(near(out, *normal, 3e-6), "{out:?} {normal:?}");
    }
}

/// A plate that stands once, and a pin that stands in three places, one of them mirrored.
#[test]
fn a_part_in_three_places_is_there_once() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, [60.0, 20.0, 4.0]).unwrap();
    let pin = one(&mut shapes, "step", &[6.0, 5.0, 2.0, 3.0, 4.0], Vec3::ZERO).unwrap();
    let mirrored = Matrix { x: -Vec3::X, origin: v(50.0, 5.0, 4.0), ..Matrix::IDENTITY };
    let items = vec![
        Item { name: "plate", part: 0, place: None },
        Item { name: "pin", part: 1, place: shift(5.0, 5.0, 4.0) },
        Item { name: "pin", part: 1, place: shift(25.0, 5.0, 4.0) },
        Item { name: "pin", part: 1, place: Some(mirrored) },
    ];
    let scene = scene(&shapes, vec![plain("plate", &plate), plain("pin", &pin)], items);
    let data = usd::write(&scene).unwrap();
    let text = std::str::from_utf8(&data).unwrap();
    assert_eq!(text.matches("point3f[] points").count(), 2);
    assert_eq!(text.matches("instanceable = true").count(), 3);
    let found = read(&data);
    assert_eq!(found.len(), 4);
    // 6 x 5 x 2 and 3 x 5 x 4 mm; a mirrored body is not inside out
    let volumes: Vec<f64> = found.iter().map(Placed::volume).collect();
    assert!(volumes.iter().zip([4800.0, 120.0, 120.0, 120.0]).all(|(a, b)| (a - b).abs() < 1e-3), "{volumes:?}");
    let reach = |one: &Placed| {
        let x: Vec<f64> = one.world().iter().map(|p| p.x).collect();
        (x.iter().copied().fold(f64::MAX, f64::min), x.iter().copied().fold(f64::MIN, f64::max))
    };
    let ends: Vec<_> = found.iter().map(reach).collect();
    assert_eq!(ends, [(0.0, 60.0), (5.0, 11.0), (25.0, 31.0), (44.0, 50.0)]);
}

#[test]
fn names_stay_beside_the_valid_ones() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [1.0, 1.0, 1.0]).unwrap();
    let real = ["Größe \"3\"", "lid", "lid", "two words", "", "Parts", "3\nlines \\ of", "日本"];
    let items = real.iter().map(|&name| Item { name, part: 0, place: None }).collect();
    let found = read(&usd::write(&scene(&shapes, vec![plain("ä b", &body)], items)).unwrap());
    let names: Vec<&str> = found.iter().map(|one| one.names[1].as_str()).collect();
    assert_eq!(names, ["Größe \"3\"", "lid", "lid", "two words", "Body", "Parts", "3\nlines \\ of", "日本"]);
    assert!(found.iter().all(|one| one.names[0] == "test scene" && one.names[2] == "ä b"));
}

/// 0.5 on a screen is 0.214041 of the light, 0.2 is 0.0331048 (IEC 61966-2-1).
#[test]
fn looks_belong_to_bodies_and_to_single_faces() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [10.0, 10.0, 10.0]).unwrap();
    let found = topology(&shapes, &body).unwrap();
    let top = found.faces.iter().position(|face| (face.centre.z - 10.0).abs() < 1e-9).unwrap() as u32;
    let side = found.faces.iter().position(|face| face.centre.x.abs() < 1e-9).unwrap() as u32;
    // The first look of the side is overruled by the second
    let part = Part { look: Some(0), faces: vec![(top, 1), (side, 0), (side, 1)], ..plain("cube", &body) };
    let bare = Part { faces: vec![(top, 0)], ..plain("bare", &body) };
    // One is written where it stands, the other as a part of its own
    let items = vec![
        Item { name: "one", part: 0, place: None },
        Item { name: "two", part: 1, place: shift(20.0, 0.0, 0.0) },
        Item { name: "three", part: 1, place: shift(40.0, 0.0, 0.0) },
    ];
    let found = read(&usd::write(&scene(&shapes, vec![part, bare], items)).unwrap());
    let red = found[0].look.as_ref().unwrap();
    assert_eq!((red.name.as_str(), red.metallic, red.roughness, red.opacity), ("red \"matte\"", 0.25, 0.5, 1.0));
    let is = |a: [f64; 3], b: [f64; 3]| assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6), "{a:?} {b:?}");
    is(red.color, [1.0, 0.0, 0.214041]);
    is(found[0].display_color.unwrap(), red.color);
    let names = |one: &Placed, want: &dyn Fn(Vec3) -> Option<&'static str>| {
        for (t, look) in one.triangles.iter().zip(&one.triangle_looks) {
            let [a, b, c] = t.map(|corner| one.points[corner as usize]);
            assert_eq!(look.as_ref().map(|look| look.name.as_str()), want((a + b + c) / 3.0));
        }
    };
    names(&found[0], &|p| Some(if p.z > 9.9 || p.x < 0.1 { "glass" } else { "red \"matte\"" }));
    let glass = found[0].triangle_looks.iter().flatten().find(|look| look.name == "glass").unwrap();
    is(glass.color, [0.0, 0.033105, 1.0]);
    assert_eq!(glass.opacity, 0.5);
    for one in &found[1..] {
        assert!(one.look.is_none());
        names(one, &|p| (p.z > 9.9).then_some("red \"matte\""));
    }
}

/// A trolley with two axles, each with two wheels.
#[test]
fn components_are_groups_with_places() {
    let mut shapes = Shapes::default();
    let wheel = one(&mut shapes, "cone", &[8.0, 8.0, 3.0], Vec3::ZERO).unwrap();
    let at = |x: f64, y: f64, z: f64| Matrix { origin: v(x, y, z), ..Matrix::IDENTITY };
    let quarter = Matrix { x: Vec3::Y, y: -Vec3::X, z: Vec3::Z, origin: v(100.0, 0.0, 0.0) };
    let mut assembly = Assembly::new("trolley");
    assembly.components.extend(["axle".to_string(), "wheel".to_string()]);
    let mut uses = vec![(1, 0, at(0.0, 0.0, 0.0), "axle:1"), (1, 0, quarter, "axle:2")];
    for around in [1, 2] {
        uses.extend([(2, around, at(0.0, -20.0, 0.0), ""), (2, around, at(0.0, 20.0, 0.0), "wheel:2")]);
    }
    for (component, around, place, name) in uses {
        assembly.uses.push(Use { name: name.into(), component, around: Some(around), place });
    }
    assembly.items = vec![3, 4, 5, 6];
    let places = [
        at(0.0, -20.0, 0.0),
        at(0.0, 20.0, 0.0),
        at(0.0, -20.0, 0.0).then(&quarter),
        at(0.0, 20.0, 0.0).then(&quarter),
    ];
    let items = places.iter().map(|&place| Item { name: "tyre", part: 0, place: Some(place) }).collect();
    let scene = scene(&shapes, vec![plain("tyre", &wheel)], items);
    let found = read(&usd::write_assembly(&scene, &assembly).unwrap());
    let names: Vec<&[String]> = found.iter().map(|one| &one.names[1..3]).collect();
    assert_eq!(names, [["axle:1", "wheel"], ["axle:1", "wheel:2"], ["axle:2", "wheel"], ["axle:2", "wheel:2"]]);
    for (one, place) in found.iter().zip(places) {
        assert!(near(one.place.point(v(1.0, 2.0, 3.0)), place.point(v(1.0, 2.0, 3.0)), 1e-12));
    }
    assembly.items.pop();
    assert!(usd::write_assembly(&scene, &assembly).is_err());
    // Deeper than anybody builds
    let mut deep = Assembly::new("deep");
    for k in 0..300 {
        let place = Matrix::IDENTITY;
        deep.uses.push(Use { name: "in".into(), component: 0, around: Some(k), place });
    }
    deep.items = vec![0; 4];
    let still = Scene { items: scene.items.iter().map(|item| Item { place: None, ..item.clone() }).collect(), ..scene };
    let error = usd::write_assembly(&still, &deep).unwrap_err();
    assert!(error.to_string().contains("256"), "{error}");
}

/// 32 bits hold 12000.0005 only to 0.001 mm. The body far away must have the corners of the near one.
#[test]
fn a_body_far_away_keeps_its_corners() {
    let far = v(5000.25, -7000.5, 12000.125);
    let mut shapes = Shapes::default();
    let [near_one, far_one] =
        [Vec3::ZERO, far].map(|at| one(&mut shapes, "holed", &[40.0, 30.0, 10.0, 6.0, 14.0, 16.0], at).unwrap());
    let items = vec![Item { name: "a", part: 0, place: None }, Item { name: "b", part: 1, place: None }];
    let found = read(&usd::write(&scene(&shapes, vec![plain("a", &near_one), plain("b", &far_one)], items)).unwrap());
    for (a, body) in found.iter().zip([&near_one, &far_one]) {
        let most = a.world().iter().zip(&body.mesh.points).map(|(p, q)| (*p - *q).length()).fold(0.0, f64::max);
        assert!(most < 4e-6, "{most}");
    }
}

#[test]
fn what_cannot_be_written_is_refused() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [1.0, 1.0, 1.0]).unwrap();
    let item = |place| vec![Item { name: "a", part: 0, place }];
    let refused = |scene: &Scene, word: &str| {
        for result in [usd::write(scene), usd::write_packed(scene)] {
            let error = result.unwrap_err().to_string();
            assert!(error.contains(word), "{error}");
        }
    };
    refused(&scene(&shapes, vec![plain("a", &body)], Vec::new()), "nothing to write");
    let flat = Matrix { z: Vec3::ZERO, ..Matrix::IDENTITY };
    refused(&scene(&shapes, vec![plain("a", &body)], item(Some(flat))), "not a place");
    refused(&scene(&shapes, vec![plain("a", &body)], item(shift(f64::NAN, 0.0, 0.0))), "not a place");
    refused(&scene(&shapes, vec![Part { look: Some(2), ..plain("a", &body) }], item(None)), "look");
    refused(&scene(&shapes, vec![Part { faces: vec![(6, 0)], ..plain("a", &body) }], item(None)), "no face 6");
    let empty = Body { mesh: Mesh::default(), solid: true };
    refused(&scene(&shapes, vec![plain("a", &empty)], item(None)), "no triangles");
    let mut huge = body.clone();
    huge.mesh.points.iter_mut().for_each(|p| *p = *p * 1e39);
    refused(&scene(&shapes, vec![plain("a", &huge)], item(None)), "too far");
    let mut odd = scene(&shapes, vec![plain("a", &body)], item(None));
    odd.looks[1].roughness = f64::NAN;
    refused(&odd, "not a number");
}

/// The corner of a cube whose triangles name no surface: it still goes in, and the file says what is missing.
#[test]
fn a_body_without_faces_gets_flat_normals_and_a_note() {
    let points = vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z];
    let triangles = vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
    let body = Body { mesh: Mesh { points, triangles, surfaces: vec![u32::MAX; 4] }, solid: true };
    let shapes = Shapes::default();
    let items = vec![Item { name: "a", part: 0, place: None }];
    let data = usd::write(&scene(&shapes, vec![plain("corner", &body)], items)).unwrap();
    assert!(String::from_utf8_lossy(&data).contains("corner has the normals of its triangles"));
    let mesh = &read(&data)[0];
    assert!((mesh.volume() - 1.0 / 6.0).abs() < 1e-7);
    let normals: Vec<Vec3> = mesh.normals.iter().step_by(3).copied().collect();
    let slanted = v(1.0, 1.0, 1.0) / 3.0f64.sqrt();
    assert!(normals.iter().zip([-Vec3::Z, -Vec3::Y, -Vec3::X, slanted]).all(|(a, b)| near(*a, b, 1e-6)));
}

/// Where the data of each file begins, read from the archive by hand.
fn starts(data: &[u8]) -> Vec<(usize, usize)> {
    let number = |at: usize, size: usize| (0..size).rev().fold(0, |sum, k| sum << 8 | data[at + k] as usize);
    let mut found = Vec::new();
    let mut at = 0;
    while data[at..].starts_with(b"PK\x03\x04") {
        assert_eq!(number(at + 8, 2), 0, "nothing is packed");
        let start = at + 30 + number(at + 26, 2) + number(at + 28, 2);
        found.push((start, number(at + 22, 4)));
        at = start + number(at + 22, 4);
    }
    assert!(data[at..].starts_with(b"PK\x01\x02"));
    found
}

#[test]
fn in_a_usdz_every_file_begins_at_a_multiple_of_64() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [1.0, 1.0, 1.0]).unwrap();
    let items = vec![Item { name: "a", part: 0, place: None }];
    let scene = scene(&shapes, vec![plain("a", &body)], items);
    let packed = usd::write_packed(&scene).unwrap();
    assert_eq!(starts(&packed)[0].0 % 64, 0);
    let archive = Archive::open(&packed).unwrap();
    assert_eq!(archive.names().collect::<Vec<_>>(), ["test_scene.usda"]);
    assert_eq!(archive.read("test_scene.usda", 1 << 20).unwrap(), usd::write(&scene).unwrap());

    // Every length of a name and of a file between 0 and 130, so that every rest occurs
    for length in 1..=130 {
        let first = format!("{}.usda", "a".repeat(length));
        let picture = vec![7; length];
        let files = [("b.png", &picture[..]), ("c/d.png", &[]), ("e.jpg", &picture[1..])];
        let mut files: Vec<_> = files.iter().map(|&(name, data)| usd::File { name, data }).collect();
        files.insert(0, usd::File { name: &first, data: &packed[..length] });
        let data = usd::pack(&files).unwrap();
        let archive = Archive::open(&data).unwrap();
        for ((start, size), file) in starts(&data).into_iter().zip(&files) {
            assert_eq!((start % 64, &data[start..start + size]), (0, file.data));
            assert_eq!(archive.read(file.name, 1000).unwrap(), file.data);
        }
    }
    let file = |name| usd::File { name, data: b"x" };
    let wrong: [&[usd::File]; 7] = [
        &[],
        &[file("a.png")],
        &[file("a.usda"), file("a.usda")],
        &[file("a.usda"), file("../b.png")],
        &[file("a.usda"), file("/b.png")],
        &[file("a.usda"), file("b.txt")],
        &[file("")],
    ];
    assert!(wrong.iter().all(|files| usd::pack(files).is_err()));
}

/// A ring of 1000 x 500 squares. Prints its time.
#[test]
fn a_million_triangles() {
    let (around, along, major, minor) = (1000, 500, 200.0, 50.0);
    let mut shapes = Shapes::default();
    let number = shapes.number(Surface::Torus { frame: Frame::WORLD, major, minor });
    let mut mesh = Mesh::default();
    for i in 0..around {
        for k in 0..along {
            let ((s, c), (t, d)) = ((TAU * i as f64 / 1000.0).sin_cos(), (TAU * k as f64 / 500.0).sin_cos());
            mesh.points.push(v((major + minor * d) * c, (major + minor * d) * s, minor * t));
            let at = |i: u32, k: u32| (i % around) * along + k % along;
            let [a, b, e, f] = [at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1)];
            mesh.triangles.extend([[a, b, e], [a, e, f]]);
        }
    }
    mesh.surfaces = vec![number; mesh.triangles.len()];
    let body = Body { mesh, solid: true };
    let items = vec![Item { name: "ring", part: 0, place: None }];
    let scene = scene(&shapes, vec![Part { look: Some(0), ..plain("ring", &body) }], items);
    let start = std::time::Instant::now();
    let data = usd::write(&scene).unwrap();
    println!("a million triangles: {:.1} s, {} MB", start.elapsed().as_secs_f64(), data.len() / 1_000_000);
    let mesh = &read(&data)[0];
    assert_eq!((mesh.triangles.len(), mesh.is_closed()), (1_000_000, true));
    assert!((mesh.volume() / (2.0 * PI * PI * major * minor * minor) - 1.0).abs() < 1e-4, "{}", mesh.volume());
}

/// Writes files for another program into the folder that `USD_FOLDER` names; `tests/usd/check.py` reads them.
#[test]
#[ignore = "writes files for another program"]
fn files_for_another_program() {
    let folder = std::path::PathBuf::from(std::env::var("USD_FOLDER").unwrap());
    let mut shapes = Shapes::default();
    let list: [(&str, &[f64]); 10] = [
        ("block", &[40.0, 30.0, 10.0]),
        ("holed", &[40.0, 30.0, 10.0, 6.0, 14.0, 16.0]),
        ("cone", &[8.0, 8.0, 25.0]),
        ("cone", &[12.0, 0.0, 20.0]),
        ("cone", &[12.0, 5.0, 20.0]),
        ("ball", &[15.0]),
        ("ring", &[20.0, 6.0]),
        ("hollow", &[40.0, 40.0, 40.0, 15.0]),
        ("half_tube", &[12.0, 30.0]),
        ("twisted", &[20.0, 30.0, 40.0]),
    ];
    let mut bodies = Vec::new();
    for (name, sizes) in list {
        bodies.push((name, one(&mut shapes, name, sizes, Vec3::ZERO).unwrap()));
    }
    let far = one(&mut shapes, "holed", list[1].1, v(5000.25, -7000.5, 12000.125)).unwrap();
    bodies.push(("Größe \"far\"", far));
    // One face of each body has the second look, and every body stands a second time, mirrored
    let parts: Vec<Part> =
        bodies.iter().map(|(name, body)| Part { look: Some(0), faces: vec![(0, 1)], ..plain(name, body) }).collect();
    let mut items = Vec::new();
    let row = |i: usize| v(70.0 * i as f64, 0.0, 0.0);
    for (i, (name, _)) in bodies.iter().enumerate() {
        items.push(Item { name, part: i, place: Some(Matrix { origin: row(i), ..Matrix::IDENTITY }) });
        if i % 2 == 0 {
            let place = Matrix { y: -Vec3::Y, origin: row(i) - Vec3::Y * 40.0, ..Matrix::IDENTITY };
            items.push(Item { name, part: i, place: Some(place) });
        }
    }
    let scene = scene(&shapes, parts, items);
    let data = usd::write(&scene).unwrap();
    std::fs::write(folder.join("bodies.usda"), &data).unwrap();
    std::fs::write(folder.join("bodies.usdz"), usd::write_packed(&scene).unwrap()).unwrap();
    // What our reader finds in it: name, triangles, volume, area, first corner and first normal
    let mut text = String::new();
    for one in read(&data) {
        let (p, n) = (one.world()[one.triangles[0][0] as usize], one.normals[0]);
        let volume = if one.double_sided { 0.0 } else { one.volume() };
        let line = [volume, one.area(), p.x, p.y, p.z, n.x, n.y, n.z].map(|x| x.to_string()).join(" ");
        text += &format!("{}\t{} {line}\n", one.path, one.triangles.len());
    }
    std::fs::write(folder.join("bodies.txt"), text).unwrap();
}
