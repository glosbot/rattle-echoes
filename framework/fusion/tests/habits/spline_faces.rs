// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bodies made by hand on spline surfaces: a drum over an egg of two arcs, whose measures are worked out by hand.

use super::*;
use fusion::NurbsSurfaceProperties::{ClosedNurbsSurface as Closed, OpenNurbsSurface as Open};
use fusion::table::{call_static, class};
use geom::{SplineSurface, Surface as Exact};
use num::Vec3;

/// Two cubic arcs without a kink, from the origin to 3 cm along x, below, and back above. With s = t(1 - t) an arc is
/// x = 3t²(3 - 2t), y = 9s, so x' = 18s and y' = 9(1 - 2t). It covers the integral of y x' = 162 s², 5.4 cm². Its speed
/// is √(324 s² + 81 (1 - 4s)) = 9 - 18s, so it is 6 cm long.
const EGG: [[f64; 2]; 7] = [[0.0, 0.0], [0.0, -3.0], [3.0, -3.0], [3.0, 0.0], [3.0, 3.0], [0.0, 3.0], [0.0, 0.0]];
const AREA: f64 = 2.0 * 5.4;
const LENGTH: f64 = 2.0 * 6.0;
const AROUND: [f64; 11] = [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 2.0];
const STRAIGHT: [f64; 4] = [0.0, 0.0, 1.0, 1.0];
/// In centimetres.
const HEIGHT: f64 = 2.0;

fn egg(z: f64) -> Result<Vec<Point3D>> {
    EGG.iter().map(|[x, y]| Point3D::create(*x, *y, z)).collect()
}

/// The points of the wall between two heights: first around the egg, on each place upwards.
fn posts(from: f64, to: f64) -> Result<Vec<Point3D>> {
    let mut points = Vec::new();
    for (low, high) in egg(from)?.into_iter().zip(egg(to)?) {
        points.extend([low, high]);
    }
    Ok(points)
}

fn wall(from: f64, to: f64) -> Result<NurbsSurface> {
    NurbsSurface::create(3, 1, 7, 2, &posts(from, to)?, &AROUND, &STRAIGHT, &[], Closed, Open)
}

/// A flat sheet that covers the egg.
fn sheet(z: f64) -> Result<NurbsSurface> {
    let corners = [[-1.0, -3.0], [-1.0, 3.0], [4.0, -3.0], [4.0, 3.0]];
    let points: Vec<Point3D> = corners.iter().map(|[x, y]| Point3D::create(*x, *y, z)).collect::<Result<_>>()?;
    NurbsSurface::create(1, 1, 2, 2, &points, &STRAIGHT, &STRAIGHT, &[], Open, Open)
}

/// The drum. Its wall begins `gap` centimetres above its bottom.
fn drum(app: &App, gap: f64) -> Result<Option<BRepBody>> {
    let whole = BRepBodyDefinition::create(app)?;
    let faces = whole.lump_definitions()?.add()?.shell_definitions()?.add()?.face_definitions()?;
    let mut edges = Vec::new();
    for z in [0.0, HEIGHT] {
        let corner = whole.create_vertex_definition(&Point3D::create(0.0, 0.0, z)?)?;
        let curve = NurbsCurve3D::create_non_rational(&egg(z)?, 3, &AROUND, false)?;
        edges.push(whole.create_edge_definition_by_curve(&corner, &corner, &curve)?);
    }
    // The egg runs counter-clockwise from above: along the top, against the bottom, and the other way on the wall
    let (low, high, around) = (sheet(0.0)?, sheet(HEIGHT)?, wall(gap, HEIGHT)?);
    let (bottom, top, side) = (faces.add(&low, true)?, faces.add(&high, false)?, faces.add(&around, false)?);
    for (face, edge, opposed) in [(&bottom, 0, true), (&top, 1, false), (&side, 0, false), (&side, 1, true)] {
        face.loop_definitions()?.add()?.b_rep_co_edge_definitions()?.add(&edges[edge], opposed)?;
    }
    whole.create_body()
}

#[test]
fn faces_on_spline_surfaces_make_a_solid() -> Result<()> {
    let (app, _) = empty()?;
    let body = drum(&app, 0.0)?.expect("the faces fit");
    assert_eq!((body.is_solid()?, body.faces()?.count()?, body.edges()?.count()?), (true, 3, 2));
    let size = body.physical_properties()?;
    let (volume, area) = (size.volume()?, size.area()?);
    let whole = 2.0 * AREA + LENGTH * HEIGHT;
    println!("volume {volume} of {}, area {area} of {whole}", AREA * HEIGHT);
    assert!((volume - AREA * HEIGHT).abs() < 1e-6 && (area - whole).abs() < 1e-6);
    Ok(())
}

fn exact(surface: &impl Object) -> &SplineSurface {
    match surface.base().item() {
        Item::Surface(surface) => match &**surface {
            Exact::Spline(spline) => spline,
            other => panic!("{other:?} is no spline surface"),
        },
        _ => panic!("no surface"),
    }
}

