// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Curves on a sketch, their areas and their dimensions.

use super::*;
use std::f64::consts::{FRAC_PI_2, PI};

fn at(x: f64, y: f64) -> Result<Point3D> {
    Point3D::create(x, y, 0.0)
}

fn is_near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} is not {b}");
}

fn plane(root: &Component) -> Result<Sketch> {
    root.sketches()?.add(&root.x_y_construction_plane()?, None)
}

fn fitted(sketch: &Sketch, places: &[[f64; 3]]) -> Result<SketchFittedSpline> {
    let points = ObjectCollection::create()?;
    for &[x, y, z] in places {
        points.add(&Point3D::create(x, y, z)?)?;
    }
    sketch.sketch_curves()?.sketch_fitted_splines()?.add(&points)
}

/// The curve depends on the size of the drawing, so centimetres must not be taken for millimetres. The areas come from
/// another program for the same curve, which was given the same points in millimetres.
#[test]
fn a_fitted_spline_is_drawn_in_millimetres() -> Result<()> {
    let area = |sketch: &Sketch| {
        assert_eq!(sketch.profiles()?.count()?, 1);
        sketch.profiles()?.item(0)?.area_properties(CalculationAccuracy::MediumCalculationAccuracy)?.area()
    };
    let (app, root) = empty()?;
    let around = plane(&root)?;
    let places = [[0.0, 0.0, 0.0], [1.0, -0.4, 0.0], [3.0, 0.0, 0.0], [2.0, 0.9, 0.0], [0.7, 0.8, 0.0]];
    fitted(&around, &places)?.set_is_closed(true)?;
    is_near(area(&around)?, 3.226_506_713_191_999);
    let arch = plane(&root)?;
    fitted(&arch, &[[0.0, 0.0, 0.0], [0.5, 0.8, 0.0], [1.4, 1.0, 0.0], [3.0, 0.0, 0.0]])?;
    arch.sketch_curves()?.sketch_lines()?.add_by_two_points(&at(3.0, 0.0)?, &at(0.0, 0.0)?)?;
    is_near(area(&arch)?, 2.098_859_879_990_419);
    assert_eq!(app.report()?.assumed, ["a fitted spline through few points"]);
    Ok(())
}

#[test]
fn what_is_assumed_about_a_fitted_spline_is_said() -> Result<()> {
    let assumed = |work: &dyn Fn(&Sketch) -> Result<()>| {
        let (app, root) = empty()?;
        work(&plane(&root)?)?;
        let report = app.report()?;
        assert_eq!(report.missing, [""; 0]);
        Ok::<_, Error>(report.assumed)
    };
    let many = |lift: f64| (0..32).map(move |i| f64::from(i)).map(move |t| [t, (0.3 * t).sin(), lift * t * t]);
    let level: Vec<_> = many(0.0).collect();
    assert_eq!(assumed(&|sketch| fitted(sketch, &level).map(drop))?, [""; 0]);
    let slanting: Vec<_> = level.iter().map(|&[x, y, _]| [x, y, 0.5 * x + 0.2 * y + 1.0]).collect();
    assert_eq!(assumed(&|sketch| fitted(sketch, &slanting).map(drop))?, [""; 0], "any plane will do");
    let bent: Vec<_> = many(0.01).collect();
    assert_eq!(
        assumed(&|sketch| fitted(sketch, &bent).map(drop))?,
        ["a fitted spline whose points do not lie in one plane"]
    );
    assert_eq!(
        assumed(&|sketch| fitted(sketch, &[[0.0; 3], [1.0, 2.0, 3.0]]).map(drop))?,
        ["a fitted spline through two points"]
    );
    let bound = assumed(&|sketch| {
        let line = sketch.sketch_curves()?.sketch_lines()?.add_by_two_points(&at(-1.0, -1.0)?, &at(0.0, 0.0)?)?;
        let points = ObjectCollection::create()?;
        points.add(&line.end_sketch_point()?)?;
        for (x, y) in [(1.0, 0.5), (2.0, 0.0)] {
            points.add(&at(x, y)?)?;
        }
        let curve = sketch.sketch_curves()?.sketch_fitted_splines()?.add(&points)?;
        sketch.geometric_constraints()?.add_tangent(&curve, &line).map(drop)
    })?;
    let speed = "the speed of a fitted spline at an end that a tangent binds, taken from a single curve of Fusion's";
    assert_eq!(bound, ["a fitted spline through few points", speed]);
    Ok(())
}

/// Every sketch has a point at 0,0 from the start. It is no point of a curve, it is fixed, and what is measured from it
/// moves on the other side.
#[test]
fn a_sketch_begins_with_its_origin() -> Result<()> {
    let (_, root) = empty()?;
    let sketch = plane(&root)?;
    let origin = sketch.origin_point()?;
    assert_eq!((xyz(&origin.geometry()?)?, sketch.sketch_curves()?.count()?), ([0.0; 3], 0));
    assert!(origin.is_fixed()? && sketch.is_fully_constrained()?);
    assert_eq!((sketch.sketch_points()?.count()?, sketch.sketch_points()?.item(0)?), (1, origin.clone()));
    let circle = sketch.sketch_curves()?.sketch_circles()?.add_by_center_radius(&at(3.0, 4.0)?, 1.0)?;
    let centre = circle.center_sketch_point()?;
    let along = DimensionOrientations::AlignedDimensionOrientation;
    let dimension =
        sketch.sketch_dimensions()?.add_distance_dimension(&origin, &centre, along, &at(1.0, 1.0)?, true)?;
    dimension.parameter()?.set_value(10.0)?;
    let [x, y, _] = xyz(&centre.geometry()?)?;
    is_near(x.hypot(y), 10.0);
    sketch.geometric_constraints()?.add_vertical_points(&origin, &centre)?;
    let [x, y, _] = xyz(&centre.geometry()?)?;
    is_near(x, 0.0);
    is_near(y.abs(), 10.0);
    assert!(sketch.origin_point()? == origin && xyz(&origin.geometry()?)? == [0.0; 3]);

    // A line may begin on it. It stays where it is when the corner is rounded.
    let lines = sketch.sketch_curves()?.sketch_lines()?;
    let first = lines.add_by_two_points(&origin, &at(2.0, 0.0)?)?;
    let second = lines.add_by_two_points(&origin, &at(0.0, 2.0)?)?;
    assert_eq!(first.start_sketch_point()?, origin);
    let zero = at(0.0, 0.0)?;
    let arcs = sketch.sketch_curves()?.sketch_arcs()?;
    arcs.add_fillet(&first, &zero, &second, &zero, 0.5)?;
    assert_eq!((arcs.count()?, xyz(&origin.geometry()?)?), (1, [0.0; 3]));
    is_near(first.start_sketch_point()?.geometry()?.x()?, 0.5);
    Ok(())
}

