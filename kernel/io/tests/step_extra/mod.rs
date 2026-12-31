// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The models and what stands beside their bodies, for the files that this kernel writes for OpenCascade to read.
// Not every test that takes these in uses all of them
#![allow(dead_code)]

use geom::{Curve, Frame, Segment, Spline};
use io::exact::{Color, Model};
use io::step::{Document, Extra, Layer, Made, Material, Property, Shape, Single, Spot, Thing, Value, model};
use io::{Item, Look, Part, Scene};
use num::{Matrix, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

/// Boxes with these names and sizes, one product each, under one assembly when there are several.
fn boxes(all: &[(&str, [f64; 3], f64)], color: Option<[f64; 3]>) -> Model {
    let mut shapes = body::Shapes::default();
    let bodies: Vec<body::Body> = all
        .iter()
        .map(|(_, [x, y, z], _)| {
            let size = Vec3::new(*x, *y, *z);
            let place = Frame { origin: size * 0.5, ..Frame::WORLD };
            feature::cuboid(&mut shapes, &place, size).unwrap()
        })
        .collect();
    let looks: Vec<Look> = color
        .into_iter()
        .map(|rgb| Look { color: Color { name: "paint".into(), rgb, opacity: 1.0 }, metalness: 0.0, roughness: 0.5 })
        .collect();
    let parts = all.iter().zip(&bodies).map(|((name, ..), body)| Part {
        name,
        body,
        look: (!looks.is_empty()).then_some(0),
        faces: Vec::new(),
    });
    let names: Vec<String> = all.iter().map(|one| format!("{} here", one.0)).collect();
    let items = all.iter().enumerate().map(|(i, (_, _, at))| Item {
        name: &names[i],
        part: i,
        place: (*at != 0.0).then(|| Matrix { origin: Vec3::X * *at, ..Matrix::IDENTITY }),
    });
    let scene = Scene {
        name: "Gruppe",
        program: "test",
        shapes: &shapes,
        parts: parts.collect(),
        items: items.collect(),
        looks,
    };
    let Made { model, notes } = model(&scene).unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    model
}

fn spot(product: usize, thing: Thing) -> Spot {
    Spot { product, thing }
}

fn layer(name: &str, on: Vec<Spot>) -> Layer {
    Layer { name: name.into(), about: "made by hand".into(), on }
}

fn color(name: &str, rgb: [f64; 3]) -> Option<Color> {
    Some(Color { name: name.into(), rgb, opacity: 1.0 })
}

fn line(from: Vec3, to: Vec3) -> Segment {
    let direction = (to - from).unit().unwrap();
    Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: (to - from).length() }
}

fn single(product: usize, name: &str, color: Option<Color>, shape: Shape) -> Single {
    Single { product, name: name.into(), color, shape }
}

/// A polyline, a circle, a quarter of an ellipse walked backwards, an arc and a spline.
fn curves(product: usize) -> Vec<Single> {
    let turned = Frame::new(Vec3::new(0.0, 0.0, 5.0), Vec3::Z, Vec3::X).unwrap();
    let chain =
        vec![line(Vec3::ZERO, Vec3::new(30.0, 0.0, 0.0)), line(Vec3::new(30.0, 0.0, 0.0), Vec3::new(30.0, 40.0, 0.0))];
    let ring = Segment { curve: Curve::Circle { frame: turned, radius: 5.0 }, start: 0.0, end: TAU };
    let bow = Segment { curve: Curve::Ellipse { frame: turned, major: 8.0, minor: 8.0 }, start: FRAC_PI_2, end: 0.0 };
    let points = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [20.0, 0.0, 0.0], [30.0, 0.0, 0.0]];
    let straight = Spline {
        degree: 3,
        knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        points: points.iter().map(|&[x, y, z]| Vec3::new(x, y, z)).collect(),
        weights: Vec::new(),
    };
    let spline = Segment { curve: Curve::Spline(Arc::new(straight)), start: 0.0, end: 1.0 };
    vec![
        single(product, "path", color("blue", [0.0, 0.0, 1.0]), Shape::Curve(chain)),
        single(product, "ring", None, Shape::Curve(vec![ring])),
        single(product, "bow", color("red", [1.0, 0.0, 0.0]), Shape::Curve(vec![bow])),
        single(product, "straight", None, Shape::Curve(vec![spline])),
    ]
}

fn points(product: usize) -> Vec<Single> {
    vec![
        single(product, "one", None, Shape::Point(Vec3::new(1.0, 2.0, 3.0))),
        single(product, "Ω", color("green", [0.0, 1.0, 0.0]), Shape::Point(Vec3::new(-4.0, 5.5, 6.0))),
    ]
}

fn material(name: &str, about: &str, density: f64, on: Vec<Spot>) -> Material {
    Material { name: name.into(), about: about.into(), density: Some(density), on }
}

fn property(name: &str, value: Value, on: Spot) -> Property {
    Property { name: name.into(), value, on }
}

fn checks(on: Spot) -> [Property; 3] {
    [
        property("volume measure", Value::Volume(6000.0), on),
        property("surface area measure", Value::Area(2200.0), on),
        property("centre point", Value::Place(Vec3::new(5.0, 10.0, 15.0)), on),
    ]
}

