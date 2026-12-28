// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the constraints and dimensions of a sketch do: `cargo run --release -p show --example sketch_solver FOLDER`.
//! Curves are shown as low walls and points as pins; what was drawn lies behind, what the solver made of it in front.

use std::error::Error;
use std::f64::consts::TAU;

use body::{Body, Shapes};
use feature::{End, Extrude, cone, extrude};
use geom::{Curve, Frame, Segment, Spline};
use num::{Vec2, Vec3};
use show::Show;
use sketch::solver::{Constraint, CurveId, Entity, PointId, Shape, Size, Sketch};

type Done<T> = Result<T, Box<dyn Error>>;

/// How high the walls stand, in millimetres.
const HIGH: f64 = 1.2;

/// One sketch on the way into a picture.
struct Page {
    shapes: Shapes,
    bodies: Vec<Body>,
}

fn flat(at: Vec2) -> Vec3 {
    Vec3::new(at.x, at.y, 0.0)
}

/// The curve between two points of a round one, counter-clockwise, or the whole of it.
fn round(curve: Curve, frame: Frame, radii: Vec2, ends: Option<[Vec2; 2]>) -> Segment {
    let Some(ends) = ends else { return Segment { curve, start: 0.0, end: TAU } };
    let [start, end] = ends.map(|end| {
        let out = flat(end) - frame.origin;
        (out.dot(frame.y) / radii.y).atan2(out.dot(frame.x) / radii.x)
    });
    Segment { curve, start, end: start + (end - start).rem_euclid(TAU) }
}

/// A curve of a sketch as a piece of an exact curve.
fn segment(sketch: &Sketch, curve: CurveId) -> Done<Segment> {
    let at = |point: PointId| sketch.points[point].at;
    let around = |centre: PointId| Frame { origin: flat(at(centre)), ..Frame::WORLD };
    let whole = |spline: Spline| {
        let (start, end) = spline.domain();
        Segment { curve: Curve::Spline(spline.into()), start, end }
    };
    Ok(match &sketch.curves[curve].shape {
        Shape::Line { start, end } => {
            let way = flat(at(*end) - at(*start));
            let direction = way.unit().ok_or("a line without length")?;
            Segment { curve: Curve::Line { origin: flat(at(*start)), direction }, start: 0.0, end: way.length() }
        }
        Shape::Circle { centre, radius } => {
            let frame = around(*centre);
            round(Curve::Circle { frame, radius: *radius }, frame, Vec2::new(*radius, *radius), None)
        }
        Shape::Arc { centre, start, end } => {
            let (frame, radius) = (around(*centre), (at(*start) - at(*centre)).length());
            round(Curve::Circle { frame, radius }, frame, Vec2::new(radius, radius), Some([at(*start), at(*end)]))
        }
        Shape::Ellipse { centre, direction, first, second, ends } => {
            // The larger radius comes first in an exact ellipse.
            let turned = if first < second { TAU / 4.0 } else { 0.0 };
            let (first, second) = (first.max(*second), first.min(*second));
            let (sin, cos) = (direction + turned).sin_cos();
            let mut frame = around(*centre);
            (frame.x, frame.y) = (Vec3::new(cos, sin, 0.0), Vec3::new(-sin, cos, 0.0));
            let oval = Curve::Ellipse { frame, major: first, minor: second };
            round(oval, frame, Vec2::new(first, second), ends.map(|(start, end)| [at(start), at(end)]))
        }
        Shape::Fitted { points, closed, start, end } => {
            let points: Vec<Vec3> = points.iter().map(|&point| flat(at(point))).collect();
            let ends = [start, end].map(|end| end.map(|angle| Vec3::new(angle.cos(), angle.sin(), 0.0)));
            whole(Spline::fitted(&points, *closed, ends)?)
        }
        Shape::Control { points, degree, closed: false } => {
            let points: Vec<Vec3> = points.iter().map(|&point| flat(at(point))).collect();
            let spans = points.len() - degree;
            let knots = (0..points.len() + degree + 1).map(|i| i.saturating_sub(*degree).min(spans) as f64);
            whole(Spline { degree: *degree, knots: knots.collect(), points, weights: Vec::new() })
        }
        _ => return Err("no picture of this curve".into()),
    })
}