/// Also in a component: the same numbers as those that the model gave, to the last digit.
#[test]
fn the_surfaces_of_the_faces_are_the_given_ones() -> Result<()> {
    let (app, root) = empty()?;
    let body = drum(&app, 0.0)?.expect("the faces fit");
    let step = root.features()?.base_features()?.add()?;
    step.start_edit()?;
    let body = root.b_rep_bodies()?.add(&body, Some(&step))?;
    step.finish_edit()?;
    let given = wall(0.0, HEIGHT)?;
    let mut found = 0;
    for number in 0..body.faces()?.count()? {
        let surface = body.faces()?.item(number)?.geometry()?;
        if surface.surface_type()? == SurfaceTypes::NurbsSurfaceType {
            assert_eq!(exact(&surface), exact(&given));
            found += 1;
        }
    }
    assert_eq!(found, 1, "flat spline surfaces are planes for the kernel");
    // The point with number 2 along u and 1 along v, in millimetres
    assert_eq!(exact(&given).points[2 * 2 + 1], Vec3::new(30.0, -30.0, 20.0));
    Ok(())
}

/// A design computes in millimetres, Fusion takes centimetres, and the kernel gets the millimetres back unchanged.
#[test]
fn millimetres_come_back_to_the_last_digit() -> Result<()> {
    let mut state = 1u64;
    for _ in 0..100_000 {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let length = (state >> 11) as f64 / (1u64 << 46) as f64 - 64.0;
        let point = Point3D::create(length / 10.0, 0.0, 0.0)?;
        let line = [point, Point3D::create(100.0, 0.0, 0.0)?];
        let curve = NurbsCurve3D::create_non_rational(&line, 1, &STRAIGHT, false)?;
        let Item::Curve(segment) = curve.base().item() else { panic!("no curve") };
        let geom::Curve::Spline(spline) = &segment.curve else { panic!("no spline") };
        assert_eq!(spline.points[0].x, length);
    }
    Ok(())
}

/// The kernel promises 0.002 mm.
#[test]
fn a_gap_is_refused_with_its_place_and_size() -> Result<()> {
    let (app, _) = empty()?;
    // In centimetres: 0.001 mm and 0.003 mm
    assert!(drum(&app, 0.0001)?.is_some());
    assert!(drum(&app, 0.0003)?.is_none());
    let report = app.report()?.refused;
    let text = report.iter().find(|text| text.contains("away from")).expect("the gap is in the report");
    println!("{text}");
    assert!(text.contains("an edge runs 0.003000 mm away from face 2, at 0.0000, 0.0000, 0.0000 mm"), "{text}");
    Ok(())
}

#[test]
fn numbers_that_make_no_curve_or_surface_are_refused() -> Result<()> {
    let points = egg(0.0)?;
    let curve = |degree, knots: &[f64]| NurbsCurve3D::create_non_rational(&points, degree, knots, false);
    assert!(curve(3, &AROUND).is_ok());
    assert_eq!(curve(3, &AROUND[1..]).unwrap_err().fault, Fault::Refused);
    for degree in [2, 0, -1, i64::MAX] {
        assert_eq!(curve(degree, &AROUND).unwrap_err().fault, Fault::Refused, "degree {degree}");
    }
    let periodic = NurbsCurve3D::create_non_rational(&points, 3, &AROUND, true);
    assert_eq!(periodic.unwrap_err().fault, Fault::Missing);

    let posts = posts(0.0, HEIGHT)?;
    let wall = |degree, counts: [i64; 2], weights: &[f64], along, across| {
        let [u, v] = counts;
        NurbsSurface::create(degree, 1, u, v, &posts, &AROUND, &STRAIGHT, weights, along, across)
    };
    assert!(wall(3, [7, 2], &[], Closed, Open).is_ok() && wall(3, [7, 2], &[], Open, Open).is_ok());
    assert_eq!(wall(3, [2, 7], &[], Open, Open).unwrap_err().fault, Fault::Refused, "the counts are swapped");
    assert_eq!(wall(i64::MAX, [7, 2], &[], Open, Open).unwrap_err().fault, Fault::Refused);
    assert_eq!(wall(3, [7, 2], &[], Open, Closed).unwrap_err().fault, Fault::Refused, "it does not close upwards");
    assert_eq!(wall(3, [7, 2], &[1.0; 14], Open, Open).unwrap_err().fault, Fault::Missing);
    for kind in [NurbsSurfaceProperties::PeriodicNurbsSurface, NurbsSurfaceProperties::RationalNurbsSurface] {
        assert_eq!(wall(3, [7, 2], &[], kind, Open).unwrap_err().fault, Fault::Missing);
    }
    Ok(())
}

/// By Fusion's names and in the order of its parameters, as a design file calls them.
#[test]
fn fusions_names_reach_the_same_functions() -> Result<()> {
    let (app, _) = empty()?;
    let mut values = [3, 1, 7, 2].map(Value::Int).to_vec();
    values.extend([posts(0.0, HEIGHT)?.give()?, AROUND.to_vec().give()?, STRAIGHT.to_vec().give()?]);
    values.extend([Value::List(Vec::new()), Closed.give()?, Open.give()?]);
    let made = call_static(&app, class("core", "NurbsSurface").expect("the class"), "create", &values, &[])?;
    assert_eq!(exact(&NurbsSurface::take(&made)?), exact(&wall(0.0, HEIGHT)?));

    let values = [egg(0.0)?.give()?, Value::Int(3), AROUND.to_vec().give()?, Value::Bool(false)];
    let made = call_static(&app, class("core", "NurbsCurve3D").expect("the class"), "createNonRational", &values, &[])?;
    assert_eq!(NurbsCurve3D::take(&made)?.curve_type()?, Curve3DTypes::NurbsCurve3DCurveType);
    Ok(())
}
