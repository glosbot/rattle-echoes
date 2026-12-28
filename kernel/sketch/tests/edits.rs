// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Changes of a drawing: what hangs together afterwards, what stays linked, and that an error changes nothing.
//! The shapes themselves are compared with other programs in `judged_sketch_edit.rs`.

use std::f64::consts::{FRAC_PI_2, PI};

use num::{Fault, Vec3};
use sketch::edit::{
    Bevel, Cut, Row, bevel_corner, break_up, copy, ends_of_curve, extend, extend_to, join, mirror, pattern_around,
    pattern_rows, place, scaling, split, trim, turning,
};
use sketch::shapes::touch::{Demand, centres};
use sketch::solver::{Along, Dimension, Entity, Links, Size, solve};
use sketch::{Curve, CurveKind, Drawing, round_corner, shapes};

fn p(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

#[track_caller]
fn near(a: Vec3, b: Vec3) {
    assert!((a - b).length() < 1e-9, "{a:?} instead of {b:?}");
}

fn fitted(drawing: &mut Drawing, points: &[Vec3]) -> u32 {
    let points = points.iter().map(|&point| drawing.point(point)).collect();
    let kind = CurveKind::Fitted { points, closed: false, directions: [None, None] };
    drawing.curves.push(Curve { kind, construction: false, reference: false });
    drawing.curves.len() as u32 - 1
}

/// Two lines with an arc between them, a circle beside them and an upright line at x = 20 that mirrors.
fn hook() -> (Drawing, Vec<Entity>, u32) {
    let mut drawing = Drawing::default();
    shapes::line(&mut drawing, p(0.0, 0.0), p(8.0, 0.0)).unwrap();
    shapes::line(&mut drawing, p(8.0, 0.0), p(8.0, 9.0)).unwrap();
    round_corner(&mut drawing, (0, p(8.0, 0.0)), (1, p(8.0, 0.0)), 2.0).unwrap();
    shapes::circle(&mut drawing, p(3.0, 5.0), 1.5).unwrap();
    let what = (0..drawing.curves.len()).map(Entity::Curve).collect();
    let axis = shapes::line(&mut drawing, p(20.0, -5.0), p(20.0, 5.0)).unwrap();
    (drawing, what, axis)
}

/// What is fixed, and a new distance between the ends of the hook.
fn pull(drawing: &Drawing, axis: u32, value: f64) -> Links {
    let CurveKind::Line { start, .. } = drawing.curves[0].kind else { panic!("no line") };
    let CurveKind::Line { end, .. } = drawing.curves[1].kind else { panic!("no line") };
    let size = Size::Distance { from: start as usize, to: end as usize, along: Along::Aligned };
    Links {
        fixed: vec![Entity::Point(start as usize), Entity::Curve(axis as usize)],
        dimensions: vec![Dimension { size, value, driving: true }],
        ..Links::default()
    }
}

#[test]
fn the_solver_keeps_a_mirror_image() {
    let (mut drawing, what, axis) = hook();
    let linked = mirror(&mut drawing, &what, axis).unwrap();
    let mut links = pull(&drawing, axis, 15.0);
    links.constraints = linked.constraints(&drawing).unwrap();
    let state = solve(&mut drawing, &links).unwrap();
    // That both ends of the copied arc are equally far from its centre follows from the original, so one rule is
    // reported as said twice. It contradicts nothing.
    assert_eq!(state.repeated.len(), 1);
    let mut pairs = 0;
    for copies in linked.copies() {
        for &(own, copy) in &copies.curves {
            let [a, b] = [own, copy].map(|curve| drawing.segment(curve).unwrap());
            assert!((a.length() - b.length()).abs() < 1e-7, "curve {own}: {} and {}", a.length(), b.length());
            pairs += 1;
        }
        for &(own, copy) in &copies.points {
            let [a, b] = [own, copy].map(|point| drawing.points[point as usize]);
            assert!((a.x + b.x - 40.0).abs() < 1e-7 && (a.y - b.y).abs() < 1e-7, "{a:?} and {b:?}");
        }
    }
    assert_eq!(pairs, 4);
}

#[test]
fn the_solver_keeps_a_row_and_a_circle_of_copies() {
    for around in [false, true] {
        let (mut drawing, what, axis) = hook();
        let hub = drawing.point(p(20.0, -5.0));
        let linked = if around {
            pattern_around(&mut drawing, &what, hub, 4, 2.0 * PI, false, &[]).unwrap()
        } else {
            let row = Row { direction: Vec3::X, count: 3, spacing: 30.0, symmetric: false };
            pattern_rows(&mut drawing, &what, &row, None, &[]).unwrap()
        };
        let mut links = pull(&drawing, axis, 14.0);
        links.fixed.push(Entity::Point(hub as usize));
        links.constraints = linked.constraints(&drawing).unwrap();
        solve(&mut drawing, &links).unwrap();
        for (number, copies) in linked.copies().enumerate() {
            let step = number as f64 + 1.0;
            for &(own, copy) in &copies.points {
                let [a, b] = [own, copy].map(|point| drawing.points[point as usize]);
                let wanted =
                    if around { turning(p(20.0, -5.0), step * FRAC_PI_2).point(a) } else { a + p(30.0 * step, 0.0) };
                assert!((b - wanted).length() < 1e-7, "copy {step}: {b:?} instead of {wanted:?}");
            }
        }
    }
}

#[test]
fn an_ellipse_has_no_rule_but_follows() {
    let mut drawing = Drawing::default();
    let oval = shapes::ellipse(&mut drawing, p(5.0, 0.0), p(4.0, 0.0), 2.0).unwrap();
    let axis = shapes::line(&mut drawing, p(12.0, -5.0), p(12.0, 5.0)).unwrap();
    let linked = mirror(&mut drawing, &[Entity::Curve(oval as usize)], axis).unwrap();
    assert_eq!(linked.constraints(&drawing).unwrap_err().fault, Fault::Missing);
    let CurveKind::Ellipse { centre, major, minor, .. } = &mut drawing.curves[oval as usize].kind else {
        panic!("no ellipse")
    };
    (*major, *minor) = (p(0.0, 6.0), 3.0);
    let centre = *centre as usize;
    drawing.points[centre] = p(4.0, 1.0);
    linked.follow(&mut drawing).unwrap();
    let segment = drawing.segment(linked.curves()[0]).unwrap();
    let geom::Curve::Ellipse { frame, major, minor } = &segment.curve else { panic!("{segment:?}") };
    near(frame.origin, p(20.0, 1.0));
    assert_eq!((*major, *minor), (6.0, 3.0));
    // Without its original it cannot follow, and nothing changes.
    drawing.erase(Entity::Curve(oval as usize), &[]).unwrap();
    let before = drawing.clone();
    assert!(linked.follow(&mut drawing).is_err());
    assert_eq!(drawing, before);
}

#[test]
fn a_spline_goes_on_as_a_parabola() {
    // Through three points it has two pieces, so it goes on with the same direction and curvature and no higher change.
    let mut drawing = Drawing::default();
    let curve = fitted(&mut drawing, &[p(0.0, 0.0), p(10.0, 6.0), p(20.0, 2.0)]);
    let old = drawing.segment(curve).unwrap();
    let [end, way, bend] = old.curve.derivatives(old.end);
    let along = way.unit().unwrap();
    let normal = Vec3::new(-along.y, along.x, 0.0);
    let curvature = way.cross(bend).z / way.length().powi(3);
    shapes::line(&mut drawing, p(26.0, -40.0), p(26.0, 40.0)).unwrap();
    extend(&mut drawing, curve, p(20.0, 2.0)).unwrap();
    let longer = drawing.segment(curve).unwrap();
    assert!((longer.end_point().x - 26.0).abs() < 1e-9);
    near(longer.start_point(), p(0.0, 0.0));
    for step in 1..=10 {
        // y = curvature / 2 * x * x along the tangent of the end.
        let far = step as f64 * 0.5;
        let place = end + along * far + normal * (curvature / 2.0 * far * far);
        let beside = (longer.curve.point(longer.nearest(place)) - place).length();
        assert!(beside < 1e-7, "{far} mm on it lies {beside} beside the parabola");
    }
    // What was there before is still the same.
    for step in 0..=20 {
        let place = old.curve.point(old.start + (old.end - old.start) * step as f64 / 20.0);
        assert!((longer.curve.point(longer.nearest(place)) - place).length() < 1e-7);
    }
}

#[test]
fn corners_that_do_not_meet_yet() {
    // The lines would meet in 0, 0; the arc touches them 3 from there, and the bevel cuts 3 and 4 off.
    let apart = || {
        let mut drawing = Drawing::default();
        shapes::line(&mut drawing, p(5.0, 0.0), p(15.0, 0.0)).unwrap();
        shapes::line(&mut drawing, p(0.0, 7.0), p(0.0, 20.0)).unwrap();
        drawing
    };
    let mut drawing = apart();
    let arc = round_corner(&mut drawing, (0, p(5.0, 0.0)), (1, p(0.0, 7.0)), 3.0).unwrap();
    assert!((drawing.segment(arc).unwrap().length() - 3.0 * FRAC_PI_2).abs() < 1e-9);
    near(drawing.segment(0).unwrap().start_point(), p(3.0, 0.0));
    near(drawing.segment(1).unwrap().start_point(), p(0.0, 3.0));
    let mut drawing = apart();
    let edge = bevel_corner(&mut drawing, (0, p(5.0, 0.0)), (1, p(0.0, 7.0)), Bevel::Distances(3.0, 4.0)).unwrap();
    assert!((drawing.segment(edge).unwrap().length() - 5.0).abs() < 1e-9);
}

#[test]
fn a_bevel_with_an_angle_leans_to_the_second_line_on_both_sides() {
    // It begins at 3, 0 and has 30 degrees with the way back to the corner, so it meets the upright line 3 tan 30 from it.
    for up in [1.0, -1.0] {
        let mut drawing = Drawing::default();
        shapes::line(&mut drawing, p(0.0, 0.0), p(15.0, 0.0)).unwrap();
        shapes::line(&mut drawing, p(0.0, 0.0), p(0.0, 20.0 * up)).unwrap();
        let (one, two) = ((0, p(0.0, 0.0)), (1, p(0.0, 0.0)));
        let edge = bevel_corner(&mut drawing, one, two, Bevel::Angle(3.0, PI / 6.0)).unwrap();
        near(drawing.segment(0).unwrap().start_point(), p(3.0, 0.0));
        near(drawing.segment(1).unwrap().start_point(), p(0.0, 3.0_f64.sqrt() * up));
        assert!((drawing.segment(edge).unwrap().length() - 12.0_f64.sqrt()).abs() < 1e-9);
    }
}

#[test]
fn a_corner_is_not_joined() {
    let mut drawing = Drawing::default();
    shapes::line(&mut drawing, p(0.0, 0.0), p(10.0, 0.0)).unwrap();
    shapes::line(&mut drawing, p(10.0, 0.0), p(20.0, 1.0)).unwrap();
    assert_eq!(join(&mut drawing, 0, 1).unwrap_err().fault, Fault::Refused);
}

#[test]
fn split_and_join_go_there_and_back() {
    let mut drawing = Drawing::default();
    let curve = shapes::arc_by_centre(&mut drawing, p(0.0, 0.0), p(10.0, 0.0), p(0.0, 10.0)).unwrap();
    let Cut { pieces, gone } = split(&mut drawing, curve, p(20.0, 20.0)).unwrap();
    assert!(gone.is_empty() && pieces.len() == 2 && pieces[0] == curve);
    // Both pieces hang on the same new point.
    let shared = |drawing: &Drawing| {
        let [a, b] = [0, 1].map(|i| ends_of_curve(drawing, pieces[i]).unwrap().unwrap());
        a.into_iter().filter(|point| b.contains(point)).map(|point| drawing.points[point as usize]).collect::<Vec<_>>()
    };
    let between = p(50f64.sqrt(), 50f64.sqrt());
    assert!(shared(&drawing).iter().any(|&point| (point - between).length() < 1e-9));
    let gone = join(&mut drawing, pieces[0], pieces[1]).unwrap();
    assert!(gone.contains(&Entity::Curve(pieces[1] as usize)), "{gone:?}");
    let whole = drawing.segment(pieces[0]).unwrap();
    assert!((whole.length() - 5.0 * PI).abs() < 1e-9);
}

#[test]
fn copies_hang_together_like_the_originals() {
    let mut drawing = Drawing::default();
    shapes::rectangle(&mut drawing, p(0.0, 0.0), p(6.0, 4.0)).unwrap();
    let count = drawing.points.len();
    let what: Vec<Entity> = (0..4).map(Entity::Curve).collect();
    let copies = copy(&mut drawing, &what, &turning(p(0.0, 0.0), FRAC_PI_2)).unwrap();
    // The corner in the middle of the turn stays, so it has no copy.
    assert_eq!((copies.curves.len(), copies.points.len(), drawing.points.len()), (4, 3, count + 3));
    place(&mut drawing, &what, &scaling(p(0.0, 0.0), [2.0, 2.0])).unwrap();
    let length: f64 = (0..4).map(|curve| drawing.segment(curve).unwrap().length()).sum();
    assert!((length - 40.0).abs() < 1e-9);
}

#[test]
fn after_an_error_nothing_has_changed() {
    let (drawing, what, axis) = hook();
    let still = Row { direction: Vec3::X, count: 3, spacing: 0.0, symmetric: false };
    let even = Row { direction: Vec3::X, count: 4, spacing: 5.0, symmetric: true };
    type Change<'a> = (&'a str, Box<dyn Fn(&mut Drawing) -> num::Result<()> + 'a>);
    let changes: Vec<Change> = vec![
        (
            "round a corner far too wide",
            Box::new(|d| round_corner(d, (3, p(3.0, 5.0)), (1, p(8.0, 9.0)), 1e4).map(drop)),
        ),
        (
            "bevel by nothing",
            Box::new(|d| {
                bevel_corner(d, (0, p(0.0, 0.0)), (axis, p(20.0, -5.0)), Bevel::Distances(0.0, 1.0)).map(drop)
            }),
        ),
        (
            "bevel longer than the line",
            Box::new(|d| {
                bevel_corner(d, (0, p(0.0, 0.0)), (axis, p(20.0, -5.0)), Bevel::Distances(50.0, 1.0)).map(drop)
            }),
        ),
        ("trim a curve that is not there", Box::new(|d| trim(d, 99, p(0.0, 0.0)).map(drop))),
        ("break up a curve that is not there", Box::new(|d| break_up(d, 99).map(drop))),
        ("split at the end", Box::new(|d| split(d, 0, p(0.0, 0.0)).map(drop))),
        ("extend to nothing", Box::new(|d| extend(d, 1, p(8.0, 9.0)).map(drop))),
        ("extend a circle", Box::new(|d| extend(d, 3, p(8.0, 9.0)).map(drop))),
        ("extend backwards", Box::new(|d| extend_to(d, 1, p(8.0, 5.0)).map(drop))),
        ("join what does not meet", Box::new(|d| join(d, 0, axis).map(drop))),
        ("join with itself", Box::new(|d| join(d, 0, 0).map(drop))),
        ("scale by nothing", Box::new(|d| place(d, &what, &scaling(p(0.0, 0.0), [0.0, 1.0])).map(drop))),
        ("mirror at a circle", Box::new(|d| mirror(d, &what[..2], 3).map(drop))),
        ("mirror at itself", Box::new(|d| mirror(d, &[Entity::Curve(axis as usize)], axis).map(drop))),
        ("a row without a distance", Box::new(|d| pattern_rows(d, &what, &still, None, &[]).map(drop))),
        ("an even row to both sides", Box::new(|d| pattern_rows(d, &what, &even, None, &[]).map(drop))),
        (
            "around a point that is not there",
            Box::new(|d| pattern_around(d, &what, 999, 4, 2.0 * PI, false, &[]).map(drop)),
        ),
        ("around by no angle", Box::new(|d| pattern_around(d, &what, 0, 4, 0.0, false, &[]).map(drop))),
    ];
    for (name, change) in changes {
        let mut changed = drawing.clone();
        assert!(change(&mut changed).is_err(), "{name}: no error");
        assert_eq!(changed, drawing, "{name}: it changed the drawing");
    }
}

#[test]
fn circles_around_the_curves_of_centres_touch_both() {
    // From places on these curves the distances to both things are the same, or both to a side of the circle.
    let mut drawing = Drawing::default();
    shapes::circle(&mut drawing, p(0.0, 0.0), 10.0).unwrap();
    shapes::circle(&mut drawing, p(25.0, 4.0), 6.0).unwrap();
    shapes::circle(&mut drawing, p(2.0, 1.0), 4.0).unwrap();
    shapes::line(&mut drawing, p(-20.0, -14.0), p(20.0, -17.0)).unwrap();
    shapes::ellipse(&mut drawing, p(50.0, 0.0), p(8.0, 0.0), 3.0).unwrap();
    let curves: Vec<geom::Segment> = (0..5).map(|curve| drawing.segment(curve).unwrap()).collect();
    let demands: Vec<Demand> = curves[..4].iter().map(Demand::Touches).chain([Demand::Passes(p(3.0, 12.0))]).collect();
    // The radii with which a circle around a place touches.
    let radii = |demand: usize, at: Vec3| match demand {
        3 => vec![(curves[3].curve.point(curves[3].curve.nearest(at)) - at).length()],
        4 => vec![(p(3.0, 12.0) - at).length()],
        _ => {
            let geom::Curve::Circle { frame, radius } = curves[demand].curve else { panic!("no circle") };
            let far = (at - frame.origin).length();
            vec![(far - radius).abs(), far + radius]
        }
    };
    let mut kinds = 0;
    for a in 0..5 {
        for b in (0..5).filter(|b| *b != a) {
            for piece in centres(&demands[a], &demands[b], 40.0).unwrap() {
                kinds += 1;
                for step in 0..=16 {
                    let at = piece.curve.point(piece.start + (piece.end - piece.start) * step as f64 / 16.0);
                    let miss =
                        radii(a, at).into_iter().flat_map(|r| radii(b, at).into_iter().map(move |s| (r - s).abs()));
                    let miss = miss.fold(f64::INFINITY, f64::min);
                    assert!(miss < 1e-9, "{a} and {b}: {miss} mm at {at:?}");
                }
            }
        }
    }
    assert!(kinds > 20, "{kinds}");
    let fault = |a: &Demand, b: &Demand| centres(a, b, 40.0).unwrap_err().fault;
    assert_eq!(fault(&demands[0], &Demand::Touches(&curves[4])), Fault::Missing);
    assert_eq!(fault(&demands[0], &demands[0]), Fault::Refused);
    assert_eq!(fault(&demands[3], &demands[3]), Fault::Refused);
    assert_eq!(fault(&demands[0], &Demand::Radius(3.0)), Fault::Refused);
}
