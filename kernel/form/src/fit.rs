// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cages that are pulled to a shape that is given by triangles or points.
//!
//! The places of the surface depend linearly on the points of the cage. They are pulled to the nearest places of the
//! target, and the target to the nearest places of the surface; the least squares of this are solved with conjugate
//! gradients, then the nearest places are looked for again (the method of iterated closest points, P. Besl and N. McKay,
//! 1992, with the distance from the tangent plane of Y. Chen and G. Medioni, 1991).

use crate::cage::{Cage, near_enough};
use body::Mesh;
use body::measure::Tree;
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;

/// Faces of the surface at which it is pulled, at most, if that needs more than one step.
const PULLED: usize = 6000;
/// Faces at which it is measured, at most.
const MEASURED: usize = 100_000;
/// The largest cage: corners of faces.
const CORNERS: usize = 60_000;
/// Points of the target that pull, at most. All of them are measured.
const TARGETS: usize = 8000;
/// Steps of the conjugate gradients in one round.
const STEPS: usize = 100;
/// The share of the whole distance beside the share along the normal.
const ALONG: f64 = 0.1;
/// A round that gets less better than this, as a part, is the last one.
const SETTLED: f64 = 1e-4;

/// How a cage is fitted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FitOptions {
    /// The most rounds of looking for the nearest places and solving.
    pub rounds: u32,
    /// How much the points of the cage are held together while they move: 0 lets each go on its own. It damps each round
    /// and does not pull the end result towards a flatter shape.
    pub smooth: f64,
}

impl Default for FitOptions {
    /// 40 rounds, 0.05.
    fn default() -> FitOptions {
        FitOptions { rounds: 40, smooth: 0.05 }
    }
}

/// A fitted cage and how far it is from its target.
#[derive(Clone, Debug)]
pub struct Fitted {
    /// The cage with the same faces, creases and corners as before and new places of its points.
    pub cage: Cage,
    /// The mean distance in millimetres: from places of the surface to the target, and from the points of the target (and
    /// the middles of its triangles) to the surface. For a cloud only from the cloud to the surface.
    pub mean: f64,
    /// The largest of these distances, in millimetres.
    pub most: f64,
    /// How many rounds were run.
    pub rounds: u32,
    /// The last round gained less than one part in 10000. `false`: the rounds ran out while it was still getting better.
    pub settled: bool,
}

/// How the places of the surface after `steps` of refinement depend on the points of a cage.
struct Surface {
    /// For each place the cage points and their shares.
    rows: Vec<Vec<(u32, f64)>>,
    triangles: Vec<[u32; 3]>,
}

impl Surface {
    fn new(cage: &Cage, steps: u32) -> Result<Surface> {
        let count = cage.points.len();
        let mut at: Vec<Vec<u32>> = vec![Vec::new(); count];
        for (number, face) in cage.faces.iter().enumerate() {
            face.iter().for_each(|p| at[*p as usize].push(number as u32));
        }
        // The places on a face depend on the points of the faces that meet it, and only on them
        let reach: Vec<BTreeSet<u32>> = cage
            .faces
            .iter()
            .map(|face| {
                let near = face.iter().flat_map(|p| &at[*p as usize]);
                near.flat_map(|f| cage.faces[*f as usize].iter().copied()).collect()
            })
            .collect();
        // Points that no face reaches together get the same colour and are tried at once
        let mut reached_by: Vec<Vec<u32>> = vec![Vec::new(); count];
        for (number, set) in reach.iter().enumerate() {
            set.iter().for_each(|p| reached_by[*p as usize].push(number as u32));
        }
        let mut colour = vec![usize::MAX; count];
        let mut colours = 0;
        for p in 0..count {
            let taken: BTreeSet<usize> =
                reached_by[p].iter().flat_map(|f| &reach[*f as usize]).map(|q| colour[*q as usize]).collect();
            colour[p] = (0..).find(|c| !taken.contains(c)).unwrap_or(0);
            colours = colours.max(colour[p] + 1);
        }
        let fine = cage.refined(steps)?;
        // The face of the cage on which each place lies
        let mut home = vec![0u32; fine.points.len()];
        let mut triangles = Vec::with_capacity(2 * fine.faces.len());
        let mut next = fine.faces.iter();
        for (number, face) in cage.faces.iter().enumerate() {
            for f in next.by_ref().take(face.len() << (2 * (steps - 1))) {
                f.iter().for_each(|p| home[*p as usize] = number as u32);
                triangles.extend([[f[0], f[1], f[2]], [f[0], f[2], f[3]]]);
            }
        }
        let mut rows: Vec<Vec<(u32, f64)>> = vec![Vec::new(); fine.points.len()];
        let mut probe = cage.clone();
        for first in (0..colours).step_by(3) {
            for (p, place) in probe.points.iter_mut().enumerate() {
                let is = |c: usize| f64::from(u8::from(colour[p] == first + c));
                *place = Vec3::new(is(0), is(1), is(2));
            }
            let shares = probe.refined(steps)?.on_surface()?;
            for (s, share) in shares.iter().enumerate() {
                for &q in &reach[home[s] as usize] {
                    let c = colour[q as usize];
                    if c >= first && c < first + 3 {
                        let w = [share.x, share.y, share.z][c - first];
                        if w.abs() > 1e-15 {
                            rows[s].push((q, w));
                        }
                    }
                }
            }
        }
        Ok(Surface { rows, triangles })
    }