/// Two lines and a quarter of a circle: the arc begins on the point of a line and is drawn against the clock's hands
/// or with them, but its own ends are always in counter-clockwise order.
#[test]
fn an_arc_by_its_sweep() -> Result<()> {
    let (_, root) = empty()?;
    let sketch = plane(&root)?;
    let curves = sketch.sketch_curves()?;
    let bottom = curves.sketch_lines()?.add_by_two_points(&at(0.0, 0.0)?, &at(2.0, 0.0)?)?;
    let (corner, tip) = (bottom.start_sketch_point()?, bottom.end_sketch_point()?);
    let arc = curves.sketch_arcs()?.add_by_center_start_sweep(&corner, &tip, FRAC_PI_2)?;
    curves.sketch_lines()?.add_by_two_points(&arc.end_sketch_point()?, &corner)?;
    assert_eq!((arc.center_sketch_point()?, arc.start_sketch_point()?), (corner.clone(), tip.clone()));
    is_near(sketch.profiles()?.item(0)?.area_properties(CalculationAccuracy::HighCalculationAccuracy)?.area()?, PI);

    let back = curves.sketch_arcs()?.add_by_center_start_sweep(&corner, &tip, -FRAC_PI_2)?;
    assert_eq!(back.end_sketch_point()?, tip);
    let from = back.start_sketch_point()?.geometry()?;
    is_near(from.x()?, 0.0);
    is_near(from.y()?, -2.0);
    let geometry = back.geometry()?;
    is_near(geometry.radius()?, 2.0);
    assert_eq!((curves.count()?, curves.sketch_arcs()?.count()?), (4, 2));
    assert!(SketchArc::cast(&curves.item(1)?).is_some() && SketchLine::cast(&curves.item(2)?).is_some());
    Ok(())
}

/// Through (5,0), (4,3) and (0,5), on the circle of radius 5 about the origin, both ways round.
#[test]
fn an_arc_through_three_points() -> Result<()> {
    let (_, root) = empty()?;
    let arcs = plane(&root)?.sketch_curves()?.sketch_arcs()?;
    for (start, end) in [(at(5.0, 0.0)?, at(0.0, 5.0)?), (at(0.0, 5.0)?, at(5.0, 0.0)?)] {
        let arc = arcs.add_by_three_points(&start, &at(4.0, 3.0)?, &end)?;
        let (centre, first) = (arc.center_sketch_point()?.geometry()?, arc.start_sketch_point()?.geometry()?);
        is_near(centre.x()?, 0.0);
        is_near(centre.y()?, 0.0);
        is_near(first.x()?, 5.0);
    }
    let straight = arcs.add_by_three_points(&at(0.0, 0.0)?, &at(1.0, 1.0)?, &at(2.0, 2.0)?).unwrap_err();
    assert_eq!((straight.fault, arcs.count()?), (Fault::Refused, 2));
    Ok(())
}

/// A quarter of a circle of radius 1 cm that rises out of the plane of its sketch. Fusion's definition of an arc says
/// that its geometry is in the axes of the sketch.
#[test]
fn an_arc_in_space() -> Result<()> {
    let (_, root) = empty()?;
    let sketch = plane(&root)?;
    let curves = sketch.sketch_curves()?;
    let (arcs, lines, half) = (curves.sketch_arcs()?, curves.sketch_lines()?, 0.5f64.sqrt());
    let ends = [Point3D::create(3.0, 2.0, 0.0)?, Point3D::create(2.0, 2.0, 1.0)?];
    let arc = arcs.add_by_three_points(&ends[0], &Point3D::create(2.0 + half, 2.0, half)?, &ends[1])?;
    let geometry = arc.geometry()?;
    let near = |point: Point3D, wanted: [f64; 3]| -> Result<()> {
        xyz(&point)?.into_iter().zip(wanted).for_each(|(a, b)| is_near(a, b));
        Ok(())
    };
    near(geometry.center()?, [2.0, 2.0, 0.0])?;
    near(geometry.start_point()?, [3.0, 2.0, 0.0])?;
    near(geometry.end_point()?, [2.0, 2.0, 1.0])?;
    is_near(geometry.radius()?, 1.0);
    is_near(geometry.end_angle()? - geometry.start_angle()?, FRAC_PI_2);
    near(arc.start_sketch_point()?.geometry()?, [3.0, 2.0, 0.0])?;
    near(arc.end_sketch_point()?.geometry()?, [2.0, 2.0, 1.0])?;
    assert_eq!(arc.center_sketch_point().unwrap_err().fault, Fault::Missing);
    arc.set_is_fixed(true)?;

    // Closed by two lines in space it borders a quarter of a disc in its own plane.
    let corner = lines.add_by_two_points(&arc.end_sketch_point()?, &at(2.0, 2.0)?)?.end_sketch_point()?;
    lines.add_by_two_points(&corner, &arc.start_sketch_point()?)?;
    assert_eq!((curves.count()?, arcs.count()?, sketch.profiles()?.count()?), (3, 1, 1));
    let area = sketch.profiles()?.item(0)?.area_properties(CalculationAccuracy::LowCalculationAccuracy)?;
    is_near(area.area()?, FRAC_PI_2 / 2.0);
    let straight = [[0.0; 3], [1.0; 3], [2.0; 3]].map(|[x, y, z]| Point3D::create(x, y, z));
    let [a, b, c] = straight;
    assert_eq!(arcs.add_by_three_points(&a?, &b?, &c?).unwrap_err().fault, Fault::Refused);
    Ok(())
}

/// Points that were worked out in the axes of a sketch are off its plane by their last digits. Their arc is one of the
/// plane, against the clock's hands like all others, and borders an area: half a disc of radius 5 cm.
#[test]
fn an_arc_that_is_level_but_for_rounding() -> Result<()> {
    let (_, root) = empty()?;
    let sketch = plane(&root)?;
    let curves = sketch.sketch_curves()?;
    let points = [(0.0, 5.0, 3e-17), (-5.0, 0.0, -2e-16), (0.0, -5.0, 1e-16)];
    let [start, through, end] = points.map(|(x, y, z)| Point3D::create(x, y, z));
    let arc = curves.sketch_arcs()?.add_by_three_points(&end?, &through?, &start?)?;
    is_near(arc.start_sketch_point()?.geometry()?.y()?, 5.0);
    is_near(arc.center_sketch_point()?.geometry()?.y()?, 0.0);
    curves.sketch_lines()?.add_by_two_points(&arc.end_sketch_point()?, &arc.start_sketch_point()?)?;
    let centre = Point3D::create(20.0, 0.0, 1e-16)?;
    curves.sketch_arcs()?.add_by_center_start_sweep(&centre, &at(21.0, 0.0)?, PI)?;
    assert_eq!(sketch.profiles()?.count()?, 1);
    let area = sketch.profiles()?.item(0)?.area_properties(CalculationAccuracy::HighCalculationAccuracy)?.area()?;
    is_near(area, 12.5 * PI);
    let high = curves.sketch_arcs()?.add_by_center_start_sweep(&at(0.0, 0.0)?, &Point3D::create(1.0, 0.0, 1.0)?, PI);
    assert_eq!(high.unwrap_err().fault, Fault::Missing);
    Ok(())
}

