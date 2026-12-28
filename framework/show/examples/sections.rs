// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Cuts through bodies, their silhouettes and shadows, and curves thrown onto them:
//! `cargo run --release -p show --example sections FOLDER`.

use area2d::Area;
use body::{Body, Look, Mesh, Shapes, Wire, crossings, section, shadow, silhouette, topology};
use feature::{Axis, End, Extrude, Throw, cone, cuboid, extrude, project_on, sphere, torus};
use geom::{Curve, Frame, Segment, Spline};
use num::{Result, Vec3};
use show::Show;
use std::f64::consts::TAU;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn at(origin: Vec3) -> Frame {
    Frame { origin, ..Frame::WORLD }
}

/// Areas in the plane z = 0 of a frame, as plates so thick.
fn plates(shapes: &mut Shapes, place: &Frame, areas: &[Area], thick: f64) -> Result<Vec<Body>> {
    let plate = |area: &Area| {
        let step =
            Extrude { place: *place, borders: &area.borders, start: 0.0, end: thick, taper: [0.0; 2], solid: true };
        extrude(shapes, &step)
    };
    areas.iter().map(plate).collect()
}

fn pin(shapes: &mut Shapes, foot: Vec3, up: Vec3, radius: f64, height: f64) -> Result<Body> {
    cone(shapes, End { centre: foot, radius }, End { centre: foot + up * height, radius })
}

/// Curves as a row of thin pins, put into one body so that the list stays short.
fn rods<'a>(shapes: &mut Shapes, curves: impl IntoIterator<Item = &'a Segment>, radius: f64) -> Result<Vec<Body>> {
    let mut mesh = Mesh::default();
    for curve in curves {
        let count = if let Curve::Line { .. } = curve.curve { 1 } else { (curve.length() / 1.5).ceil() as usize };
        let point = |i: usize| curve.curve.point(curve.start + (curve.end - curve.start) * i as f64 / count as f64);
        for i in 0..count {
            let way = point(i + 1) - point(i);
            if let Some(up) = way.unit() {
                let own = pin(shapes, point(i), up, radius, way.length())?.mesh;
                let first = mesh.points.len() as u32;
                mesh.points.extend(own.points);
                mesh.triangles.extend(own.triangles.iter().map(|triangle| triangle.map(|corner| corner + first)));
                mesh.surfaces.extend(own.surfaces);
            }
        }
    }
    Ok(vec![Body { mesh, solid: true }])
}

fn curves(wires: &[Wire]) -> impl Iterator<Item = &Segment> {
    wires.iter().flat_map(|wire| &wire.pieces).map(|piece| &piece.curve)
}

fn circle(place: Frame, radius: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: place, radius }, start: 0.0, end: TAU }
}

/// A closed curve that waves around a circle in the plane z = 0 of a frame.
fn wave(place: Frame, radius: f64) -> Segment {
    let count = 12;
    let point = |i: usize| {
        let (sin, cos) = (TAU * (i % count) as f64 / count as f64).sin_cos();
        let out = radius * if i.is_multiple_of(2) { 1.4 } else { 0.6 };
        place.point(v(out * cos, out * sin, 0.0))
    };
    let spline = Spline {
        degree: 3,
        knots: (0..count + 7).map(|i| i as f64).collect(),
        points: (0..count + 3).map(point).collect(),
        weights: Vec::new(),
    };
    Segment { curve: Curve::Spline(spline.into()), start: 3.0, end: (count + 3) as f64 }
}

fn all<'a>(body: &'a Body, rods: &'a [Body]) -> Vec<&'a Body> {
    [body].into_iter().chain(rods).collect()
}

/// A block with a round hollow that is open at the top, and holes across.
fn housing(shapes: &mut Shapes) -> Result<Body> {
    let block = cuboid(shapes, &Frame::WORLD, v(60.0, 40.0, 40.0))?;
    let ball = sphere(shapes, v(0.0, 0.0, 6.0), 15.0)?;
    let shaft = pin(shapes, v(-40.0, 0.0, 6.0), Vec3::X, 6.0, 80.0)?;
    let neck = pin(shapes, Vec3::ZERO, Vec3::Z, 9.0, 30.0)?;
    let left = pin(shapes, v(-19.0, -30.0, -11.0), Vec3::Y, 5.0, 60.0)?;
    let right = pin(shapes, v(19.0, -30.0, -11.0), Vec3::Y, 5.0, 60.0)?;
    body::cut(shapes, &block, &[&ball, &shaft, &neck, &left, &right])
}

type Shown = std::result::Result<(), Box<dyn std::error::Error>>;