    fn places(&self, points: &[Vec3]) -> Vec<Vec3> {
        self.rows.iter().map(|row| apply(row, points)).collect()
    }

    fn mesh(&self, places: Vec<Vec3>) -> Mesh {
        let surfaces = vec![0; self.triangles.len()];
        Mesh { points: places, triangles: self.triangles.clone(), surfaces }
    }
}

fn apply(row: &[(u32, f64)], points: &[Vec3]) -> Vec3 {
    row.iter().fold(Vec3::ZERO, |sum, (p, w)| sum + points[*p as usize] * *w)
}

/// One place of the surface that is to come to one place of the target.
struct Pull {
    row: Vec<(u32, f64)>,
    off: Vec3,
    normal: Vec3,
    weight: f64,
}

/// What is aimed at: a tree over its triangles, if it has any, and the points that pull.
struct Target {
    tree: Option<Tree>,
    triangles: Vec<[Vec3; 3]>,
    /// The points that are measured: corners and middles of triangles, or the cloud.
    points: Vec<Vec3>,
}

fn normal_of([a, b, c]: [Vec3; 3]) -> Vec3 {
    (b - a).cross(c - a).unit().unwrap_or(Vec3::ZERO)
}

fn mesh_target(mesh: &Mesh) -> Result<Target> {
    if mesh.triangles.is_empty() {
        return Err(Error::refused("a target without triangles"));
    }
    if mesh.triangles.iter().flatten().any(|i| *i as usize >= mesh.points.len()) {
        return Err(Error::refused("a triangle of the target names a point that is not there"));
    }
    if mesh.points.iter().any(|p| !p.is_finite()) {
        return Err(Error::refused("a point of the target is not finite"));
    }
    if mesh.points.iter().any(|p| !near_enough(*p)) {
        return Err(Error::refused("a point of the target lies too far from the origin: more than 1e9 mm"));
    }
    if mesh.surfaces.len() != mesh.triangles.len() {
        return Err(Error::refused("the target has not one surface number for each triangle"));
    }
    let tree = Tree::new(mesh)?;
    let triangles: Vec<[Vec3; 3]> = mesh.triangles.iter().map(|t| t.map(|i| mesh.points[i as usize])).collect();
    let used: BTreeSet<u32> = mesh.triangles.iter().flatten().copied().collect();
    let mut points: Vec<Vec3> = used.iter().map(|i| mesh.points[*i as usize]).collect();
    points.extend(triangles.iter().map(|[a, b, c]| (*a + *b + *c) / 3.0));
    Ok(Target { tree: Some(tree), triangles, points })
}

/// The shares of the corners of a triangle in one of its points.
fn shares(p: Vec3, [a, b, c]: [Vec3; 3]) -> [f64; 3] {
    let (u, v, w) = (b - a, c - a, p - a);
    let n = u.cross(v);
    let size = n.dot(n);
    if size <= 0.0 {
        return [1.0 / 3.0; 3];
    }
    let s = (w.cross(v).dot(n) / size).clamp(0.0, 1.0);
    let t = (u.cross(w).dot(n) / size).clamp(0.0, 1.0 - s);
    [1.0 - s - t, s, t]
}