/// What Fusion's definition of an arc says: the angles are measured from the reference vector, by the right hand around
/// the normal. The arcs are one of a sketch and the edges of a half disc, some of which run the other way.
#[test]
fn an_arc_goes_by_the_right_hand_around_its_normal() -> Result<()> {
    let (_, root) = empty()?;
    let sketch = plane(&root)?;
    let drawn = sketch.sketch_curves()?.sketch_arcs()?.add_by_center_start_sweep(&at(1.0, 2.0)?, &at(1.0, 5.0)?, PI)?;
    let [one, other] = [drawn.start_sketch_point()?, drawn.end_sketch_point()?];
    sketch.sketch_curves()?.sketch_lines()?.add_by_two_points(&other, &one)?;
    let body = extrude(&root, &sketch.profiles()?.item(0)?, 1.0, NewBodyFeatureOperation, None)?.bodies()?.item(0)?;
    let edges = body.edges()?.all()?.into_iter().map(|edge| edge.geometry()).collect::<Result<Vec<_>>>()?;
    let mut arcs: Vec<Arc3D> = edges.iter().filter_map(Arc3D::cast).collect();
    assert_eq!(arcs.len(), 2);
    arcs.push(drawn.geometry()?);
    for arc in arcs {
        let (n, x) = (arc.normal()?.as_array()?, arc.reference_vector()?.as_array()?);
        let y = [n[1] * x[2] - n[2] * x[1], n[2] * x[0] - n[0] * x[2], n[0] * x[1] - n[1] * x[0]];
        let (centre, start, end) = (xyz(&arc.center()?)?, arc.start_angle()?, arc.end_angle()?);
        is_near(end - start, PI);
        for (angle, point) in [(start, arc.start_point()?), (end, arc.end_point()?)] {
            for (i, along) in xyz(&point)?.into_iter().enumerate() {
                is_near(along, centre[i] + 3.0 * (x[i] * angle.cos() + y[i] * angle.sin()));
            }
        }
    }
    Ok(())
}

/// A rectangle of 4 by 3 cm, each line drawn from its own points as the designs do it, with four corners of 0.5 cm.
#[test]
fn a_rectangle_with_round_corners() -> Result<()> {
    let (_, root) = empty()?;
    let sketch = plane(&root)?;
    let (lines, arcs) = (sketch.sketch_curves()?.sketch_lines()?, sketch.sketch_curves()?.sketch_arcs()?);
    let corners = [(0.0, 0.0), (4.0, 0.0), (4.0, 3.0), (0.0, 3.0)];
    let mut sides = Vec::new();
    for i in 0..4 {
        let (from, to) = (corners[i], corners[(i + 1) % 4]);
        sides.push(lines.add_by_two_points(&at(from.0, from.1)?, &at(to.0, to.1)?)?);
    }
    for i in 0..4 {
        let next = (i + 1) % 4;
        let corner = at(corners[next].0, corners[next].1)?;
        let arc = arcs.add_fillet(&sides[i], &corner, &sides[next], &corner, 0.5)?;
        is_near(arc.geometry()?.radius()?, 0.5);
    }
    let first = arcs.item(0)?;
    is_near(first.center_sketch_point()?.geometry()?.x()?, 3.5);
    is_near(first.center_sketch_point()?.geometry()?.y()?, 0.5);
    // The lower side ends where the first arc begins, in one point of the sketch.
    assert_eq!(sides[0].end_sketch_point()?, first.start_sketch_point()?);
    assert_eq!((lines.count()?, arcs.count()?, sketch.profiles()?.count()?), (4, 4, 1));
    let area = sketch.profiles()?.item(0)?.area_properties(CalculationAccuracy::HighCalculationAccuracy)?.area()?;
    is_near(area, 12.0 - (4.0 - PI) * 0.25);
    let error = arcs.add_fillet(&sides[0], &at(0.5, 0.0)?, &sides[2], &at(0.5, 3.0)?, 0.1).unwrap_err();
    assert_eq!((error.fault, arcs.count()?), (Fault::Refused, 4));
    Ok(())
}

/// The arc stays tangent to both lines when its radius changes, which is assumed for Fusion.
#[test]
fn a_round_corner_stays_tangent() -> Result<()> {
    let (_, root) = empty()?;
    let sketch = plane(&root)?;
    let corner = at(4.0, 0.0)?;
    let lines = sketch.sketch_curves()?.sketch_lines()?;
    let first = lines.add_by_two_points(&at(0.0, 0.0)?, &corner)?;
    let second = lines.add_by_two_points(&corner, &at(6.0, 3.0)?)?;
    let arc = sketch.sketch_curves()?.sketch_arcs()?.add_fillet(&first, &corner, &second, &corner, 0.5)?;
    let dimension = sketch.sketch_dimensions()?.add_radial_dimension(&arc, &at(3.0, 1.0)?, true)?;
    dimension.parameter()?.set_value(0.8)?;
    is_near(arc.geometry()?.radius()?, 0.8);
    let [x, y, _] = xyz(&arc.center_sketch_point()?.geometry()?)?;
    for line in [first, second] {
        let [a, b, _] = xyz(&line.start_sketch_point()?.geometry()?)?;
        let [c, d, _] = xyz(&line.end_sketch_point()?.geometry()?)?;
        let away = ((c - a) * (y - b) - (d - b) * (x - a)).abs() / (c - a).hypot(d - b);
        assert!((away - 0.8).abs() < 1e-7, "the centre is {away} cm from the line");
    }
    Ok(())
}

