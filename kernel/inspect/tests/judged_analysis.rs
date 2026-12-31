// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The questions of `inspect` against OpenCascade, and hulls against OpenSCAD: `cases/judges/ops/analysis_*.py`.

#[path = "../../cases/judged.rs"]
mod judged; // reads its file under CARGO_MANIFEST_DIR; Rattle hands on only names that a file of the crate says
#[path = "../../cases/ours.rs"]
mod ours; // measures a `body::Body`

mod help;

use body::{Body, Mesh, Shapes, join, topology};
use feature::{Axis, End, Radius, Revolve, Rounding, cone, fillet, revolve, sphere, torus};
use geom::{Curve, Frame, Segment, Surface};
use help::*;
use inspect::{Hull, Subject, Walls};
use judged::{Case, Ours};
use num::{Error, Result, Vec3};
use std::collections::HashMap;
use std::f64::consts::FRAC_PI_2;

fn at(row: &[f64]) -> Vec3 {
    Vec3::new(row[0], row[1], row[2])
}

fn rounded(s: &mut Shapes, sharp: Body, radius: f64, is_it: impl Fn(Vec3, Vec3) -> bool) -> Result<Body> {
    let faces = topology(s, &sharp)?;
    let edges: Vec<u32> = (0..faces.edges.len() as u32)
        .filter(|&e| {
            let curve = &faces.edges[e as usize].curve;
            is_it(curve.start_point(), curve.end_point())
        })
        .collect();
    let rounding = Rounding { edges, radius: Radius::Constant(radius), smooth: false };
    fillet(s, &sharp, &faces, &[rounding], false)
}

/// The shape of a case; the same as `shape` in `ops/analysis_help`.
fn build(s: &mut Shapes, word: &str, size: &[f64]) -> Result<Body> {
    let v = Vec3::new;
    match word {
        "box" => block(s, Vec3::ZERO, at(size)),
        "wedge" => {
            let top = size[0] * size[1].to_radians().tan();
            prism(s, &[polygon(&[[0.0, 0.0], [size[0], 0.0], [size[0], top]])], 0.0, size[2])
        }
        "tube" => prism(s, &[circle([0.0, 0.0], size[0], false), circle([size[2], 0.0], size[1], true)], 0.0, size[3]),
        "ellipse" => prism(s, &[ellipse(size[0], size[1])], 0.0, size[2]),
        "rod" => prism(s, &[circle([0.0, 0.0], size[0], false)], 0.0, size[1]),
        "sphere" => sphere(s, Vec3::ZERO, size[0]),
        "torus" => torus(s, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, size[0], size[1]),
        "cone" => {
            cone(s, End { centre: Vec3::ZERO, radius: size[0] }, End { centre: v(0.0, 0.0, size[2]), radius: size[1] })
        }
        "cubeball" => {
            let cube = block(s, v(-size[0], -size[0], -size[0]), v(size[0], size[0], size[0]))?;
            let ball = sphere(s, Vec3::ZERO, size[1])?;
            without(s, &cube, &[&ball])
        }
        "slot" => {
            let [w, d, h, wide, floor] = [size[0], size[1], size[2], size[3], size[4]];
            let whole = block(s, Vec3::ZERO, v(w, d, h))?;
            let cut = block(s, v((w - wide) / 2.0, -1.0, floor), v((w + wide) / 2.0, d + 1.0, floor + h))?;
            without(s, &whole, &[&cut])
        }
        "ledge" => {
            let top = block(s, v(0.0, 0.0, 20.0), v(30.0, 30.0, 25.0))?;
            let leg = block(s, v(10.0, 10.0, 0.0), v(20.0, 20.0, 20.5))?;
            join(s, &[&top, &leg])
        }
        "drilled" => {
            let plate = block(s, Vec3::ZERO, v(size[0], size[1], size[2]))?;
            let drill = prism(s, &[circle([size[3], size[4]], size[5], false)], -1.0, size[2] + 1.0)?;
            without(s, &plate, &[&drill])
        }
        "step" => {
            let foot = block(s, Vec3::ZERO, v(40.0, 30.0, 10.0))?;
            let high = block(s, Vec3::ZERO, v(20.0, 30.0, 25.0))?;
            let sharp = join(s, &[&foot, &high])?;
            if size[0] == 0.0 {
                return Ok(sharp);
            }
            let upper = |p: Vec3| (p.x - 20.0).abs() < 1e-7 && (p.z - 25.0).abs() < 1e-7;
            rounded(s, sharp, size[0], |a, b| upper(a) && upper(b))
        }
        "rodfillet" => {
            let rod = prism(s, &[circle([0.0, 0.0], size[0], false)], 0.0, size[1])?;
            rounded(s, rod, size[2], |a, _| (a.z - size[1]).abs() < 1e-7)
        }
        "spheroid" => {
            // The plane of the outline: x across, y up the axis of the body.
            let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
            let curve = Curve::Ellipse { frame: Frame::WORLD, major: size[0], minor: size[1] };
            let border = vec![
                (0, Segment { curve, start: -FRAC_PI_2, end: FRAC_PI_2 }),
                (1, line(v(0.0, size[1], 0.0), v(0.0, -size[1], 0.0))),
            ];
            let step = Revolve {
                place,
                borders: &[border],
                axis: Axis { origin: Vec3::ZERO, direction: Vec3::Z },
                start: 0.0,
                end: std::f64::consts::TAU,
                solid: true,
            };
            revolve(s, &step)
        }
        "lshape" => {
            let [a, b, t, h] = [size[0], size[1], size[2], size[3]];
            prism(s, &[polygon(&[[0.0, 0.0], [a, 0.0], [a, t], [t, t], [t, b], [0.0, b]])], 0.0, h)
        }
        "taper" => {
            let side = size[0];
            let step = feature::Extrude {
                place: Frame::WORLD,
                borders: &[polygon(&[[0.0, 0.0], [side, 0.0], [side, side], [0.0, side]])],
                start: 0.0,
                end: size[1],
                taper: [0.0, -size[2].to_radians()],
                solid: true,
            };
            feature::extrude(s, &step)
        }
        _ => Err(Error::argument(format!("no shape {word}"))),
    }
}

