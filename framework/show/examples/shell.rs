// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Hollow bodies, faces copied beside themselves, sheets that become solid or larger:
//! `cargo run --release -p show --example shell FOLDER`.

use body::measure::Tree;
use body::{Body, Shapes, Topology, topology};
use feature::{Axis, Beyond, Extrude, Knife, OwnWall, Radius, Rounding, Shell};
use geom::{Curve, Frame, Segment, Spline};
use num::{Result, Vec3};
use show::Show;
use sketch::Border;
use std::f64::consts::{PI, TAU};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn at(x: f64, y: f64, z: f64) -> Frame {
    Frame { origin: v(x, y, z), ..Frame::WORLD }
}

fn line(a: Vec3, b: Vec3) -> Segment {
    let length = (b - a).length();
    Segment { curve: Curve::Line { origin: a, direction: (b - a) / length }, start: 0.0, end: length }
}

fn arc(x: f64, y: f64, radius: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: at(x, y, 0.0), radius }, start, end }
}

fn outline(pieces: Vec<Segment>) -> Border {
    pieces.into_iter().enumerate().map(|(i, piece)| (i as u32, piece)).collect()
}

fn polygon(corners: &[(f64, f64)]) -> Border {
    let at = |i: usize| v(corners[i % corners.len()].0, corners[i % corners.len()].1, 0.0);
    outline((0..corners.len()).map(|i| line(at(i), at(i + 1))).collect())
}

/// A closed wavy outline.
fn wavy() -> Result<Border> {
    let point = |i: usize| {
        let angle = TAU * i as f64 / 24.0;
        let radius = 18.0 + 2.0 * (3.0 * angle).cos();
        v(radius * angle.cos(), radius * angle.sin(), 0.0)
    };
    let spline = Spline::through_closed(&(0..24).map(point).collect::<Vec<_>>()).map_err(num::Error::refused)?;
    let (start, end) = spline.domain();
    Ok(outline(vec![Segment { curve: Curve::Spline(spline.into()), start, end }]))
}

/// All bodies of one picture, and the steps that make them.
#[derive(Default)]
struct Bench {
    shapes: Shapes,
}

impl Bench {
    fn block(&mut self, place: Frame, size: [f64; 3]) -> Result<Body> {
        feature::cuboid(&mut self.shapes, &place, v(size[0], size[1], size[2]))
    }

    fn prism(&mut self, place: Frame, border: Border, height: f64) -> Result<Body> {
        let step = Extrude { place, borders: &[border], start: 0.0, end: height, taper: [0.0, 0.0], solid: true };
        feature::extrude(&mut self.shapes, &step)
    }

    fn know(&self, body: &Body) -> Result<Topology> {
        topology(&self.shapes, body)
    }

    /// The faces at some places.
    fn faces(&self, body: &Body, places: &[Vec3]) -> Result<Vec<u32>> {
        let (known, tree) = (self.know(body)?, Tree::new(&body.mesh)?);
        let face = |place: &Vec3| {
            let triangle = tree.nearest(*place).triangle;
            known.faces.iter().position(|face| face.triangles.contains(&triangle)).unwrap_or(0) as u32
        };
        Ok(places.iter().map(face).collect())
    }

    /// The edges whose middle passes a test.
    fn edges(&self, body: &Body, choose: impl Fn(Vec3) -> bool) -> Result<Vec<u32>> {
        let known = self.know(body)?;
        let middle = |curve: &Segment| curve.curve.point((curve.start + curve.end) / 2.0);
        let all = (0..).zip(&known.edges).filter(|(_, edge)| choose(middle(&edge.curve)));
        Ok(all.map(|(number, _)| number).collect())
    }

    fn round(&mut self, body: &Body, radius: f64, choose: impl Fn(Vec3) -> bool) -> Result<Body> {
        let (known, edges) = (self.know(body)?, self.edges(body, choose)?);
        let rounding = Rounding { edges, radius: Radius::Constant(radius), smooth: false };
        feature::fillet(&mut self.shapes, body, &known, &[rounding], true)
    }