/// The bottom of a bin: a rectangle of 4 by 3 cm with its sizes from corner to corner, 1 and 2 cm from the
/// origin, whose corners are rounded afterwards. The corners stay as points, and the arcs move with them.
#[test]
fn a_measured_rectangle_is_rounded() -> Result<()> {
    let (app, root) = empty()?;
    let sketch = plane(&root)?;
    let (lines, arcs) = (sketch.sketch_curves()?.sketch_lines()?, sketch.sketch_curves()?.sketch_arcs()?);
    let sides = lines.add_two_point_rectangle(&at(1.0, 2.0)?, &at(5.0, 5.0)?)?.all()?;
    let (rules, sizes) = (sketch.geometric_constraints()?, sketch.sketch_dimensions()?);
    for i in [0, 2] {
        rules.add_horizontal(&sides[i])?;
        rules.add_vertical(&sides[i + 1])?;
    }
    let origin = sketch.origin_point()?;
    let (across, up) =
        (DimensionOrientations::HorizontalDimensionOrientation, DimensionOrientations::VerticalDimensionOrientation);
    let measure = |from: &SketchPoint, to: &SketchPoint, way| {
        sizes.add_distance_dimension(from, to, way, &from.geometry()?, true)
    };
    let corners = [sides[0].start_sketch_point()?, sides[1].start_sketch_point()?, sides[2].start_sketch_point()?];
    let left = measure(&origin, &corners[0], across)?;
    measure(&origin, &corners[0], up)?;
    let width = measure(&corners[0], &corners[1], across)?;
    measure(&corners[1], &corners[2], up)?;
    for i in 0..4 {
        let (side, next) = (&sides[i], &sides[(i + 1) % 4]);
        let (from, to) = (side.end_sketch_point()?.geometry()?, next.start_sketch_point()?.geometry()?);
        arcs.add_fillet(side, &from, next, &to, 0.5)?;
    }
    let ends = |side: &SketchLine| -> Result<[f64; 4]> {
        let [a, b, _] = xyz(&side.start_sketch_point()?.geometry()?)?;
        let [c, d, _] = xyz(&side.end_sketch_point()?.geometry()?)?;
        Ok([a, b, c, d].map(|value| (value * 1e7).round() / 1e7 + 0.0))
    };
    let places = || sides.iter().map(ends).collect::<Result<Vec<_>>>();
    let rounded = [[1.5, 2.0, 4.5, 2.0], [5.0, 2.5, 5.0, 4.5], [4.5, 5.0, 1.5, 5.0], [1.0, 4.5, 1.0, 2.5]];
    assert_eq!(places()?, rounded);
    let place = |point: &SketchPoint| xyz(&point.geometry()?);
    assert_eq!([place(&corners[0])?, place(&corners[2])?], [[1.0, 2.0, 0.0], [5.0, 5.0, 0.0]]);
    let area = |sketch: &Sketch| {
        let profiles = sketch.profiles()?;
        assert_eq!(profiles.count()?, 1);
        profiles.item(0)?.area_properties(CalculationAccuracy::HighCalculationAccuracy)?.area()
    };
    is_near(area(&sketch)?, 12.0 - (4.0 - PI) * 0.25);

    // Only the radii are free, so they are held before a size changes.
    let round = (0..4).map(|i| arcs.item(i)).collect::<Result<Vec<_>>>()?;
    for pair in round.windows(2) {
        rules.add_equal(&pair[0], &pair[1])?;
    }
    sizes.add_radial_dimension(&round[0], &at(4.9, 2.1)?, true)?;
    width.parameter()?.set_value(6.0)?;
    left.parameter()?.set_value(2.0)?;
    let moved = [[2.5, 2.0, 7.5, 2.0], [8.0, 2.5, 8.0, 4.5], [7.5, 5.0, 2.5, 5.0], [2.0, 4.5, 2.0, 2.5]];
    assert_eq!(places()?, moved);
    is_near(area(&sketch)?, 18.0 - (4.0 - PI) * 0.25);
    assert_eq!(app.report()?.assumed, ["the corner of a sketch that a rule names stays as a point when it is rounded"]);
    Ok(())
}

/// The ends of two sides are held on each other: both stay in the corner, and only the sides are shorter.
#[test]
fn a_corner_that_a_rule_holds_stays_as_a_point() -> Result<()> {
    let (_, root) = empty()?;
    let sketch = plane(&root)?;
    let (lines, arcs) = (sketch.sketch_curves()?.sketch_lines()?, sketch.sketch_curves()?.sketch_arcs()?);
    let corner = at(2.0, 0.0)?;
    let first = lines.add_by_two_points(&at(0.0, 0.0)?, &corner)?;
    let second = lines.add_by_two_points(&corner, &at(2.0, 2.0)?)?;
    let rules = sketch.geometric_constraints()?;
    let start = second.start_sketch_point()?;
    rules.add_coincident(&first.end_sketch_point()?, &start)?;
    let end = first.end_sketch_point()?;
    arcs.add_fillet(&first, &corner, &second, &corner, 0.5)?;
    assert_eq!([xyz(&end.geometry()?)?, xyz(&start.geometry()?)?], [[2.0, 0.0, 0.0]; 2]);
    is_near(first.end_sketch_point()?.geometry()?.x()?, 1.5);
    is_near(second.start_sketch_point()?.geometry()?.y()?, 0.5);

    // A side that is as long as another one, which nothing shortens: how Fusion helps itself is not known.
    let third = lines.add_by_two_points(&at(2.0, 2.0)?, &at(3.0, 2.0)?)?;
    let same = lines.add_by_two_points(&at(0.0, 5.0)?, &at(1.0, 5.0)?)?;
    rules.add_equal(&third, &same)?;
    let corner = at(2.0, 2.0)?;
    let error = arcs.add_fillet(&second, &corner, &third, &corner, 0.2).unwrap_err();
    assert_eq!((error.fault, arcs.count()?), (Fault::Missing, 1));
    Ok(())
}

/// A ring and the disc in it. The smaller area comes first, which is only assumed for Fusion.
#[test]
fn areas_of_two_circles() -> Result<()> {
    let (_, root) = empty()?;
    let sketch = plane(&root)?;
    let circles = sketch.sketch_curves()?.sketch_circles()?;
    let outer = circles.add_by_center_radius(&at(1.0, 0.0)?, 3.0)?;
    // Both hang on one centre point.
    circles.add_by_center_radius(&outer.center_sketch_point()?, 1.0)?;
    is_near(outer.area()?, 9.0 * PI);
    is_near(outer.geometry()?.radius()?, 3.0);
    let space = outer.bounding_box()?;
    is_near(space.min_point()?.x()?, -2.0);
    is_near(space.max_point()?.y()?, 3.0);
    let mut areas = Vec::new();
    for profile in sketch.profiles()?.all()? {
        let properties = profile.area_properties(CalculationAccuracy::LowCalculationAccuracy)?;
        is_near(properties.centroid()?.x()?, 1.0);
        areas.push((properties.area()? / PI, profile.profile_loops()?.count()?));
    }
    is_near(areas[0].0, 1.0);
    is_near(areas[1].0, 8.0);
    assert_eq!((areas[0].1, areas[1].1, areas.len()), (1, 2, 2));
    assert_eq!(circles.add_by_center_radius(&at(0.0, 0.0)?, 0.0).unwrap_err().fault, Fault::Refused);
    Ok(())
}

/// The centre of an area is told in the coordinates of the component.
#[test]
fn the_centre_of_an_area_on_another_plane() -> Result<()> {
    let (_, root) = empty()?;
    let sketch = root.sketches()?.add(&root.x_z_construction_plane()?, None)?;
    sketch.sketch_curves()?.sketch_circles()?.add_by_center_radius(&at(1.0, 2.0)?, 1.0)?;
    let area = sketch.profiles()?.item(0)?.area_properties(CalculationAccuracy::LowCalculationAccuracy)?;
    for (got, expected) in xyz(&area.centroid()?)?.into_iter().zip([1.0, 0.0, -2.0]) {
        is_near(got, expected);
    }
    Ok(())
}

