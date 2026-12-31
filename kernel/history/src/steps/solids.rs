// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Solids from sizes and from sketches.
//!
//! | Step | Its faces |
//! | --- | --- |
//! | `block` | `bottom`, `top`, `front` (-y), `back` (+y), `left` (-x), `right` (+x) |
//! | `cylinder` | `bottom`, `top`, `side` |
//! | `ball` | `side` |
//! | `extrude` | `start`, `end`, and `side N` over the side N of the sketch |
//! | `revolve` | the same; without `start` and `end` for a whole turn |

use super::bodies::combine;
use super::places::{direction, point_of, point_settings, with_all};
use crate::names::walls;
use crate::{Drawn, Kind, Mark, Named, Operation, Setting, Use, Work};
use feature::{Axis, End, Extrude, Revolve};
use geom::Frame;
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;

pub(super) fn all() -> Vec<Operation> {
    let named = |operation: Operation| operation.with(Setting::new("name", "Name of the body", Kind::New));
    let combined = |operation: Operation| {
        operation
            .with(Setting::new("sketch", "Sketch", Kind::Sketches))
            .with(Setting::choice("how", "What becomes of it", &["new", "join", "cut", "common"]))
            .with(Setting::new("name", "Name of a new body", Kind::New).or(""))
            .with(Setting::new("body", "Body for join, cut and common", Kind::Bodies(Use::Change)).or(""))
    };
    vec![
        with_all(named(Operation::new("block", "A block with its sides along the axes.", block)), point_settings())
            .with(Setting::new("width", "Along x", Kind::Length))
            .with(Setting::new("depth", "Along y", Kind::Length))
            .with(Setting::new("height", "Along z", Kind::Length))
            .with(Setting::switch("centred", "The point is the middle of its bottom, not a corner", false)),
        with_all(
            named(Operation::new("cylinder", "A round bar, or a cone with two sizes.", cylinder)),
            point_settings(),
        )
        .with(Setting::new("diameter", "Diameter", Kind::Length))
        .with(Setting::length("upper", "Diameter at the other end; below 0 the same", -1.0))
        .with(Setting::new("height", "Height", Kind::Length))
        .with(Setting::choice("axis", "Direction of the axis", &["z", "x", "y"])),
        with_all(named(Operation::new("ball", "A ball.", ball)), point_settings()).with(Setting::new(
            "diameter",
            "Diameter",
            Kind::Length,
        )),
        combined(Operation::new("extrude", "A sketch pushed along its normal.", extrude))
            .with(Setting::new("distance", "How far; below 0 to the back", Kind::Length))
            .with(Setting::length("start", "Where it begins above the sketch", 0.0))
            .with(Setting::switch("both", "The distance lies half on each side", false))
            .with(Setting::angle("taper", "How far the sides lean outwards", 0.0).between(-89.0, 89.0)),
        combined(Operation::new("revolve", "A sketch turned around an axis in its plane.", revolve))
            .with(Setting::choice("axis", "Axis of the sketch", &["second", "first"]))
            .with(Setting::length("beside", "How far the axis lies beside the origin of the sketch", 0.0))
            .with(Setting::angle("angle", "How far it turns", 360.0).between(0.0, 360.0))
            .with(Setting::angle("start", "Where it begins", 0.0)),
    ]
}

fn sizes<const N: usize>(work: &Work, keys: [&str; N]) -> Result<[f64; N]> {
    let mut all = [0.0; N];
    for (size, key) in all.iter_mut().zip(keys) {
        *size = work.number(key)?;
        if *size <= 0.0 {
            return Err(Error::refused(format!("{key} is {size} mm, and has to be above 0")));
        }
    }
    Ok(all)
}

fn give(work: &mut Work, body: Named) -> Result<()> {
    let name = work.text("name")?.to_string();
    work.put(&name, body)
}

fn block(work: &mut Work) -> Result<()> {
    let [width, depth, height] = sizes(work, ["width", "depth", "height"])?;
    let mut low = point_of(work)?;
    if work.is_on("centred")? {
        low = low - Vec3::new(width / 2.0, depth / 2.0, 0.0);
    }
    let size = Vec3::new(width, depth, height);
    let place = Frame { origin: low + size / 2.0, ..Frame::WORLD };
    let body = feature::cuboid(&mut work.shapes, &place, size)?;
    let middle = place.origin;
    let roles = [
        ("left", -Vec3::X * (width / 2.0)),
        ("right", Vec3::X * (width / 2.0)),
        ("front", -Vec3::Y * (depth / 2.0)),
        ("back", Vec3::Y * (depth / 2.0)),
        ("bottom", -Vec3::Z * (height / 2.0)),
        ("top", Vec3::Z * (height / 2.0)),
    ];
    let body = work.fresh(body, &roles.map(|(role, way)| Mark::role(role, vec![middle + way])))?;
    give(work, body)
}

fn cylinder(work: &mut Work) -> Result<()> {
    let [diameter, height] = sizes(work, ["diameter", "height"])?;
    let (low, axis) = (point_of(work)?, direction(work.text("axis")?));
    let upper = work.number("upper")?;
    let [bottom, top] = [diameter, if upper < 0.0 { diameter } else { upper }].map(|size| size / 2.0);
    let high = low + axis * height;
    let body = feature::cone(&mut work.shapes, End { centre: low, radius: bottom }, End { centre: high, radius: top })?;
    let across = Frame::around(low, axis).ok_or_else(|| Error::broken("an axis without a direction"))?.x;
    let side = [1.0, -1.0].map(|way| (low + high) / 2.0 + across * (way * (bottom + top) / 2.0));
    let marks = [Mark::role("side", side.to_vec()), Mark::role("bottom", vec![low]), Mark::role("top", vec![high])];
    let body = work.fresh(body, &marks)?;
    give(work, body)
}