fn cuts(show: &mut Show) -> Shown {
    let mut shapes = Shapes::default();
    // Half of the housing, and in front of it what the plane cuts
    let whole = housing(&mut shapes)?;
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let front = cuboid(&mut shapes, &at(v(0.0, -50.0, 0.0)), v(200.0, 100.0, 200.0))?;
    let half = body::cut(&shapes, &whole, &[&front])?;
    let shown = Frame { origin: v(0.0, -45.0, 0.0), ..place };
    let areas = section(&shapes, &whole, &place)?;
    let cut = plates(&mut shapes, &shown, &areas, 1.0)?;
    let words = "flat areas with holes where a plane cuts bodies, exact curves";
    show.from(v(0.7, -1.6, 0.8)).add("section_view", words, &shapes, &all(&half, &cut))?;

    // A level cut through a ring that leans, a bored block and a post, beside the bodies
    let ring = torus(&mut shapes, &Axis { origin: v(0.0, 0.0, 0.0), direction: v(0.17, 0.0, 1.0) }, 20.0, 7.0)?;
    let place = at(v(0.0, 0.0, 1.0));
    let mut bodies = vec![ring];
    let block = cuboid(&mut shapes, &at(v(55.0, 0.0, 0.0)), v(44.0, 40.0, 20.0))?;
    let bore = pin(&mut shapes, v(40.0, 0.0, -20.0), v(0.6, 0.0, 0.8), 8.0, 60.0)?;
    bodies.push(body::cut(&shapes, &block, &[&bore])?);
    let above = cuboid(&mut shapes, &at(v(0.0, 0.0, 101.0)), v(400.0, 400.0, 200.0))?;
    let mut shown = Vec::new();
    for body in &bodies {
        shown.push(body::cut(&shapes, body, &[&above])?);
        let areas = section(&shapes, body, &place)?;
        shown.extend(plates(&mut shapes, &at(v(0.0, 0.0, 35.0)), &areas, 1.0)?);
    }
    let words = "plane through a body, as flat areas with holes";
    show.from(v(-0.6, -1.4, 1.1)).add("section_curve", words, &shapes, &shown.iter().collect::<Vec<_>>())?;

    // A post through a leaning ring: both, and beside them only the curves
    let ring = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: v(0.0, 0.3, 1.0) }, 20.0, 7.0)?;
    let post = pin(&mut shapes, v(-36.0, 0.0, -9.0), v(0.97, 0.0, 0.243), 5.0, 74.0)?;
    let parts = [topology(&shapes, &ring)?, topology(&shapes, &post)?];
    let found = crossings(&shapes, (&ring, &parts[0]), (&post, &parts[1]))?;
    let aside = num::Matrix { origin: v(75.0, 0.0, 0.0), ..num::Matrix::IDENTITY };
    let moved: Vec<Segment> = curves(&found.wires).filter_map(|curve| curve.moved(&aside)).collect();
    let mut shown = vec![ring, post];
    shown.extend(rods(&mut shapes, curves(&found.wires), 0.6)?);
    shown.extend(rods(&mut shapes, &moved, 0.6)?);
    let words = "of two whole bodies, as chains of exact curves";
    show.from(v(-0.3, -1.4, 1.1)).add("section_curve", words, &shapes, &shown.iter().collect::<Vec<_>>())?;
    Ok(())
}

fn looks(show: &mut Show) -> Shown {
    let mut shapes = Shapes::default();
    // The look goes along x; the picture shows the bodies from another side
    let ring = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: v(1.0, 0.0, 1.4) }, 20.0, 7.0)?;
    let ball = sphere(&mut shapes, v(0.0, 48.0, 0.0), 14.0)?;
    let low = End { centre: v(0.0, -48.0, -16.0), radius: 14.0 };
    let blunt = cone(&mut shapes, low, End { centre: v(0.0, -48.0, 18.0), radius: 6.0 })?;
    let mut shown = Vec::new();
    for body in [ring, ball, blunt] {
        let found = silhouette(&shapes, &body, &topology(&shapes, &body)?, Look::Along(-Vec3::X))?;
        shown.extend(rods(&mut shapes, curves(&found), 0.7)?);
        shown.push(body);
    }
    let words = "the curves on round and free faces where the look only touches them";
    show.from(v(1.3, -0.8, 0.8)).add("silhouette", words, &shapes, &shown.iter().collect::<Vec<_>>())?;

    // A bracket over its shadow, in light that falls aslant
    let base = cuboid(&mut shapes, &at(v(0.0, 0.0, 30.0)), v(50.0, 36.0, 8.0))?;
    let post = pin(&mut shapes, v(-8.0, 0.0, 30.0), Vec3::Z, 11.0, 26.0)?;
    let bore = pin(&mut shapes, v(-8.0, 0.0, 0.0), Vec3::Z, 7.0, 90.0)?;
    let hole = pin(&mut shapes, v(16.0, 0.0, 0.0), Vec3::Z, 6.0, 60.0)?;
    let whole = body::join(&shapes, &[&base, &post])?;
    let whole = body::cut(&shapes, &whole, &[&bore, &hole])?;
    let look = Look::Along(v(0.12, 0.1, -1.0));
    let floor = at(v(0.0, 0.0, -10.0));
    let areas = shadow(&shapes, &whole, &topology(&shapes, &whole)?, look, &floor)?;
    let dark = plates(&mut shapes, &floor, &areas, 0.6)?;
    let words = "the shadow of a body as a flat area";
    show.from(v(0.6, -1.3, 1.2)).add("silhouette", words, &shapes, &all(&whole, &dark))?;
    Ok(())
}

