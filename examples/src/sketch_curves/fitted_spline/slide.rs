// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A playground slide: the chute leaves the platform straight and runs into the run-out arc without a jump of the bend.

use super::{along, wire};
use crate::draw::{block, border, level, line, raise, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::{Curve, CurveEnd, Segment, Spline},
};
use std::f64::consts::FRAC_PI_2;
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "slide",
    name: "Playground slide",
    about: "The side profile of the chute is a spline from the platform to the arc. It leaves the platform straight and is told to \
            arrive at the run-out arc with the very bend of that arc, so a child feels no jerk where they meet.",
    look_at: "In front of the slide stands the curvature comb of the profile: the teeth grow and shrink, and at the arc \
              they go on without a step. Above it is the comb of the curve that was only given the direction there: its \
              teeth jump. Change the radius of the run-out.",
    variants: &["with a given curvature at an end"],
    settings: &[
        Setting::length("radius", "Radius of the run-out arc", 900.0, 500.0, 1600.0),
        Setting::angle("fall", "Fall of the chute where the arc begins", 25.0, 15.0, 30.0),
        Setting::length("height", "Height of the platform", 1200.0, 1000.0, 1500.0),
    ],
    build,
};

/// The lowest point of the profile, the straight lip behind it and the thickness of the floor, measured upright.
const LOW: (f64, f64) = (2200.0, 300.0);
const LIP: f64 = 250.0;
const FLOOR: f64 = 9.0;
/// Half the width of the chute inside and the thickness of its side walls.
const HALF: f64 = 210.0;
const WALL: f64 = 14.0;
/// How long a tooth of the comb is for a bend of 1 per millimetre, and where the comb stands.
const COMB: f64 = 150_000.0;
const FRONT: f64 = -600.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (radius, fall) = (values.number("radius")?, values.angle("fall")?);
    let height = values.number("height")?;
    let (sin, cos) = fall.sin_cos();
    let joint = Vec3::new(LOW.0 - radius * sin, LOW.1 + radius * (1.0 - cos), 0.0);
    let points = [Vec3::new(0.0, height, 0.0), joint];
    stage.step("Run-out", format!("An arc of radius {radius:.0} mm ends the slide level, with a short lip behind it."));
    let frame = Frame { origin: Vec3::new(LOW.0, LOW.1 + radius, 0.0), ..Frame::WORLD };
    let arc = Segment { curve: Curve::Circle { frame, radius }, start: -FRAC_PI_2 - fall, end: -FRAC_PI_2 };
    let lip = line(Vec3::new(LOW.0, LOW.1, 0.0), Vec3::new(LOW.0 + LIP, LOW.1, 0.0))?;

    stage.step(
        "Chute profile",
        "A spline that starts level and straight and ends with the direction and bend of the arc.",
    );
    let level_start = CurveEnd { direction: Some(Vec3::X), bend: Some(Vec3::ZERO) };
    // The arc says itself how a curve has to begin that goes on beyond it; turned round, that is how ours arrives.
    let arrive = arc.beyond(false)?.reversed();
    let spline = Spline::fitted_with(&points, [level_start, arrive])?;
    let profile = [whole(spline.clone()), arc.clone(), lip.clone()];
    let ways = [Some(Vec3::X), arrive.direction];
    let plain = Spline::fitted(&points, false, ways).map_err(Error::refused)?;

    stage.step("Chute", "The floor lies between the profile and itself a little higher; the side walls reach higher.");
    let side = |from: f64, to: f64| -> Result<_> {
        let low: Vec<Segment> = profile.iter().map(|s| placed(s, Frame::WORLD, |p| p + Vec3::Y * from)).collect();
        let high: Vec<Segment> = profile.iter().map(|s| placed(s, Frame::WORLD, |p| p + Vec3::Y * to)).collect();
        let (first, last) = (0, low.len() - 1);
        let mut pieces = low.clone();
        pieces.push(line(low[last].end_point(), high[last].end_point())?);
        pieces.extend(high.iter().rev().map(Segment::reversed));
        pieces.push(line(high[first].start_point(), low[first].start_point())?);
        Ok(border(pieces))
    };
    let upright = |y: f64| Frame { origin: Vec3::Y * y, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let floor = raise(&mut stage.shapes, &upright(HALF), &[side(0.0, FLOOR)?], 2.0 * HALF)?;
    stage.show("Floor of the chute", Look::Yellow, floor)?;
    let [one, other] =
        [-HALF, HALF + WALL].map(|y| raise(&mut stage.shapes, &upright(y), &[side(-25.0, 140.0)?], WALL));
    let walls = together(&[one?, other?])?;
    stage.show("Side walls", Look::Red, walls)?;

    stage.step("Platform and ladder", "A deck on four posts with rails, a ladder behind, and legs under the run-out.");
    let (reach, under) = (HALF + WALL, height - 25.0);
    let deck = block(&mut stage.shapes, Vec3::new(-520.0, -reach, under), Vec3::new(0.0, reach, height + FLOOR))?;
    stage.show("Deck", Look::Wood, deck)?;
    let mut posts = Vec::new();
    let mut rails = Vec::new();
    for y in [-HALF - 40.0, HALF + 40.0] {
        for x in [-490.0, -30.0] {
            posts.push(rod(&mut stage.shapes, Vec3::new(x, y, 0.0), Vec3::new(x, y, height + 750.0), 26.0)?);
        }
        for z in [height + 450.0, height + 720.0] {
            rails.push(rod(&mut stage.shapes, Vec3::new(-462.0, y, z), Vec3::new(-58.0, y, z), 16.0)?);
        }
    }
    stage.show("Posts", Look::Blue, together(&posts)?)?;
    stage.show("Rails", Look::Green, together(&rails)?)?;
    let (foot, top) = (Vec3::new(-1020.0, 0.0, 20.0), Vec3::new(-545.0, 0.0, height - 10.0));
    let mut sides = Vec::new();
    for y in [-190.0, 190.0] {
        sides.push(rod(&mut stage.shapes, foot + Vec3::Y * y, top + Vec3::Y * y, 22.0)?);
    }
    stage.show("Ladder", Look::Blue, together(&sides)?)?;
    let steps = (height / 200.0) as u32;
    let mut rungs = Vec::new();
    for i in 1..steps {
        let at = foot + (top - foot) * (f64::from(i) / f64::from(steps));
        rungs.push(rod(&mut stage.shapes, at - Vec3::Y * 165.0, at + Vec3::Y * 165.0, 17.0)?);
    }
    stage.show("Rungs", Look::Green, together(&rungs)?)?;
    let mut legs = Vec::new();
    for y in [-150.0, 150.0] {
        for (x, z) in [(joint.x, joint.y), (LOW.0 + LIP - 60.0, LOW.1)] {
            legs.push(rod(&mut stage.shapes, Vec3::new(x, y, 0.0), Vec3::new(x, y, z - 10.0), 24.0)?);
        }
    }
    stage.show("Legs", Look::Blue, together(&legs)?)?;
    let outline = rounded_rectangle(Vec3::new(-1150.0, -330.0, 0.0), Vec3::new(2600.0, 330.0, 0.0), 200.0)?;
    let ground = raise(&mut stage.shapes, &level(-15.0), &[outline], 14.0)?;
    stage.show("Ground", Look::Grey, ground)?;

    stage.step(
        "Curvature combs",
        "Each tooth is as long as the bend at its place. In front with the given bend, above it without.",
    );
    comb(stage, "Comb with the given bend", &spline, &arc, 0.0)?;
    comb(stage, "Comb without it", &plain, &arc, 650.0)?;

    let bend = bend_of(&spline, spline.domain().1);
    let without = bend_of(&plain, plain.domain().1);
    let towards = Vec3::new(sin, cos, 0.0);
    stage.proof("Radius of the bend where the spline ends", 1.0 / bend.length(), "mm", radius);
    stage.proof("The bend points to the middle of the arc (cosine)", bend.dot(towards) / bend.length(), "", 1.0);
    stage.proof("Bend of the spline at the platform, per metre", spline.derivatives(0.0)[2].y * 1000.0, "", 0.0);
    stage.note("Radius there without a given bend", 1.0 / without.length().max(1e-12), "mm");
    let length: f64 = profile.iter().map(Segment::length).sum();
    let added = along(&profile[0], &|_, way| way.length()) + radius * fall + LIP;
    stage.proof("Length of the profile", length, "mm", added);
    Ok(())
}

