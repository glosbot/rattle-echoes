// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What holds for all triangles that are made of a body, looked at from outside: nothing here uses the code that made them.

use body::triangles::{Fineness, Pattern, Triangles, triangles};
use body::{Body, Shapes, Topology, topology};
use geom::Surface;
use num::Vec3;
use std::collections::BTreeMap;

/// Makes the triangles of a body and checks them.
pub fn made(shapes: &Shapes, body: &Body, fineness: &Fineness) -> (Topology, Triangles) {
    let found = topology(shapes, body).unwrap();
    let made = triangles(shapes, body, &found, fineness).unwrap_or_else(|error| panic!("{error:?}"));
    check(shapes, body, &found, fineness, &made);
    (found, made)
}

fn angle(a: Vec3, b: Vec3) -> f64 {
    a.cross(b).length().atan2(a.dot(b))
}

/// Every piece as triangles of corners.
pub fn halves(made: &Triangles) -> Vec<[u32; 3]> {
    let quads = made.quads.iter().flat_map(|[a, b, c, d]| [[*a, *b, *c], [*a, *c, *d]]);
    made.triangles.iter().copied().chain(quads).collect()
}

/// Closed without cracks, all corners on their surfaces with their normals, and within the limits.
pub fn check(shapes: &Shapes, body: &Body, topology: &Topology, fineness: &Fineness, made: &Triangles) {
    let place = |corner: u32| made.points[made.corners[corner as usize].point as usize];
    let surface = |face: u32| &shapes.surfaces[topology.faces[face as usize].surface as usize];
    // One search per face: to prepare it takes longer than to use it
    let finders: Vec<_> = (0..topology.faces.len() as u32)
        .map(|face| if let Surface::Spline(spline) = surface(face) { Some(spline.finder()) } else { None })
        .collect();
    let nearest = |face: u32, p: Vec3| match &finders[face as usize] {
        Some(finder) => finder.nearest(p),
        None => surface(face).nearest(p),
    };
    let slack = 1.0 + 1e-6;
    // Corners lie on their surfaces, where their parameters say, and look out of the body
    for corner in &made.corners {
        let point = made.points[corner.point as usize];
        let surface = surface(corner.face);
        let foot = nearest(corner.face, point);
        assert!(foot.distance.abs() < 5e-4, "a point {} mm beside face {}", foot.distance, corner.face);
        let mut at = corner.at;
        if let Surface::Spline(spline) = surface {
            for (at, (low, high)) in at.iter_mut().zip([spline.domain_u(), spline.domain_v()]) {
                if !(low..=high).contains(at) {
                    *at = low + (*at - low).rem_euclid(high - low);
                }
            }
        }
        let there = (surface.point(at[0], at[1]) - point).length();
        assert!(there < 2e-3, "the parameters {:?} are {there} mm beside their point, face {}", corner.at, corner.face);
        assert!((corner.normal.length() - 1.0).abs() < 1e-9, "a normal of face {}: {:?}", corner.face, corner.normal);
        if let Some(normal) = surface.normal(foot.u, foot.v) {
            let normal = if topology.faces[corner.face as usize].reversed { -normal } else { normal };
            let tip = match surface {
                Surface::Cone { .. } | Surface::Spline(_) => true,
                // A tube that crosses its axis has a tip there, and nowhere else
                Surface::Torus { frame, major, minor } if major < minor => {
                    let local = frame.local(point);
                    local.x.hypot(local.y) < 1e-6
                }
                _ => false,
            };
            assert!(tip || angle(normal, corner.normal) < 1e-3, "a wrong normal on face {}", corner.face);
        }
    }
    // Every side is walked once in each direction, or once at a free border
    let mut sides: BTreeMap<[u32; 2], [u32; 2]> = BTreeMap::new();
    let mut walk = |corners: &[u32]| {
        let points: Vec<u32> = corners.iter().map(|corner| made.corners[*corner as usize].point).collect();
        for k in 0..points.len() {
            let (from, to) = (points[k], points[(k + 1) % points.len()]);
            assert!(from != to, "a side without length");
            sides.entry([from.min(to), from.max(to)]).or_default()[usize::from(from < to)] += 1;
        }
    };
    made.triangles.iter().for_each(|t| walk(t));
    made.quads.iter().for_each(|q| walk(q));
    let mut free = 0;
    for (ends, ways) in &sides {
        assert!(ways[0] <= 1 && ways[1] <= 1, "the side {ends:?} is walked {ways:?} times");
        free += usize::from(ways[0] != ways[1]);
    }
    assert_eq!(made.lines.len(), topology.edges.len());
    let mut expected = 0;
    for (edge, line) in topology.edges.iter().zip(&made.lines) {
        assert!(line.len() > 1);
        for ends in line.windows(2) {
            assert!(sides.contains_key(&[ends[0].min(ends[1]), ends[0].max(ends[1])]), "no piece runs along an edge");
        }
        for point in line {
            let p = made.points[*point as usize];
            let off = (edge.curve.curve.point(edge.curve.nearest(p)) - p).length();
            assert!(off < 1e-3, "a point {off} mm beside its edge");
        }
        if edge.faces.len() == 1 {
            expected += line.len() - 1;
        }
    }
    assert_eq!(free, expected, "cracks");
    if body.solid {
        assert_eq!(free, 0);
        made.mesh(topology).unwrap().check().unwrap();
    }
    // The limits
    let [inner_distance, inner_angle] = fineness.inside.unwrap_or([fineness.distance, fineness.angle]);
    let mut far: f64 = 0.0;
    for corners in halves(made) {
        let [a, b, c] = corners.map(place);
        let seen = corners.map(|corner| made.corners[corner as usize]);
        assert!(seen.iter().all(|corner| corner.face == seen[0].face));
        let normal = (b - a).cross(c - a);
        assert!(normal.length() > 0.0, "a triangle without area on face {}", seen[0].face);
        let up = seen[0].normal + seen[1].normal + seen[2].normal;
        assert!(normal.dot(up) > 0.0, "a triangle of face {} looks the wrong way: {a:?} {b:?} {c:?}", seen[0].face);
        let surface = surface(seen[0].face);
        if matches!(surface, Surface::Plane { .. }) {
            continue;
        }
        for (s, t) in
            [(1.0 / 3.0, 1.0 / 3.0), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5), (0.25, 0.5), (0.5, 0.25), (0.25, 0.25)]
        {
            far = far.max(nearest(seen[0].face, a + (b - a) * s + (c - a) * t).distance.abs());
        }
    }
    assert!(far <= made.found.distance * 1.001 + 1e-6, "{far} mm, but it says {}", made.found.distance);
    if fineness.smallest == 0.0 && fineness.steps.is_none() {
        let most = fineness.distance.max(inner_distance);
        assert!(made.found.distance <= most * (1.0 + 1e-6), "{} mm, wanted {most}", made.found.distance);
        for (a, b, c) in halves(made).iter().map(|t| (t[0], t[1], t[2])) {
            for (a, b) in [(a, b), (b, c), (c, a)] {
                let [from, to] = [a, b].map(|i| made.corners[i as usize]);
                let [a, b] = [from.normal, to.normal];
                let most = fineness.angle.max(inner_angle);
                // The way across a four-sided piece is not one of its sides
                let slack = if made.quads.is_empty() { 1.02 } else { 1.5 };
                let turn = angle(a, b);
                let [turned, wanted] = [turn, most].map(f64::to_degrees);
                assert!(turn <= most * slack + 1e-9, "{turned}°, wanted {wanted}°, from {from:?} to {to:?}");
            }
        }
    }
    for ends in sides.keys() {
        let length = (made.points[ends[0] as usize] - made.points[ends[1] as usize]).length();
        assert!(length <= fineness.longest * slack, "a side of {length} mm");
        assert!(length <= made.found.longest * slack && length >= made.found.shortest / slack);
    }
    if !matches!(fineness.pattern, Pattern::Quads { .. }) {
        assert!(made.quads.is_empty());
    }
}
