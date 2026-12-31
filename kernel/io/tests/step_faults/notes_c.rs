// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Inputs of the notes about curves on faces, sections, areas and copies.

use crate::make::{arc, back, block, line, outline, polygon, pushed, rod, v, whole, without};
use body::{Body, Mesh, Sections, Shapes, common, cut, join};
use feature::{Axis, End, Extrude, PathCorners, Pipe, PipeSection, Revolve};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Matrix, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// Bodies that lie apart as one body; nothing is joined.
fn together(bodies: &[Body]) -> Body {
    let mut mesh = Mesh::default();
    for body in bodies {
        let before = mesh.points.len() as u32;
        mesh.points.extend_from_slice(&body.mesh.points);
        mesh.triangles.extend(body.mesh.triangles.iter().map(|corners| corners.map(|corner| corner + before)));
        mesh.surfaces.extend_from_slice(&body.mesh.surfaces);
    }
    Body { mesh, solid: true }
}

fn through(points: &[Vec3]) -> Segment {
    let spline = Spline::through(points, None, None).unwrap();
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(spline.into()), start, end }
}

fn wire(shapes: &mut Shapes, path: &[Segment], size: f64, corners: PathCorners) -> Body {
    let step = Pipe { path, section: PipeSection::Round, size, wall: None, corners, part: 1.0 };
    feature::pipe(shapes, &step).unwrap()
}

/// Curves of the plane of `place`, given in that plane, wrapped around the round face of a body.
fn wrapped(shapes: &Shapes, body: &Body, place: &Frame, flat: &[Segment]) -> Vec<Segment> {
    let faces = body::topology(shapes, body).unwrap();
    let is_round = |face: &body::Face| !matches!(shapes.surfaces[face.surface as usize], Surface::Plane { .. });
    let wall = faces.faces.iter().position(is_round).unwrap() as u32;
    let onto = Matrix { x: place.x, y: place.y, z: place.z, origin: place.origin };
    let curves: Vec<Segment> = flat.iter().map(|curve| curve.moved(&onto).unwrap()).collect();
    let wires = feature::wrap_on(shapes, (body, &faces), wall, &curves, place).unwrap();
    wires.iter().flat_map(|wire| &wire.pieces).map(|piece| piece.curve.clone()).collect()
}

const FOOT: f64 = 16.0;
const TOP: f64 = 10.0;
const HIGH: f64 = 80.0;

/// The tower of the lighthouse and the frame of the sheet that touches it along its front.
fn tower(shapes: &mut Shapes) -> (Body, Frame) {
    let end = |z: f64, radius: f64| End { centre: v(0.0, 0.0, z), radius };
    let tower = feature::cone(shapes, end(0.0, FOOT), end(HIGH, TOP)).unwrap();
    let slope = v(0.0, FOOT - TOP, HIGH).unit().unwrap();
    let place = Frame { origin: v(0.0, -FOOT, 0.0), x: Vec3::X, y: slope, z: Vec3::X.cross(slope) };
    (tower, place)
}

/// Grooves of 1 mm along curves wrapped around the tower.
fn grooved_tower(shapes: &mut Shapes, flat: &[Segment], corners: PathCorners) -> Body {
    let (tower, place) = tower(shapes);
    let curves = wrapped(shapes, &tower, &place, flat);
    let cords = if corners == PathCorners::Cut && flat.len() > 1 {
        vec![wire(shapes, &curves, 1.0, corners)]
    } else {
        curves.iter().map(|curve| wire(shapes, std::slice::from_ref(curve), 1.0, corners)).collect()
    };
    cut(shapes, &tower, &cords.iter().collect::<Vec<_>>()).unwrap()
}

/// A round window of 16 mm, a groove along one closed curve on the cone.
pub fn window(shapes: &mut Shapes) -> Body {
    grooved_tower(shapes, &[arc(0.0, 40.0, 8.0, 0.0, TAU)], PathCorners::Cut)
}

/// A slanted smooth stripe.
pub fn stripe(shapes: &mut Shapes) -> Body {
    let points: Vec<Vec3> =
        (0..=8).map(f64::from).map(|i| v(-12.0 + 3.0 * i, 20.0 + 4.0 * i + 2.0 * (i * 0.8).sin(), 0.0)).collect();
    grooved_tower(shapes, &[through(&points)], PathCorners::Cut)
}

/// The frame of a door with four sharp corners, 8 x 11.5 mm on the sheet: the cord itself, 1 mm thick.
pub fn door_cord(shapes: &mut Shapes) -> Body {
    let (tower, place) = tower(shapes);
    let door = polygon(&[[-4.0, 20.0], [4.0, 20.0], [4.0, 31.5], [-4.0, 31.5]]);
    let flat: Vec<Segment> = door.into_iter().map(|(_, piece)| piece).collect();
    let curves = wrapped(shapes, &tower, &place, &flat);
    wire(shapes, &curves, 1.0, PathCorners::Cut)
}

