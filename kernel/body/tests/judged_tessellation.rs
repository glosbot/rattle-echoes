// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The triangles of `body::triangles` against OpenCascade, OpenSCAD and formulas.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::measure::inertia;
use body::triangles::{Fineness, Steps, Triangles, triangles};
use body::{Body, Mesh, Shapes, Topology, cut, join, measure, topology};
use feature::{Axis, End, Extrude, Radius, Rounding, cone, cuboid, extrude, fillet, sphere, torus};
use geom::{Curve, Frame, Segment, Spline};
use judged::{Case, Ours};
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn point([x, y, z]: [f64; 3]) -> Vec3 {
    v(x, y, z)
}

fn pin(shapes: &mut Shapes, from: Vec3, height: f64, radius: f64) -> Result<Body> {
    let top = from + v(0.0, 0.0, height);
    cone(shapes, End { centre: from, radius }, End { centre: top, radius })
}

fn block(shapes: &mut Shapes, middle: Vec3, size: [f64; 3]) -> Result<Body> {
    cuboid(shapes, &Frame { origin: middle, ..Frame::WORLD }, point(size))
}

/// A plate around `middle` with bores along z.
fn plate(shapes: &mut Shapes, case: &Case, middle: Vec3) -> Result<Body> {
    let size = case.three("size");
    let base = block(shapes, middle, size)?;
    let (x, y) = (case.list("x"), case.list("y"));
    let mut pins = Vec::new();
    for ((x, y), r) in x.iter().zip(&y).zip(case.list("radii")) {
        let from = middle + v(*x, *y, -size[2] / 2.0 - 1.0);
        pins.push(pin(shapes, from, size[2] + 2.0, r)?);
    }
    cut(shapes, &base, &pins.iter().collect::<Vec<_>>())
}

/// The bodies of the cases of `tessellation_fits` and `tessellation_surface`.
fn shaped(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    Ok(match case.word("body") {
        "plate" => plate(shapes, case, point(case.three("at")))?,
        "crossing" => {
            let (size, r, other) = (case.number("size"), case.number("r"), case.number("other"));
            let base = block(shapes, Vec3::ZERO, [size; 3])?;
            let along_z = pin(shapes, v(0.0, 0.0, -size / 2.0 - 1.0), size + 2.0, r)?;
            let ends = [-size / 2.0 - 1.0, size / 2.0 + 1.0].map(|x| End { centre: v(x, 0.0, 0.0), radius: other });
            let along_x = cone(shapes, ends[0], ends[1])?;
            cut(shapes, &base, &[&along_z, &along_x])?
        }
        "ball" => sphere(shapes, point(case.three("at")), case.number("r"))?,
        "ring" => {
            let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
            torus(shapes, &axis, case.number("major"), case.number("minor"))?
        }
        "cone" => {
            let top = End { centre: v(0.0, 0.0, case.number("h")), radius: 0.0 };
            cone(shapes, End { centre: Vec3::ZERO, radius: case.number("r") }, top)?
        }
        "rounded" => {
            let base = block(shapes, Vec3::ZERO, case.three("size"))?;
            let found = topology(shapes, &base)?;
            let rounding = Rounding {
                edges: (0..found.edges.len() as u32).collect(),
                radius: Radius::Constant(case.number("r")),
                smooth: false,
            };
            fillet(shapes, &base, &found, &[rounding], true)?
        }
        "bezier" => {
            let poles: Vec<Vec3> = case.list("x").iter().zip(case.list("y")).map(|(x, y)| v(*x, y, 0.0)).collect();
            let back = (poles[0] - poles[3]).length();
            let curve = Spline {
                degree: 3,
                knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
                points: poles.clone(),
                weights: Vec::new(),
            };
            let line = Curve::Line { origin: poles[3], direction: (poles[0] - poles[3]) * (1.0 / back) };
            let borders = [vec![
                (0, Segment { curve: Curve::Spline(Arc::new(curve)), start: 0.0, end: 1.0 }),
                (1, Segment { curve: line, start: 0.0, end: back }),
            ]];
            let step = Extrude {
                place: Frame::WORLD,
                borders: &borders,
                start: 0.0,
                end: case.number("h"),
                taper: [0.0; 2],
                solid: true,
            };
            extrude(shapes, &step)?
        }
        "half_ball" => {
            let r = case.number("r");
            let ball = sphere(shapes, Vec3::ZERO, r)?;
            let under = block(shapes, v(0.0, 0.0, -1.5 * r), [3.0 * r; 3])?;
            cut(shapes, &ball, &[&under])?
        }
        "tube" => {
            let h = case.number("h");
            let outside = pin(shapes, Vec3::ZERO, h, case.number("r"))?;
            let inside = pin(shapes, v(0.0, 0.0, -1.0), h + 2.0, case.number("inner"))?;
            cut(shapes, &outside, &[&inside])?
        }
        "cavity" => {
            let base = block(shapes, Vec3::ZERO, [case.number("size"); 3])?;
            let ball = sphere(shapes, Vec3::ZERO, case.number("r"))?;
            cut(shapes, &base, &[&ball])?
        }
        "two" => {
            let (r, h) = (case.number("r"), case.number("h"));
            let one = pin(shapes, Vec3::ZERO, h, r)?;
            let two = pin(shapes, v(case.number("apart"), 0.0, 0.0), h, r)?;
            join(shapes, &[&one, &two])?
        }
        other => return Err(Error::argument(format!("no body is called {other}"))),
    })
}

