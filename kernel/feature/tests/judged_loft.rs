// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lofts against OpenCascade and OpenSCAD: the cases of `kernel/cases/judged/loft*.txt`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::measure::inertia;
use body::{Body, Edge, Mesh, Shapes, measure, topology};
use feature::{Loft, LoftEnd, LoftWays, Section, loft_with};
use geom::{Curve, Frame, Segment, Surface};
use judged::{Case, Ours, compare};
use num::{Result, Vec3};
use sketch::Border;
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

/// Bodies with more triangles are divided once and not twice for the moments of inertia, as in `ours`.
const MANY: usize = 20_000;

type Place = (Frame, Vec<Border>);

fn v(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

fn at(z: f64) -> Frame {
    Frame { origin: Vec3::Z * z, ..Frame::WORLD }
}

fn line(from: Vec3, to: Vec3) -> Segment {
    let direction = (to - from).unit().expect("two points");
    Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: (to - from).length() }
}

fn polygon(corners: &[Vec3]) -> Border {
    let count = corners.len();
    let side = |i: usize| (i as u32, line(corners[i], corners[(i + 1) % count]));
    (0..count).filter(|&i| corners[i] != corners[(i + 1) % count]).map(side).collect()
}

fn circle(x: f64, y: f64, radius: f64) -> Border {
    let frame = Frame { origin: v(x, y), ..Frame::WORLD };
    vec![(0, Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU })]
}

/// A border around a hole runs the other way.
fn backwards(border: &Border) -> Border {
    border.iter().rev().enumerate().map(|(i, (_, segment))| (i as u32, segment.reversed())).collect()
}

fn square(half: f64) -> Vec<Vec3> {
    vec![v(half, half), v(-half, half), v(-half, -half), v(half, -half)]
}

fn regular(count: usize, radius: f64) -> Vec<Vec3> {
    let at = |i: usize| (i as f64 / count as f64 * TAU).sin_cos();
    (0..count).map(|i| v(radius * at(i).1, radius * at(i).0)).collect()
}

fn corners(case: &Case, name: &str) -> Vec<Vec3> {
    case.rows(name).iter().map(|row| v(row[0], row[1])).collect()
}

/// Everything about a body that the judges measure. `ours::body` goes wrong in the moments of inertia where two faces
/// meet in an edge at whose end they have one tangent plane, as twisted sides do: to put the middle of a facet's side
/// onto both, it divides by the square of the sine between them. Here such a point lies on both faces already, and only
/// one that lies on a single face is moved.
fn measured(shapes: &Shapes, body: &Body) -> Result<Ours> {
    let is_flat = |surface: &u32| matches!(shapes.surfaces[*surface as usize], Surface::Plane { .. });
    let flat = body.mesh.surfaces.iter().all(is_flat);
    // As a sheet it is asked for everything but what is measured here
    let mut ours = ours::body(shapes, &Body { mesh: body.mesh.clone(), solid: flat })?;
    let joints = joints(shapes, body)?;
    ours.counts.iter_mut().filter(|count| count.0 == "edges").for_each(|count| count.1 -= joints);
    if flat {
        return Ok(ours);
    }
    let size = measure(shapes, body)?;
    let centre = vec![size.centre.x, size.centre.y, size.centre.z];
    ours.values.iter_mut().filter(|value| value.0 == "centre").for_each(|value| value.1.clone_from(&centre));
    ours.values.push(("volume".into(), vec![size.volume]));
    ours.values.push(("inertia".into(), moments(shapes, body)?));
    let shells = shells(&body.mesh);
    let bodies = shells.iter().filter(|content| **content > 0.0).count();
    ours.counts.extend([("bodies".into(), bodies), ("cavities".into(), shells.len() - bodies)]);
    Ok(ours)
}

/// Facets, those divided once and those divided twice, and where their values go on to.
fn moments(shapes: &Shapes, body: &Body) -> Result<Vec<f64>> {
    let of = |mesh: &Mesh| -> Result<Vec<f64>> {
        let i = inertia(&Body { mesh: mesh.clone(), solid: true })?;
        Ok(vec![i.xx, i.yy, i.zz, i.xy, i.yz, i.zx])
    };
    let better =
        |a: &[f64], b: &[f64], n: f64| -> Vec<f64> { a.iter().zip(b).map(|(a, b)| (n * b - a) / (n - 1.0)).collect() };
    let one = divided(shapes, &body.mesh);
    let rough = better(&of(&body.mesh)?, &of(&one)?, 4.0);
    if body.mesh.triangles.len() > MANY {
        return Ok(rough);
    }
    Ok(better(&rough, &better(&of(&one)?, &of(&divided(shapes, &one))?, 4.0), 16.0))
}

