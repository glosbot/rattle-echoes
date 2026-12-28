// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The store: every number comes back with all its bits, and nothing comes back from a file that is not whole.

use crate::bodies::*;
use body::measure::{Quantity, Value};
use body::{Body, Border, Edge, Face, Loop, Mesh, Shapes, Topology, measure, topology};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use io::exact::Color;
use io::store::{self, Pick, Ruler, Stored, StoredItem, StoredPart, read};
use io::{Assembly, Look, Sha256, Use};
use num::{Fault, Matrix, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

fn part(name: &str, body: Body) -> StoredPart {
    StoredPart { name: name.into(), body, topology: None, look: None, faces: Vec::new() }
}

fn item(name: &str, part: usize, place: Option<Matrix>) -> StoredItem {
    StoredItem { name: name.into(), part, place }
}

fn used(name: &str, component: usize, around: Option<usize>, place: Matrix) -> Use {
    Use { name: name.into(), component, around, place }
}

fn write(stored: &Stored) -> Result<Vec<u8>, io::Error> {
    store::write(&stored.scene(), &stored.topologies(), stored.assembly.as_ref())
}

/// The text of a number names each of its values, and tells 0 from -0.
fn same(a: &Stored, b: &Stored) {
    assert!(format!("{a:?}") == format!("{b:?}"), "the two are not the same");
}

fn there_and_back(stored: &Stored) -> Stored {
    let file = write(stored).unwrap();
    let back = read(&file).unwrap();
    same(&back, stored);
    assert!(write(&back).unwrap() == file);
    back
}

/// A bar whose side is a spline surface and whose lower rim is stored as a spline.
fn spline_bar(shapes: &mut Shapes) -> Body {
    let body = bar(shapes, 3.0, 0.0, 8.0);
    let rim = Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: 3.0 }, start: 0.0, end: TAU }.to_spline();
    let (start, end) = rim.domain();
    shapes.surfaces[1] = Surface::Spline(Arc::new(SplineSurface::extruded(&rim, Vec3::Z * 8.0)));
    shapes
        .borders
        .push(Border { surfaces: [0, 1], curve: Segment { curve: Curve::Spline(Arc::new(rim)), start, end } });
    body
}

#[test]
fn a_body_of_every_kind_comes_back_with_all_its_bits_and_its_measures() {
    let mut kinds = [0; 6];
    for make in [plate, knob, odd, spline_bar, |shapes: &mut Shapes| ball(shapes, 4.0)] {
        let mut stored = Stored { name: "one".into(), program: "test".into(), ..Stored::default() };
        let body = make(&mut stored.shapes);
        let sheet = Mesh {
            points: body.mesh.points.clone(),
            triangles: body.mesh.triangles[..9].to_vec(),
            surfaces: body.mesh.surfaces[..9].to_vec(),
        };
        stored.parts = vec![part("body", body), part("sheet", Body { mesh: sheet, solid: false })];
        stored.items = vec![
            item("here", 0, None),
            item("there", 0, Some(Matrix { origin: v(0.1, 0.2, 0.3), ..Matrix::IDENTITY })),
        ];
        for surface in &stored.shapes.surfaces {
            kinds[match surface {
                Surface::Plane { .. } => 0,
                Surface::Cylinder { .. } => 1,
                Surface::Cone { .. } => 2,
                Surface::Sphere { .. } => 3,
                Surface::Torus { .. } => 4,
                Surface::Spline(_) => 5,
            }] += 1;
        }
        stored.parts[0].topology = Some(topology(&stored.shapes, &stored.parts[0].body).unwrap());
        let back = there_and_back(&stored);
        let measures = |stored: &Stored| {
            let body = &stored.parts[0].body;
            let topology = topology(&stored.shapes, body).unwrap();
            format!("{:?} {:?} {:?}", measure(&stored.shapes, body).unwrap(), topology.faces, topology.edges)
        };
        assert!(measures(&back) == measures(&stored));
    }
    assert!(kinds.iter().all(|count| *count > 0), "{kinds:?}");
}