/// The bend (C' x C'') x C' / |C'|^4 of a spline.
fn bend_of(spline: &Spline, t: f64) -> Vec3 {
    let [_, one, two] = spline.derivatives(t);
    one.cross(two).cross(one) * (1.0 / one.dot(one).powi(2))
}

fn whole(spline: Spline) -> Segment {
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

/// A piece of the profile at another place: every point of it goes where `place` says; an arc lies in `frame` there.
fn placed(piece: &Segment, frame: Frame, place: impl Fn(Vec3) -> Vec3) -> Segment {
    let curve = match &piece.curve {
        Curve::Spline(spline) => {
            let mut spline = (**spline).clone();
            spline.points.iter_mut().for_each(|p| *p = place(*p));
            Curve::Spline(Arc::new(spline))
        }
        Curve::Circle { frame: own, radius } => {
            Curve::Circle { frame: Frame { origin: place(own.origin), ..frame }, radius: *radius }
        }
        Curve::Line { origin, direction } => Curve::Line { origin: place(*origin), direction: *direction },
        other => other.clone(),
    };
    Segment { curve, ..piece.clone() }
}

/// The profile as a wire in front of the slide, with a tooth at many places that is as long as the bend there.
fn comb(stage: &mut Stage, name: &str, spline: &Spline, arc: &Segment, lift: f64) -> Result<()> {
    let stand = |p: Vec3| Vec3::new(p.x, FRONT, p.y + lift);
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let (mut wires, mut teeth) = (Vec::new(), Vec::new());
    for (piece, count) in [(whole(spline.clone()), 30), (arc.clone(), 8)] {
        wires.push(wire(&mut stage.shapes, &placed(&piece, upright, stand), 14.0)?);
        let mut tips: Vec<Vec3> = Vec::new();
        for i in 0..=count {
            let t = piece.start + (piece.end - piece.start) * f64::from(i) / f64::from(count);
            let at = piece.curve.point(t);
            let bend = match &piece.curve {
                Curve::Spline(own) => bend_of(own, t),
                Curve::Circle { frame, radius } => (frame.origin - at) * (1.0 / (radius * radius)),
                _ => return Err(Error::broken("a comb of another curve")),
            };
            let tip = stand(at) - Vec3::new(bend.x, 0.0, bend.y) * COMB;
            if bend.length() * COMB > 12.0 {
                teeth.push(rod(&mut stage.shapes, stand(at), tip, 4.0)?);
            }
            tips.push(tip);
        }
        for pair in tips.windows(2) {
            teeth.push(rod(&mut stage.shapes, pair[0], pair[1], 5.0)?);
        }
    }
    stage.mark(format!("{name}, curve"), together(&wires)?)?;
    stage.show(format!("{name}, teeth"), if lift == 0.0 { Look::Green } else { Look::Red }, together(&teeth)?)
}
