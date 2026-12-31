// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Edges, faces, outlines and cuts of bodies as curves of a sketch, against OpenCascade and OpenSCAD: the cases
//! `sketch-project_*` of `kernel/cases/judged`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../feature/tests/judged_sections/parts.rs"]
#[allow(dead_code)]
mod parts;

use body::{Body, Look, Piece, Shapes, Topology, Wire, topology};
use geom::{Curve, Frame, Helix, Segment};
use judged::{Case, Ours, compare};
use num::{Result, Vec3};
use parts::{made, place, sizes, vector};
use sketch::{
    CurveKind, Drawing, Lines, Model, Part, Taken, cut_body, cut_curves, cut_faces, include, include_body,
    include_faces, project_body, project_curves, project_faces, project_outline, project_outline_of_faces,
};
use std::f64::consts::TAU;

/// The rows of a list; none for an empty list.
fn rows(case: &Case, name: &str) -> Vec<Vec<f64>> {
    let mut rows = case.rows(name);
    rows.retain(|row| !row.is_empty());
    rows
}

fn look(case: &Case) -> Look {
    let look = vector(&case.three("look"));
    if case.number("from_point") != 0.0 { Look::From(look) } else { Look::Along(look) }
}

/// The curves of a case: the kinds of `sections_parts.py`, a piece of an ellipse, and a coil.
fn curve(row: &[f64]) -> Segment {
    let a = &row[1..];
    match row[0] as u32 {
        4 => {
            let frame = Frame::new(vector(&a[2..]), vector(&a[5..]), vector(&a[8..])).expect("a place");
            let curve = Curve::Ellipse { frame, major: a[0], minor: a[1] };
            Segment { curve, start: a[11].to_radians(), end: a[12].to_radians() }
        }
        5 => {
            let frame = Frame { origin: vector(&a[3..]), ..Frame::WORLD };
            let coil = Helix::cylinder(frame, a[0], a[1], a[2]).expect("a coil");
            coil.segment(1e-7).expect("a coil")
        }
        _ => parts::curve(row),
    }
}

fn curves(case: &Case) -> Vec<Segment> {
    rows(case, "curves").iter().map(|row| curve(row)).collect()
}

/// A body of a case with its faces and edges.
struct Made {
    shapes: Shapes,
    body: Body,
    topology: Topology,
}

impl Made {
    fn new(rows: &[Vec<f64>], is_open: bool) -> Result<Made> {
        let mut shapes = Shapes::default();
        let body = if is_open { walls(&mut shapes, rows)? } else { made(&mut shapes, rows)? };
        let topology = topology(&shapes, &body)?;
        Ok(Made { shapes, body, topology })
    }

    fn model(&self) -> Model<'_> {
        Model { shapes: &self.shapes, body: &self.body, topology: &self.topology }
    }

    /// The faces with the centres that a case names.
    fn faces(&self, case: &Case) -> Vec<u32> {
        let find = |centre: &Vec<f64>| {
            let near = |face: &body::Face| (face.centre - vector(centre)).length() < 1e-3;
            self.topology.faces.iter().position(near).expect("a face with this centre") as u32
        };
        rows(case, "faces").iter().map(find).collect()
    }
}

/// Surface bodies: each row is a height and a curve that is pushed up by it.
fn walls(shapes: &mut Shapes, rows: &[Vec<f64>]) -> Result<Body> {
    let mut whole = Body { mesh: body::Mesh::default(), solid: false };
    for row in rows {
        let border = vec![(0, curve(&row[1..]))];
        let wall = feature::Extrude {
            place: Frame::WORLD,
            borders: &[border],
            start: 0.0,
            end: row[0],
            taper: [0.0; 2],
            solid: false,
        };
        let own = feature::extrude(shapes, &wall)?;
        let before = whole.mesh.points.len() as u32;
        whole.mesh.points.extend(own.mesh.points);
        whole.mesh.triangles.extend(own.mesh.triangles.iter().map(|corners| corners.map(|corner| corner + before)));
        whole.mesh.surfaces.extend(own.mesh.surfaces);
    }
    Ok(whole)
}

fn wires(taken: &Taken) -> Vec<Wire> {
    let piece = |curve: &Segment| Piece { curve: curve.clone(), faces: Vec::new(), others: Vec::new() };
    taken.curves.iter().map(|own| Wire { pieces: vec![piece(&own.shape)], closed: false }).collect()
}

