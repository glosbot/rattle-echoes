// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What a sweep, a pipe and an evolved frame can do: `cargo run --release -p show --example sweep FOLDER`.

use body::{Body, Shapes};
use feature::{
    End, Evolved, Fit, PathCorners, Pipe, PipeSection, Stand, Sweep, SweepSolid, Ways, cone, cuboid, evolved, pipe,
    sweep_by, sweep_solid,
};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Error, Result, Vec3};
use show::Show;
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

const fn at(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn line(a: Vec3, b: Vec3) -> Segment {
    let direction = (b - a).unit().unwrap_or(Vec3::Z);
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
}

/// Around a middle, right-handed around an axis, from a point on.
fn arc(middle: Vec3, axis: Vec3, from: Vec3, angle: f64) -> Result<Segment> {
    let frame = Frame::new(middle, axis, from - middle).ok_or(Error::argument("no arc"))?;
    Ok(Segment { curve: Curve::Circle { frame, radius: (from - middle).length() }, start: 0.0, end: angle })
}

fn lines(corners: &[Vec3]) -> Vec<Segment> {
    corners.windows(2).map(|pair| line(pair[0], pair[1])).collect()
}

/// The curve of degree 3 with these control points.
fn curve(points: [Vec3; 4]) -> Segment {
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    let spline = Spline { degree: 3, knots, points: points.to_vec(), weights: Vec::new() };
    Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
}

/// A screw around z that begins on the x axis.
fn screw(radius: f64, pitch: f64, turns: f64) -> Segment {
    let count = (turns * 48.0).ceil() as usize;
    let step = TAU * turns / count as f64;
    let (mut knots, mut points) = (vec![0.0], Vec::new());
    for i in 0..=count {
        let t = step * i as f64;
        let p = at(radius * t.cos(), radius * t.sin(), pitch * t / TAU);
        let d = at(-radius * t.sin(), radius * t.cos(), pitch / TAU) * (step / 3.0);
        knots.extend([t; 3]);
        points.extend((i > 0).then_some(p - d));
        points.push(p);
        points.extend((i < count).then_some(p + d));
    }
    let end = step * count as f64;
    knots.push(end);
    let spline = Spline { degree: 3, knots, points, weights: Vec::new() };
    Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end }
}

fn border(pieces: Vec<Segment>) -> Border {
    pieces.into_iter().enumerate().map(|(i, piece)| (i as u32, piece)).collect()
}

fn polygon(corners: &[[f64; 2]]) -> Border {
    let point = |i: usize| at(corners[i % corners.len()][0], corners[i % corners.len()][1], 0.0);
    border((0..corners.len()).map(|i| line(point(i), point(i + 1))).collect())
}

fn rectangle(x: [f64; 2], y: [f64; 2]) -> Border {
    polygon(&[[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]])
}

/// A hole runs the other way round.
fn hole(border: &Border) -> Border {
    border.iter().rev().map(|(i, piece)| (*i, piece.reversed())).collect()
}

struct Page {
    show: Show,
    shapes: Shapes,
}

impl Page {
    fn sweep(&mut self, borders: &[Border], path: &[Segment], step: [f64; 2], ways: &Ways) -> Result<Body> {
        self.sweep_from(Frame::WORLD, borders, path, step, ways)
    }

    fn sweep_from(
        &mut self,
        place: Frame,
        borders: &[Border],
        path: &[Segment],
        step: [f64; 2],
        ways: &Ways,
    ) -> Result<Body> {
        let [twist, scale] = step;
        let step = Sweep { place, borders, path, keeps_direction: false, twist, scale, solid: true };
        sweep_by(&mut self.shapes, &step, ways)
    }

    /// A curve as a thin rod.
    fn rod(&mut self, path: &[Segment]) -> Result<Body> {
        let step =
            Pipe { path, section: PipeSection::Round, size: 0.5, wall: None, corners: PathCorners::Rounded, part: 1.0 };
        pipe(&mut self.shapes, &step)
    }

    fn add(
        &mut self,
        operation: &str,
        variant: &str,
        from: Vec3,
        bodies: &[&Body],
    ) -> std::result::Result<(), Box<dyn std::error::Error>> {
        self.show.from(from).add(operation, variant, &self.shapes, bodies)?;
        Ok(())
    }
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut page = Page { show: Show::new()?, shapes: Shapes::default() };
    let plain = Ways::default();
    let rounded = Ways { corners: PathCorners::Rounded, ..plain };
    let (up, front) = (at(0.0, 0.0, 20.0), at(-0.8, -1.6, 1.0));
    let moved = |path: &[Vec3], by: Vec3| lines(&path.iter().map(|p| *p + by).collect::<Vec<_>>());
    let beside = |by: Vec3| Frame { origin: by, ..Frame::WORLD };