    /// A wall behind all faces but those at the places in `open`.
    fn shell(&mut self, body: &Body, open: &[Vec3], [inside, outside]: [f64; 2], others: &[OwnWall]) -> Result<Body> {
        let (known, open) = (self.know(body)?, self.faces(body, open)?);
        let step = Shell { open: &open, inside, outside, others, ..Shell::default() };
        feature::shell(&mut self.shapes, body, &known, &step)
    }

    fn offset(&mut self, body: &Body, places: &[Vec3], distance: f64) -> Result<Body> {
        let (known, faces) = (self.know(body)?, self.faces(body, places)?);
        feature::offset(&mut self.shapes, body, &known, &faces, distance)
    }

    fn extend(&mut self, sheet: &Body, choose: impl Fn(Vec3) -> bool, distance: f64, beyond: Beyond) -> Result<Body> {
        let (known, edges) = (self.know(sheet)?, self.edges(sheet, choose)?);
        feature::extend(&mut self.shapes, sheet, &known, &edges, distance, beyond)
    }

    /// The part behind a plane that looks at the eye.
    fn behind(&mut self, body: &Body, origin: Vec3, towards: Vec3) -> Result<Body> {
        let place = Frame::around(origin, towards).unwrap_or(Frame::WORLD);
        let parts = feature::split(&mut self.shapes, body, Knife::Plane(&place))?;
        let depth = |part: &Body| part.mesh.points.iter().map(|p| (*p - origin).dot(towards)).fold(0.0, f64::min);
        let nearest = parts.into_iter().min_by(|a, b| depth(a).total_cmp(&depth(b)));
        nearest.ok_or_else(|| num::Error::broken("a cut without parts"))
    }
}

fn draw(show: &mut Show, bench: &Bench, [operation, variant]: [&str; 2], bodies: &[Body]) -> Result<()> {
    show.add(operation, variant, &bench.shapes, &bodies.iter().collect::<Vec<_>>())
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut show = Show::new()?;
    shells(&mut show)?;
    soft_shells(&mut show)?;
    sheets(&mut show)?;
    wider(&mut show)?;
    Ok(())
}

