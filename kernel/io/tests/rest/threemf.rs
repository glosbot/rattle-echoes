// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! 3MF written with names and colours, read back with the reader of `model.rs`. Volume, area, centre, box and number of
//! bodies against OpenCascade, OpenSCAD and closed formulas; names, colours and places against what was given.

use crate::judged::{self, Ours};
use crate::model::{self, Package, Placed, Property};
use crate::zip_reader;
use body::{Body, Shapes, topology};
use geom::Frame;
use io::exact::Color;
use io::{Item, Look, Part, Scene, threemf};
use num::{Error, Matrix, Vec3};
use std::collections::BTreeMap;

fn vector([x, y, z]: [f64; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Turned by an angle in degrees about an axis through the origin (Rodrigues), then moved.
fn place(angle: f64, axis: [f64; 3], at: [f64; 3]) -> Matrix {
    let k = vector(axis) * (1.0 / vector(axis).length());
    let (s, c) = angle.to_radians().sin_cos();
    let turn = |v: Vec3| v * c + k.cross(v) * s + k * (k.dot(v) * (1.0 - c));
    Matrix { x: turn(Vec3::X), y: turn(Vec3::Y), z: turn(Vec3::Z), origin: vector(at) }
}

/// A box from the corner `at` (the box of the kernel has its middle at the origin of its frame).
fn cuboid(shapes: &mut Shapes, at: [f64; 3], size: [f64; 3]) -> Body {
    let frame = Frame { origin: vector(at) + vector(size) * 0.5, ..Frame::WORLD };
    feature::cuboid(shapes, &frame, vector(size)).unwrap()
}

fn look(name: &str, rgb: [f64; 3], opacity: f64) -> Look {
    Look { color: Color { name: name.into(), rgb, opacity }, metalness: 0.0, roughness: 0.5 }
}

fn written(scene: &Scene) -> Package {
    let file = threemf::write(scene, &[]).unwrap();
    model::read(&file).unwrap()
}

/// Volume, area, centre and box of placed triangles.
struct Size {
    volume: f64,
    area: f64,
    centre: Vec3,
    low: Vec3,
    high: Vec3,
}

fn size(triangles: &[Placed]) -> Size {
    let mut size = Size {
        volume: 0.0,
        area: 0.0,
        centre: Vec3::ZERO,
        low: Vec3::new(f64::MAX, f64::MAX, f64::MAX),
        high: Vec3::new(f64::MIN, f64::MIN, f64::MIN),
    };
    // Each piece from a corner of its own, so that pieces far from each other keep their digits.
    let piece = pieces(triangles);
    let mut from = BTreeMap::new();
    for (t, piece) in triangles.iter().zip(&piece) {
        let from: Vec3 = *from.entry(*piece).or_insert_with(|| vector(t.corners[0]));
        let [a, b, c] = t.corners.map(vector);
        size.area += (b - a).cross(c - a).length() / 2.0;
        let v = (a - from).dot((b - from).cross(c - from)) / 6.0;
        size.volume += v;
        size.centre = size.centre + (from * 4.0 + (a - from) + (b - from) + (c - from)) * (v / 4.0);
        for p in [a, b, c] {
            size.low = Vec3::new(size.low.x.min(p.x), size.low.y.min(p.y), size.low.z.min(p.z));
            size.high = Vec3::new(size.high.x.max(p.x), size.high.y.max(p.y), size.high.z.max(p.z));
        }
    }
    size.centre = size.centre * (1.0 / size.volume);
    size
}

/// For each triangle the number of the piece that it belongs to: pieces share no corner.
fn pieces(triangles: &[Placed]) -> Vec<usize> {
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut corners = BTreeMap::new();
    let mut parent: Vec<usize> = Vec::new();
    let numbers: Vec<[usize; 3]> = triangles
        .iter()
        .map(|t| {
            t.corners.map(|p| {
                *corners.entry(p.map(f64::to_bits)).or_insert_with(|| {
                    parent.push(parent.len());
                    parent.len() - 1
                })
            })
        })
        .collect();
    for [a, b, c] in &numbers {
        for other in [b, c] {
            let (x, y) = (find(&mut parent, *a), find(&mut parent, *other));
            parent[x] = y;
        }
    }
    numbers.iter().map(|[a, ..]| find(&mut parent, *a)).collect()
}

/// The number of pieces, and how many of them are hollow places.
fn shells(triangles: &[Placed]) -> (usize, usize) {
    let mut volumes: BTreeMap<usize, (Vec3, f64)> = BTreeMap::new();
    for (t, piece) in triangles.iter().zip(pieces(triangles)) {
        let entry = volumes.entry(piece).or_insert((vector(t.corners[0]), 0.0));
        let [a, b, c] = t.corners.map(|p| vector(p) - entry.0);
        entry.1 += a.dot(b.cross(c));
    }
    (volumes.len(), volumes.values().filter(|v| v.1 < 0.0).count())
}

/// The nearest place of the triangles to a point, and the angle of its normal to the given one, for the judges' points.
fn beside(triangles: Vec<[[f64; 3]; 3]>) -> judged::Beside {
    Box::new(move |point, normal| {
        let (p, n) = (vector(point), vector(normal));
        let mut best = (f64::MAX, f64::MAX);
        for t in &triangles {
            let [a, b, c] = t.map(vector);
            let out = (b - a).cross(c - a);
            let out = out * (1.0 / out.length());
            let q = p - out * out.dot(p - a);
            let inside = [(a, b), (b, c), (c, a)].iter().all(|&(u, v)| (v - u).cross(q - u).dot(out) >= 0.0);
            let distance = if inside {
                (p - q).length()
            } else {
                let edge = |u: Vec3, v: Vec3| {
                    let along = ((p - u).dot(v - u) / (v - u).dot(v - u)).clamp(0.0, 1.0);
                    (p - (u + (v - u) * along)).length()
                };
                edge(a, b).min(edge(b, c)).min(edge(c, a))
            };
            let turned = out.cross(n).length().atan2(out.dot(n));
            if distance < best.0 - 1e-9 || distance < best.0 + 1e-9 && turned < best.1 {
                best = (distance.min(best.0), turned);
            }
        }
        best
    })
}

fn ours(triangles: &[Placed]) -> Ours {
    let size = size(triangles);
    let list = |v: Vec3| vec![v.x, v.y, v.z];
    let (bodies, cavities) = shells(triangles);
    Ours {
        values: vec![
            ("volume".into(), vec![size.volume]),
            ("area".into(), vec![size.area]),
            ("centre".into(), list(size.centre)),
            ("box".into(), [list(size.low), list(size.high)].concat()),
            ("inertia".into(), inertia(triangles, size.centre)),
        ],
        counts: vec![("bodies".into(), bodies), ("cavities".into(), cavities)],
        beside: Some(beside(triangles.iter().map(|t| t.corners).collect())),
        without: &["faces", "edges"],
        ..Ours::default()
    }
}

/// The moments about the centre: those of x, y and z, then the negative products xy, yz and zx, of tetrahedra from the centre.
fn inertia(triangles: &[Placed], centre: Vec3) -> Vec<f64> {
    let mut sums = [[0.0; 3]; 3];
    // Each piece from a corner of its own (integrals of x_i x_j over tetrahedra), then moved to the centre of all.
    let mut about: BTreeMap<usize, (Vec3, f64, Vec3, [[f64; 3]; 3])> = BTreeMap::new();
    for (t, piece) in triangles.iter().zip(pieces(triangles)) {
        let (from, volume, first, second) =
            about.entry(piece).or_insert((vector(t.corners[0]), 0.0, Vec3::ZERO, [[0.0; 3]; 3]));
        let [a, b, c] = t.corners.map(|p| vector(p) - *from).map(|v| [v.x, v.y, v.z]);
        let v = model::signed([a, b, c]);
        let sum: [f64; 3] = std::array::from_fn(|i| a[i] + b[i] + c[i]);
        *volume += v;
        *first = *first + vector(sum) * (v / 4.0);
        for i in 0..3 {
            for j in 0..3 {
                second[i][j] += v * (sum[i] * sum[j] + a[i] * a[j] + b[i] * b[j] + c[i] * c[j]) / 20.0;
            }
        }
    }
    for (from, volume, first, second) in about.values() {
        let shift = *from - centre;
        let (d, f) = ([shift.x, shift.y, shift.z], [first.x, first.y, first.z]);
        for i in 0..3 {
            for j in 0..3 {
                sums[i][j] += second[i][j] + d[i] * f[j] + f[i] * d[j] + volume * d[i] * d[j];
            }
        }
    }
    let [[x, xy, xz], [_, y, yz], [_, _, z]] = sums;
    vec![y + z, x + z, x + y, -xy, -yz, -xz]
}

#[test]
fn judged_cases() {
    judged::compare("validate-rest-threemf", |case| -> Result<Ours, Error> {
        let mut shapes = Shapes::default();
        let body = if case.name == "frame" {
            let plate = cuboid(&mut shapes, [0.0; 3], case.three("size"));
            let tool = cuboid(&mut shapes, case.three("at"), case.three("hole"));
            body::cut(&shapes, &plate, &[&tool])?
        } else {
            cuboid(&mut shapes, [0.0; 3], case.three("size"))
        };
        let part = Part { name: "block", body: &body, look: Some(0), faces: Vec::new() };
        let mut items = vec![Item { name: "here", part: 0, place: None }];
        if case.name != "frame" {
            let moved = place(case.number("angle"), case.three("axis"), case.three("at"));
            items.push(Item { name: "there", part: 0, place: Some(moved) });
        }
        let scene = Scene {
            name: &case.name,
            program: "test",
            shapes: &shapes,
            looks: vec![look("blue", [0.0, 0.0, 1.0], 1.0)],
            parts: vec![part],
            items,
        };
        // For a reader of others: `REST_3MF=/some/folder` keeps the files. OpenSCAD reads them with `import`.
        if let Ok(folder) = std::env::var("REST_3MF") {
            std::fs::write(format!("{folder}/{}.3mf", case.name), threemf::write(&scene, &[]).unwrap()).unwrap();
        }
        let package = written(&scene);
        // The body is there once, however often it is used.
        assert_eq!((package.objects.len(), package.build.len()), (1, scene.items.len()));
        Ok(ours(&package.placed()))
    });
}

#[test]
fn names_and_colours_come_back() {
    let mut shapes = Shapes::default();
    let body = cuboid(&mut shapes, [0.0; 3], [4.0, 3.0, 2.0]);
    let names = [
        "a & b <c> \"d\" 'e'",
        "Gehäuse Ω 😀 \u{4e16}",
        "line\nbreak\ttab\rreturn",
        "  blanks around  ",
        "",
        "&amp; ]]> <!-- --> <?x?>",
    ];
    for name in names {
        let scene = Scene {
            name,
            program: name,
            shapes: &shapes,
            looks: vec![look(name, [1.0, 0.5, 0.0], 0.25)],
            parts: vec![Part { name, body: &body, look: Some(0), faces: Vec::new() }],
            items: vec![Item { name, part: 0, place: None }],
        };
        let package = written(&scene);
        assert_eq!(package.objects[0].name, name);
        assert_eq!(package.groups[&1], [Property { name: name.into(), color: [255, 128, 0, 64] }]);
        assert_eq!(package.metadata.get("Title").map(String::as_str), (!name.is_empty()).then_some(name));
    }
    // What XML cannot hold at all becomes the replacement character, and no byte of the file is lost
    let bad = "a\0b\u{1}c\u{1f}d\u{fffe}e\u{7f}";
    let scene = Scene {
        name: bad,
        program: "test",
        shapes: &shapes,
        looks: vec![look(bad, [0.0; 3], 1.0)],
        parts: vec![Part { name: bad, body: &body, look: None, faces: Vec::new() }],
        items: vec![Item { name: "", part: 0, place: None }],
    };
    let package = written(&scene);
    assert_eq!(package.objects[0].name, "a\u{fffd}b\u{fffd}c\u{fffd}d\u{fffd}e\u{7f}");
}

/// The number of the face whose centre lies furthest along `way`.
fn face(shapes: &Shapes, body: &Body, way: Vec3) -> u32 {
    let parts = topology(shapes, body).unwrap();
    let along = |i: &usize| parts.faces[*i].centre.dot(way);
    (0..parts.faces.len()).max_by(|a, b| along(a).total_cmp(&along(b))).unwrap() as u32
}

/// The area of the triangles that have this colour, `None` for those without a look.
fn area_of(triangles: &[Placed], name: Option<&str>) -> f64 {
    let one = |t: &Placed| {
        let [a, b, c] = t.corners.map(vector);
        (b - a).cross(c - a).length() / 2.0
    };
    triangles.iter().filter(|t| t.look.as_ref().map(|l| l.name.as_str()) == name).map(one).sum()
}

#[test]
fn single_faces_have_their_own_colour() {
    let mut shapes = Shapes::default();
    let [a, b, c] = [4.0, 3.0, 2.0];
    let body = cuboid(&mut shapes, [1.0, 2.0, 3.0], [a, b, c]);
    let top = face(&shapes, &body, Vec3::Z);
    let side = face(&shapes, &body, Vec3::X);
    let all = 2.0 * (a * b + b * c + c * a);
    let looks =
        vec![look("red", [1.0, 0.0, 0.0], 1.0), look("green", [0.0, 1.0, 0.0], 1.0), look("grey", [0.5; 3], 1.0)];
    // With a look for the whole body
    let mut scene = Scene {
        name: "colours",
        program: "test",
        shapes: &shapes,
        looks,
        parts: vec![Part { name: "block", body: &body, look: Some(2), faces: vec![(top, 0), (side, 1)] }],
        items: vec![Item { name: "block", part: 0, place: None }],
    };
    let triangles = written(&scene).placed();
    for (name, wanted) in [("red", a * b), ("green", b * c), ("grey", all - a * b - b * c)] {
        assert!((area_of(&triangles, Some(name)) - wanted).abs() < 1e-9, "{name}");
    }
    // The red triangles lie on top
    let red = |t: &&Placed| t.look.as_ref().is_some_and(|l| l.name == "red");
    assert!(triangles.iter().filter(red).all(|t| t.corners.iter().all(|p| p[2] == 3.0 + c)));

    // Without a look for the whole body only the two faces are coloured: the others must not take the colour of a face.
    scene.parts[0].look = None;
    let triangles = written(&scene).placed();
    assert!((area_of(&triangles, Some("red")) - a * b).abs() < 1e-9, "red: {}", area_of(&triangles, Some("red")));
    assert!((area_of(&triangles, Some("green")) - b * c).abs() < 1e-9);
    let rest = area_of(&triangles, None) + area_of(&triangles, Some("default"));
    assert!((rest - (all - a * b - b * c)).abs() < 1e-9, "the other faces: {rest}");
}

#[test]
fn a_cylinder_and_a_ball_are_within_their_facets() {
    let mut shapes = Shapes::default();
    let end = |z, radius| feature::End { centre: Vec3::new(0.0, 0.0, z), radius };
    let bar = feature::cone(&mut shapes, end(0.0, 10.0), end(20.0, 10.0)).unwrap();
    let ball = feature::sphere(&mut shapes, Vec3::new(40.0, 0.0, 0.0), 7.5).unwrap();
    let part = |name, body| Part { name, body, look: None, faces: Vec::new() };
    let scene = Scene {
        name: "round",
        program: "test",
        shapes: &shapes,
        looks: Vec::new(),
        parts: vec![part("bar", &bar), part("ball", &ball)],
        items: vec![Item { name: "bar", part: 0, place: None }, Item { name: "ball", part: 1, place: None }],
    };
    let package = written(&scene);
    let pi = std::f64::consts::PI;
    for (id, volume, area) in [
        (1, pi * 100.0 * 20.0, pi * 100.0 * 2.0 + 2.0 * pi * 10.0 * 20.0),
        (2, 4.0 / 3.0 * pi * 7.5f64.powi(3), 4.0 * pi * 56.25),
    ] {
        let only = Package {
            build: vec![package.build[id - 1]],
            metadata: package.metadata.clone(),
            groups: package.groups.clone(),
            objects: package.objects.iter().map(copy).collect(),
        };
        let found = size(&only.placed());
        // Inscribed facets within 0.002 mm: at most the area times 0.002 is lost, and nothing is added
        assert!(found.volume < volume && found.volume > volume - 0.002 * area, "{}", volume - found.volume);
        assert!(found.area < area && found.area > area * (1.0 - 2.0 * 0.002 / 7.5));
    }
}

fn copy(object: &model::Object) -> model::Object {
    model::Object {
        id: object.id,
        kind: object.kind.clone(),
        name: object.name.clone(),
        default: object.default,
        vertices: object.vertices.clone(),
        triangles: object.triangles.clone(),
        components: object.components.clone(),
    }
}

#[test]
fn places_turn_and_scale_but_never_mirror() {
    let mut shapes = Shapes::default();
    let body = cuboid(&mut shapes, [0.0; 3], [2.0, 1.0, 1.0]);
    let scene_with = |place| Scene {
        name: "places",
        program: "test",
        shapes: &shapes,
        looks: Vec::new(),
        parts: vec![Part { name: "block", body: &body, look: None, faces: Vec::new() }],
        items: vec![Item { name: "block", part: 0, place: Some(place) }],
    };
    // Scales of a millionth and of a thousand, a turn and a move: the volume grows by the determinant
    for scale in [1e-3, 1.0, 1000.0] {
        let turned = place(29.0, [2.0, -1.0, 5.0], [7.0, -8.0, 9.0]);
        let scaled = Matrix { x: turned.x * scale, y: turned.y * scale, z: turned.z * scale, origin: turned.origin };
        let found = size(&written(&scene_with(scaled)).placed());
        let volume = 2.0 * scale * scale * scale;
        assert!((found.volume / volume - 1.0).abs() < 1e-5, "{scale}: {} instead of {volume}", found.volume);
        let centre = scaled.point(Vec3::new(1.0, 0.5, 0.5));
        assert!((found.centre - centre).length() < 1e-5 + 1e-8 * scale);
    }
    let mirror = Matrix { x: -Vec3::X, ..Matrix::IDENTITY };
    let error = threemf::write(&scene_with(mirror), &[]).unwrap_err().to_string();
    assert!(error.contains("mirror"), "{error}");
}

/// The reader has to see the faults that it is there for: each change of a good model is refused, with the right words.
#[test]
fn the_reader_sees_faults() {
    let mut shapes = Shapes::default();
    let body = cuboid(&mut shapes, [0.0; 3], [2.0, 1.0, 1.0]);
    let scene = Scene {
        name: "faults",
        program: "test",
        shapes: &shapes,
        looks: vec![look("red", [1.0, 0.0, 0.0], 1.0)],
        parts: vec![Part { name: "block", body: &body, look: Some(0), faces: Vec::new() }],
        items: vec![Item { name: "block", part: 0, place: Some(place(10.0, [0.0, 0.0, 1.0], [1.0, 2.0, 3.0])) }],
    };
    let file = threemf::write(&scene, &[]).unwrap();
    let files = zip_reader::read(&file).unwrap();
    let text = |name: &str| String::from_utf8(files.iter().find(|f| f.0 == name).unwrap().1.clone()).unwrap();
    let repacked = |model: &str| {
        let changed: Vec<(String, String)> = files
            .iter()
            .map(|(name, _)| {
                let data = if name.ends_with(".model") { model.to_string() } else { text(name) };
                (name.clone(), data)
            })
            .collect();
        let list: Vec<io::zip::File> = changed
            .iter()
            .map(|(name, data)| io::zip::File { name, data: data.as_bytes(), compressed: true })
            .collect();
        io::zip::write(&list).unwrap()
    };
    let good = text("3D/3dmodel.model");
    model::read(&repacked(&good)).unwrap();
    let first = good.lines().find(|l| l.contains("<triangle ")).unwrap();
    let swapped = first.replace("v1=", "vx=").replace("v2=", "v1=").replace("vx=", "v2=");
    let rules: [(&str, &str, &str); 14] = [
        ("unit=\"millimeter\"", "unit=\"inch\"", "unit"),
        (first, "", "not closed"),
        (first, &swapped, "used twice the same way"),
        ("v1=\"0\"", "v1=\"99\"", "out of range"),
        ("<object id=\"2\"", "<object id=\"1\"", "twice"),
        ("pid=\"1\" pindex=\"0\"", "pid=\"7\" pindex=\"0\"", "no group"),
        ("pid=\"1\" pindex=\"0\"", "pid=\"1\" pindex=\"1\"", "out of range"),
        ("#FF0000", "#FF000", "color"),
        ("transform=\"", "transform=\"1 ", "not 12 numbers"),
        ("transform=\"0.984807753", "transform=\"-0.984807753", "determinant"),
        ("objectid=\"2\"", "objectid=\"3\"", "unknown object"),
        ("name=\"red\"", "name=\"<\"", "xml"),
        ("name=\"block\"", "name=\"block\" name=\"block\"", "twice"),
        ("core/2015/02", "core/2016/02", "schema"),
    ];
    for (from, to, words) in rules {
        assert!(good.contains(from), "{from} is not in the model");
        let changed = good.replacen(from, to, 1);
        let error = model::read(&repacked(&changed)).unwrap_err();
        assert!(error.contains(words), "{from} -> {to}: {error}");
    }
    // A changed byte of the packed data or of the checksum is seen
    let mut damaged = file.clone();
    let at = damaged.windows(4).position(|w| w == b"PK\x01\x02").unwrap() + 16;
    damaged[at] ^= 1;
    assert!(model::read(&damaged).unwrap_err().contains("zip"));
    let mut damaged = file.clone();
    damaged[60] ^= 0x40;
    assert!(model::read(&damaged).is_err());
}