    // Left cut, right rounded
    let bar = [rectangle([-3.0, 3.0], [-3.0, 3.0]), hole(&rectangle([-1.5, 1.5], [-1.5, 1.5]))];
    let bent = [Vec3::ZERO, up, at(18.0, 0.0, 30.0), at(18.0, 20.0, 30.0)];
    let one = page.sweep(&bar, &lines(&bent), [0.0, 1.0], &plain)?;
    let by = at(34.0, 0.0, 0.0);
    let two = page.sweep_from(beside(by), &bar, &moved(&bent, by), [0.0, 1.0], &rounded)?;
    page.add("sweep", "path with corners rounded by the outline", front, &[&one, &two])?;

    // Left it grows, right it turns
    let small = [rectangle([-2.0, 2.0], [-2.0, 2.0])];
    let corner = [Vec3::ZERO, up, at(24.0, 0.0, 20.0)];
    let one = page.sweep(&small, &lines(&corner), [0.0, 2.2], &plain)?;
    let turned = [rectangle([-4.0, 4.0], [-2.0, 2.0])];
    let two = page.sweep_from(beside(by), &turned, &moved(&corner, by), [1.5 * PI, 1.0], &plain)?;
    page.add("sweep", "path with corners and an outline that turns or grows", front, &[&one, &two])?;

    let path = [line(Vec3::ZERO, up), arc(at(0.0, 0.0, 32.0), -Vec3::Y, up, FRAC_PI_2)?];
    let one = page.sweep(&bar, &path, [0.0, 1.0], &plain)?;
    page.add("sweep", "path with a corner beside a curve", front, &[&one])?;

    let ring = [arc(at(16.0, 0.0, 0.0), Vec3::Y, Vec3::ZERO, TAU)?];
    let one = page.sweep(&[rectangle([-3.5, 3.5], [-3.5, 3.5])], &ring, [FRAC_PI_2, 1.0], &plain)?;
    page.add("sweep", "closed path that comes back turned", at(-0.5, -1.5, 0.6), &[&one])?;

    let place = Frame::new(at(12.0, 0.0, 0.0), at(0.0, TAU * 12.0, 9.0), Vec3::X).ok_or("no plane")?;
    let step = Sweep {
        place,
        borders: &[polygon(&[[-1.0, -2.8], [4.0, -0.8], [4.0, 0.8], [-1.0, 2.8]])],
        path: &[screw(12.0, 9.0, 3.0)],
        keeps_direction: false,
        twist: 0.0,
        scale: 1.0,
        solid: true,
    };
    let one = sweep_by(&mut page.shapes, &step, &Ways { stand: Stand::Upright(Vec3::Z), ..plain })?;
    page.add("sweep", "along a helix (needs the helix)", at(-0.6, -1.5, 0.8), &[&one])?;

    // The rod is the guide; left the outline only turns, in the middle it is stretched, right it grows evenly
    let fin = [rectangle([0.0, 6.0], [-1.0, 1.0])];
    let mut all = Vec::new();
    for (i, fit) in [Fit::Turn, Fit::Stretch, Fit::Scale].into_iter().enumerate() {
        let by = at(26.0 * i as f64, 0.0, 0.0);
        let guide =
            [curve([at(6.0, 0.0, 0.0), at(7.0, 5.0, 10.0), at(16.0, 6.0, 20.0), at(12.0, 0.0, 30.0)].map(|p| p + by))];
        let path = [line(by, by + Vec3::Z * 30.0)];
        let ways = Ways { stand: Stand::Guide { curve: &guide, fit, even: false }, ..plain };
        all.push(page.sweep_from(beside(by), &fin, &path, [0.0, 1.0], &ways)?);
        all.push(page.rod(&guide)?);
    }
    page.add(
        "sweep",
        "guided by a second curve, stretching or not",
        at(-0.3, -1.6, 0.5),
        &all.iter().collect::<Vec<_>>(),
    )?;

    // A fin that stands on a cylinder everywhere
    let wire = screw(10.0, 40.0, 0.8);
    let place = Frame::new(at(10.0, 0.0, 0.0), at(0.0, TAU * 10.0, 40.0), Vec3::X).ok_or("no plane")?;
    let step = Sweep {
        place,
        borders: &[rectangle([0.0, 5.0], [-0.8, 0.8])],
        path: &[wire],
        keeps_direction: false,
        twist: 0.0,
        scale: 1.0,
        solid: true,
    };
    let wall = Surface::Cylinder { frame: Frame::WORLD, radius: 10.0 };
    let one = sweep_by(&mut page.shapes, &step, &Ways { stand: Stand::Face(&wall), ..plain })?;
    let end = |z: f64| End { centre: at(0.0, 0.0, z), radius: 10.0 };
    let two = cone(&mut page.shapes, end(-2.0), end(36.0))?;
    page.add("sweep", "guided by a face (keeps its angle to it)", at(0.9, -1.4, 0.6), &[&one, &two])?;

