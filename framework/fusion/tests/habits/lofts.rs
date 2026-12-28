// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Lofts and sweeps. The volumes are worked out by hand, in cubic centimetres.

use super::*;
use std::f64::consts::PI;

fn at(x: f64, y: f64) -> Result<Point3D> {
    Point3D::create(x, y, 0.0)
}

/// A sketch on a plane this far above XY.
fn above(root: &Component, height: f64) -> Result<Sketch> {
    let planes = root.construction_planes()?;
    let input = planes.create_input(None)?;
    input.set_by_offset(&root.x_y_construction_plane()?, &ValueInput::create_by_real(height)?)?;
    root.sketches()?.add(&planes.add(&input)?, None)
}

fn circle(sketch: &Sketch, x: f64, y: f64, radius: f64) -> Result<Profile> {
    sketch.sketch_curves()?.sketch_circles()?.add_by_center_radius(&at(x, y)?, radius)?;
    sketch.profiles()?.item(0)
}

pub(super) fn upright_circle(root: &Component, height: f64, radius: f64) -> Result<Profile> {
    circle(&above(root, height)?, 0.0, 0.0, radius)
}

/// An upright line in the XZ plane, at this x. Up is -y in that sketch.
fn upright(root: &Component, x: f64, height: f64) -> Result<SketchLine> {
    let sketch = root.sketches()?.add(&root.x_z_construction_plane()?, None)?;
    sketch.sketch_curves()?.sketch_lines()?.add_by_two_points(&at(x, 0.0)?, &at(x, -height)?)
}

pub(super) fn loft(
    root: &Component,
    sections: &[Base],
    change: impl Fn(&LoftFeatureInput) -> Result<()>,
) -> Result<LoftFeature> {
    let lofts = root.features()?.loft_features()?;
    let input = lofts.create_input(NewBodyFeatureOperation)?;
    for section in sections {
        input.loft_sections()?.add(section)?;
    }
    change(&input)?;
    lofts.add(&input)
}

pub(super) fn sweep(
    root: &Component,
    profile: &impl Object,
    path: &Path,
    change: impl Fn(&SweepFeatureInput) -> Result<()>,
) -> Result<SweepFeature> {
    let sweeps = root.features()?.sweep_features()?;
    let input = sweeps.create_input(profile, path, NewBodyFeatureOperation)?;
    change(&input)?;
    sweeps.add(&input)
}

/// The volume of the only body of a feature, and that it is a healthy solid.
fn volume(feature: &Feature) -> Result<f64> {
    assert!(is_healthy(feature)?);
    let bodies = feature.bodies()?;
    assert_eq!(bodies.count()?, 1);
    let body = bodies.item(0)?;
    assert!(body.is_solid()?);
    body.volume()
}

fn is_near(a: f64, b: f64, part: f64) {
    assert!((a - b).abs() <= part * b.abs(), "{a} is not {b}, but {:.1e} of it away", (a - b) / b);
}

/// The shapes of a build that nobody has compared with Fusion. Nothing is missing in these tests.
fn assumed(app: &App) -> Result<Vec<String>> {
    let report = app.report()?;
    assert_eq!(report.missing, [""; 0]);
    Ok(report.assumed)
}

#[test]
fn a_loft_between_two_circles_is_a_cone() -> Result<()> {
    let (app, root) = empty()?;
    let sections = [upright_circle(&root, 0.0, 1.0)?, upright_circle(&root, 2.0, 0.7)?];
    let feature = loft(&root, &sections.map(|s| s.base().clone()), |_| Ok(()))?;
    assert_eq!(feature.name()?, "Loft1");
    is_near(volume(&feature)?, PI * 2.0 / 3.0 * (1.0 + 0.7 + 0.49), 1e-9);
    assert_eq!(assumed(&app)?, ["a loft between two outlines of bent curves"]);
    // Three sections with outlines alike are measured on files of Fusion.
    let (app, root) = empty()?;
    let sections = [(0.0, 1.0), (1.0, 1.2), (2.0, 0.7)].map(|(height, radius)| upright_circle(&root, height, radius));
    let sections = sections.into_iter().map(|s| Ok(s?.base().clone())).collect::<Result<Vec<_>>>()?;
    loft(&root, &sections, |_| Ok(()))?;
    assert!(assumed(&app)?.is_empty());
    Ok(())
}