/// The content of each closed skin of a mesh, below 0 around a cavity.
fn shells(mesh: &Mesh) -> Vec<f64> {
    let mut group: Vec<usize> = (0..mesh.points.len()).collect();
    let top = |group: &mut Vec<usize>, mut i: usize| {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    };
    for &[a, b, c] in &mesh.triangles {
        let one = top(&mut group, a as usize);
        for other in [b, c] {
            let two = top(&mut group, other as usize);
            group[two] = one;
        }
    }
    let mut contents: HashMap<usize, f64> = HashMap::new();
    let origin = mesh.points[0];
    for triangle in &mesh.triangles {
        let [a, b, c] = triangle.map(|i| mesh.points[i as usize] - origin);
        *contents.entry(top(&mut group, triangle[0] as usize)).or_default() += a.cross(b).dot(c) / 6.0;
    }
    contents.into_values().collect()
}

/// The judge counts sharp pieces between the same two faces once when they meet at a corner where no other sharp edge
/// ends (`joints` in `judges/occt.py`), and `ours::body` counts each piece. This is how many there are too many.
fn joints(shapes: &Shapes, body: &Body) -> Result<usize> {
    let parts = topology(shapes, body)?;
    let is_sharp = |edge: &&Edge| {
        let middle = edge.curve.curve.point((edge.curve.start + edge.curve.end) / 2.0);
        let normals: Vec<Option<Vec3>> = edge
            .faces
            .iter()
            .map(|&face| {
                let face = &parts.faces[face as usize];
                let surface = &shapes.surfaces[face.surface as usize];
                let foot = surface.nearest(middle);
                surface.normal(foot.u, foot.v).map(|n| if face.reversed { -n } else { n })
            })
            .collect();
        match normals[..] {
            [Some(a), Some(b)] => a.cross(b).length().atan2(a.dot(b)) >= PI / 180.0,
            _ => true,
        }
    };
    let sharp: Vec<&Edge> = parts.edges.iter().filter(is_sharp).collect();
    let mut at: HashMap<u32, Vec<usize>> = HashMap::new();
    for (number, edge) in sharp.iter().enumerate() {
        edge.corners.iter().flatten().for_each(|&corner| at.entry(corner).or_default().push(number));
    }
    let pair = |i: usize| {
        let mut faces = sharp[i].faces.clone();
        faces.sort_unstable();
        faces
    };
    let (mut group, mut links): (Vec<usize>, usize) = ((0..sharp.len()).collect(), 0);
    for ends in at.values() {
        let &[a, b] = &ends[..] else { continue };
        if pair(a).len() == 2 && pair(a) == pair(b) && group[a] != group[b] {
            let (from, to) = (group[a], group[b]);
            group.iter_mut().filter(|g| **g == from).for_each(|g| *g = to);
            links += 1;
        }
    }
    Ok(links)
}

/// Every triangle in four, with the new points on the exact surfaces.
fn divided(shapes: &Shapes, mesh: &Mesh) -> Mesh {
    let mut sides: HashMap<(u32, u32), [u32; 2]> = HashMap::new();
    let side = |t: &[u32; 3], i: usize| (t[i].min(t[(i + 1) % 3]), t[i].max(t[(i + 1) % 3]));
    for (triangle, &surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        for i in 0..3 {
            sides.entry(side(triangle, i)).and_modify(|s| s[1] = surface).or_insert([surface; 2]);
        }
    }
    let finders: Vec<_> = shapes
        .surfaces
        .iter()
        .map(|surface| if let Surface::Spline(spline) = surface { Some(spline.finder()) } else { None })
        .collect();
    let foot = |number: u32, point: Vec3| {
        let surface = &shapes.surfaces[number as usize];
        let foot =
            finders[number as usize].as_ref().map_or_else(|| surface.nearest(point), |finder| finder.nearest(point));
        surface.point(foot.u, foot.v)
    };
    let mut result = Mesh { points: mesh.points.clone(), ..Mesh::default() };
    let mut middles: HashMap<(u32, u32), u32> = HashMap::new();
    for (triangle, &surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        let [x, y, z] = [0, 1, 2].map(|i| {
            let key = side(triangle, i);
            *middles.entry(key).or_insert_with(|| {
                let middle = (result.points[key.0 as usize] + result.points[key.1 as usize]) * 0.5;
                result.points.push(onto(sides[&key], middle, &foot));
                result.points.len() as u32 - 1
            })
        });
        let [a, b, c] = *triangle;
        result.triangles.extend([[a, x, z], [x, b, y], [z, y, c], [x, y, z]]);
        result.surfaces.extend([surface; 4]);
    }
    result
}