fn numbers(values: Vec<(String, f64)>) -> Ours {
    Ours { values: values.into_iter().map(|(name, x)| (name, vec![x])).collect(), ..Ours::default() }
}

/// The body of a case, ready to be asked.
fn asked(case: &Case, ask: impl Fn(&Subject, &Case) -> Result<Vec<(String, f64)>>) -> Result<Ours> {
    let part = made(|s| build(s, case.word("shape"), &case.list("size")))?;
    let subject = part.subject()?;
    Ok(numbers(ask(&subject, case)?))
}

fn places(case: &Case) -> Vec<(Vec3, Vec3)> {
    case.rows("points").iter().zip(&case.rows("ways")).map(|(p, w)| (at(p), at(w))).collect()
}

#[test]
fn analysis_wall() {
    judged::compare("analysis_wall", |case| {
        asked(case, |subject, case| {
            let is_gap = case.number("gap") == 1.0;
            let mut found = Vec::new();
            for (i, (p, way)) in places(case).into_iter().enumerate() {
                let spot = spot(subject, p, way)?;
                for (name, by) in [("ray", Walls::Ray), ("ball", Walls::Ball)] {
                    let wall = if is_gap { subject.gap(&spot, by)? } else { subject.wall(&spot, by)? };
                    if let Some(wall) = wall {
                        found.push((format!("{name}{i}"), wall.thickness));
                    }
                }
            }
            Ok(found)
        })
    });
}

#[test]
fn analysis_bend() {
    judged::compare("analysis_bend", |case| {
        asked(case, |subject, case| {
            let mut found = Vec::new();
            for (i, (p, way)) in places(case).into_iter().enumerate() {
                let bend = subject.bend(&spot(subject, p, way)?)?.ok_or_else(|| Error::limit("no bend"))?;
                found.push((format!("least{i}"), bend.least));
                found.push((format!("most{i}"), bend.most));
            }
            Ok(found)
        })
    });
}

#[test]
fn analysis_slant() {
    judged::compare("analysis_slant", |case| {
        asked(case, |subject, case| {
            let pull = at(&case.list("pull")).unit().ok_or_else(|| Error::argument("no pull"))?;
            let radius = case.number("radius");
            let mut found = Vec::new();
            for (i, (p, way)) in places(case).into_iter().enumerate() {
                let spot = spot(subject, p, way)?;
                let values = [
                    ("slant", spot.slant(pull)?),
                    ("over", spot.overhang(pull)?),
                    ("seen", f64::from(u8::from(subject.is_seen(&spot, pull)?))),
                    ("reach", f64::from(u8::from(subject.is_reached(&spot, pull, radius)?))),
                    ("drop", subject.drop(&spot, pull)?),
                ];
                found.extend(values.map(|(name, value)| (format!("{name}{i}"), value)));
            }
            Ok(found)
        })
    });
}

