// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The writers, with scenes, models and pictures that do not hold together.

use crate::{Row, said, table};
use body::{Body, Coarse, Shapes, topology};
use geom::{Curve, Frame, Segment};
use io::exact::{Color, Instance, Model, Product};
use io::glb::{Glb, Mesh, Node, Shape};
use io::json::Json;
use io::step::{self, Header};
use io::store::{self, Pick, Ruler, Worn};
use io::{Assembly, Item, Look, Part, Scene, Use, dxf, glb, png, stl, threemf, zip};
use num::{Matrix, Vec2, Vec3};
use std::collections::BTreeMap;

pub fn cube(shapes: &mut Shapes) -> Body {
    feature::cuboid(shapes, &Frame::WORLD, Vec3::new(2.0, 3.0, 4.0)).unwrap()
}

pub fn look(name: &str, part: f64) -> Look {
    Look { color: Color { name: name.into(), rgb: [part, 0.5, 0.5], opacity: 1.0 }, metalness: 0.0, roughness: 0.5 }
}

pub fn scene<'a>(shapes: &'a Shapes, body: &'a Body) -> Scene<'a> {
    Scene {
        name: "cube",
        program: "test",
        shapes,
        looks: vec![look("red", 1.0)],
        parts: vec![Part { name: "cube", body, look: Some(0), faces: Vec::new() }],
        items: vec![Item { name: "cube", part: 0, place: None }],
    }
}

/// The scene writers, each with the whole of one scene.
fn writers(scene: &Scene) -> [Result<(), String>; 5] {
    [
        said(stl::write(scene)),
        said(threemf::write(scene, &[])),
        said(glb::write(scene)),
        said(step::model(scene)),
        said(store::write(scene, &vec![None; scene.parts.len()], None)),
    ]
}

