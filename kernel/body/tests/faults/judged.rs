// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The faults as OpenCascade and OpenSCAD judge them: `cases/judges/ops/boolean-faults*.py`. Every case is built here
//! with our kernel from the numbers in its file.

// `ours.rs` looks for `crate::judged`, which is this module, so the reader is handed on from here.
#[path = "../../../cases/ours.rs"]
mod ours;
#[path = "../../../cases/judged.rs"]
mod reader;
pub use reader::*;

use crate::make::*;
use body::partition::{cut_sheet, divide, join_sheets};
use body::{Body, Shapes, common, contact, cut, join, topology};
use feature::plastic::{Boss, Rest, boss, rest};
use feature::surface::{Cutter, Keep, trim};
use feature::{Axis, FaceKnife, Knife, split, split_face};
use geom::{Curve, Frame, Segment, Spline};
use num::{Result, Vec3};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// A half cylinder surface around an axis at the height `h` along `way`, from -r to r.
fn barrel(shapes: &mut Shapes, way: Vec3, side: Vec3, r: f64, h: f64) -> Result<Body> {
    let place = Frame { origin: Vec3::Z * h, x: side, y: Vec3::Z, z: way };
    sheet(shapes, place, &[border([arc(Vec3::ZERO, r, 0.0, PI)])], -r, r)
}

/// Two upright wedges that open towards both ends of a way.
fn wedges(shapes: &mut Shapes, way: Vec3, reach: f64) -> Result<Body> {
    let across = Vec3::Z.cross(way);
    let mut both = Vec::new();
    for side in [1.0, -1.0] {
        let ground = [Vec3::ZERO, way - across, way + across].map(|p| p * (side * reach));
        both.push(raise(shapes, level(-1.0), &[polygon(&ground)], 0.0, 90.0)?);
    }
    Ok(together(&both))
}

fn sheets(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let (r, h) = (case.number("radius"), case.number("height"));
    let along_x = barrel(shapes, Vec3::X, Vec3::Y, r, h)?;
    let pieces = match case.name.as_str() {
        "barrel_cut" => {
            let reach = case.number("reach");
            let tool = rod(shapes, v(0.0, -reach, h), v(0.0, reach, h), r)?;
            cut_sheet(shapes, &along_x, &[&tool])?
        }
        "barrel_vault" => {
            let reach = r + case.number("margin");
            let along_y = barrel(shapes, Vec3::Y, -Vec3::X, r, h)?;
            let (ends_x, ends_y) = (wedges(shapes, Vec3::X, reach)?, wedges(shapes, Vec3::Y, reach)?);
            let mut left = cut_sheet(shapes, &along_x, &[&ends_y])?;
            left.extend(cut_sheet(shapes, &along_y, &[&ends_x])?);
            join_sheets(shapes, &left.iter().collect::<Vec<_>>())?
        }
        _ => {
            let mut tools = vec![wedges(shapes, Vec3::Y, r + case.number("margin"))?];
            for x in case.list("at") {
                tools.push(rod(shapes, v(x, 0.0, h), v(x, 0.0, h + 50.0), case.number("hole"))?);
            }
            cut_sheet(shapes, &along_x, &tools.iter().collect::<Vec<_>>())?
        }
    };
    Ok(together(&pieces))
}

/// The bodies of the cell that lies in all bodies of `inside` and in no other one, or, with `any`, in all of `inside`.
fn cell(shapes: &mut Shapes, bodies: &[Body], inside: &[u32], any: bool) -> Result<Body> {
    let parts = divide(shapes, &bodies.iter().collect::<Vec<_>>())?;
    let found: Vec<&Body> = parts
        .solids
        .iter()
        .filter(|part| inside.iter().all(|i| part.from.contains(i)) && (any || part.from.len() == inside.len()))
        .map(|part| &part.body)
        .collect();
    join(shapes, &found)
}

