// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings that follow the faces beside them: the same ball rolls along the faces where they are now.

use super::lean::{Lean, smooth};
use super::net::Net;
use super::place::{Hold, settle};
use crate::checks::missing;
use geom::{Curve, Frame, Surface};
use num::{Error, Result, Vec3, solve};

/// A middle line this much farther from a face than the radius belongs to no rounding beside it, in millimetres.
const TOUCHES: f64 = 1e-6;

/// Directions that differ by less than this are the same one.
const PARALLEL: f64 = 1e-9;

/// The way of the middle of the ball that a rounding of one radius is made of.
fn middle_line(surface: &Surface) -> Option<Curve> {
    match surface {
        Surface::Cylinder { frame, .. } => Some(Curve::Line { origin: frame.origin, direction: frame.z }),
        Surface::Torus { frame, major, .. } => Some(Curve::Circle { frame: *frame, radius: *major }),
        _ => None,
    }
}

fn radius(surface: &Surface) -> Option<f64> {
    match surface {
        Surface::Cylinder { radius, .. } | Surface::Torus { minor: radius, .. } | Surface::Sphere { radius, .. } => {
            Some(*radius)
        }
        _ => None,
    }
}

/// How far the middle line of a rounding lies from a face that it touches all along; none where it does not.
fn rides(rounding: &Surface, near: Vec3, face: &Surface) -> Option<f64> {
    let (line, radius) = (middle_line(rounding)?, radius(rounding)?);
    let at = line.nearest(near);
    let step = if let Surface::Torus { .. } = rounding { 0.1 } else { radius };
    let far = [at, at + step].map(|t| face.nearest(line.point(t)).distance);
    far.iter().all(|far| (far.abs() - radius).abs() < TOUCHES).then_some(far[0])
}

/// Finds the roundings beside the faces that lean, and those that go on from them. `seams` says of every edge whether two
/// faces pass smoothly into each other there.
pub(super) fn followers(net: &Net, base: &[Surface], seams: &[bool], leans: &mut [Option<Lean>]) -> Result<()> {
    loop {
        let mut again = false;
        for (number, edge) in net.edges.iter().enumerate().filter(|(number, _)| seams[*number]) {
            for [moved, still] in [edge.faces, [edge.faces[1], edge.faces[0]]] {
                let (Some(lean), None) = (&leans[moved], &leans[still]) else { continue };
                if let Lean::Between { beside, .. } = lean
                    && beside.contains(&still)
                {
                    continue;
                }
                let middle = net.edges[number].curve.start_point();
                leans[still] = Some(follower(net, base, seams, leans, [moved, still], middle)?);
                again = true;
            }
        }
        if !again {
            return Ok(());
        }
    }
}

fn follower(
    net: &Net,
    base: &[Surface],
    seams: &[bool],
    leans: &[Option<Lean>],
    [moved, face]: [usize; 2],
    near: Vec3,
) -> Result<Lean> {
    let mut beside: Vec<(usize, Vec3)> = Vec::new();
    for side in net.faces[face].loops.iter().flatten().filter(|side| seams[side.edge]) {
        let other = net.across(side.edge, face);
        if other != face && !beside.iter().any(|(known, _)| *known == other) {
            beside.push((other, net.edges[side.edge].curve.start_point()));
        }
    }
    if let Surface::Sphere { frame, radius } = &base[face] {
        if beside.iter().all(|(other, _)| middle_line(&base[*other]).is_some()) && beside.len() > 1 {
            let beside = beside.into_iter().map(|(other, _)| other).collect();
            return Ok(Lean::Ball { beside, radius: *radius, middle: frame.origin, frame: *frame });
        }
        return Err(missing("a slant beside a ball that is not the corner of three roundings"));
    }
    let mut touched = Vec::new();
    for (other, place) in beside {
        if let Some(away) = rides(&base[face], place, &base[other]) {
            touched.push((other, away));
        }
    }
    let [(one, a), (two, b)] = touched[..] else {
        return Err(missing("a slant beside a face that passes smoothly into it and is neither a wall nor a rounding"));
    };
    let ends_here = matches!(leans[moved], Some(Lean::Between { .. } | Lean::Ball { .. }));
    if moved != one && moved != two && !ends_here {
        return Err(missing("a slant beside the end of a rounding"));
    }
    if moved != one && moved != two && leans[one].is_none() && leans[two].is_none() {
        return Err(missing("a slant beside a rounding that goes on along faces that stay"));
    }
    let line = middle_line(&base[face]).ok_or_else(|| Error::broken("a rounding without a middle line"))?;
    let middle = line.point(line.nearest(near));
    Ok(Lean::Between { beside: [one, two], away: [a, b], old: base[face].clone(), middle })
}