/// A body with its topology and its triangles.
fn made(shapes: &Shapes, body: &Body, fineness: &Fineness) -> Result<(Topology, Triangles, Mesh)> {
    let found = topology(shapes, body)?;
    let made = triangles(shapes, body, &found, fineness)?;
    let mesh = made.mesh(&found)?;
    mesh.check().map_err(Error::refused)?;
    Ok((found, made, mesh))
}

fn corners(mesh: &Mesh, t: &[u32; 3]) -> [Vec3; 3] {
    t.map(|i| mesh.points[i as usize])
}

/// Volume, area and centre of the body that closed triangles enclose, counted from its first point so that a body far
/// away keeps its digits.
fn sizes(mesh: &Mesh) -> (f64, f64, Vec3) {
    let origin = mesh.points[0];
    let (mut volume, mut area, mut first) = (0.0, 0.0, Vec3::ZERO);
    for t in &mesh.triangles {
        let [a, b, c] = corners(mesh, t).map(|p| p - origin);
        let part = a.dot(b.cross(c)) / 6.0;
        volume += part;
        area += (b - a).cross(c - a).length() / 2.0;
        first = first + (a + b + c) * (part / 4.0);
    }
    (volume, area, origin + first * (1.0 / volume))
}

fn top(group: &mut [usize], mut i: usize) -> usize {
    while group[i] != i {
        group[i] = group[group[i]];
        i = group[i];
    }
    i
}

/// The triangles beside each side.
fn sides(mesh: &Mesh) -> BTreeMap<[u32; 2], Vec<usize>> {
    let mut sides: BTreeMap<[u32; 2], Vec<usize>> = BTreeMap::new();
    for (number, t) in mesh.triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            sides.entry([a.min(b), a.max(b)]).or_default().push(number);
        }
    }
    sides
}

/// Connected skins: how many enclose material and how many a cavity; and the Euler number of them all.
fn skins(mesh: &Mesh) -> (usize, usize, i64) {
    let sides = sides(mesh);
    let mut group: Vec<usize> = (0..mesh.triangles.len()).collect();
    for beside in sides.values() {
        let (a, b) = (top(&mut group, beside[0]), top(&mut group, beside[1]));
        group[a] = b;
    }
    let mut volumes: BTreeMap<usize, f64> = BTreeMap::new();
    for (number, t) in mesh.triangles.iter().enumerate() {
        let [a, b, c] = corners(mesh, t).map(|p| p - mesh.points[0]);
        *volumes.entry(top(&mut group, number)).or_default() += a.dot(b.cross(c));
    }
    let used: BTreeSet<u32> = mesh.triangles.iter().flatten().copied().collect();
    let euler = used.len() as i64 - sides.len() as i64 + mesh.triangles.len() as i64;
    let bodies = volumes.values().filter(|volume| **volume > 0.0).count();
    (bodies, volumes.len() - bodies, euler)
}