/// Discs or balls at the corners of a triangle: `join`, `all`, `one`, `two` or `pair`.
fn three(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let (r, q) = (case.number("radius"), case.number("side") / 3f64.sqrt());
    let mut all = Vec::new();
    for p in around(3, q, 90.0) {
        all.push(if case.name.starts_with("discs") {
            rod(shapes, p, p + Vec3::Z * case.number("height"), r)?
        } else {
            feature::sphere(shapes, p, r)?
        });
    }
    match case.name.split('_').nth(1).expect("a kind") {
        "join" => join(shapes, &all.iter().collect::<Vec<_>>()),
        "all" => cell(shapes, &all, &[0, 1, 2], false),
        "one" => cell(shapes, &all, &[0], false),
        "two" => cell(shapes, &all, &[0, 1], false),
        _ => cell(shapes, &all, &[0, 1], true),
    }
}

/// The thick bar, three thinner ones in it and their cores.
fn bars(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let (long, out) = (case.number("long"), case.number("out"));
    let mut all = vec![rod(shapes, Vec3::ZERO, Vec3::X * long, case.number("big"))?];
    for radius in [case.number("tube"), case.number("core")] {
        for p in around(3, out, 90.0) {
            let start = v(0.0, p.x, p.y);
            all.push(rod(shapes, start, start + Vec3::X * long, radius)?);
        }
    }
    match case.name.rsplit('_').next().expect("a kind") {
        "rest" => cell(shapes, &all, &[0], false),
        "tube" => cell(shapes, &all, &[0, 1], false),
        "core" => cell(shapes, &all, &[0, 1, 4], false),
        _ => join(shapes, &all.iter().collect::<Vec<_>>()),
    }
}

#[test]
fn judged_divided() {
    compare("boolean-faults", |case| -> Result<Ours> {
        let mut shapes = Shapes::default();
        let body = if case.name.starts_with("barrel") {
            sheets(case, &mut shapes)?
        } else if case.name.starts_with("bars") {
            bars(case, &mut shapes)?
        } else {
            three(case, &mut shapes)?
        };
        measured(&shapes, &body)
    });
}

/// Everything about a body. Its box is taken from the mesh divided twice with the new corners on the exact surfaces: the
/// box of the mesh alone ends up to 0.002 mm inside of a curved face, more than the 0.001 mm that is compared.
fn measured(shapes: &Shapes, body: &Body) -> Result<Ours> {
    let mut all = ours::body(shapes, body)?;
    if !body.mesh.triangles.is_empty() {
        let finer = ours::divided(shapes, &ours::divided(shapes, &body.mesh));
        let box_ = body::measure::bounds(&finer, &Frame::WORLD)?;
        for (name, value) in &mut all.values {
            if name == "box" {
                *value = vec![box_.min.x, box_.min.y, box_.min.z, box_.max.x, box_.max.y, box_.max.z];
            }
        }
    }
    Ok(all)
}

fn point(of: &[f64]) -> Vec3 {
    v(of[0], of[1], of[2])
}

/// A half rod: a half disc from the angle `turn` in degrees, raised from `low` to `high`.
fn half_rod(shapes: &mut Shapes, r: f64, turn: f64, low: f64, high: f64) -> Result<Body> {
    let from = turn.to_radians();
    let ends = [from, from + PI].map(|w| at(r * w.cos(), r * w.sin()));
    let way = border([arc(Vec3::ZERO, r, from, from + PI), line(ends[1], ends[0])]);
    raise(shapes, level(0.0), &[way], low, high)
}

fn joined(shapes: &mut Shapes, bodies: &[Body]) -> Result<Body> {
    join(shapes, &bodies.iter().collect::<Vec<_>>())
}

