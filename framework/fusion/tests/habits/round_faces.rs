// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bodies made by hand on circles, arcs and cylinders.

use super::*;
use fusion::table::{call_static, class};
use std::f64::consts::{PI, TAU};

/// In centimetres.
const RADIUS: f64 = 1.5;
const HEIGHT: f64 = 2.0;

fn at(degrees: f64, z: f64) -> Result<Point3D> {
    let (sin, cos) = degrees.to_radians().sin_cos();
    Point3D::create(RADIUS * cos, RADIUS * sin, z)
}

fn up() -> Result<Vector3D> {
    Vector3D::create(0.0, 0.0, 1.0)
}

/// A round bar with whole circles as edges. Their vertices stand at an angle, where no circle begins by itself.
#[test]
fn a_whole_circle_begins_at_its_vertex() -> Result<()> {
    let (app, _) = empty()?;
    let whole = BRepBodyDefinition::create(&app)?;
    let faces = whole.lump_definitions()?.add()?.shell_definitions()?.add()?.face_definitions()?;
    let side = faces.add(&*Cylinder::create(&Point3D::create(0.0, 0.0, 7.0)?, &up()?, RADIUS)?, false)?;
    for (z, below) in [(0.0, true), (HEIGHT, false)] {
        let corner = whole.create_vertex_definition(&at(100.0, z)?)?;
        let center = Point3D::create(0.0, 0.0, z)?;
        let circle = Circle3D::create_by_center(&center, &up()?, RADIUS)?;
        let edge = whole.create_edge_definition_by_curve(&corner, &corner, &circle)?;
        let end = faces.add(&*Plane::create(&center, &up()?)?, below)?;
        end.loop_definitions()?.add()?.b_rep_co_edge_definitions()?.add(&edge, below)?;
        side.loop_definitions()?.add()?.b_rep_co_edge_definitions()?.add(&edge, !below)?;
    }
    let body = whole.create_body()?.expect("the parts fit");
    assert_eq!((body.is_solid()?, body.faces()?.count()?, body.edges()?.count()?), (true, 3, 2));
    let size = body.physical_properties()?;
    let (volume, area) = (PI * RADIUS * RADIUS * HEIGHT, TAU * RADIUS * (HEIGHT + RADIUS));
    assert!((size.volume()? - volume).abs() < 1e-6, "{} of {volume}", size.volume()?);
    assert!((size.area()? - area).abs() < 1e-6, "{} of {area}", size.area()?);
    Ok(())
}

/// Half of the bar, on two arcs. One of them has its normal downwards and runs back.
#[test]
fn arcs_run_by_the_right_hand_around_their_normal() -> Result<()> {
    let (app, _) = empty()?;
    let whole = BRepBodyDefinition::create(&app)?;
    let faces = whole.lump_definitions()?.add()?.shell_definitions()?.add()?.face_definitions()?;
    let (origin, top) = (Point3D::create(0.0, 0.0, 0.0)?, Point3D::create(0.0, 0.0, HEIGHT)?);
    let corner = |degrees, z| whole.create_vertex_definition(&at(degrees, z)?);
    // Around the lower end: from 0° to 180°, then the same above
    let corners = [corner(0.0, 0.0)?, corner(180.0, 0.0)?, corner(0.0, HEIGHT)?, corner(180.0, HEIGHT)?];
    let edge = |from: usize, to: usize, curve: &Curve3D| {
        whole.create_edge_definition_by_curve(&corners[from], &corners[to], curve)
    };
    let line = |from: [f64; 2], to: [f64; 2]| Line3D::create(&at(from[0], from[1])?, &at(to[0], to[1])?);
    let y = Vector3D::create(0.0, 5.0, 0.0)?;
    let low = Arc3D::create_by_center(&origin, &up()?, &y, RADIUS, -PI / 2.0, PI / 2.0)?;
    let down = Vector3D::create(0.0, 0.0, -1.0)?;
    let high = Arc3D::create_by_center(&top, &down, &y, RADIUS, -PI / 2.0, PI / 2.0)?;
    let edges = [
        edge(0, 1, &low)?,
        edge(3, 2, &high)?,
        edge(1, 0, &*line([180.0, 0.0], [0.0, 0.0])?)?,
        edge(3, 2, &*line([180.0, HEIGHT], [0.0, HEIGHT])?)?,
        edge(0, 2, &*line([0.0, 0.0], [0.0, HEIGHT])?)?,
        edge(1, 3, &*line([180.0, 0.0], [180.0, HEIGHT])?)?,
    ];
    let back = Vector3D::create(0.0, -1.0, 0.0)?;
    let sides: [(&Surface, bool, &[(usize, bool)]); 4] = [
        (&*Cylinder::create(&origin, &down, RADIUS)?, false, &[(0, false), (5, false), (1, false), (4, true)]),
        (&*Plane::create(&origin, &back)?, false, &[(2, false), (4, false), (3, true), (5, true)]),
        (&*Plane::create(&origin, &up()?)?, true, &[(0, true), (2, true)]),
        (&*Plane::create(&top, &up()?)?, false, &[(1, true), (3, false)]),
    ];
    for (surface, reversed, border) in sides {
        let uses = faces.add(surface, reversed)?.loop_definitions()?.add()?.b_rep_co_edge_definitions()?;
        for (edge, opposed) in border {
            uses.add(&edges[*edge], *opposed)?;
        }
    }
    let body = whole.create_body()?;
    assert!(body.is_some(), "{:?}", app.report()?.refused);
    let body = body.expect("the parts fit");
    assert_eq!((body.is_solid()?, body.faces()?.count()?, body.edges()?.count()?), (true, 4, 6));
    let volume = PI * RADIUS * RADIUS * HEIGHT / 2.0;
    let size = body.physical_properties()?.volume()?;
    assert!((size - volume).abs() < 1e-6, "{size} of {volume}");
    Ok(())
}