impl Page {
    fn new() -> Page {
        Page { shapes: Shapes::default(), bodies: Vec::new() }
    }

    /// Some curves of a sketch, moved to a place, each as a body.
    fn curves(&mut self, sketch: &Sketch, curves: &[CurveId], by: Vec2) -> Done<()> {
        for &curve in curves {
            let border = vec![(0, segment(sketch, curve)?)];
            let place = Frame { origin: flat(by), ..Frame::WORLD };
            let wall = Extrude { place, borders: &[border], start: 0.0, end: HIGH, taper: [0.0; 2], solid: false };
            self.bodies.push(extrude(&mut self.shapes, &wall)?);
        }
        Ok(())
    }

    /// Points as pins.
    fn pins(&mut self, sketch: &Sketch, points: &[PointId], by: Vec2) -> Done<()> {
        for &point in points {
            let foot = flat(sketch.points[point].at + by);
            let end = |z: f64| End { centre: foot + Vec3::Z * z, radius: 0.5 };
            self.bodies.push(cone(&mut self.shapes, end(0.0), end(2.0 * HIGH))?);
        }
        Ok(())
    }

    fn show(self, show: &mut Show, operation: &str, variant: &str) -> Done<()> {
        let bodies: Vec<&Body> = self.bodies.iter().collect();
        Ok(show.add(operation, variant, &self.shapes, &bodies)?)
    }
}

/// Five points that pull a spline.
fn wave(sketch: &mut Sketch) -> CurveId {
    let points = [(0.0, 0.0), (8.0, 14.0), (17.0, -9.0), (27.0, 14.0), (36.0, 1.0)].map(|(x, y)| sketch.point(x, y));
    sketch.curve(Shape::Control { points: points.to_vec(), degree: 3, closed: false })
}

/// Pins beside a held spline come onto it, the last ones onto its end.
fn a_point_on_a_spline(show: &mut Show) -> Done<()> {
    let mut sketch = Sketch::default();
    let curve = wave(&mut sketch);
    sketch.curves[curve].fixed = true;
    let places = [(5.0, 9.0), (12.0, 6.0), (17.0, -2.0), (22.0, 7.0), (31.0, 9.0), (41.0, 3.0)];
    let pins = places.map(|(x, y)| sketch.point(x, y));
    for pin in pins {
        sketch.constrain(Constraint::Coincident(pin, Entity::Curve(curve)));
    }
    let before = sketch.clone();
    sketch.solve()?;
    let mut page = Page::new();
    let back = Vec2::new(0.0, 22.0);
    page.curves(&before, &[curve], back)?;
    page.pins(&before, &pins, back)?;
    page.curves(&sketch, &[curve], Vec2::new(0.0, 0.0))?;
    page.pins(&sketch, &pins, Vec2::new(0.0, 0.0))?;
    page.show(show, "constraints", "a point on a spline")
}

/// A circle that touches an ellipse, a spline and a line at once, and one that rolls into the bend of the spline.
fn a_circle_between(show: &mut Show) -> Done<()> {
    let mut sketch = Sketch::default();
    let spline = wave(&mut sketch);
    let centre = sketch.point(17.0, 20.0);
    let oval = sketch.curve(Shape::Ellipse { centre, direction: 0.2, first: 13.0, second: 5.0, ends: None });
    let places = [(3.0, 10.0), (17.0, 9.0), (31.5, 13.0)];
    let circles = places.map(|(x, y)| {
        let centre = sketch.point(x, y);
        sketch.circle(centre, 3.0)
    });
    for curve in [spline, oval] {
        sketch.curves[curve].fixed = true;
        for circle in circles {
            sketch.constrain(Constraint::Tangent(circle, curve));
        }
    }
    sketch.dimension(Size::Radius(circles[0]), 4.4);
    let before = sketch.clone();
    sketch.solve()?;
    let all = [spline, oval, circles[0], circles[1], circles[2]];
    let mut page = Page::new();
    page.curves(&before, &all, Vec2::new(0.0, 34.0))?;
    page.curves(&sketch, &all, Vec2::new(0.0, 0.0))?;
    page.show(show, "constraints", "a circle tangent to an ellipse or a spline between its ends")
}