fn shells(show: &mut Show) -> Result<()> {
    let high = v(1.0, -1.6, 1.6);
    let mut bench = Bench::default();
    let block = bench.block(at(0.0, 0.0, 10.0), [40.0, 30.0, 20.0])?;
    let one = bench.shell(&block, &[v(0.0, 0.0, 20.0)], [2.0, 0.0], &[])?;
    let block = bench.block(at(55.0, 0.0, 10.0), [40.0, 30.0, 20.0])?;
    let two = bench.shell(&block, &[v(55.0, 0.0, 20.0), v(55.0, -15.0, 10.0)], [2.0, 0.0], &[])?;
    draw(show.from(high), &bench, ["shell", "flat faces, one or more openings"], &[one, two])?;

    let mut bench = Bench::default();
    let rod = bench.prism(at(0.0, 0.0, 0.0), outline(vec![arc(0.0, 0.0, 12.0, 0.0, TAU)]), 24.0)?;
    let cup = bench.shell(&rod, &[v(0.0, 0.0, 24.0)], [2.0, 0.0], &[])?;
    let end = |z: f64, radius: f64| feature::End { centre: v(32.0, 0.0, z), radius };
    let cone = feature::cone(&mut bench.shapes, end(0.0, 6.0), end(24.0, 14.0))?;
    let funnel = bench.shell(&cone, &[v(32.0, 0.0, 24.0), v(32.0, 0.0, 0.0)], [2.0, 0.0], &[])?;
    let ball = feature::sphere(&mut bench.shapes, v(66.0, 0.0, 14.0), 14.0)?;
    let ball = bench.behind(&ball, v(66.0, 0.0, 14.0), v(0.0, 0.0, 1.0))?;
    let bowl = bench.shell(&ball, &[v(66.0, 0.0, 14.0)], [2.0, 0.0], &[])?;
    let axis = Axis { origin: v(105.0, 8.0, 6.0), direction: Vec3::Z };
    let ring = feature::torus(&mut bench.shapes, &axis, 14.0, 6.0)?;
    let ring = bench.behind(&ring, axis.origin, v(0.0, -1.0, 0.0))?;
    let bend = bench.shell(&ring, &[v(91.0, 8.0, 6.0), v(119.0, 8.0, 6.0)], [1.5, 0.0], &[])?;
    draw(show, &bench, ["shell", "round faces: cylinder, cone, ball, ring"], &[cup, funnel, bowl, bend])?;

    let mut bench = Bench::default();
    let before = bench.prism(at(0.0, 0.0, 0.0), wavy()?, 30.0)?;
    let other = bench.prism(at(46.0, 0.0, 0.0), wavy()?, 30.0)?;
    let can = bench.shell(&other, &[v(46.0, 0.0, 30.0)], [2.0, 0.0], &[])?;
    draw(show, &bench, ["shell", "spline faces"], &[before, can])?;

    // The same block three times, its size drawn as a plate below
    let mut bench = Bench::default();
    let mut bodies = Vec::new();
    for (i, wall) in [[3.0, 0.0], [0.0, 3.0], [1.5, 1.5]].into_iter().enumerate() {
        let x = 42.0 * i as f64;
        bodies.push(bench.block(at(x, 0.0, -9.0), [30.0, 30.0, 2.0])?);
        let block = bench.block(at(x, 0.0, 10.0), [30.0, 30.0, 20.0])?;
        bodies.push(bench.shell(&block, &[v(x, 0.0, 20.0)], wall, &[])?);
    }
    draw(show, &bench, ["shell", "inwards, outwards, both"], &bodies)?;

    let mut bench = Bench::default();
    let block = bench.block(at(0.0, 0.0, 10.0), [40.0, 30.0, 20.0])?;
    let face = bench.faces(&block, &[v(20.0, 0.0, 10.0)])?[0];
    let thick = OwnWall { face, inside: 10.0, outside: 0.0 };
    let tray = bench.shell(&block, &[v(0.0, 0.0, 20.0)], [2.0, 0.0], &[thick])?;
    draw(show, &bench, ["shell", "a different thickness for single faces"], &[tray])?;

    let mut bench = Bench::default();
    let block = bench.block(at(0.0, 0.0, 10.0), [40.0, 30.0, 20.0])?;
    let closed = bench.shell(&block, &[], [3.0, 0.0], &[])?;
    let half = bench.behind(&closed, v(0.0, 0.0, 10.0), v(0.0, -1.0, 0.0))?;
    let block = bench.block(at(50.0, 0.0, 10.0), [40.0, 30.0, 20.0])?;
    let closed = bench.shell(&block, &[], [3.0, 0.0], &[])?;
    draw(show, &bench, ["shell", "no opening (closed hollow)"], &[half, closed])
}

fn soft_shells(show: &mut Show) -> Result<()> {
    // Seen from above: round outside, sharp inside where the wall is as thick as the rounding or thicker
    let mut bench = Bench::default();
    let mut bodies = Vec::new();
    for (i, wall) in [2.0, 5.0, 7.0].into_iter().enumerate() {
        let x = 48.0 * i as f64;
        let block = bench.block(at(x, 0.0, 10.0), [40.0, 40.0, 20.0])?;
        let soft = bench.round(&block, 5.0, |p| (p.x - x).abs() == 20.0 && p.y.abs() == 20.0)?;
        bodies.push(bench.shell(&soft, &[v(x, 0.0, 20.0)], [wall, 0.0], &[])?);
    }
    draw(show.from(v(0.2, -0.8, 2.4)), &bench, ["shell", "roundings that vanish inside"], &bodies)
}