/// The third point may lie anywhere on the ellipse, and the axis that is given first may be the shorter one.
#[test]
fn an_ellipse_passes_through_its_third_point() -> Result<()> {
    let (app, root) = empty()?;
    let sketch = plane(&root)?;
    let ellipses = sketch.sketch_curves()?.sketch_ellipses()?;
    let (centre, end) = (at(1.0, 2.0)?, at(4.0, 6.0)?);
    // 5 cm along (0.6, 0.8), and 2 cm across it. The third point stands at 60 degrees of the ellipse
    let (along, across) = (5.0 * 0.5, 2.0 * 0.75_f64.sqrt());
    let third = at(1.0 + 0.6 * along - 0.8 * across, 2.0 + 0.8 * along + 0.6 * across)?;
    let ellipse = ellipses.add(&centre, &end, &third)?;
    is_near(ellipse.major_axis_radius()?, 5.0);
    is_near(ellipse.minor_axis_radius()?, 2.0);
    let axis = ellipse.major_axis()?;
    (is_near(axis.x()?, 0.6), is_near(axis.y()?, 0.8));
    let middle = ellipse.center_sketch_point()?;
    assert_eq!(xyz(&middle.geometry()?)?, [1.0, 2.0, 0.0]);

    let upright = ellipses.add(&middle, &at(2.0, 2.0)?, &at(1.0, 5.0)?)?;
    is_near(upright.geometry()?.major_radius()?, 3.0);
    is_near(upright.geometry()?.minor_radius()?, 1.0);
    is_near(upright.geometry()?.major_axis()?.y()?.abs(), 1.0);
    assert_eq!(upright.center_sketch_point()?, middle, "a point of the sketch is shared");
    assert_eq!((ellipses.count()?, ellipses.item(1)?), (2, upright));
    assert_eq!(app.report()?.missing, [""; 0]);
    Ok(())
}

/// Two about one centre: a disc and a ring, as wide as the circles of the same measure times the ratio of the axes.
#[test]
fn areas_of_two_ellipses() -> Result<()> {
    let (_app, root) = empty()?;
    let sketch = plane(&root)?;
    let ellipses = sketch.sketch_curves()?.sketch_ellipses()?;
    for [wide, high] in [[3.4, 1.25], [2.6, 0.65]] {
        let ellipse = ellipses.add(&at(0.0, -1.0)?, &at(wide, -1.0)?, &at(0.0, high - 1.0)?)?;
        ellipse.set_is_fixed(true)?;
        assert!(ellipse.is_fixed()?);
    }
    let mut areas = Vec::new();
    for profile in sketch.profiles()?.all()? {
        let area = profile.area_properties(CalculationAccuracy::HighCalculationAccuracy)?.area()?;
        areas.push((profile.profile_loops()?.count()?, area));
    }
    areas.sort_by_key(|(loops, _)| *loops);
    let [(1, disc), (2, ring)] = areas[..] else { panic!("{areas:?}") };
    is_near(disc, PI * 2.6 * 0.65);
    is_near(ring, PI * (3.4 * 1.25 - 2.6 * 0.65));
    Ok(())
}

#[test]
fn points_that_define_no_ellipse_are_refused() -> Result<()> {
    let (_app, root) = empty()?;
    let ellipses = plane(&root)?.sketch_curves()?.sketch_ellipses()?;
    let centre = at(1.0, 1.0)?;
    let on_the_axis = [[3.0, 1.0], [2.0, 1.0]];
    let too_far = [[3.0, 1.5], [-2.0, 2.0]];
    for [x, y] in on_the_axis.into_iter().chain(too_far) {
        assert_eq!(ellipses.add(&centre, &at(3.0, 1.0)?, &at(x, y)?).unwrap_err().fault, Fault::Refused, "{x} {y}");
    }
    let no_axis = ellipses.add(&centre, &centre, &at(1.0, 2.0)?);
    assert_eq!(no_axis.unwrap_err().fault, Fault::Refused);
    assert_eq!(ellipses.count()?, 0);
    Ok(())
}

#[test]
fn a_dimension_drives_its_circle() -> Result<()> {
    let (_, root) = empty()?;
    let sizes = root.parent_design()?.user_parameters()?;
    sizes.add("opening", &ValueInput::create_by_string("30 mm")?, "mm", "")?;
    let sketch = plane(&root)?;
    let circle = sketch.sketch_curves()?.sketch_circles()?.add_by_center_radius(&at(0.0, 0.0)?, 1.0)?;
    let dimension = sketch.sketch_dimensions()?.add_diameter_dimension(&circle, &at(2.0, 2.0)?, true)?;
    let parameter = dimension.parameter()?;
    is_near(parameter.value()?, 2.0);
    parameter.set_expression("opening - 2 * 1 mm")?;
    is_near(parameter.value()?, 2.8);
    is_near(circle.radius()?, 1.4);
    Ok(())
}

/// In centimetres. A line answers with the distance of its two ends, also after a dimension or a constraint moved them.
#[test]
fn a_curve_is_as_long_as_it_lies_now() -> Result<()> {
    let (_, root) = empty()?;
    let sketch = plane(&root)?;
    let (curves, origin) = (sketch.sketch_curves()?, sketch.origin_point()?);
    let line = curves.sketch_lines()?.add_by_two_points(&origin, &at(3.0, 4.0)?)?;
    is_near(line.length()?, 5.0);
    let end = line.end_sketch_point()?;
    let along = DimensionOrientations::AlignedDimensionOrientation;
    let dimension = sketch.sketch_dimensions()?.add_distance_dimension(&origin, &end, along, &at(1.0, 1.0)?, true)?;
    dimension.parameter()?.set_value(2.54)?;
    is_near(line.length()?, 2.54);
    let other = curves.sketch_lines()?.add_by_two_points(&at(6.0, 1.0)?, &at(7.0, 1.0)?)?;
    is_near(other.length()?, 1.0);
    sketch.geometric_constraints()?.add_equal(&line, &other)?;
    is_near(line.length()?, 2.54);
    is_near(other.length()?, 2.54);
    let [from, to] = [xyz(&other.start_sketch_point()?.geometry()?)?, xyz(&other.end_sketch_point()?.geometry()?)?];
    is_near((to[0] - from[0]).hypot(to[1] - from[1]), 2.54);

    // Every other curve has it from the same class
    let circle = curves.sketch_circles()?.add_by_center_radius(&at(20.0, 0.0)?, 2.0)?;
    is_near(circle.length()?, 4.0 * PI);
    let arc = curves.sketch_arcs()?.add_by_center_start_sweep(&at(30.0, 0.0)?, &at(33.0, 0.0)?, FRAC_PI_2)?;
    is_near(arc.length()?, 1.5 * PI);
    let round = curves.sketch_ellipses()?.add(&at(40.0, 0.0)?, &at(42.0, 0.0)?, &at(40.0, 1.0)?)?;
    is_near(round.length()?, 9.688_448_220_547_675);
    assert!(circle.delete_me()?);
    assert_eq!(circle.length().unwrap_err().fault, Fault::Refused);
    Ok(())
}

