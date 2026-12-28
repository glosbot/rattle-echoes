// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Booleans of surface bodies with each other and with solids, against OpenCascade, OpenSCAD and formulas.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
mod sheet_booleans;

use body::partition::{common_sheet, crossings, cut_sheet, divide, faces_alone, join_sheets, together};
use body::{Body, Shapes, measure, topology};
use feature::{End, cone, sphere};
use geom::{Frame, Segment, Surface};
use judged::{Case, Ours, compare};
use num::{Result, Vec3};
use sheet_booleans::{arc, block, line, path, pin, sheet, vec, wall};

/// The faces of a solid that `keep` picks by their surface and centre, as a surface body.
fn faces_of(shapes: &mut Shapes, solid: &Body, keep: impl Fn(&Surface, Vec3) -> bool) -> Result<Body> {
    let parts = topology(shapes, solid)?;
    let kept = |&i: &u32| {
        let face = &parts.faces[i as usize];
        keep(&shapes.surfaces[face.surface as usize], face.centre)
    };
    let chosen: Vec<u32> = (0..parts.faces.len() as u32).filter(kept).collect();
    faces_alone(shapes, solid, &parts, &chosen)
}

fn round(shapes: &mut Shapes, solid: &Body) -> Result<Body> {
    faces_of(shapes, solid, |surface, _| !matches!(surface, Surface::Plane { .. }))
}

/// One body from its word and numbers, as `build` in the file of the cases.
fn build(shapes: &mut Shapes, kind: &str, v: &[f64]) -> Result<Body> {
    let at = |z: f64| Frame { origin: Vec3::new(0.0, 0.0, z), ..Frame::WORLD };
    Ok(match kind {
        "plate" => sheet(shapes, at(v[4]), [v[0], v[1]], [v[2], v[3]]),
        "aslant" => {
            let (sin, cos) = v[3].to_radians().sin_cos();
            let (x, y, z) = (Vec3::new(cos, 0.0, sin), Vec3::Y, Vec3::new(-sin, 0.0, cos));
            sheet(shapes, Frame { origin: vec(&v[..3]), x, y, z }, [-v[4]; 2], [v[4]; 2])
        }
        "wall" => wall(shapes, Frame::WORLD, path(&[vec![v[0], v[1]], vec![v[2], v[3]]], false), v[4], v[5])?,
        "tube" => wall(shapes, Frame::WORLD, arc(v[0], v[1], v[2], 0.0, 360.0), v[3], v[4])?,
        "xtube" => {
            let place = Frame::around(vec(&v[..3]), Vec3::X).expect("a frame");
            wall(shapes, place, arc(0.0, 0.0, v[3], 0.0, 360.0), 0.0, v[4])?
        }
        "arc" => wall(shapes, Frame::WORLD, arc(v[0], v[1], v[2], v[3], v[4]), v[5], v[6])?,
        "slot" => {
            let [x, y, half, r, z0, z1] = [v[0], v[1], v[2], v[3], v[4], v[5]];
            let up = |x: f64, y: f64| Vec3::new(x, y, 0.0);
            let bend = |x: f64, from: f64| arc(x, y, r, from, from + 180.0).remove(0).1;
            let border: Vec<(u32, Segment)> = vec![
                (0, line(up(x - half, y - r), up(x + half, y - r))),
                (1, bend(x + half, -90.0)),
                (2, line(up(x + half, y + r), up(x - half, y + r))),
                (3, bend(x - half, 90.0)),
            ];
            wall(shapes, Frame::WORLD, border, z0, z1)?
        }
        "disc" => {
            let whole = pin(shapes, v[3], 1.0, &[v[0], v[1], v[2] - 1.0], Vec3::Z)?;
            let top = v[2];
            faces_of(shapes, &whole, |surface, centre| {
                matches!(surface, Surface::Plane { .. }) && (centre.z - top).abs() < 1e-6
            })?
        }
        "cone" => {
            let end = |z: f64, radius: f64| End { centre: Vec3::new(v[0], v[1], z), radius };
            let whole = cone(shapes, end(v[2], v[3]), end(v[2] + v[5], v[4]))?;
            round(shapes, &whole)?
        }
        "ball" => {
            let whole = sphere(shapes, vec(&v[..3]), v[3])?;
            round(shapes, &whole)?
        }
        "block" => block(shapes, &v[3..], &v[..3])?,
        "pin" => pin(shapes, v[3], v[4], &v[..3], Vec3::Z)?,
        "yrod" => pin(shapes, v[3], v[4], &v[..3], Vec3::Y)?,
        "rod" => pin(shapes, v[3], v[4], &v[..3], Vec3::X)?,
        "orb" => sphere(shapes, vec(&v[..3]), v[3])?,
        other => panic!("an unknown kind of body: {other}"),
    })
}