/// The balcony of the lighthouse with a groove along twelve waves.
pub fn balcony(shapes: &mut Shapes) -> Body {
    let floor = rod(shapes, Vec3::ZERO, v(0.0, 0.0, 7.0), 14.0);
    let place = Frame { origin: v(0.0, -14.0, 3.5), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let along = |step: u32| f64::from(step) / 96.0;
    let tall = (14.0f64 / 12.0).powi(2).min(2.2);
    let points: Vec<Vec3> = (0..=96)
        .map(|step| v((along(step) - 0.5) * TAU * 14.0, tall * (along(step) * 12.0 * TAU).cos(), 0.0))
        .collect();
    let curves = wrapped(shapes, &floor, &place, &[through(&points)]);
    let cords: Vec<Body> =
        curves.iter().map(|curve| wire(shapes, std::slice::from_ref(curve), 1.0, PathCorners::Cut)).collect();
    cut(shapes, &floor, &cords.iter().collect::<Vec<_>>()).unwrap()
}

/// A torus of 110 and 5 with a disk on its axis and three round bars.
pub fn bar_ring(shapes: &mut Shapes) -> Body {
    let middle = v(0.0, 0.0, 330.0);
    let ring = feature::torus(shapes, &Axis { origin: middle, direction: Vec3::Z }, 110.0, 5.0).unwrap();
    let mut parts = vec![ring, rod(shapes, v(0.0, 0.0, 326.0), v(0.0, 0.0, 334.0), 16.0)];
    for i in 0..3 {
        let (sin, cos) = (TAU * f64::from(i) / 3.0 + FRAC_PI_2).sin_cos();
        let way = v(cos, sin, 0.0);
        parts.push(rod(shapes, middle + way * 10.0, middle + way * 110.0, 3.0));
    }
    join(shapes, &parts.iter().collect::<Vec<_>>()).unwrap()
}

/// Level sheets of 4 mm from a hill of four round cones, three of them leaning.
pub fn sheets(shapes: &mut Shapes) -> Body {
    let end = |centre: Vec3, radius: f64| End { centre, radius };
    let mut cones = vec![feature::cone(shapes, end(v(0.0, 0.0, -8.0), 40.0), end(v(0.0, 0.0, 60.0), 12.0)).unwrap()];
    for (turn, lean, radius, high) in [(0.3, 20.0f64, 24.0, 44.0), (2.4, 25.0, 22.0, 38.0), (4.3, 30.0, 20.0, 34.0)] {
        let (sin, cos) = f64::sin_cos(turn);
        let foot = v(32.0 * cos, 32.0 * sin, -8.0);
        let top = foot + v(cos, sin, 0.0) * (high * lean.to_radians().tan()) + v(0.0, 0.0, high);
        cones.push(feature::cone(shapes, end(foot, radius), end(top, 7.0)).unwrap());
    }
    let hill = join(shapes, &cones.iter().collect::<Vec<_>>()).unwrap();
    let hill = without(shapes, &hill, v(-200.0, -200.0, -40.0), v(200.0, 200.0, 0.0));
    let cuts = Sections::new(shapes, &hill, &Frame::WORLD).unwrap().stack(&[2.0, 12.0, 22.0, 30.0]).unwrap();
    let mut raised = Vec::new();
    for (areas, height) in cuts.iter().zip([2.0, 12.0, 22.0, 30.0]) {
        for area in areas {
            let place = Frame { origin: v(0.0, 0.0, height), ..Frame::WORLD };
            let step = Extrude { place, borders: &area.borders, start: 0.0, end: 4.0, taper: [0.0; 2], solid: true };
            raised.push(feature::extrude(shapes, &step).unwrap());
        }
    }
    together(&raised)
}

/// Balls of 0.8 mm that lie apart on a flat field, 5 mm from each other.
pub fn balls(shapes: &mut Shapes, count: u32) -> Body {
    let wide = f64::from(count).sqrt().ceil() as u32;
    let balls: Vec<Body> = (0..count)
        .map(|i| v(f64::from(i % wide) * 5.0, f64::from(i / wide) * 5.0, 0.0))
        .map(|centre| feature::sphere(shapes, centre, 0.8).unwrap())
        .collect();
    together(&balls)
}

/// The island as it was first drawn: two long splines and a round hole, 5 mm high.
pub fn coast(shapes: &mut Shapes) -> Body {
    let at = |x: i32, y: i32| v(f64::from(x), f64::from(y), 0.0);
    let spline = |points: &[Vec3], start: Vec3, end: Vec3| {
        let curve = Spline::through(points, Some(start), Some(end)).unwrap();
        let (start, end) = curve.domain();
        Segment { curve: Curve::Spline(curve.into()), start, end }
    };
    let south = [at(-98, 4), at(-66, -48), at(-22, -16), at(14, -14), at(62, -50), at(98, -4)];
    let north = [at(98, -4), at(72, 42), at(28, 30), at(0, 13), at(-34, 46), at(-76, 42), at(-98, 4)];
    let outer = outline(vec![spline(&south, -Vec3::Y, Vec3::Y), spline(&north, Vec3::Y, -Vec3::Y)]);
    let frame = Frame { origin: at(-54, 0), ..Frame::WORLD };
    let hole: Border = back(&whole(Curve::Circle { frame, radius: 11.0 }));
    pushed(shapes, &[outer, hole], 0.0, 5.0)
}

/// The outline of the nesting doll turned around the z axis: three arcs that go on into each other.
fn doll(shapes: &mut Shapes) -> Body {
    const BELLY: [f64; 2] = [16.0, 19.0];
    const HEAD: [f64; 2] = [41.0, 13.0];
    const NECK: f64 = 8.0;
    let (apart, one, two) = (HEAD[0] - BELLY[0], BELLY[1] + NECK, HEAD[1] + NECK);
    let up = (one * one - two * two + apart * apart) / (2.0 * apart);
    let neck = v((one * one - up * up).sqrt(), BELLY[0] + up, 0.0);
    let (low, high) = (v(0.0, BELLY[0], 0.0), v(0.0, HEAD[0], 0.0));
    let angle = |from: Vec3, to: Vec3| (to - from).y.atan2((to - from).x);
    let foot = (BELLY[1] * BELLY[1] - BELLY[0] * BELLY[0]).sqrt();
    let turn = |a: f64| if a < 0.0 { a + TAU } else { a };
    let border = outline(vec![
        line(Vec3::ZERO, v(foot, 0.0, 0.0)),
        arc(low.x, low.y, BELLY[1], (-BELLY[0]).atan2(foot), angle(low, neck)),
        arc(neck.x, neck.y, NECK, turn(angle(neck, low)), turn(angle(neck, high))),
        arc(high.x, high.y, HEAD[1], angle(high, neck), FRAC_PI_2),
        line(v(0.0, HEAD[0] + HEAD[1], 0.0), Vec3::ZERO),
    ]);
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let step = Revolve { place: upright, borders: &[border], axis, start: 0.0, end: TAU, solid: true };
    feature::revolve(shapes, &step).unwrap()
}

/// The doll without a copy of itself scaled by 0.9 and without a wedge of 100 degrees, the slab from `from` to `to`.
pub fn hollow_doll(shapes: &mut Shapes, from: f64, to: f64) -> Body {
    let whole = doll(shapes);
    let smaller = feature::scale(v(0.0, 0.0, 27.0), 0.9).unwrap();
    let inside = feature::moved(shapes, &whole, &smaller).unwrap();
    let slab = block(shapes, v(-30.0, -30.0, from), v(30.0, 30.0, to));
    let part = common(shapes, &[&whole, &slab]).unwrap();
    let (side, out) = (35.0 * (50.0 * PI / 180.0).sin(), 35.0 * (50.0 * PI / 180.0).cos());
    let corners = [[0.0, 0.0], [-side, -out], [side, -out]];
    let step = Extrude {
        place: Frame { origin: v(0.0, 0.0, -5.0), ..Frame::WORLD },
        borders: &[polygon(&corners)],
        start: 0.0,
        end: 70.0,
        taper: [0.0; 2],
        solid: true,
    };
    let wedge = feature::extrude(shapes, &step).unwrap();
    cut(shapes, &part, &[&inside, &wedge]).unwrap()
}

type Make = fn(&mut Shapes) -> Body;

pub fn all() -> Vec<(&'static str, Make)> {
    vec![
        ("round window groove", window),
        ("stripe groove", stripe),
        ("door cord", door_cord),
        ("balcony groove", balcony),
        ("ring with three bars", bar_ring),
        ("raised sheets", sheets),
        ("balls 30", |shapes| balls(shapes, 30)),
        ("balls 143", |shapes| balls(shapes, 143)),
        ("first coast", coast),
        ("hollow doll low", |shapes| hollow_doll(shapes, -1.0, 29.0)),
        ("hollow doll middle", |shapes| hollow_doll(shapes, 29.0, 37.0)),
        ("hollow doll high", |shapes| hollow_doll(shapes, 37.0, 70.0)),
    ]
}