/// A rounding between two faces where they are now.
pub(super) fn between(faces: [&Surface; 2], away: [f64; 2], old: &Surface, middle: Vec3) -> Result<Surface> {
    let radius = radius(old).ok_or_else(|| Error::broken("a rounding without a radius"))?;
    if let [Surface::Plane { frame: one }, Surface::Plane { frame: two }] = faces {
        let Surface::Cylinder { frame, .. } = old else { return Err(Error::broken("a bent rounding of flat faces")) };
        let along = one.z.cross(two.z);
        let Some(along) = along.unit().filter(|_| along.length() > PARALLEL) else {
            return Err(Error::refused("a rounding between faces that have become parallel"));
        };
        let along = if along.dot(frame.z) < 0.0 { -along } else { along };
        let row = |v: Vec3| [v.x, v.y, v.z];
        let at = [(one.origin - middle).dot(one.z) + away[0], (two.origin - middle).dot(two.z) + away[1], 0.0];
        let Some([x, y, z]) = solve([row(one.z), row(two.z), row(along)], at) else {
            return Err(Error::broken("a rounding without a middle line"));
        };
        let origin = middle + Vec3::new(x, y, z);
        let frame = Frame::new(origin, along, frame.x).ok_or_else(|| Error::broken("a rounding without a frame"))?;
        return Ok(Surface::Cylinder { frame, radius });
    }
    let Surface::Torus { frame, .. } = old else {
        return Err(missing("a rounding that follows a slanted face and does not run straight or around the pull"));
    };
    let [Some(one), Some(two)] = faces.map(|face| outline(face, frame)) else {
        return Err(missing("a rounding that follows a slanted face and does not run around the pull"));
    };
    let Some([out, height]) = solve([[one[0], one[1]], [two[0], two[1]]], [one[2] + away[0], two[2] + away[1]]) else {
        return Err(Error::refused("a rounding between faces that have become parallel"));
    };
    if out <= 0.0 {
        return Err(missing("a rounding that has no room any more between slanted faces"));
    }
    let frame = Frame { origin: frame.origin + frame.z * height, ..*frame };
    Ok(Surface::Torus { frame, major: out, minor: radius })
}

/// A surface around an axis as the line [a, b, c]: a · distance from the axis + b · height = c, with the normal (a, b).
fn outline(surface: &Surface, axis: &Frame) -> Option<[f64; 3]> {
    let (frame, radius, half) = match surface {
        Surface::Plane { frame } => {
            let level = frame.z.cross(axis.z).length() <= PARALLEL;
            let up = frame.z.dot(axis.z).signum();
            return level.then(|| [0.0, up, up * (frame.origin - axis.origin).dot(axis.z)]);
        }
        Surface::Cylinder { frame, radius } => (frame, radius, 0.0),
        Surface::Cone { frame, radius, half_angle } => (frame, radius, *half_angle),
        _ => return None,
    };
    let from = frame.origin - axis.origin;
    let height = from.dot(axis.z);
    if frame.z.cross(axis.z).length() > PARALLEL || (from - axis.z * height).length() > 1e-7 {
        return None;
    }
    let (sin, cos) = half.sin_cos();
    let up = frame.z.dot(axis.z).signum();
    Some([cos, -up * sin, cos * radius - up * sin * height])
}

/// The ball at the end of several roundings: around the place where their middle lines meet.
pub(super) fn ball(beside: &[&Surface], radius: f64, middle: Vec3, frame: &Frame) -> Result<Surface> {
    let lines: Vec<Curve> = beside.iter().filter_map(|surface| middle_line(surface)).collect();
    let holds: Vec<Hold> = lines.iter().map(Hold::Along).collect();
    let origin = settle(&holds, middle);
    let origin =
        origin.ok_or_else(|| missing("a corner of roundings that no longer fit a ball between slanted faces"))?;
    Ok(Surface::Sphere { frame: Frame { origin, ..*frame }, radius })
}