/// Plugs and rods of the radius that is there already, in a frame that is turned by `about` and leans by `lean`.
fn widths(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let (about, lean, r, high) = (case.number("about"), case.number("lean"), case.number("r"), case.number("high"));
    let x = v(about.cos(), about.sin(), 0.0);
    let z = v(-about.sin() * lean.sin(), about.cos() * lean.sin(), lean.cos());
    let place = Frame { origin: point(&case.three("origin")), x, y: z.cross(x), z };
    let up = |h: f64| place.origin + place.z * h;
    let side = rectangle(at(-20.0, -20.0), at(20.0, 20.0));
    let plate = raise(shapes, place, &[side.clone(), hole(Vec3::ZERO, r)], 0.0, high)?;
    let spin = place.x * 0.3_f64.cos() + place.y * 0.3_f64.sin();
    let other = Frame { x: spin, y: place.z.cross(spin), ..place };
    let plug = raise(shapes, other, &[circle(Vec3::ZERO, r)], 0.0, high)?;
    if case.word("kind") == "full" {
        return join(shapes, &[&plate, &plug]);
    }
    let whole = raise(shapes, place, &[side], 0.0, high)?;
    let again = cut(shapes, &whole, &[&plug])?;
    match case.word("kind") {
        "hole" => Ok(again),
        "gone" => cut(shapes, &again, &[&plate]),
        "rod_gone" => {
            let longer = rod(shapes, up(-1.0), up(high + 1.0), r)?;
            cut(shapes, &plug, &[&longer])
        }
        kind => {
            let long = rod(shapes, up(4.0), up(30.0), r)?;
            if kind == "short" { cut(shapes, &plug, &[&long]) } else { cut(shapes, &long, &[&plug]) }
        }
    }
}

/// Where the way from the first ball to the second one points.
fn way_of(turn: f64) -> Vec3 {
    v(turn.cos(), turn.sin(), 0.3 * turn).unit().expect("a way")
}

fn balls_that_graze(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let (r, s, deep) = (case.number("r"), case.number("s"), case.number("deep"));
    let way = way_of(case.number("turn"));
    let d = r + s - deep;
    let x = (d * d + r * r - s * s) / (2.0 * d);
    let one = feature::sphere(shapes, way * -x, r)?;
    let two = feature::sphere(shapes, way * (d - x), s)?;
    common(shapes, &[&one, &two])
}

fn graze_other(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let (deep, way) = (case.number("deep"), way_of(case.number("turn")));
    let across = way.cross(Vec3::Z).unit().expect("a way across");
    let ball = feature::sphere(shapes, Vec3::ZERO, 10.0)?;
    let other = if case.word("kind") == "rod" {
        let middle = way * (16.0 - deep);
        rod(shapes, middle - across * 20.0, middle + across * 20.0, 6.0)?
    } else {
        feature::torus(shapes, &Axis { origin: way * (30.0 - deep), direction: across }, 16.0, 4.0)?
    };
    common(shapes, &[&ball, &other])
}

/// Two strips under the same spline, one from 0 to 10, the other one from `start` to 20.
fn strips(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let points: Vec<Vec3> = case.rows("points").iter().map(|p| at(p[0], p[1])).collect();
    let way = Spline { degree: 3, knots: case.list("knots"), points: points.clone(), weights: Vec::new() };
    let (start, end) = (way.knots[0], way.knots[way.knots.len() - 1]);
    let wide = points[points.len() - 1].x;
    let way = Arc::new(way);
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let mut both = Vec::new();
    for (low, from, to) in [(case.number("first"), 0.0, 10.0), (case.number("low"), case.number("start"), 20.0)] {
        let upper = Segment { curve: Curve::Spline(way.clone()), start, end }.reversed();
        let side = border([
            line(at(0.0, -low), at(wide, -low)),
            line(at(wide, -low), at(wide, 0.0)),
            upper,
            line(at(0.0, 0.0), at(0.0, -low)),
        ]);
        both.push(raise(shapes, place, &[side], from, to)?);
    }
    joined(shapes, &both)
}

