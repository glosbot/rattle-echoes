// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::across;
use crate::bodies::{ball, bar, bend, cuboid, cut_ball, knob, moved, odd, plate, prism, ring, slit, v, vase};
use crate::same::{flat_volume, same};
use crate::{data, file};
use body::{Body, Border, Mesh, Shapes};
use geom::{Curve, Frame, Segment, Spline, Surface};
use io::exact::{Color, Loop, Model, Product, Side};
use io::step::{self, FACET, Header};
use io::{Item, Look, Part, Scene};
use num::{Matrix, Vec3};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

fn header() -> Header {
    Header { name: "test".into(), system: "rattle".into(), ..Header::default() }
}

/// Writes twice, which must give the same bytes, and reads the file, which must give the same model.
fn through(model: &Model, header: &Header) -> (Vec<u8>, step::Step) {
    let bytes = step::write(model, header).unwrap();
    assert!(bytes == step::write(model, header).unwrap(), "{}: the second file is another one", header.name);
    let back = step::read(&bytes).unwrap_or_else(|error| panic!("{}: {error}", header.name));
    assert!(back.repairs.is_empty() && back.left_out.is_empty(), "{:?} {:?}", back.repairs, back.left_out);
    if let Err(what) = same(model, &back.model) {
        panic!("{}: {what}", header.name);
    }
    let accuracy = if header.accuracy == 0.0 { 1e-6 } else { header.accuracy };
    assert!((back.header.accuracy / accuracy - 1.0).abs() < 1e-12, "{} {accuracy}", back.header.accuracy);
    (bytes, back)
}

fn look(name: &str, rgb: [f64; 3], opacity: f64) -> Look {
    Look { color: Color { name: name.into(), rgb, opacity }, metalness: 0.0, roughness: 0.5 }
}

fn part<'a>(name: &'a str, body: &'a Body) -> Part<'a> {
    Part { name, body, look: None, faces: Vec::new() }
}

pub fn alone<'a>(shapes: &'a Shapes, name: &'a str, body: &'a Body) -> Scene<'a> {
    let items = vec![Item { name, part: 0, place: None }];
    Scene { name, program: "test", shapes, looks: Vec::new(), parts: vec![part(name, body)], items }
}

#[test]
fn the_example_files_survive_reading_and_writing() {
    // The last one has inches
    for (name, accuracy) in [("parts.step", 1e-7), ("shapes.step", 1e-7), ("surface.step", 25.4e-7)] {
        let first = step::read(&file(data(name))).unwrap();
        assert!((first.header.accuracy / accuracy - 1.0).abs() < 1e-12, "{name}: {}", first.header.accuracy);
        through(&first.model, &first.header);
    }
}

#[test]
fn a_part_without_a_name_comes_back_without_one() {
    let mut shapes = Shapes::default();
    let body = cuboid(&mut shapes, Vec3::ZERO, v(1.0, 2.0, 3.0));
    let item = |name, x| Item { name, part: 0, place: Some(Matrix { origin: v(x, 0.0, 0.0), ..Matrix::IDENTITY }) };
    let mut scene = alone(&shapes, "", &body);
    scene.items = vec![item("", 0.0), item("right", 5.0)];
    let (_, back) = through(&step::model(&scene).unwrap().model, &header());
    let names: Vec<&str> = back.model.products[0].parts.iter().map(|part| part.name.as_str()).collect();
    assert_eq!((names, back.model.products[1].name.as_str()), (vec!["", "right"], ""));
}

#[test]
fn a_file_has_no_time_unless_it_is_given_one() {
    let mut shapes = Shapes::default();
    let body = cuboid(&mut shapes, Vec3::ZERO, v(1.0, 2.0, 3.0));
    let model = step::model(&alone(&shapes, "box", &body)).unwrap().model;
    let text = |header: &Header| String::from_utf8(step::write(&model, header).unwrap()).unwrap();
    assert!(text(&header()).contains("FILE_NAME('test','',(''),(''),'rattle','rattle','');"));
    let time = "2026-08-13T09:14:30";
    assert!(text(&Header { time: time.into(), ..header() }).contains(&format!("FILE_NAME('test','{time}',")));
}

/// Two bodies in one product, which a `Scene` does not have: it makes a product of each body.
#[test]
fn the_products_of_a_file_can_be_made_by_hand() {
    let mut shapes = Shapes::default();
    let (low, high) =
        (cuboid(&mut shapes, Vec3::ZERO, v(1.0, 2.0, 3.0)), cuboid(&mut shapes, v(0.0, 0.0, 5.0), v(4.0, 4.0, 6.0)));
    let looks = [look("steel", [0.5, 0.5, 0.5], 1.0), look("red", [1.0, 0.0, 0.0], 1.0)];
    let named = |name, body, at| Part { look: Some(at), ..part(name, body) };
    let mut bodies = Vec::new();
    for part in [named("low", &low, 0), named("high", &high, 1)] {
        let (made, note) = step::bodies(&shapes, &part, &looks).unwrap();
        assert!(note.is_none(), "{note:?}");
        bodies.extend(made);
    }
    let model = Model { products: vec![Product { name: "both".into(), bodies, parts: Vec::new() }], roots: vec![0] };
    let (_, back) = through(&model, &header());
    let found: Vec<_> = back.model.products[0].bodies.iter().map(|body| (&body.name[..], body.color.clone())).collect();
    assert_eq!(found, [("low", Some(looks[0].color.clone())), ("high", Some(looks[1].color.clone()))]);
    assert_eq!(back.model.products[0].bodies.iter().map(|body| body.faces.len()).collect::<Vec<_>>(), [6, 6]);

    let error = step::bodies(&shapes, &named("low", &low, 2), &looks).unwrap_err();
    assert!(error.to_string().contains("a look that is not in the list"), "{error}");
}

#[test]
fn curved_bodies_keep_their_exact_surfaces() {
    let mut shapes = Shapes::default();
    let bodies = [
        ("plate", plate(&mut shapes)),
        ("knob", knob(&mut shapes)),
        ("ball", ball(&mut shapes, 5.0)),
        ("odd", odd(&mut shapes)),
    ];
    for (name, body) in &bodies {
        let made = step::model(&alone(&shapes, name, body)).unwrap();
        assert!(made.notes.is_empty(), "{name}: {:?}", made.notes);
        let (_, back) = through(&made.model, &header());
        assert_eq!(back.model.products.len(), 1);
        let solid = &back.model.products[0].bodies[0];
        assert!(solid.solid && solid.faces.iter().all(|face| face.name != FACET), "{name}");
        assert_eq!(solid.faces.len(), body::topology(&shapes, body).unwrap().faces.len(), "{name}");
    }
}