/// An arc goes on from a spline: first with a corner, then with the same direction and bend. The pin is the centre of
/// the arc.
fn a_smooth_arc(show: &mut Show) -> Done<()> {
    let mut sketch = Sketch::default();
    let points = [(0.0, 0.0), (10.0, 14.0), (24.0, 16.0), (34.0, 4.0)].map(|(x, y)| sketch.point(x, y));
    let spline = sketch.curve(Shape::Control { points: points.to_vec(), degree: 3, closed: false });
    sketch.curves[spline].fixed = true;
    let (centre, end) = (sketch.point(24.0, -6.0), sketch.point(30.0, -18.0));
    let arc = sketch.arc(centre, end, points[3]);
    sketch.constrain(Constraint::Smooth(spline, arc));
    let before = sketch.clone();
    sketch.solve()?;
    let mut page = Page::new();
    page.curves(&before, &[spline, arc], Vec2::new(0.0, 0.0))?;
    page.pins(&before, &[centre], Vec2::new(0.0, 0.0))?;
    page.curves(&sketch, &[spline, arc], Vec2::new(48.0, 0.0))?;
    page.pins(&sketch, &[centre], Vec2::new(48.0, 0.0))?;
    page.show(show, "constraints", "smooth: a spline and an arc with equal curvature")
}

/// A spline, an ellipse and a circle with their mirrored copies, which were drawn beside their places.
fn mirrored(show: &mut Show) -> Done<()> {
    let mut sketch = Sketch::default();
    let axis = [(20.0, -4.0), (24.0, 34.0)].map(|(x, y)| sketch.fixed_point(x, y));
    let axis = sketch.line(axis[0], axis[1]);
    let mut copies = Vec::new();
    for off in [0.0, 1.5] {
        // The copies begin as if the axis were upright.
        let mut point = |x: f64, y: f64| sketch.point(if off > 0.0 { 44.0 - x + off } else { x }, y - off);
        let pulls = [(0.0, 0.0), (4.0, 12.0), (18.0, 2.0), (16.0, 14.0)].map(|(x, y)| point(x, y));
        let (middle, round) = (point(6.0, 24.0), point(15.0, 24.0));
        let direction = if off > 0.0 { -0.5 } else { 0.5 };
        copies.push([
            sketch.curve(Shape::Control { points: pulls.to_vec(), degree: 3, closed: false }),
            sketch.curve(Shape::Ellipse { centre: middle, direction, first: 6.0 + off, second: 3.0, ends: None }),
            sketch.circle(round, 2.0 + off),
        ]);
    }
    for i in 0..3 {
        sketch.curves[copies[0][i]].fixed = true;
        let [one, two] = [copies[0][i], copies[1][i]].map(Entity::Curve);
        sketch.constrain(Constraint::Symmetric(one, two, axis));
    }
    let before = sketch.clone();
    sketch.solve()?;
    let all = [&[axis][..], &copies[0], &copies[1]].concat();
    let mut page = Page::new();
    page.curves(&before, &all, Vec2::new(0.0, 0.0))?;
    page.curves(&sketch, &all, Vec2::new(56.0, 0.0))?;
    page.show(show, "constraints", "symmetric: splines, ellipses and circles")
}

/// Pins that keep one distance from a spline, on both sides.
fn at_one_distance(show: &mut Show) -> Done<()> {
    let mut sketch = Sketch::default();
    let spline = wave(&mut sketch);
    sketch.curves[spline].fixed = true;
    let mut pins = Vec::new();
    for i in 0..9 {
        let x = 1.0 + 4.2 * f64::from(i);
        pins.push(sketch.point(x, 10.0));
        pins.push(sketch.point(x, -4.0));
    }
    let aside = sketch.constrain(Constraint::Aside { curve: spline, points: pins.clone() });
    sketch.dimension(Size::OffsetOf(aside), 3.0);
    let before = sketch.clone();
    sketch.solve()?;
    let mut page = Page::new();
    let back = Vec2::new(0.0, 22.0);
    page.curves(&before, &[spline], back)?;
    page.pins(&before, &pins, back)?;
    page.curves(&sketch, &[spline], Vec2::new(0.0, 0.0))?;
    page.pins(&sketch, &pins, Vec2::new(0.0, 0.0))?;
    page.show(show, "constraints", "points at one distance from a curve")
}

