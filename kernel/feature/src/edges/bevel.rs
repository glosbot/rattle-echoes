// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::corner::{Corners, End};
use super::cut::{Cut, too_large};
use super::halved::halve;
use super::path::Path;
use super::site::Site;
use super::step::run;
use super::{SAME, missing};
use crate::{Bevel, BevelSize};
use body::{Body, Mesh, Shapes, Topology};
use geom::{Frame, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::PI;

pub(crate) fn bevel(shapes: &mut Shapes, body: &Body, topology: &Topology, bevels: &[Bevel]) -> Result<Body> {
    let mut sites = Vec::new();
    let mut sizes = Vec::new();
    for (number, bevel) in bevels.iter().enumerate() {
        for edge in &bevel.edges {
            if sites.iter().any(|site: &Site| site.edge == *edge) {
                return Err(Error::argument(format!("edge {edge} is there twice")));
            }
            sites.push(Site::new(shapes, topology, *edge)?);
            sizes.push(number);
        }
    }
    if sites.is_empty() {
        return Err(Error::argument("a bevel needs an edge"));
    }
    let mut corners = Corners::new(shapes, topology, &sites)?;
    let first = first_sides(&corners, bevels, &sizes);
    let mut cuts = Vec::new();
    for (number, site) in sites.into_iter().enumerate() {
        let reach = reach(&site, bevels[sizes[number]].size, first[number])?;
        cuts.push(cut(shapes, topology, site, reach)?);
    }
    halve(shapes, topology, &cuts, &mut corners);
    let tips = corners.tips.iter().map(|ends| tip(shapes, topology, &cuts, *ends)).collect::<Result<_>>()?;
    run(shapes, body, topology, &cuts, &corners, tips, &[])
}

/// On which face the first distance of each edge lies. Chosen: the first of `Edge::faces`, and along edges that go on
/// into each other always the same side; not compared with Fusion.
fn first_sides(corners: &Corners, bevels: &[Bevel], sizes: &[usize]) -> Vec<usize> {
    let mut sides: Vec<Option<usize>> = vec![None; sizes.len()];
    for number in 0..sizes.len() {
        if sides[number].is_some() {
            continue;
        }
        let flipped = match bevels[sizes[number]].size {
            BevelSize::Equal(_) => false,
            BevelSize::Two { flipped, .. } | BevelSize::Angle { flipped, .. } => flipped,
        };
        sides[number] = Some(usize::from(flipped));
        let mut open = vec![number];
        while let Some(at) = open.pop() {
            for joint in &corners.joints {
                let [one, other] = joint.ends.map(|end| end.0);
                let next = if one == at { other } else { one };
                if (one == at || other == at) && sizes[next] == sizes[at] && sides[next].is_none() {
                    sides[next] = sides[at].map(|side| if joint.crossed { 1 - side } else { side });
                    open.push(next);
                }
            }
        }
    }
    sides.into_iter().map(|side| side.unwrap_or(0)).collect()
}

/// Where three bevels meet, a flat face joins the points in which they meet on the three faces. Chosen: this corner,
/// also for bevels of different sizes; not compared with Fusion.
fn tip(shapes: &mut Shapes, topology: &Topology, cuts: &[Cut], ends: [End; 3]) -> Result<(bool, Mesh)> {
    let site = |k: usize| &cuts[ends[k].0].site;
    if (0..3)
        .any(|k| !matches!(site(k).path, Path::Line(_)) || (0..2).any(|side| !site(k).flat(shapes, topology, side)))
    {
        return Err(missing("a corner of three bevels with a round face"));
    }
    let corner = site(0).path.point(site(0).ends[ends[0].1], site(0).at);
    let mut points = vec![corner];
    for (one, other) in [(0, 1), (1, 2), (2, 0)] {
        let shared = site(one).faces.iter().find(|face| site(other).faces.contains(face));
        let shared = *shared.ok_or_else(|| Error::broken("bevels of one corner have no common face"))?;
        let line = |k: usize| {
            let side = usize::from(site(k).faces[1] == shared);
            let into = site(k).into[side];
            let start = site(k).path.point(site(k).ends[0], cuts[ends[k].0].contact[side]);
            (start, site(k).path.along(0.0), site(k).path.frame().vector(Vec3::new(into.x, into.y, 0.0)))
        };
        let ((from, along, _), (on, _, square)) = (line(one), line(other));
        points.push(from + along * ((on - from).dot(square) / along.dot(square)));
    }
    let [_, a, b, c] = points[..] else { return Err(Error::broken("a corner has three points")) };
    let mut normal = (b - a).cross(c - a);
    if ((corner - a).dot(normal) > 0.0) != site(0).outer {
        normal = -normal;
    }
    let frame = Frame::new(a, normal, b - a).ok_or_else(|| Error::broken("the points of a corner are in one line"))?;
    let flat = shapes.number(Surface::Plane { frame });
    // Its other three sides lie inside of the bevels.
    let sides = [0, 1, 2].map(|k| cuts[ends[k].0].surface);
    let surfaces = vec![flat, sides[1], sides[2], sides[0]];
    Ok((site(0).outer, Mesh { points, triangles: vec![[1, 2, 3], [0, 2, 1], [0, 3, 2], [0, 1, 3]], surfaces }))
}

/// The distances on the first and the second face of the edge.
fn reach(site: &Site, size: BevelSize, first_side: usize) -> Result<[f64; 2]> {
    let (first, second) = match size {
        BevelSize::Equal(distance) => (distance, distance),
        BevelSize::Two { first, second, .. } => (first, second),
        BevelSize::Angle { first, angle, .. } => {
            // The triangle of the edge and both ends of the bevel.
            let between = site.into[0].dot(site.into[1]).clamp(-1.0, 1.0).acos();
            if !(angle > 0.0 && angle + between < PI - 1e-9) {
                return Err(Error::refused(format!(
                    "a bevel at {:.3} degrees never reaches the other face, which stands at {:.3} degrees",
                    angle.to_degrees(),
                    between.to_degrees()
                )));
            }
            (first, first * angle.sin() / (angle + between).sin())
        }
    };
    if !(first > SAME && second > SAME && first.is_finite() && second.is_finite()) {
        return Err(Error::refused(format!("a bevel of {first} by {second} mm has no size")));
    }
    Ok(if first_side == 0 { [first, second] } else { [second, first] })
}

/// The cross-section of a bevel.
fn cut(shapes: &mut Shapes, topology: &Topology, site: Site, reach: [f64; 2]) -> Result<Cut> {
    for side in 0..2 {
        if !site.straight(shapes, topology, side) {
            return Err(missing("the distance of a bevel on a face that bends away from the edge"));
        }
        if site.almost_flat(shapes, topology, side) {
            return Err(missing("a bevel beside a cone that is almost flat"));
        }
    }
    let mut contact = [0, 1].map(|side| site.at + site.into[side] * reach[side]);
    if matches!(site.path, Path::Circle(_)) {
        for q in &mut contact {
            if q.x.abs() < SAME {
                q.x = 0.0;
            }
        }
        if site.corners.is_none() && contact.iter().any(|q| q.x < 0.0) {
            return Err(too_large(&site, reach));
        }
        if contact[0].x <= 0.0 && contact[1].x <= 0.0 {
            return Err(too_large(&site, reach));
        }
    }
    let surface = shapes.number(surface(&site, contact)?);
    Ok(Cut { site, reach, contact, between: Vec::new(), ball: None, surface })
}

/// The plane, cylinder or cone of a bevel.
fn surface(site: &Site, contact: [Vec2; 2]) -> Result<Surface> {
    let none = || Error::broken("a bevel has no direction");
    let [p, q] = contact;
    let along = (q - p).unit().ok_or_else(none)?;
    match &site.path {
        Path::Line(frame) => {
            let mut normal = Vec2::new(along.y, -along.x);
            // Out of the body.
            if ((site.at - p).dot(normal) > 0.0) != site.outer {
                normal = normal * -1.0;
            }
            let normal = frame.vector(Vec3::new(normal.x, normal.y, 0.0));
            let origin = site.path.point(site.ends[0], p);
            Ok(Surface::Plane { frame: Frame::new(origin, normal, frame.z).ok_or_else(none)? })
        }
        Path::Circle(frame) => {
            let wide = if p.x > q.x { p } else { q };
            let frame = Frame { origin: frame.origin + frame.z * wide.y, ..*frame };
            Ok(if along.y.abs() < 1e-9 {
                Surface::Plane { frame }
            } else if along.x.abs() < 1e-9 {
                Surface::Cylinder { frame, radius: wide.x }
            } else {
                Surface::Cone { frame, radius: wide.x, half_angle: (along.x / along.y).atan() }
            })
        }
    }
}
