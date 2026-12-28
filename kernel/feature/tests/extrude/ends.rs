// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Extrusions that begin and end at faces, surfaces and bodies, along any direction, of areas and of thin walls.

use crate::corners::volume_of;
use crate::events::closing;
use crate::outlines::*;
use body::{Body, Shapes, Topology, topology};
use feature::{End, Extrusion, Start, Thin, Until, cone, cuboid, extrusion, sphere};
use geom::{DISTANCE, Frame, Surface};
use num::{Fault, Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_4, PI, TAU};

const NOTHING: Extrusion = Extrusion {
    place: Frame::WORLD,
    areas: &[],
    direction: None,
    start: Start::At(0.0),
    ends: [None, None],
    taper: [0.0; 2],
    single: &[],
    thin: None,
    solid: true,
    closes: false,
};

fn block(shapes: &mut Shapes, low: Vec3, size: Vec3) -> Body {
    cuboid(shapes, &Frame { origin: low + size * 0.5, ..Frame::WORLD }, size).unwrap()
}

/// The faces of a body whose surface fits.
fn faces(shapes: &Shapes, topology: &Topology, fits: impl Fn(&Surface, Vec3) -> bool) -> Vec<u32> {
    let is = |i: &u32| {
        let face = &topology.faces[*i as usize];
        fits(&shapes.surfaces[face.surface as usize], face.centre)
    };
    (0..topology.faces.len() as u32).filter(is).collect()
}

#[track_caller]
fn volume_is(shapes: &Shapes, body: Result<Body>, expected: f64, limit: f64) -> Body {
    let body = body.unwrap();
    body.mesh.check().unwrap();
    // A cut leaves points on the facets of a round surface, as every cut does
    for (t, number) in body.mesh.triangles.iter().zip(&body.mesh.surfaces) {
        for i in t {
            let off = shapes.surfaces[*number as usize].nearest(body.mesh.points[*i as usize]).distance;
            assert!(off.abs() < DISTANCE, "a point lies {off:e} mm beside its surface");
        }
    }
    let found = body::measure(shapes, &body).unwrap().volume;
    near(found, expected, limit);
    body
}

fn square(size: f64) -> Vec<Border> {
    vec![rectangle(v(0.0, 0.0), v(size, size))]
}

#[test]
fn along_any_direction() {
    let areas = [square(4.0)];
    let mut random = Random(5);
    for place in [Frame::WORLD, random.frame()] {
        for way in [Vec3::new(0.0, 0.0, 2.0), Vec3::new(1.0, 0.5, 2.0), Vec3::new(-1.0, 0.0, -3.0)] {
            let mut shapes = Shapes::default();
            let step = Extrusion {
                place,
                areas: &areas,
                direction: Some(way),
                ends: [Some(Until::At(2.0)), Some(Until::At(5.0))],
                ..NOTHING
            };
            let body = extrusion(&mut shapes, &step);
            volume_is(&shapes, body, 16.0 * 7.0 * way.z.abs() / way.length(), 1e-9);
        }
    }
    // An oblique cylinder
    let areas = [vec![circle(v(1.0, 2.0), 3.0)]];
    let mut shapes = Shapes::default();
    let ends = [None, Some(Until::At(5.0))];
    let step = Extrusion { areas: &areas, direction: Some(Vec3::new(3.0, 0.0, 4.0)), ends, ..NOTHING };
    let body = extrusion(&mut shapes, &step);
    volume_is(&shapes, body, PI * 9.0 * 4.0, 1e-4);
    // With a taper the section at every height is still a disc
    let body = extrusion(&mut shapes, &Extrusion { taper: [0.0, 0.2f64], ..step });
    let expected = volume_of(&|by| PI * (3.0 + by) * (3.0 + by), 4.0, 0.2);
    volume_is(&shapes, body, expected, 1e-4);
    // In the plane of the outline
    let flat = Extrusion { direction: Some(Vec3::X), ..step };
    assert_eq!(extrusion(&mut shapes, &flat).unwrap_err().fault, Fault::Refused);
}

