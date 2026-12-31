// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Edges that something interrupts: a hole goes through the edge, or a pin stands on it. The pieces on both sides of the
//! gap get one rounding, as if the edge went on.

use super::super::SAME;
use super::super::path::Path;
use super::super::site::Site;
use body::{Shapes, Topology};
use geom::Surface;
use std::collections::BTreeSet;
use std::f64::consts::TAU;

/// The same sites, but those that go on behind a gap with a round wall are one, if both have the same size. A flat wall
/// ends each piece by itself, and so does a wall whose own edge there is in the same step: that corner is one of
/// several roundings.
pub(in super::super) fn bridged<T: Copy + PartialEq>(
    shapes: &Shapes,
    topology: &Topology,
    sites: Vec<Site>,
    sizes: Vec<T>,
) -> (Vec<Site>, Vec<T>) {
    let ends = sites.iter().filter_map(|site| site.corners.filter(|[from, to]| from != to));
    let mut once = BTreeSet::new();
    let met: BTreeSet<u32> = ends.flatten().filter(|corner| !once.insert(*corner)).collect();
    let mut done: Vec<(Site, T)> = Vec::new();
    for (mut site, own) in sites.into_iter().zip(sizes) {
        while let Some((number, joined)) = done.iter().enumerate().find_map(|(number, (other, size))| {
            let same = *size == own;
            Some((number, same.then(|| together(shapes, topology, &site, other, &met)).flatten()?))
        }) {
            done.remove(number);
            site = joined;
        }
        done.push((site, own));
    }
    for (site, _) in &mut done {
        if let (Path::Circle(_), Some([from, to])) = (site.path, site.corners)
            && [from, to].iter().all(|corner| !met.contains(corner) && round_wall(shapes, topology, site, *corner))
            && gap(topology, site, site)
        {
            (site.corners, site.ends) = (None, [site.ends[0], site.ends[0] + TAU]);
        }
    }
    done.into_iter().unzip()
}

/// Two pieces of one edge with a gap between them as one site. In the corners `met` other edges of the step end, too.
fn together(shapes: &Shapes, topology: &Topology, site: &Site, other: &Site, met: &BTreeSet<u32>) -> Option<Site> {
    let of = |site: &Site| site.faces.map(|face| topology.faces[face as usize].surface);
    let (corners, others) = (site.corners?, other.corners?);
    let ([a, b], own) = (of(other), of(site));
    let turned = own == [b, a];
    if site.outer != other.outer || own != [a, b] && !turned || site.edge == other.edge {
        return None;
    }
    let [low, high] = others.map(|corner| site.path.place(topology.corners[corner as usize]));
    if [low, high].iter().any(|(_, q)| (*q - site.at).length() > SAME) {
        return None;
    }
    let joined = |end: usize, near: usize, far: f64| {
        let sides = [(site, corners[end]), (other, others[near])];
        let walls =
            sides.iter().all(|(site, corner)| !met.contains(corner) && round_wall(shapes, topology, site, *corner));
        let mut joined = site.clone();
        for side in 0..2 {
            let more = other.all(if turned { 1 - side } else { side }).filter(|face| *face != site.faces[side]);
            joined.others[side].extend(more);
        }
        joined.ends[end] = far;
        joined.corners.as_mut()?[end] = others[1 - near];
        (walls && corners[end] != others[near]).then_some(joined)
    };
    match site.path {
        Path::Line(_) => {
            // The ends of the other one, seen along this one
            let (near, far) = if low.0 < high.0 { (0, 1) } else { (1, 0) };
            let at = [low.0, high.0];
            if at[near] > site.ends[1] {
                joined(1, near, at[far])
            } else if at[far] < site.ends[0] {
                joined(0, far, at[near])
            } else {
                None
            }
        }
        Path::Circle(_) => {
            let along = site.path.along(low.0).dot(other.path.along(other.ends[0])) > 0.0;
            let (near, far) = if along { (0, 1) } else { (1, 0) };
            let at = [low.0, high.0];
            let after = |angle: f64, from: f64| from + (angle - from).rem_euclid(TAU);
            let begins = after(at[near], site.ends[1]);
            let end = after(at[far], begins);
            (gap(topology, site, other) && end < site.ends[0] + TAU + SAME).then(|| joined(1, near, end)).flatten()
        }
    }
}

/// Does the first site end at its upper end in the same face as the second one at an end, so that both look at each
/// other?
fn gap(topology: &Topology, site: &Site, other: &Site) -> bool {
    let (Some(corners), Some(others)) = (site.corners, other.corners) else { return false };
    let first = wall(topology, site, corners[1]);
    first.is_some() && others.iter().any(|corner| *corner != corners[1] && wall(topology, other, *corner) == first)
}

/// The face in which a site ends in a corner of three faces.
fn wall(topology: &Topology, site: &Site, corner: u32) -> Option<u32> {
    let at = |edge: &&body::Edge| edge.corners.is_some_and(|pair| pair.contains(&corner));
    let faces: BTreeSet<u32> = topology.edges.iter().filter(at).flat_map(|edge| &edge.faces).copied().collect();
    let others: Vec<u32> =
        faces.into_iter().filter(|face| (0..2).all(|side| site.all(side).all(|own| own != *face))).collect();
    if let [face] = others[..] { Some(face) } else { None }
}

fn round_wall(shapes: &Shapes, topology: &Topology, site: &Site, corner: u32) -> bool {
    wall(topology, site, corner).is_some_and(|face| {
        let surface = topology.faces[face as usize].surface;
        !matches!(shapes.surfaces[surface as usize], Surface::Plane { .. })
    })
}
