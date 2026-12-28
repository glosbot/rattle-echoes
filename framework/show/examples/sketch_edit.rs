// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Ready shapes of a sketch and changes of its curves: `cargo run --release -p show --example sketch_edit FOLDER`.
//!
//! Closed shapes stand there as plates, single curves as thin walls. What was there before stands on the left or is
//! low, what came out of it stands on the right or is high.

use body::{Body, Shapes};
use feature::{Extrude, extrude};
use geom::Frame;
use num::{Matrix, Result, Vec3};
use show::Show;
use sketch::edit::{self, Bevel, Row};
use sketch::shapes::touch::{Demand, LineDemand, Round, Tangent, centres, circles, lines};
use sketch::shapes::{self, Size};
use sketch::solver::Entity;
use sketch::{Border, CurveKind, Drawing, areas, round_corner};
use std::error::Error;
use std::f64::consts::PI;

fn p(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

/// One picture: bodies that are gathered before they are drawn.
#[derive(Default)]
struct Scene {
    shapes: Shapes,
    bodies: Vec<Body>,
}

impl Scene {
    fn raise(&mut self, borders: &[Border], [low, high]: [f64; 2], solid: bool) -> Result<()> {
        let step = Extrude { place: Frame::WORLD, borders, start: low, end: high, taper: [0.0; 2], solid };
        let body = extrude(&mut self.shapes, &step)?;
        self.bodies.push(body);
        Ok(())
    }

    /// The areas of a drawing as plates.
    fn plates(mut self, drawing: &Drawing, height: f64) -> Result<Scene> {
        for area in areas(drawing)? {
            self.raise(&area.borders, [0.0, height], true)?;
        }
        Ok(self)
    }

    /// Curves as walls.
    fn walls(mut self, drawing: &Drawing, curves: impl IntoIterator<Item = u32>, height: f64) -> Result<Scene> {
        for curve in curves {
            let segment = drawing.segment(curve)?;
            self.raise(&[vec![(curve, segment)]], [0.0, height], false)?;
        }
        Ok(self)
    }

    /// Whole circles as walls.
    fn rounds(self, found: &[Round], height: f64) -> Result<Scene> {
        let mut drawing = Drawing::default();
        for round in found {
            shapes::circle(&mut drawing, round.centre, round.radius)?;
        }
        let all = 0..drawing.curves.len() as u32;
        self.walls(&drawing, all, height)
    }

    fn show(self, show: &mut Show, operation: &str, variant: &str) -> std::result::Result<(), Box<dyn Error>> {
        let bodies: Vec<&Body> = self.bodies.iter().collect();
        show.from(Vec3::new(-0.35, -1.0, 1.7)).add(operation, variant, &self.shapes, &bodies)?;
        Ok(())
    }
}

fn scene() -> Scene {
    Scene::default()
}

/// All curves of a drawing.
fn all(drawing: &Drawing) -> std::ops::Range<u32> {
    0..drawing.curves.len() as u32
}

fn everything(drawing: &Drawing) -> Vec<Entity> {
    (0..drawing.curves.len()).map(Entity::Curve).collect()
}

/// The same drawing, further to the right.
fn beside(drawing: &Drawing, x: f64) -> Result<Drawing> {
    let mut moved = drawing.clone();
    moved.shift(&everything(drawing), &num::Matrix { origin: p(x, 0.0), ..num::Matrix::IDENTITY })?;
    Ok(moved)
}

/// A smooth curve through some places.
fn wave(drawing: &mut Drawing, places: &[Vec3]) -> u32 {
    let points = places.iter().map(|&place| drawing.point(place)).collect();
    let kind = CurveKind::Fitted { points, closed: false, directions: [None; 2] };
    drawing.curves.push(sketch::Curve { kind, construction: false, reference: false });
    drawing.curves.len() as u32 - 1
}

/// The pieces of tangent lines between the places where they touch, a little longer at both ends.
fn strokes(found: &[Tangent]) -> Result<Drawing> {
    let mut drawing = Drawing::default();
    for line in found {
        let ends = [line.touches[0].point, line.touches.last().unwrap_or(&line.touches[0]).point];
        let more = line.direction * 6.0;
        let far = if (ends[1] - ends[0]).length() < 1e-6 { more * 2.0 } else { more };
        shapes::line(&mut drawing, ends[0] - far, ends[1] + far)?;
    }
    Ok(drawing)
}

fn main() -> std::result::Result<(), Box<dyn Error>> {
    let mut show = Show::new()?;
    ready(&mut show)?;
    round_shapes(&mut show)?;
    touching(&mut show)?;
    centre_curves(&mut show)?;
    corners(&mut show)?;
    trimmed(&mut show)?;
    copies(&mut show)
}

type Done = std::result::Result<(), Box<dyn Error>>;

fn ready(show: &mut Show) -> Done {
    // The line from its middle, between two short walls that mark the middle and the given end.
    let mut d = Drawing::default();
    shapes::line_by_middle(&mut d, p(0.0, 0.0), p(30.0, 12.0))?;
    let mut marks = Drawing::default();
    shapes::circle(&mut marks, p(0.0, 0.0), 1.5)?;
    shapes::circle(&mut marks, p(30.0, 12.0), 1.5)?;
    scene().walls(&d, all(&d), 6.0)?.plates(&marks, 2.0)?.show(show, "line", "by its middle and one end")?;

    let mut d = Drawing::default();
    shapes::rectangle_turned(&mut d, p(0.0, 0.0), p(40.0, 15.0), p(5.0, 25.0))?;
    scene().plates(&d, 4.0)?.show(show, "rectangle", "by three corners, turned")?;

    let mut d = Drawing::default();
    shapes::rectangle_about(&mut d, p(0.0, 0.0), p(25.0, 15.0))?;
    shapes::circle(&mut d, p(0.0, 0.0), 2.0)?;
    scene().plates(&d, 4.0)?.show(show, "rectangle", "by its middle")?;

    // Seven corners inside the circle, and a hexagon around it.
    let mut d = Drawing::default();
    shapes::circle(&mut d, p(0.0, 0.0), 15.0)?;
    shapes::polygon(&mut d, p(0.0, 0.0), 7, Size::Inside(15.0), 0.3)?;
    shapes::circle(&mut d, p(40.0, 0.0), 15.0)?;
    shapes::polygon(&mut d, p(40.0, 0.0), 6, Size::Around(15.0), 0.0)?;
    scene().plates(&d, 4.0)?.show(show, "polygon", "around or inside a circle, any number of sides")?;

    let mut d = Drawing::default();
    shapes::polygon_on_side(&mut d, p(0.0, 0.0), p(14.0, 4.0), 8)?;
    let mut pins = Drawing::default();
    shapes::circle(&mut pins, p(0.0, 0.0), 1.0)?;
    shapes::circle(&mut pins, p(14.0, 4.0), 1.0)?;
    scene().plates(&d, 4.0)?.plates(&pins, 7.0)?.show(show, "polygon", "by one side")?;

    // All three with a width of 10, from the same two places: centres, middle and end, farthest ends.
    let mut d = Drawing::default();
    let (from, to) = (p(0.0, 0.0), p(30.0, 0.0));
    shapes::slot(&mut d, from, to, 10.0)?;
    let up = p(0.0, 18.0);
    shapes::slot_about(&mut d, from + up, to + up, 10.0)?;
    shapes::slot_overall(&mut d, from + up * 2.0, to + up * 2.0, 10.0)?;
    let marks = [0.0, 1.0, 2.0].iter().flat_map(|&row| [from + up * row, to + up * row]).collect::<Vec<_>>();
    let mut pins = Drawing::default();
    for mark in marks {
        shapes::circle(&mut pins, mark, 1.0)?;
    }
    let picture = scene().plates(&d, 4.0)?.plates(&pins, 7.0)?;
    picture.show(show, "slot", "straight: by the centres, by the middle, by the whole length")?;

    let mut d = Drawing::default();
    shapes::slot_along(&mut d, p(-20.0, 0.0), p(0.0, 12.0), p(20.0, 0.0), 8.0)?;
    shapes::slot_bent(&mut d, p(45.0, 0.0), p(62.0, 0.0), 1.4 * PI, 8.0)?;
    scene().plates(&d, 4.0)?.show(show, "slot", "bent along an arc: by three points, by the centre")?;
    Ok(())
}

fn round_shapes(show: &mut Show) -> Done {
    let (mut d, mut pins) = (Drawing::default(), Drawing::default());
    let places = [p(0.0, 0.0), p(24.0, 10.0), p(45.0, 0.0), p(60.0, 20.0), p(70.0, -5.0)];
    shapes::circle_across(&mut d, places[0], places[1])?;
    shapes::circle_through(&mut d, [places[2], places[3], places[4]])?;
    for place in places {
        shapes::circle(&mut pins, place, 1.0)?;
    }
    let picture = scene().plates(&d, 4.0)?.plates(&pins, 7.0)?;
    picture.show(show, "circle", "through two points, through three points")?;

    let mut d = Drawing::default();
    let arc = shapes::arc_by_centre(&mut d, p(0.0, 0.0), p(20.0, 0.0), p(-30.0, 25.0))?;
    let ends = edit::ends_of_curve(&d, arc)?.ok_or("an arc has ends")?;
    let ends = ends.map(|end| d.points[end as usize]);
    shapes::line(&mut d, p(0.0, 0.0), ends[0])?;
    shapes::line(&mut d, ends[1], p(0.0, 0.0))?;
    scene().plates(&d, 3.0)?.walls(&d, [arc], 8.0)?.show(show, "arc", "by centre, start and end")?;

    let mut d = Drawing::default();
    let bend = wave(&mut d, &[p(0.0, 0.0), p(12.0, 8.0), p(25.0, 5.0)]);
    let first = shapes::arc_onwards(&mut d, bend, p(25.0, 5.0), p(40.0, 12.0))?;
    let second = shapes::arc_onwards(&mut d, first, p(40.0, 12.0), p(50.0, 0.0))?;
    let picture = scene().walls(&d, [bend], 3.0)?.walls(&d, [first, second], 8.0)?;
    picture.show(show, "arc", "going on from a curve without a corner")?;

    let mut d = Drawing::default();
    let (major, middle) = (p(24.0, 6.0), p(0.0, 0.0));
    let one = shapes::ellipse_swept(&mut d, middle, major, 12.0, 0.2, 2.0)?;
    let other = shapes::ellipse_between(&mut d, middle, major, 12.0, [p(-20.0, -10.0), p(10.0, -20.0)])?;
    let mut whole = Drawing::default();
    shapes::ellipse(&mut whole, middle, major * 0.8, 9.6)?;
    let picture = scene().plates(&whole, 2.0)?.walls(&d, [one, other], 8.0)?;
    picture.show(show, "ellipse", "a piece by angles, a piece by its ends")?;

    // From almost flat to almost the corner.
    let mut d = Drawing::default();
    for rho in [0.15, 0.35, 0.5, 0.7, 0.9] {
        shapes::conic(&mut d, p(0.0, 0.0), p(40.0, 0.0), p(14.0, 34.0), rho)?;
    }
    let mut frame = Drawing::default();
    shapes::outline(&mut frame, &[p(0.0, 0.0), p(14.0, 34.0), p(40.0, 0.0)], false)?;
    let picture = scene().walls(&frame, all(&frame), 2.0)?.walls(&d, all(&d), 6.0)?;
    picture.show(show, "conic", "by two ends, their tangents and a fullness (rho)")?;
    Ok(())
}

fn touching(show: &mut Show) -> Done {
    let mut given = Drawing::default();
    shapes::circle(&mut given, p(0.0, 0.0), 14.0)?;
    shapes::line(&mut given, p(-40.0, -20.0), p(45.0, -12.0))?;
    let [round, line] = [given.segment(0)?, given.segment(1)?];
    let found = circles(&[Demand::Touches(&round), Demand::Touches(&line), Demand::Radius(8.0)])?;
    let picture = scene().walls(&given, all(&given), 2.0)?.rounds(&found, 6.0)?;
    picture.show(show, "circle", "touching two curves with a given radius")?;

    // A line, a circle and a spline.
    let mut given = Drawing::default();
    shapes::line(&mut given, p(-35.0, -14.0), p(35.0, -14.0))?;
    shapes::circle(&mut given, p(-18.0, 10.0), 9.0)?;
    wave(&mut given, &[p(8.0, 28.0), p(14.0, 12.0), p(28.0, 4.0), p(36.0, -8.0)]);
    let [a, b, c] = [given.segment(0)?, given.segment(1)?, given.segment(2)?];
    let found = circles(&[Demand::Touches(&a), Demand::Touches(&b), Demand::Touches(&c)])?;
    let near: Vec<Round> = found.into_iter().filter(|r| r.touches.iter().all(|touch| touch.on_piece)).collect();
    let picture = scene().walls(&given, all(&given), 2.0)?.rounds(&near, 6.0)?;
    picture.show(show, "circle", "touching three curves (lines, circles, splines)")?;

    // Four lines at two circles, four at two ellipses.
    let mut given = Drawing::default();
    shapes::circle(&mut given, p(0.0, 0.0), 10.0)?;
    shapes::circle(&mut given, p(32.0, 6.0), 6.0)?;
    shapes::ellipse(&mut given, p(75.0, 0.0), p(12.0, 5.0), 6.0)?;
    shapes::ellipse(&mut given, p(110.0, 8.0), p(-4.0, 9.0), 5.0)?;
    let s = (0..4).map(|n| given.segment(n)).collect::<Result<Vec<_>>>()?;
    let mut found = lines(&[LineDemand::Touches(&s[0]), LineDemand::Touches(&s[1])])?;
    found.extend(lines(&[LineDemand::Touches(&s[2]), LineDemand::Touches(&s[3])])?);
    let lines_ = strokes(&found)?;
    let picture = scene().plates(&given, 3.0)?.walls(&lines_, all(&lines_), 6.0)?;
    picture.show(show, "tangent_figures", "lines touching two curves")?;

    // All eight circles at three others.
    let mut given = Drawing::default();
    shapes::circle(&mut given, p(0.0, 0.0), 7.0)?;
    shapes::circle(&mut given, p(26.0, 0.0), 5.0)?;
    shapes::circle(&mut given, p(10.0, 22.0), 6.0)?;
    let s = (0..3).map(|n| given.segment(n)).collect::<Result<Vec<_>>>()?;
    let found = circles(&[Demand::Touches(&s[0]), Demand::Touches(&s[1]), Demand::Touches(&s[2])])?;
    let picture = scene().plates(&given, 6.0)?.rounds(&found, 3.0)?;
    let all_answers = "circles touching two or three curves, with a radius or a centre on a curve; all answers";
    picture.show(show, "tangent_figures", all_answers)?;
    Ok(())
}

/// Where the centres of all circles lie that touch two circles: walls that begin on the discs and four circles on them.
fn centre_curves(show: &mut Show) -> Done {
    let mut d = Drawing::default();
    shapes::circle(&mut d, p(0.0, 0.0), 9.0)?;
    shapes::circle(&mut d, p(30.0, 6.0), 6.0)?;
    let pieces = [d.segment(0)?, d.segment(1)?];
    let [one, two] = [0, 1].map(|i| Demand::Touches(&pieces[i]));
    let found = centres(&one, &two, 30.0)?;
    let mut picture = scene().plates(&d, 2.0)?;
    for (number, curve) in (0..).zip(&found) {
        picture.raise(&[vec![(number, curve.clone())]], [0.0, 5.0], false)?;
        // Of the circles with their centre on this curve the two with a radius of 12.
        if number == 0 {
            picture = picture.rounds(&circles(&[one, Demand::Radius(12.0), Demand::CentreOn(curve)])?, 1.5)?;
        }
    }
    picture.show(show, "tangent_figures", "curves on which the centres of all touching circles lie")
}

/// The left end of a plate whose right end is a corner of two curves, and the same with the corner changed.
fn corner(show: &mut Show, names: [&str; 2], before: &Drawing, change: impl Fn(&mut Drawing) -> Result<()>) -> Done {
    let mut after = before.clone();
    change(&mut after)?;
    let after = beside(&after, 60.0)?;
    scene().plates(before, 4.0)?.plates(&after, 4.0)?.show(show, names[0], names[1])
}

fn corners(show: &mut Show) -> Done {
    // A line and an arc below, two arcs above.
    let mut d = Drawing::default();
    let (a, b, c) = (p(0.0, 0.0), p(40.0, 0.0), p(20.0, 34.0));
    shapes::line(&mut d, a, b)?;
    shapes::arc(&mut d, b, p(36.0, 20.0), c)?;
    shapes::arc(&mut d, c, p(4.0, 20.0), a)?;
    corner(show, ["sketch_fillet", "line and arc, arc and arc"], &d, |d| {
        round_corner(d, (0, b), (1, b), 6.0)?;
        round_corner(d, (1, c), (2, c), 5.0)?;
        round_corner(d, (2, a), (0, a), 4.0).map(|_| ())
    })?;

    // An ellipse to the right, a spline to the left.
    let mut d = Drawing::default();
    shapes::line(&mut d, a, b)?;
    shapes::ellipse_between(&mut d, p(20.0, 0.0), p(20.0, 0.0), 30.0, [b, p(20.0, 30.0)])?;
    let top = d.segment(1)?.end_point();
    wave(&mut d, &[top, p(12.0, 18.0), p(2.0, 14.0), a]);
    corner(show, ["sketch_fillet", "beside ellipses and splines"], &d, |d| {
        round_corner(d, (0, b), (1, b), 5.0)?;
        round_corner(d, (1, top), (2, top), 4.0)?;
        round_corner(d, (2, a), (0, a), 4.0).map(|_| ())
    })?;

    let mut d = Drawing::default();
    shapes::outline(&mut d, &[a, b, p(40.0, 28.0)], false)?;
    shapes::arc(&mut d, p(40.0, 28.0), p(14.0, 24.0), a)?;
    corner(show, ["sketch_chamfer", "by one or two distances, by distance and angle"], &d, |d| {
        edit::bevel_corner(d, (0, b), (1, b), Bevel::Distances(6.0, 6.0))?;
        let next = d.segment(1)?.end_point();
        edit::bevel_corner(d, (1, next), (2, next), Bevel::Distances(5.0, 14.0))?;
        edit::bevel_corner(d, (0, a), (2, a), Bevel::Angle(10.0, PI / 6.0)).map(|_| ())
    })?;
    Ok(())
}

fn trimmed(show: &mut Show) -> Done {
    // A circle, an ellipse and a spline cross; the piece of each inside the others goes.
    let mut d = Drawing::default();
    shapes::circle(&mut d, p(0.0, 0.0), 14.0)?;
    shapes::ellipse(&mut d, p(20.0, 0.0), p(16.0, 4.0), 9.0)?;
    wave(&mut d, &[p(-18.0, 6.0), p(0.0, -4.0), p(20.0, 3.0), p(42.0, -8.0)]);
    let mut after = d.clone();
    edit::trim(&mut after, 0, p(14.0, 1.0))?;
    edit::trim(&mut after, 1, p(4.0, -2.0))?;
    edit::trim(&mut after, 2, p(-3.0, -3.5))?;
    let after = beside(&after, 70.0)?;
    let picture = scene().walls(&d, all(&d), 3.0)?.walls(&after, all(&after), 6.0)?;
    picture.show(show, "sketch_trim", "trim a piece up to its neighbours: all kinds of curves")?;

    // A line, an arc and a spline go on to the wall; the last line goes on to a place.
    let mut d = Drawing::default();
    shapes::line(&mut d, p(45.0, -12.0), p(36.0, 54.0))?;
    shapes::line(&mut d, p(0.0, 0.0), p(15.0, 2.0))?;
    shapes::arc(&mut d, p(0.0, 10.0), p(6.0, 13.0), p(12.0, 14.0))?;
    wave(&mut d, &[p(0.0, 20.0), p(9.0, 25.5), p(18.0, 28.5), p(27.0, 29.0)]);
    shapes::line(&mut d, p(0.0, -8.0), p(10.0, -8.0))?;
    let mut after = d.clone();
    for (curve, near) in [(1, p(15.0, 2.0)), (2, p(12.0, 14.0)), (3, p(27.0, 29.0))] {
        edit::extend(&mut after, curve, near)?;
    }
    edit::extend_to(&mut after, 4, p(30.0, -8.0))?;
    let after = beside(&after, 60.0)?;
    let picture = scene().walls(&d, all(&d), 4.0)?.walls(&after, all(&after), 4.0)?;
    picture.show(show, "sketch_trim", "extend to the next curve or to a point")?;

    // Every piece has another colour and height.
    let mut d = Drawing::default();
    shapes::circle(&mut d, p(0.0, 0.0), 14.0)?;
    shapes::line(&mut d, p(-24.0, -4.0), p(24.0, 5.0))?;
    shapes::line(&mut d, p(-24.0, -26.0), p(24.0, -24.0))?;
    edit::break_up(&mut d, 0)?;
    edit::break_up(&mut d, 1)?;
    edit::split(&mut d, 2, p(8.0, -24.0))?;
    let mut picture = scene();
    for curve in all(&d) {
        picture = picture.walls(&d, [curve], 3.0 + 1.5 * (curve % 4) as f64)?;
    }
    picture.show(show, "sketch_trim", "break at crossings, split at a point")?;

    // An arc in two pieces, a line and an arc: in front each piece has its own colour, behind each is one curve.
    let mut d = Drawing::default();
    shapes::arc_swept(&mut d, p(0.0, 0.0), p(14.0, 0.0), PI / 3.0)?;
    shapes::arc_swept(&mut d, p(0.0, 0.0), p(7.0, 7.0 * 3f64.sqrt()), PI * 2.0 / 3.0)?;
    shapes::line(&mut d, p(20.0, 0.0), p(38.0, 0.0))?;
    shapes::arc(&mut d, p(38.0, 0.0), p(46.0, 8.0), p(38.0, 16.0))?;
    let before = d.clone();
    edit::join(&mut d, 0, 1)?;
    edit::join(&mut d, 2, 3)?;
    let behind = Matrix { origin: p(0.0, 24.0), ..Matrix::IDENTITY };
    edit::place(&mut d, &[Entity::Curve(0), Entity::Curve(2)], &behind)?;
    scene().walls(&before, all(&before), 4.0)?.walls(&d, [0, 2], 4.0)?.show(show, "sketch_trim", "join two curves")?;
    Ok(())
}

/// A shape without any symmetry.
fn flag(at: Vec3, size: f64) -> Result<Drawing> {
    let mut d = Drawing::default();
    let corner = at + p(16.0, 0.0) * size;
    shapes::line(&mut d, at, corner)?;
    shapes::arc(&mut d, corner, at + p(20.0, 8.0) * size, at + p(14.0, 14.0) * size)?;
    shapes::line(&mut d, at + p(14.0, 14.0) * size, at)?;
    shapes::circle(&mut d, at + p(13.0, 6.0) * size, 2.0 * size)?;
    Ok(d)
}

fn copies(show: &mut Show) -> Done {
    let start = flag(p(0.0, 0.0), 1.0)?;
    let what = everything(&start);

    let mut d = start.clone();
    edit::copy(&mut d, &what, &num::Matrix { origin: p(28.0, 6.0), ..num::Matrix::IDENTITY })?;
    edit::copy(&mut d, &what, &edit::turning(p(-4.0, 0.0), 0.6 * PI))?;
    scene().plates(&d, 4.0)?.show(show, "sketch_shift", "copy")?;

    // The whole by 1.6, and only along x by 1.6.
    let mut d = start.clone();
    edit::copy(&mut d, &what, &edit::scaling(p(-40.0, 0.0), [1.6, 1.6]))?;
    edit::copy(&mut d, &what, &edit::scaling(p(-90.0, 0.0), [1.9, 1.0]))?;
    scene().plates(&d, 4.0)?.show(show, "sketch_shift", "scale")?;

    let mut d = start.clone();
    let line = shapes::line(&mut d, p(24.0, -4.0), p(30.0, 24.0))?;
    d.curves[line as usize].construction = true;
    edit::mirror(&mut d, &what, line)?;
    scene().plates(&d, 4.0)?.walls(&d, [line], 7.0)?.show(show, "sketch_shift", "mirror")?;

    // The first corner was pulled afterwards, and the copies followed.
    // Two curves end in that corner, each with a point of its own.
    let pull = |d: &mut Drawing, to: Vec3| {
        let from = d.points[0];
        d.points.iter_mut().filter(|point| **point == from).for_each(|point| *point = to);
    };
    let mut d = start.clone();
    let line = shapes::line(&mut d, p(24.0, -4.0), p(24.0, 24.0))?;
    d.curves[line as usize].construction = true;
    let linked = edit::mirror(&mut d, &what, line)?;
    pull(&mut d, p(-6.0, -4.0));
    let end = line_end(&d, line)?;
    d.points[end] = p(32.0, 24.0);
    linked.follow(&mut d)?;
    let picture = scene().plates(&d, 4.0)?.walls(&d, [line], 7.0)?;
    picture.show(show, "sketch_pattern", "mirror of curves at a line, linked")?;

    let mut d = start.clone();
    let row = |direction: Vec3, count: u32, spacing: f64| Row { direction, count, spacing, symmetric: false };
    let rows = [row(Vec3::X, 4, 27.0), row(p(0.3, 1.0), 3, 23.0)];
    let linked = edit::pattern_rows(&mut d, &what, &rows[0], Some(&rows[1]), &[[2, 1]])?;
    pull(&mut d, p(-6.0, -4.0));
    linked.follow(&mut d)?;
    scene().plates(&d, 4.0)?.show(show, "sketch_pattern", "rectangular pattern, linked")?;

    let mut d = flag(p(14.0, -4.0), 1.0)?;
    let what = everything(&d);
    let centre = d.point(p(0.0, 0.0));
    let linked = edit::pattern_around(&mut d, &what, centre, 6, 2.0 * PI, false, &[4])?;
    pull(&mut d, p(9.0, -5.0));
    linked.follow(&mut d)?;
    scene().plates(&d, 4.0)?.show(show, "sketch_pattern", "circular pattern, linked")?;
    Ok(())
}

/// The number of the point where a line ends.
fn line_end(d: &Drawing, line: u32) -> std::result::Result<usize, Box<dyn Error>> {
    let ends = edit::ends_of_curve(d, line)?.ok_or("a line has ends")?;
    Ok(ends[1] as usize)
}