/// The nearest place of a triangle to a point, as shares of its corners.
fn nearest(p: Vec3, [a, b, c]: [Vec3; 3]) -> [f64; 3] {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return [1.0, 0.0, 0.0];
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return [0.0, 1.0, 0.0];
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let s = d1 / (d1 - d3);
        return [1.0 - s, s, 0.0];
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return [0.0, 0.0, 1.0];
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let s = d2 / (d2 - d6);
        return [1.0 - s, 0.0, s];
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 >= d3 && d5 >= d6 {
        let s = (d4 - d3) / (d4 - d3 + d5 - d6);
        return [0.0, 1.0 - s, s];
    }
    let (s, t) = (vb / (va + vb + vc), vc / (va + vb + vc));
    [1.0 - s - t, s, t]
}

/// Distance from the triangles and angle to their normal there, for a point and a normal. Each triangle comes with the
/// normals at its corners, and `tips` says where a cone ends in a point. The corner there has the normal of the middle
/// of its triangle; a cone bends only around, so beside it the two other corners alone say the normal at a place.
fn beside(all: Vec<([Vec3; 3], [Vec3; 3])>, tips: Vec<Vec3>) -> judged::Beside {
    let boxes: Vec<(Vec3, Vec3)> = all.iter().map(|(t, _)| span(t)).collect();
    Box::new(move |p, n| {
        let (p, n) = (point(p), point(n));
        let mut best = (f64::INFINITY, f64::INFINITY);
        for ((corners, normals), (low, high)) in all.iter().zip(&boxes) {
            let gap = |p: f64, low: f64, high: f64| (low - p).max(p - high).max(0.0);
            let reach = best.0.max(2e-3);
            if gap(p.x, low.x, high.x) > reach || gap(p.y, low.y, high.y) > reach || gap(p.z, low.z, high.z) > reach {
                continue;
            }
            let shares = nearest(p, *corners);
            let mixed = |of: &[Vec3; 3], shares: [f64; 3]| of[0] * shares[0] + of[1] * shares[1] + of[2] * shares[2];
            let tip = [0, 1, 2].map(|k| tips.iter().any(|tip| (*tip - corners[k]).length() < 1e-9));
            let around = [0, 1, 2].map(|k| if tip[k] { 0.0 } else { shares[k] });
            let far = (mixed(corners, shares) - p).length();
            let own = mixed(normals, if around == [0.0; 3] { shares } else { around });
            let turn = own.cross(n).length().atan2(own.dot(n));
            // Beside an edge several triangles are as near: the one whose normal fits
            if far < best.0 - 1e-7 || (far < best.0 + 1e-7 && turn < best.1) {
                best = (far.min(best.0), turn);
            }
        }
        best
    })
}

fn span(points: &[Vec3]) -> (Vec3, Vec3) {
    let start = (points[0], points[0]);
    points.iter().fold(start, |(low, high), p| {
        (v(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z)), v(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z)))
    })
}