/// The nearest place on one surface, or on the edge of two: from the one to the other until both hold the point.
fn onto([one, two]: [u32; 2], point: Vec3, foot: &dyn Fn(u32, Vec3) -> Vec3) -> Vec3 {
    let mut point = foot(one, point);
    if one == two {
        return point;
    }
    for _ in 0..50 {
        let from = point;
        point = foot(one, foot(two, point));
        if (point - from).length() < 1e-10 {
            break;
        }
    }
    point
}

/// The body through sections, and nothing else asked but its `ways`.
fn made(shapes: &mut Shapes, places: &[Place], ways: &LoftWays) -> Result<Body> {
    let sections: Vec<Section> = places.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true };
    loft_with(shapes, &step, ways)
}

/// Lines from the corners of one polygon to those of the next ones at their heights.
fn joined(rows: &[(f64, &[Vec3])]) -> Vec<Vec<Vec3>> {
    (0..rows[0].1.len()).map(|k| rows.iter().map(|(z, corners)| corners[k] + Vec3::Z * *z).collect()).collect()
}

#[test]
fn straight_and_by_hand() {
    compare("loft", |case| {
        let mut shapes = Shapes::default();
        let by_z = |radius: &str, border: fn(f64) -> Border| -> Vec<Place> {
            case.list("z").iter().zip(case.list(radius)).map(|(&z, size)| (at(z), vec![border(size)])).collect()
        };
        let squares = || by_z("half", |half| polygon(&square(half)));
        let circles = |radius: &str| by_z(radius, |radius| circle(0.0, 0.0, radius));
        let height = || case.number("h");
        let mut ways = LoftWays { ruled: case.name.starts_with("ruled"), ..LoftWays::default() };
        let mut lines: Vec<Vec<Vec3>> = Vec::new();
        let places: Vec<Place> = match case.name.as_str() {
            "ruled_tower" | "ruled_hull" | "ruled_flat" => squares(),
            "ruled_far_away" => {
                let [x, y, z] = case.three("at");
                let mut places = squares();
                places.iter_mut().for_each(|place| place.0.origin = place.0.origin + Vec3::new(x, y, z));
                places
            }
            "ruled_rounds" => circles("r"),
            "ruled_hole" => {
                let holes = circles("r").into_iter().map(|place| place.1);
                squares()
                    .into_iter()
                    .zip(holes)
                    .map(|((place, one), two)| (place, vec![one[0].clone(), backwards(&two[0])]))
                    .collect()
            }
            "ruled_tip" => {
                let (z, half) = (case.list("z"), case.list("half"));
                let square = |i: usize| (at(z[i]), vec![polygon(&square(half[i]))]);
                vec![square(0), square(1), (at(z[2]), vec![])]
            }
            "ruled_corners" => {
                let (z, r) = (case.list("z"), case.number("r"));
                let place = |i: usize, count: usize| (at(z[i]), vec![polygon(&regular(count, r))]);
                vec![place(0, 3), place(1, 6), place(2, 3)]
            }
            "corners_three_to_six" => {
                let r = case.number("r");
                vec![(at(0.0), vec![polygon(&regular(3, r))]), (at(height()), vec![polygon(&regular(6, r))])]
            }
            "corners_five_to_four" => {
                // The second corner of the first outline lies on a side: it is what the loft has to find
                let first: Vec<Vec3> =
                    corners(case, "a").into_iter().enumerate().filter(|p| p.0 != 1).map(|p| p.1).collect();
                vec![(at(0.0), vec![polygon(&first)]), (at(height()), vec![polygon(&corners(case, "b"))])]
            }
            "edge_roof" => {
                let (half, ridge) = (case.number("half"), case.number("ridge"));
                let edge = vec![(0, line(v(-ridge, 0.0), v(ridge, 0.0)))];
                vec![(at(0.0), vec![polygon(&square(half))]), (at(height()), vec![edge])]
            }
            "edge_of_a_disc" => {
                let r = case.number("r");
                vec![(at(0.0), vec![circle(0.0, 0.0, r)]), (at(height()), vec![vec![(0, line(v(r, 0.0), v(-r, 0.0)))]])]
            }
            "edge_of_an_arch" => {
                let [half, low, high] = ["half", "low", "high"].map(|name| case.number(name));
                let (r, middle) = (case.number("r"), case.number("middle"));
                let open = (half / r).asin();
                let frame = Frame { origin: v(0.0, middle), ..Frame::WORLD };
                let arc =
                    Segment { curve: Curve::Circle { frame, radius: r }, start: PI / 2.0 - open, end: PI / 2.0 + open };
                let [a, b, c, d] = [v(half, low), v(half, high), v(-half, high), v(-half, low)];
                let outline = vec![(0, line(a, b)), (1, arc), (2, line(c, d)), (3, line(d, a))];
                vec![(at(0.0), vec![outline]), (at(height()), vec![vec![(0, line(v(half, 0.0), v(-half, 0.0)))]])]
            }
            "hand_turned" | "hand_ruled_back" | "crossed_hole" => {
                let (own, h) = (square(case.number("half")), height());
                let next: Vec<Vec3> = (1..5).map(|i| own[i % 4]).collect();
                lines = joined(&[(0.0, &own), (h, &next)]);
                let mut borders = vec![polygon(&own)];
                if case.name == "crossed_hole" {
                    let [x, y, r] = case.three("hole");
                    borders.push(backwards(&circle(x, y, r)));
                }
                let mut places = vec![(at(0.0), borders.clone()), (at(h), borders.clone())];
                if case.name == "hand_ruled_back" {
                    lines = joined(&[(0.0, &own), (h, &next), (2.0 * h, &own)]);
                    places.push((at(2.0 * h), borders));
                    ways.ruled = true;
                }
                places
            }
            "hand_opened" | "hand_vanishing" | "crossed_half_turn" => {
                let (a, b) = (corners(case, "a"), corners(case, "b"));
                lines = joined(&[(0.0, &a), (height(), &b)]);
                vec![(at(0.0), vec![polygon(&a)]), (at(height()), vec![polygon(&b)])]
            }
            "ruled_square_to_disc" | "hand_disc" => {
                let (own, r) = (square(case.number("half")), case.number("r"));
                let turn = case.number("turn").to_radians();
                let on = |k: usize| {
                    let (sin, cos) = (PI / 4.0 + PI / 2.0 * k as f64 + turn).sin_cos();
                    v(r * cos, r * sin)
                };
                if case.name == "hand_disc" {
                    let round: Vec<Vec3> = (0..4).map(on).collect();
                    lines = joined(&[(0.0, &own), (height(), &round)]);
                }
                vec![(at(0.0), vec![polygon(&own)]), (at(height()), vec![circle(0.0, 0.0, r)])]
            }
            "crossed_swing" => {
                let (r, outside) = (case.number("r"), polygon(&square(case.number("half"))));
                let hole = |(&z, &x): (&f64, &f64)| (at(z), vec![outside.clone(), backwards(&circle(x, 0.0, r))]);
                case.list("z").iter().zip(&case.list("x")).map(hole).collect()
            }
            other => unreachable!("{other} is not written here"),
        };
        ways.joined = &lines;
        let body = made(&mut shapes, &places, &ways)?;
        measured(&shapes, &body)
    });
}