fn sheets(show: &mut Show) -> Result<()> {
    let mut bench = Bench::default();
    let block = bench.block(at(0.0, 0.0, 10.0), [40.0, 30.0, 20.0])?;
    let soft = bench.round(&block, 6.0, |p| p.x == 20.0 && p.z == 20.0)?;
    let sheet = bench.offset(&soft, &[v(0.0, 0.0, 20.0), v(18.3, 0.0, 18.3), v(20.0, 0.0, 5.0)], 6.0)?;
    draw(
        show.from(v(1.0, -1.6, 1.1)),
        &bench,
        ["surface_offset", "flat and round faces, several that meet"],
        &[soft, sheet],
    )?;

    let mut bench = Bench::default();
    let can = bench.prism(at(0.0, 0.0, 0.0), wavy()?, 24.0)?;
    let sheet = bench.offset(&can, &[v(20.0, 0.0, 12.0)], 5.0)?;
    draw(show.from(v(1.0, -1.6, 1.8)), &bench, ["surface_offset", "spline faces"], &[can, sheet])?;

    // A bent sheet, then its thickness on one side, then on both
    let mut bench = Bench::default();
    let mut bodies = Vec::new();
    for i in 0..3 {
        let y = 34.0 * f64::from(i);
        let border = outline(vec![arc(0.0, 0.0, 16.0, 0.0, PI), line(v(-16.0, 0.0, 0.0), v(16.0, 0.0, 0.0))]);
        let place = Frame::new(v(0.0, y, 0.0), v(0.0, -1.0, 0.0), Vec3::X).unwrap_or(Frame::WORLD);
        let rod = bench.prism(place, border, 20.0)?;
        let sheet = bench.offset(&rod, &[v(0.0, y - 10.0, 16.0)], 0.0)?;
        bodies.push(match i {
            0 => sheet,
            i => feature::thicken(&mut bench.shapes, &sheet, 3.0, i == 2)?,
        });
    }
    draw(show.from(v(1.6, -1.2, 0.9)), &bench, ["thicken", "one side, both sides"], &bodies)?;

    let mut bench = Bench::default();
    let mut bodies = Vec::new();
    for x in [0.0, 50.0] {
        let star = polygon(&[(16.0, 0.0), (6.0, 6.0), (0.0, 16.0), (-12.0, 12.0), (-16.0, 0.0), (0.0, -14.0)]);
        let star = bench.prism(at(x, 0.0, 0.0), star, 20.0)?;
        let sides = [(11.0, 3.0), (3.0, 11.0), (-6.0, 14.0), (-14.0, 6.0), (-8.0, -7.0), (8.0, -7.0)];
        let sides: Vec<Vec3> = sides.iter().map(|(a, b)| v(x + a, *b, 10.0)).collect();
        // All sides make a closed ring, five of them an open one
        let sheet = bench.offset(&star, if x == 0.0 { &sides } else { &sides[..5] }, 0.0)?;
        bodies.push(feature::thicken(&mut bench.shapes, &sheet, 2.0, false)?);
    }
    let name = "closed or open sheets of several free faces with sharp folds";
    draw(show.from(v(1.0, -1.6, 1.8)), &bench, ["thicken", name], &bodies)
}

fn wider(show: &mut Show) -> Result<()> {
    // A quarter of a pipe, then longer at its upper border: on around the axis, or straight on
    let mut bench = Bench::default();
    let mut bodies = Vec::new();
    for (i, beyond) in [None, Some(Beyond::Surface), Some(Beyond::Straight)].into_iter().enumerate() {
        let y = 34.0 * i as f64;
        let corner = [line(v(0.0, 16.0, 0.0), Vec3::ZERO), line(Vec3::ZERO, v(16.0, 0.0, 0.0))];
        let border = outline([arc(0.0, 0.0, 16.0, 0.0, PI / 2.0)].into_iter().chain(corner).collect());
        let place = Frame::new(v(0.0, y, 0.0), v(0.0, -1.0, 0.0), Vec3::X).unwrap_or(Frame::WORLD);
        let rod = bench.prism(place, border, 20.0)?;
        let slant = 16.0 * 0.5f64.sqrt();
        let sheet = bench.offset(&rod, &[v(slant, y - 10.0, slant)], 0.0)?;
        bodies.push(match beyond {
            None => sheet,
            Some(beyond) => bench.extend(&sheet, |p| (p.z - 16.0).abs() < 1e-6, 14.0, beyond)?,
        });
    }
    draw(show.from(v(0.7, -1.6, 0.9)), &bench, ["extend", "in its own shape, or straight on"], &bodies)
}
