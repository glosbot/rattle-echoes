// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies and curves taken into a sketch: limits, wrong input, drawing and following, against numbers worked out by hand
//! and against the section that `body` makes in a second way.

use body::{Body, Look, Shapes, Topology, cut, section, topology};
use feature::{End, Radius, Rounding, cone, cuboid, fillet};
use geom::{Curve, Frame, Segment, Spline};
use num::{Fault, Result, Vec3};
use sketch::solver::{Constraint, Entity, Links, solve};
use sketch::{
    CurveKind, Drawing, Lines, Model, Part, Shadow, Taken, areas, cut_body, cut_curves, cut_edges, cut_faces,
    cut_plane, include, include_edges, include_faces, project, project_along, project_body, project_corners,
    project_curves, project_edges, project_faces, project_outline, project_outline_of_faces, project_point, straight,
};
use std::f64::consts::{PI, TAU};

fn p(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn line(from: Vec3, to: Vec3) -> Segment {
    let way = to - from;
    Segment { curve: Curve::Line { origin: from, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

fn circle(centre: Vec3, up: Vec3, radius: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame::around(centre, up).unwrap(), radius }, start: 0.0, end: TAU }
}

/// A body with its table and its topology.
struct Own(Shapes, Body, Topology);

impl Own {
    fn new(make: impl FnOnce(&mut Shapes) -> Result<Body>) -> Own {
        let mut shapes = Shapes::default();
        let body = make(&mut shapes).unwrap();
        let topology = topology(&shapes, &body).unwrap();
        Own(shapes, body, topology)
    }

    fn model(&self) -> Model<'_> {
        Model { shapes: &self.0, body: &self.1, topology: &self.2 }
    }

    /// The edge whose middle is at a place.
    fn edge(&self, middle: Vec3) -> u32 {
        let at = |curve: &Segment| curve.curve.point((curve.start + curve.end) / 2.0);
        self.2.edges.iter().position(|edge| (at(&edge.curve) - middle).length() < 1e-9).expect("an edge there") as u32
    }

    /// The face with this centre.
    fn face(&self, centre: Vec3) -> u32 {
        self.2.faces.iter().position(|face| (face.centre - centre).length() < 1e-6).expect("a face there") as u32
    }
}

/// A plate of 40 x 30 x 10 from the origin, with a bore of radius `bore` upright through (12, 15).
fn plate(length: f64, bore: f64) -> Own {
    Own::new(|shapes| {
        let block =
            cuboid(shapes, &Frame { origin: p(length / 2.0, 15.0, 5.0), ..Frame::WORLD }, p(length, 30.0, 10.0))?;
        let end = |z| End { centre: p(12.0, 15.0, z), radius: bore };
        let pin = cone(shapes, end(-5.0), end(15.0))?;
        cut(shapes, &block, &[&pin])
    })
}

fn length(taken: &Taken) -> f64 {
    taken.curves.iter().map(|piece| piece.shape.length()).sum()
}

fn fault<T: std::fmt::Debug>(found: Result<T>) -> Fault {
    let error = found.unwrap_err();
    assert!(error.text.len() > 10, "a text that says nothing: {}", error.text);
    error.fault
}

const DOWN: Look = Look::Along(Vec3 { x: 0.0, y: 0.0, z: -1.0 });

#[test]
fn wrong_input_is_named() {
    let edge = line(p(0.0, 0.0, 1.0), p(5.0, 0.0, 1.0));
    let own = plate(40.0, 5.0);
    let model = own.model();
    let world = Frame::WORLD;
    let bent = Frame { x: Vec3::Y * 2.0, ..world };
    let nan = f64::NAN;
    assert_eq!(fault(project(&bent, &edge)), Fault::Argument);
    assert_eq!(fault(include(&bent, &edge)), Fault::Argument);
    assert_eq!(fault(cut_body(&model, &bent)), Fault::Argument);
    assert_eq!(fault(project_outline(&[model], &bent, DOWN)), Fault::Argument);
    assert_eq!(fault(cut_plane(&bent, &world, 1.0)), Fault::Argument);
    // Light that has no direction or does not come
    assert_eq!(fault(project_along(&world, &edge, Look::Along(Vec3::ZERO))), Fault::Argument);
    assert_eq!(fault(project_along(&world, &edge, Look::From(p(nan, 0.0, 9.0)))), Fault::Argument);
    assert_eq!(fault(project_along(&world, &edge, Look::Along(Vec3::X))), Fault::Refused);
    assert_eq!(fault(project_along(&world, &edge, Look::From(p(3.0, 0.0, 0.0)))), Fault::Refused);
    // The light stands between the line and the plane, and in the middle of a line
    assert_eq!(fault(project_along(&world, &edge, Look::From(p(0.0, 0.0, 0.5)))), Fault::Refused);
    let steep = line(p(0.0, 0.0, 1.0), p(0.0, 0.0, 9.0));
    assert_eq!(fault(project_along(&world, &steep, Look::From(p(1.0, 0.0, 5.0)))), Fault::Refused);
    assert_eq!(fault(project_point(&world, p(0.0, 0.0, 6.0), Look::From(p(1.0, 0.0, 5.0)))), Fault::Refused);
    assert_eq!(fault(project_point(&world, p(nan, 0.0, 6.0), DOWN)), Fault::Argument);
    // No curve
    let none = Segment { end: 0.0, ..edge.clone() };
    let broken = Segment { end: nan, ..edge.clone() };
    for bad in [&none, &broken] {
        assert_eq!(fault(project(&world, bad)), Fault::Argument);
        assert_eq!(fault(include(&world, bad)), Fault::Argument);
        assert_eq!(fault(cut_curves(std::slice::from_ref(bad), &world)), Fault::Argument);
    }
    let points = vec![p(0.0, 0.0, 1.0), p(1.0, 2.0, 1.0), p(3.0, 0.0, 1.0)];
    let spline = Spline { degree: 2, points, weights: Vec::new(), knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0] };
    let beyond = Segment { curve: Curve::Spline(spline.into()), start: 0.0, end: 1.5 };
    assert_eq!(fault(project(&world, &beyond)), Fault::Argument);
    // Parts that the body does not have
    assert_eq!(fault(project_edges(&model, &[99], &world, DOWN)), Fault::Refused);
    assert_eq!(fault(project_faces(&model, &[99], &world, DOWN)), Fault::Refused);
    assert_eq!(fault(project_corners(&model, &[99], &world, DOWN)), Fault::Refused);
    assert_eq!(fault(project_outline_of_faces(&model, &[99], &world, DOWN)), Fault::Refused);
    assert_eq!(fault(cut_faces(&model, &[99], &world)), Fault::Refused);
    assert_eq!(fault(cut_edges(&model, &[99], &world)), Fault::Refused);
    assert_eq!(fault(include_edges(&model, &[99], &world)), Fault::Refused);
    assert_eq!(fault(include_faces(&model, &[99], &world)), Fault::Refused);
}