#[test]
fn up_to_a_flat_face() {
    let mut shapes = Shapes::default();
    let target = block(&mut shapes, Vec3::new(-10.0, -10.0, 8.0), Vec3::new(30.0, 30.0, 5.0));
    let parts = topology(&shapes, &target).unwrap();
    let low = faces(&shapes, &parts, |s, at| matches!(s, Surface::Plane { .. }) && (at.z - 8.0).abs() < 1e-9);
    let areas = [square(4.0)];
    for (beyond, height) in [(0.0, 8.0), (2.5, 10.5), (-3.0, 5.0)] {
        let end = Until::Faces { body: &target, topology: &parts, faces: &low, beyond };
        let step = Extrusion { areas: &areas, ends: [None, Some(end)], ..NOTHING };
        let body = extrusion(&mut shapes, &step);
        volume_is(&shapes, body, 16.0 * height, 1e-9);
        let body = extrusion(&mut shapes, &Extrusion { taper: [0.0, 0.1], ..step });
        volume_is(&shapes, body, volume_of(&|by| (4.0 + 2.0 * by).powi(2), height, 0.1), 1e-6);
    }
    // The face is not below
    let end = Until::Faces { body: &target, topology: &parts, faces: &low, beyond: 0.0 };
    let step = Extrusion { areas: &areas, ends: [Some(end), None], ..NOTHING };
    assert_eq!(extrusion(&mut shapes, &step).unwrap_err().fault, Fault::Refused);
}

/// The volume over a square around (x, y) up to the lower half of a ball, with Simpson's rule.
fn under_ball([x, y]: [f64; 2], half: f64, centre: Vec3, radius: f64) -> f64 {
    let n = 400;
    let weight = |i: usize| {
        if i == 0 || i == n {
            1.0
        } else if i % 2 == 1 {
            4.0
        } else {
            2.0
        }
    };
    let mut sum = 0.0;
    for i in 0..=n {
        for j in 0..=n {
            let p = x - half + 2.0 * half * i as f64 / n as f64 - centre.x;
            let q = y - half + 2.0 * half * j as f64 / n as f64 - centre.y;
            sum += weight(i) * weight(j) * (centre.z - (radius * radius - p * p - q * q).sqrt());
        }
    }
    sum * (2.0 * half / n as f64 / 3.0).powi(2)
}

#[test]
fn up_to_a_ball() {
    let mut shapes = Shapes::default();
    let (centre, radius) = (Vec3::new(1.0, 2.0, 20.0), 8.0);
    let ball = sphere(&mut shapes, centre, radius).unwrap();
    let parts = topology(&shapes, &ball).unwrap();
    let all: Vec<u32> = (0..parts.faces.len() as u32).collect();
    let areas = [vec![rectangle(v(-1.0, 0.0), v(3.0, 4.0))]];
    let own = under_ball([1.0, 2.0], 2.0, centre, radius);
    let surface = Surface::Sphere { frame: Frame { origin: centre, ..Frame::WORLD }, radius };
    for beyond in [0.0, 3.0, -4.0] {
        let bodies = [&ball];
        for end in [
            Until::Faces { body: &ball, topology: &parts, faces: &all, beyond },
            Until::Surface { surface: &surface, beyond },
            Until::Bodies { bodies: &bodies, beyond },
        ] {
            let step = Extrusion { areas: &areas, ends: [None, Some(end)], ..NOTHING };
            let body = extrusion(&mut shapes, &step);
            volume_is(&shapes, body, own + 16.0 * beyond, 1e-4);
        }
    }
    // Wider than the ball: a ball does not stop all of it
    let areas = [vec![rectangle(v(-20.0, -20.0), v(20.0, 20.0))]];
    let end = Until::Bodies { bodies: &[&ball], beyond: 0.0 };
    let step = Extrusion { areas: &areas, ends: [None, Some(end)], ..NOTHING };
    assert_eq!(extrusion(&mut shapes, &step).unwrap_err().fault, Fault::Refused);
    // Through it
    let end = Until::Through { bodies: &[&ball] };
    let body = extrusion(&mut shapes, &Extrusion { ends: [None, Some(end)], ..step });
    volume_is(&shapes, body, 1600.0 * 29.0, 1e-6);
}

