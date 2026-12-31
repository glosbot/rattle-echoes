// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The edges of bodies as lines in the picture: where two surfaces meet, and where a surface body ends.

use crate::camera::{NEAREST, View};
use crate::net::{Net, sides};
use crate::raster::{Shelves, reach};
use crate::scene::Scene;
use body::{Mesh, Shapes};
use num::Vec3;

/// Half of the width of a line, in dots. CAD programs draw edges about this thin.
pub(crate) const HALF: f64 = 0.6875;

/// A piece of an edge as it lies in the picture: both ends as `View::place` gives them.
pub(crate) struct Line(pub [[f64; 3]; 2]);

/// All edges of the bodies of a scene.
pub(crate) fn lines(scene: &Scene, view: &View, width: usize, height: usize) -> Shelves<Line> {
    let mut lines = Shelves::new(width, height);
    for thing in &scene.items {
        let points: Vec<Vec3> = thing.body.mesh.points.iter().map(|&point| thing.place.point(point)).collect();
        for ends in edges(scene.shapes, &thing.body.mesh) {
            let [from, to] = ends.map(|end| points[end as usize]);
            if let Some(ends) = in_front(from, to, view) {
                let ends = ends.map(|end| view.place(end));
                let around = [0, 1].map(|axis| {
                    let [low, high] = reach(&ends, axis);
                    [low - HALF, high + HALF]
                });
                lines.add(Line(ends), around);
            }
        }
    }
    lines
}

/// The sides of triangles at which another surface begins, or nothing at all. Those inside of a net are left out.
fn edges(shapes: &Shapes, mesh: &Mesh) -> Vec<[u32; 2]> {
    let sides = sides(mesh);
    let same = sides.chunk_by(|one, next| one.0 == next.0);
    let net = Net::new(shapes, mesh);
    let is_seen = |same: &&[([u32; 2], u32)]| {
        let surface = |at: usize| mesh.surfaces[same[at].1 as usize];
        let is_between = (1..same.len()).any(|at| surface(at) != surface(0));
        let is_hidden = || same.len() == 2 && net.as_ref().is_some_and(|net| net.hides([same[0].1, same[1].1]));
        same.len() == 1 || is_between && !is_hidden()
    };
    same.filter(is_seen).map(|same| same[0].0).collect()
}

/// The part of a line that lies far enough in front of the eye.
fn in_front(from: Vec3, to: Vec3, view: &View) -> Option<[Vec3; 2]> {
    if !view.has_front() {
        return Some([from, to]);
    }
    let beyond = [from, to].map(|end| view.depth(end) - NEAREST);
    let between = || from + (to - from) * (beyond[0] / (beyond[0] - beyond[1]));
    match beyond.map(|beyond| beyond >= 0.0) {
        [true, true] => Some([from, to]),
        [true, false] => Some([from, between()]),
        [false, true] => Some([between(), to]),
        [false, false] => None,
    }
}