#[test]
fn an_empty_body_gives_nothing() {
    let own = Own(Shapes::default(), Body { mesh: body::Mesh::default(), solid: true }, Topology::default());
    let model = own.model();
    assert!(project_body(&model, Lines::All, &Frame::WORLD, DOWN).unwrap().is_empty());
    assert!(project_outline(&[model], &Frame::WORLD, DOWN).unwrap().is_empty());
    assert!(project_outline(&[], &Frame::WORLD, DOWN).unwrap().is_empty());
    assert!(cut_body(&model, &Frame::WORLD).unwrap().is_empty());
}

#[test]
fn points_fall_along_the_light() {
    let place = Frame::new(p(1.0, 2.0, 3.0), Vec3::X, Vec3::Y).unwrap();
    let near = |a: Vec3, b: Vec3| assert!((a - b).length() < 1e-12, "{a:?}, by hand {b:?}");
    near(project_point(&place, p(9.0, 5.0, 7.0), straight(&place)).unwrap(), p(3.0, 4.0, 0.0));
    near(project_point(&Frame::WORLD, p(0.0, 0.0, 4.0), Look::Along(p(1.0, 0.0, -2.0))).unwrap(), p(2.0, 0.0, 0.0));
    near(project_point(&Frame::WORLD, p(1.0, 1.0, 5.0), Look::From(p(0.0, 0.0, 10.0))).unwrap(), p(2.0, 2.0, 0.0));
    let own = plate(40.0, 5.0);
    let corners: Vec<u32> = (0..own.2.corners.len() as u32).collect();
    let taken = project_corners(&own.model(), &corners, &Frame::WORLD, DOWN).unwrap();
    // The lower corners lie under the upper ones
    let blocks = taken.points.iter().filter(|point| point.shape.x == 0.0 || point.shape.x == 40.0).count();
    assert_eq!(blocks, 4);
    assert!(taken.points.iter().all(|point| point.of.len() == 2), "{taken:?}");
}

