// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sheet metal from and to solids: faces and edges that are not there, sizes that are none, bodies that are no sheet.

use crate::rules::{INF, NAN, done, plate};
use crate::table::{Row, run};
use body::{Body, Shapes};
use feature::cuboid;
use geom::Frame;
use num::{Result, Vec3};
use sheet::{Rule, Sheet, rip_between, rip_edge, rip_face, wall_thickness};

const NO: u32 = 4_000_000_000;

fn block(shapes: &mut Shapes) -> Result<Body> {
    cuboid(shapes, &Frame::WORLD, Vec3::new(20.0, 20.0, 20.0))
}

fn on<T>(call: fn(&mut Shapes, &Body) -> Result<T>) -> Result<()> {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes)?;
    done(call(&mut shapes, &body))
}

/// A call on a body whose shapes are others.
fn elsewhere<T>(call: fn(&mut Shapes, &Body) -> Result<T>) -> Result<()> {
    let body = block(&mut Shapes::default())?;
    done(call(&mut Shapes::default(), &body))
}

#[test]
fn solids() {
    let rows: &[Row] = &[
        ("thickness face", || on(|s, b| wall_thickness(s, b, NO)), "no face"),
        ("thickness empty", || done(wall_thickness(&Shapes::default(), &empty_body(), 0)), "no face"),
        ("thickness other shapes", || elsewhere(|s, b| wall_thickness(s, b, 0)), ""),
        ("from_solid face", || on(|s, b| Sheet::from_solid(s, b, NO, &Rule::new(20.0), None)), "no face"),
        ("from_solid rule", || on(|s, b| Sheet::from_solid(s, b, 0, &Rule::new(NAN), None)), "thickness"),
        ("from_solid sharp", || on(|s, b| Sheet::from_solid(s, b, 0, &Rule::new(20.0), Some(-1.0))), "radius"),
        ("from_solid sharp NaN", || on(|s, b| Sheet::from_solid(s, b, 0, &Rule::new(20.0), Some(NAN))), "radius"),
        ("from_solid sharp huge", || on(|s, b| Sheet::from_solid(s, b, 0, &Rule::new(20.0), Some(1e300))), ""),
        ("from_solid thick", || on(|s, b| Sheet::from_solid(s, b, 0, &Rule::new(1.0), None)), "thick"),
        ("from_solid other shapes", || elsewhere(|s, b| Sheet::from_solid(s, b, 0, &Rule::new(20.0), None)), ""),
        ("rip_edge edge", || on(|s, b| rip_edge(s, b, NO, 0, 1.0, 0.5)), "no such edge"),
        ("rip_edge face", || on(|s, b| rip_edge(s, b, 0, NO, 1.0, 0.5)), "border"),
        ("rip_edge gap 0", || on(|s, b| rip_edge(s, b, 0, 0, 1.0, 0.0)), "gap"),
        ("rip_edge thickness NaN", || on(|s, b| rip_edge(s, b, 0, 0, NAN, 0.5)), "thickness"),
        ("rip_edge other shapes", || elsewhere(|s, b| rip_edge(s, b, 0, 0, 1.0, 0.5)), ""),
        ("rip_face face", || on(|s, b| rip_face(s, b, NO, 1.0)), "no face"),
        ("rip_face thickness", || on(|s, b| rip_face(s, b, 0, -1.0)), "thickness"),
        ("rip_face huge", || on(|s, b| rip_face(s, b, 0, 1e300)), ""),
        ("rip_face none behind", || on(|s, b| rip_face(s, b, 0, 1.0)), "no inner face"),
        ("rip_face other shapes", || elsewhere(|s, b| rip_face(s, b, 0, 1.0)), ""),
        ("rip_between face", || on(|s, b| rip_between(s, b, NO, [Vec3::ZERO; 2], 1.0, 0.5)), "no face"),
        ("rip_between off", || on(|s, b| rip_between(s, b, 0, [Vec3::new(NAN, 0.0, 0.0); 2], 1.0, 0.5)), "on the face"),
        ("rip_between gap huge", || on(|s, b| rip_between(s, b, 0, [Vec3::ZERO; 2], 1.0, INF)), "gap"),
        ("flat body huge share", || done(plate().body_at(&mut Shapes::default(), &[1.0])), "share"),
    ];
    run(rows);
}

/// A body without any face.
fn empty_body() -> Body {
    let mut shapes = Shapes::default();
    let mut body = block(&mut shapes).unwrap();
    body.mesh = Default::default();
    body
}