#[test]
fn analysis_seam() {
    judged::compare("analysis_seam", |case| {
        asked(case, |subject, case| {
            let mut found = Vec::new();
            for (i, row) in case.rows("points").iter().enumerate() {
                let p = at(row);
                let edges = &subject.topology().edges;
                let through = (0..edges.len() as u32).find(|&e| {
                    let edge = &edges[e as usize];
                    let curve = &edge.curve;
                    edge.faces.len() == 2
                        && edge.faces[0] != edge.faces[1]
                        && (curve.curve.point(curve.nearest(p)) - p).length() < 1e-6
                });
                let edge = through.ok_or_else(|| Error::argument("no edge at the point"))?;
                let border = subject.border(edge, edges[edge as usize].curve.nearest(p))?;
                let is_smooth = border.kink <= 1e-7;
                found.push((format!("kink{i}"), if is_smooth { 0.0 } else { border.kink }));
                found.push((format!("fold{i}"), if is_smooth { 0.0 } else { border.fold }));
                found.push((format!("jump{i}"), border.jump().ok_or_else(|| Error::limit("no bend"))?));
            }
            Ok(found)
        })
    });
}

#[test]
fn analysis_gap() {
    judged::compare("analysis_gap", |case| {
        asked(case, |subject, case| {
            let rows = case.rows("points");
            rows.iter().enumerate().map(|(i, p)| Ok((format!("d{i}"), subject.away(at(p))?.distance))).collect()
        })
    });
}

/// The triangles of a hull as a body, with one plane for each of its sides.
fn solid_of(shapes: &mut Shapes, hull: &Hull) -> Result<Body> {
    let mut mesh = Mesh::default();
    let mut corners = HashMap::new();
    let mut planes: Vec<(Vec3, f64, u32)> = Vec::new();
    for triangle in &hull.triangles {
        let numbers = triangle.map(|p| {
            let key = [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()];
            *corners.entry(key).or_insert_with(|| {
                mesh.points.push(p);
                mesh.points.len() as u32 - 1
            })
        });
        let [a, b, c] = *triangle;
        let normal = (b - a).cross(c - a).unit().ok_or_else(|| Error::broken("a flat triangle"))?;
        let far = normal.dot(a);
        let known = planes.iter().find(|(n, f, _)| (*n - normal).length() < 1e-9 && (f - far).abs() < 1e-9);
        let surface = match known {
            Some(&(_, _, number)) => number,
            None => {
                let frame = Frame::around(a, normal).ok_or_else(|| Error::broken("a flat triangle"))?;
                let number = shapes.surfaces.len() as u32;
                shapes.surfaces.push(Surface::Plane { frame });
                planes.push((normal, far, number));
                number
            }
        };
        mesh.triangles.push(numbers);
        mesh.surfaces.push(surface);
    }
    Ok(Body { mesh, solid: true })
}

/// The points of which the hull of a case is made.
fn corners_of(case: &Case) -> Result<Vec<Vec3>> {
    let rows = case.rows("rows");
    let mut shapes = Shapes::default();
    Ok(match case.word("shape") {
        "boxes" => {
            let mut boxes = Vec::new();
            for row in &rows {
                boxes.push(block(&mut shapes, at(row), at(&row[3..]))?);
            }
            // The blocks overlap or are apart: the hull of all their corners is that of their union.
            boxes.iter().flat_map(|body| body.mesh.points.clone()).collect()
        }
        "prism" => {
            let outline: Vec<[f64; 2]> = rows[1..].iter().map(|row| [row[0], row[1]]).collect();
            let body = prism(&mut shapes, &[polygon(&outline)], 0.0, rows[0][0])?;
            body.mesh.points
        }
        _ => rows.iter().map(|row| at(row)).collect(),
    })
}

#[test]
fn analysis_hull() {
    judged::compare("analysis_hull", |case| -> Result<Ours> {
        let hull = Hull::of(&corners_of(case)?)?;
        let mut shapes = Shapes::default();
        let body = solid_of(&mut shapes, &hull)?;
        ours::body(&shapes, &body)
    });
}