/// Two steps at different heights: a chain of faces, and each part of the area up to its own body.
#[test]
fn up_to_steps() {
    let mut shapes = Shapes::default();
    let one = block(&mut shapes, Vec3::new(-10.0, -10.0, 6.0), Vec3::new(12.0, 30.0, 10.0));
    let two = block(&mut shapes, Vec3::new(2.0, -10.0, 9.0), Vec3::new(20.0, 30.0, 7.0));
    let stairs = body::join(&mut shapes, &[&one, &two]).unwrap();
    let parts = topology(&shapes, &stairs).unwrap();
    // The two undersides and the riser between them
    let chain = faces(&shapes, &parts, |_, at| at.z < 9.1 && at.x > -9.0 && at.y > -9.0 && at.y < 19.0 && at.x < 21.0);
    assert_eq!(chain.len(), 3);
    let areas = [vec![rectangle(v(0.0, 0.0), v(5.0, 4.0))]];
    let own = 2.0 * 4.0 * 6.0 + 3.0 * 4.0 * 9.0;
    for beyond in [0.0, 1.0, -2.0] {
        let end = Until::Faces { body: &stairs, topology: &parts, faces: &chain, beyond };
        let body = extrusion(&mut shapes, &Extrusion { areas: &areas, ends: [None, Some(end)], ..NOTHING });
        volume_is(&shapes, body, own + 20.0 * beyond, 1e-9);
        let end = Until::Bodies { bodies: &[&one, &two], beyond };
        let body = extrusion(&mut shapes, &Extrusion { areas: &areas, ends: [None, Some(end)], ..NOTHING });
        volume_is(&shapes, body, own + 20.0 * beyond, 1e-9);
    }
    // Only a part of the way is covered by one of the two undersides
    let first = faces(&shapes, &parts, |_, at| (at.z - 6.0).abs() < 1e-9);
    let end = Until::Faces { body: &stairs, topology: &parts, faces: &first, beyond: 0.0 };
    let body = extrusion(&mut shapes, &Extrusion { areas: &areas, ends: [None, Some(end)], ..NOTHING });
    // A single flat face goes on
    volume_is(&shapes, body, 120.0, 1e-9);
}

/// From a body to the next one, and from the faces of a ball by a distance.
#[test]
fn from_faces() {
    let mut shapes = Shapes::default();
    let base = block(&mut shapes, Vec3::new(-10.0, -10.0, -4.0), Vec3::new(30.0, 30.0, 6.0));
    let roof = block(&mut shapes, Vec3::new(-10.0, -10.0, 9.0), Vec3::new(30.0, 30.0, 6.0));
    let parts = topology(&shapes, &base).unwrap();
    let upper = faces(&shapes, &parts, |_, at| (at.z - 2.0).abs() < 1e-9);
    let areas = [square(4.0)];
    let start = Start::Faces { body: &base, topology: &parts, faces: &upper };
    for (end, height) in [
        (Until::Bodies { bodies: &[&base, &roof], beyond: 0.0 }, 7.0),
        (Until::Bodies { bodies: &[&base, &roof], beyond: 0.5 }, 7.5),
        (Until::At(3.0), 3.0),
        (Until::Through { bodies: &[&roof] }, 14.0),
    ] {
        let step = Extrusion { areas: &areas, start, ends: [None, Some(end)], ..NOTHING };
        let body = extrusion(&mut shapes, &step);
        volume_is(&shapes, body, 16.0 * height, 1e-8);
    }
    // Both ways from the face
    let ends = [Some(Until::At(1.5)), Some(Until::At(2.0))];
    let body = extrusion(&mut shapes, &Extrusion { areas: &areas, start, ends, ..NOTHING });
    volume_is(&shapes, body, 16.0 * 3.5, 1e-8);

    let ball = sphere(&mut shapes, Vec3::new(2.0, 2.0, 0.0), 8.0).unwrap();
    let parts = topology(&shapes, &ball).unwrap();
    let all: Vec<u32> = (0..parts.faces.len() as u32).collect();
    let start = Start::Faces { body: &ball, topology: &parts, faces: &all };
    let place = Frame { origin: Vec3::new(0.0, 0.0, -20.0), ..Frame::WORLD };
    let step = Extrusion { place, areas: &areas, start, ends: [None, Some(Until::At(3.0))], ..NOTHING };
    let body = extrusion(&mut shapes, &step);
    volume_is(&shapes, body, 48.0, 1e-4);
}

