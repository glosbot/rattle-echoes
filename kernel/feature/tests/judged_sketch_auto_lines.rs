// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lines of constant parameter through a point of a face against OpenCascade and formulas: the cases of
//! `kernel/cases/judged/sketch-auto_lines.txt`.

#[path = "../../cases/judged.rs"]
mod judged;

use body::{Body, Shapes, Topology, cut, topology};
use feature::{End, Extrude, cone, cuboid, extrude, face_lines_at, face_place, sphere, torus};
use geom::{Curve, Frame, Segment, Spline};
use judged::{Case, Ours, compare};
use num::{Error, Result, Vec3};
use std::sync::Arc;

fn point(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

fn pin(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Result<Body> {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius })
}

fn block(shapes: &mut Shapes, low: Vec3, size: Vec3) -> Result<Body> {
    cuboid(shapes, &Frame { origin: low + size * 0.5, ..Frame::WORLD }, size)
}

/// The rows of a list of lists, which may be empty in the file.
fn rows(case: &Case, name: &str) -> Vec<Vec<f64>> {
    case.rows(name).into_iter().filter(|row| !row.is_empty()).collect()
}

fn plate(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let size = point(case.three("size"));
    let mut body = block(shapes, Vec3::ZERO, size)?;
    for hole in rows(case, "holes") {
        let at = Vec3::new(hole[0], hole[1], -2.0);
        let tool = pin(shapes, at, at + Vec3::Z * (size.z + 4.0), hole[2])?;
        body = cut(shapes, &body, &[&tool])?;
    }
    for slot in rows(case, "slots") {
        let low = Vec3::new(slot[0], slot[1], -2.0);
        let tool = block(shapes, low, Vec3::new(slot[2] - slot[0], slot[3] - slot[1], size.z + 4.0))?;
        body = cut(shapes, &body, &[&tool])?;
    }
    Ok(body)
}

fn upright(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let (origin, r, h) = (point(case.three("origin")), case.number("r"), case.number("h"));
    let mut body = pin(shapes, origin, origin + Vec3::Z * h, r)?;
    for hole in rows(case, "holes") {
        let way = if hole[0] == 0.0 { Vec3::X } else { Vec3::Y };
        let middle = origin + Vec3::Z * hole[1];
        let tool = pin(shapes, middle - way * (2.0 * r), middle + way * (2.0 * r), hole[2])?;
        body = cut(shapes, &body, &[&tool])?;
    }
    Ok(body)
}

fn outline(case: &Case) -> Spline {
    let points = case.rows("points").iter().map(|p| Vec3::new(p[0], p[1], 0.0)).collect();
    Spline { degree: 3, knots: case.list("knots"), points, weights: Vec::new() }
}

fn straight(from: Vec3, to: Vec3) -> Segment {
    let way = to - from;
    let direction = way.unit().expect("two places");
    Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: way.length() }
}

/// The outline pushed up, with the round hole along y through it.
fn wall(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let spline = outline(case);
    let (start, end) = spline.domain();
    let (first, last) = (spline.point(start), spline.point(end));
    let mut pieces = vec![Segment { curve: Curve::Spline(Arc::new(spline)), start, end }];
    let mut corners = vec![last];
    corners.extend(rows(case, "corners").iter().map(|p| Vec3::new(p[0], p[1], 0.0)));
    corners.push(first);
    for pair in corners.windows(2).filter(|pair| (pair[1] - pair[0]).length() > 1e-9) {
        pieces.push(straight(pair[0], pair[1]));
    }
    // The outer border of an area runs counter-clockwise; the open wall of the case runs the other way.
    if !rows(case, "corners").is_empty() {
        pieces.reverse();
        for piece in &mut pieces {
            std::mem::swap(&mut piece.start, &mut piece.end);
        }
    }
    let borders = [(0..).zip(pieces).collect()];
    let step = Extrude {
        place: Frame::WORLD,
        borders: &borders,
        start: 0.0,
        end: case.number("h"),
        taper: [0.0; 2],
        solid: true,
    };
    let body = extrude(shapes, &step)?;
    let [x, z, r] = case.three("hole");
    let tool = pin(shapes, Vec3::new(x, -40.0, z), Vec3::new(x, 40.0, z), r)?;
    cut(shapes, &body, &[&tool])
}

/// The first face that holds the point.
fn face_at(shapes: &Shapes, body: &Body, topology: &Topology, p: Vec3) -> Result<u32> {
    let mut refused = Error::refused("the body has no face");
    for face in 0..topology.faces.len() as u32 {
        match face_place(shapes, body, topology, face, p) {
            Ok(_) => return Ok(face),
            Err(error) => refused = error,
        }
    }
    Err(refused)
}