/// A point of a sketch ends a loft; a square of 2 cm under a point 3 cm above it is a pyramid of 4 cm3.
#[test]
fn a_loft_ends_in_a_point() -> Result<()> {
    let (app, root) = empty()?;
    let square = sketch(&root, &[[-1.0, -1.0, 1.0, 1.0]])?.profiles()?.item(0)?;
    let tip = above(&root, 3.0)?.sketch_points()?.add(&at(0.5, 0.0)?)?;
    let feature = loft(&root, &[square.base().clone(), tip.base().clone()], |_| Ok(()))?;
    is_near(volume(&feature)?, 4.0, 1e-9);
    assert_eq!(assumed(&app)?, ["a loft that ends in a point"]);
    Ok(())
}

/// Rails that are straight, and a centre line that is, change nothing: 2 x 2 x 3 cm.
#[test]
fn a_loft_along_curves() -> Result<()> {
    let (app, root) = empty()?;
    let square = |height| -> Result<Base> {
        let sketch = above(&root, height)?;
        let lines = sketch.sketch_curves()?.sketch_lines()?;
        lines.add_two_point_rectangle(&at(-1.0, -1.0)?, &at(1.0, 1.0)?)?;
        Ok(sketch.profiles()?.item(0)?.base().clone())
    };
    let sections = [square(0.0)?, square(3.0)?];
    let (left, right, middle) = (upright(&root, -1.0, 3.0)?, upright(&root, 1.0, 3.0)?, upright(&root, 0.0, 3.0)?);
    let railed = loft(&root, &sections, |input| {
        let guides = input.center_line_or_rails()?;
        guides.add_rail(&left)?;
        assert!(!guides.add_rail(&right)?.is_center_line()?);
        Ok(())
    })?;
    is_near(volume(&railed)?, 12.0, 1e-9);
    let centred = loft(&root, &sections, |input| {
        let guides = input.center_line_or_rails()?;
        guides.add_rail(&left)?;
        // It takes the place of the rail.
        assert!(guides.add_center_line(&middle)?.is_center_line()?);
        Ok(())
    })?;
    is_near(volume(&centred)?, 12.0, 1e-9);
    let rails = "a loft along rails, where Fusion is known to do more";
    assert_eq!(assumed(&app)?, [rails, "a loft along a centre line"]);

    let both = loft(&root, &sections, |input| {
        input.center_line_or_rails()?.add_center_line(&middle)?;
        input.center_line_or_rails()?.add_rail(&left).map(|_| ())
    });
    assert_eq!(both.unwrap_err().fault, Fault::Refused);
    Ok(())
}

/// Six circles around the z axis, closed: a ring. Between two sections every point runs on a cubic whose direction at a
/// section is that of the parabola through it and its neighbours. Six such cubics through the corners of a hexagon with
/// radius 1 enclose 1.7625 * sqrt(3), by integration, where a circle has pi: the ring has that part of a torus.
#[test]
fn a_closed_loft_is_a_ring() -> Result<()> {
    let (_, root) = empty()?;
    let planes = root.construction_planes()?;
    let mut sections = Vec::new();
    for step in 0..6 {
        let input = planes.create_input(None)?;
        let turn = ValueInput::create_by_real(PI / 3.0 * f64::from(step))?;
        input.set_by_angle(&root.z_construction_axis()?, &turn, &root.x_z_construction_plane()?)?;
        let sketch = root.sketches()?.add(&planes.add(&input)?, None)?;
        let (sin, cos) = (PI / 3.0 * f64::from(step)).sin_cos();
        let centre = sketch.model_to_sketch_space(&Point3D::create(3.0 * cos, 3.0 * sin, 0.0)?)?;
        sections.push(circle(&sketch, centre.x()?, centre.y()?, 0.5)?.base().clone());
    }
    let ring = loft(&root, &sections, |input| input.set_is_closed(true))?;
    is_near(volume(&ring)?, 2.0 * PI * PI * 3.0 * 0.25 * 1.7625 * 3.0_f64.sqrt() / PI, 1e-6);
    Ok(())
}