#[test]
fn what_is_no_circle_is_refused() -> Result<()> {
    let (o, z, x) = (Point3D::create(0.0, 0.0, 0.0)?, up()?, Vector3D::create(1.0, 0.0, 0.0)?);
    let (none, askew) = (Vector3D::create(0.0, 0.0, 0.0)?, Vector3D::create(1.0, 0.0, 0.1)?);
    let refused = |fault: Option<Fault>| assert_eq!(fault, Some(Fault::Refused));
    let arc = |x: &Vector3D, radius, start, end| {
        Arc3D::create_by_center(&o, &z, x, radius, start, end).err().map(|error| error.fault)
    };
    assert_eq!(arc(&x, 1.0, 1.0, 1.0 + 6.2), None);
    for (x, radius, start, end) in [
        (&askew, 1.0, 0.0, 1.0),
        (&z, 1.0, 0.0, 1.0),
        (&x, 0.0, 0.0, 1.0),
        (&x, 1.0, 1.0, 1.0),
        (&x, 1.0, 1.0, 0.0),
        (&x, 1.0, 0.0, TAU),
        (&x, 1.0, 0.0, f64::NAN),
    ] {
        refused(arc(x, radius, start, end));
    }
    for radius in [0.0, -1.0, f64::INFINITY, f64::NAN] {
        refused(Circle3D::create_by_center(&o, &z, radius).err().map(|error| error.fault));
        refused(Cylinder::create(&o, &z, radius).err().map(|error| error.fault));
    }
    refused(Circle3D::create_by_center(&o, &none, 1.0).err().map(|error| error.fault));
    refused(Cylinder::create(&o, &none, 1.0).err().map(|error| error.fault));
    Ok(())
}

/// By Fusion's names and in the order of its parameters.
#[test]
fn fusions_names_reach_the_same_functions() -> Result<()> {
    let (app, _) = empty()?;
    let (o, z) = (at(30.0, 1.0)?.give()?, up()?.give()?);
    let x = Vector3D::create(1.0, 0.0, 0.0)?.give()?;
    let numbers = |numbers: &[f64]| numbers.iter().map(|number| Value::Number(*number)).collect::<Vec<_>>();
    let make = |name: &str, function: &str, values: &[Value]| {
        call_static(&app, class("core", name).expect("the class"), function, values, &[])
    };
    let made = make("Circle3D", "createByCenter", &[&[o.clone(), z.clone()], &numbers(&[RADIUS])[..]].concat())?;
    let circle = Circle3D::take(&made)?;
    assert_eq!((circle.radius()?, circle.center()?.y()?), (RADIUS, at(30.0, 1.0)?.y()?));
    let values = [&[o.clone(), z.clone(), x], &numbers(&[RADIUS, 0.5, 1.25])[..]].concat();
    let made = make("Arc3D", "createByCenter", &values)?;
    let arc = Arc3D::take(&made)?;
    assert_eq!((arc.radius()?, arc.start_angle()?, arc.end_angle()?), (RADIUS, 0.5, 1.25));
    let made = make("Cylinder", "create", &[&[o.clone(), z.clone()], &numbers(&[RADIUS])[..]].concat())?;
    let cylinder = Cylinder::take(&made)?;
    assert_eq!((cylinder.radius()?, cylinder.origin()?.z()?), (RADIUS, 1.0));
    Ok(())
}