#[test]
fn a_whole_ball_is_one_face_without_edges() {
    let mut shapes = Shapes::default();
    let body = ball(&mut shapes, 5.0);
    let (_, back) = through(&step::model(&alone(&shapes, "ball", &body)).unwrap().model, &header());
    let solid = &back.model.products[0].bodies[0];
    let [face] = &solid.faces[..] else { panic!("{} faces", solid.faces.len()) };
    assert!(matches!(face.surface, Surface::Sphere { radius: 5.0, .. }));
    assert!(solid.edges.is_empty());
}

#[test]
fn an_assembly_keeps_names_places_and_colors() {
    let mut shapes = Shapes::default();
    let (block, bar) = (cuboid(&mut shapes, Vec3::ZERO, v(4.0, 2.0, 1.0)), bar(&mut shapes, 1.5, 0.0, 9.0));
    let quarter = Matrix { x: Vec3::Y, y: -Vec3::X, z: Vec3::Z, origin: v(10.0, 0.0, 2.5) };
    let red = look("Rot – matt", [0.8, 0.1, 0.05], 1.0);
    let glass = look("glass", [0.7, 0.8, 0.9], 0.25);
    let parts = vec![
        Part { look: Some(0), faces: vec![(2, 1)], ..part("it's a block", &block) },
        Part { look: Some(1), ..part("Stange Ø3", &bar) },
    ];
    let items = vec![
        Item { name: "left", part: 0, place: None },
        Item { name: "right", part: 0, place: Some(quarter) },
        Item { name: "bar", part: 1, place: Some(Matrix { origin: v(0.0, -5.0, 0.0), ..Matrix::IDENTITY }) },
    ];
    let scene = Scene { name: "set", program: "test", shapes: &shapes, looks: vec![red, glass], parts, items };
    let (_, back) = through(&step::model(&scene).unwrap().model, &header());
    let placed = back.model.placed(10).unwrap();
    let paths: Vec<String> = placed.iter().map(|one| one.path.join("/")).collect();
    assert_eq!(paths, ["set/left/it's a block", "set/right/it's a block", "set/bar/Stange Ø3"]);
    assert_eq!(placed[1].place, quarter);
    let names: Vec<&str> = back.model.products.iter().map(|product| &product.name[..]).collect();
    assert_eq!(names, ["set", "it's a block", "Stange Ø3"]);
    let block = &back.model.products[1].bodies[0];
    assert_eq!(block.color.as_ref(), Some(&scene.looks[0].color));
    let colored: Vec<usize> = (0..block.faces.len()).filter(|&i| block.faces[i].color.is_some()).collect();
    assert_eq!(colored, [2]);
    assert_eq!(block.faces[2].color.as_ref(), Some(&scene.looks[1].color));
    assert_eq!(back.model.products[2].bodies[0].color.as_ref(), Some(&scene.looks[1].color));
}

#[test]
fn a_mesh_without_exact_faces_becomes_flat_facets() {
    let mut shapes = Shapes::default();
    let mut body = bar(&mut shapes, 10.0, 0.0, 6.0);
    // A surface that the triangles are not on: nothing exact can be said about the round side
    for number in &mut body.mesh.surfaces {
        if matches!(shapes.surfaces[*number as usize], Surface::Cylinder { .. }) {
            *number = shapes.surfaces.len() as u32;
        }
    }
    shapes.surfaces.push(Surface::Cylinder { frame: Frame::WORLD, radius: 9.0 });
    let made = step::model(&alone(&shapes, "bar", &body)).unwrap();
    assert_eq!(made.notes.len(), 1);
    assert!(made.notes[0].starts_with("bar: its curved faces are flat facets, because "), "{}", made.notes[0]);
    let (bytes, back) = through(&made.model, &header());
    let solid = &back.model.products[0].bodies[0];
    let facets = solid.faces.iter().filter(|face| face.name == FACET).count();
    assert_eq!(solid.faces.len(), facets + 2);
    let text = String::from_utf8(bytes).unwrap();
    let about = format!("{facets} of {} faces are flat facets that stand for curved ones", solid.faces.len());
    assert!(text.contains(&about) && text.contains("PRODUCT('bar','bar','flat facets"), "{}", &text[..400]);
    // The straight sides of a bar are rectangles, not pairs of triangles
    for face in solid.faces.iter().filter(|face| face.name == FACET) {
        let [Loop::Edges(sides)] = &face.loops[..] else { panic!("{:?}", face.loops) };
        assert_eq!(sides.len(), 4);
    }
    let mesh = volume(&body.mesh);
    assert!((flat_volume(solid) - mesh).abs() < 1e-9 * mesh, "{} {mesh}", flat_volume(solid));
}

fn volume(mesh: &Mesh) -> f64 {
    let one = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|corner| mesh.points[corner as usize]);
        a.dot(b.cross(c)) / 6.0
    };
    mesh.triangles.iter().map(one).sum()
}

#[test]
fn a_flat_face_with_holes_that_touch_keeps_its_borders_apart() {
    let mut shapes = Shapes::default();
    let block = cuboid(&mut shapes, Vec3::ZERO, v(10.0, 10.0, 2.0));
    let a = cuboid(&mut shapes, v(2.0, 2.0, -1.0), v(5.0, 5.0, 3.0));
    let b = cuboid(&mut shapes, v(5.0, 5.0, -1.0), v(8.0, 8.0, 3.0));
    let both = body::cut(&shapes, &block, &[&a, &b]).unwrap();
    // Without surface numbers, the way through the flat faces is the only one
    let bare = Body { mesh: Mesh { surfaces: vec![u32::MAX; both.mesh.triangles.len()], ..both.mesh }, solid: true };
    let made = step::model(&alone(&shapes, "holes", &bare)).unwrap();
    let (_, back) = through(&made.model, &header());
    let bodies = &back.model.products[0].bodies;
    let volume: f64 = bodies.iter().map(flat_volume).sum();
    assert!((volume - (200.0 - 36.0)).abs() < 1e-9, "{volume}");
    // Around the block, and one for each hole
    let borders: Vec<usize> = bodies[0].faces.iter().map(|face| face.loops.len()).filter(|&n| n > 1).collect();
    assert_eq!(borders, [3, 3]);
}

#[test]
fn hollows_and_loose_pieces_become_shells_and_solids() {
    let mut shapes = Shapes::default();
    let block = cuboid(&mut shapes, Vec3::ZERO, v(20.0, 20.0, 20.0));
    let bubble = ball(&mut shapes, 5.0);
    let bubble = moved(&mut shapes, &bubble, &Matrix { origin: v(10.0, 10.0, 10.0), ..Matrix::IDENTITY });
    let hollow = body::cut(&shapes, &block, &[&bubble]).unwrap();
    let kernel = cuboid(&mut shapes, v(9.0, 9.0, 9.0), v(11.0, 11.0, 11.0));
    let all = body::join(&shapes, &[&hollow, &kernel]).unwrap();
    let made = step::model(&alone(&shapes, "rattle", &all)).unwrap();
    let (_, back) = through(&made.model, &header());
    let bodies = &back.model.products[0].bodies;
    let shells: Vec<usize> = bodies.iter().map(|body| body.shells.len()).collect();
    let mut sorted = shells.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, [1, 2], "{shells:?}");
    let walls = &bodies[shells.iter().position(|&count| count == 2).unwrap()];
    assert_eq!(walls.shells[0].faces.len(), 6, "the outer shell comes first");
    let ball = &walls.faces[walls.shells[1].faces[0] as usize];
    assert!(ball.flipped && matches!(ball.surface, Surface::Sphere { .. }));
}