fn ball(work: &mut Work) -> Result<()> {
    let [diameter] = sizes(work, ["diameter"])?;
    let centre = point_of(work)?;
    let body = feature::sphere(&mut work.shapes, centre, diameter / 2.0)?;
    let body = work.fresh(body, &[Mark::role("side", vec![centre + Vec3::X * (diameter / 2.0)])])?;
    give(work, body)
}

fn sketch(work: &Work) -> Result<std::sync::Arc<Drawn>> {
    let mut all = work.sketches("sketch")?;
    if all.len() == 1 { Ok(all.swap_remove(0).1) } else { Err(Error::argument("this step takes one sketch")) }
}

/// Places in the middle of the area, on both sides of its longest border side.
fn inside(drawn: &Drawn) -> Vec<Vec3> {
    let mut all = Vec::new();
    for (_, segment) in &drawn.borders[0] {
        for share in [0.5, 0.31] {
            let t = segment.start + (segment.end - segment.start) * share;
            let way = if segment.end < segment.start { -1.0 } else { 1.0 };
            if let Some(along) = segment.curve.tangent(t) {
                let left = Vec3::new(-along.y, along.x, 0.0) * way;
                // Close to the border, so that no hole is there; the area lies on its left
                all.push(segment.curve.point(t) + left * 0.02);
            }
        }
    }
    all
}

fn extrude(work: &mut Work) -> Result<()> {
    let drawn = sketch(work)?;
    let distance = work.number("distance")?;
    if distance == 0.0 {
        return Err(Error::refused("an extrusion of 0 mm has no volume"));
    }
    let first = work.number("start")? - if work.is_on("both")? { distance / 2.0 } else { 0.0 };
    let last = first + distance;
    let taper = work.number("taper")?;
    let step = Extrude {
        place: drawn.place,
        borders: &drawn.outlines(),
        start: first,
        end: last,
        taper: [taper; 2],
        solid: true,
    };
    let body = feature::extrude(&mut work.shapes, &step)?;
    let normal = drawn.place.z;
    let lean = taper.tan();
    let height = |share: f64| first + distance * share;
    let mut marks: Vec<Mark> = Vec::new();
    if taper == 0.0 {
        marks.extend(walls(&drawn, |p| [0.5, 0.13].map(|share| p + normal * height(share)).to_vec()));
    } else {
        marks.extend(leaning(&drawn, lean, [first, last]));
    }
    for (role, at) in [("start", first), ("end", last)] {
        // A narrow end leans away from the border; then the plane alone tells it
        let points = inside(&drawn).into_iter().map(|p| drawn.place.point(p) + normal * at).collect();
        marks.push(Mark { loose: true, ..Mark::role(role, points) });
    }
    let body = work.fresh(body, &marks)?;
    combine(work, body)
}

/// Marks on walls that lean outwards: the places move square to the side as they go up.
fn leaning(drawn: &Drawn, lean: f64, [first, last]: [f64; 2]) -> Vec<Mark> {
    // The outlines have their size in the plane of the sketch, or at the start when the plane lies outside
    let base = if first * last <= 0.0 { 0.0 } else { first };
    let mark = |(name, segment): (&str, &geom::Segment)| {
        let mut points = Vec::new();
        for share in [0.5, 0.27, 0.71] {
            let t = segment.start + (segment.end - segment.start) * share;
            let way = if segment.end < segment.start { -1.0 } else { 1.0 };
            let Some(along) = segment.curve.tangent(t) else { continue };
            let out = Vec3::new(along.y, -along.x, 0.0) * way;
            for height in [0.5, 0.13].map(|share| first + (last - first) * share) {
                let p = segment.curve.point(t) + out * ((height - base).abs() * lean);
                points.push(drawn.place.point(p + Vec3::Z * height));
            }
        }
        Mark { loose: true, ..Mark::role(format!("side {name}"), points) }
    };
    drawn.sides().map(mark).collect()
}

fn revolve(work: &mut Work) -> Result<()> {
    let drawn = sketch(work)?;
    let (start, angle) = (work.number("start")?, work.number("angle")?);
    if angle == 0.0 {
        return Err(Error::refused("a turn of 0 degrees has no volume"));
    }
    let beside = work.number("beside")?;
    let Frame { origin, x, y, .. } = drawn.place;
    let axis = match work.text("axis")? {
        "first" => Axis { origin: origin + y * beside, direction: x },
        _ => Axis { origin: origin + x * beside, direction: y },
    };
    // 360 degrees are a whole turn, whatever the last digit says
    let is_whole = angle > TAU - 1e-9;
    let end = if is_whole { start + TAU } else { start + angle };
    let step = Revolve { place: drawn.place, borders: &drawn.outlines(), axis, start, end, solid: true };
    let body = feature::revolve(&mut work.shapes, &step)?;
    let turned = |angle: f64| feature::turn(&axis, angle);
    let ways = [0.5, 0.13].map(|share| turned(start + (end - start) * share));
    let [one, two] = ways;
    let (one, two) = (one?, two?);
    let mut marks = walls(&drawn, |p| vec![one.point(p), two.point(p)]);
    if !is_whole {
        for (role, at) in [("start", start), ("end", end)] {
            let matrix = turned(at)?;
            let points = inside(&drawn).into_iter().map(|p| matrix.point(drawn.place.point(p))).collect();
            marks.push(Mark { loose: true, ..Mark::role(role, points) });
        }
    }
    let body = work.fresh(body, &marks)?;
    combine(work, body)
}