/// Length, centre and box of the curves, and how many points there are. Everything lies in the plane, no two curves lie on
/// each other, and a drawing gives the same curves back.
fn measured(taken: &Taken) -> Ours {
    for own in &taken.curves {
        let (low, high) = own.shape.bounds();
        assert!(low.z == 0.0 && high.z == 0.0, "a curve leaves the plane: {low:?} {high:?}");
        assert!(!own.of.is_empty(), "a curve comes from nowhere");
    }
    apart(taken);
    drawn(taken);
    let mut ours = parts::measured(&wires(taken));
    ours.values.push(("single".to_string(), vec![taken.points.len() as f64]));
    if let [first, rest @ ..] = &taken.points[..]
        && taken.curves.is_empty()
    {
        let sum = rest.iter().fold(first.shape, |sum, point| sum + point.shape);
        let middle = sum / taken.points.len() as f64;
        let spread = taken.points.iter().map(|point| point.shape.dot(point.shape)).sum();
        ours.values.push(("middle".to_string(), vec![middle.x, middle.y, middle.z]));
        ours.values.push(("spread".to_string(), vec![spread]));
    }
    ours
}

fn along(curve: &Segment, share: f64) -> Vec3 {
    curve.curve.point(curve.start + (curve.end - curve.start) * share)
}

/// No piece of a curve lies on another one: of a hundred places on each at most those at a crossing do.
fn apart(taken: &Taken) {
    for (i, one) in taken.curves.iter().enumerate() {
        for other in &taken.curves[i + 1..] {
            let on = |share: f64| {
                let p = along(&one.shape, share);
                (other.shape.curve.point(other.shape.nearest(p)) - p).length() < 1e-5
            };
            let places: Vec<bool> = (1..100).map(|k| on(f64::from(k) / 100.0)).collect();
            let longest = places.split(|is_on| !is_on).map(<[bool]>::len).max().unwrap_or(0);
            assert!(longest < 4, "two curves lie on each other: {one:?} {other:?}");
        }
    }
}

/// The curves drawn into a sketch are the same curves, and all are reference curves.
fn drawn(taken: &Taken) {
    let mut drawing = Drawing::default();
    let drawn = taken.draw(&mut drawing);
    assert_eq!((drawn.curves.len(), drawn.points.len()), (taken.curves.len(), taken.points.len()));
    for (own, there) in taken.curves.iter().zip(&drawn.curves) {
        assert!(drawing.curves[there.shape as usize].reference);
        let curve = drawing.segment(there.shape).expect("a drawn curve");
        assert!((curve.length() - own.shape.length()).abs() < 3e-5, "{curve:?} {own:?}");
        for i in 0..=20 {
            let p = along(&own.shape, f64::from(i) / 20.0);
            let far = (curve.curve.point(curve.nearest(p)) - p).length();
            assert!(far < 2e-5, "a drawn curve lies {far} mm beside the projected one");
        }
    }
}

#[test]
fn edge() {
    compare("sketch-project_edge", |case| {
        let taken = project_curves(&place(case), &curves(case), look(case))?;
        Ok::<_, num::Error>(measured(&taken))
    });
}

#[test]
fn body_and_faces() {
    compare("sketch-project_body", |case| {
        let made = Made::new(&rows(case, "parts"), false)?;
        let faces = made.faces(case);
        let taken = if faces.is_empty() {
            project_body(&made.model(), Lines::All, &place(case), look(case))?
        } else {
            project_faces(&made.model(), &faces, &place(case), look(case))?
        };
        Ok::<_, num::Error>(measured(&taken))
    });
}

/// The area of closed borders by Green's formula, with its first moments: half the sum of x dy - y dx.
fn green(curve: &Segment) -> (f64, Vec3) {
    let mut sum = (0.0, Vec3::ZERO);
    let mut stops: Vec<f64> = (0..=256).map(|i| f64::from(i) / 256.0).collect();
    if let Curve::Spline(spline) = &curve.curve {
        let share = |knot: &f64| (knot - curve.start) / (curve.end - curve.start);
        stops.extend(spline.knots.iter().map(share).filter(|s| *s > 0.0 && *s < 1.0));
        stops.sort_by(f64::total_cmp);
    }
    // Three places of Gauss in each step
    let places = [(-0.6f64.sqrt(), 5.0 / 9.0), (0.0, 8.0 / 9.0), (0.6f64.sqrt(), 5.0 / 9.0)];
    for two in stops.windows(2) {
        let half = (two[1] - two[0]) / 2.0;
        for (at, weight) in places {
            let share = two[0] + half * (1.0 + at);
            let [p, way, _] = curve.curve.derivatives(curve.start + (curve.end - curve.start) * share);
            let part = p.cross(way).z / 2.0 * weight * half * (curve.end - curve.start);
            sum = (sum.0 + part, sum.1 + p * (part * 2.0 / 3.0));
        }
    }
    sum
}