fn contacts(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    if case.name == "contact_foot" {
        let holes = [(-37.0, -24.0), (37.0, -24.0), (37.0, 24.0), (-37.0, 24.0)].map(|(x, y)| at(x, y));
        let mut upper = vec![rounded(case.number("wide"), case.number("deep"), case.number("r"))];
        upper.extend(holes.iter().map(|p| hole(*p, case.number("upper"))));
        let flange = raise(shapes, level(0.0), &upper, 0.0, case.number("high"))?;
        let mut lower = vec![rectangle(at(-66.0, -44.0), at(66.0, 44.0))];
        lower.extend(holes.iter().map(|p| hole(*p, case.number("lower"))));
        let plate = raise(shapes, level(0.0), &lower, -10.0, 0.0)?;
        let ring = [circle(Vec3::ZERO, case.number("outer")), hole(Vec3::ZERO, case.number("inner"))];
        let groove = raise(shapes, level(0.0), &ring, -2.0, 1.0)?;
        let plate = cut(shapes, &plate, &[&groove])?;
        contact(shapes, &flange, &plate)
    } else if case.name.starts_with("contact_post") {
        let corners: Vec<Vec3> =
            around(case.number("count") as usize, case.number("r"), case.number("phase")).collect();
        let post = raise(shapes, level(0.0), &[polygon(&corners)], 0.0, 9.0)?;
        let plate = block(shapes, v(-30.0, case.number("from_"), -5.0), v(30.0, 30.0, 0.0))?;
        contact(shapes, &post, &plate)
    } else {
        let (r, x, y) = (case.number("r"), case.number("x"), case.number("y"));
        let below = rod(shapes, v(0.0, 0.0, -5.0), Vec3::ZERO, r)?;
        let above = rod(shapes, v(x, y, 0.0), v(x, y, 4.0), r)?;
        contact(shapes, &above, &below)
    }
}

fn part(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let name = case.name.as_str();
    if name == "corner_pockets" {
        let (size, high, floor) = (case.number("size"), case.number("high"), case.number("floor"));
        let half = size / 2.0;
        let plate = block(shapes, Vec3::ZERO, v(size, size, high))?;
        let one = block(shapes, v(-1.0, -1.0, floor), v(half, half, high + 1.0))?;
        let two = block(shapes, v(half, half, floor), v(size + 1.0, size + 1.0, high + 1.0))?;
        cut(shapes, &plate, &[&one, &two])
    } else if name.starts_with("halves") {
        let (r, turn, other) = (case.number("r"), case.number("turn"), case.two("other"));
        let one = half_rod(shapes, r, turn, 0.0, case.number("high"))?;
        let two = half_rod(shapes, r, turn + 180.0, other[0], other[1])?;
        join(shapes, &[&one, &two])
    } else if name == "rod_stack" {
        let (r, long) = (case.number("r"), case.number("long"));
        let mut all = Vec::new();
        for i in 0..case.number("count") as u32 {
            let low = Vec3::Z * (long * f64::from(i));
            all.push(rod(shapes, low, low + Vec3::Z * long, r)?);
        }
        joined(shapes, &all)
    } else if name.starts_with("lean") {
        let lean = case.number("lean");
        let first = block(shapes, Vec3::ZERO, v(20.0, 20.0, 10.0))?;
        let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let side = polygon(&[at(20.0, 0.0), at(40.0, 0.0), at(40.0, 10.0 + 20.0 * lean), at(20.0, 10.0)]);
        let second = raise(shapes, place, &[side], -20.0, 0.0)?;
        join(shapes, &[&first, &second])
    } else if name.starts_with("lens") {
        balls_that_graze(case, shapes)
    } else if name.starts_with("graze") {
        graze_other(case, shapes)
    } else if name.starts_with("strips") {
        strips(case, shapes)
    } else if name.starts_with("contact") {
        contacts(case, shapes)
    } else {
        widths(case, shapes)
    }
}

#[test]
fn judged_parts() {
    compare("boolean-faults-parts", |case| -> Result<Ours> {
        let mut shapes = Shapes::default();
        let body = part(case, &mut shapes)?;
        // OpenCascade keeps the two leaning faces apart, so only the sizes are asked for.
        if case.name == "lean_joined" {
            let size = body::measure(&shapes, &body)?;
            return Ok(Ours::numbers(&[("volume", size.volume), ("area", size.area)]));
        }
        let mut found = measured(&shapes, &body)?;
        // Where the two pockets meet, four faces end on one upright line. The judges count one edge there; our mesh has
        // two, one for each pair of faces, as each side of a triangle has one neighbour.
        if case.name == "corner_pockets" {
            found.without = &["edges"];
        }
        Ok(found)
    });
}