#[test]
fn an_open_surface_stays_open() {
    let mut shapes = Shapes::default();
    let mut body = cuboid(&mut shapes, Vec3::ZERO, v(4.0, 2.0, 1.0));
    let lid = body.mesh.surfaces[0];
    let keep: Vec<bool> = body.mesh.surfaces.iter().map(|&number| number != lid).collect();
    let mut kept = keep.iter();
    body.mesh.triangles.retain(|_| *kept.next().unwrap());
    body.mesh.surfaces.retain(|&number| number != lid);
    body.solid = false;
    let bare = Body { mesh: Mesh { surfaces: vec![u32::MAX; body.mesh.triangles.len()], ..body.mesh.clone() }, ..body };
    for body in [&body, &bare] {
        let made = step::model(&alone(&shapes, "box", body)).unwrap();
        let (bytes, back) = through(&made.model, &header());
        let [sheet] = &back.model.products[0].bodies[..] else { panic!("one body") };
        assert_eq!((sheet.solid, sheet.shells.len(), sheet.faces.len()), (false, 1, 5));
        assert!(!sheet.shells[0].closed);
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.contains("MANIFOLD_SURFACE_SHAPE_REPRESENTATION") && text.contains("OPEN_SHELL"));
    }
}

#[test]
fn a_cone_is_written_with_a_positive_radius_and_angle() {
    // The same narrowing cone, with its axis up and down, and with the face behind the tip
    let tan = 0.5f64;
    let angle = tan.atan();
    let below = Frame::around(Vec3::ZERO, -Vec3::Z).unwrap();
    let ways = [
        Surface::Cone { frame: Frame::WORLD, radius: 4.0, half_angle: -angle },
        Surface::Cone { frame: below, radius: 4.0, half_angle: angle },
        Surface::Cone { frame: Frame { origin: v(0.0, 0.0, 10.0), ..Frame::WORLD }, radius: 1.0, half_angle: -angle },
    ];
    for surface in ways {
        let mut shapes = Shapes::default();
        let rows = vec![[4.0, 0.0], [2.0, 4.0]];
        let caps = |z: f64| Surface::Plane { frame: crate::bodies::at_height(z) };
        let pieces = [
            (caps(0.0), vec![[0.0, 0.0], [4.0, 0.0]]),
            (surface.clone(), rows),
            (caps(4.0), vec![[2.0, 4.0], [0.0, 4.0]]),
        ];
        let body = crate::bodies::turned(&mut shapes, 192, &pieces);
        let made = step::model(&alone(&shapes, "cone", &body)).unwrap();
        // The third cone does not go through the points, so it must not come out as one
        let fits = (surface.nearest(v(4.0, 0.0, 0.0)).distance).abs() < 1e-6;
        assert_eq!(made.notes.is_empty(), fits, "{:?}", made.notes);
        let (_, back) = through(&made.model, &header());
        let solid = &back.model.products[0].bodies[0];
        for face in &solid.faces {
            if let Surface::Cone { frame, radius, half_angle } = &face.surface {
                assert!(*radius >= 0.0 && *half_angle > 0.0 && !face.flipped, "{face:?}");
                let there = radius + (v(4.0, 0.0, 0.0) - frame.origin).dot(frame.z) * half_angle.tan();
                assert!((there - 4.0).abs() < 1e-12);
            }
        }
    }
}

#[test]
fn what_a_step_file_cannot_say_is_an_error() {
    let mut shapes = Shapes::default();
    let body = cuboid(&mut shapes, Vec3::ZERO, v(1.0, 1.0, 1.0));
    let with = |place: Matrix| {
        let items = vec![Item { name: "copy", part: 0, place: Some(place) }];
        let scene = Scene { items, ..alone(&shapes, "box", &body) };
        step::write(&step::model(&scene)?.model, &header()).map(|_| ())
    };
    let mirrored = Matrix { x: -Vec3::X, ..Matrix::IDENTITY };
    let larger = Matrix { x: Vec3::X * 2.0, y: Vec3::Y * 2.0, z: Vec3::Z * 2.0, ..Matrix::IDENTITY };
    for place in [mirrored, larger] {
        let error = with(place).unwrap_err().to_string();
        assert!(error.contains("copy") && error.contains("mirrors, enlarges or skews"), "{error}");
    }
    with(Matrix { origin: v(1.0, 0.0, 0.0), ..Matrix::IDENTITY }).unwrap();

    let model = step::model(&alone(&shapes, "box", &body)).unwrap().model;
    let mut broken = model.clone();
    broken.products[0].bodies[0].corners[3].x = f64::NAN;
    assert!(step::write(&broken, &header()).is_err());
    let mut broken = model.clone();
    broken.products[0].bodies[0].edges[0].start = 99;
    assert!(step::write(&broken, &header()).unwrap_err().to_string().contains("corner"));
    let mut broken = model.clone();
    if let Loop::Edges(sides) = &mut broken.products[0].bodies[0].faces[0].loops[0] {
        sides.swap(0, 1);
    }
    assert!(step::write(&broken, &header()).unwrap_err().to_string().contains("follow each other"));
    assert!(step::write(&Model::default(), &header()).is_err());
}

/// The notes for a block of 10 x 5 x 3 mm whose upper edge at the front is stored as a wave: it goes through both ends and
/// the middle, and a quarter from each end it is 0.28 times this far away.
fn notes_of_wave(swing: f64) -> Result<Vec<String>, String> {
    let mut shapes = Shapes::default();
    let block = cuboid(&mut shapes, Vec3::ZERO, v(10.0, 5.0, 3.0));
    let topology = body::topology(&shapes, &block).unwrap();
    let is_it = |edge: &&body::Edge| {
        [edge.curve.start_point(), edge.curve.end_point()].iter().all(|p| p.y.abs() < 1e-9 && (p.z - 3.0).abs() < 1e-9)
    };
    let faces = &topology.edges.iter().find(is_it).unwrap().faces;
    let [a, b] = [0, 1].map(|side| topology.faces[faces[side] as usize].surface);
    let points = [(0.0, 0.0), (1.0, swing), (2.0, -swing), (3.0, 0.0)];
    let points = points.map(|(x, up)| v(x * 10.0 / 3.0, 0.0, 3.0 + up)).to_vec();
    let knots = [0.0; 4].into_iter().chain([1.0; 4]).collect();
    let curve = Curve::Spline(Arc::new(Spline { degree: 3, knots, points, weights: Vec::new() }));
    shapes.borders.push(Border { surfaces: [a.min(b), a.max(b)], curve: Segment { curve, start: 0.0, end: 1.0 } });
    step::model(&alone(&shapes, "block", &block)).map(|made| made.notes).map_err(|error| error.to_string())
}

