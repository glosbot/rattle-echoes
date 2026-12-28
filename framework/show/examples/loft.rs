// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! One picture for each variant of a loft: `cargo run --release -p show --example loft FOLDER`.

use body::{Body, Shapes};
use feature::{Loft, LoftEnd, LoftWays, Section, loft, loft_with};
use geom::{Curve, Frame, Segment, Spline};
use num::Vec3;
use show::Show;
use sketch::Border;
use std::error::Error;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

type Done<T> = Result<T, Box<dyn Error>>;
type Place = (Frame, Vec<Border>);

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn at(x: f64, z: f64) -> Frame {
    Frame { origin: v(x, 0.0, z), ..Frame::WORLD }
}

fn line(from: Vec3, to: Vec3) -> Done<Segment> {
    let direction = (to - from).unit().ok_or("two different points")?;
    Ok(Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: (to - from).length() })
}

/// The lines through points, closed or open.
fn lines(points: &[Vec3], closed: bool) -> Done<Vec<Segment>> {
    let count = points.len();
    (0..if closed { count } else { count - 1 }).map(|i| line(points[i], points[(i + 1) % count])).collect()
}

fn polygon(points: &[Vec3]) -> Done<Border> {
    Ok(lines(points, true)?.into_iter().enumerate().map(|(i, line)| (i as u32, line)).collect())
}

fn regular(count: usize, radius: f64, turn: f64) -> Vec<Vec3> {
    let corner = |i: usize| (i as f64 / count as f64 * TAU + turn).sin_cos();
    (0..count).map(|i| v(radius * corner(i).1, radius * corner(i).0, 0.0)).collect()
}

fn circle(radius: f64) -> Border {
    vec![(0, Segment { curve: Curve::Circle { frame: Frame::WORLD, radius }, start: 0.0, end: TAU })]
}

/// The same border the other way, as it runs around a hole.
fn hole(border: &Border) -> Border {
    border.iter().rev().enumerate().map(|(i, (_, segment))| (i as u32, segment.reversed())).collect()
}

fn smooth(points: &[Vec3], closed: bool) -> Done<Vec<Segment>> {
    let spline = Spline::fitted(points, closed, [None, None])?;
    let (start, end) = spline.domain();
    Ok(vec![Segment { curve: Curve::Spline(Arc::new(spline)), start, end }])
}

/// A solid through sections, with rails or a centre line.
fn guided(
    shapes: &mut Shapes,
    places: &[Place],
    rails: &[Vec<Segment>],
    centre_line: Option<&[Segment]>,
    closed: bool,
) -> Done<Body> {
    let sections: Vec<Section> = places.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    Ok(loft(shapes, &Loft { sections: &sections, rails, centre_line, closed, solid: true })?)
}

fn made(shapes: &mut Shapes, places: &[Place], closed: bool, ways: &LoftWays) -> Done<Body> {
    let sections: Vec<Section> = places.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    Ok(loft_with(shapes, &Loft { sections: &sections, rails: &[], centre_line: None, closed, solid: true }, ways)?)
}

/// A place on a ring around the z axis: x points outwards, y up.
fn around(radius: f64, angle: f64) -> Done<Frame> {
    let out = v(angle.cos(), angle.sin(), 0.0);
    place(out * radius, out.cross(Vec3::Z), out)
}

fn place(origin: Vec3, z: Vec3, x: Vec3) -> Done<Frame> {
    Frame::new(origin, z, x).ok_or_else(|| "a frame without directions".into())
}

fn ends<'a>(one: LoftEnd<'a>, two: LoftEnd<'a>) -> LoftWays<'a> {
    LoftWays { ends: [one, two], ..LoftWays::default() }
}

