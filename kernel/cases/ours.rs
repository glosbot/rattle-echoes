// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Measures a body of ours for `judged.rs`. It needs the crates `body`, `geom` and `num`; include it beside the other:
//! `#[path = "../../cases/judged.rs"] mod judged;` and `#[path = "../../cases/ours.rs"] mod ours;`.
#![allow(dead_code)]

use crate::judged::Ours;
use body::measure::{Tree, inertia};
use body::{Body, Edge, Mesh, Shapes, Topology, measure, topology};
use geom::{DISTANCE, Finder, Foot, Surface};
use num::{Result, Vec3};
use std::cell::Cell;
use std::collections::HashMap;

/// Two faces that meet with a smaller angle, in radians, pass smoothly into each other: 1 degree, as for the judges.
const SHARP: f64 = std::f64::consts::PI / 180.0;
/// So many points of our surface are written for `judge.py ours`.
const POINTS: usize = 300;
/// Bodies with more triangles are divided once and not twice for the moments of inertia.
const MANY: usize = 20_000;
/// Those with fewer are divided a third time: where facets end in the tip of a cone, each division halves the size of
/// the last ones but not their angle, so that the values run to their end more slowly there.
const FEW: usize = 2_000;

/// Everything about a solid or a sheet that the judges measure too.
pub fn body(shapes: &Shapes, body: &Body) -> Result<Ours> {
    if body.mesh.triangles.is_empty() {
        return Ok(Ours::default());
    }
    let (size, parts) = (measure(shapes, body)?, topology(shapes, body)?);
    let list = |v: Vec3| vec![v.x, v.y, v.z];
    let mut values = vec![
        ("area".to_string(), vec![size.area]),
        ("centre".to_string(), list(size.centre)),
        ("box".to_string(), [list(size.low), list(size.high)].concat()),
    ];
    let sharp = parts.edges.iter().filter(|edge| is_sharp(shapes, &parts, edge)).count();
    let mut counts = vec![("faces".to_string(), parts.faces.len()), ("edges".to_string(), sharp)];
    if body.solid {
        values.push(("volume".into(), vec![size.volume]));
        values.push(("inertia".into(), moments(shapes, body, &parts)?));
        let (bodies, cavities) = shells(&body.mesh);
        counts.extend([("bodies".into(), bodies), ("cavities".into(), cavities)]);
    }
    let faces = parts.faces.iter().map(|f| [f.area, f.centre.x, f.centre.y, f.centre.z]).collect();
    let points = spread(shapes, &body.mesh);
    Ok(Ours { values, counts, faces, beside: Some(beside(shapes, &body.mesh, &parts)?), points })
}

/// The normal out of the body on one of its faces.
fn outwards(surface: &Surface, reversed: bool, p: Vec3) -> Option<Vec3> {
    let foot = surface.nearest(p);
    surface.normal(foot.u, foot.v).map(|n| if reversed { -n } else { n })
}

fn angle(a: Vec3, b: Vec3) -> f64 {
    a.cross(b).length().atan2(a.dot(b))
}

/// In its middle or beside an end: where a curve folds on its way, an edge begins smooth and becomes sharp. A judge has
/// two edges there and counts the second one.
fn is_sharp(shapes: &Shapes, parts: &Topology, edge: &Edge) -> bool {
    [0.5, 0.0625, 0.9375].into_iter().any(|share| {
        let place = edge.curve.curve.point(edge.curve.start + (edge.curve.end - edge.curve.start) * share);
        let normal = |&face: &u32| {
            let face = &parts.faces[face as usize];
            outwards(&shapes.surfaces[face.surface as usize], face.reversed, place)
        };
        match edge.faces.iter().map(normal).collect::<Vec<_>>()[..] {
            [Some(a), Some(b)] => angle(a, b) >= SHARP,
            _ => true,
        }
    })
}

/// A walk along a spline surface that comes this close to a point has found its nearest place: the points here lie at most
/// `DISTANCE` beside it. Farther away it may have ended on another part of the surface, such as the next turn of a coil.
const NEAR: f64 = 1.5 * DISTANCE;