/// The line on which two faces touch, one of which is a rounding: along its side where it lies on the other one, or
/// across its end where the next rounding begins. `old` is where that line was.
pub(super) fn contact(faces: [&Surface; 2], old: &Curve) -> Result<Curve> {
    let near = old.point(0.0);
    for [rounding, other] in [faces, [faces[1], faces[0]]] {
        if rides(rounding, near, other).is_none() {
            continue;
        }
        let Some(line) = middle_line(rounding) else { continue };
        let foot = |p: Vec3| {
            let foot = other.nearest(p);
            other.point(foot.u, foot.v)
        };
        let place = foot(line.point(line.nearest(near)));
        return Ok(match line {
            Curve::Line { direction, .. } => Curve::Line { origin: place, direction },
            _ => {
                let Surface::Torus { frame, .. } = rounding else { return Err(Error::broken("a ring that is none")) };
                let local = frame.local(place);
                let origin = frame.origin + frame.z * local.z;
                Curve::Circle { frame: Frame { origin, ..*frame }, radius: local.x.hypot(local.y) }
            }
        });
    }
    // The ends of two roundings of one radius: the circle around the place that their middle lines share
    let [Some(size), Some(_)] = faces.map(radius) else {
        return Err(missing("a smooth edge beside a slanted face that is no side and no end of a rounding"));
    };
    let Curve::Circle { frame, .. } = old else {
        return Err(missing("a rounding that does not end in a circle beside a slanted face"));
    };
    let shared = match faces.map(|face| (face, middle_line(face))) {
        [(Surface::Sphere { frame: ball, .. }, _), (_, Some(line))]
        | [(_, Some(line)), (Surface::Sphere { frame: ball, .. }, _)] => {
            Some((ball.origin, line.tangent(line.nearest(ball.origin))))
        }
        [(_, Some(line @ Curve::Line { .. })), (_, Some(Curve::Circle { frame: ring, .. }))]
        | [(_, Some(Curve::Circle { frame: ring, .. })), (_, Some(line @ Curve::Line { .. }))] => {
            let at = line.nearest(ring.origin);
            Some((line.point(at), line.tangent(at)))
        }
        [(_, Some(Curve::Circle { frame: one, radius: a })), (_, Some(ring @ Curve::Circle { .. }))] => {
            let Curve::Circle { frame: two, .. } = &ring else { return Err(Error::broken("a ring that is none")) };
            let way = (two.origin - one.origin).unit();
            // Towards the other centre, or away from it
            way.map(|way| {
                let places = [way, -way].map(|way| one.origin + way * a);
                let far = |p: Vec3| (p - frame.origin).length();
                let place = if far(places[0]) < far(places[1]) { places[0] } else { places[1] };
                (place, one.z.cross(way).unit())
            })
        }
        _ => None,
    };
    let Some((origin, Some(along))) = shared else {
        return Err(missing("the end of a rounding beside a slanted face"));
    };
    let along = if along.dot(frame.z) < 0.0 { -along } else { along };
    let frame = Frame::new(origin, along, frame.x).ok_or_else(|| Error::broken("a rounding without an end"))?;
    let circle = Curve::Circle { frame, radius: size };
    let on = |surface: &Surface| (0..3).all(|i| surface.nearest(circle.point(f64::from(i))).distance.abs() < 1e-6);
    if !faces.iter().all(|face| on(face)) {
        return Err(missing("roundings that no longer pass smoothly into each other between slanted faces"));
    }
    Ok(circle)
}

/// Whether two faces have the same direction outwards all along an edge.
pub(super) fn is_seam(net: &Net, base: &[Surface], edge: usize) -> bool {
    let Net { faces, edges, .. } = net;
    let (curve, beside) = (&edges[edge].curve, edges[edge].faces);
    [0.02, 0.31, 0.5, 0.77, 0.98].iter().all(|part| {
        let p = curve.curve.point(curve.start + (curve.end - curve.start) * part);
        let normals = beside.map(|face| {
            let foot = base[face].nearest(p);
            let normal = base[face].normal(foot.u, foot.v)?;
            Some(if faces[face].flipped { -normal } else { normal })
        });
        matches!(normals, [Some(a), Some(b)] if smooth(a, b))
    })
}
