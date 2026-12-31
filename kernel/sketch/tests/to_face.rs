// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rules and sizes from a flat sketch to the faces of a body, measured in space.

use geom::{Frame, Surface};
use num::{Fault, Vec2, Vec3};
use sketch::solver::{Constraint, CurveId, Entity, PointId, Shape, Sketch};
use sketch::{FaceTrace, face_trace};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A sketch that stands aslant in space.
fn place() -> Frame {
    Frame::new(v(30.0, -20.0, 10.0), v(1.0, 2.0, 2.0), v(2.0, 1.0, -2.0)).unwrap()
}

/// A flat face that leans by an angle against the sketch, given in the coordinates of the sketch.
fn leaning(degrees: f64, x: f64) -> Surface {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let frame = place();
    Surface::Plane {
        frame: Frame::around(frame.point(v(x, 0.0, 0.0)), frame.vector(v(sin * 0.8, sin * 0.6, cos))).unwrap(),
    }
}

fn in_space(sketch: &Sketch, point: PointId) -> Vec3 {
    let at = sketch.points[point].at;
    place().point(v(at.x, at.y, 0.0))
}

/// How far a point of the sketch lies from a surface, in space.
fn far(sketch: &Sketch, point: PointId, surface: &Surface) -> f64 {
    surface.nearest(in_space(sketch, point)).distance
}

/// A trace, a line, and a point apart from it. The trace must not take away the freedom of anything else.
fn begun(surface: &Surface) -> (Sketch, FaceTrace, PointId, CurveId) {
    let mut sketch = Sketch::default();
    let point = sketch.point(3.0, 4.0);
    let (from, to) = (sketch.point(-2.0, 1.0), sketch.point(5.0, 2.5));
    let line = sketch.line(from, to);
    let trace = face_trace(&mut sketch, &place(), surface, 200.0).unwrap();
    (sketch, trace, point, line)
}

fn ends(sketch: &Sketch, line: CurveId) -> [PointId; 2] {
    let Shape::Line { start, end } = sketch.curves[line].shape else { panic!("a line") };
    [start, end]
}

fn solve(sketch: &mut Sketch) {
    let state = sketch.solve().unwrap();
    assert!(!state.is_over_constrained());
}

#[test]
fn points_and_lines_on_planes_that_lean() {
    for degrees in [90.0, 60.0, 30.0, 5.0, 120.0] {
        let face = leaning(degrees, 15.0);
        let (mut sketch, trace, point, line) = begun(&face);
        assert!((trace.sine - degrees.to_radians().sin()).abs() < 1e-12);
        assert!(trace.point_on(&mut sketch, point).unwrap().is_some());
        assert!(trace.line_on(&mut sketch, line).unwrap().is_some());
        solve(&mut sketch);
        for point in [point, ends(&sketch, line)[0], ends(&sketch, line)[1]] {
            assert!(far(&sketch, point, &face).abs() < 1e-9, "{degrees}");
        }
    }
}

#[test]
fn distances_are_true_ones() {
    for degrees in [90.0, 60.0, 30.0, 5.0] {
        let face = leaning(degrees, 15.0);
        let (mut sketch, trace, point, line) = begun(&face);
        let size = trace.distance(&mut sketch, Entity::Point(point), 7.0).unwrap().unwrap();
        trace.line_parallel(&mut sketch, line).unwrap().unwrap();
        trace.distance(&mut sketch, Entity::Curve(line), 2.0).unwrap().unwrap();
        solve(&mut sketch);
        assert!((far(&sketch, point, &face).abs() - 7.0).abs() < 1e-8, "{degrees}");
        assert!((trace.measure(&sketch, point).unwrap() - far(&sketch, point, &face)).abs() < 1e-9);
        for end in ends(&sketch, line) {
            assert!((far(&sketch, end, &face).abs() - 2.0).abs() < 1e-8, "{degrees}");
        }
        // A new value the way the words say
        sketch.dimensions[size].value = 3.0 / trace.sine;
        solve(&mut sketch);
        assert!((far(&sketch, point, &face).abs() - 3.0).abs() < 1e-8, "{degrees}");
        let wrong = trace.distance(&mut sketch, Entity::Point(point), -1.0);
        assert_eq!(wrong.unwrap_err().fault, Fault::Argument);
    }
}