#[test]
fn both_sides_with_different_ends() {
    let mut shapes = Shapes::default();
    let roof = block(&mut shapes, Vec3::new(-10.0, -10.0, 9.0), Vec3::new(30.0, 30.0, 6.0));
    let areas = [square(4.0)];
    let ends = [Some(Until::At(3.0)), Some(Until::Bodies { bodies: &[&roof], beyond: 0.0 })];
    let step = Extrusion { areas: &areas, ends, ..NOTHING };
    let body = extrusion(&mut shapes, &step);
    let body = volume_is(&shapes, body, 16.0 * 12.0, 1e-8);
    assert_eq!(topology(&shapes, &body).unwrap().faces.len(), 6);
    let body = extrusion(&mut shapes, &Extrusion { taper: [-0.1, 0.1], ..step });
    let area = |by: f64| (4.0 + 2.0 * by).powi(2);
    volume_is(&shapes, body, volume_of(&area, 3.0, -0.1) + volume_of(&area, 9.0, 0.1), 1e-7);
}

#[test]
fn thin_walls() {
    let ring = [vec![circle(v(0.0, 0.0), 10.0)]];
    let ends = [None, Some(Until::At(3.0))];
    for (inwards, outwards) in [(2.0, 0.0), (0.0, 2.0), (1.0, 1.0)] {
        let mut shapes = Shapes::default();
        let thin = Some(Thin { inwards, outwards });
        let body = extrusion(&mut shapes, &Extrusion { areas: &ring, ends, thin, ..NOTHING });
        let (a, b): (f64, f64) = (10.0 + outwards, 10.0 - inwards);
        volume_is(&shapes, body, PI * (a * a - b * b) * 3.0, 1e-3);
    }
    // An open one: two legs and a sharp corner. Along the middle line the area is length times thickness
    let corner = border(vec![line(v(0.0, 0.0), v(10.0, 0.0)), line(v(10.0, 0.0), v(10.0, 6.0))]);
    let open = [vec![corner]];
    for (inwards, outwards) in [(2.0, 0.0), (0.0, 2.0), (1.0, 1.0)] {
        let mut shapes = Shapes::default();
        let thin = Some(Thin { inwards, outwards });
        let step = Extrusion { areas: &open, ends, thin, ..NOTHING };
        let body = extrusion(&mut shapes, &step);
        let middle = 16.0 + (outwards - inwards);
        volume_is(&shapes, body, middle * 2.0 * 3.0, 1e-9);
        // Both walls lean the same way and stay parallel; the ends stay upright
        let body = extrusion(&mut shapes, &Extrusion { taper: [0.0, 0.2], ..step });
        let expected = volume_of(&|by| (middle + 2.0 * by) * 2.0, 3.0, 0.2);
        volume_is(&shapes, body, expected, 1e-9);
    }
    // No room inside, and no thickness
    let thick = |inwards| Some(Thin { inwards, outwards: 0.0 });
    for thin in [thick(11.0), thick(0.0), thick(-1.0), thick(f64::NAN)] {
        let step = Extrusion { areas: &ring, ends, thin, ..NOTHING };
        assert_eq!(extrusion(&mut Shapes::default(), &step).unwrap_err().fault, Fault::Refused);
    }
}

#[test]
fn several_areas() {
    let hole = reversed(&circle(v(2.0, 2.0), 1.0));
    let first = [square(4.0), vec![hole]].concat();
    let ends = [None, Some(Until::At(2.0))];
    let own = (16.0 - PI) * 2.0;
    // Apart, touching along a line, and touching in a point
    for (x, y, faces) in [(6.0, 0.0, 13), (4.0, 0.0, 7 + 4), (4.0, 4.0, 13)] {
        let mut shapes = Shapes::default();
        let areas = [first.clone(), vec![rectangle(v(x, y), v(x + 3.0, y + 4.0))]];
        let body = extrusion(&mut shapes, &Extrusion { areas: &areas, ends, ..NOTHING });
        let body = volume_is(&shapes, body, own + 24.0, 1e-4);
        println!("{} faces for {faces}", topology(&shapes, &body).unwrap().faces.len());
    }
}