/// A corner cut from a cube, on four planes, with a border of every kind, a look and two places.
fn small() -> Stored {
    let normals = [-Vec3::Z, -Vec3::Y, -Vec3::X, v(1.0, 1.0, 1.0)];
    let plane = |normal: Vec3| Surface::Plane { frame: Frame::around(Vec3::X * normal.x.max(0.0), normal).unwrap() };
    let frame = Frame::around(v(0.1, 1e-300, -0.0), v(1.0, 2.0, 3.0)).unwrap();
    let spline =
        Spline { degree: 1, knots: vec![0.0, 0.0, 1.0, 1.0], points: vec![Vec3::ZERO, Vec3::X], weights: vec![] };
    let curves = [
        Curve::Line { origin: v(1.0 / 3.0, f64::MAX, f64::MIN_POSITIVE), direction: Vec3::X },
        Curve::Circle { frame, radius: f64::from_bits(1) },
        Curve::Ellipse { frame, major: 2.0, minor: 1.0 },
        Curve::Spline(Arc::new(spline)),
    ];
    let border = |curve| Border { surfaces: [2, 3], curve: Segment { curve, start: -0.0, end: 0.1 + 0.2 } };
    let mesh = Mesh {
        points: vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z],
        triangles: vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
        surfaces: vec![0, 1, 2, 3],
    };
    let corner = Body { mesh, solid: true };
    let planes = Shapes { surfaces: normals.map(plane).into(), borders: Vec::new() };
    let topology = Some(topology(&planes, &corner).unwrap());
    let color = Color { name: "matt „rot“".into(), rgb: [0.1, 0.2, 0.3], opacity: 0.5 };
    let turn = Matrix { x: Vec3::Y, y: -Vec3::X, z: Vec3::Z, origin: v(5.0, 6.0, 7.0) };
    Stored {
        name: "größer".into(),
        program: String::new(),
        shapes: Shapes { borders: curves.map(border).into(), ..planes },
        looks: vec![Look { color, metalness: 0.25, roughness: 0.75 }],
        parts: vec![
            StoredPart { topology, look: Some(0), faces: vec![(3, 0)], ..part("corner", corner) },
            part("", Body { mesh: Mesh::default(), solid: false }),
        ],
        items: vec![item("a", 0, None), item("a", 0, Some(turn)), item("b", 1, None)],
        assembly: Some(Assembly {
            components: vec!["all".into(), "corner".into()],
            uses: vec![used("", 0, None, Matrix::IDENTITY), used("c:1", 1, Some(0), turn)],
            items: vec![0, 1, 0],
        }),
    }
}

#[test]
fn everything_beside_the_bodies_comes_back() {
    let back = there_and_back(&small());
    let (body, place) = back.find("a").unwrap();
    assert_eq!((body, place), (&back.parts[0].body, Matrix::IDENTITY));
    assert_eq!(back.find("b").unwrap().0.mesh.points.len(), 0);
    assert!(back.find("c").is_none());
    same(&there_and_back(&Stored::default()), &Stored::default());
}

/// A file around a content, as the module describes it.
fn sealed(version: u32, content: &[u8]) -> Vec<u8> {
    let mut file = vec![0x89, b'E', b'X', b'B', 13, 10, 26, 10];
    file.extend(version.to_le_bytes());
    file.extend((content.len() as u64 + 52).to_le_bytes());
    file.extend(content);
    let mut hash = Sha256::new();
    hash.update(&file);
    file.extend(hash.digest());
    file
}

fn whole(numbers: &[u32]) -> Vec<u8> {
    numbers.iter().flat_map(|number| number.to_le_bytes()).collect()
}

fn floats(numbers: &[f64]) -> Vec<u8> {
    numbers.iter().flat_map(|number| number.to_le_bytes()).collect()
}