/// Number, length, centre and box of the pieces of one line, relative to `origin`.
fn measured(prefix: &str, pieces: &[Segment], origin: Vec3, gap: bool) -> Vec<(String, f64)> {
    let (mut length, mut centre) = (0.0, Vec3::ZERO);
    let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    let mut weight = 0.0;
    for piece in pieces {
        const STEPS: u32 = 20_000;
        let at = |i: u32| piece.curve.point(piece.start + (piece.end - piece.start) * f64::from(i) / f64::from(STEPS));
        let mut before = at(0) - origin;
        for i in 0..=STEPS {
            let p = at(i) - origin;
            for (k, x) in [p.x, p.y, p.z].into_iter().enumerate() {
                (low[k], high[k]) = (low[k].min(x), high[k].max(x));
            }
            let chord = (p - before).length();
            centre = centre + (p + before) * (chord / 2.0);
            weight += chord;
            before = p;
        }
        length += piece.length();
    }
    let (centre, low, high) =
        if pieces.is_empty() { (Vec3::ZERO, [0.0; 3], [0.0; 3]) } else { (centre * (1.0 / weight), low, high) };
    let mut values = vec![("n", pieces.len() as f64), ("length", length)];
    values.extend([("x", centre.x), ("y", centre.y), ("z", centre.z)]);
    values.extend([("lx", low[0]), ("ly", low[1]), ("lz", low[2]), ("hx", high[0]), ("hy", high[1]), ("hz", high[2])]);
    if gap {
        let size = (point(high) - point(low)).length();
        values.push(("gap", size - length));
    }
    values.into_iter().map(|(name, x)| (format!("{prefix}{name}"), x)).collect()
}

fn lines(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let origin = if case.name.starts_with("cross") || case.name == "cylinder" {
        point(case.three("origin"))
    } else {
        Vec3::ZERO
    };
    let (body, at) = match case.name.as_str() {
        name if name.contains("spline") => {
            let [t, z] = case.two("place");
            let on = outline(case).point(t);
            (wall(case, &mut shapes)?, Vec3::new(on.x, on.y, z))
        }
        name => {
            let at = point(case.three("point")) + origin;
            let body = match name {
                "cylinder" => upright(case, &mut shapes)?,
                _ if name.starts_with("cross") => upright(case, &mut shapes)?,
                "cone" | "cone_tip" => {
                    let (r, h) = (case.number("r"), case.number("h"));
                    let top = if name == "cone" { case.number("top") } else { 0.0 };
                    let bottom = End { centre: Vec3::ZERO, radius: r };
                    cone(&mut shapes, bottom, End { centre: Vec3::Z * h, radius: top })?
                }
                "ball" | "ball_pole" => sphere(&mut shapes, Vec3::X * case.number("x0"), case.number("r"))?,
                _ if name.starts_with("ball_cut") => {
                    let ball = sphere(&mut shapes, Vec3::ZERO, case.number("r"))?;
                    let low = Vec3::new(case.number("cut"), -20.0, -20.0);
                    let tool = block(&mut shapes, low, Vec3::new(30.0, 40.0, 40.0))?;
                    cut(&shapes, &ball, &[&tool])?
                }
                "ring" | "ring_cut" => {
                    let axis = feature::Axis { origin: Vec3::ZERO, direction: Vec3::Z };
                    let ring = torus(&mut shapes, &axis, case.number("major"), case.number("minor"))?;
                    if name == "ring" {
                        ring
                    } else {
                        let low = Vec3::new(case.number("cut"), -30.0, -10.0);
                        let tool = block(&mut shapes, low, Vec3::new(30.0, 60.0, 20.0))?;
                        cut(&shapes, &ring, &[&tool])?
                    }
                }
                _ => plate(case, &mut shapes)?,
            };
            (body, at)
        }
    };
    let topology = topology(&shapes, &body)?;
    let face = face_at(&shapes, &body, &topology, at)?;
    let place = face_place(&shapes, &body, &topology, face, at)?;
    let found = face_lines_at(&shapes, &body, &topology, face, place)?;
    let gap = case.name == "tiny_on_huge";
    let mut values = measured("u_", &found[0], origin, gap);
    values.extend(measured("v_", &found[1], origin, gap));
    let values: Vec<(&str, f64)> = values.iter().map(|(name, x)| (name.as_str(), *x)).collect();
    Ok(Ours::numbers(&values))
}

#[test]
fn lines_of_constant_parameter() {
    compare("sketch-auto_lines", lines);
}