#[test]
fn an_edge_that_is_not_where_the_body_is_gets_a_note() {
    assert_eq!(notes_of_wave(1e-4).unwrap(), Vec::<String>::new());
    let beside = notes_of_wave(1e-3).unwrap();
    assert!(
        beside.len() == 1 && beside[0].starts_with("block: an edge lies 0.0003 mm beside a face at "),
        "{beside:?}"
    );
    // At most the wave is 0.2887 times its swing away. Above 0.0005 mm the edge is laid again, where both planes meet, and a
    // note says that it was stored wrong. Above 0.01 mm it is left as it is, and the note says that this is too much. Above
    // 0.02 mm it is an error with the place
    let near = notes_of_wave(0.034).unwrap();
    assert!(near[0].starts_with("block: the way of 1 of its edges is not that of its triangles"), "{near:?}");
    assert!(near.len() == 1 && !near[0].contains("an edge lies"), "{near:?}");
    let above = notes_of_wave(0.036).unwrap();
    let said =
        |note: &String| note.contains("an edge lies 0.0101 mm") && note.contains("more than the 0.01 mm that the car");
    assert!(above.iter().any(said), "{above:?}");
    let far = notes_of_wave(0.072).unwrap_err();
    assert!(far.contains(" mm beside its corner or its face at ") && far.contains("up to 0.02 mm"), "{far}");
    assert!(notes_of_wave(10.0).is_err());
}

#[test]
fn a_plate_measures_the_same_after_the_file() {
    let mut shapes = Shapes::default();
    let body = plate(&mut shapes);
    let (_, back) = through(&step::model(&alone(&shapes, "plate", &body)).unwrap().model, &header());
    let solid = &back.model.products[0].bodies[0];
    let mut around = 0.0;
    for edge in &solid.edges {
        if let Curve::Circle { radius, .. } = &edge.curve.curve {
            around += radius * (edge.curve.end - edge.curve.start).abs();
        }
    }
    let circles = body::topology(&shapes, &body).unwrap().edges;
    let circles: f64 =
        circles.iter().filter(|edge| matches!(edge.curve.curve, Curve::Circle { .. })).map(|edge| edge.length).sum();
    assert!((around - circles).abs() < 1e-5 && around > PI, "{around} {circles}");
}

/// A cylinder from z = 0 to 5 under a cone with its tip at z = 11; the volume is 45 pi + 18 pi.
fn pencil(shapes: &mut Shapes, tip_first: bool) -> Body {
    // The same cone from its tip down, or from its border up
    let (frame, radius, half_angle) = if tip_first {
        (Frame::around(v(0.0, 0.0, 11.0), -Vec3::Z).unwrap(), 0.0, 0.5f64.atan())
    } else {
        (crate::bodies::at_height(5.0), 3.0, -0.5f64.atan())
    };
    let floor = Surface::Plane { frame: Frame::WORLD };
    let pieces = [
        (floor, vec![[0.0, 0.0], [3.0, 0.0]]),
        (Surface::Cylinder { frame: Frame::WORLD, radius: 3.0 }, vec![[3.0, 0.0], [3.0, 5.0]]),
        (Surface::Cone { frame, radius, half_angle }, vec![[3.0, 5.0], [0.0, 11.0]]),
    ];
    crate::bodies::turned(shapes, 192, &pieces)
}

#[test]
fn a_cone_with_its_tip_says_so() {
    for tip_first in [false, true] {
        let mut shapes = Shapes::default();
        let body = pencil(&mut shapes, tip_first);
        let made = step::model(&alone(&shapes, "pencil", &body)).unwrap();
        assert!(made.notes.is_empty(), "{:?}", made.notes);
        let (_, back) = through(&made.model, &header());
        let solid = &back.model.products[0].bodies[0];
        let [_, _, cone] = &solid.faces[..] else { panic!("{} faces", solid.faces.len()) };
        // Around, up to the tip and back
        let [Loop::Edges(sides)] = &cone.loops[..] else { panic!("{:?}", cone.loops) };
        let [_, up, down] = sides[..] else { panic!("{sides:?}") };
        assert_eq!((up.edge, up.forward), (down.edge, !down.forward));
        let seam = &solid.edges[up.edge as usize];
        let tip = if up.forward { seam.end } else { seam.start };
        assert!((solid.corners[tip as usize] - v(0.0, 0.0, 11.0)).length() < 1e-9);
    }
}

/// How many edges a body has, how many sides the borders of each face have, and how often a face has a seam.
fn borders(body: &io::exact::Body) -> (usize, Vec<Vec<usize>>, usize) {
    let mut seams = 0;
    let mut count = |border: &Loop| {
        let Loop::Edges(sides) = border else { return 0 };
        let edges: std::collections::BTreeSet<u32> = sides.iter().map(|side| side.edge).collect();
        seams += sides.len() - edges.len();
        sides.len()
    };
    let faces = body.faces.iter().map(|face| face.loops.iter().map(&mut count).collect()).collect();
    (body.edges.len(), faces, seams)
}

#[test]
fn a_face_around_its_surface_has_a_seam() {
    let mut shapes = Shapes::default();
    let bodies = [
        // Two borders that are circles: a cylinder and a cone
        ("plate", plate(&mut shapes), [2, 2]),
        // A cylinder and a torus
        ("knob", knob(&mut shapes), [2, 2]),
        // Around the pipe of a torus
        ("bend", bend(&mut shapes), [1, 1]),
        // A sphere with one pole, with less than half of it, and one with two borders
        ("most of a ball", cut_ball(&mut shapes, 3.0, 0.0), [1, 1]),
        ("cap", cut_ball(&mut shapes, -3.0, 0.0), [1, 0]),
        ("half a ball", cut_ball(&mut shapes, 0.0, 0.0), [1, 1]),
        ("bead", cut_ball(&mut shapes, 3.0, 2.0), [2, 2]),
        // Its hole and its bite go through at a slope, and the spike has a tip
        ("odd", odd(&mut shapes), [2, 2]),
    ];
    for (name, body, counts) in &bodies {
        for (lie, count) in [false, true].into_iter().zip(counts) {
            // Also with the axis of the ball in the plane of the cut. Then the cap is a patch between the poles
            let place = Matrix { x: v(0.0, 1.0, 0.0), y: v(0.0, 0.0, 1.0), z: v(1.0, 0.0, 0.0), origin: Vec3::ZERO };
            let body = if lie { moved(&mut shapes, body, &place) } else { body.clone() };
            let made = step::model(&alone(&shapes, name, &body)).unwrap();
            assert!(made.notes.is_empty(), "{name}: {:?}", made.notes);
            let (_, back) = through(&made.model, &header());
            let solid = &back.model.products[0].bodies[0];
            let (_, faces, seams) = borders(solid);
            assert_eq!(seams, *count, "{name}: {faces:?}");
            counts_from_its_seam(name, solid);
        }
    }
}