/// A surface that is asked for many places. The search tree of a spline surface is built once, and not for every place, and
/// where the last answer was near, a walk from there leads to the next one.
struct Under<'a> {
    surface: &'a Surface,
    finder: Option<Finder<'a>>,
    last: Cell<Option<(f64, f64)>>,
}

impl<'a> Under<'a> {
    fn new(surface: &'a Surface) -> Under<'a> {
        let finder = if let Surface::Spline(spline) = surface { Some(spline.finder()) } else { None };
        Under { surface, finder, last: Cell::new(None) }
    }

    fn nearest(&self, p: Vec3) -> Foot {
        let (Surface::Spline(spline), Some(finder)) = (self.surface, &self.finder) else {
            return self.surface.nearest(p);
        };
        let inside = |t: f64, (first, last): (f64, f64)| t > first && t < last;
        let walk = self.last.get().map(|(u, v)| spline.nearest_from(p, u, v)).filter(|foot| {
            // At a border the walk may have to go on from the other end
            foot.distance.abs() < NEAR && inside(foot.u, spline.domain_u()) && inside(foot.v, spline.domain_v())
        });
        let foot = walk.unwrap_or_else(|| finder.nearest(p));
        self.last.set(Some((foot.u, foot.v)));
        foot
    }

    fn normal(&self, foot: &Foot) -> Option<Vec3> {
        self.surface.normal(foot.u, foot.v)
    }
}

/// How many closed skins enclose material, and how many enclose a cavity.
fn shells(mesh: &Mesh) -> (usize, usize) {
    let mut group: Vec<usize> = (0..mesh.triangles.len()).collect();
    fn top(group: &mut [usize], mut i: usize) -> usize {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    }
    let mut sides = HashMap::new();
    for (number, triangle) in mesh.triangles.iter().enumerate() {
        for i in 0..3 {
            let (a, b) = (triangle[i], triangle[(i + 1) % 3]);
            if let Some(other) = sides.insert((a.min(b), a.max(b)), number) {
                let (one, two) = (top(&mut group, number), top(&mut group, other));
                group[one] = two;
            }
        }
    }
    let mut volumes = HashMap::new();
    for (number, triangle) in mesh.triangles.iter().enumerate() {
        let [a, b, c] = triangle.map(|i| mesh.points[i as usize] - mesh.points[0]);
        *volumes.entry(top(&mut group, number)).or_insert(0.0) += a.dot(b.cross(c));
    }
    let bodies = volumes.values().filter(|&&v| v > 0.0).count();
    (bodies, volumes.len() - bodies)
}

/// The moments of inertia of the exact body. The facets alone would be off by a part of 0.0001 and more, so they are
/// divided and laid onto the exact surfaces up to three times, and the values go on to where they run.
pub fn moments(shapes: &Shapes, body: &Body, parts: &Topology) -> Result<Vec<f64>> {
    let of = |mesh: &Mesh| -> Result<Vec<f64>> {
        let i = inertia(&Body { mesh: mesh.clone(), solid: true })?;
        Ok(vec![i.xx, i.yy, i.zz, i.xy, i.yz, i.zx])
    };
    let zero = of(&body.mesh)?;
    if parts.faces.iter().all(|f| matches!(shapes.surfaces[f.surface as usize], Surface::Plane { .. })) {
        return Ok(zero);
    }
    let better = |a: &[f64], b: &[f64], n: f64| -> Vec<f64> {
        let one = |(a, b): (&f64, &f64)| (n * b - a) / (n - 1.0);
        a.iter().zip(b).map(one).collect()
    };
    let joints = joints(parts);
    let under: Vec<Under> = shapes.surfaces.iter().map(Under::new).collect();
    let seated = seated(&under, &joints, &body.mesh);
    let zero = of(&seated)?;
    let finer = quartered(&under, &joints, &seated);
    let one = of(&finer)?;
    let rough = better(&zero, &one, 4.0);
    if body.mesh.triangles.len() > MANY {
        return Ok(rough);
    }
    let finer = quartered(&under, &joints, &finer);
    let two = of(&finer)?;
    let fine = better(&one, &two, 4.0);
    if body.mesh.triangles.len() > FEW {
        return Ok(better(&rough, &fine, 16.0));
    }
    Ok(better(&fine, &better(&two, &of(&quartered(&under, &joints, &finer))?, 4.0), 16.0))
}

/// The edges between two surfaces, the smaller number first.
type Joints<'a> = HashMap<[u32; 2], Vec<&'a Edge>>;

fn joints(parts: &Topology) -> Joints<'_> {
    let mut found = Joints::new();
    for edge in &parts.edges {
        if let [a, b] = edge.faces[..] {
            let [a, b] = [a, b].map(|face| parts.faces[face as usize].surface);
            found.entry([a.min(b), a.max(b)]).or_default().push(edge);
        }
    }
    found
}