fn main() -> Done<()> {
    let mut show = Show::new()?;
    let slanted = v(1.0, -1.3, 0.8);

    // Four rails with a corner half way, and a hole that goes with them
    let mut shapes = Shapes::default();
    let corners = regular(4, 20.0, PI / 4.0);
    let tube = |x: f64, z: f64| -> Done<Place> { Ok((at(x, z), vec![polygon(&corners)?, hole(&circle(9.0))])) };
    let mut kinked = Vec::new();
    for corner in &corners {
        kinked.push(lines(&[*corner, *corner * 1.5 + Vec3::Z * 25.0, *corner + Vec3::Z * 50.0], false)?);
    }
    let body = guided(&mut shapes, &[tube(0.0, 0.0)?, tube(0.0, 50.0)?], &kinked, None, false)?;
    let name = "rails together with holes, in a closed loft, or around a corner";
    show.from(slanted).add("loft", name, &shapes, &[&body])?;

    // A bar along a closed line with three waves
    let mut shapes = Shapes::default();
    let way = |angle: f64| {
        let radius = 40.0 + 8.0 * (3.0 * angle).cos();
        v(radius * angle.cos(), radius * angle.sin(), 0.0)
    };
    let points: Vec<Vec3> = (0..24).map(|i| way(f64::from(i) / 24.0 * TAU)).collect();
    let middle = smooth(&points, true)?;
    let mut places = Vec::new();
    for i in 0..6 {
        let angle = f64::from(i) / 6.0 * TAU;
        let out = v(angle.cos(), angle.sin(), 0.0);
        let half = if i % 2 == 0 { 9.0 } else { 6.0 };
        places.push((place(way(angle), out.cross(Vec3::Z), out)?, vec![polygon(&regular(4, half, PI / 4.0))?]));
    }
    let body = guided(&mut shapes, &places, &[], Some(&middle), true)?;
    show.from(slanted).add("loft", "closed centre line", &shapes, &[&body])?;

    // A square bar that comes back turned by a quarter
    let mut shapes = Shapes::default();
    let mut places = Vec::new();
    for i in 0..8 {
        let share = f64::from(i) / 8.0;
        places.push((around(35.0, share * TAU)?, vec![polygon(&regular(4, 13.0, PI / 4.0 + share * FRAC_PI_2))?]));
    }
    let body = made(&mut shapes, &places, true, &LoftWays::default())?;
    show.from(slanted).add(
        "loft",
        "closed loft whose outline comes back turned to another corner",
        &shapes,
        &[&body],
    )?;

    // Left without a direction, in the middle upwards at both ends, right the same and stronger
    let mut shapes = Shapes::default();
    let mut bodies = Vec::new();
    for (x, weight) in [(0.0, None), (50.0, Some(1.0)), (100.0, Some(2.0))] {
        let end = || weight.map_or(LoftEnd::Free, |weight| LoftEnd::Along { direction: Vec3::Z, weight });
        let square = polygon(&regular(4, 13.0, PI / 4.0))?;
        let places = [(at(x, 0.0), vec![square.clone()]), (at(x + 22.0, 40.0), vec![square])];
        bodies.push(made(&mut shapes, &places, false, &ends(end(), end()))?);
    }
    let all: Vec<&Body> = bodies.iter().collect();
    let front = v(0.25, -1.0, 0.35);
    show.from(front).add("loft", "ends that begin in a given direction or with a given strength", &shapes, &all)?;

    // On a cone: left without a condition, then G1, right G2 on a piece of a ball
    let mut shapes = Shapes::default();
    let disc = |x: f64, z: f64, r: f64| (at(x, z), vec![circle(r)]);
    let mut bodies = Vec::new();
    for (x, smooth) in [(0.0, false), (55.0, true)] {
        let cone = made(&mut shapes, &[disc(x, 0.0, 22.0), disc(x, 15.0, 12.0)], false, &LoftWays::default())?;
        let end = if smooth { LoftEnd::Beside { body: &cone, bends: false, weight: 1.0 } } else { LoftEnd::Free };
        let next = made(&mut shapes, &[disc(x, 15.0, 12.0), disc(x, 40.0, 18.0)], false, &ends(end, LoftEnd::Free))?;
        bodies.extend([cone, next]);
    }
    let ball = feature::sphere(&mut shapes, v(110.0, 0.0, 0.0), 20.0)?;
    let plane = Frame { origin: Vec3::Z * 12.0, ..Frame::WORLD };
    let below = feature::split(&mut shapes, &ball, feature::Knife::Plane(&plane))?;
    let below =
        below.into_iter().find(|part| part.mesh.points.iter().any(|p| p.z < 0.0)).ok_or("a part of the ball")?;
    let end = LoftEnd::Beside { body: &below, bends: true, weight: 1.0 };
    let next =
        made(&mut shapes, &[disc(110.0, 12.0, 16.0), disc(110.0, 40.0, 18.0)], false, &ends(end, LoftEnd::Free))?;
    bodies.extend([below, next]);
    let all: Vec<&Body> = bodies.iter().collect();
    show.from(front).add("loft", "ends that go on smoothly from the faces beside them (G1, G2)", &shapes, &all)?;

    // A pointed tip beside a round one
    let mut shapes = Shapes::default();
    let round = LoftEnd::Round { weight: 1.0 };
    let tip = |x: f64| (at(x, 45.0), vec![]);
    let pointed = made(&mut shapes, &[disc(0.0, 0.0, 18.0), tip(0.0)], false, &LoftWays::default())?;
    let blunt = made(&mut shapes, &[disc(45.0, 0.0, 18.0), tip(45.0)], false, &ends(LoftEnd::Free, round))?;
    show.from(front).add("loft", "round tip at a point", &shapes, &[&pointed, &blunt])?;

    // The same four outlines smooth and straight
    let mut shapes = Shapes::default();
    let mut bodies = Vec::new();
    for (x, ruled) in [(0.0, false), (50.0, true)] {
        let places = [
            (at(x, 0.0), vec![polygon(&regular(4, 20.0, PI / 4.0))?]),
            (at(x, 15.0), vec![circle(9.0)]),
            (at(x, 32.0), vec![polygon(&regular(6, 18.0, 0.0))?]),
            (at(x, 45.0), vec![polygon(&regular(6, 10.0, 0.0))?]),
        ];
        bodies.push(made(&mut shapes, &places, false, &LoftWays { ruled, ..LoftWays::default() })?);
    }
    show.from(front).add("loft", "straight (ruled) between all outlines", &shapes, &[&bodies[0], &bodies[1]])?;

    // Corner to corner, and by hand to the next corner
    let mut shapes = Shapes::default();
    let square = regular(4, 20.0, PI / 4.0);
    let mut bodies = Vec::new();
    for (x, by) in [(0.0, 0), (50.0, 1)] {
        let line = |i: usize| vec![square[i] + v(x, 0.0, 0.0), square[(i + by) % 4] + v(x, 0.0, 45.0)];
        let joined: Vec<Vec<Vec3>> = (0..4).map(line).collect();
        let places = [(at(x, 0.0), vec![polygon(&square)?]), (at(x, 45.0), vec![polygon(&square)?])];
        bodies.push(made(&mut shapes, &places, false, &LoftWays { joined: &joined, ..LoftWays::default() })?);
    }
    show.from(front).add("loft", "corners of the outlines joined by hand", &shapes, &[&bodies[0], &bodies[1]])?;

    // A slab joined to itself after half a turn is refused; the picture has a small ball at the place that it names
    let mut shapes = Shapes::default();
    let slab = [v(20.0, 5.0, 0.0), v(-20.0, 5.0, 0.0), v(-20.0, -5.0, 0.0), v(20.0, -5.0, 0.0)];
    let top = [v(-20.0, -5.0, 0.0), v(20.0, -5.0, 0.0), v(20.0, 7.0, 0.0), v(-20.0, 5.0, 0.0)];
    let joined: Vec<Vec<Vec3>> = (0..4).map(|i| vec![slab[i], top[i] + Vec3::Z * 40.0]).collect();
    let places = [(at(0.0, 0.0), vec![polygon(&slab)?]), (at(0.0, 40.0), vec![polygon(&top)?])];
    let text = match made(&mut shapes, &places, false, &LoftWays { joined: &joined, ..LoftWays::default() }) {
        Ok(_) => return Err("a skin that crosses itself was not refused".into()),
        Err(error) => error.to_string(),
    };
    let words = text.split("near ").nth(1).ok_or("a place in the message")?.split([' ', ',']);
    let near: Vec<f64> = words.filter_map(|word| word.parse().ok()).take(3).collect();
    let &[x, y, z] = &near[..] else { return Err(format!("no place in: {text}").into()) };
    let mut shapes = Shapes::default();
    let plates = [
        feature::cuboid(&mut shapes, &Frame { origin: v(0.0, 0.0, -0.5), ..Frame::WORLD }, v(40.0, 10.0, 1.0))?,
        feature::cuboid(&mut shapes, &Frame { origin: v(0.0, 1.0, 40.5), ..Frame::WORLD }, v(40.0, 12.0, 1.0))?,
        feature::sphere(&mut shapes, v(x, y, z), 2.0)?,
    ];
    let mut rods = Vec::new();
    for line in &joined {
        let way = line[1] - line[0];
        let side = way.cross(Vec3::Y).unit().ok_or("a side")?;
        let ends = [line[0], line[1]].map(|end| place(end, way, side));
        let [foot, head] = ends;
        rods.push(made(
            &mut shapes,
            &[(foot?, vec![circle(0.6)]), (head?, vec![circle(0.6)])],
            false,
            &LoftWays::default(),
        )?);
    }
    let all: Vec<&Body> = plates.iter().chain(&rods).collect();
    show.from(slanted).add("loft", "says when the skin crosses itself between two outlines", &shapes, &all)?;
    Ok(())
}