#[test]
fn parallel_and_square_and_at_an_angle() {
    let face = leaning(40.0, 15.0);
    let Surface::Plane { frame: plane } = &face else { panic!("a plane") };
    let (mut sketch, trace, _, line) = begun(&face);
    trace.line_parallel(&mut sketch, line).unwrap().unwrap();
    solve(&mut sketch);
    let way = |sketch: &Sketch| {
        let [from, to] = ends(sketch, line).map(|end| in_space(sketch, end));
        (to - from).unit().unwrap()
    };
    assert!(way(&sketch).dot(plane.z).abs() < 1e-9);
    let slanted = trace.line_square(&mut sketch, line).unwrap_err();
    assert!(slanted.fault == Fault::Refused && slanted.to_string().contains("by 50"), "{slanted}");
    for degrees in [0.0f64, 10.0, 39.0, 40.0] {
        let (mut sketch, trace, _, line) = begun(&face);
        trace.angle(&mut sketch, line, degrees.to_radians()).unwrap().unwrap();
        solve(&mut sketch);
        assert!((way(&sketch).dot(plane.z).abs() - degrees.to_radians().sin()).abs() < 1e-9, "{degrees}");
    }
    let (mut sketch, trace, _, line) = begun(&face);
    let steep = trace.angle(&mut sketch, line, 41f64.to_radians()).unwrap_err();
    assert!(steep.fault == Fault::Refused && steep.to_string().contains("at most 40"), "{steep}");
    let upright = leaning(90.0, 15.0);
    let (mut sketch, trace, _, line) = begun(&upright);
    trace.line_square(&mut sketch, line).unwrap();
    solve(&mut sketch);
    let Surface::Plane { frame: plane } = &upright else { panic!("a plane") };
    assert!((way(&sketch).dot(plane.z).abs() - 1.0).abs() < 1e-12);
}

/// The whole sketch has one distance: a rule holds always, or never.
#[test]
fn a_face_parallel_to_the_sketch() {
    let above = |height: f64| {
        let frame = place();
        Surface::Plane {
            frame: Frame { origin: frame.point(v(1.0, 2.0, height)), z: -frame.z, x: frame.y, y: frame.x },
        }
    };
    let (mut sketch, trace, point, line) = begun(&above(0.0));
    let before = sketch.clone();
    assert_eq!(trace.point_on(&mut sketch, point).unwrap(), None);
    assert_eq!(trace.line_on(&mut sketch, line).unwrap(), None);
    assert_eq!(trace.line_parallel(&mut sketch, line).unwrap(), None);
    assert_eq!(trace.line_square(&mut sketch, line).unwrap_err().fault, Fault::Refused);
    assert_eq!(sketch, before);
    let (mut sketch, trace, point, _) = begun(&above(6.0));
    assert_eq!(trace.distance(&mut sketch, Entity::Point(point), 6.0).unwrap(), None);
    for refused in [trace.distance(&mut sketch, Entity::Point(point), 5.0), trace.point_on(&mut sketch, point)] {
        let refused = refused.unwrap_err();
        assert!(refused.fault == Fault::Refused && refused.to_string().contains("always 6"), "{refused}");
    }
}