/// The pulls at the present places, and the mean square of their lengths.
fn pulls(surface: &Surface, places: &[Vec3], target: &Target) -> Result<(Vec<Pull>, f64)> {
    let mut all = Vec::new();
    if let Some(tree) = &target.tree {
        for (s, place) in places.iter().enumerate() {
            let near = tree.nearest(*place);
            let normal = normal_of(target.triangles[near.triangle as usize]);
            all.push(Pull { row: surface.rows[s].clone(), off: near.point - *place, normal, weight: 1.0 });
        }
    }
    let own = surface.mesh(places.to_vec());
    let tree = Tree::new(&own)?;
    let every = target.points.len().div_ceil(TARGETS);
    let pulling = target.points.len().div_ceil(every);
    // Both directions count the same
    let weight = if target.tree.is_some() { places.len() as f64 / pulling as f64 } else { 1.0 };
    for point in target.points.iter().step_by(every) {
        let near = tree.nearest(*point);
        let t = surface.triangles[near.triangle as usize];
        let corners = t.map(|i| places[i as usize]);
        let share = shares(near.point, corners);
        let mut row: Vec<(u32, f64)> = Vec::new();
        for (i, part) in t.iter().zip(share) {
            row.extend(surface.rows[*i as usize].iter().map(|(p, w)| (*p, w * part)));
        }
        row.sort_unstable_by_key(|(p, _)| *p);
        row.dedup_by(|next, kept| {
            let same = next.0 == kept.0;
            if same {
                kept.1 += next.1;
            }
            same
        });
        all.push(Pull { row, off: *point - near.point, normal: normal_of(corners), weight });
    }
    let total: f64 = all.iter().map(|p| p.weight).sum();
    let square: f64 = all.iter().map(|p| p.weight * p.off.dot(p.off)).sum();
    Ok((all, square / total))
}

/// How much the cage points are held to their neighbours: the points beside each, only those of the rim for one there.
fn neighbours(cage: &Cage) -> Vec<Vec<u32>> {
    let edges = cage.edge_faces();
    let mut all = vec![Vec::new(); cage.points.len()];
    let mut rim = vec![Vec::new(); cage.points.len()];
    for (&[a, b], faces) in &edges {
        all[a as usize].push(b);
        all[b as usize].push(a);
        if faces.len() == 1 {
            rim[a as usize].push(b);
            rim[b as usize].push(a);
        }
    }
    all.into_iter().zip(rim).map(|(all, rim)| if rim.is_empty() { all } else { rim }).collect()
}

/// The step of the cage points that brings the pulls nearest to their places.
fn solve(pulls: &[Pull], beside: &[Vec<u32>], smooth: f64, damping: f64) -> Vec<Vec3> {
    let count = beside.len();
    let metric = |p: &Pull, v: Vec3| (p.normal * p.normal.dot(v) + v * ALONG) * p.weight;
    let total: f64 = pulls.iter().map(|p| p.weight).sum();
    let level = total / count as f64;
    let times = |v: &[Vec3]| {
        let mut out: Vec<Vec3> = v.iter().map(|d| *d * (damping * level)).collect();
        for pull in pulls {
            let f = metric(pull, apply(&pull.row, v));
            pull.row.iter().for_each(|(p, w)| out[*p as usize] = out[*p as usize] + f * *w);
        }
        for (i, near) in beside.iter().enumerate() {
            let mean = near.iter().fold(Vec3::ZERO, |sum, j| sum + v[*j as usize]) / near.len() as f64;
            let bend = (v[i] - mean) * (smooth * level);
            out[i] = out[i] + bend;
            near.iter().for_each(|j| out[*j as usize] = out[*j as usize] - bend / near.len() as f64);
        }
        out
    };
    let dot = |a: &[Vec3], b: &[Vec3]| a.iter().zip(b).map(|(a, b)| a.dot(*b)).sum::<f64>();
    let mut right = vec![Vec3::ZERO; count];
    for pull in pulls {
        let f = metric(pull, pull.off);
        pull.row.iter().for_each(|(p, w)| right[*p as usize] = right[*p as usize] + f * *w);
    }
    let mut step = vec![Vec3::ZERO; count];
    let mut rest = right.clone();
    let mut way = right;
    let mut size = dot(&rest, &rest);
    let least = size * 1e-20;
    for _ in 0..STEPS {
        if !(size > least) {
            break;
        }
        let image = times(&way);
        let curve = dot(&way, &image);
        if !(curve > 0.0) {
            break;
        }
        let far = size / curve;
        for i in 0..count {
            step[i] = step[i] + way[i] * far;
            rest[i] = rest[i] - image[i] * far;
        }
        let next = dot(&rest, &rest);
        for i in 0..count {
            way[i] = rest[i] + way[i] * (next / size);
        }
        size = next;
    }
    step
}

fn steps_for(corners: usize, most: usize) -> u32 {
    let mut steps = 1;
    while steps < 4 && corners << (2 * steps) <= most {
        steps += 1;
    }
    steps
}

fn measured(cage: &Cage, target: &Target) -> Result<(f64, f64)> {
    let corners: usize = cage.faces.iter().map(Vec::len).sum();
    let fine = cage.refined(steps_for(corners, MEASURED))?;
    let places = fine.on_surface()?;
    let mut distances = Vec::new();
    if let Some(tree) = &target.tree {
        distances.extend(places.iter().map(|p| tree.nearest(*p).distance));
    }
    let mut triangles = Vec::with_capacity(2 * fine.faces.len());
    for f in &fine.faces {
        triangles.extend([[f[0], f[1], f[2]], [f[0], f[2], f[3]]]);
    }
    let surfaces = vec![0; triangles.len()];
    let own = Tree::new(&Mesh { points: places, triangles, surfaces })?;
    distances.extend(target.points.iter().map(|p| own.nearest(*p).distance));
    let most = distances.iter().copied().fold(0.0, f64::max);
    Ok((distances.iter().sum::<f64>() / distances.len() as f64, most))
}

