// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Solids of even thickness turned into sheet metal, against OpenCascade, OpenSCAD and formulas
//! (`cases/judged/sheet-metal-solid.txt`), and what cannot become a sheet.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, topology};
use feature::{Extrude, cuboid, extrude, sphere};
use geom::{Curve, Frame, Segment, Surface};
use judged::Case;
use num::{Result, Vec3};
use sheet::*;

fn straight(a: Vec3, b: Vec3) -> Segment {
    let way = b - a;
    Segment { curve: Curve::Line { origin: a, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

fn arc(centre: Vec3, radius: f64, from: f64, to: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame { origin: centre, ..Frame::WORLD }, radius }, start: from, end: to }
}

/// The section with sharp corners: the line, and the same line at the thickness beside it.
fn section(case: &Case) -> Vec<Segment> {
    let t = case.number("t") * if case.word("left") == "1" { 1.0 } else { -1.0 };
    let rows = case.rows("line");
    // Of each piece its ends on both sides, as if it were alone
    let mut found: Vec<[Segment; 2]> = rows
        .iter()
        .map(|p| {
            if p[0] == 1.0 {
                let (centre, angles) = (Vec3::new(p[1], p[2], 0.0), [p[4].to_radians(), p[5].to_radians()]);
                let other = if angles[1] > angles[0] { p[3] - t } else { p[3] + t };
                [p[3], other].map(|radius| arc(centre, radius, angles[0], angles[1]))
            } else {
                let (a, b) = (Vec3::new(p[1], p[2], 0.0), Vec3::new(p[3], p[4], 0.0));
                let off = Vec3::Z.cross((b - a).unit().unwrap()) * t;
                [straight(a, b), straight(a + off, b + off)]
            }
        })
        .collect();
    // At a sharp corner the lines beside it end where they cross
    for i in 1..found.len() {
        let (one, two) = (found[i - 1][1].clone(), found[i][1].clone());
        if let (Curve::Line { direction: d, .. }, Curve::Line { direction: e, .. }) = (&one.curve, &two.curve) {
            let (p, q) = (one.start_point(), two.start_point());
            let corner = p + *d * ((q - p).cross(*e).z / d.cross(*e).z);
            found[i - 1][1] = straight(p, corner);
            found[i][1] = straight(corner, two.end_point());
        }
    }
    let there: Vec<Segment> = found.iter().map(|pair| pair[0].clone()).collect();
    let back: Vec<Segment> = found.iter().rev().map(|pair| pair[1].reversed()).collect();
    let mut border = there.clone();
    border.push(straight(there[there.len() - 1].end_point(), back[0].start_point()));
    border.extend(back.iter().cloned());
    border.push(straight(back[back.len() - 1].end_point(), there[0].start_point()));
    if t < 0.0 {
        border = border.iter().rev().map(Segment::reversed).collect();
    }
    border
}

fn profile(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let border = section(case).into_iter().enumerate().map(|(i, piece)| (i as u32, piece)).collect();
    let [start, end] = case.two("reach");
    extrude(shapes, &Extrude { place: Frame::WORLD, borders: &[border], start, end, taper: [0.0; 2], solid: true })
}

/// A floor and four walls of blocks, sharp everywhere.
fn open_box(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let (t, free, [x, y, z]) = (case.number("t"), case.number("free"), case.three("size"));
    let mut block = |low: [f64; 3], high: [f64; 3]| {
        let (low, high) = (Vec3::new(low[0], low[1], low[2]), Vec3::new(high[0], high[1], high[2]));
        cuboid(shapes, &Frame { origin: (low + high) * 0.5, ..Frame::WORLD }, high - low)
    };
    let parts = [
        block([0.0, free, 0.0], [x, y - free, t])?,
        block([free, 0.0, 0.0], [x - free, y, t])?,
        block([free, 0.0, 0.0], [x - free, t, z])?,
        block([free, y - t, 0.0], [x - free, y, z])?,
        block([0.0, free, 0.0], [t, y - free, z])?,
        block([x - t, free, 0.0], [x, y - free, z])?,
    ];
    let whole = body::join(shapes, &parts.iter().collect::<Vec<_>>())?;
    let mut tools = Vec::new();
    for hole in case.rows("holes") {
        let border = vec![(0, arc(Vec3::new(hole[0], hole[1], 0.0), hole[2], 0.0, std::f64::consts::TAU))];
        let along = Extrude {
            place: Frame::WORLD,
            borders: &[border],
            start: -1.0,
            end: t + 1.0,
            taper: [0.0; 2],
            solid: true,
        };
        tools.push(extrude(shapes, &along)?);
    }
    body::cut(shapes, &whole, &tools.iter().collect::<Vec<_>>())
}

/// The largest flat face whose normal is not along `not`.
fn seed(shapes: &Shapes, body: &Body, not: Option<Vec3>) -> u32 {
    let parts = topology(shapes, body).unwrap();
    let mut best = (0.0, 0);
    for (i, face) in parts.faces.iter().enumerate() {
        let Surface::Plane { frame } = &shapes.surfaces[face.surface as usize] else { continue };
        if not.is_none_or(|n| frame.z.dot(n).abs() < 0.5) && face.area > best.0 {
            best = (face.area, i as u32);
        }
    }
    best.1
}

#[test]
fn solid_cases() {
    judged::compare("sheet-metal-solid", |case| {
        let mut shapes = Shapes::default();
        let is_profile = case.word("kind") == "profile";
        let solid = if is_profile { profile(&mut shapes, case)? } else { open_box(&mut shapes, case)? };
        let face = seed(&shapes, &solid, is_profile.then_some(Vec3::Z));
        let thickness = wall_thickness(&shapes, &solid, face)?;
        assert!((thickness - case.number("t")).abs() < 1e-9, "{}: {thickness} thick", case.name);
        let sheet = Sheet::from_solid(&mut shapes, &solid, face, &Rule::new(thickness), Some(case.number("r")))?;
        let body = sheet.body(&mut shapes)?;
        ours::body(&shapes, &body)
    });
}

#[test]
fn solids_that_are_no_sheet() {
    let mut shapes = Shapes::default();
    let block = |shapes: &mut Shapes, at: Vec3, size: Vec3| {
        cuboid(shapes, &Frame { origin: at, ..Frame::WORLD }, size).unwrap()
    };
    let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(60.0, 40.0, 2.0));
    let face = seed(&shapes, &plate, None);
    let rule = Rule::new(2.0);
    assert!(Sheet::from_solid(&mut shapes, &plate, face, &rule, None).is_ok());
    assert!(Sheet::from_solid(&mut shapes, &plate, face, &Rule::new(3.0), None).is_err(), "another thickness");
    assert!(Sheet::from_solid(&mut shapes, &plate, 99, &rule, None).is_err(), "no such face");
    // A boss on the plate, a rib as thick as the plate that divides it, and a closed box
    let boss = block(&mut shapes, Vec3::new(0.0, 0.0, 3.0), Vec3::new(10.0, 10.0, 6.0));
    let rib = block(&mut shapes, Vec3::new(0.0, 0.0, 9.0), Vec3::new(2.0, 40.0, 20.0));
    for more in [boss, rib] {
        let body = body::join(&shapes, &[&plate, &more]).unwrap();
        let face = seed(&shapes, &body, None);
        assert!(Sheet::from_solid(&mut shapes, &body, face, &rule, Some(1.0)).is_err());
    }
    let whole = block(&mut shapes, Vec3::ZERO, Vec3::new(40.0, 30.0, 20.0));
    let hollow = block(&mut shapes, Vec3::ZERO, Vec3::new(36.0, 26.0, 16.0));
    let closed = body::cut(&shapes, &whole, &[&hollow]).unwrap();
    let face = seed(&shapes, &closed, None);
    assert!(Sheet::from_solid(&mut shapes, &closed, face, &rule, Some(1.0)).is_err(), "a closed box");
    let ball = sphere(&mut shapes, Vec3::ZERO, 10.0).unwrap();
    assert!(Sheet::from_solid(&mut shapes, &ball, 0, &rule, Some(1.0)).is_err(), "a ball");
}