/// Asserts that u is 0 on every seam from end to end, and that every whole circle begins at 0 of its own frame. Without
/// the first, OpenCascade finds no triangles for about every fourth cone.
fn counts_from_its_seam(name: &str, body: &io::exact::Body) {
    let off = |angle: f64| (angle / TAU - (angle / TAU).round()).abs() * TAU;
    for face in &body.faces {
        for border in &face.loops {
            let Loop::Edges(sides) = border else { continue };
            for side in sides.iter().filter(|side| sides.iter().filter(|other| other.edge == side.edge).count() == 2) {
                let curve = &body.edges[side.edge as usize].curve;
                let u = |part: f64| {
                    face.surface.nearest(curve.curve.point(curve.start + (curve.end - curve.start) * part)).u
                };
                // The other seam of a torus runs along u
                if off(u(0.25) - u(0.5)) < 1e-9 {
                    assert!(off(u(0.5)) < 1e-11, "{name}: a seam at u = {}", u(0.5));
                }
            }
        }
    }
    for edge in body.edges.iter().filter(|edge| edge.start == edge.end) {
        if let Curve::Circle { .. } = edge.curve.curve {
            assert!(off(edge.curve.start) < 1e-11, "{name}: a circle from {}", edge.curve.start);
        }
    }
}

/// Seven cones of 10 mm with the points of their borders at other angles than their frames, each with its frame turned a
/// little further. The last ones have their face behind the tip, and a narrowing radius.
fn turned_cones(shapes: &mut Shapes) -> Vec<Body> {
    let cone = |i: i32| {
        let (sin, cos) = (0.9 * f64::from(i)).sin_cos();
        let frame = Frame { x: v(cos, sin, 0.0), y: v(-sin, cos, 0.0), ..Frame::WORLD };
        let below = Frame { y: -frame.y, z: -frame.z, ..frame };
        let angle = 0.3f64.atan();
        match i {
            // From its tip at z = -10 on, seen from the other side of the tip
            5 => Surface::Cone { frame: Frame { origin: v(0.0, 0.0, -20.0), ..below }, radius: 3.0, half_angle: angle },
            6 => Surface::Cone { frame: below, radius: 3.0, half_angle: -angle },
            _ => Surface::Cone { frame, radius: 3.0, half_angle: angle },
        }
    };
    let caps = |z: f64| Surface::Plane { frame: crate::bodies::at_height(z) };
    let body = |i: i32| {
        let pieces = [
            (caps(0.0), vec![[0.0, 0.0], [3.0, 0.0]]),
            (cone(i), vec![[3.0, 0.0], [6.0, 10.0]]),
            (caps(10.0), vec![[6.0, 10.0], [0.0, 10.0]]),
        ];
        crate::bodies::turned(shapes, 192, &pieces)
    };
    (0..7).map(body).collect()
}

#[test]
fn a_cone_counts_its_angles_from_its_seam() {
    let mut shapes = Shapes::default();
    for (i, body) in turned_cones(&mut shapes).iter().enumerate() {
        let made = step::model(&alone(&shapes, "cone", body)).unwrap();
        assert!(made.notes.is_empty(), "{i}: {:?}", made.notes);
        let (_, back) = through(&made.model, &header());
        let solid = &back.model.products[0].bodies[0];
        assert_eq!(borders(solid).2, 1, "{i}");
        counts_from_its_seam(&format!("cone {i}"), solid);
        // The solid that the file holds is still the one that was written: 10 pi (9 + 18 + 36) / 3
        let mut shapes = Shapes::default();
        let again = body::faces::body(&mut shapes, solid).unwrap();
        let volume = body::measure(&shapes, &again).unwrap().volume;
        assert!((volume - 210.0 * PI).abs() < 1e-6, "{i}: {volume}");
    }
}

/// The cones of `turned_cones`, without what lies behind y = 3. There the smaller circle touches the new edge.
fn flattened_cones(shapes: &mut Shapes) -> Vec<Body> {
    let block = cuboid(shapes, v(-10.0, 3.0, -1.0), v(10.0, 10.0, 11.0));
    turned_cones(shapes).iter().map(|cone| body::cut(shapes, cone, &[&block]).unwrap()).collect()
}

#[test]
fn a_border_that_goes_around_and_comes_back_begins_at_0() {
    let mut shapes = Shapes::default();
    for (i, body) in flattened_cones(&mut shapes).iter().enumerate() {
        let made = step::model(&alone(&shapes, "cone", body)).unwrap();
        assert!(made.notes.is_empty(), "{i}: {:?}", made.notes);
        let (_, back) = through(&made.model, &header());
        let solid = &back.model.products[0].bodies[0];
        let (_, faces, seams) = borders(solid);
        // The bottom, the wall, the top and the flat side
        assert_eq!((solid.faces.len(), seams), (4, 0), "{i}: {faces:?}");
        let wall = solid.faces.iter().find(|face| matches!(face.surface, Surface::Cone { .. })).unwrap();
        let u = wall.surface.nearest(v(0.0, 3.0, 0.0)).u / TAU;
        assert!((u - u.round()).abs() < 1e-11, "{i}: {u} of a turn");
        let measured = |shapes: &Shapes, body: &Body| body::measure(shapes, body).unwrap().volume;
        let mut again = Shapes::default();
        let read = body::faces::body(&mut again, solid).unwrap();
        let (was, is) = (measured(&shapes, body), measured(&again, &read));
        assert!((was - is).abs() < 1e-5, "{i}: {is} for {was}");
    }
}