/// Two circles, the second one as wide as the first by its formula, and a body from the second one.
fn a_body_with_a_formula(root: &Component) -> Result<(ModelParameter, SketchCircle, SketchCircle)> {
    let mut made = Vec::new();
    for _ in 0..2 {
        let sketch = plane(root)?;
        let circle = sketch.sketch_curves()?.sketch_circles()?.add_by_center_radius(&at(0.0, 0.0)?, 1.0)?;
        let dimension = sketch.sketch_dimensions()?.add_diameter_dimension(&circle, &at(2.0, 2.0)?, true)?;
        made.push((sketch, circle, dimension.parameter()?));
    }
    let [(_, first, width), (sketch, second, follower)] = &made[..] else { panic!("two sketches were made") };
    follower.set_expression("d1")?;
    width.set_value(3.0)?;
    is_near(second.radius()?, 1.5);
    let features = root.features()?.extrude_features()?;
    let profile = sketch.profiles()?.item(0)?;
    features.add_simple(&profile, &ValueInput::create_by_real(1.0)?, FeatureOperations::NewBodyFeatureOperation)?;
    Ok((width.clone(), first.clone(), second.clone()))
}

/// Fusion would build the body again. Here nothing moves, and the model hears of it.
#[test]
fn a_parameter_that_something_was_built_with_does_not_change() -> Result<()> {
    let (_, root) = empty()?;
    let (width, first, second) = a_body_with_a_formula(&root)?;
    let error = width.set_value(4.0).unwrap_err();
    assert_eq!(error.fault, Fault::Missing);
    is_near(width.value()?, 3.0);
    is_near(first.radius()?, 1.5);
    is_near(second.radius()?, 1.5);
    // The same value changes nothing.
    width.set_value(3.0)?;
    // A sketch that came later is free.
    let sketch = plane(&root)?;
    let circle = sketch.sketch_curves()?.sketch_circles()?.add_by_center_radius(&at(0.0, 0.0)?, 1.0)?;
    let own = sketch.sketch_dimensions()?.add_radial_dimension(&circle, &at(2.0, 2.0)?, true)?;
    own.parameter()?.set_expression("d1 / 3")?;
    is_near(circle.radius()?, 1.0);
    own.parameter()?.set_value(2.0)?;
    is_near(circle.radius()?, 2.0);
    Ok(())
}

#[test]
fn points_of_another_sketch_are_refused() -> Result<()> {
    let (_, root) = empty()?;
    let (first, second) = (plane(&root)?, plane(&root)?);
    let point = first.sketch_points()?.add(&at(1.0, 1.0)?)?;
    let circles = second.sketch_curves()?.sketch_circles()?;
    let error = circles.add_by_center_radius(&point, 1.0).unwrap_err();
    assert_eq!(error.text, "a curve cannot hang on a point of another sketch");
    assert_eq!(circles.count()?, 0);
    Ok(())
}

/// A frame of 4 x 3 cm that is 0.5 cm wide, once with the distance as it is and once with the other sign.
#[test]
fn a_frame_from_an_offset() -> Result<()> {
    let (_, root) = empty()?;
    for (direction, distance) in [(at(2.0, 1.0)?, 0.5), (at(-9.0, 1.0)?, -0.5)] {
        let sketch = plane(&root)?;
        let lines = sketch.sketch_curves()?.sketch_lines()?;
        lines.add_two_point_rectangle(&at(0.0, 0.0)?, &at(4.0, 3.0)?)?;
        let new = sketch.offset(&all_of(&lines.all()?)?, &direction, distance)?;
        assert_eq!((new.count()?, lines.count()?), (4, 8));
        for line in new.all()? {
            let bounds = SketchLine::cast(&line).expect("a line").bounding_box()?;
            let ([left, bottom, _], [right, top, _]) = (xyz(&bounds.min_point()?)?, xyz(&bounds.max_point()?)?);
            assert!(left > 0.4 && bottom > 0.4 && right < 3.6 && top < 2.6);
        }
        let sizes: Vec<f64> = sketch
            .profiles()?
            .all()?
            .iter()
            .map(|p| p.area_properties(CalculationAccuracy::HighCalculationAccuracy)?.area())
            .collect::<Result<_>>()?;
        // The hole of 3 x 2 cm and the frame around it, both 6 square centimetres.
        assert!(sizes.len() == 2 && sizes.iter().all(|size| (size - 6.0).abs() < 1e-12), "{sizes:?}");
    }
    Ok(())
}

/// A sketch 2 cm up whose lines are drawn at the bottom, 2 cm below its plane: the lines of its offsets stay there, and
/// what is extruded from the area between them begins there. That Fusion does the same is concluded from one design.
#[test]
fn an_area_below_the_plane_of_its_sketch() -> Result<()> {
    let (app, root) = empty()?;
    let planes = root.construction_planes()?;
    let input = planes.create_input(None)?;
    input.set_by_offset(&root.x_y_construction_plane()?, &ValueInput::create_by_real(2.0)?)?;
    let sketch = root.sketches()?.add(&planes.add(&input)?, None)?;
    let lines = sketch.sketch_curves()?.sketch_lines()?;
    let low = |x: f64, y: f64| Point3D::create(x, y, -2.0);
    let corners = [low(0.0, 0.0)?, low(10.0, 0.0)?, low(10.0, 8.0)?, low(0.0, 8.0)?];
    for distance in [1.0, 2.0] {
        let old: Vec<_> =
            (0..4).map(|i| lines.add_by_two_points(&corners[i], &corners[(i + 1) % 4])).collect::<Result<_>>()?;
        let new = sketch.offset(&all_of(&old)?, &low(5.0, 4.0)?, distance)?;
        let start = SketchLine::cast(&new.item(0)?).expect("a line").start_sketch_point()?;
        assert_eq!(xyz(&start.geometry()?)?, [distance, distance, -2.0]);
        for line in &old {
            assert!(line.delete_me()?);
        }
    }
    // The hole of 6 x 4 cm, then the ring around it.
    assert_eq!(sketch.profiles()?.count()?, 2);
    let ring = sketch.profiles()?.item(1)?;
    let told = ring.area_properties(CalculationAccuracy::LowCalculationAccuracy)?;
    is_near(told.area()?, 24.0);
    for (got, expected) in xyz(&told.centroid()?)?.into_iter().zip([5.0, 4.0, 0.0]) {
        is_near(got, expected);
    }
    assert!(app.report()?.assumed.is_empty());
    let body = extrude(&root, &ring, 0.5, NewBodyFeatureOperation, None)?.bodies()?.item(0)?;
    is_near(body.volume()?, 12.0);
    let bounds = body.bounding_box()?;
    is_near(bounds.min_point()?.z()?, 0.0);
    is_near(bounds.max_point()?.z()?, 0.5);
    let shape = "an area beside the plane of its sketch, in the plane of its curves";
    assert_eq!(app.report()?.assumed, [shape]);
    Ok(())
}