/// Areas and holes of closed borders that follow each other.
fn sheets(taken: &Taken) -> Ours {
    if taken.curves.is_empty() {
        return Ours::default();
    }
    drawn(taken);
    let (mut areas, mut holes, mut size, mut moment, mut length) = (0.0, 0.0, 0.0, Vec3::ZERO, 0.0);
    let mut own = 0.0;
    let mut first = taken.curves[0].shape.start_point();
    for (i, piece) in taken.curves.iter().enumerate() {
        let (part, about) = green(&piece.shape);
        (own, size, moment, length) = (own + part, size + part, moment + about, length + sizes(&piece.shape).0);
        let end = piece.shape.end_point();
        if (end - first).length() < 1e-5 {
            if own > 0.0 {
                areas += 1.0
            } else {
                holes += 1.0
            }
            own = 0.0;
            if let Some(next) = taken.curves.get(i + 1) {
                first = next.shape.start_point();
            }
        } else {
            let next = taken.curves.get(i + 1).expect("an outline does not close");
            assert!((next.shape.start_point() - end).length() < 1e-5, "an outline has a gap");
        }
    }
    let [low_x, low_y, _, high_x, high_y, _] = parts::around(taken.curves.iter().map(|piece| &piece.shape));
    let centre = moment / size;
    let values = vec![
        ("area".to_string(), vec![size]),
        ("border".to_string(), vec![length]),
        ("centre".to_string(), vec![centre.x, centre.y, 0.0]),
        ("box".to_string(), vec![low_x, low_y, 0.0, high_x, high_y, 0.0]),
        ("areas".to_string(), vec![areas]),
        ("holes".to_string(), vec![holes]),
    ];
    Ours { values, ..Ours::default() }
}

#[test]
fn outline() {
    compare("sketch-project_outline", |case| {
        let made = Made::new(&rows(case, "parts"), case.number("open") != 0.0)?;
        let faces = made.faces(case);
        let taken = if faces.is_empty() {
            project_outline(&[made.model()], &place(case), look(case))?
        } else {
            project_outline_of_faces(&made.model(), &faces, &place(case), look(case))?
        };
        Ok::<_, num::Error>(sheets(&taken))
    });
}

/// The same solids as if they were surface bodies: the way that asks every area has to give the same outline.
#[test]
fn outline_of_all_faces() {
    compare("sketch-project_outline", |case| {
        let mut made = Made::new(&rows(case, "parts"), case.number("open") != 0.0)?;
        made.body.solid = false;
        let faces = made.faces(case);
        let all: Vec<u32> = (0..made.topology.faces.len() as u32).collect();
        let faces = if faces.is_empty() { &all } else { &faces };
        Ok::<_, num::Error>(sheets(&project_outline_of_faces(&made.model(), faces, &place(case), look(case))?))
    });
}

#[test]
fn cut() {
    compare("sketch-project_cut", |case| {
        let given = curves(case);
        if !given.is_empty() {
            return Ok(measured(&cut_curves(&given, &place(case))?));
        }
        let made = Made::new(&rows(case, "parts"), case.number("open") != 0.0)?;
        let faces = made.faces(case);
        let taken = if faces.is_empty() {
            cut_body(&made.model(), &place(case))?
        } else {
            cut_faces(&made.model(), &faces, &place(case))?
        };
        Ok::<_, num::Error>(measured(&taken))
    });
}

#[test]
fn space() {
    compare("sketch-project_space", |case| {
        let given = curves(case);
        let place = place(case);
        let taken = if given.is_empty() {
            let made = Made::new(&rows(case, "parts"), false)?;
            let faces = made.faces(case);
            if faces.is_empty() {
                include_body(&made.model(), &place)?
            } else {
                include_faces(&made.model(), &faces, &place)?
            }
        } else {
            let mut taken = Taken::default();
            for (curve, number) in given.iter().zip(0..) {
                let shape = include(&place, curve)?;
                taken.curves.push(sketch::Piece { shape, of: vec![Part::Curve(number)] });
            }
            taken
        };
        drawn(&taken);
        let mut drawing = Drawing::default();
        taken.draw(&mut drawing);
        assert!(drawing.curves.iter().all(|curve| curve.kind != CurveKind::Gone));
        Ok::<_, num::Error>(parts::measured(&wires(&taken)))
    });
}

/// A whole circle is as long as `TAU` radii: the formulas of the cases rest on this.
#[test]
fn sizes_are_right() {
    let circle = Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: 3.0 }, start: 0.0, end: TAU };
    assert!((sizes(&circle).0 - 3.0 * TAU).abs() < 1e-12);
    assert!((green(&circle).0 - 4.5 * TAU).abs() < 1e-9);
}