/// The place on an edge between two surfaces that is nearest to a point. Where they touch each other without a corner,
/// the surfaces alone do not say where one of them ends.
fn joint(joints: &Joints, [a, b]: [u32; 2], p: Vec3) -> Option<Vec3> {
    let near = joints.get(&[a.min(b), a.max(b)])?.iter().map(|edge| {
        let curve = &edge.curve.curve;
        curve.point(curve.nearest(p))
    });
    near.min_by(|x, y| (*x - p).length().total_cmp(&(*y - p).length()))
}

/// The same triangles with their corners on the exact surfaces. A cut leaves corners on the straight sides of facets; they
/// would stay beside the surface however often the triangles are divided, and the values would not run evenly.
fn seated(under: &[Under], joints: &Joints, mesh: &Mesh) -> Mesh {
    let mut beside: Vec<Vec<u32>> = vec![Vec::new(); mesh.points.len()];
    for (triangle, &surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        for &corner in triangle {
            if !beside[corner as usize].contains(&surface) {
                beside[corner as usize].push(surface);
            }
        }
    }
    let seat = |(p, around): (&Vec3, &Vec<u32>)| {
        let all: Vec<_> = around.iter().map(|s| &under[*s as usize]).collect();
        match all[..] {
            [] => *p,
            [a] => onto(a, a, *p),
            [a, b] => joint(joints, [around[0], around[1]], *p).unwrap_or_else(|| onto(a, b, *p)),
            _ => {
                // From one surface to the next, until none moves it any more
                let mut q = *p;
                for _ in 0..200 {
                    let from = q;
                    for surface in &all {
                        let foot = surface.nearest(q);
                        if let Some(n) = surface.normal(&foot) {
                            q = q - n * foot.distance;
                        }
                    }
                    if (q - from).length() < 1e-12 {
                        break;
                    }
                }
                q
            }
        }
    };
    let points = mesh.points.iter().zip(&beside).map(seat).collect();
    Mesh { points, triangles: mesh.triangles.clone(), surfaces: mesh.surfaces.clone() }
}

/// Every triangle in four, with the new points on the exact surfaces, and on both where two of them meet.
pub fn divided(shapes: &Shapes, mesh: &Mesh) -> Mesh {
    let under: Vec<Under> = shapes.surfaces.iter().map(Under::new).collect();
    quartered(&under, &Joints::new(), mesh)
}

/// The same with the edges of the body, which say where two surfaces end that touch without a corner.
fn quartered(under: &[Under], joints: &Joints, mesh: &Mesh) -> Mesh {
    let mut sides: HashMap<(u32, u32), [u32; 2]> = HashMap::new();
    let side = |t: &[u32; 3], i: usize| (t[i].min(t[(i + 1) % 3]), t[i].max(t[(i + 1) % 3]));
    for (triangle, &surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        for i in 0..3 {
            sides.entry(side(triangle, i)).and_modify(|s| s[1] = surface).or_insert([surface; 2]);
        }
    }
    let (mut points, mut triangles, mut surfaces) = (mesh.points.clone(), Vec::new(), Vec::new());
    let mut middles: HashMap<(u32, u32), u32> = HashMap::new();
    for (triangle, &surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        let [x, y, z] = [0, 1, 2].map(|i| {
            let key = side(triangle, i);
            *middles.entry(key).or_insert_with(|| {
                let middle = (points[key.0 as usize] + points[key.1 as usize]) * 0.5;
                let [a, b] = sides[&key].map(|s| &under[s as usize]);
                points.push(joint(joints, sides[&key], middle).unwrap_or_else(|| onto(a, b, middle)));
                points.len() as u32 - 1
            })
        });
        let [a, b, c] = *triangle;
        triangles.extend([[a, x, z], [x, b, y], [z, y, c], [x, y, z]]);
        surfaces.extend([surface; 4]);
    }
    Mesh { points, triangles, surfaces }
}

