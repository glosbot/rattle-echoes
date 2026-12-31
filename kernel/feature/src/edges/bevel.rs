// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::clipped::clean;
use super::corner::{Corners, End, Stop};
use super::cut::{Cut, too_large};
use super::ends::meets;
use super::halved::halve;
use super::many;
use super::path::Path;
use super::site::Site;
use super::step::run;
use super::tips::tip;
use super::touching::settled;
use super::welded::welded;
use super::{SAME, missing, seam};
use crate::{Bevel, BevelCorner, BevelSize};
use body::{Body, Shapes, Topology};
use geom::{Frame, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::PI;

pub(crate) fn bevel(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    bevels: &[Bevel],
    corner: BevelCorner,
) -> Result<Body> {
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
    let mut corners = Corners::of_bevels(shapes, topology, &sites)?;
    if let Some((body, topology)) = settled(shapes, body, topology, &sites, &corners) {
        return bevel(shapes, &body, &topology, bevels, corner);
    }
    let first = first_sides(&corners, bevels, &sizes);
    let mut cuts = Vec::new();
    for (number, site) in sites.into_iter().enumerate() {
        let size = bevels[sizes[number]].size;
        cuts.push(if (0..2).all(|side| site.straight(shapes, topology, side)) {
            let reach = reach(&site, size, first[number])?;
            cut(shapes, topology, site, reach)?
        } else {
            beside_bent(shapes, topology, site, size, first[number])?
        });
    }
    halve(shapes, topology, &cuts, &mut corners);
    steps(shapes, &cuts, &mut corners)?;
    let tips = corners.tips.iter().filter_map(|ends| tip(shapes, topology, &cuts, *ends, corner).transpose());
    let mut tips = tips.collect::<Result<Vec<_>>>()?;
    for ends in &corners.many {
        tips.extend(many::tip(shapes, topology, &cuts, ends, corner)?);
    }
    let cornered = !tips.is_empty();
    let mut result = run(shapes, body, topology, &cuts, &corners, tips, &[])?.0;
    if cornered {
        result = welded(shapes, result)?;
    }
    if corners.stops.iter().flatten().any(|stop| matches!(stop, Stop::Wall(_))) {
        clean(shapes, &result)?;
    }
    Ok(result)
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

/// Where edges go on into each other and their bevels have different sizes, both end square to the edge, and what the
/// larger one takes away more leaves a flat step. So does an edge that goes on without a bevel. Chosen; roundings of
/// different radii end like that as well.
fn steps(shapes: &mut Shapes, cuts: &[Cut], corners: &mut Corners) -> Result<()> {
    let mut apart = Vec::new();
    for (number, joint) in corners.joints.iter().enumerate() {
        let place = |k: usize, side: usize| {
            let (cut, end) = (&cuts[joint.ends[k].0], joint.ends[k].1);
            let (path, q, near) = (&cut.site.path, cut.contact[side], cut.site.ends[end]);
            let at = if let Stop::Mitre(plane) = &joint.stop { meets(path, q, plane, near) } else { None };
            path.point(at.unwrap_or(near), q)
        };
        let same = |side: usize| {
            let other = if joint.crossed { 1 - side } else { side };
            (place(0, side) - place(1, other)).length() < SAME
        };
        if joint.stop == Stop::Square && !(same(0) && same(1)) {
            apart.push(number);
        }
    }
    let mut places: Vec<Vec<End>> = corners.steps.iter().map(|end| vec![*end]).collect();
    places.extend(apart.into_iter().rev().map(|number| corners.joints.remove(number).ends.to_vec()));
    for ends in places {
        let (first, end) = ends[0];
        let site = &cuts[first].site;
        let frame = Frame::around(site.path.point(site.ends[end], site.at), site.away(end));
        let step = shapes.number(Surface::Plane { frame: frame.ok_or_else(|| Error::broken("an edge stands still"))? });
        for (number, end) in ends {
            corners.stops[number][end] = Stop::Flat(step);
        }
    }
    Ok(())
}

/// The same for a straight edge with a face beside it that bends away from it and looks the same all along it.
fn beside_bent(shapes: &mut Shapes, topology: &Topology, site: Site, size: BevelSize, first: usize) -> Result<Cut> {
    if (0..2).any(|side| !site.straight(shapes, topology, side) && !site.wall(shapes, topology, side)) {
        return Err(missing("a bevel beside a face that bends and is no wall along a straight edge"));
    }
    let middle = (site.ends[0] + site.ends[1]) / 2.0;
    let edge = (site.path.point(middle, site.at), site.path.along(middle));
    let places = seam::beside(shapes, topology, site.faces, site.outer, edge, (size, first))?;
    let contact = places.map(|p| site.path.place(p).1);
    let reach = contact.map(|q| (q - site.at).length());
    let surface = shapes.number(surface(&site, contact)?);
    Ok(Cut { site, reach, contact, between: Vec::new(), ball: None, smooth: None, surface })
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
    Ok(Cut { site, reach, contact, between: Vec::new(), ball: None, smooth: None, surface })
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