fn thrown(show: &mut Show) -> Shown {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, v(0.0, 0.0, 0.0), 20.0)?;
    let plate = cuboid(&mut shapes, &at(v(0.0, 0.0, -14.0)), v(80.0, 60.0, 12.0))?;
    let body = body::join(&shapes, &[&ball, &plate])?;
    let parts = topology(&shapes, &body)?;
    let above = wave(at(v(8.0, 0.0, 42.0)), 17.0);
    let mut one =
        |how, curve: &Segment, body: &Body, parts: &body::Topology, faces: Option<&[u32]>| -> Result<Vec<Body>> {
            let found = project_on(&shapes, (body, parts), faces, std::slice::from_ref(curve), how)?;
            rods(&mut shapes, curves(&found.wires).chain([curve]), 0.6)
        };
    let along = one(Throw::Along(-Vec3::Z), &above, &body, &parts, None)?;
    // Beside a lying post: square to the round face, so that the curve wraps around it a little
    let mut own = Shapes::default();
    let post = pin(&mut own, v(-35.0, 0.0, 0.0), Vec3::X, 14.0, 70.0)?;
    let faces = topology(&own, &post)?;
    let place = Frame { origin: v(0.0, -24.0, 14.0), x: Vec3::X, y: v(0.0, 0.6, 0.8), z: v(0.0, -0.8, 0.6) };
    let ring = circle(place, 15.0);
    let round = (0..faces.faces.len() as u32).filter(|&face| faces.faces[face as usize].area > 2000.0);
    let round: Vec<u32> = round.collect();
    let square = project_on(&own, (&post, &faces), Some(&round), std::slice::from_ref(&ring), Throw::Square)?;
    let square = rods(&mut own, curves(&square.wires).chain([&ring]), 0.6)?;
    let words = "along a direction or from a point, onto all faces that are met";
    show.from(v(0.5, -1.4, 1.0)).add("wire_projection", words, &shapes, &all(&body, &along))?;
    show.from(v(0.5, -1.4, 0.7)).add("wire_projection", "square to the faces", &own, &all(&post, &square))?;

    // The same line onto one face along a direction, and to the nearest places of the whole body
    let mut shapes = Shapes::default();
    let block = cuboid(&mut shapes, &at(v(0.0, 0.0, 0.0)), v(50.0, 36.0, 24.0))?;
    let hump = pin(&mut shapes, v(-25.0, 0.0, 12.0), Vec3::X, 12.0, 50.0)?;
    let body = body::join(&shapes, &[&block, &hump])?;
    let parts = topology(&shapes, &body)?;
    let is_hump = |face: &body::Face| matches!(shapes.surfaces[face.surface as usize], geom::Surface::Cylinder { .. });
    let round: Vec<u32> = (0..).zip(&parts.faces).filter(|(_, face)| is_hump(face)).map(|(i, _)| i).collect();
    let above = wave(at(v(0.0, 0.0, 44.0)), 9.0);
    let found =
        project_on(&shapes, (&body, &parts), Some(&round), std::slice::from_ref(&above), Throw::Along(-Vec3::Z))?;
    let on_face = rods(&mut shapes, curves(&found.wires).chain([&above]), 0.6)?;
    show.from(v(0.5, -1.4, 1.1)).add("project_to_surface", "along a direction", &shapes, &all(&body, &on_face))?;
    // Reaches beyond the block: there the nearest places lie on its edges
    let place = Frame { origin: v(16.0, -14.0, 32.0), x: Vec3::X, y: v(0.0, 0.8, 0.6), z: v(0.0, -0.6, 0.8) };
    let ring = circle(place, 20.0);
    let found = project_on(&shapes, (&body, &parts), None, std::slice::from_ref(&ring), Throw::Nearest)?;
    let nearest = rods(&mut shapes, curves(&found.wires).chain([&ring]), 0.6)?;
    show.from(v(0.8, -1.4, 0.9)).add("project_to_surface", "to the nearest point", &shapes, &all(&body, &nearest))?;
    Ok(())
}

fn main() -> Shown {
    let mut show = Show::new()?;
    cuts(&mut show)?;
    looks(&mut show)?;
    thrown(&mut show)
}