fn area(shapes: &Shapes, body: &Body) -> Result<f64> {
    topology(shapes, body)?;
    Ok(measure(shapes, body)?.area)
}

fn sorted(mut all: Vec<f64>) -> Vec<f64> {
    all.sort_by(f64::total_cmp);
    all
}

/// Numbers under names like `area1`, `area2`.
fn numbered(values: &mut Vec<(String, Vec<f64>)>, name: &str, all: Vec<f64>) {
    values.extend(sorted(all).into_iter().enumerate().map(|(i, x)| (format!("{name}{}", i + 1), vec![x])));
}

/// Length, centre and box of curves, from many chords of each.
fn curves(all: &[Segment]) -> Ours {
    if all.is_empty() {
        return Ours::default();
    }
    const CHORDS: usize = 4000;
    let (mut length, mut first) = (0.0, Vec3::ZERO);
    let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for part in all {
        let at = |i: usize| part.curve.point(part.start + (part.end - part.start) * i as f64 / CHORDS as f64);
        for i in 0..=CHORDS {
            let p = at(i);
            for (axis, x) in [p.x, p.y, p.z].into_iter().enumerate() {
                low[axis] = low[axis].min(x);
                high[axis] = high[axis].max(x);
            }
            if i < CHORDS {
                let q = at(i + 1);
                length += (q - p).length();
                first = first + (p + q) * 0.5 * (q - p).length();
            }
        }
    }
    let centre = first * (1.0 / length);
    let values = vec![
        ("length".to_string(), vec![length]),
        ("centre".to_string(), vec![centre.x, centre.y, centre.z]),
        ("box".to_string(), [low, high].concat()),
    ];
    Ours { values, ..Ours::default() }
}

fn make(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let mut all = Vec::new();
    for letter in &["a", "b", "c", "d"][..case.number("n") as usize] {
        let kind = case.word(&format!("{letter}_kind"));
        all.push(build(&mut shapes, kind, &case.list(letter))?);
    }
    let refs: Vec<&Body> = all.iter().collect();
    let name = case.name.as_str();
    if name.starts_with("curves_") {
        return Ok(curves(&crossings(&shapes, refs[0], refs[1])?));
    }
    if name.starts_with("join_pieces_") {
        let parts = divide(&mut shapes, &refs)?;
        let mut values = vec![
            ("pieces".to_string(), vec![parts.sheets.len() as f64]),
            ("rooms".to_string(), vec![parts.solids.len() as f64]),
        ];
        let areas = parts.sheets.iter().map(|part| area(&shapes, &part.body)).collect::<Result<_>>()?;
        numbered(&mut values, "area", areas);
        let volume = |body: &Body| -> Result<f64> {
            topology(&shapes, body)?;
            Ok(measure(&shapes, body)?.volume)
        };
        numbered(&mut values, "volume", parts.solids.iter().map(|part| volume(&part.body)).collect::<Result<_>>()?);
        return Ok(Ours { values, ..Ours::default() });
    }
    let made = match name.split('_').next() {
        Some("cut") => cut_sheet(&mut shapes, refs[0], &refs[1..])?,
        Some("common") => common_sheet(&mut shapes, refs[0], refs[1])?,
        _ => join_sheets(&mut shapes, &refs)?,
    };
    let whole = together(&made);
    if name.starts_with("join_") && case.kind == "numbers" {
        let size = measure(&shapes, &whole)?;
        let list = |v: Vec3| vec![v.x, v.y, v.z];
        let mut values = vec![
            ("area".to_string(), vec![area(&shapes, &whole)?]),
            ("centre".to_string(), list(size.centre)),
            ("box".to_string(), [list(size.low), list(size.high)].concat()),
            ("parts".to_string(), vec![made.len() as f64]),
        ];
        let areas = made.iter().map(|body| area(&shapes, body)).collect::<Result<_>>()?;
        numbered(&mut values, "area", areas);
        return Ok(Ours { values, ..Ours::default() });
    }
    ours::body(&shapes, &whole)
}

#[test]
fn booleans_of_surface_bodies() {
    compare("sheet-booleans-boolean", make);
}