fn gores(case: &Case, shapes: &mut Shapes) -> Result<Ours> {
    let (r, z, count) = (case.number("r"), case.number("level"), case.number("count"));
    let ball = feature::sphere(shapes, Vec3::ZERO, r)?;
    let front = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let far = r + 10.0;
    let levels = [z, -z].map(|z| border([line(at(-far, z), at(far, z))]));
    let faces = topology(shapes, &ball)?;
    let ball = split_face(shapes, &ball, &faces, &[], FaceKnife::Sketch(&front, &levels))?;
    let faces = topology(shapes, &ball)?;
    let belt = (0u32..).zip(&faces.faces).max_by(|a, b| a.1.area.total_cmp(&b.1.area)).expect("faces").0;
    let lines: Vec<_> = (0..count as u32 / 2)
        .map(|i| {
            let (sin, cos) = (TAU * f64::from(i) / count).sin_cos();
            border([line(at(-far * cos, -far * sin), at(far * cos, far * sin))])
        })
        .collect();
    let done = split_face(shapes, &ball, &faces, &[belt], FaceKnife::Sketch(&Frame::WORLD, &lines))?;
    let mut areas: Vec<f64> = topology(shapes, &done)?.faces.iter().map(|face| face.area).collect();
    areas.sort_by(f64::total_cmp);
    let gores = &areas[2..];
    Ok(Ours::numbers(&[
        ("pieces", areas.len() as f64),
        ("cap", areas[0]),
        ("gore_least", gores[0]),
        ("gore_most", gores[gores.len() - 1]),
        ("area", areas.iter().sum()),
    ]))
}

fn a_rest(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let (r, long, half) = (case.number("r"), case.number("long"), case.number("half"));
    let along = case.two("along");
    let bar = rod(shapes, Vec3::ZERO, Vec3::X * long, r)?;
    let ball = feature::sphere(shapes, Vec3::X * long, r)?;
    let nose = cone(shapes, Vec3::X * -case.number("reach"), case.number("nose"), Vec3::ZERO, r)?;
    let handle = join(shapes, &[&bar, &ball, &nose])?;
    let place = Frame { origin: Vec3::Z * case.number("plane"), ..Frame::WORLD };
    let borders = [rectangle(at(along[0], -half), at(along[1], half))];
    rest(shapes, &handle, &Rest { place, borders: &borders, wall: None })
}

fn trimmed(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let ball = feature::sphere(shapes, Vec3::ZERO, case.number("r"))?;
    let mut skin = Body { mesh: ball.mesh, solid: false };
    for way in case.rows("ways").iter().take(case.number("count") as usize) {
        let normal = point(way).unit().expect("a way");
        let plane = Frame::around(normal * -case.number("back"), normal).expect("a plane");
        skin = trim(shapes, &skin, &[Cutter::Plane(&plane)], &Keep::Front)?;
    }
    Ok(skin)
}

fn a_boss(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let mut borders = vec![rectangle(at(-20.0, -20.0), at(20.0, 20.0))];
    borders.extend(case.rows("holes").iter().filter(|h| h[2] > 0.0).map(|h| hole(at(h[0], h[1]), h[2])));
    let plate = raise(shapes, level(0.0), &borders, 0.0, 2.0)?;
    let place = Frame { origin: v(case.number("at"), 0.0, 9.0), ..Frame::WORLD };
    let post = Boss { foot: case.number("foot"), draft: case.number("draft"), ..Boss::new(case.number("diameter")) };
    boss(shapes, &plate, &place, &post)
}