/// Lofts whose ends begin in a direction, lean, go on from other faces or are round.
fn with_ends(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let number = |name: &str| case.number(name);
    let disc = |z: f64, r: f64| (at(z), vec![circle(0.0, 0.0, r)]);
    let up = |weight: f64| LoftEnd::Along { direction: Vec3::Z, weight };
    let name = case.name.as_str();
    let mut foot = None;
    let (mut places, ends): (Vec<Place>, [LoftEnd; 2]) = match name {
        "along_up" | "along_weights" | "along_aslant" | "along_round" | "wrong_direction" => {
            let border =
                || if name == "along_round" { circle(0.0, 0.0, number("r")) } else { polygon(&square(number("half"))) };
            let mut there = at(number("h"));
            there.origin.x = number("x");
            let [x, y, z] = case.three("direction");
            let end = |&weight: &f64| {
                if weight == 0.0 { LoftEnd::Free } else { LoftEnd::Along { direction: Vec3::new(x, y, z), weight } }
            };
            let weights = case.list("weights");
            (vec![(at(0.0), vec![border()]), (there, vec![border()])], [end(&weights[0]), end(&weights[1])])
        }
        "along_three" => {
            let weights = case.list("weights");
            let places = case.list("z").iter().zip(case.list("r")).map(|(&z, r)| disc(z, r)).collect();
            (places, [up(weights[0]), up(weights[1])])
        }
        "leaning_square" => {
            let (half, h) = (number("half"), number("h"));
            let border = || vec![polygon(&square(half))];
            let lean = LoftEnd::Leaning { angle: number("angle").to_radians(), weight: 1.0 };
            (vec![(at(0.0), border()), (at(h), border())], [lean, LoftEnd::Free])
        }
        "leaning_hole" => {
            let [out, inside] = case.list("r")[..] else { unreachable!("two radii") };
            let place = |z: f64| (at(z), vec![circle(0.0, 0.0, out), backwards(&circle(0.0, 0.0, inside))]);
            (vec![place(0.0), place(number("h"))], leaning(case))
        }
        "beside_ball" | "beside_ball_bent" => {
            let ball = feature::sphere(shapes, Vec3::ZERO, number("ball"))?;
            let (r, z) = (case.list("r"), case.list("z"));
            let below = feature::split(shapes, &ball, feature::Knife::Plane(&at(z[0])))?;
            foot = below.into_iter().find(|part| part.mesh.points.iter().any(|p| p.z < 0.0));
            (vec![disc(z[0], r[0]), disc(z[1], r[1])], [LoftEnd::Free, LoftEnd::Free])
        }
        "beside_cone" | "beside_pyramid" => {
            let below = case.list("below");
            let sizes = case.list(if name == "beside_cone" { "r" } else { "half" });
            let border =
                |size: f64| if name == "beside_cone" { circle(0.0, 0.0, size) } else { polygon(&square(size)) };
            let place = |z: f64, size: f64| (at(z), vec![border(size)]);
            foot = Some(made(shapes, &[place(below[1], below[0]), place(0.0, sizes[0])], &LoftWays::default())?);
            (vec![place(0.0, sizes[0]), place(number("h"), sizes[1])], [LoftEnd::Free, LoftEnd::Free])
        }
        "round_square" => {
            let place = (at(number("h")), vec![polygon(&square(number("half")))]);
            (vec![(at(0.0), vec![]), place], [LoftEnd::Round { weight: 1.0 }, LoftEnd::Free])
        }
        "wrong_round" => {
            let r = case.list("r");
            (vec![disc(0.0, r[0]), disc(number("h"), r[1])], [LoftEnd::Round { weight: 1.0 }, LoftEnd::Free])
        }
        _ if name.starts_with("round_") => {
            let tip = (at(0.0), vec![]);
            (vec![tip, disc(number("h"), number("r"))], [LoftEnd::Round { weight: number("weight") }, LoftEnd::Free])
        }
        _ => {
            let r = case.list("r");
            (vec![disc(0.0, r[0]), disc(number("h"), r[1])], leaning(case))
        }
    };
    if name.ends_with("far_away") {
        let [x, y, z] = case.three("at");
        places.iter_mut().for_each(|place| place.0.origin = place.0.origin + Vec3::new(x, y, z));
    }
    let ends = match &foot {
        Some(body) => {
            let bends = name.starts_with("beside_ball") && number("bends") == 1.0;
            [LoftEnd::Beside { body, bends, weight: 1.0 }, LoftEnd::Free]
        }
        None => ends,
    };
    made(shapes, &places, &LoftWays { ends, ..LoftWays::default() })
}