/// Lines that stand upright on the plane of the sketch, as when a design gives the numbers of the component to a sketch
/// on another plane. They border an area in their own plane, and it is extruded to the side of the sketch's +x.
#[test]
fn an_area_across_the_plane_of_its_sketch() -> Result<()> {
    let (app, root) = empty()?;
    let planes = root.construction_planes()?;
    let input = planes.create_input(None)?;
    input.set_by_offset(&root.y_z_construction_plane()?, &ValueInput::create_by_real(3.0)?)?;
    let sketch = root.sketches()?.add(&planes.add(&input)?, None)?;
    let lines = sketch.sketch_curves()?.sketch_lines()?;
    let across = |y: f64, z: f64| Point3D::create(3.0, y, z);
    let corners = [across(1.0, 1.0)?, across(5.0, 1.0)?, across(5.0, 5.0)?, across(1.0, 5.0)?];
    for i in 0..4 {
        lines.add_by_two_points(&corners[i], &corners[(i + 1) % 4])?;
    }
    assert_eq!(sketch.profiles()?.count()?, 1);
    let bounds = sketch.profiles()?.item(0)?.bounding_box()?;
    for (got, expected) in xyz(&bounds.min_point()?)?.into_iter().zip([3.0, 1.0, 1.0]) {
        is_near(got, expected);
    }
    for (got, expected) in xyz(&bounds.max_point()?)?.into_iter().zip([3.0, 5.0, 5.0]) {
        is_near(got, expected);
    }
    let body = extrude(&root, &sketch.profiles()?.item(0)?, 10.0, NewBodyFeatureOperation, None)?.bodies()?.item(0)?;
    is_near(body.volume()?, 160.0);
    // The x, y and z of this sketch are -z, y and x of the component.
    let bounds = body.bounding_box()?;
    for (got, expected) in xyz(&bounds.min_point()?)?.into_iter().zip([4.0, 1.0, -13.0]) {
        is_near(got, expected);
    }
    for (got, expected) in xyz(&bounds.max_point()?)?.into_iter().zip([8.0, 5.0, -3.0]) {
        is_near(got, expected);
    }
    let assumed = [
        "an area beside the plane of its sketch, in the plane of its curves",
        "the side to which an area across the plane of its sketch looks",
    ];
    assert_eq!(app.report()?.assumed, assumed);
    Ok(())
}

/// The new lines are found although other curves were deleted before.
#[test]
fn an_offset_after_a_deletion() -> Result<()> {
    let (_, root) = empty()?;
    let sketch = plane(&root)?;
    let lines = sketch.sketch_curves()?.sketch_lines()?;
    lines.add_two_point_rectangle(&at(0.0, 0.0)?, &at(4.0, 3.0)?)?;
    let (old, inside) = (all_of(&lines.all()?)?, at(2.0, 1.0)?);
    for line in sketch.offset(&old, &inside, -0.5)?.all()? {
        assert!(SketchLine::cast(&line).expect("a line").delete_me()?);
    }
    let new = sketch.offset(&old, &inside, 0.5)?;
    assert_eq!((new.count()?, lines.count()?), (4, 8));
    let start = SketchLine::cast(&new.item(0)?).expect("a line").start_sketch_point()?;
    assert_eq!(xyz(&start.geometry()?)?, [0.5, 0.5, 0.0]);
    Ok(())
}

/// A plate of 2 x 1.5 cm with a groove in its top. The floor of the groove is 0.2 cm wide and its sides slope by 45°, so
/// 0.2414 cm outside of the plate nothing is left of the floor. That the sides meet from there on is assumed.
#[test]
fn an_offset_past_the_end_of_a_side_says_what_is_assumed() -> Result<()> {
    let places = [(0.0, 0.0), (2.0, 0.0), (2.0, 1.5), (1.6, 1.5), (1.1, 1.0), (0.9, 1.0), (0.4, 1.5), (0.0, 1.5)];
    let shape = "Sketch.offset so far that a side of the outline vanishes: the sides beside it meet";
    for (distance, count, assumed) in [(0.24, 8, vec![]), (0.25, 7, vec![shape])] {
        let (app, root) = empty()?;
        let sketch = plane(&root)?;
        let lines = sketch.sketch_curves()?.sketch_lines()?;
        for (i, &(x, y)) in places.iter().enumerate() {
            let (u, v) = places[(i + 1) % places.len()];
            lines.add_by_two_points(&at(x, y)?, &at(u, v)?)?;
        }
        let new = sketch.offset(&all_of(&lines.all()?)?, &at(-1.0, -1.0)?, distance)?;
        assert_eq!(new.count()?, count);
        assert_eq!(app.report()?.assumed, assumed);
    }
    Ok(())
}

#[test]
fn what_an_offset_refuses_changes_nothing() -> Result<()> {
    let (_, root) = empty()?;
    let (sketch, other) = (plane(&root)?, plane(&root)?);
    let line = |sketch: &Sketch, x: f64| {
        sketch.sketch_curves()?.sketch_lines()?.add_by_two_points(&at(x, 0.0)?, &at(x + 1.0, 0.0)?)
    };
    let own = [line(&sketch, 0.0)?, line(&sketch, 5.0)?];
    let up = at(0.0, 1.0)?;
    let fault = |list: ObjectCollection| -> Result<Fault> {
        let error = sketch.offset(&list, &up, 0.5).unwrap_err();
        assert_eq!((sketch.sketch_curves()?.count()?, sketch.sketch_points()?.count()?), (2, 5));
        Ok(error.fault)
    };
    assert_eq!(fault(all_of(&own)?)?, Fault::Refused);
    assert_eq!(fault(all_of(&[line(&other, 0.0)?])?)?, Fault::Refused);
    assert_eq!(fault(all_of(&[up.clone()])?)?, Fault::Refused);
    assert_eq!(sketch.offset(&all_of(&own[..1])?, &up, 0.5)?.count()?, 1);
    Ok(())
}