/// The polyhedron of the triangles, measured as the judges measure theirs: triangles in one plane are one face, and a
/// side between two faces is an edge.
fn polyhedron(mesh: &Mesh) -> Result<Ours> {
    let sides = sides(mesh);
    let normals: Vec<Vec3> = mesh
        .triangles
        .iter()
        .map(|t| {
            let [a, b, c] = corners(mesh, t);
            let n = (b - a).cross(c - a);
            n * (1.0 / n.length())
        })
        .collect();
    let mut group: Vec<usize> = (0..mesh.triangles.len()).collect();
    for beside in sides.values() {
        let [a, b] = [normals[beside[0]], normals[beside[1]]];
        if a.cross(b).length() < 1e-6 && a.dot(b) > 0.0 {
            let (a, b) = (top(&mut group, beside[0]), top(&mut group, beside[1]));
            group[a] = b;
        }
    }
    let mut faces: BTreeMap<usize, (f64, Vec3)> = BTreeMap::new();
    for (number, t) in mesh.triangles.iter().enumerate() {
        let [a, b, c] = corners(mesh, t);
        let area = (b - a).cross(c - a).length() / 2.0;
        let face = faces.entry(top(&mut group, number)).or_insert((0.0, Vec3::ZERO));
        face.0 += area;
        face.1 = face.1 + (a + b + c) * (area / 3.0);
    }
    // Sides between two faces; two pieces of one line between the same faces are one edge
    let mut borders: BTreeMap<u32, Vec<[usize; 2]>> = BTreeMap::new();
    let mut edges = 0;
    for (ends, beside) in &sides {
        let (a, b) = (top(&mut group, beside[0]), top(&mut group, beside[1]));
        if a != b {
            edges += 1;
            ends.iter().for_each(|end| borders.entry(*end).or_default().push([a.min(b), a.max(b)]));
        }
    }
    edges -= borders.values().filter(|at| at.len() == 2 && at[0] == at[1]).count();
    let (volume, area, centre) = sizes(mesh);
    let (low, high) = span(&mesh.points);
    let i = inertia(&Body { mesh: mesh.clone(), solid: true })?;
    let list = |p: Vec3| vec![p.x, p.y, p.z];
    let values = [
        ("volume", vec![volume]),
        ("area", vec![area]),
        ("centre", list(centre)),
        ("box", [list(low), list(high)].concat()),
        ("inertia", vec![i.xx, i.yy, i.zz, i.xy, i.yz, i.zx]),
    ];
    let (bodies, cavities, _) = skins(mesh);
    let counts = [("bodies", bodies), ("cavities", cavities), ("faces", faces.len()), ("edges", edges)];
    let flat = |t: &[u32; 3]| {
        let c = corners(mesh, t);
        let n = (c[1] - c[0]).cross(c[2] - c[0]);
        (c, [n * (1.0 / n.length()); 3])
    };
    Ok(Ours {
        values: values.map(|(name, value)| (name.to_string(), value)).to_vec(),
        counts: counts.map(|(name, count)| (name.to_string(), count)).to_vec(),
        faces: faces.values().map(|(a, c)| [*a, c.x / a, c.y / a, c.z / a]).collect(),
        beside: Some(beside(mesh.triangles.iter().map(flat).collect(), Vec::new())),
        points: mesh.points.iter().map(|p| [p.x, p.y, p.z]).collect(),
        without: &[],
    })
}

#[test]
fn tessellation_steps() {
    judged::compare("tessellation_steps", |case| {
        let name = case.name.as_str();
        let fragments = ["cylinder_angle_decides", "cylinder_length_decides", "five_at_least"];
        let fragments = fragments.contains(&name) || ["plate_bores_fragments", "stepped_shaft"].contains(&name);
        let steps = match name {
            _ if fragments => Steps::Fragments { angle: case.number("fa").to_radians(), length: case.number("fs") },
            _ => Steps::Count(case.number("n") as u32),
        };
        let shapes = &mut Shapes::default();
        let body = match name {
            "tube_fn24" => {
                let h = case.number("h");
                let outside = pin(shapes, Vec3::ZERO, h, case.number("r"))?;
                let inside = pin(shapes, v(0.0, 0.0, -1.0), h + 2.0, case.number("inner"))?;
                cut(shapes, &outside, &[&inside])?
            }
            "plate_bores_fragments" | "tiny_on_huge" => plate(shapes, case, Vec3::ZERO)?,
            "stepped_shaft" => {
                let h = case.number("h");
                let low = pin(shapes, Vec3::ZERO, h, case.number("r"))?;
                let high = pin(shapes, v(0.0, 0.0, h - 0.5), h, case.number("top"))?;
                join(shapes, &[&low, &high])?
            }
            "ring_fn12" => {
                let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
                torus(shapes, &axis, case.number("major"), case.number("minor"))?
            }
            _ => {
                let from = if name == "far_away" { point(case.three("at")) } else { Vec3::ZERO };
                let r = case.number("r");
                let other = if name.starts_with("frustum") || name.starts_with("cone") { case.number("r2") } else { r };
                let top = End { centre: from + v(0.0, 0.0, case.number("h")), radius: other };
                cone(shapes, End { centre: from, radius: r }, top)?
            }
        };
        let (_, _, mesh) = made(shapes, &body, &Fineness::steps(steps))?;
        polyhedron(&mesh)
    });
}