    // The last leg passes the first one with a gap of a millimetre; half a millimetre lower it would be refused
    let near = |z: f64| [Vec3::ZERO, at(30.0, 0.0, 0.0), at(30.0, 20.0, z), at(12.0, 20.0, z), at(12.0, -14.0, z)];
    let place = Frame::new(Vec3::ZERO, Vec3::X, Vec3::Y).ok_or("no plane")?;
    let one = page.sweep_from(place, &small, &lines(&near(5.0)), [0.0, 1.0], &plain)?;
    if page.sweep_from(place, &small, &lines(&near(3.0)), [0.0, 1.0], &plain).is_ok() {
        return Err("a path that crosses itself was not noticed".into());
    }
    page.add("sweep", "path that touches or crosses itself: say so", at(-0.7, -1.2, 1.0), &[&one])?;

    // A block and the room that it passes through, once straight and once along an arc
    let block = cuboid(&mut page.shapes, &Frame::WORLD, at(8.0, 12.0, 6.0))?;
    let path =
        [line(Vec3::ZERO, at(24.0, 0.0, 0.0)), arc(at(24.0, 26.0, 0.0), Vec3::Z, at(24.0, 0.0, 0.0), FRAC_PI_2)?];
    let one = sweep_solid(&mut page.shapes, &SweepSolid { body: &block, path: &path, keeps_direction: false })?;
    let away = beside(at(0.0, -30.0, 0.0));
    let before = cuboid(&mut page.shapes, &away, at(8.0, 12.0, 6.0))?;
    page.add("sweep_solid", "the room that a moving tool passes through", at(-0.5, -1.2, 1.2), &[&one, &before])?;

    let path = [Vec3::ZERO, at(0.0, 0.0, 14.0), at(24.0, 0.0, 14.0)];
    let one = page.sweep(&small, &lines(&path), [0.0, 1.0], &Ways { ahead: 0.6, ..plain })?;
    let rest = page.rod(&lines(&path))?;
    page.add("sweep", "only a part of the path", front, &[&one, &rest])?;

    let mut all = Vec::new();
    for (i, section) in [PipeSection::Round, PipeSection::Square, PipeSection::Triangle].into_iter().enumerate() {
        let by = at(0.0, 16.0 * i as f64, 0.0);
        let first = line(by, by + at(16.0, 0.0, 0.0));
        let second = arc(by + at(16.0, 0.0, 12.0), -Vec3::Y, by + at(16.0, 0.0, 0.0), FRAC_PI_2)?;
        let third = line(second.end_point(), second.end_point() + at(-14.0, 0.0, 0.0));
        let corners = if i == 0 { PathCorners::Rounded } else { PathCorners::Cut };
        let step = Pipe { path: &[first, second, third], section, size: 7.0, wall: Some(1.0), corners, part: 1.0 };
        all.push(pipe(&mut page.shapes, &step)?);
    }
    let name = "round, square and triangular section, hollow or full, along edges and curves with corners";
    page.add("pipe", name, at(-1.5, -1.0, 0.9), &all.iter().collect::<Vec<_>>())?;

    let line_of = |a: Vec3, b: Vec3| border(vec![line(a, b)]);
    let round = arc(Vec3::ZERO, Vec3::Z, at(0.0, -5.0, 0.0), PI)?;
    let path = [line(Vec3::ZERO, up), arc(at(14.0, 0.0, 20.0), Vec3::Y, up, FRAC_PI_2)?];
    let step = Sweep {
        place: Frame::WORLD,
        borders: &[border(vec![round]), line_of(at(-3.0, -5.0, 0.0), at(-3.0, 5.0, 0.0))],
        path: &path,
        keeps_direction: false,
        twist: 0.0,
        scale: 1.0,
        solid: false,
    };
    let one = sweep_by(&mut page.shapes, &step, &plain)?;
    page.add("sweep", "open outline, gives a surface", at(-0.8, -1.2, 0.9), &[&one])?;

    let outline = {
        let turn = arc(at(40.0, 15.0, 0.0), Vec3::Z, at(40.0, 0.0, 0.0), PI)?;
        let corners = [at(40.0, 30.0, 0.0), at(18.0, 30.0, 0.0), at(18.0, 16.0, 0.0), at(0.0, 16.0, 0.0), Vec3::ZERO];
        border([vec![line(Vec3::ZERO, at(40.0, 0.0, 0.0)), turn], lines(&corners)].concat())
    };
    let section = [polygon(&[[0.0, 0.0], [5.0, 0.0], [5.0, 1.5], [2.5, 3.0], [1.5, 6.0], [0.0, 6.0]])];
    let step = Evolved { place: Frame::WORLD, outline: &outline, section: &section, corners: PathCorners::Cut };
    let one = evolved(&mut page.shapes, &step)?;
    page.add(
        "evolved",
        "frame of one cross-section around any flat outline, corners closed",
        at(-0.8, -1.2, 1.4),
        &[&one],
    )?;
    Ok(())
}