/// A deleted curve takes its own points, its rules and its sizes with it. What is left keeps its objects.
#[test]
fn a_curve_is_deleted_with_what_hangs_on_it() -> Result<()> {
    let (_, root) = empty()?;
    let sketch = plane(&root)?;
    let curves = sketch.sketch_curves()?;
    let frame = curves.sketch_lines()?.add_two_point_rectangle(&at(0.0, 0.0)?, &at(2.0, 1.0)?)?;
    let hole = curves.sketch_circles()?.add_by_center_radius(&at(1.0, 0.5)?, 0.2)?;
    let dimension = sketch.sketch_dimensions()?.add_radial_dimension(&hole, &at(1.0, 1.0)?, true)?;
    let (size, centre) = (dimension.parameter()?, hole.center_sketch_point()?);
    let level = sketch.geometric_constraints()?.add_horizontal(&frame.item(0)?)?;
    let profile = sketch.profiles()?.item(0)?;
    let counts = |sketch: &Sketch| -> Result<[usize; 4]> {
        let curves = sketch.sketch_curves()?;
        let points = sketch.sketch_points()?.count()?;
        Ok([curves.count()?, curves.sketch_circles()?.count()?, points, sketch.profiles()?.count()?])
    };
    assert_eq!(counts(&sketch)?, [5, 1, 6, 2]);

    assert!(hole.delete_me()?);
    assert_eq!(counts(&sketch)?, [4, 0, 5, 1]);
    for gone in [hole.is_valid()?, centre.is_valid()?, dimension.is_valid()?, size.is_valid()?, profile.is_valid()?] {
        assert!(!gone);
    }
    assert!(level.is_valid()? && frame.item(3)?.is_valid()?);
    let fault = |result: Result<()>| result.unwrap_err().fault;
    assert_eq!(fault(hole.radius().map(drop)), Fault::Refused);
    assert_eq!(fault(hole.delete_me().map(drop)), Fault::Refused);
    assert_eq!(fault(centre.geometry().map(drop)), Fault::Refused);
    assert_eq!(fault(centre.is_fixed().map(drop)), Fault::Refused);
    assert_eq!(fault(dimension.parameter().map(drop)), Fault::Refused);
    assert_eq!(fault(curves.sketch_lines()?.add_by_two_points(&centre, &at(0.0, 0.0)?).map(drop)), Fault::Refused);

    // The next curve comes behind the others, and a corner stays as long as one line ends in it.
    let first = frame.item(0)?;
    let (start, end) = (first.start_sketch_point()?, first.end_sketch_point()?);
    let next = curves.sketch_circles()?.add_by_center_radius(&end, 0.3)?;
    assert_eq!(curves.item(4)?, SketchCurve::of(&next));
    assert!(first.delete_me()? && frame.item(3)?.delete_me()?);
    assert!(!level.is_valid()? && !start.is_valid()? && end.is_valid()?);
    assert_eq!(fault(end.delete_me().map(drop)), Fault::Refused);
    assert_eq!(fault(sketch.origin_point()?.delete_me().map(drop)), Fault::Refused);
    let second = frame.item(1)?;
    assert_eq!(curves.item(0)?, SketchCurve::of(&second));
    assert_eq!(counts(&sketch)?, [3, 1, 4, 1]);
    Ok(())
}

/// A closed spline is drawn and taken out, and lines are drawn in the same sketch.
#[test]
fn lines_take_the_place_of_a_spline() -> Result<()> {
    let (_, root) = empty()?;
    let sketch = plane(&root)?;
    let points = ObjectCollection::create()?;
    for (x, y) in [(0.0, 0.0), (2.0, 0.0), (1.0, 2.0), (0.0, 0.0)] {
        points.add(&at(x, y)?)?;
    }
    sketch.sketch_curves()?.sketch_fitted_splines()?.add(&points)?;
    assert_eq!(sketch.profiles()?.count()?, 1);
    assert!(sketch.sketch_curves()?.sketch_fitted_splines()?.item(0)?.delete_me()?);
    assert_eq!(sketch.sketch_curves()?.sketch_fitted_splines()?.count()?, 0);
    assert_eq!((sketch.profiles()?.count()?, sketch.sketch_points()?.count()?), (0, 1));
    sketch.sketch_curves()?.sketch_lines()?.add_two_point_rectangle(&at(0.0, 0.0)?, &at(3.0, 1.0)?)?;
    let areas = sketch.profiles()?;
    assert_eq!(areas.count()?, 1);
    is_near(areas.item(0)?.area_properties(CalculationAccuracy::MediumCalculationAccuracy)?.area()?, 3.0);
    Ok(())
}

/// A design that turns a label asks lines for their rules, takes out those that keep them level or upright, and
/// turns the lines then.
#[test]
fn a_move_respects_the_rules_that_a_line_tells() -> Result<()> {
    let (_, root) = empty()?;
    let sketch = plane(&root)?;
    let sides =
        sketch.sketch_curves()?.sketch_lines()?.add_two_point_rectangle(&at(1.0, 1.0)?, &at(4.0, 3.0)?)?.all()?;
    let rules = sketch.geometric_constraints()?;
    for i in [0, 2] {
        rules.add_horizontal(&sides[i])?;
        rules.add_vertical(&sides[i + 1])?;
    }
    rules.add_parallel(&sides[0], &sides[2])?;
    let kinds = |side: &SketchLine| {
        let rules = side.geometric_constraints()?.all()?;
        rules.iter().map(|rule| Ok(rule.object_type()?.replace("adsk::fusion::", ""))).collect::<Result<Vec<_>>>()
    };
    assert_eq!(kinds(&sides[0])?, ["HorizontalConstraint", "ParallelConstraint"]);
    assert_eq!(kinds(&sides[1])?, ["VerticalConstraint"]);

    let turn = Matrix3D::create()?;
    turn.set_to_rotation(PI / 6.0, &Vector3D::create(0.0, 0.0, 1.0)?, &at(1.0, 1.0)?)?;
    let end = || xyz(&sides[0].end_sketch_point()?.geometry()?);
    let held = sketch.move_(&all_of(&sides)?, &turn).unwrap_err();
    assert_eq!((held.fault, end()?), (Fault::Missing, [4.0, 1.0, 0.0]));
    for side in &sides {
        let own = side.geometric_constraints()?;
        for i in (0..own.count()?).rev() {
            if !kinds(side)?[i].starts_with("Parallel") {
                own.item(i)?.delete_me()?;
            }
        }
    }
    let counts = sides.iter().map(|side| side.geometric_constraints()?.count()).collect::<Result<Vec<_>>>()?;
    assert_eq!(counts, [1, 0, 1, 0]);
    assert!(sketch.move_(&all_of(&sides)?, &turn)?);
    let [x, y, _] = end()?;
    is_near(x, 1.0 + 3.0 * (PI / 6.0).cos());
    is_near(y, 2.5);

    let origin = sketch.origin_point()?;
    assert_eq!(sketch.move_(&all_of(&[origin])?, &turn).unwrap_err().fault, Fault::Refused);
    let elsewhere = plane(&root)?.move_(&all_of(&sides)?, &turn);
    assert_eq!(elsewhere.unwrap_err().fault, Fault::Refused);
    Ok(())
}