/// A plate with a grid and a ring of holes that the solver has placed, one of each left out.
fn copies(show: &mut Show) -> Done<()> {
    let mut sketch = Sketch::default();
    let mut hole = |x: f64, y: f64, r: f64| {
        let centre = sketch.point(x, y);
        Some(Entity::Curve(sketch.circle(centre, r)))
    };
    // Only the first hole of each pattern is where it belongs.
    let mut grid: Vec<Option<Entity>> =
        (0..12).map(|i| hole(8.0 + 9.0 * f64::from(i % 4), 8.0 + 10.0 * f64::from(i / 4), 2.5)).collect();
    grid[6] = None;
    let mut ring: Vec<Option<Entity>> = (0..8)
        .map(|i| {
            let (sin, cos) = (0.7 * f64::from(i)).sin_cos();
            hole(80.0 + 18.0 * cos, 25.0 + 18.0 * sin, 3.0)
        })
        .collect();
    ring[3] = None;
    for first in [grid[0], ring[0]].into_iter().flatten() {
        let Entity::Curve(first) = first else { continue };
        sketch.curves[first].fixed = true;
    }
    let corner = sketch.fixed_point(8.0, 8.0);
    let (right, up) = (sketch.fixed_point(20.0, 8.0), sketch.fixed_point(8.0, 20.0));
    let (right, up) = (sketch.line(corner, right), sketch.line(corner, up));
    let rows = grid.chunks(4).map(<[_]>::to_vec).collect();
    let columns = (0..4).map(|i| grid.iter().skip(i).step_by(4).copied().collect()).collect();
    for (along, sets, step) in [(right, rows, 12.0), (up, columns, 17.0)] {
        let row = sketch.constrain(Constraint::Row { along: Some(along), sets });
        sketch.dimension(Size::StepOf(row), step);
    }
    let centre = sketch.fixed_point(80.0, 25.0);
    let turned = sketch.constrain(Constraint::Ring { centre, sets: vec![ring.clone()] });
    sketch.dimension(Size::StepOf(turned), TAU / 8.0);
    sketch.solve()?;
    let mut shapes = Shapes::default();
    let size = Vec3::new(108.0, 50.0, 4.0);
    let place = Frame { origin: Vec3::new(54.0, 25.0, 0.0), ..Frame::WORLD };
    let plate = feature::cuboid(&mut shapes, &place, size)?;
    let mut pins = Vec::new();
    for hole in grid.iter().chain(&ring).flatten() {
        let Entity::Curve(hole) = *hole else { continue };
        let Shape::Circle { centre, radius } = sketch.curves[hole].shape else { continue };
        let at = flat(sketch.points[centre].at);
        let end = |z: f64| End { centre: at + Vec3::Z * z, radius };
        pins.push(cone(&mut shapes, end(-5.0), end(5.0))?);
    }
    let plate = body::cut(&shapes, &plate, &pins.iter().collect::<Vec<_>>())?;
    Ok(show.add("constraints", "rows, grids and rings of copies", &shapes, &[&plate])?)
}

/// Three ellipses that a dimension gives the same length, with other half axes.
fn one_length(show: &mut Show) -> Done<()> {
    let mut page = Page::new();
    for (i, second) in [12.0, 8.0, 3.0].into_iter().enumerate() {
        let mut sketch = Sketch::default();
        let centre = sketch.fixed_point(0.0, 0.0);
        let oval = sketch.curve(Shape::Ellipse { centre, direction: 0.0, first: 13.0, second, ends: None });
        sketch.constrain(Constraint::Horizontal(oval));
        sketch.dimension(Size::SecondRadius(oval), second);
        sketch.dimension(Size::Length(oval), 80.0);
        sketch.solve()?;
        page.curves(&sketch, &[oval], Vec2::new(0.0, -[0.0, 24.0, 39.0][i]))?;
    }
    page.show(show, "dimensions", "length of an ellipse, a spline or an arc")
}

fn main() -> Done<()> {
    let mut show = Show::new()?;
    show.from(Vec3::new(0.15, -1.0, 1.9));
    a_point_on_a_spline(&mut show)?;
    a_circle_between(&mut show)?;
    a_smooth_arc(&mut show)?;
    mirrored(&mut show)?;
    at_one_distance(&mut show)?;
    copies(&mut show)?;
    one_length(&mut show)
}