/// The kinds that a level and a slanted circle, a circle on its side and a line towards the plane become.
#[test]
fn kinds_are_exact() {
    let world = Frame::WORLD;
    let Shadow::Curve(level) = project(&world, &circle(p(1.0, 2.0, 7.0), -Vec3::Z, 4.0)).unwrap() else { panic!() };
    assert!(matches!(level.curve, Curve::Circle { radius, .. } if radius == 4.0));
    let Shadow::Curve(slanted) = project(&world, &circle(p(1.0, 2.0, 7.0), p(0.6, 0.0, 0.8), 5.0)).unwrap() else {
        panic!()
    };
    let Curve::Ellipse { major, minor, .. } = slanted.curve else { panic!("{slanted:?}") };
    assert!((major - 5.0).abs() < 1e-12 && (minor - 4.0).abs() < 1e-12);
    let Shadow::Curve(side) = project(&world, &circle(p(1.0, 2.0, 7.0), Vec3::X, 4.0)).unwrap() else { panic!() };
    assert!(matches!(side.curve, Curve::Line { .. }) && (side.length() - 8.0).abs() < 1e-9, "{side:?}");
    let steep = line(p(3.0, 4.0, 5.0), p(3.0, 4.0, 9.0));
    assert_eq!(project(&world, &steep).unwrap(), Shadow::Point(p(3.0, 4.0, 0.0)));
}

/// Of lines that cover each other the longest stays whole, whatever the order.
#[test]
fn every_place_comes_once() {
    let lines = [
        line(p(0.0, 0.0, 1.0), p(6.0, 0.0, 1.0)),
        line(p(12.0, 0.0, 2.0), p(4.0, 0.0, 5.0)),
        line(p(5.0, 0.0, 3.0), p(5.0, 0.0, 8.0)),
        line(p(12.0, 0.0, 3.0), p(12.0, 0.0, 8.0)),
        line(p(0.0, 7.0, 3.0), p(0.0, 7.0, 8.0)),
    ];
    let taken = project_curves(&Frame::WORLD, &lines, DOWN).unwrap();
    assert_eq!(taken.curves.len(), 2, "{taken:?}");
    assert!((length(&taken) - 12.0).abs() < 1e-9);
    let mut longest: Vec<f64> = taken.curves.iter().map(|piece| piece.shape.length()).collect();
    longest.sort_by(f64::total_cmp);
    assert!((longest[1] - 8.0).abs() < 1e-9);
    assert!(taken.points.iter().any(|point| point.shape == p(0.0, 7.0, 0.0)));
    // Twice the same changes nothing
    assert_eq!(taken.clone().with(taken.clone()).curves.len(), 2);
    let back: Vec<Segment> = lines.iter().rev().cloned().collect();
    assert!((length(&project_curves(&Frame::WORLD, &back, DOWN).unwrap()) - 12.0).abs() < 1e-9);
}