fn leaning(case: &Case) -> [LoftEnd<'static>; 2] {
    let (angles, weight) = (case.list("angles"), case.number("weight"));
    [0, 1].map(|i| LoftEnd::Leaning { angle: angles[i].to_radians(), weight })
}

#[test]
fn ends() {
    compare("loft_ends", |case| {
        let mut shapes = Shapes::default();
        let body = with_ends(&mut shapes, case)?;
        measured(&shapes, &body)
    });
}

fn arc(centre: Vec3, axis: Vec3, from: Vec3, angle: f64) -> Segment {
    let frame = Frame::new(centre, axis, from - centre).expect("a frame");
    Segment { curve: Curve::Circle { frame, radius: (from - centre).length() }, start: 0.0, end: angle }
}

/// The arc from a point on the floor to the one above it that bulges away from the axis.
fn bulged(from: Vec3, height: f64, bend: f64) -> Vec<Segment> {
    let out = from.unit().expect("a point beside the axis");
    let middle = from + Vec3::Z * (height / 2.0) - out * (bend * bend - height * height / 4.0).sqrt();
    vec![arc(middle, out.cross(Vec3::Z), from, 2.0 * (height / 2.0 / bend).asin())]
}

/// The place across a ring around the z axis: x points outwards.
fn around(radius: f64, angle: f64) -> Frame {
    let out = v(angle.cos(), angle.sin());
    Frame::new(out * radius, out.cross(Vec3::Z), out).expect("a frame")
}