/// On round faces the trace is a line, a circle, an ellipse or another curve, and the point lies on the face in space.
#[test]
fn points_on_round_faces() {
    let own = |origin: Vec3, z: Vec3| {
        let frame = place();
        Frame::around(frame.point(origin), frame.vector(z)).unwrap()
    };
    let slant = v(1.0, 0.0, 2.0);
    let all = [
        Surface::Cylinder { frame: own(v(5.0, 5.0, 0.0), Vec3::Z), radius: 6.0 },
        Surface::Cylinder { frame: own(v(5.0, 5.0, 3.0), slant), radius: 6.0 },
        Surface::Cylinder { frame: own(v(5.0, 9.0, 3.0), Vec3::X), radius: 6.0 },
        Surface::Cone { frame: own(v(5.0, 5.0, 0.0), Vec3::Z), radius: 6.0, half_angle: 0.3 },
        Surface::Cone { frame: own(v(5.0, 5.0, -4.0), slant), radius: 6.0, half_angle: 0.3 },
        Surface::Sphere { frame: own(v(1.0, 2.0, 4.0), slant), radius: 7.0 },
        Surface::Torus { frame: own(v(1.0, 2.0, 1.0), Vec3::Z), major: 9.0, minor: 3.0 },
    ];
    for face in &all {
        let (mut sketch, trace, point, _) = begun(face);
        trace.point_on(&mut sketch, point).unwrap().unwrap();
        solve(&mut sketch);
        assert!(far(&sketch, point, face).abs() < 1e-7, "{face:?}: {:e}", far(&sketch, point, face));
        let start = Vec2::new(3.0, 4.0);
        assert!((sketch.points[point].at - start).length() < 25.0, "{face:?} {:?}", sketch.points[point].at);
        // 1.5 mm outside
        let (mut sketch, trace, point, _) = begun(face);
        trace.beside(&mut sketch, Entity::Point(point), 1.5).unwrap();
        solve(&mut sketch);
        assert!((far(&sketch, point, face) - 1.5).abs() < 1e-7, "{face:?}: {:e}", far(&sketch, point, face));
    }
    // A line on the wall of a cylinder that lies: it runs along the axis
    let (mut sketch, trace, _, line) = begun(&all[2]);
    trace.line_on(&mut sketch, line).unwrap().unwrap();
    solve(&mut sketch);
    for end in ends(&sketch, line) {
        assert!(far(&sketch, end, &all[2]).abs() < 1e-9);
    }
    let (mut sketch, trace, _, line) = begun(&all[0]);
    assert_eq!(trace.line_on(&mut sketch, line).unwrap_err().fault, Fault::Refused);
    assert_eq!(trace.line_parallel(&mut sketch, line).unwrap_err().fault, Fault::Refused);
    // A line square to an upright cylinder runs through its axis
    trace.line_square(&mut sketch, line).unwrap();
    solve(&mut sketch);
    let [from, to] = ends(&sketch, line).map(|end| sketch.points[end].at);
    let (way, off) = (to - from, Vec2::new(5.0, 5.0) - from);
    assert!((way.x * off.y - way.y * off.x).abs() < 1e-8 * way.length());
    let refused = trace.beside(&mut sketch, Entity::Curve(line), -6.5).unwrap_err();
    assert_eq!(refused.fault, Fault::Refused);
}

#[test]
fn faces_that_the_sketch_does_not_reach() {
    let frame = place();
    let ball = |height: f64| Surface::Sphere {
        frame: Frame { origin: frame.point(v(1.0, 2.0, height)), ..frame },
        radius: 5.0,
    };
    for (height, text) in [(8.0, "3"), (5.0, "touches")] {
        let mut sketch = Sketch::default();
        let refused = face_trace(&mut sketch, &frame, &ball(height), 50.0).unwrap_err();
        assert!(refused.fault == Fault::Refused && refused.to_string().contains(text), "{refused}");
        assert_eq!(sketch, Sketch::default());
    }
    let beside =
        Surface::Cylinder { frame: Frame::around(frame.point(v(0.0, 0.0, 9.0)), frame.x).unwrap(), radius: 4.0 };
    let refused = face_trace(&mut Sketch::default(), &frame, &beside, 50.0).unwrap_err();
    assert!(refused.fault == Fault::Refused && refused.to_string().contains("5"), "{refused}");
    let wrong = face_trace(&mut Sketch::default(), &frame, &ball(1.0), f64::NAN).unwrap_err();
    assert_eq!(wrong.fault, Fault::Argument);
}

/// The trace is only a help: the drawing keeps its freedom until a rule uses it.
#[test]
fn a_trace_alone_changes_nothing() {
    let face = leaning(60.0, 15.0);
    let (mut sketch, _, point, line) = begun(&face);
    let before: Vec<Vec2> = [point, ends(&sketch, line)[0]].map(|p| sketch.points[p].at).to_vec();
    let state = sketch.solve().unwrap();
    assert_eq!(before, [point, ends(&sketch, line)[0]].map(|p| sketch.points[p].at).to_vec());
    // Three free points in the plane
    assert_eq!(state.free, 6);
    let place = Constraint::Place(point, Vec2::new(1.0, 1.0));
    sketch.constrain(place);
    assert_eq!(sketch.solve().unwrap().free, 4);
}
