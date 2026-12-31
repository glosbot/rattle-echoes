// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! DXF files read and written, and sizes looked up in them, beside OpenCascade, OpenSCAD and formulas. The cases come
//! from `cases/judges/ops/dxf_*.py`, the files from `cases/judged/dxf_files`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::Shapes;
use feature::{Extrude, extrude};
use geom::{Curve, Frame, Segment, Spline};
use io::dxf::{
    self, Block, Choice, Colour, Corner, Dimension, Document, Entity, Fill, Hatch, How, Insert, LayerStyle, Measured,
    Polyline, Shape, Text, Units, Version,
};
use judged::{Case, Ours};
use num::{Error, Result, Vec2, Vec3};
use sketch::Area;
use std::f64::consts::TAU;
use std::sync::Arc;

/// The folder with the files that the cases read.
const FILES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../cases/judged/dxf_files");

fn bytes(name: &str) -> Vec<u8> {
    let path = format!("{FILES}/{name}");
    std::fs::read(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn open(name: &str) -> Result<Document> {
    Ok(dxf::read(&bytes(name))?)
}

/// What the case takes of its file.
struct Taken {
    layers: Vec<&'static str>,
    origin: Vec2,
    scale: f64,
}

fn taken(case: &Case) -> Taken {
    let mut taken = Taken { layers: Vec::new(), origin: Vec2::ZERO, scale: 1.0 };
    if case.name == "layers" {
        assert_eq!(case.word("layer"), "cut");
        taken.layers.push("cut");
    }
    if case.name == "origin_scale" {
        let [x, y] = case.two("origin");
        (taken.origin, taken.scale) = (Vec2::new(x, y), case.number("scale"));
    }
    taken
}

fn areas(document: &Document, taken: &Taken) -> Result<(Vec<Area>, dxf::Sketch)> {
    let layers = (!taken.layers.is_empty()).then_some(&taken.layers[..]);
    let choice = Choice { layers, origin: taken.origin, scale: taken.scale, ..Choice::default() };
    let sketch = document.sketch(&choice)?;
    Ok((sketch.filled()?, sketch))
}

/// The filled areas as plates of this height.
fn plates(areas: &[Area], height: f64) -> Result<Ours> {
    if areas.is_empty() {
        return Ok(Ours::default());
    }
    let mut shapes = Shapes::default();
    let mut bodies = Vec::new();
    for area in areas {
        let place = area.place_in(&Frame::WORLD);
        let step = Extrude { place, borders: &area.borders, start: 0.0, end: height, taper: [0.0; 2], solid: true };
        bodies.push(extrude(&mut shapes, &step)?);
    }
    let whole = body::join(&shapes, &bodies.iter().collect::<Vec<_>>())?;
    ours::body(&shapes, &whole)
}

fn read(case: &Case) -> Result<Ours> {
    let document = open(case.word("file"))?;
    let (areas, sketch) = areas(&document, &taken(case))?;
    assert!(document.left_out.is_empty(), "{}: left out: {:?}", case.name, document.left_out);
    assert_eq!(sketch.loose.is_empty(), case.name != "open_contour", "{}: loose ends {:?}", case.name, sketch.loose);
    assert_eq!(sketch.twice, if case.name == "doubled" { 2 } else { 0 }, "{}: curves drawn twice", case.name);
    plates(&areas, case.number("h"))
}

#[test]
fn dxf_read() {
    judged::compare("dxf_read", read);
}

/// A refusal says what is wrong and where.
#[test]
fn refusals_name_the_fault() {
    let said = |name: &str| match open(name).and_then(|document| areas(&document, &taken_all())) {
        Ok(_) => panic!("{name} is not refused"),
        Err(error) => error.to_string(),
    };
    assert!(said("damaged.dxf").contains("line "), "{}", said("damaged.dxf"));
    assert!(said("bad_number.dxf").contains("needs a number"), "{}", said("bad_number.dxf"));
    assert!(said("branching.dxf").contains("more than two curves meet"), "{}", said("branching.dxf"));
}

fn taken_all() -> Taken {
    Taken { layers: Vec::new(), origin: Vec2::ZERO, scale: 1.0 }
}

fn lookup(case: &Case) -> Result<Ours> {
    let document = open(case.word("file"))?;
    let [x, y] = case.two("origin");
    let (origin, scale) = (Vec2::new(x, y), case.number("scale"));
    if case.name.starts_with("cross") {
        let choice = Choice { layers: Some(&["cross"]), origin, scale, ..Choice::default() };
        let p = document.cross(&choice)?;
        return Ok(Ours::numbers(&[("x", p.x), ("y", p.y)]));
    }
    let layers = (case.name == "by_layer").then(|| [case.word("layer")]);
    let choice = Choice { layers: layers.as_ref().map(|one| &one[..]), origin, scale, ..Choice::default() };
    Ok(Ours::numbers(&[("size", document.measured(case.word("words"), &choice)?)]))
}

/// A refused case names no origin and no scale.
fn refused(case: &Case) -> Result<Ours> {
    let document = open(case.word("file"))?;
    if case.name == "parallel" || case.name == "three_lines" {
        let p = document.cross(&Choice::default())?;
        return Ok(Ours::numbers(&[("x", p.x), ("y", p.y)]));
    }
    Ok(Ours::numbers(&[("size", document.measured(case.word("words"), &Choice::default())?)]))
}

#[test]
fn dxf_lookup() {
    judged::compare("dxf_lookup", |case| if case.kind == "refused" { refused(case) } else { lookup(case) });
}

// What follows writes drawings.

fn line(from: [f64; 2], to: [f64; 2]) -> Segment {
    let (from, to) = (Vec3::new(from[0], from[1], 0.0), Vec3::new(to[0], to[1], 0.0));
    let way = to - from;
    let curve = Curve::Line { origin: from, direction: way.unit().expect("a line has a length") };
    Segment { curve, start: 0.0, end: way.length() }
}

fn curve(layer: &str, piece: Segment) -> Entity {
    Entity::new(layer, Shape::Curve(piece))
}

/// The sides of a closed polygon as single lines.
fn sides(layer: &str, points: &[Vec<f64>]) -> Vec<Entity> {
    let next = points.iter().cycle().skip(1);
    points.iter().zip(next).map(|(a, b)| curve(layer, line([a[0], a[1]], [b[0], b[1]]))).collect()
}

fn polyline(layer: &str, corners: &[Vec<f64>]) -> Entity {
    let corner = |row: &Vec<f64>| Corner { point: Vec2::new(row[0], row[1]), bulge: *row.get(2).unwrap_or(&0.0) };
    let corners = corners.iter().map(corner).collect();
    Entity::new(layer, Shape::Polyline(Polyline { place: Frame::WORLD, corners, closed: true, width: 0.0 }))
}

fn circle(layer: &str, centre: [f64; 2], radius: f64, start: f64, end: f64) -> Entity {
    let frame = Frame { origin: Vec3::new(centre[0], centre[1], 0.0), ..Frame::WORLD };
    curve(layer, Segment { curve: Curve::Circle { frame, radius }, start, end })
}

fn disc(layer: &str, row: &[f64]) -> Entity {
    circle(layer, [row[0], row[1]], row[2], 0.0, TAU)
}

/// An arc from one angle to another, in degrees, and the line between its ends.
fn arc_piece(layer: &str, row: &[f64], backwards: bool) -> [Entity; 2] {
    let [cx, cy, r, a, b] = row[..] else { panic!("an arc is five numbers") };
    let (a, b) = (a.to_radians(), b.to_radians());
    let end = |t: f64| [cx + r * t.cos(), cy + r * t.sin()];
    let (start, stop) = if backwards { (b, a) } else { (a, b) };
    [circle(layer, [cx, cy], r, start, stop), curve(layer, line(end(stop), end(start)))]
}

fn ellipse(case: &Case, start: f64, end: f64) -> Result<Segment> {
    let ([cx, cy], [x, y]) = (case.two("centre"), case.two("major"));
    let way = Vec3::new(x, y, 0.0);
    let frame = Frame::new(Vec3::new(cx, cy, 0.0), Vec3::Z, way).ok_or_else(|| Error::argument("no axis"))?;
    let curve = Curve::Ellipse { frame, major: way.length(), minor: way.length() * case.number("ratio") };
    Ok(Segment { curve, start, end })
}

fn spline(degree: usize, knots: Vec<f64>, points: Vec<Vec3>, weights: Vec<f64>) -> Segment {
    let spline = Spline { degree, knots, points, weights };
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

/// The drawing of a case.
fn drawing(case: &Case) -> Result<Document> {
    let mut document = Document::default();
    document.layers.push(LayerStyle::new("cut"));
    let rows = |name: &str| case.rows(name);
    let out = &mut document.entities;
    match case.name.as_str() {
        "w_lines" => {
            let mut all = sides("cut", &rows("poly"));
            for (i, entity) in all.iter_mut().enumerate() {
                if let (Shape::Curve(piece), 1) = (&mut entity.shape, i % 2) {
                    *piece = piece.reversed();
                }
            }
            all.rotate_left(3);
            all.swap(0, 4);
            out.append(&mut all);
        }
        "w_arcs" | "w_r12" => {
            for (i, row) in rows("arcs").iter().enumerate() {
                out.extend(arc_piece("cut", row, i == 1));
            }
            out.extend(sides("cut", &rows("poly")));
            out.push(disc("cut", &case.list("hole")));
        }
        "w_rings" => {
            let [x, y] = case.two("centre");
            out.extend(case.list("radii").iter().map(|&r| disc("cut", &[x, y, r])));
        }
        "w_ellipse" => {
            out.push(curve("cut", ellipse(case, 0.0, TAU)?));
            out.push(disc("cut", &case.list("hole")));
        }
        "w_ellipse_lines" => out.push(curve("cut", ellipse(case, 0.0, TAU)?)),
        "w_ellipse_arc" => {
            let [from, to] = case.two("params");
            let piece = ellipse(case, from, to)?;
            let (a, b) = (piece.start_point(), piece.end_point());
            out.push(curve("cut", piece.reversed()));
            out.push(curve("cut", line([a.x, a.y], [b.x, b.y])));
        }
        "w_spline" | "w_spline_lines" | "w_spline_r12" => {
            let poles = rows("poles");
            let points = poles.iter().map(|p| Vec3::new(p[0], p[1], 0.0)).collect();
            out.push(curve("cut", spline(3, case.list("knots"), points, Vec::new())));
            let (first, last) = (&poles[0], &poles[poles.len() - 1]);
            out.push(curve("cut", line([last[0], last[1]], [first[0], first[1]])));
        }
        "w_rational" => {
            let [x, y, r] = case.three("circle");
            let w = 0.5f64.sqrt();
            let at = [[1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0], [-1, -1], [0, -1], [1, -1], [1, 0]];
            let points = at.iter().map(|p| Vec3::new(x + r * f64::from(p[0]), y + r * f64::from(p[1]), 0.0)).collect();
            let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0, 4.0];
            let weights = (0..9).map(|i| if i % 2 == 0 { 1.0 } else { w }).collect();
            out.push(curve("cut", spline(2, knots, points, weights)));
        }
        "w_polyline" => out.extend([polyline("cut", &rows("poly")), polyline("cut", &rows("inner"))]),
        "w_bulges" => {
            let moved: Vec<Vec<f64>> = rows("large").iter().map(|row| vec![row[0] + 60.0, row[1], row[2]]).collect();
            out.extend([polyline("cut", &rows("corners")), polyline("cut", &moved)]);
        }
        "w_bulges_r12" => out.push(polyline("cut", &rows("corners"))),
        "w_blocks" => {
            let part = Block { name: "PART".into(), base: Vec3::ZERO, entities: vec![polyline("0", &rows("poly"))] };
            document.blocks.push(part);
            for row in rows("inserts") {
                let (sin, cos) = row[4].to_radians().sin_cos();
                let (x, y) = (Vec3::new(cos, sin, 0.0), Vec3::new(-sin, cos, 0.0));
                let place = Frame { origin: Vec3::new(row[0], row[1], 0.0), x, y, z: Vec3::Z };
                let insert = Insert { scale: Vec3::new(row[2], row[3], 1.0), ..Insert::new("PART", place) };
                document.entities.push(Entity::new("cut", Shape::Insert(insert)));
            }
        }
        "w_rows" => {
            let pin = vec![disc("0", &[0.0, 0.0, case.number("radius")])];
            document.blocks.push(Block { name: "PIN".into(), base: Vec3::ZERO, entities: pin });
            let ([x, y], [columns, lines], step) = (case.two("at"), case.two("count"), case.two("step"));
            let (sin, cos) = case.number("angle").to_radians().sin_cos();
            let (u, v) = (Vec3::new(cos, sin, 0.0), Vec3::new(-sin, cos, 0.0));
            let place = Frame { origin: Vec3::new(x, y, 0.0), x: u, y: v, z: Vec3::Z };
            let insert = Insert { count: [columns as u32, lines as u32], step, ..Insert::new("PIN", place) };
            document.entities.push(Entity::new("cut", Shape::Insert(insert)));
        }
        "w_layers" | "w_disturb" => {
            document.layers.push(LayerStyle::new("mark"));
            let out = &mut document.entities;
            out.push(polyline("cut", &rows("poly")));
            out.push(disc("cut", &case.list("hole")));
            if case.name == "w_layers" {
                out.extend(sides("mark", &rows("mark")));
                out.push(disc("mark", &[60.0, 40.0, 5.0]));
            } else {
                out.extend(annotations(&rows("mark")));
            }
        }
        "w_colours" => {
            document.layers[0].colour = Colour::Rgb([200, 40, 10]);
            let mut entity = polyline("cut", &rows("poly"));
            entity.colour = Colour::Rgb([10, 90, 200]);
            document.entities.push(entity);
        }
        "w_inches" | "w_binary" => {
            if case.name == "w_inches" {
                document.units = Units::Inches;
            }
            document.entities.push(polyline("cut", &rows("poly")));
            document.entities.push(disc("cut", &case.list("hole")));
        }
        name => panic!("no drawing for {name}"),
    }
    Ok(document)
}

/// A filled area, words and a dimension in the layer of the outline.
fn annotations(mark: &[Vec<f64>]) -> [Entity; 3] {
    let border = sides("cut", mark).into_iter().filter_map(|entity| match entity.shape {
        Shape::Curve(piece) => Some(piece),
        _ => None,
    });
    let hatch = Hatch { place: Frame::WORLD, borders: vec![border.collect()], fill: Fill::Solid };
    let place = Frame { origin: Vec3::new(5.0, 40.0, 0.0), ..Frame::WORLD };
    let words = Text::new(place, "plate 40 x 30", 4.0);
    let kind = Measured::Linear {
        from: Vec3::ZERO,
        to: Vec3::new(40.0, 0.0, 0.0),
        line: Vec3::new(0.0, -10.0, 0.0),
        angle: 0.0,
    };
    let style = "Standard".into();
    let size = Dimension { plane: Frame::WORLD, kind, words: String::new(), words_at: None, style, picture: None };
    [Shape::Hatch(hatch), Shape::Text(words), Shape::Dimension(size)].map(|shape| Entity::new("cut", shape))
}

/// The file of a case, as the kernel writes it.
fn written(case: &Case) -> Result<Vec<u8>> {
    if case.name == "w_cutting" {
        let outline = |name: &str| {
            let corner =
                |row: &Vec<f64>| Corner { point: Vec2::new(row[0], row[1]), bulge: *row.get(2).unwrap_or(&0.0) };
            case.rows(name).iter().map(corner).collect::<Vec<_>>()
        };
        let layer = dxf::Layer { name: "cut".into(), outlines: vec![outline("corners"), outline("inner")] };
        return Ok(dxf::write("Rattle", &[layer])?);
    }
    let version = match case.word("version") {
        "R12" => Version::R12,
        "R2000" => Version::R2000,
        _ => Version::R2004,
    };
    let lines = Some(case.number("lines")).filter(|&distance| distance > 0.0);
    let how = How { version, binary: case.number("binary") != 0.0, lines, ..How::default() };
    Ok(drawing(case)?.write(&how)?)
}

/// What the drawing of a case covers before it is written, in mm².
fn covered(document: &Document) -> Result<f64> {
    let (areas, _) = areas(document, &Taken { layers: vec!["cut"], ..taken_all() })?;
    Ok(areas.iter().map(|area| area.size).sum())
}

/// Whether two files say the same. The last digits of sines and cosines are those of the computer, so numbers may differ
/// by them; in a binary file only the length is compared, and what it holds afterwards.
fn same_file(kept: &[u8], now: &[u8]) -> bool {
    let (Ok(kept), Ok(now)) = (std::str::from_utf8(kept), std::str::from_utf8(now)) else {
        return kept.len() == now.len();
    };
    let same = |(a, b): (&str, &str)| {
        a == b || matches!((a.trim().parse::<f64>(), b.trim().parse::<f64>()), (Ok(a), Ok(b)) if (a - b).abs() < 1e-9)
    };
    kept.lines().count() == now.lines().count() && kept.lines().zip(now.lines()).all(same)
}

/// Writes the drawing, holds its file against the kept file, reads them back and measures what they hold.
fn write(case: &Case) -> Result<Ours> {
    let bytes_now = written(case)?;
    let name = case.word("file");
    match std::env::var("DXF_OUT") {
        Ok(folder) => {
            let path = format!("{folder}/{name}");
            std::fs::write(&path, &bytes_now).unwrap_or_else(|error| panic!("{path}: {error}"));
        }
        Err(_) => {
            assert!(same_file(&bytes(name), &bytes_now), "{}: the writer gives another file than {name}", case.name)
        }
    }
    let back = dxf::read(&bytes_now)?;
    assert!(back.left_out.is_empty(), "{}: left out: {:?}", case.name, back.left_out);
    let taken = Taken { layers: vec!["cut"], ..taken_all() };
    let (areas, sketch) = areas(&back, &taken)?;
    assert!(sketch.loose.is_empty() && sketch.twice == 0, "{}: {:?}", case.name, sketch.loose);
    let area: f64 = areas.iter().map(|area| area.size).sum();
    // The file holds what the drawing holds; straight lines in place of a curve lose a little
    if case.name != "w_cutting" {
        let drawn = covered(&drawing(case)?)?;
        let lost = if case.number("lines") > 0.0 { 2e-5 } else { 1e-9 };
        assert!((area - drawn).abs() <= lost * drawn, "{}: {area} read, {drawn} drawn", case.name);
    }
    if case.kind == "numbers" {
        return Ok(Ours::numbers(&[("area", area)]));
    }
    plates(&areas, case.number("h"))
}

#[test]
fn dxf_write() {
    judged::compare("dxf_write", write);
}