/// Lofts with rails, along centre lines, and closed ones.
fn with_guides(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let number = |name: &str| case.number(name);
    let name = case.name.as_str();
    let round = |r: f64| circle(0.0, 0.0, r);
    let up = |z: f64, borders: &[Border]| (at(z), borders.to_vec());
    let even = |count: usize, r: f64| {
        (0..count).map(move |i| i as f64 / count as f64 * TAU).map(move |a| v(r * a.cos(), r * a.sin()))
    };
    let mut rails: Vec<Vec<Segment>> = Vec::new();
    let mut centre: Option<Vec<Segment>> = None;
    let mut closed = false;
    let mut ways = LoftWays::default();
    let ring = |borders: &[Border]| -> Vec<Place> {
        let count = number("sections") as usize;
        (0..count).map(|i| (around(number("radius"), i as f64 / count as f64 * TAU), borders.to_vec())).collect()
    };
    let places: Vec<Place> = match name {
        "rails_round" | "rails_two" | "rails_hole" | "rails_in_hole" => {
            let (r, h) = (number("r"), number("h"));
            rails = even(number("rails") as usize, r).map(|from| bulged(from, h, number("bend"))).collect();
            let borders = match name {
                "rails_hole" => vec![round(r), backwards(&round(number("hole")))],
                "rails_in_hole" => vec![round(number("outside")), backwards(&round(r))],
                _ => vec![round(r)],
            };
            vec![up(0.0, &borders), up(h, &borders)]
        }
        "rails_square" => {
            let (corners, h) = (square(number("half")), number("h"));
            rails = corners.iter().map(|&from| bulged(from, h, number("bend"))).collect();
            vec![up(0.0, &[polygon(&corners)]), up(h, &[polygon(&corners)])]
        }
        "rails_corner" | "rails_corner_hole" => {
            let (corners, h) = (square(number("half")), number("h"));
            for (&from, there) in corners.iter().zip(square(number("out"))) {
                let there = there + Vec3::Z * (h / 2.0);
                rails.push(vec![line(from, there), line(there, from + Vec3::Z * h)]);
            }
            let mut borders = vec![polygon(&corners)];
            if name == "rails_corner_hole" {
                borders.push(backwards(&round(number("r"))));
            }
            vec![up(0.0, &borders), up(h, &borders)]
        }
        "rails_ring" | "rails_ring_hole" | "wrong_open_rail" => {
            closed = true;
            let (radius, r) = (number("radius"), number("r"));
            let long = if name == "wrong_open_rail" { 1.5 * PI } else { TAU };
            let rail = |out: f64, z: f64| vec![arc(Vec3::Z * z, Vec3::Z, Vec3::new(out, 0.0, z), long)];
            rails = vec![rail(radius + r, 0.0), rail(radius, r), rail(radius - r, 0.0), rail(radius, -r)];
            let mut borders = vec![round(r)];
            if name == "rails_ring_hole" {
                borders.push(backwards(&round(number("hole"))));
            }
            ring(&borders)
        }
        "centre_ring_space" => {
            closed = true;
            let radius = number("radius");
            let (x, z) = (Vec3::X * radius, Vec3::Z * radius);
            let path = vec![
                arc(z, Vec3::Z, x + z, PI),
                arc(-x, Vec3::X, z - x, PI),
                arc(-z, -Vec3::Z, -x - z, PI),
                arc(x, -Vec3::X, x - z, PI),
            ];
            let disc = |(i, part): (usize, &Segment)| {
                let way = if i % 2 == 0 { Vec3::Y } else { -Vec3::Y };
                (Frame::around(part.start_point(), way).expect("a frame"), vec![round(number("r"))])
            };
            let places = path.iter().enumerate().map(disc).collect();
            centre = Some(path);
            places
        }
        "centre_corner" => {
            let (half, tall, aside) = (number("half"), number("up"), number("aside"));
            let corner = Vec3::Z * tall;
            centre = Some(vec![line(Vec3::ZERO, corner), line(corner, corner + Vec3::X * aside)]);
            let end = Frame::new(corner + Vec3::X * aside, Vec3::X, Vec3::Y).expect("a frame");
            vec![up(0.0, &[polygon(&square(half))]), (end, vec![polygon(&square(half))])]
        }
        _ if name.starts_with("centre_ring") => {
            closed = true;
            let radius = number("radius");
            centre = Some(vec![arc(Vec3::ZERO, Vec3::Z, Vec3::X * radius, TAU)]);
            let mut places = if name == "centre_ring_square" {
                ring(&[polygon(&square(number("half"))), backwards(&round(number("hole")))])
            } else {
                ring(&[round(number("r"))])
            };
            if name == "centre_ring_far" {
                let [x, y, z] = case.three("at");
                let by = Vec3::new(x, y, z);
                places.iter_mut().for_each(|place| place.0.origin = place.0.origin + by);
                centre = Some(vec![arc(by, Vec3::Z, by + Vec3::X * radius, TAU)]);
            }
            places
        }
        _ if name.starts_with("turned") => {
            closed = true;
            ways.ruled = number("smooth") == 0.0;
            let count = case.list("turned_by").len();
            let corners = number("corners") as usize;
            let place = |(i, turn): (usize, &f64)| {
                let half = number("half");
                let corner = |k: usize| {
                    let (sin, cos) = (turn.to_radians() + k as f64 / corners as f64 * TAU).sin_cos();
                    v(half * cos, half * sin)
                };
                let outline: Vec<Vec3> = (0..corners).map(corner).collect();
                (around(number("radius"), i as f64 / count as f64 * TAU), vec![polygon(&outline)])
            };
            case.list("turned_by").iter().enumerate().map(place).collect()
        }
        _ => {
            let (r, h) = (number("r"), number("h"));
            let places = vec![up(0.0, &[round(r)]), up(h, &[round(r)])];
            let straight = |x: f64, by: f64| vec![line(v(x, 0.0), Vec3::new(x + by, 0.0, h))];
            match name {
                "wrong_rail_beside" => rails = vec![straight(r, 0.1)],
                "wrong_both" => (rails, centre) = (vec![straight(r, 0.0)], Some(straight(0.0, 0.0))),
                "crossed_rails" => {
                    let rail = |x: f64| {
                        let there = Vec3::new(-x / 4.0, 0.0, h / 2.0);
                        vec![line(v(x, 0.0), there), line(there, Vec3::new(x, 0.0, h))]
                    };
                    rails = vec![rail(r), rail(-r)];
                }
                "wrong_order" => {
                    centre = Some(straight(0.0, 0.0));
                    let places = [places[0].clone(), places[1].clone(), up(h / 2.0, &[round(r)])];
                    return guided(shapes, &places, &rails, centre.as_deref(), closed, &ways);
                }
                other => unreachable!("{other} is not written here"),
            }
            places
        }
    };
    guided(shapes, &places, &rails, centre.as_deref(), closed, &ways)
}

fn guided(
    shapes: &mut Shapes,
    places: &[Place],
    rails: &[Vec<Segment>],
    centre_line: Option<&[Segment]>,
    closed: bool,
    ways: &LoftWays,
) -> Result<Body> {
    let sections: Vec<Section> = places.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    loft_with(shapes, &Loft { sections: &sections, rails, centre_line, closed, solid: true }, ways)
}

#[test]
fn guides_and_closed() {
    compare("loft_guides", |case| {
        let mut shapes = Shapes::default();
        let body = with_guides(&mut shapes, case)?;
        measured(&shapes, &body)
    });
}