/// A block whose upright edges are rounded with 4 mm: with `Sharp` from above there is one outline, from the front the
/// smooth edges are gone.
#[test]
fn smooth_edges_can_stay_away() {
    let own = Own::new(|shapes| {
        let block = cuboid(shapes, &Frame { origin: p(20.0, 15.0, 5.0), ..Frame::WORLD }, p(40.0, 30.0, 10.0))?;
        let own = topology(shapes, &block)?;
        let is_upright = |curve: &Segment| (curve.start_point() - curve.end_point()).z.abs() > 9.0;
        let edges = (0..own.edges.len() as u32).filter(|&edge| is_upright(&own.edges[edge as usize].curve));
        let rounding = |edge| Rounding { edges: vec![edge], radius: Radius::Constant(4.0), smooth: false };
        let roundings: Vec<_> = edges.map(rounding).collect();
        assert_eq!(roundings.len(), 4);
        fillet(shapes, &block, &own, &roundings, false)
    });
    let round = 2.0 * (32.0 + 22.0) + 8.0 * PI;
    for lines in [Lines::All, Lines::Sharp] {
        let above = project_body(&own.model(), lines, &Frame::WORLD, DOWN).unwrap();
        assert!((length(&above) - round).abs() < 1e-5, "{lines:?}: {}, by hand {round}", length(&above));
    }
    let front = Frame::new(Vec3::ZERO, -Vec3::Y, Vec3::X).unwrap();
    let look = straight(&front);
    // Upper and lower line, both sides, and with all edges the two between the front and the roundings
    let all = project_body(&own.model(), Lines::All, &front, look).unwrap();
    assert!((length(&all) - 120.0).abs() < 1e-5, "{}", length(&all));
    let sharp = project_body(&own.model(), Lines::Sharp, &front, look).unwrap();
    assert!((length(&sharp) - 100.0).abs() < 1e-5, "{}", length(&sharp));
}

/// The cut encloses the same area as `body::section`, which looks for it in another way, level and slanted.
#[test]
fn a_cut_encloses_the_section() {
    let own = plate(40.0, 5.0);
    let ways =
        [(p(0.0, 0.0, 4.0), Vec3::Z), (p(12.0, 15.0, 5.0), p(1.0, 2.0, 3.0)), (p(12.0, 14.0, 5.0), p(0.0, 1.0, 0.0))];
    for (origin, up) in ways {
        let place = Frame::around(origin, up).unwrap();
        let mut drawing = Drawing::default();
        cut_body(&own.model(), &place).unwrap().draw(&mut drawing);
        let other: f64 = section(&own.0, &own.1, &place).unwrap().iter().map(|area| area.size).sum();
        let found = areas(&drawing).unwrap();
        // The largest area without what its holes hold
        let holes: Vec<_> = found.iter().filter(|area| area.borders.len() > 1).collect();
        let ours = if holes.is_empty() { found.iter().map(|area| area.size).sum() } else { holes[0].size };
        assert!((ours - other).abs() < 1e-6 * other, "{up:?}: {ours}, the section has {other}");
    }
}

/// The outline of a plate with a bore closes to an area with a hole, from which another body can be raised.
#[test]
fn an_outline_encloses_an_area() {
    let own = plate(40.0, 5.0);
    let taken = project_outline(&[own.model()], &Frame::WORLD, DOWN).unwrap();
    let mut drawing = Drawing::default();
    taken.draw(&mut drawing);
    let size =
        areas(&drawing).unwrap().iter().filter(|area| area.borders.len() == 2).map(|area| area.size).sum::<f64>();
    assert!((size - (1200.0 - 25.0 * PI)).abs() < 1e-6);
    let slab = |x: f64| {
        Own::new(|shapes| cuboid(shapes, &Frame { origin: p(x, 0.0, 9.0 * x), ..Frame::WORLD }, p(10.0, 10.0, 2.0)))
    };
    // Two bodies whose shadows share a side: no line between them
    let (one, two) = (slab(0.0), slab(10.0));
    let both = project_outline(&[one.model(), two.model()], &Frame::WORLD, DOWN).unwrap();
    assert!((length(&both) - 60.0).abs() < 1e-9, "{both:?}");
}