/// Every writer says no to each of these scenes, and its error has the word.
#[test]
fn scenes_that_do_not_hold_together() {
    let mut shapes = Shapes::default();
    let body = cube(&mut shapes);
    let mut spoiled: Vec<(&str, Body)> = Vec::new();
    for (name, value) in [("NaN", f64::NAN), ("infinite", f64::INFINITY)] {
        let mut bad = body.clone();
        bad.mesh.points[0].y = value;
        spoiled.push((name, bad));
    }
    let mut bad = body.clone();
    bad.mesh.triangles[1][2] = 1000;
    spoiled.push(("corner", bad));
    let mut bad = body.clone();
    bad.mesh.triangles.clear();
    spoiled.push(("empty", bad));
    let mut open = body.clone();
    open.mesh.triangles[0].swap(0, 1);
    for (writer, answer) in [
        ("3mf", said(threemf::write(&scene(&shapes, &open), &[]))),
        ("step", said(step::model(&scene(&shapes, &open)))),
    ] {
        assert!(answer.as_ref().is_err_and(|e| e.contains("open")), "{writer}: {answer:?}");
    }
    let mut cases: Vec<(String, Scene, &str)> = spoiled
        .iter()
        .map(|(name, body)| {
            let word = match *name {
                "corner" => "point",
                "empty" => "triangle",
                _ => "number",
            };
            (name.to_string(), scene(&shapes, body), word)
        })
        .collect();
    let mut add = |name: &str, change: &dyn Fn(&mut Scene), word| {
        let mut one = scene(&shapes, &body);
        change(&mut one);
        cases.push((name.to_string(), one, word));
    };
    add("no items", &|s| s.items.clear(), "nothing");
    add("unknown part", &|s| s.items[0].part = 1, "");
    add("unknown look", &|s| s.parts[0].look = Some(1), "look");
    add("unknown look of a face", &|s| s.parts[0].faces = vec![(0, usize::MAX)], "look");
    add("NaN colour", &|s| s.looks[0].color.rgb[0] = f64::NAN, "number");
    add("infinite roughness", &|s| s.looks[0].roughness = f64::INFINITY, "number");
    add("NaN place", &|s| s.items[0].place = Some(Matrix { origin: Vec3::X * f64::NAN, ..Matrix::IDENTITY }), "");
    let mut wrong = Vec::new();
    for (name, one, word) in &cases {
        for (writer, answer) in ["stl", "3mf", "glb", "step", "store"].into_iter().zip(writers(one)) {
            // The store takes a scene without items, and a body without triangles: a place of nothing is one
            if writer == "store" && ["no items", "empty"].contains(&name.as_str()) {
                continue;
            }
            match answer {
                Ok(()) => wrong.push(format!("{writer} {name}: no error")),
                Err(error) if !error.contains(word) => wrong.push(format!("{writer} {name}: {error}")),
                Err(_) => {}
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A body of another `Shapes`, and a face that is not there.
#[test]
fn bodies_of_other_shapes_and_faces_that_are_not_there() {
    let mut shapes = Shapes::default();
    let body = cube(&mut shapes);
    let nothing = Shapes::default();
    let mut rows: Vec<Row> = Vec::new();
    for (writer, word) in [("3mf", "face"), ("glb", "face"), ("step", "face")] {
        let shapes = &shapes;
        let body = &body;
        rows.push((
            writer,
            Box::new(move || {
                let mut one = scene(shapes, body);
                one.parts[0].faces = vec![(6, 0)];
                match writer {
                    "3mf" => said(threemf::write(&one, &[])),
                    "glb" => said(glb::write(&one)),
                    _ => said(step::model(&one)),
                }
            }),
            word,
        ));
    }
    rows.push((
        "3mf of other shapes",
        Box::new(|| {
            let mut one = scene(&nothing, &body);
            one.parts[0].faces = vec![(0, 0)];
            said(threemf::write(&one, &[]))
        }),
        "surface",
    ));
    rows.push((
        "store of other shapes",
        Box::new(|| said(store::write(&scene(&nothing, &body), &[None], None))),
        "surface",
    ));
    rows.push((
        "glb shape of other shapes",
        Box::new(|| said(Shape::new(&nothing, &body, &BTreeMap::new()))),
        "surface",
    ));
    table(rows);
    // Without their surfaces the triangles are still the body: STEP and GLB write them flat, and say so
    let made = step::model(&scene(&nothing, &body)).unwrap();
    assert!(made.notes.iter().any(|note| note.contains("cube")), "{:?}", made.notes);
    assert_eq!(made.model.products[0].bodies[0].faces.len(), 6);
    let file = glb::write(&scene(&nothing, &body)).unwrap();
    assert!(String::from_utf8_lossy(&file).contains("triangles only"));
}

#[test]
fn facts_and_names_of_3mf() {
    let mut shapes = Shapes::default();
    let body = cube(&mut shapes);
    let facts = |name: &'static str| {
        let (shapes, body) = (&shapes, &body);
        Box::new(move || said(threemf::write(&scene(shapes, body), &[(name, "x")])))
    };
    table(vec![
        ("an empty name of a fact", facts(""), "standard"),
        ("a name of its own", facts("Colour"), "standard"),
        ("a name with a prefix that is not declared", facts("my:colour"), "standard"),
    ]);
}

#[test]
fn stl_units() {
    let mut shapes = Shapes::default();
    let body = cube(&mut shapes);
    let unit = |size: f64| {
        let (shapes, body) = (&shapes, &body);
        Box::new(move || said(stl::write_in(&scene(shapes, body), "odd", size)))
    };
    table(vec![
        ("0", unit(0.0), "size"),
        ("negative", unit(-1.0), "size"),
        ("NaN", unit(f64::NAN), "size"),
        ("infinite", unit(f64::INFINITY), "size"),
        ("tiny", unit(1e-300), "too far away"),
    ]);
}

fn glb_of(shape: Shape) -> Glb {
    Glb {
        program: "test".into(),
        about: Json::Null,
        materials: Vec::new(),
        shapes: vec![shape],
        meshes: vec![Mesh { name: "a".into(), shape: 0, material: None, topology: None }],
        nodes: vec![Node { name: "a".into(), mesh: 0, place: None, extras: Json::Null }],
    }
}

#[test]
fn glb_files_by_hand() {
    let good = Shape {
        points: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        triangles: vec![0, 1, 2],
        ..Shape::default()
    };
    glb_of(good.clone()).write().unwrap();
    let shape = |change: &dyn Fn(&mut Shape)| {
        let mut shape = good.clone();
        change(&mut shape);
        glb_of(shape)
    };
    let glb = |change: &dyn Fn(&mut Glb)| {
        let mut glb = glb_of(good.clone());
        change(&mut glb);
        glb
    };
    let cases = [
        ("a corner", shape(&|s| s.triangles[0] = 3), "point"),
        ("two corners", shape(&|s| _ = s.triangles.pop()), "point"),
        ("no triangles", shape(&|s| s.triangles.clear()), "triangles"),
        ("NaN", shape(&|s| s.points[0][0] = f32::NAN), "number"),
        ("normals", shape(&|s| s.normals = vec![[0.0, 0.0, 1.0]]), "normal"),
        ("lines", shape(&|s| s.lines = vec![[0.0; 3]]), "line"),
        ("an unknown shape", glb(&|g| g.meshes[0].shape = 1), "shape"),
        ("an unknown material", glb(&|g| g.meshes[0].material = Some(0)), "material"),
        ("an unknown mesh", glb(&|g| g.nodes[0].mesh = 7), "mesh"),
        (
            "a place of NaN",
            glb(&|g| g.nodes[0].place = Some(Matrix { x: Vec3::X * f64::NAN, ..Matrix::IDENTITY })),
            "NaN",
        ),
        ("about NaN", glb(&|g| g.about = Json::Number(f64::NAN)), "NaN"),
    ];
    table(
        cases
            .into_iter()
            .map(|(name, glb, word)| -> Row { (name, Box::new(move || said(glb.write())), word) })
            .collect(),
    );
}

#[test]
fn lighter_shapes() {
    let mut shapes = Shapes::default();
    let body = cube(&mut shapes);
    let found = topology(&shapes, &body).unwrap();
    let names = BTreeMap::from([(99u32, "red")]);
    let coarse = Coarse { distance: 0.1, angle: 0.2, normals: 0.1 };
    table(vec![
        ("a face that is not there", Box::new(|| said(Shape::new(&shapes, &body, &names))), "face"),
        ("the same, lighter", Box::new(|| said(Shape::light(&shapes, &body, &found, &names, &coarse))), "face"),
    ]);
}

fn product(name: &str) -> Product {
    Product { name: name.into(), ..Product::default() }
}

#[test]
fn step_models_by_hand() {
    let mut shapes = Shapes::default();
    let body = cube(&mut shapes);
    let good = step::model(&scene(&shapes, &body)).unwrap().model;
    step::write(&good, &Header::default()).unwrap();
    let changed = |change: &dyn Fn(&mut Model)| {
        let mut model = good.clone();
        change(&mut model);
        model
    };
    let cases = [
        ("empty", Model::default(), "nothing"),
        ("no roots are fine, no products not", Model { products: vec![], roots: vec![0] }, "nothing"),
        ("a NaN corner", changed(&|m| m.products[0].bodies[0].corners[0].x = f64::NAN), "number"),
        ("a huge corner", changed(&|m| m.products[0].bodies[0].corners[0].x = f64::INFINITY), "number"),
        ("a NaN end of an edge", changed(&|m| m.products[0].bodies[0].edges[0].curve.end = f64::NAN), "number"),
        (
            "a NaN line",
            changed(&|m| {
                let edge = &mut m.products[0].bodies[0].edges[0].curve;
                let line = Curve::Line { origin: Vec3::ZERO, direction: Vec3::X * f64::NAN };
                *edge = Segment { curve: line, start: 0.0, end: 1.0 };
            }),
            "number",
        ),
        (
            "a NaN frame of a face",
            changed(&|m| {
                let frame = Frame { origin: Vec3::X * f64::NAN, ..Frame::WORLD };
                m.products[0].bodies[0].faces[0].surface = geom::Surface::Plane { frame };
            }),
            "number",
        ),
        ("an edge of a corner that is not there", changed(&|m| m.products[0].bodies[0].edges[0].start = 99), "corner"),
        ("a shell of a face that is not there", changed(&|m| m.products[0].bodies[0].shells[0].faces[0] = 99), "face"),
        ("a face twice", changed(&|m| m.products[0].bodies[0].shells[0].faces[1] = 0), "twice"),
        ("no shells", changed(&|m| m.products[0].bodies[0].shells.clear()), "faces"),
        (
            "a part of an unknown product",
            changed(&|m| {
                m.products[0].parts = vec![Instance { name: "p".into(), product: 9, place: Matrix::IDENTITY }]
            }),
            "list",
        ),
        (
            "a product in itself",
            changed(&|m| {
                m.products[0].parts = vec![Instance { name: "p".into(), product: 0, place: Matrix::IDENTITY }]
            }),
            "itself",
        ),
        (
            "a mirrored part",
            changed(&|m| {
                m.products.push(product("outer"));
                let place = Matrix { x: -Vec3::X, ..Matrix::IDENTITY };
                m.products[1].parts = vec![Instance { name: "p".into(), product: 0, place }];
            }),
            "mirrors",
        ),
        (
            "a part at NaN",
            changed(&|m| {
                m.products.push(product("outer"));
                let place = Matrix { origin: Vec3::X * f64::NAN, ..Matrix::IDENTITY };
                m.products[1].parts = vec![Instance { name: "p".into(), product: 0, place }];
            }),
            "number",
        ),
    ];
    table(
        cases
            .into_iter()
            .map(|(name, model, word)| -> Row {
                (name, Box::new(move || said(step::write(&model, &Header::default()))), word)
            })
            .collect(),
    );
    // Numbers that the file does not hold may be anything: the file is read again as it was
    let mut unused = good.clone();
    unused.roots = vec![5];
    let file = step::write(&unused, &Header::default()).unwrap();
    assert_eq!(step::read(&file).unwrap().model.products[0].bodies[0].faces.len(), 6);
    let mut rows: Vec<Row> = Vec::new();
    for (name, accuracy) in [("negative", -1.0), ("NaN", f64::NAN), ("infinite", f64::INFINITY)] {
        let good = &good;
        rows.push((
            name,
            Box::new(move || said(step::write(good, &Header { accuracy, ..Header::default() }))),
            "accuracy",
        ));
    }
    table(rows);
}

#[test]
fn assemblies_that_do_not_hold_together() {
    let mut shapes = Shapes::default();
    let body = cube(&mut shapes);
    let scene = scene(&shapes, &body);
    let good = || {
        let mut one = Assembly::new("all");
        one.items = vec![0];
        one
    };
    let run = |assembly: Assembly, topologies: usize| {
        let scene = &scene;
        Box::new(move || {
            said(step::assembly(scene, &vec![None; topologies], &assembly))?;
            said(store::write(scene, &[None], Some(&assembly)))
        })
    };
    assert!(said(step::assembly(&scene, &[None], &good())).is_ok());
    let changed = |change: &dyn Fn(&mut Assembly)| {
        let mut one = good();
        change(&mut one);
        one
    };
    let use_of = |around| Use { name: "u".into(), component: 0, around, place: Matrix::IDENTITY };
    table(vec![
        ("nothing at all", run(Assembly::default(), 1), "component"),
        ("no uses, no items", run(changed(&|a| a.uses.clear()), 1), "component"),
        ("an item too many", run(changed(&|a| a.items = vec![0, 0]), 1), "components for 2"),
        ("an unknown use", run(changed(&|a| a.items = vec![9]), 1), "not there"),
        ("an unknown component", run(changed(&|a| a.uses[0].component = 3), 1), "number"),
        ("a use around itself", run(changed(&|a| a.uses.push(use_of(Some(1)))), 1), "comes before"),
        ("two documents", run(changed(&|a| a.uses.push(use_of(None))), 1), "comes before"),
        ("a moved document", run(changed(&|a| a.uses[0].place.origin = Vec3::X), 1), "unmoved"),
        ("a place of NaN", run(changed(&|a| a.uses[0].place.origin = Vec3::X * f64::NAN), 1), "numbers"),
        ("faces for too many", run(good(), 3), "faces for 3"),
    ]);
}

#[test]
fn a_store_and_its_ruler() {
    let mut shapes = Shapes::default();
    let body = cube(&mut shapes);
    let found = topology(&shapes, &body).unwrap();
    let one = scene(&shapes, &body);
    let file = store::write(&one, &[Some(&found)], None).unwrap();
    let stored = || store::read(&file).unwrap();
    let looks = || vec![look("a", 0.5)];
    table(vec![
        ("no topologies", Box::new(|| said(store::write(&one, &[], None))), "faces for 0"),
        ("too many", Box::new(|| said(store::write(&one, &[None, None], None))), "faces for 2"),
        ("too few worn", Box::new(|| said(stored().dressed(looks(), &[]))), "looks for 0"),
        (
            "an unknown look worn",
            Box::new(|| {
                let stored = stored();
                let worn = Worn { look: Some(5), faces: Vec::new() };
                let dressed = stored.dressed(looks(), &[Some(worn)]).map_err(|e| e.to_string())?;
                said(glb::write(&dressed.scene))
            }),
            "look",
        ),
        (
            "a changed store",
            Box::new(|| {
                let mut stored = stored();
                stored.items[0].part = 4;
                said(Ruler::new(stored))
            }),
            "body that is not there",
        ),
        (
            "an unknown body",
            Box::new(|| said(Ruler::new(stored()).and_then(|mut r| r.one(("no", Pick::Body))))),
            "no body",
        ),
        ("face 6", Box::new(|| said(Ruler::new(stored()).and_then(|mut r| r.one(("cube", Pick::Face(6)))))), "face 6"),
        (
            "edge 12",
            Box::new(|| said(Ruler::new(stored()).and_then(|mut r| r.one(("cube", Pick::Edge(12)))))),
            "edge 12",
        ),
        (
            "one point",
            Box::new(|| said(Ruler::new(stored()).and_then(|mut r| r.one(("cube", Pick::Point(Vec3::X)))))),
            "",
        ),
        (
            "a point of NaN",
            Box::new(|| {
                let mut ruler = Ruler::new(stored()).map_err(|e| e.to_string())?;
                let nan = Pick::Point(Vec3::X * f64::NAN);
                said(ruler.between([("cube", nan), ("cube", Pick::Face(0))]))
            }),
            "number",
        ),
    ]);
}

#[test]
fn outlines_zips_and_pictures() {
    let corner = |x: f64, y: f64| dxf::Corner { point: Vec2::new(x, y), bulge: 0.0 };
    let square = vec![corner(0.0, 0.0), corner(1.0, 0.0), corner(1.0, 1.0)];
    let layer = |name: &str, outline: Vec<dxf::Corner>| dxf::Layer { name: name.into(), outlines: vec![outline] };
    let write = |layers: Vec<dxf::Layer>| Box::new(move || said(dxf::write("test", &layers)));
    let line = |a: Vec3, b: Vec3| {
        let d = b - a;
        Segment { curve: Curve::Line { origin: a, direction: d * (1.0 / d.length()) }, start: 0.0, end: d.length() }
    };
    let outline = |pieces: Vec<Segment>| Box::new(move || said(dxf::outline(&pieces)));
    let picture = |width: usize, height: usize, dots: usize| {
        Box::new(move || said(png::write(&png::Picture { width, height, dots: vec![[0; 4]; dots] })))
    };
    let file =
        |name: &'static str| Box::new(move || said(zip::write(&[zip::File { name, data: b"x", compressed: false }])));
    let nan = Vec3::X * f64::NAN;
    table(vec![
        ("no layer", write(vec![]), "no layer"),
        ("a layer without a name", write(vec![layer("", square.clone())]), "name"),
        ("a layer with a line break", write(vec![layer("a\nb", square.clone())]), "name"),
        ("a layer of 32 letters", write(vec![layer(&"a".repeat(32), square.clone())]), "name"),
        ("one name twice", write(vec![layer("a", square.clone()), layer("a", square.clone())]), "two layers"),
        ("one corner", write(vec![layer("a", vec![corner(0.0, 0.0)])]), "corners"),
        ("a corner of NaN", write(vec![layer("a", vec![corner(f64::NAN, 0.0), corner(1.0, 0.0)])]), "numbers"),
        ("an open outline", outline(vec![line(Vec3::ZERO, Vec3::X), line(Vec3::X, Vec3::Y)]), "closed"),
        ("an outline of NaN", outline(vec![line(nan, nan)]), "numbers"),
        (
            "an outline above the plane",
            outline(vec![line(Vec3::Z, Vec3::Z + Vec3::X), line(Vec3::Z + Vec3::X, Vec3::Z)]),
            "plane",
        ),
        ("a picture without dots", picture(0, 0, 0), "no dots"),
        ("a picture of another size", picture(2, 2, 3), "fit"),
        ("a picture too large", picture(usize::MAX, 2, 1), "large"),
        ("a name that is empty", file(""), "name"),
        ("a name that leads out", file("../a"), "name"),
        ("a name from the root", file("/a"), "name"),
    ]);
}