/// The place on two surfaces that is near a point. Where they touch without crossing, the place on the first.
fn onto(a: &Under, b: &Under, mut p: Vec3) -> Vec3 {
    for _ in 0..8 {
        let (one, two) = (a.nearest(p), b.nearest(p));
        // A point on both stays. Where they are nearly tangent and end there, the step below would carry it away.
        if one.distance.abs().max(two.distance.abs()) < 1e-9 {
            return p;
        }
        let (Some(n), Some(m)) = (a.normal(&one), b.normal(&two)) else { return p };
        let along = n.dot(m);
        let cross = 1.0 - along * along;
        let (x, y) = match cross > 1e-4 {
            true => ((one.distance - two.distance * along) / cross, (two.distance - one.distance * along) / cross),
            false => (one.distance, 0.0),
        };
        p = p - n * x - m * y;
        if x.abs() + y.abs() < 1e-12 {
            break;
        }
    }
    p
}

/// For a point and a normal: how far the point lies from our exact surface, and the angle between the normals. Beside
/// an edge the face counts whose normal fits best.
fn beside(shapes: &Shapes, mesh: &Mesh, parts: &Topology) -> Result<crate::judged::Beside> {
    let mut faces = Vec::new();
    for face in &parts.faces {
        let mut numbers = HashMap::new();
        let mut own = Mesh { points: Vec::new(), triangles: Vec::new(), surfaces: Vec::new() };
        for &t in &face.triangles {
            own.triangles.push(mesh.triangles[t as usize].map(|i| {
                *numbers.entry(i).or_insert_with(|| {
                    own.points.push(mesh.points[i as usize]);
                    own.points.len() as u32 - 1
                })
            }));
            own.surfaces.push(face.surface);
        }
        faces.push((Tree::new(&own)?, shapes.surfaces[face.surface as usize].clone(), face.reversed));
    }
    Ok(Box::new(move |p: [f64; 3], n: [f64; 3]| {
        let (p, n) = (Vec3::new(p[0], p[1], p[2]), Vec3::new(n[0], n[1], n[2]));
        let mut best = (f64::INFINITY, f64::INFINITY);
        for (tree, surface, reversed) in &faces {
            let Some(near) = tree.nearest_within(p, best.0.max(2.0 * DISTANCE)) else { continue };
            // The facets are up to 0.002 mm beside the surface; farther off, the point is not on this face at all.
            let far = if near.distance > 2.0 * DISTANCE { near.distance } else { surface.nearest(p).distance.abs() };
            let turn = outwards(surface, *reversed, p).map_or(0.0, |own| angle(own, n));
            let fits = far <= DISTANCE;
            if (fits && (best.0 > DISTANCE || turn < best.1)) || (!fits && far < best.0) {
                best = (far, turn);
            }
        }
        best
    }))
}

/// Points on our exact surface: the middles of triangles, spread over their list.
fn spread(shapes: &Shapes, mesh: &Mesh) -> Vec<[f64; 3]> {
    let step = mesh.triangles.len().div_ceil(POINTS);
    let middle = |t: usize| {
        let [a, b, c] = mesh.triangles[t].map(|i| mesh.points[i as usize]);
        let surface = &shapes.surfaces[mesh.surfaces[t] as usize];
        let foot = surface.nearest((a + b + c) / 3.0);
        surface.point(foot.u, foot.v)
    };
    (0..mesh.triangles.len()).step_by(step).map(middle).map(|p| [p.x, p.y, p.z]).collect()
}