/// What the kernel refuses is an error of Fusion's kind, which Python can catch, and it leaves nothing behind.
#[test]
fn a_loft_that_cannot_be_made() -> Result<()> {
    let (app, root) = empty()?;
    let one = upright_circle(&root, 0.0, 1.0)?;
    let error = loft(&root, &[one.base().clone()], |_| Ok(())).unwrap_err();
    assert_eq!((error.fault, error.text.as_str()), (Fault::Refused, "a loft needs 2 sections, here are 1"));
    assert_eq!(app.report()?.refused, [error.text]);
    assert_eq!((root.b_rep_bodies()?.count()?, root.features()?.count()?), (0, 0));
    Ok(())
}

/// A line of 3 cm and after it a quarter of a circle with radius 2 cm, drawn from the far end: `createPath` finds the
/// second curve from the first. A round bar along it has its area times the length of its middle line (Pappus).
#[test]
fn a_sweep_along_a_chain() -> Result<()> {
    let (app, root) = empty()?;
    let curves = root.sketches()?.add(&root.x_y_construction_plane()?, None)?.sketch_curves()?;
    let line = curves.sketch_lines()?.add_by_two_points(&at(0.0, 0.0)?, &at(3.0, 0.0)?)?;
    let half = 2.0 * (PI / 4.0).sin();
    curves.sketch_arcs()?.add_by_three_points(&at(5.0, 2.0)?, &at(3.0 + half, 2.0 - half)?, &at(3.0, 0.0)?)?;
    let features = root.features()?;
    let input = root.construction_planes()?.create_input(None)?;
    let path = features.create_path(&line, true)?;
    input.set_by_distance_on_path(&path, &ValueInput::create_by_real(0.0)?)?;
    let across = root.sketches()?.add(&root.construction_planes()?.add(&input)?, None)?;
    let profile = circle(&across, 0.0, 0.0, 0.25)?;

    let area = PI * 0.0625;
    let whole = sweep(&root, &profile, &path, |_| Ok(()))?;
    assert_eq!(whole.name()?, "Sweep1");
    is_near(volume(&whole)?, area * (3.0 + PI), 1e-9);
    let alone = sweep(&root, &profile, &features.create_path(&line, false)?, |_| Ok(()))?;
    is_near(volume(&alone)?, area * 3.0, 1e-9);
    assert!(assumed(&app)?.is_empty());

    let tangent = Path::create(&line, ChainedCurveOptions::tangentChainedCurves)?;
    let smooth = sweep(&root, &profile, &tangent, |_| Ok(()))?;
    is_near(volume(&smooth)?, area * (3.0 + PI), 1e-9);
    Ok(())
}

/// Along an arc of 60 degrees and 2 cm that begins at a right angle to the outline and rises by 2 sin(60). An outline
/// that keeps its direction covers its area at every height (Cavalieri).
#[test]
fn a_sweep_that_keeps_its_direction() -> Result<()> {
    let (_, root) = empty()?;
    let sketch = root.sketches()?.add(&root.x_z_construction_plane()?, None)?;
    // Up is -y in this sketch. The middle of the arc is at x = 2.
    let on_arc = |angle: f64| at(2.0 - 2.0 * angle.cos(), -2.0 * angle.sin());
    let arcs = sketch.sketch_curves()?.sketch_arcs()?;
    let arc = arcs.add_by_three_points(&on_arc(0.0)?, &on_arc(PI / 6.0)?, &on_arc(PI / 3.0)?)?;
    let path = root.features()?.create_path(&arc, false)?;
    let profile = upright_circle(&root, 0.0, 0.25)?;
    let level = sweep(&root, &profile, &path, |input| {
        assert_eq!(input.orientation()?, SweepOrientationTypes::PerpendicularOrientationType);
        input.set_orientation(SweepOrientationTypes::ParallelOrientationType)
    })?;
    // The spline that carries it is within 1e-5 mm of the shape: on a bar of radius 2.5 mm at most 1e-5 of the volume.
    is_near(volume(&level)?, PI * 0.0625 * 2.0 * (PI / 3.0).sin(), 1e-5);
    Ok(())
}