/// Where the bar goes through a ring: upwards in one place, along y, and along x.
fn bars() -> [(&'static str, Option<Matrix>); 4] {
    let up = Matrix { origin: v(7.0, 7.0, -10.0), ..Matrix::IDENTITY };
    let along_y = Matrix { x: Vec3::Z, y: Vec3::X, z: Vec3::Y, origin: Vec3::ZERO };
    let along_x = Matrix { x: Vec3::Y, y: Vec3::Z, z: Vec3::X, origin: Vec3::ZERO };
    [("no bar", None), ("up", Some(up)), ("along y", Some(along_y)), ("along x", Some(along_x))]
}

#[test]
fn a_surface_closed_both_ways_has_two_seams() {
    let mut shapes = Shapes::default();
    for (name, bar) in bars() {
        for is_spline in [true, false] {
            let body = ring(&mut shapes, is_spline, bar);
            let made = step::model(&alone(&shapes, name, &body)).unwrap();
            assert!(made.notes.is_empty(), "{name}: {:?}", made.notes);
            let (_, back) = through(&made.model, &header());
            let mut solid = back.model.products[0].bodies[0].clone();
            solid.faces.retain(|face| matches!(face.surface, Surface::Spline(_) | Surface::Torus { .. }));
            let (_, faces, seams) = borders(&solid);
            // Both seams meet in one corner, and go where no hole is in the way
            let expected = (if bar.is_some() { 3 } else { 1 }, 2);
            assert_eq!((faces[0].len(), seams), expected, "{name}: {faces:?}");
        }
    }
}

#[test]
fn a_seam_on_a_spline_surface_gives_way_to_a_border() {
    let mut shapes = Shapes::default();
    // One border that has the seam, and the hole
    for (body, expected) in [(vase(&mut shapes, false), vec![4]), (vase(&mut shapes, true), vec![4, 4])] {
        let (_, back) = through(&step::model(&alone(&shapes, "vase", &body)).unwrap().model, &header());
        let mut solid = back.model.products[0].bodies[0].clone();
        solid.faces.retain(|face| matches!(face.surface, Surface::Spline(_)));
        let (_, faces, seams) = borders(&solid);
        assert_eq!((&faces[0], seams), (&expected, 1));
    }
}

#[test]
fn a_face_across_the_beginning_of_its_surface_is_not_cut_there() {
    across_the_beginning(&[
        ("bow across the start", 4, 0),
        ("disk with start", 4, 0),
        ("disk with a bay", 6, 0),
        ("spline disk with start", 4, 0),
        ("half horn", 6, 0),
    ]);
}

#[test]
#[ignore = "takes some minutes"]
fn a_groove_around_a_body_is_cut_only_where_it_ends_in_a_ring() {
    across_the_beginning(&[
        // The end of the pin, and the cone in which the thread runs out: its groove goes around several times
        ("fading thread", 8, 2),
        // Both parts of the ball, and the groove once around
        ("grooved ball", 3, 3),
        // The four sides change places on their way around, and each is cut in two
        ("turning ring", 8, 0),
    ]);
}

/// An arc whose centre lies across the axis is turned by 80 degrees, and does not reach the axis. On that part of the ring
/// u and v turn against its normal.
#[test]
fn a_slice_of_a_barrel_is_the_right_part_of_its_ring() {
    let line = |from: Vec3, to: Vec3| {
        let way = to - from;
        Segment { curve: Curve::Line { origin: from, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
    };
    let frame = Frame { origin: v(-3.0, 0.0, 0.0), ..Frame::WORLD };
    let arc = Segment { curve: Curve::Circle { frame, radius: 5.0 }, start: -0.5, end: 0.5 };
    let (low, high) = (arc.start_point(), arc.end_point());
    let corners = [high, v(0.0, high.y, 0.0), v(0.0, low.y, 0.0), low];
    let mut outline = vec![(0, arc)];
    outline.extend(corners.windows(2).zip(1..).map(|(two, number)| (number, line(two[0], two[1]))));
    let axis = feature::Axis { origin: Vec3::ZERO, direction: Vec3::Y };
    let step = feature::Revolve { place: Frame::WORLD, borders: &[outline], axis, start: 0.0, end: 1.4, solid: true };
    let mut shapes = Shapes::default();
    let body = feature::revolve(&mut shapes, &step).unwrap();
    let made = step::model(&alone(&shapes, "slice", &body)).unwrap();
    assert!(made.notes.is_empty(), "{:?}", made.notes);
    let back = step::read(&step::write(&made.model, &header()).unwrap()).unwrap();
    same(&made.model, &back.model).unwrap();
    let (_, faces, seams) = borders(&back.model.products[0].bodies[0]);
    assert_eq!((faces.len(), seams), (5, 0));
}

/// For each body: how many faces the file has, and how many edges are on both sides of one. The numbers follow from the
/// shapes; that other programs read the files as the same bodies is shown by `bodies_across_a_seam_for_the_judge`.
fn across_the_beginning(expected: &[(&str, usize, usize)]) {
    for &(name, faces, twice) in expected {
        let (_, make) = across::all().into_iter().find(|(other, _)| *other == name).unwrap();
        let mut shapes = Shapes::default();
        let body = make(&mut shapes);
        let made = step::model(&alone(&shapes, name, &body)).unwrap();
        let back = step::read(&step::write(&made.model, &header()).unwrap()).unwrap();
        same(&made.model, &back.model).unwrap();
        let solid = &back.model.products[0].bodies[0];
        let (_, sides, seams) = borders(solid);
        assert_eq!((solid.faces.len(), seams), (faces, twice), "{name}: {sides:?}");
        for border in solid.faces.iter().flat_map(|face| &face.loops) {
            let Loop::Edges(sides) = border else { continue };
            let start = |side: &Side| {
                let edge = &solid.edges[side.edge as usize];
                if side.forward { edge.start } else { edge.end }
            };
            let single = |side: &&Side| sides.iter().filter(|other| other.edge == side.edge).count() == 1;
            let mut corners: Vec<u32> = sides.iter().filter(single).map(start).collect();
            corners.sort_unstable();
            assert!(corners.windows(2).all(|two| two[0] != two[1]), "{name}: one corner twice in {sides:?}");
        }
        let size = |shapes: &Shapes, body: &Body| body::measure(shapes, body).unwrap().volume;
        let mut again = Shapes::default();
        let read = body::faces::body(&mut again, solid).unwrap();
        let (was, is) = (size(&shapes, &body), size(&again, &read));
        assert!((was - is).abs() < 1e-5 * was, "{name}: {is} for {was}");
    }
}

#[test]
fn a_plane_cuts_a_cone_in_a_short_exact_curve() {
    let mut shapes = Shapes::default();
    for place in [Vec3::ZERO, v(-62.5, -87.5, 0.0)] {
        let body = across::slit_head(&mut shapes, place);
        let made = step::model(&alone(&shapes, "head", &body)).unwrap();
        assert!(made.notes.is_empty(), "{:?}", made.notes);
        let (_, back) = through(&made.model, &header());
        // The head, and what is left of it behind the slit
        let solids = &back.model.products[0].bodies;
        let mut conics = 0;
        for edge in solids.iter().flat_map(|solid| &solid.edges) {
            let Curve::Spline(spline) = &edge.curve.curve else { continue };
            assert!(spline.points.len() <= 5 && !spline.weights.is_empty(), "{} points", spline.points.len());
            conics += 1;
            // The walls of the slit are at 2 and 4.5, the cones are 57 - z and 2 + (z - 55) / 3 wide
            for i in 0..=20 {
                let p = edge.curve.curve.point(edge.curve.start + edge.curve.length() * f64::from(i) / 20.0) - place;
                let wide = if p.z < 55.0 { 57.0 - p.z } else { 2.0 + (p.z - 55.0) / 3.0 };
                assert!((p.x.hypot(p.y) - wide).abs() < 1e-12 * 200.0, "{p:?}");
                assert!((p.y - 2.0).abs().min((p.y - 4.5).abs()) < 1e-12 * 200.0, "{p:?}");
            }
        }
        // Two halves below the neck, two above it, and one behind the slit
        assert_eq!((solids.len(), conics), (2, 5));
        let mut again = Shapes::default();
        let size = |shapes: &Shapes, body: &Body| body::measure(shapes, body).unwrap().volume;
        let was = size(&shapes, &body);
        let read: Vec<Body> = solids.iter().map(|solid| body::faces::body(&mut again, solid).unwrap()).collect();
        let is: f64 = read.iter().map(|body| size(&again, body)).sum();
        assert!((was - is).abs() < 1e-6 * was, "{is} for {was}");
    }
}

#[test]
fn long_borders_have_few_points() {
    let mut shapes = Shapes::default();
    let mut borders = |make: fn(&mut Shapes) -> Body| {
        let body = make(&mut shapes);
        let made = step::model(&alone(&shapes, "body", &body)).unwrap();
        assert!(made.notes.is_empty(), "{:?}", made.notes);
        let (_, back) = through(&made.model, &header());
        let solid = back.model.products[0].bodies[0].clone();
        let mut again = Shapes::default();
        let read = body::faces::body(&mut again, &solid).unwrap();
        let [was, is] = [body::measure(&shapes, &body), body::measure(&again, &read)].map(|size| size.unwrap().volume);
        assert!((was - is).abs() < 1e-6 * was, "{is} for {was}");
        let curves = solid.edges.iter().map(|edge| edge.curve.clone());
        curves.filter(|curve| matches!(curve.curve, Curve::Spline(_))).collect::<Vec<Segment>>()
    };
    let count = |curve: &Segment| match &curve.curve {
        Curve::Spline(spline) => spline.points.len(),
        _ => 0,
    };
    let places = |curve: &Segment| {
        let (curve, step) = (curve.clone(), (curve.end - curve.start) / 500.0);
        (0..=500).map(move |i| curve.curve.point(curve.start + step * f64::from(i)))
    };
    // The outlines of the strip themselves, below and above. They had about 5000 points each
    let [outer, inner] = across::outlines();
    let edges = borders(across::strip);
    assert_eq!(edges.iter().filter(|edge| edge.length() > 100.0).count(), 4);
    for edge in edges.iter().filter(|edge| edge.length() > 100.0) {
        let given = if (edge.length() - outer.length()).abs() < 1e-6 { &outer } else { &inner };
        assert_eq!(count(edge), count(given));
        for p in places(edge) {
            let below = v(p.x, p.y, 0.0);
            assert!((given.curve.point(given.curve.nearest(below)) - below).length() < 1e-9, "{p:?}");
        }
    }
    // Where one rod meets the other one is no curve with a name. These two had 1500 points each
    let edges = borders(across::crossed_rods);
    assert_eq!(edges.len(), 2);
    let along = v(4.0, 0.0, 40.0).unit().unwrap();
    for edge in &edges {
        assert!(count(edge) <= 100, "{} points", count(edge));
        for p in places(edge) {
            let from_axes = [p.y.hypot(p.z) - 10.0, (p - v(0.0, 2.0, -20.0)).cross(along).length() - 3.0];
            assert!(from_axes.iter().all(|off| off.abs() < 3e-7), "{from_axes:?}");
        }
    }
}

#[test]
fn a_wire_that_meets_itself_has_the_ring_there() {
    // It meets itself in the plane of its corner. While `sweep` made one surface of it, the edge there was missing, and
    // other programs read only one half of the tube, all along. Now two surfaces meet there. The way is 340.023 mm long,
    // so the area is 2 pi 0.75 340.023 = 1602.32 mm² but for the corner.
    let (_, make) = across::all().into_iter().find(|(name, _)| *name == "wing wire").unwrap();
    let mut shapes = Shapes::default();
    let body = make(&mut shapes);
    let made = step::model(&alone(&shapes, "wing wire", &body)).unwrap();
    assert_eq!(made.notes, Vec::<String>::new());
    let area = body::measure(&shapes, &body).unwrap().area;
    assert!((area - 1602.32).abs() < 1e-3 * 1602.32, "{area}");
}

#[test]
fn a_border_begins_where_its_seam_is() {
    let mut shapes = Shapes::default();
    let body = plate(&mut shapes);
    let (_, back) = through(&step::model(&alone(&shapes, "plate", &body)).unwrap().model, &header());
    let (edges, faces, _) = borders(&back.model.products[0].bodies[0]);
    // 12 of the block, three circles and two seams: no circle is cut
    assert_eq!(edges, 17);
    assert_eq!(faces.iter().filter(|face| face[..] == [4]).count(), 6, "{faces:?}");
}

#[test]
fn what_has_no_length_or_width_is_left_out() {
    let mut shapes = Shapes::default();
    const NONE: f64 = 1e-9;
    let square = [[0.0, 0.0], [8.0, 0.0], [8.0, 6.0], [0.0, 6.0]];
    let bodies = [
        // A corner cut off by nothing: a face that is only as wide as that, and four edges without length
        ("corner", prism(&mut shapes, &[square[0], [8.0, 0.0], [8.0, 6.0 - NONE], [8.0 - NONE, 6.0], square[3]])),
        // Two of them
        (
            "corners",
            prism(&mut shapes, &[[NONE, 0.0], square[1], [8.0, 6.0 - NONE], [8.0 - NONE, 6.0], square[3], [0.0, NONE]]),
        ),
    ];
    for (name, body) in &bodies {
        let found = body::topology(&shapes, body).unwrap();
        assert!(
            found.faces.len() > 6 && found.edges.iter().any(|edge| edge.length < 1e-8),
            "{name}: a test of nothing"
        );
        let made = step::model(&alone(&shapes, name, body)).unwrap();
        let (_, back) = through(&made.model, &header());
        let solid = &back.model.products[0].bodies[0];
        assert_eq!(borders(solid), (12, vec![vec![4]; 6], 0), "{name}");
        assert!(solid.edges.iter().all(|edge| edge.curve.length() > 5.0), "{name}");
    }
}

#[test]
fn a_slit_without_width_is_shut() {
    let mut shapes = Shapes::default();
    // The round wall is 5.6e-8 and 5.6e-6 mm beside the flat one
    for width in [3e-4, 3e-3] {
        let body = slit(&mut shapes, width);
        assert_eq!(body::topology(&shapes, &body).unwrap().faces.len(), 8);
        let made = step::model(&alone(&shapes, "slit", &body)).unwrap();
        let (_, back) = through(&made.model, &header());
        assert_eq!(back.model.products[0].bodies.len(), 1);
        let solid = &back.model.products[0].bodies[0];
        assert_eq!(borders(solid), (12, vec![vec![4]; 6], 0), "{width}");
        assert_eq!(solid.shells.len(), 1, "{width}");
    }
}

#[test]
fn a_file_says_how_exact_it_is() {
    let mut shapes = Shapes::default();
    let body = plate(&mut shapes);
    let model = step::model(&alone(&shapes, "plate", &body)).unwrap().model;
    let says = |change: fn(&mut io::exact::Body), accuracy: &str| {
        let mut model = model.clone();
        change(&mut model.products[0].bodies[0]);
        let text = String::from_utf8(step::write(&model, &header()).unwrap()).unwrap();
        assert!(text.contains(&format!("(LENGTH_MEASURE({accuracy}),")), "{accuracy}");
    };
    says(|_| (), "0.000001");
    says(|body| body.gap = 3e-5, "0.00005");
    // On both sides of the largest gap that a file may have
    says(|body| body.gap = 0.00999, "0.01");
    says(|body| body.gap = 0.01001, "0.02");
    says(|body| body.gap = 0.01999, "0.02");
    let mut open = model.clone();
    open.products[0].bodies[0].gap = 0.02001;
    let error = step::write(&open, &header()).unwrap_err();
    assert!(error.message.contains("0.0200 mm beside"), "{error}");
    // What the header asks for does not hide it
    let asked = |gap: f64| {
        let mut model = model.clone();
        model.products[0].bodies[0].gap = gap;
        let bytes = step::write(&model, &Header { accuracy: 1e-3, ..header() }).unwrap();
        step::read(&bytes).unwrap().header.accuracy
    };
    assert_eq!([0.0009, 0.0011].map(asked), [1e-3, 2e-3]);
    // A flat face that is 0.0004 beside its edges, whichever way it looks
    let beside = |body: &mut io::exact::Body| {
        let face = body.faces.iter_mut().find(|face| matches!(face.surface, Surface::Plane { .. })).unwrap();
        let place = Matrix { origin: Vec3::new(4e-4, 4e-4, 4e-4), ..Matrix::IDENTITY };
        face.surface = face.surface.moved(&place).unwrap();
    };
    says(beside, "0.0005");
    // Each product says it for itself
    let mut two = model.clone();
    two.products.push(model.products[0].clone());
    two.products[1].bodies[0].gap = 3e-5;
    let bytes = step::write(&two, &header()).unwrap();
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert_eq!(text.matches("(LENGTH_MEASURE(0.000001),").count(), 1);
    assert_eq!(text.matches("(LENGTH_MEASURE(0.00005),").count(), 1);
    assert_eq!(step::read(&bytes).unwrap().header.accuracy, 5e-5);
}

/// Writes the bodies of these tests to the folder STEP_FOLDER, where another program can check them.
#[test]
#[ignore = "needs a folder in STEP_FOLDER"]
fn invented_bodies_for_the_judge() {
    let folder = std::path::PathBuf::from(std::env::var("STEP_FOLDER").unwrap());
    let mut shapes = Shapes::default();
    let bubble = ball(&mut shapes, 5.0);
    let bubble = moved(&mut shapes, &bubble, &Matrix { origin: v(10.0, 10.0, 10.0), ..Matrix::IDENTITY });
    let block = cuboid(&mut shapes, Vec3::ZERO, v(20.0, 20.0, 20.0));
    let mut bodies = vec![
        ("plate", plate(&mut shapes)),
        ("knob", knob(&mut shapes)),
        ("ball", ball(&mut shapes, 5.0)),
        ("odd", odd(&mut shapes)),
        ("pencil 1", pencil(&mut shapes, false)),
        ("pencil 2", pencil(&mut shapes, true)),
        ("hollow", body::cut(&shapes, &block, &[&bubble]).unwrap()),
        ("bend", bend(&mut shapes)),
        ("most of a ball", cut_ball(&mut shapes, 3.0, 0.0)),
        ("cap", cut_ball(&mut shapes, -3.0, 0.0)),
        ("half a ball", cut_ball(&mut shapes, 0.0, 0.0)),
        ("bead", cut_ball(&mut shapes, 3.0, 2.0)),
        ("corner", prism(&mut shapes, &[[0.0, 0.0], [8.0, 0.0], [8.0, 6.0 - 1e-9], [8.0 - 1e-9, 6.0], [0.0, 6.0]])),
    ];
    for (i, body) in turned_cones(&mut shapes).into_iter().enumerate() {
        bodies.push((format!("cone {i}").leak(), body));
    }
    for (i, body) in flattened_cones(&mut shapes).into_iter().enumerate() {
        bodies.push((format!("flattened cone {i}").leak(), body));
    }
    bodies.push(("slit", slit(&mut shapes, 3e-4)));
    bodies.push(("vase", vase(&mut shapes, false)));
    bodies.push(("vase with a hole", vase(&mut shapes, true)));
    for (name, bar) in bars() {
        for (kind, is_spline) in [("torus", false), ("spline", true)] {
            bodies.push((format!("ring {kind} {name}").leak(), ring(&mut shapes, is_spline, bar)));
        }
    }
    let mut facets = bodies[0].1.clone();
    facets.mesh.surfaces.fill(u32::MAX);
    bodies.push(("facets", facets));
    for (name, body) in &bodies {
        write_for_the_judge(&folder, &shapes, name, body);
    }
}

/// `NAME.step`, and `NAME.txt` with the volume and the area that the kernel measures.
fn write_for_the_judge(folder: &std::path::Path, shapes: &Shapes, name: &str, body: &Body) {
    let made = step::model(&alone(shapes, name, body)).unwrap();
    let bytes = step::write(&made.model, &header()).unwrap();
    same(&made.model, &step::read(&bytes).unwrap().model).unwrap();
    let size = bytes.len() / 1000;
    std::fs::write(folder.join(format!("{name}.step")), bytes).unwrap();
    let (volume, area) =
        body::measure(shapes, body).map_or((volume(&body.mesh), f64::NAN), |found| (found.volume, found.area));
    std::fs::write(folder.join(format!("{name}.txt")), format!("{volume} {area}\n")).unwrap();
    println!("{name}: {volume} mm3, {area} mm2, {size} kB, {:?}", made.notes);
}

/// The same with the bodies whose faces run across the beginning of their surface.
#[test]
#[ignore = "needs a folder in STEP_FOLDER"]
fn bodies_across_a_seam_for_the_judge() {
    let folder = std::path::PathBuf::from(std::env::var("STEP_FOLDER").unwrap());
    let only = std::env::var("STEP_ONLY").unwrap_or_default();
    for (name, make) in across::all().into_iter().filter(|(name, _)| name.contains(&only)) {
        let mut shapes = Shapes::default();
        let time = std::time::Instant::now();
        let body = make(&mut shapes);
        println!("{:.1} s", time.elapsed().as_secs_f64());
        write_for_the_judge(&folder, &shapes, name, &body);
    }
}