#[test]
fn a_file_is_built_as_the_module_says() {
    let mut stored = Stored { name: "N".into(), program: "Pr".into(), ..Stored::default() };
    stored.shapes.surfaces = vec![Surface::Cylinder { frame: Frame::WORLD, radius: 2.5 }];
    let mesh = Mesh { points: vec![Vec3::X, Vec3::Y, Vec3::Z], triangles: vec![[2, 0, 1]], surfaces: vec![0] };
    let line = Segment { curve: Curve::Line { origin: Vec3::X, direction: Vec3::Y }, start: 3.0, end: 4.0 };
    let border = Loop { outer: true, edges: vec![(0, false)] };
    let face = Face {
        surface: 0,
        reversed: true,
        triangles: vec![0],
        loops: vec![border],
        area: 0.5,
        centre: v(1.0, 2.0, 3.0),
    };
    let edge = Edge { curve: line, faces: vec![0], corners: Some([1, 0]), length: 6.0 };
    let topology = Some(Topology { faces: vec![face], edges: vec![edge], corners: vec![Vec3::X, Vec3::Y] });
    stored.parts = vec![StoredPart { topology, ..part("B", Body { mesh, solid: false }) }];
    let place = Matrix { origin: v(7.0, 8.0, 9.0), ..Matrix::IDENTITY };
    stored.items = vec![item("I", 0, Some(place))];
    let uses = vec![used("", 0, None, Matrix::IDENTITY), used("U", 1, Some(0), place)];
    stored.assembly = Some(Assembly { components: vec!["D".into(), "C".into()], uses, items: vec![1] });
    let axes = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let content = [
        // Name and program
        whole(&[1]),
        b"N".to_vec(),
        whole(&[2]),
        b"Pr".to_vec(),
        // One surface of the kind 1: origin, axes and radius
        whole(&[1]),
        vec![1],
        floats(&[0.0; 3]),
        floats(&axes),
        floats(&[2.5]),
        // No borders, no looks
        whole(&[0, 0]),
        // One part: its name, no solid, three points, a triangle, its surface
        whole(&[1, 1]),
        b"B".to_vec(),
        vec![0],
        whole(&[3]),
        floats(&axes),
        whole(&[1, 2, 0, 1]),
        whole(&[1, 0]),
        // Its topology: a face with its surface, its side, its triangle, its loop, its area and its centre,
        vec![1],
        whole(&[1, 0]),
        vec![1],
        whole(&[1, 0, 1]),
        vec![1],
        whole(&[1, 0]),
        vec![0],
        floats(&[0.5, 1.0, 2.0, 3.0]),
        // an edge with a line and its ends, its face, its corners and its length, and two corners
        whole(&[1]),
        vec![0],
        floats(&[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 3.0, 4.0]),
        whole(&[1, 0]),
        vec![1],
        whole(&[1, 0]),
        floats(&[6.0]),
        whole(&[2]),
        floats(&axes[..3]),
        floats(&axes[3..6]),
        // No look, no faces with a look
        vec![0],
        whole(&[0]),
        // One item: its name, its part, and a place
        whole(&[1, 1]),
        b"I".to_vec(),
        whole(&[0]),
        vec![1],
        floats(&axes),
        floats(&[7.0, 8.0, 9.0]),
        // The assembly: two names,
        vec![1],
        whole(&[2, 1]),
        b"D".to_vec(),
        whole(&[1]),
        b"C".to_vec(),
        // two uses with name, component, the one around and place, and the one of the item
        whole(&[2, 0, 0]),
        vec![0],
        floats(&axes),
        floats(&[0.0; 3]),
        whole(&[1]),
        b"U".to_vec(),
        whole(&[1]),
        vec![1],
        whole(&[0]),
        floats(&axes),
        floats(&[7.0, 8.0, 9.0]),
        whole(&[1, 1]),
    ];
    assert_eq!(write(&stored).unwrap(), sealed(1, &content.concat()));
}