#[test]
fn tessellation_limits() {
    judged::compare("tessellation_limits", |case| {
        let shapes = &mut Shapes::default();
        let (r, at) = (case.number("r"), point(case.three("at")));
        let body = pin(shapes, at, r, r)?;
        let distance = case.number("d");
        let mut fineness = Fineness::within(distance);
        let longest = case.name.starts_with("longest");
        if longest {
            fineness.longest = case.number("longest");
        } else if case.kind != "refused" || case.name == "no_angle" {
            fineness.angle = case.number("angle").to_radians();
        }
        let (found, made, mesh) = made(shapes, &body, &fineness)?;
        // The circle at the start of the cylinder
        let line = found.edges.iter().zip(&made.lines).find(|(edge, line)| {
            matches!(edge.curve.curve, Curve::Circle { .. }) && (made.points[line[0] as usize].z - at.z).abs() < 1e-6
        });
        let line: Vec<Vec3> = line.expect("a circle").1.iter().map(|i| made.points[*i as usize]).collect();
        let off = |p: Vec3| (p.x - at.x).hypot(p.y - at.y);
        let sag = line.windows(2).map(|p| r - off((p[0] + p[1]) * 0.5)).fold(0.0, f64::max);
        let chord = line.windows(2).map(|p| (p[1] - p[0]).length()).fold(0.0, f64::max);
        let steps = line.len() - 1;
        let held = sag <= distance * (1.0 + 1e-9);
        if longest {
            let sides = mesh.triangles.iter().flat_map(|t| {
                let [a, b, c] = corners(&mesh, t);
                [(b - a).length(), (c - b).length(), (a - c).length()]
            });
            let most = sides.fold(0.0, f64::max);
            let holds = held && most <= fineness.longest * (1.0 + 1e-9);
            return Ok(Ours::numbers(&[("holds", f64::from(u8::from(holds)))]));
        }
        let turned = std::f64::consts::TAU / steps as f64 <= fineness.angle * (1.0 + 1e-9);
        let holds = f64::from(u8::from(held && turned && made.found.distance <= distance * (1.0 + 1e-9)));
        Ok::<_, Error>(Ours::numbers(&[("steps", steps as f64), ("sag", sag), ("chord", chord), ("holds", holds)]))
    });
}

#[test]
fn tessellation_fits() {
    judged::compare("tessellation_fits", |case| {
        let shapes = &mut Shapes::default();
        let body = shaped(shapes, case)?;
        let exact = measure(shapes, &body)?;
        let (distance, angle) = (case.number("d"), case.number("angle").to_radians());
        let wish = |distance: f64, angle: f64| Fineness { distance, angle, ..Fineness::default() };
        let (found, coarse, rough) = made(shapes, &body, &wish(distance, angle))?;
        let (_, _, fine) = made(shapes, &body, &wish(distance / 4.0, angle / 2.0))?;
        let (volume, area, _) = sizes(&rough);
        let near = (volume - exact.volume).abs() <= exact.area * distance
            && (area - exact.area).abs() <= exact.area * distance
            && coarse.found.distance <= distance * 1.05;
        let tends = (sizes(&fine).0 - exact.volume).abs() <= 0.6 * (volume - exact.volume).abs() + 1e-9 * exact.volume;
        let (bodies, cavities, euler) = skins(&fine);
        let open = sides(&fine).values().filter(|beside| beside.len() != 2).count();
        Ok::<_, Error>(Ours::numbers(&[
            ("volume", exact.volume),
            ("area", exact.area),
            ("faces", found.faces.len() as f64),
            ("open", open as f64),
            ("pieces", (bodies + cavities) as f64),
            ("euler", euler as f64),
            ("fits", f64::from(u8::from(near))),
            ("tends", f64::from(u8::from(tends))),
        ]))
    });
}