/// Up 1 cm, and on along a quarter of a circle of radius 2 cm, all drawn in one sketch on the ground: a round bar covers
/// its area times the way of its middle (Pappus).
#[test]
fn a_sweep_along_an_arc_in_space() -> Result<()> {
    let (_, root) = empty()?;
    let profile = upright_circle(&root, 0.0, 0.25)?;
    let curves = root.sketches()?.add(&root.x_y_construction_plane()?, None)?.sketch_curves()?;
    let line = curves.sketch_lines()?.add_by_two_points(&at(0.0, 0.0)?, &Point3D::create(0.0, 0.0, 1.0)?)?;
    let on_arc = |angle: f64| Point3D::create(0.0, 2.0 - 2.0 * angle.cos(), 1.0 + 2.0 * angle.sin());
    let arcs = curves.sketch_arcs()?;
    arcs.add_by_three_points(&line.end_sketch_point()?, &on_arc(PI / 4.0)?, &on_arc(PI / 2.0)?)?;
    let path = root.features()?.create_path(&line, true)?;
    let bent = sweep(&root, &profile, &path, |_| Ok(()))?;
    is_near(volume(&bent)?, PI * 0.0625 * (1.0 + PI), 1e-9);
    Ok(())
}

/// A square of 1 cm turned by 90 degrees on 4 cm keeps its volume. The direction is a question for Fusion. A round bar
/// of radius 0.5 cm with sides that lean out by 45 degrees over 1 cm is a cone from 0.5 to 1.5 cm.
#[test]
fn a_sweep_with_twist_or_taper() -> Result<()> {
    let (app, root) = empty()?;
    let path = root.features()?.create_path(&upright(&root, 0.0, 4.0)?, false)?;
    let square = sketch(&root, &[[-0.5, -0.5, 0.5, 0.5]])?.profiles()?.item(0)?;
    let twisted = sweep(&root, &square, &path, |i| i.set_twist_angle(&ValueInput::create_by_string("90 deg")?))?;
    is_near(volume(&twisted)?, 4.0, 1e-5);
    assert_eq!(assumed(&app)?, ["the direction in which a sweep twists"]);

    let lean = ValueInput::create_by_real(PI / 4.0)?;
    let short = root.features()?.create_path(&upright(&root, 0.0, 1.0)?, false)?;
    let round = upright_circle(&root, 0.0, 0.5)?;
    let cone = sweep(&root, &round, &short, |input| input.set_taper_angle(&lean))?;
    // 1e-5 mm on a side of 888 mm2 are 3e-6 of the volume.
    is_near(volume(&cone)?, PI / 3.0 * (0.25 + 0.75 + 2.25), 3e-6);
    let error = sweep(&root, &square, &short, |input| input.set_taper_angle(&lean)).unwrap_err();
    assert_eq!(error.fault, Fault::Missing);
    Ok(())
}

/// A round hole of radius 0.25 cm through the named one of two blocks on top of each other, each 1 cm high.
#[test]
fn a_sweep_cuts_the_named_body() -> Result<()> {
    let (_, root) = empty()?;
    let lower = body(&root, [-1.0, -1.0, 1.0, 1.0], 1.0)?;
    let square = above(&root, 1.0)?;
    let lines = square.sketch_curves()?.sketch_lines()?;
    lines.add_two_point_rectangle(&at(-1.0, -1.0)?, &at(1.0, 1.0)?)?;
    extrude(&root, &square.profiles()?.item(0)?, 1.0, NewBodyFeatureOperation, None)?;
    let sweeps = root.features()?.sweep_features()?;
    let path = root.features()?.create_path(&upright(&root, 0.0, 2.0)?, false)?;
    let input = sweeps.create_input(&upright_circle(&root, 0.0, 0.25)?, &path, CutFeatureOperation)?;
    input.set_participant_bodies(&[lower])?;
    sweeps.add(&input)?;
    let left = 4.0 - PI * 0.0625;
    let rounded = (left * 1e6).round() / 1e6;
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("Body1", rounded), ("Body2", 4.0)]));
    Ok(())
}
