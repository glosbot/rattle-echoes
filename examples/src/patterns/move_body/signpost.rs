// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A finger post put together from parts that lie ready on the ground: each is brought to its place by points or faces.

use crate::draw::{arrow, at, block, dots, level, line, polygon, raise, rectangle, rod, round_hole, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Face, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment},
    cut,
    helpers::{align, from_point_to_point, two_points},
    join, moved,
    solid::{Extrude, extrude, sphere},
    surface::Surface,
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "signpost",
    name: "Finger post",
    about: "A finger post built from parts that lie ready on the ground. The cap is moved from point to point, each \
            brace is laid with its two ball centres on two points, and each board is brought with its back face against \
            a face of the post, screw hole on screw hole, and turned about it.",
    look_at: "The thin outlines on the ground show where each part was made and the arrows the way it went. Tilt the \
              boards, or hold all parts a little off their places; switch on the lying parts to see them.",
    variants: &["from point to point, two points on two points, align faces"],
    settings: &[
        Setting::count("boards", "Boards", 3, 2, 4),
        Setting::angle("tilt", "Tilt of the boards", 6.0, -10.0, 10.0),
        Setting::length("gap", "Parts held off their places", 0.0, 0.0, 40.0),
        Setting::length("spread", "Feet of the braces from the middle", 56.0, 44.0, 62.0),
    ],
    build,
};

const HALF: f64 = 20.0;
const HIGH: f64 = 210.0;
const THICK: f64 = 6.0;
const BALL: f64 = 5.0;
/// The height of the middle of a ball that rests on the rim of a hole of 5 mm.
const SEAT: f64 = 4.35;
const LOOKS: [Look; 4] = [Look::Red, Look::Blue, Look::Green, Look::Yellow];

/// The sides of the post, in the order in which the boards take them.
const SIDES: [Vec3; 4] = [Vec3::new(0.0, -1.0, 0.0), Vec3::X, Vec3::Y, Vec3::new(-1.0, 0.0, 0.0)];

/// A flat face of a body as its topology has it: where its holes are, its middle and its edges.
struct Flat {
    holes: Vec<Vec3>,
    centre: Vec3,
    edges: Vec<Segment>,
}

/// The flat face that looks this way.
fn flat(stage: &Stage, body: &Body, way: Vec3) -> Result<Flat> {
    let parts = topology(&stage.shapes, body)?;
    for face in &parts.faces {
        let Some(Surface::Plane { frame }) = stage.shapes.surfaces.get(face.surface as usize) else { continue };
        let out = if face.reversed { -frame.z } else { frame.z };
        // The outermost such face: not the bottom of a blind hole.
        if out.dot(way) < 0.999 || face.loops.iter().all(|l| l.edges.len() == 1 && face.area < 100.0) {
            continue;
        }
        let edges = face.loops.iter().flat_map(|l| &l.edges).map(|(e, _)| parts.edges[*e as usize].curve.clone());
        let edges: Vec<Segment> = edges.collect();
        let holes = edges.iter().filter_map(|e| match &e.curve {
            Curve::Circle { frame, .. } => Some(frame.origin),
            _ => None,
        });
        return Ok(Flat { holes: holes.collect(), centre: face.centre, edges });
    }
    Err(Error::broken("a face is missing"))
}

/// The hole nearest to a place.
fn near(holes: &[Vec3], goal: Vec3) -> Result<Vec3> {
    let best = holes.iter().min_by(|a, b| (**a - goal).length().total_cmp(&(**b - goal).length()));
    best.copied().ok_or_else(|| Error::broken("a hole is missing"))
}

/// The centres of the balls of a brace, the first the one with the smaller x.
fn balls(stage: &Stage, body: &Body) -> Result<[Vec3; 2]> {
    let parts = topology(&stage.shapes, body)?;
    let centre = |face: &Face| match &stage.shapes.surfaces[face.surface as usize] {
        Surface::Sphere { frame, .. } => Some(frame.origin),
        _ => None,
    };
    let mut centres: Vec<Vec3> = parts.faces.iter().filter_map(centre).collect();
    centres.sort_by(|a, b| a.x.total_cmp(&b.x));
    centres.dedup_by(|a, b| (*a - *b).length() < 1.0);
    let [a, b] = centres[..] else { return Err(Error::broken("a brace has two balls")) };
    Ok([a, b])
}