const BLOCK: (&str, [f64; 3], f64) = ("Würfel Ω", [10.0, 20.0, 30.0], 0.0);
const PLATE: (&str, [f64; 3], f64) = ("plate", [40.0, 30.0, 1.0], 50.0);

/// The files that `write` makes for the cases, by their names.
pub const OURS: [&str; 8] = [
    "ours_layers",
    "ours_materials",
    "ours_checked",
    "ours_checked_part",
    "ours_wires",
    "ours_points",
    "ours_hidden",
    "ours_all",
];

/// The model and the rest of one file.
pub fn scene(name: &str) -> (Model, Extra) {
    let mut extra = Extra::default();
    // Of one box the box is the product 0; of two the assembly is 0 and the boxes are 1 and 2
    let model = match name {
        "ours_layers" => {
            let mut model = boxes(&[BLOCK, PLATE], None);
            model.products[1].bodies[0].faces[0].name = "floor é".into();
            model.products[1].bodies[0].faces[1].name = "lid".into();
            extra.layers = vec![
                layer("outer", vec![spot(1, Thing::Body(0))]),
                layer("marks Ω", vec![spot(1, Thing::Face(0, 0)), spot(1, Thing::Face(0, 1))]),
                layer("plates", vec![spot(2, Thing::Body(0))]),
            ];
            model
        }
        "ours_materials" => {
            let model = boxes(&[BLOCK, PLATE], None);
            extra.materials = vec![
                material("Steel", "S235", 7.85, vec![spot(1, Thing::Product)]),
                material("Aluminium", "EN AW-6060", 2.7, vec![spot(2, Thing::Product)]),
            ];
            model
        }
        "ours_checked" => {
            let model = boxes(&[BLOCK], None);
            extra.properties = checks(spot(0, Thing::Body(0))).to_vec();
            model
        }
        "ours_checked_part" => {
            let model = boxes(&[BLOCK], None);
            extra.properties = checks(spot(0, Thing::Product)).to_vec();
            model
        }
        "ours_wires" => {
            let model = boxes(&[BLOCK], None);
            extra.singles = curves(0);
            extra.layers = vec![layer("wires", (0..4).map(|i| spot(0, Thing::Single(i))).collect())];
            model
        }
        "ours_points" => {
            let model = boxes(&[BLOCK], None);
            extra.singles = points(0);
            model
        }
        "ours_hidden" => {
            let model = boxes(&[BLOCK, PLATE], Some([1.0, 0.5, 0.0]));
            extra.hidden = vec![spot(2, Thing::Body(0))];
            extra.layers = vec![layer("spare", vec![spot(2, Thing::Body(0))])];
            model
        }
        _ => {
            // No face has a name here: OpenCascade loses those of a part that has curves beside its bodies
            let model = boxes(&[BLOCK, PLATE], None);
            extra.singles = [curves(1), points(2)].concat();
            extra.layers = vec![
                layer("all", vec![spot(1, Thing::Product), spot(2, Thing::Body(0))]),
                layer("lines", vec![spot(1, Thing::Single(0)), spot(2, Thing::Single(4))]),
                Layer { name: "empty".into(), ..Layer::default() },
            ];
            extra.materials = vec![material("Steel", "", 7.85, vec![spot(1, Thing::Product), spot(2, Thing::Product)])];
            let face = spot(1, Thing::Face(0, 2));
            extra.properties = [
                checks(spot(1, Thing::Body(0))).to_vec(),
                vec![
                    property("Part number", Value::Text("A-17 é".into()), spot(1, Thing::Product)),
                    property("Count", Value::Number(3.0), spot(2, Thing::Product)),
                    property("roughness", Value::Length(0.0032), face),
                    property("painted area", Value::Area(12.5), face),
                    property("displaced", Value::Volume(2.5), spot(2, Thing::Body(0))),
                    property("lift point", Value::Place(Vec3::new(1.0, 2.0, 3.0)), spot(2, Thing::Product)),
                    property("edge note", Value::Text("sharp".into()), spot(1, Thing::Edge(0, 0))),
                    property("corner note", Value::Text("round".into()), spot(1, Thing::Corner(0, 0))),
                    property("curve note", Value::Text("guide".into()), spot(1, Thing::Single(0))),
                    property("material_property", Value::Text("not one".into()), spot(1, Thing::Product)),
                    property("", Value::Number(-1.5), spot(1, Thing::Product)),
                ],
            ]
            .concat();
            extra.documents = vec![
                Document { name: "drawing 1.pdf".into(), about: "PDF".into(), on: vec![spot(1, Thing::Product)] },
                Document { name: "notes.txt".into(), about: String::new(), on: Vec::new() },
                Document {
                    name: "both.step".into(),
                    about: "STEP AP214".into(),
                    on: vec![spot(1, Thing::Product), spot(2, Thing::Product)],
                },
            ];
            extra.hidden = vec![spot(1, Thing::Face(0, 2)), spot(1, Thing::Single(1)), spot(2, Thing::Product)];
            model
        }
    };
    (model, extra)
}