#[test]
fn planes_meet_in_a_line() {
    let other = Frame::new(p(0.0, 0.0, 10.0), p(1.0, 0.0, 1.0), Vec3::Y).unwrap();
    // x + z = 10 meets z = 0 at x = 10; the place nearest to (0, 0, 10) has y = 0
    let found = cut_plane(&Frame::WORLD, &other, 6.0).unwrap();
    let [start, end] = [found.start_point(), found.end_point()];
    assert!(((start + end) / 2.0 - p(10.0, 0.0, 0.0)).length() < 1e-12 && ((start - end).length() - 6.0).abs() < 1e-12);
    assert!((start.x - 10.0).abs() < 1e-12 && (end.x - 10.0).abs() < 1e-12);
    let level = Frame { origin: p(0.0, 0.0, 3.0), ..Frame::WORLD };
    assert_eq!(fault(cut_plane(&Frame::WORLD, &level, 6.0)), Fault::Refused);
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(fault(cut_plane(&Frame::WORLD, &other, bad)), Fault::Refused);
    }
}

/// What of lines, a circle and points lies over the plate and not over its bore.
#[test]
fn curves_end_at_the_border() {
    let own = plate(40.0, 5.0);
    let top = Frame { origin: p(0.0, 0.0, 10.0), ..Frame::WORLD };
    let mut drawing = Drawing::default();
    project_faces(
        &own.model(),
        &[own.face(p((1200.0 * 20.0 - 25.0 * PI * 12.0) / (1200.0 - 25.0 * PI), 15.0, 10.0))],
        &top,
        DOWN,
    )
    .unwrap()
    .draw(&mut drawing);
    let area = areas(&drawing).unwrap().into_iter().find(|area| area.borders.len() == 2).unwrap();
    let curves = [
        line(p(-10.0, 15.0, 30.0), p(60.0, 15.0, 30.0)),
        circle(p(40.0, 15.0, 30.0), Vec3::Z, 6.0),
        line(p(-3.0, 40.0, 30.0), p(50.0, 40.0, 30.0)),
        line(p(12.0, 15.0, 20.0), p(12.0, 15.0, 30.0)),
        line(p(30.0, 5.0, 20.0), p(30.0, 5.0, 30.0)),
    ];
    let taken = project_curves(&top, &curves, DOWN).unwrap().within(&area).unwrap();
    // The line has 7 mm before the bore and 23 mm behind it, of the circle one half is over the plate
    assert!((length(&taken) - (30.0 + 6.0 * PI)).abs() < 1e-6, "{taken:?}");
    assert_eq!(taken.curves.len(), 3);
    assert_eq!(taken.points.len(), 1, "the point over the bore goes");
    let mut beside = area.clone();
    beside.place = top;
    assert_eq!(fault(taken.within(&beside)), Fault::Refused);
}

#[test]
fn included_curves_keep_their_height() {
    let own = plate(40.0, 5.0);
    let edge = own.edge(p(20.0, 0.0, 10.0));
    let place = Frame { origin: p(0.0, 0.0, 4.0), ..Frame::WORLD };
    let taken = include_edges(&own.model(), &[edge, edge], &place).unwrap();
    assert_eq!(taken.curves.len(), 1);
    assert_eq!(taken.curves[0].of, [Part::Edge(edge)]);
    let (low, high) = taken.curves[0].shape.bounds();
    assert!((low.z - 6.0).abs() < 1e-12 && (high.z - 6.0).abs() < 1e-12);
    let slanted = include(&place, &line(p(0.0, 0.0, 4.0), p(3.0, 0.0, 8.0))).unwrap();
    assert!((slanted.end_point() - p(3.0, 0.0, 4.0)).length() < 1e-12 && (slanted.length() - 5.0).abs() < 1e-12);
}