/// One half of a block that a knife with a parabola divides; the knife ends inside and is made longer.
fn a_knife(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let corners: Vec<Vec3> = case.rows("curve").iter().map(|p| at(p[0], p[1])).collect();
    let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    let curve = Spline { degree: 2, knots, points: corners.clone(), weights: Vec::new() };
    let curve = Segment { curve: Curve::Spline(Arc::new(curve)), start: 0.0, end: 1.0 };
    let pieces = border([line(at(-78.0, corners[0].y), corners[0]), curve]);
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let wide = case.number("wide");
    let knife = sheet(shapes, place, &[pieces], -wide, wide)?;
    let stock = raise(shapes, level(0.0), &[rectangle(at(-70.0, -30.0), at(70.0, 30.0))], 0.0, 52.0)?;
    let mut parts = split(shapes, &stock, Knife::Body { body: &knife, extend: true })?;
    let mut sizes = Vec::new();
    for body in &parts {
        sizes.push(body::measure(shapes, body)?.volume);
    }
    assert_eq!(parts.len(), 2, "halves");
    // The part under the knife is the larger one.
    let lower = usize::from(sizes[1] > sizes[0]);
    Ok(parts.swap_remove(if case.word("side") == "lower" { lower } else { 1 - lower }))
}

#[test]
fn judged_features() {
    compare("boolean-faults-features", |case| -> Result<Ours> {
        let mut shapes = Shapes::default();
        let body = match case.name.split('_').next().expect("a kind") {
            "gores" => return gores(case, &mut shapes),
            "trim" => trimmed(case, &mut shapes)?,
            "boss" => a_boss(case, &mut shapes)?,
            "rest" => a_rest(case, &mut shapes)?,
            _ => a_knife(case, &mut shapes)?,
        };
        let mut found = measured(&shapes, &body)?;
        // One arc of the border runs over the seam of the judge's sphere, which counts the two pieces of a free border.
        if case.name == "trim_three" {
            found.without = &["edges"];
        }
        Ok(found)
    });
}

/// A torus with cones that begin inside of its tube.
fn claws(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let centre = point(&case.three("centre"));
    let (start, tip) = (point(&case.three("start")), point(&case.three("tip")));
    let axis = Axis { origin: centre, direction: Vec3::Z };
    let ring = feature::torus(shapes, &axis, case.number("major"), case.number("minor"))?;
    let count = case.number("count") as u32;
    let mut all = Vec::new();
    for i in 0..count {
        let (sin, cos) = (TAU * f64::from(i) / f64::from(count)).sin_cos();
        let turned = |p: Vec3| {
            let d = p - centre;
            centre + v(d.x * cos - d.y * sin, d.x * sin + d.y * cos, d.z)
        };
        all.push(cone(shapes, turned(start), case.number("begin"), turned(tip), case.number("end"))?);
    }
    match case.name.as_str() {
        "claw_common" => common(shapes, &[&ring, &all[0]]),
        "claw_cut" => cut(shapes, &ring, &[&all[0]]),
        _ => {
            all.insert(0, ring);
            joined(shapes, &all)
        }
    }
}

/// Fourteen rods with balls at both ends, apart from each other.
fn lamp(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let count = case.number("count") as usize;
    let turn = case.number("turn");
    let lows: Vec<Vec3> = around(count, case.number("low"), 0.0).collect();
    let highs: Vec<Vec3> = around(count, case.number("high"), turn).collect();
    let mut all = Vec::new();
    for (low, high) in lows.into_iter().zip(highs) {
        let high = high + Vec3::Z * case.number("height");
        let stick = rod(shapes, low, high, case.number("r"))?;
        let ends =
            [feature::sphere(shapes, low, case.number("ball"))?, feature::sphere(shapes, high, case.number("ball"))?];
        let [one, two] = ends;
        if case.number("loose") == 0.0 {
            all.push(join(shapes, &[&stick, &one, &two])?);
        } else {
            all.extend([stick, one, two]);
        }
    }
    joined(shapes, &all)
}

fn star(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let (r, long) = (case.number("r"), case.number("long"));
    let mut all = vec![feature::sphere(shapes, Vec3::ZERO, r)?];
    for way in [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z] {
        all.push(rod(shapes, Vec3::ZERO, way * long, r)?);
    }
    joined(shapes, &all)
}