#[test]
fn what_is_refused() {
    let areas = [square(4.0)];
    let ends = [None, Some(Until::At(2.0))];
    let good = Extrusion { areas: &areas, ends, ..NOTHING };
    let fault = |step: &Extrusion| extrusion(&mut Shapes::default(), step).unwrap_err().fault;
    assert_eq!(fault(&Extrusion { ends: [None, None], ..good }), Fault::Refused);
    assert_eq!(fault(&Extrusion { ends: [None, Some(Until::At(0.0))], ..good }), Fault::Refused);
    assert_eq!(fault(&Extrusion { ends: [None, Some(Until::At(-1.0))], ..good }), Fault::Refused);
    assert_eq!(fault(&Extrusion { ends: [None, Some(Until::At(f64::NAN))], ..good }), Fault::Refused);
    assert_eq!(fault(&Extrusion { areas: &[], ..good }), Fault::Refused);
    assert_eq!(fault(&Extrusion { direction: Some(Vec3::ZERO), ..good }), Fault::Refused);
    assert_eq!(fault(&Extrusion { taper: [0.0, TAU / 4.0], ..good }), Fault::Refused);
    assert_eq!(fault(&Extrusion { start: Start::At(f64::INFINITY), ..good }), Fault::Refused);
    // The same without closing: nothing is left
    let steep = Extrusion { taper: [0.0, -FRAC_PI_4], ends: [None, Some(Until::At(9.0))], ..good };
    assert_eq!(fault(&steep), Fault::Refused);
    let (shapes, body) = closing(&square(4.0), 9.0, -FRAC_PI_4);
    volume_is(&shapes, body, 16.0 * 2.0 / 3.0, 1e-9);
}

/// Surface bodies: from a face to a face, both ways, and an end that does not cover them.
#[test]
fn surfaces_between_faces() {
    let mut shapes = Shapes::default();
    let base = block(&mut shapes, Vec3::new(-10.0, -10.0, -4.0), Vec3::new(30.0, 30.0, 6.0));
    let roof = block(&mut shapes, Vec3::new(-10.0, -10.0, 9.0), Vec3::new(12.0, 30.0, 6.0));
    let parts = topology(&shapes, &base).unwrap();
    let upper = faces(&shapes, &parts, |_, at| (at.z - 2.0).abs() < 1e-9);
    let start = Start::Faces { body: &base, topology: &parts, faces: &upper };
    let short = [vec![vec![(0, line(v(-3.0, 0.0), v(1.0, 3.0)))]]];
    let long = [vec![vec![(0, line(v(-3.0, 0.0), v(5.0, 6.0)))]]];
    let ways = [
        (start, None, Until::Bodies { bodies: &[&base, &roof], beyond: 0.0 }, 7.0),
        (start, None, Until::At(3.0), 3.0),
        (Start::At(5.0), Some(Until::At(1.0)), Until::Bodies { bodies: &[&roof], beyond: -1.0 }, 4.0),
    ];
    for (start, back, end, height) in ways {
        let step = Extrusion { areas: &short, start, ends: [back, Some(end)], solid: false, ..NOTHING };
        let body = extrusion(&mut shapes, &step).unwrap();
        assert!(!body.solid);
        near(body::measure(&shapes, &body).unwrap().area, 5.0 * height, 1e-9);
        assert_eq!(topology(&shapes, &body).unwrap().faces.len(), 1);
    }
    // The roof ends at x = 2
    let end = Until::Bodies { bodies: &[&roof], beyond: 0.0 };
    let step = Extrusion { areas: &long, ends: [None, Some(end)], solid: false, ..NOTHING };
    assert_eq!(extrusion(&mut shapes, &step).unwrap_err().fault, Fault::Refused);
}

/// A cone lies in the way of the middle, and the rest goes past it up to a plate. Nothing goes on behind the cone.
#[test]
fn past_a_cone() {
    let mut shapes = Shapes::default();
    let end = |x: f64, radius: f64| End { centre: Vec3::new(x, 1.0, 9.0), radius };
    let lying = cone(&mut shapes, end(-20.0, 1.0), end(20.0, 5.0)).unwrap();
    let plate = block(&mut shapes, Vec3::new(-30.0, -30.0, 20.0), Vec3::new(60.0, 60.0, 4.0));
    let areas = [vec![rectangle(v(-6.0, -6.0), v(6.0, 6.0))]];
    let stops = Until::Bodies { bodies: &[&lying, &plate], beyond: 0.0 };
    let body = extrusion(&mut shapes, &Extrusion { areas: &areas, ends: [None, Some(stops)], ..NOTHING });
    // Its radius is 3 + x / 10 there: 11 mm above its axis and half of its sections are taken away
    let radii =
        |power: i32| (0..4000).map(|i| (3.0 + (f64::from(i) + 0.5) * 0.0003 - 0.6).powi(power) * 0.003).sum::<f64>();
    volume_is(&shapes, body, 144.0 * 20.0 - 2.0 * 11.0 * radii(1) - PI / 2.0 * radii(2), 1e-4);
}