fn run(cage: &Cage, target: &Target, options: &FitOptions) -> Result<Fitted> {
    cage.check()?;
    if options.rounds == 0 || !(options.smooth >= 0.0 && options.smooth.is_finite()) {
        return Err(Error::refused("a fit needs at least one round and a smoothness that is not below 0"));
    }
    let corners: usize = cage.faces.iter().map(Vec::len).sum();
    if corners > CORNERS {
        return Err(Error::limit("a fit of a cage with more than 60000 corners of faces"));
    }
    let surface = Surface::new(cage, steps_for(corners, PULLED))?;
    let beside = neighbours(cage);
    let mut best = cage.clone();
    let (mut pull, mut error) = pulls(&surface, &surface.places(&best.points), target)?;
    let mut damping = 1e-6;
    let (mut rounds, mut settled, mut gained) = (0, false, false);
    while rounds < options.rounds && !settled {
        rounds += 1;
        let step = solve(&pull, &beside, options.smooth, damping);
        let mut next = best.clone();
        next.points.iter_mut().zip(&step).for_each(|(p, d)| *p = *p + *d);
        if next.points.iter().any(|p| !p.is_finite()) {
            return Err(Error::refused("the fit runs away: this start cage is too far from the target"));
        }
        let (next_pull, next_error) = pulls(&surface, &surface.places(&next.points), target)?;
        if next_error <= error {
            settled = error - next_error <= SETTLED * error;
            gained = true;
            (best, pull, error) = (next, next_pull, next_error);
            damping = (damping * 0.3).max(1e-6);
        } else {
            settled = next_error <= error * (1.0 + SETTLED);
            damping = damping.max(1e-3) * 10.0;
            if damping > 1e4 {
                break;
            }
        }
    }
    if !gained && !settled {
        return Err(Error::refused("the fit does not get better from this start cage"));
    }
    let (mean, most) = measured(&best, target)?;
    Ok(Fitted { cage: best, mean, most, rounds, settled })
}

/// A cage whose smooth surface lies near a mesh, for example a scanned one. Start with a cage that is roughly there and
/// has points enough for the shape; its faces, creases and corners stay, only the points move.
///
/// Places of the surface go to the nearest places of the mesh and the corners and middles of its triangles to the nearest
/// places of the surface, so no part of either is left aside: a cage beyond an open border of the mesh shrinks to it.
/// The places are those of triangles between points of the surface, so the result can be off by about as much as these
/// lie beside the surface: with fine enough faces below a hundredth of a face.
///
/// Refused: a target without triangles, with a point that is not there or not finite, or with more than two triangles at
/// an edge; and a fit that does not get better from the start.
pub fn fit(cage: &Cage, target: &Mesh, options: &FitOptions) -> Result<Fitted> {
    run(cage, &mesh_target(target)?, options)
}

/// A cage whose smooth surface lies near a cloud of points: each of them pulls the nearest place of the surface. Parts of
/// the surface that no point is near to follow their neighbours, so the cloud should cover all of the shape.
///
/// Refused: no points, a point that is not finite, a fit that does not get better from the start.
pub fn fit_points(cage: &Cage, points: &[Vec3], options: &FitOptions) -> Result<Fitted> {
    if points.is_empty() {
        return Err(Error::refused("a cloud without points"));
    }
    if points.iter().any(|p| !p.is_finite()) {
        return Err(Error::refused("a point of the cloud is not finite"));
    }
    if points.iter().any(|p| !near_enough(*p)) {
        return Err(Error::refused("a point of the cloud lies too far from the origin: more than 1e9 mm"));
    }
    run(cage, &Target { tree: None, triangles: Vec::new(), points: points.to_vec() }, options)
}

/// A cage whose surface has, at every point of the cage, the nearest place of the mesh to where it had it before. Between
/// these places the surface is its own; it is exact at them (see `Cage::through`).
///
/// Refused as `fit`, and where no cage goes through these places.
pub fn pulled_onto(cage: &Cage, target: &Mesh) -> Result<Cage> {
    let target = mesh_target(target)?;
    let mut moved = cage.clone();
    moved.points = cage.on_surface()?;
    if let Some(tree) = &target.tree {
        moved.points.iter_mut().for_each(|p| *p = tree.nearest(*p).point);
    }
    let result = moved.through()?;
    result.check()?;
    Ok(result)
}