/// A board with an arrow point, lying flat on the ground, its screw hole 18 mm from the tail.
fn board(stage: &mut Stage, start: Vec3) -> Result<Body> {
    let c = |x: f64, y: f64| start + at(x, y);
    let outline = [c(0.0, -13.0), c(92.0, -13.0), c(112.0, 0.0), c(92.0, 13.0), c(0.0, 13.0), c(9.0, 0.0)];
    let outline = [polygon(&outline)?, round_hole(c(18.0, 0.0), 3.0)];
    raise(&mut stage.shapes, &level(-8.0), &outline, THICK)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (boards, tilt) = (values.count("boards")? as usize, values.angle("tilt")?);
    let (gap, spread) = (values.number("gap")?, values.number("spread")?);

    stage.step(
        "Post and foot plate",
        "A square post on a plate, with a screw hole in each face for a board and a brace.",
    );
    let plate = block(&mut stage.shapes, Vec3::new(-75.0, -75.0, -8.0), Vec3::new(75.0, 75.0, 0.0))?;
    let post = block(&mut stage.shapes, Vec3::new(-HALF, -HALF, 0.0), Vec3::new(HALF, HALF, HIGH))?;
    let (mut below, mut tools) = (Vec::new(), Vec::new());
    for (k, way) in SIDES.into_iter().enumerate() {
        let p = way * spread;
        below.push(rod(&mut stage.shapes, p - Vec3::Z * 4.0, p + Vec3::Z, 2.5)?);
        for height in [62.0, HIGH - 26.0 - 31.0 * k as f64] {
            let p = way * HALF + Vec3::Z * height;
            tools.push(rod(&mut stage.shapes, p - way * 8.0, p + way, 2.5)?);
        }
    }
    let plate = cut(&stage.shapes, &plate, &below.iter().collect::<Vec<_>>())?;
    let post = cut(&stage.shapes, &post, &tools.iter().collect::<Vec<_>>())?;
    stage.show("Foot plate", Look::Grey, plate.clone())?;
    stage.show("Post", Look::Wood, post.clone())?;

    let (mut ways, mut ground) = (Vec::new(), Vec::new());
    stage.step("Cap", "From point to point: the middle of its underside goes onto the middle of the top of the post.");
    let borders = &[rectangle(at(-153.0, -83.0), at(-107.0, -37.0))?];
    let cap = Extrude { place: level(-8.0), borders, start: 0.0, end: 18.0, taper: [0.0, -0.75], solid: true };
    let cap = extrude(&mut stage.shapes, &cap)?;
    stage.before("Cap as it was made", cap.clone())?;
    let under = flat(stage, &cap, -Vec3::Z)?;
    let top = flat(stage, &post, Vec3::Z)?.centre + Vec3::Z * gap;
    let matrix = from_point_to_point(under.centre, top);
    let placed = moved(&mut stage.shapes, &cap, &matrix)?;
    stage.show("Cap", Look::Black, placed)?;
    ways.push((under.centre, top));
    ground.extend(under.edges);

    stage.step("Braces", "Two points on two points: both ball centres of each brace go over a hole of plate and post.");
    let deck = flat(stage, &plate, Vec3::Z)?;
    let mut braces = Vec::new();
    for (k, way) in SIDES.into_iter().enumerate() {
        let foot = near(&deck.holes, way * spread)? + Vec3::Z * SEAT;
        let high = near(&flat(stage, &post, way)?.holes, way * HALF + Vec3::Z * 62.0)? + way * SEAT;
        let (foot, high) = (foot + way * gap, high + way * gap);
        let long = (high - foot).length();
        // Lying on the ground, as long as the way between its two places.
        let start = Vec3::new(-20.0 - long, -108.0 - 17.0 * k as f64, -3.0);
        let end = start + Vec3::X * long;
        let bar = rod(&mut stage.shapes, start, end, 2.6)?;
        let ends = [sphere(&mut stage.shapes, start, BALL)?, sphere(&mut stage.shapes, end, BALL)?];
        let brace = join(&stage.shapes, &[&bar, &ends[0], &ends[1]])?;
        let from = balls(stage, &brace)?;
        let matrix = two_points(from, [foot, high])?;
        braces.push(moved(&mut stage.shapes, &brace, &matrix)?);
        stage.before(format!("Brace {} as it was made", k + 1), brace)?;
        ground.push(line(from[0], from[1])?);
        if k == 0 {
            ways.push((from[0], foot));
            ways.push((from[1], high));
            stage.proof("Second ball beside its place", (matrix.point(from[1]) - high).length(), "mm", 0.0);
        }
    }
    stage.show("Braces", Look::Steel, together(&braces)?)?;

    stage.step("Boards", "Align faces: the back of each board against a face of the post, hole on hole, then turned.");
    for (k, way) in SIDES.into_iter().enumerate().take(boards) {
        let made = board(stage, Vec3::new(92.0, -62.0 - 34.0 * k as f64, 0.0))?;
        let back = flat(stage, &made, -Vec3::Z)?;
        let hole = *back.holes.first().ok_or_else(|| Error::broken("a board without a hole"))?;
        let goal = way * HALF + Vec3::Z * (HIGH - 26.0 - 31.0 * k as f64);
        let target = near(&flat(stage, &post, way)?.holes, goal)? + way * gap;
        let along = Vec3::Z.cross(way);
        let frames = [(hole, -Vec3::Z, Vec3::X), (target, way, along)].map(|(o, z, x)| Frame::new(o, z, x));
        let [Some(from), Some(to)] = frames else { return Err(Error::broken("faces without a frame")) };
        let matrix: Matrix = align(&from, &to, false, tilt);
        let placed = moved(&mut stage.shapes, &made, &matrix)?;
        let tip = matrix.vector(Vec3::X);
        stage.proof(format!("Board {} rises by", k + 1), tip.z.asin().to_degrees(), "deg", tilt.to_degrees());
        stage.show(format!("Board {}", k + 1), LOOKS[k], placed)?;
        stage.before(format!("Board {} as it was made", k + 1), made)?;
        let head = target + way * THICK;
        let head = rod(&mut stage.shapes, head, head + way * 2.4, 4.6)?;
        stage.show(format!("Screw head {}", k + 1), Look::Black, head)?;
        ways.push((hole, target));
        ground.extend(back.edges);
    }

    stage.step("Ways", "Dots on the points that were used, arrows from where a part was made to where it went.");
    let shown = wires(&mut stage.shapes, &ground, 1.0)?;
    stage.mark("Where the parts were made", shown)?;
    let (mut points, mut arrows) = (Vec::new(), Vec::new());
    for (from, to) in ways {
        points.extend([from, to]);
        arrows.push(arrow(&mut stage.shapes, from, to, 0.9)?);
    }
    let points = dots(&mut stage.shapes, &points, 5.0)?;
    stage.mark("Points", points)?;
    stage.mark("Ways", together(&arrows)?)
}