/// The plate becomes longer and its bore wider: the drawn curves keep their numbers, what hangs on their points comes
/// along, and what is gone from the body goes from the drawing.
#[test]
fn drawn_curves_follow_the_body() {
    let (old, new) = (plate(40.0, 5.0), plate(52.0, 6.0));
    let of = |own: &Own| project_body(&own.model(), Lines::All, &Frame::WORLD, DOWN).unwrap();
    let mut drawing = Drawing::default();
    let mut drawn = of(&old).draw(&mut drawing);
    assert!(drawing.curves.iter().all(|curve| curve.reference));
    // A line of one's own from the far corner to the centre of the bore
    let at = |drawing: &Drawing, place: Vec3| {
        drawing.points.iter().position(|point| (*point - place).length() < 1e-9).expect("a point there") as u32
    };
    let (far, middle) = (at(&drawing, p(40.0, 30.0, 0.0)), at(&drawing, p(12.0, 15.0, 0.0)));
    drawing.curves.push(sketch::Curve {
        kind: CurveKind::Line { start: far, end: middle },
        construction: false,
        reference: false,
    });
    let numbers: Vec<u32> = drawn.curves.iter().map(|piece| piece.shape).collect();
    assert!(drawn.follow(&mut drawing, &of(&new)).unwrap().is_empty());
    assert_eq!(numbers, drawn.curves.iter().map(|piece| piece.shape).collect::<Vec<_>>());
    assert!((drawing.points[far as usize] - p(52.0, 30.0, 0.0)).length() < 1e-9, "{:?}", drawing.points);
    assert!((drawing.points[middle as usize] - p(12.0, 15.0, 0.0)).length() < 1e-9);
    let radii: Vec<f64> = drawing
        .curves
        .iter()
        .filter_map(|curve| match curve.kind {
            CurveKind::Circle { radius, .. } => Some(radius),
            _ => None,
        })
        .collect();
    assert_eq!(radii.len(), 1);
    assert!((radii[0] - 6.0).abs() < 1e-9);
    // One's own erasing stays
    let first = drawn.curves[0].shape;
    drawing.erase(Entity::Curve(first as usize), &[far, middle]).unwrap();
    drawn.follow(&mut drawing, &of(&old)).unwrap();
    assert!(!drawing.has(Entity::Curve(first as usize)));
    // Nothing is left of the body: all reference curves go, the own line stays with its ends
    let gone = drawn.follow(&mut drawing, &Taken::default()).unwrap();
    assert!(!gone.is_empty() && drawn.curves.is_empty());
    let left: Vec<usize> = (0..drawing.curves.len()).filter(|&curve| drawing.has(Entity::Curve(curve))).collect();
    assert_eq!(left.len(), 1);
    assert!(drawing.has(Entity::Point(far as usize)) && drawing.has(Entity::Point(middle as usize)));
}

#[test]
fn a_foreign_drawing_is_refused() {
    let own = plate(40.0, 5.0);
    let taken = project_body(&own.model(), Lines::All, &Frame::WORLD, DOWN).unwrap();
    let mut drawing = Drawing::default();
    let mut drawn = taken.draw(&mut drawing);
    let before = drawn.clone();
    assert_eq!(fault(drawn.follow(&mut Drawing::default(), &taken)), Fault::Refused);
    assert_eq!(drawn, before);
}

/// Constraints can hold on to a projected curve, and the solver leaves it where it is.
#[test]
fn constraints_hold_on_to_it() {
    let own = plate(40.0, 5.0);
    let edge = own.edge(p(20.0, 0.0, 10.0));
    let mut drawing = Drawing::default();
    let drawn = project_edges(&own.model(), &[edge], &Frame::WORLD, DOWN).unwrap().draw(&mut drawing);
    let on = drawn.curves[0].shape;
    let free = drawing.point(p(10.0, 3.0, 0.0));
    let rule = Constraint::Coincident(free as usize, Entity::Curve(on as usize));
    solve(&mut drawing, &Links { constraints: vec![rule], ..Links::default() }).unwrap();
    assert!((drawing.points[free as usize] - p(10.0, 0.0, 0.0)).length() < 1e-7, "{:?}", drawing.points);
}