#[test]
fn a_file_with_a_changed_bit_is_refused_and_so_is_one_of_another_length() {
    let file = write(&small()).unwrap();
    assert!(read(&file).is_ok());
    for at in 0..file.len() {
        for bit in 0..8 {
            let mut other = file.clone();
            other[at] ^= 1 << bit;
            assert!(read(&other).is_err(), "bit {bit} of byte {at}");
        }
        assert!(read(&file[..at]).is_err(), "only {at} bytes");
    }
    assert!(read(&[&file[..], &[0]].concat()).is_err());
}

/// What the reader says of a file.
fn refusal(file: &[u8]) -> String {
    read(file).unwrap_err().to_string()
}

#[test]
fn the_reader_says_what_is_wrong() {
    let file = write(&small()).unwrap();
    let content = &file[20..file.len() - 32];
    assert_eq!(sealed(1, content), file);
    assert!(refusal(b"solid cube").contains("not one of the store"));
    assert!(refusal(&file[..file.len() - 1]).contains("says that they are"));
    let mut other = file.clone();
    other[100] ^= 1;
    assert!(refusal(&other).contains("damaged"));
    // Another version has its own message, whatever comes behind it
    for version in [0, 2] {
        assert!(refusal(&sealed(version, b"?")).contains(&format!("version {version}, and")));
    }
    // From here on the checksum is right, and the content is not
    assert!(refusal(&sealed(1, &content[..content.len() - 1])).contains("too early"));
    assert!(refusal(&sealed(1, b"")).contains("too early"));
    assert!(refusal(&sealed(1, &[content, &[0]].concat())).contains("behind the last entry"));
    let empty = whole(&[0, 0]);
    let after = |bytes: &[u8]| refusal(&sealed(1, &[&empty[..], bytes].concat()));
    assert!(after(&whole(&[u32::MAX])).contains("longer than the file"));
    assert!(after(&[&whole(&[1])[..], &[6]].concat()).contains("surface of an unknown kind"));
    assert!(after(&[&whole(&[0, 1, 0, 0])[..], &[4]].concat()).contains("curve of an unknown kind"));
    assert!(after(&[&whole(&[0, 0, 0, 1, 0])[..], &[2, 0, 0, 0]].concat()).contains("yes or no"));
    assert!(refusal(&sealed(1, &[&whole(&[2])[..], &[0xc3, 0x28]].concat())).contains("UTF-8"));
}