fn lattice(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let (r, half) = (case.number("r"), case.number("half"));
    let mut all = vec![feature::sphere(shapes, Vec3::ZERO, r)?];
    for i in 0..8 {
        let sign = |bit: i32| if i & bit == 0 { half } else { -half };
        let corner = v(sign(1), sign(2), sign(4));
        all.push(rod(shapes, Vec3::ZERO, corner, r)?);
        all.push(feature::sphere(shapes, corner, r)?);
    }
    joined(shapes, &all)
}

fn wheel(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let (z, major, half) = (case.number("height"), case.number("major"), case.number("half"));
    let middle = v(0.0, 0.0, z);
    let ring = feature::torus(shapes, &Axis { origin: middle, direction: Vec3::Z }, major, case.number("minor"))?;
    let hub = rod(shapes, middle - Vec3::Z * half, middle + Vec3::Z * half, case.number("hub"))?;
    let mut all = vec![ring, hub];
    for way in around(3, 1.0, 0.0) {
        all.push(rod(shapes, middle + way * 10.0, middle + way * major, case.number("spoke"))?);
    }
    joined(shapes, &all)
}

/// Cones along x, each from one step to the next, and a ball.
fn pawn(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let mut all = Vec::new();
    for pair in case.rows("steps").windows(2) {
        all.push(cone(shapes, Vec3::X * pair[0][0], pair[0][1], Vec3::X * pair[1][0], pair[1][1])?);
    }
    all.push(feature::sphere(shapes, Vec3::X * case.number("at"), case.number("ball"))?);
    joined(shapes, &all)
}

/// The half of the mould of a part that opens along z (`front`) or against it.
fn mould(shapes: &mut Shapes, part: &Body, whole: &Body, front: bool) -> Result<Body> {
    let faces = topology(shapes, part)?;
    let parting = feature::parting(shapes, part, &faces, Vec3::Z, false)?;
    let halves = feature::split_mould(shapes, &parting, whole, None)?;
    Ok(if front { halves.front } else { halves.back })
}

#[test]
fn judged_joins() {
    compare("boolean-faults-joins", |case| -> Result<Ours> {
        let mut shapes = Shapes::default();
        let name = case.name.as_str();
        let body = if name.starts_with("claw") {
            claws(case, &mut shapes)?
        } else if name.starts_with("ring_balls") {
            let major = case.number("major");
            let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
            let ring = feature::torus(&mut shapes, &axis, major, case.number("minor"))?;
            let one = feature::sphere(&mut shapes, Vec3::X * -major, case.number("ball"))?;
            let two = feature::sphere(&mut shapes, Vec3::X * major, case.number("ball"))?;
            join(&shapes, &[&ring, &one, &two])?
        } else if name == "lattice_cell" {
            lattice(case, &mut shapes)?
        } else if name.starts_with("lamp") {
            lamp(case, &mut shapes)?
        } else if name == "star" {
            star(case, &mut shapes)?
        } else if name == "wheel" {
            wheel(case, &mut shapes)?
        } else if name.starts_with("pawn") {
            let part = pawn(case, &mut shapes)?;
            if name.starts_with("pawn_mould") || name == "pawn_crossed_front" {
                let whole = block(&mut shapes, point(&case.three("low")), point(&case.three("high")))?;
                mould(&mut shapes, &part, &whole, case.number("side") > 0.0)?
            } else {
                part
            }
        } else {
            let mut rods = Vec::new();
            for r in case.rows("rods") {
                rods.push(rod(&mut shapes, Vec3::X * r[0], Vec3::X * r[1], r[2])?);
            }
            let part = joined(&mut shapes, &rods)?;
            let whole = block(&mut shapes, v(-50.0, -28.0, -28.0), v(50.0, 28.0, 28.0))?;
            mould(&mut shapes, &part, &whole, true)?
        };
        measured(&shapes, &body)
    });
}