#[test]
fn tessellation_surface() {
    judged::compare("tessellation_surface", |case| {
        let shapes = &mut Shapes::default();
        let body = shaped(shapes, case)?;
        // Volume, area, centre, box and moments of the exact body say that it is the same one
        let mut result = ours::body(shapes, &body)?;
        let (distance, angle) = (case.number("d"), case.number("angle").to_radians());
        let (_, made, mesh) = made(shapes, &body, &Fineness { distance, angle, ..Fineness::default() })?;
        let exact = measure(shapes, &body)?;
        let (volume, area, _) = sizes(&mesh);
        let far = (volume - exact.volume).abs().max((area - exact.area).abs());
        if far > exact.area * distance || made.found.distance > distance * 1.05 {
            return Err(Error::refused(format!("volume or area differ by {far}, or a triangle lies too far")));
        }
        // The points and normals of the judge are compared with the triangles
        let all = made.triangles.iter().map(|t| {
            let corner = t.map(|i| made.corners[i as usize]);
            (corner.map(|c| made.points[c.point as usize]), corner.map(|c| c.normal))
        });
        let tips = if case.word("body") == "cone" { vec![v(0.0, 0.0, case.number("h"))] } else { Vec::new() };
        result.beside = Some(beside(all.collect(), tips));
        result.points = made.points.iter().map(|p| [p.x, p.y, p.z]).collect();
        let (bodies, cavities, _) = skins(&mesh);
        result.counts = vec![("bodies".into(), bodies), ("cavities".into(), cavities)];
        result.without = &["faces", "edges"];
        Ok::<_, Error>(result)
    });
}

#[test]
fn steps_and_limits_that_mean_nothing_are_refused() {
    let shapes = &mut Shapes::default();
    let body = pin(shapes, Vec3::ZERO, 5.0, 3.0).unwrap();
    let found = topology(shapes, &body).unwrap();
    let steps = Fineness::steps;
    let fragments = |angle, length| steps(Steps::Fragments { angle, length });
    let wrong = [
        steps(Steps::Count(0)),
        steps(Steps::Count(1)),
        steps(Steps::Count(2)),
        steps(Steps::Count(2_000_000)),
        fragments(0.0, 1.0),
        fragments(0.2, 0.0),
        fragments(f64::NAN, 1.0),
        fragments(0.2, -1.0),
        Fineness::within(0.0),
        Fineness::within(f64::NAN),
        Fineness { angle: -0.1, ..Fineness::default() },
        Fineness { longest: 0.0, ..Fineness::default() },
        Fineness { smallest: 2.0, longest: 3.0, ..Fineness::default() },
    ];
    for fineness in wrong {
        let error = triangles(shapes, &body, &found, &fineness).expect_err("refused");
        assert!(matches!(error.fault, num::Fault::Refused), "{error:?} for {fineness:?}");
    }
}

/// A bore close to the outer wall stands outside the triangle that three steps make of that wall.
#[test]
fn walls_that_cross_in_few_steps_are_refused() {
    let shapes = &mut Shapes::default();
    let disc = pin(shapes, Vec3::ZERO, 5.0, 10.0).unwrap();
    let at = std::f64::consts::FRAC_PI_3;
    let bore = pin(shapes, v(8.5 * at.cos(), 8.5 * at.sin(), -1.0), 7.0, 1.0).unwrap();
    let body = cut(shapes, &disc, &[&bore]).unwrap();
    let found = topology(shapes, &body).unwrap();
    let error = triangles(shapes, &body, &found, &Fineness::steps(Steps::Count(3))).expect_err("refused");
    assert!(matches!(error.fault, num::Fault::Refused), "{error:?}");
    assert!(triangles(shapes, &body, &found, &Fineness::steps(Steps::Count(48))).is_ok());
}