type Change = (&'static str, fn(&mut Stored));

fn faces(stored: &mut Stored) -> &mut Topology {
    stored.parts[0].topology.as_mut().unwrap()
}

fn tree(stored: &mut Stored) -> &mut Assembly {
    stored.assembly.as_mut().unwrap()
}

#[test]
fn what_does_not_hold_together_is_not_written() {
    let changes: &[Change] = &[
        ("a triangle names a point", |s| s.parts[0].body.mesh.triangles[3][2] = 4),
        ("a triangle names a surface", |s| s.parts[0].body.mesh.surfaces[1] = 4),
        ("not every triangle has a surface", |s| s.parts[0].body.mesh.surfaces.truncate(3)),
        ("a point is not a number", |s| s.parts[0].body.mesh.points[0].y = f64::NAN),
        ("names a look", |s| s.parts[0].look = Some(1)),
        ("names a look", |s| s.parts[0].faces[0].1 = 1),
        ("names a body", |s| s.items[1].part = 2),
        ("not made of numbers", |s| {
            s.items[1].place = Some(Matrix { origin: v(0.0, 0.0, f64::INFINITY), ..Matrix::IDENTITY })
        }),
        ("names a surface", |s| s.shapes.borders[0].surfaces[1] = 4),
        ("begin or end", |s| s.shapes.borders[1].curve.end = f64::NAN),
        ("its line", |s| {
            s.shapes.borders[0].curve.curve = Curve::Line { origin: Vec3::X * f64::NAN, direction: Vec3::X }
        }),
        ("its frame", |s| {
            let frame = Frame { x: v(f64::NAN, 0.0, 0.0), ..Frame::WORLD };
            s.shapes.surfaces[0] = Surface::Plane { frame };
        }),
        ("a radius", |s| s.shapes.surfaces[0] = Surface::Sphere { frame: Frame::WORLD, radius: 0.0 }),
        ("a radius", |s| s.shapes.surfaces[0] = Surface::Torus { frame: Frame::WORLD, major: 0.0, minor: -1.0 }),
        ("a size", |s| s.shapes.surfaces[0] = Surface::Cone { frame: Frame::WORLD, radius: 0.0, half_angle: f64::NAN }),
        ("names a triangle", |s| faces(s).faces[0].triangles[0] = 4),
        ("belongs to another one", |s| faces(s).faces[0].triangles.push(0)),
        ("belongs to no face", |s| faces(s).faces[3].triangles.clear()),
        ("on another surface", |s| faces(s).faces[1].surface = 0),
        ("names an edge", |s| faces(s).faces[1].loops[0].edges[0].0 = 6),
        ("size of a face", |s| faces(s).faces[1].area = f64::NAN),
        ("size of a face", |s| faces(s).faces[1].centre.z = f64::NAN),
        ("names a face", |s| faces(s).edges[5].faces[1] = 4),
        ("names a corner", |s| faces(s).edges[5].corners = Some([0, 4])),
        ("length of an edge", |s| faces(s).edges[0].length = f64::INFINITY),
        ("begin or end", |s| faces(s).edges[0].curve.start = f64::NAN),
        ("a corner is not", |s| faces(s).corners[3].x = f64::NAN),
        ("a number that is not there", |s| tree(s).uses[1].component = 2),
        ("place is not made of numbers", |s| tree(s).uses[1].place.y.x = f64::NAN),
        ("comes before it", |s| tree(s).uses[1].around = Some(1)),
        ("comes before it", |s| tree(s).uses[1].around = None),
        ("comes before it", |s| tree(s).uses[0].around = Some(0)),
        ("unmoved first", |s| tree(s).uses[0].place.origin.x = 1.0),
        ("3 places, and components for 2", |s| tree(s).items.truncate(2)),
        ("a component that is not there", |s| tree(s).items[2] = 2),
        ("elsewhere than its component", |s| tree(s).items[1] = 0),
        ("elsewhere than its component", |s| tree(s).uses[1].place.origin.z += 1e-6),
        ("elsewhere than its component", |s| s.items[1].place = None),
        ("the look 0: a part", |s| s.looks[0].metalness = f64::NAN),
        ("the knots do not rise", |s| {
            let Curve::Spline(spline) = &mut s.shapes.borders[3].curve.curve else { panic!() };
            Arc::make_mut(spline).knots[2] = -1.0;
        }),
    ];
    for (message, change) in changes {
        let mut stored = small();
        change(&mut stored);
        let said = write(&stored).unwrap_err().to_string();
        let wanted = message.strip_prefix("the look 0: ").unwrap_or(message);
        assert!(said.contains(wanted), "{said:?} instead of {message:?}");
    }
    let stored = small();
    let said = store::write(&stored.scene(), &stored.topologies()[..1], None).unwrap_err().to_string();
    assert!(said.contains("2 bodies, and faces for 1"), "{said}");
}

#[test]
fn the_reader_checks_the_content_as_well() {
    // The last number of the last place, and the look of a part, in a file whose checksum is right
    let mut stored = small();
    stored.items = vec![item("a", 0, Some(Matrix::IDENTITY))];
    stored.assembly = None;
    let file = write(&stored).unwrap();
    let mut content = file[20..file.len() - 32].to_vec();
    // Behind it comes only that there is no assembly
    let last = content.len() - 9;
    content[last..last + 8].copy_from_slice(&f64::NAN.to_le_bytes());
    assert!(refusal(&sealed(1, &content)).contains("not made of numbers"));
}

/// Two pins that are one body, picked by their names and by the numbers of faces and edges.
#[test]
fn a_pick_in_a_scene_is_measured_from_its_file() {
    let mut stored = Stored::default();
    let pin = bar(&mut stored.shapes, 2.0, 0.0, 10.0);
    let topology = topology(&stored.shapes, &pin).unwrap();
    let bare = part("bare", pin.clone());
    stored.parts = vec![StoredPart { topology: Some(topology.clone()), ..part("pin", pin) }, bare];
    let beside = Matrix { x: Vec3::Y, y: Vec3::Z, z: Vec3::X, origin: v(0.0, 9.0, 5.0) };
    stored.items = vec![item("standing", 0, None), item("lying", 0, Some(beside)), item("bare", 1, None)];
    let file = write(&stored).unwrap();
    let mut ruler = Ruler::new(read(&file).unwrap()).unwrap();
    same(ruler.stored(), &stored);
    let side = Pick::Face(topology.faces.iter().position(|face| face.surface == 1).unwrap());
    let is_top = |edge: &body::Edge| edge.curve.start_point().z > 5.0;
    let rim = Pick::Edge(topology.edges.iter().position(is_top).unwrap());
    let check = |values: num::Result<Vec<Value>>, want: &[(Quantity, f64)]| {
        let values = values.unwrap();
        assert_eq!(values.len(), want.len(), "{values:?}");
        for (value, (quantity, amount)) in values.iter().zip(want) {
            let is_right = value.quantity == *quantity && (value.amount - amount).abs() <= value.within;
            assert!(is_right, "{value:?} instead of {quantity:?} {amount}");
        }
    };
    use Quantity::{Angle, Area, CentreDistance, Distance, Length, Radius, Volume};
    check(ruler.one(("lying", Pick::Body)), &[(Volume, 40.0 * PI), (Area, 48.0 * PI)]);
    check(ruler.one(("lying", side)), &[(Radius, 2.0), (Length, 10.0), (Area, 40.0 * PI)]);
    check(ruler.one(("standing", rim)), &[(Radius, 2.0), (Length, 4.0 * PI)]);
    // The axes cross at right angles, 9 mm from each other
    let crossed = [(Distance, 5.0), (CentreDistance, 9.0), (Angle, FRAC_PI_2)];
    check(ruler.between([("standing", side), ("lying", side)]), &crossed);
    // The rim is 5 mm above the other axis, and 9 mm beside it
    let above = 9.0f64.hypot(5.0);
    let values = ruler.between([("standing", rim), ("lying", side)]).unwrap();
    assert!((values[1].amount - above).abs() < 1e-6 && (values[2].amount - FRAC_PI_2).abs() < 1e-9, "{values:?}");
    // A point is one of the scene, whatever body it was picked on
    let point = Pick::Point(v(0.0, 9.0, 8.0));
    for name in ["standing", "lying"] {
        check(ruler.between([(name, point), ("lying", side)]), &[(Distance, 1.0), (CentreDistance, 3.0)]);
    }

    let refused = |fault: Fault, text: &str, error: num::Error| {
        assert!(error.fault == fault && error.text.contains(text), "{error:?}");
    };
    refused(Fault::Argument, "no body lost", ruler.one(("lost", side)).unwrap_err());
    refused(Fault::Argument, "standing has no face 3", ruler.one(("standing", Pick::Face(3))).unwrap_err());
    refused(Fault::Argument, "no edge 2", ruler.between([("lying", side), ("lying", Pick::Edge(2))]).unwrap_err());
    for pick in [Pick::Body, side, rim] {
        refused(Fault::Limit, "faces of bare are not known", ruler.one(("bare", pick)).unwrap_err());
    }
    refused(Fault::Refused, "no size", ruler.one(("lying", point)).unwrap_err());
    stored.items[2].part = 2;
    refused(Fault::Refused, "names a body", Ruler::new(stored).unwrap_err());
}
