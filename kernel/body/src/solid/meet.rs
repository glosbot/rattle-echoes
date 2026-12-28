// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where two bodies meet: which edges go through which triangles, the lines in which the triangles cross, and which
//! points of one body lie inside the other.

use super::bounds::{Bounds, Tree};
use super::decide::{Face, covers, hit};
use super::shape::{NONE, Shape, keys};
use crate::Mesh;
use num::Vec3;

/// An edge of one body goes through a triangle of the other.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub edge: u32,
    pub triangle: u32,
    /// By how much the edge gets deeper into the other body there.
    pub count: i32,
    pub t: f64,
    pub point: u32,
}

/// A piece of the line in which a triangle of the first body crosses one of the second. The first body keeps it in
/// this direction, `count` times; the second one backwards.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub triangles: [u32; 2],
    pub from: u32,
    pub to: u32,
    pub count: i32,
}

/// Points are counted through: first those of the first body, then those of the second, then the new ones.
pub struct Meeting<'a> {
    pub shapes: [Shape<'a>; 2],
    pub new_points: Vec<Vec3>,
    /// Of the edges of each body, in the order of the edges and along each edge.
    pub hits: [Vec<Hit>; 2],
    pub lines: Vec<Line>,
    /// How often each point of a body lies inside the other one.
    pub inside: [Vec<i32>; 2],
    /// The triangles that touch or nearly touch the other body.
    pub near: [Vec<bool>; 2],
    /// The points that touch or nearly touch it.
    pub close: [Vec<bool>; 2],
}

/// A triangle with its plane and the three planes square to it that run through its sides.
#[derive(Clone, Copy)]
struct Fence {
    corners: [Vec3; 3],
    /// Zero for a triangle that is too thin to have one; then all planes keep silent.
    normal: Vec3,
    /// Out of the triangle, square to each side.
    outwards: [Vec3; 3],
}

impl Fence {
    fn new(shape: &Shape, triangle: u32) -> Fence {
        let (corners, normal) = (shape.points_of(triangle), shape.normal(triangle));
        let outwards = [0, 1, 2].map(|k| {
            let way = (corners[(k + 1) % 3] - corners[k]).cross(normal);
            way.unit().unwrap_or(Vec3::ZERO)
        });
        Fence { corners, normal, outwards }
    }

    /// Do all points lie on the same side of the triangle's plane, further away than the margin?
    fn is_beside(&self, points: &[Vec3], margin: f64) -> bool {
        let height = |p: &Vec3| self.normal.dot(*p - self.corners[0]);
        points.iter().all(|p| height(p) > margin) || points.iter().all(|p| height(p) < -margin)
    }

    /// Do all points lie outside of the same side of the triangle, further away than the margin?
    fn is_outside(&self, points: &[Vec3], margin: f64) -> bool {
        (0..3).any(|k| points.iter().all(|p| self.outwards[k].dot(*p - self.corners[k]) > margin))
    }
}

impl<'a> Meeting<'a> {
    /// The first body grows a little (`amount` 1) or shrinks (-1) where the two only touch. The first one must be
    /// closed. If the second one is open, nothing is said about what is inside it.
    pub fn new(p: &'a Mesh, q: &'a Mesh, amount: f64, tolerance: f64) -> Result<Meeting<'a>, String> {
        let shape = |mesh, name| Shape::new(mesh, tolerance).map_err(|why| format!("the {name} body: {why}"));
        let mut p = shape(p, "first")?;
        let mut q = shape(q, "second")?;
        let margin = 4.0 * tolerance;
        p.grow(amount, &q.bounds.grown(margin));
        keys(&mut p, &mut q, tolerance);
        let mut meeting = Meeting {
            new_points: Vec::new(),
            hits: [Vec::new(), Vec::new()],
            lines: Vec::new(),
            inside: [Vec::new(), Vec::new()],
            near: [vec![false; p.mesh.triangles.len()], vec![false; q.mesh.triangles.len()]],
            close: [vec![false; p.mesh.points.len()], vec![false; q.mesh.points.len()]],
            shapes: [p, q],
        };
        meeting.find_hits(margin, tolerance);
        meeting.find_lines()?;
        for body in 0..2 {
            let closed = meeting.shapes[1 - body].edges.border().is_none();
            meeting.inside[body] =
                if closed { meeting.depths(body, tolerance)? } else { vec![0; meeting.shapes[body].mesh.points.len()] };
        }
        Ok(meeting)
    }

    /// The number of a body's first point.
    pub fn first_point(&self, body: usize) -> u32 {
        if body == 0 { 0 } else { self.shapes[0].mesh.points.len() as u32 }
    }

    pub fn point_count(&self) -> usize {
        self.shapes[0].mesh.points.len() + self.shapes[1].mesh.points.len() + self.new_points.len()
    }

    pub fn point(&self, i: u32) -> Vec3 {
        let (i, p, q) = (i as usize, &self.shapes[0].mesh.points, &self.shapes[1].mesh.points);
        if i < p.len() {
            p[i]
        } else if i < p.len() + q.len() {
            q[i - p.len()]
        } else {
            self.new_points[i - p.len() - q.len()]
        }
    }

    fn boxes(&self, body: usize, margin: f64) -> Vec<(u32, Bounds)> {
        let (shape, other) = (&self.shapes[body], self.shapes[1 - body].bounds.grown(margin));
        let mut boxes = Vec::new();
        if shape.bounds.meets(&other) {
            for i in 0..shape.mesh.triangles.len() as u32 {
                let bounds = Bounds::of(&shape.points_of(i));
                if bounds.meets(&other) {
                    boxes.push((i, bounds));
                }
            }
        }
        boxes
    }

    fn find_hits(&mut self, margin: f64, tolerance: f64) {
        let (p, q) = (self.boxes(0, margin), self.boxes(1, margin));
        if p.is_empty() || q.is_empty() {
            return;
        }
        let small = if p.len() <= q.len() { 0 } else { 1 };
        let (few, many) = if small == 0 { (p, q) } else { (q, p) };
        let tree = Tree::new(few.iter().enumerate().map(|(place, &(_, bounds))| (place as u32, bounds)).collect());
        let mut fences: Vec<Option<Fence>> = vec![None; few.len()];
        let mut found = Vec::new();
        for &(i, bounds) in &many {
            found.clear();
            tree.find(&bounds.grown(margin), &mut found);
            if found.is_empty() {
                continue;
            }
            found.sort_unstable();
            let own = Fence::new(&self.shapes[1 - small], i);
            for &place in &found {
                let j = few[place as usize].0;
                let other = *fences[place as usize].get_or_insert_with(|| Fence::new(&self.shapes[small], j));
                let (pair, fences) = if small == 0 { ([j, i], [other, own]) } else { ([i, j], [own, other]) };
                self.meet_triangles(pair, &fences, margin, tolerance);
            }
        }
        let first = self.shapes[0].mesh.points.len() + self.shapes[1].mesh.points.len();
        for body in 0..2 {
            let (hits, shape) = (&mut self.hits[body], &self.shapes[body]);
            hits.sort_unstable_by(|a, b| {
                a.edge.cmp(&b.edge).then_with(|| a.t.total_cmp(&b.t)).then_with(|| a.triangle.cmp(&b.triangle))
            });
            for hit in hits {
                let [a, b] = shape.edges.edges[hit.edge as usize].ends.map(|i| shape.mesh.points[i as usize]);
                hit.point = (first + self.new_points.len()) as u32;
                self.new_points.push(if hit.t <= 0.5 { a + (b - a) * hit.t } else { b - (b - a) * (1.0 - hit.t) });
            }
        }
    }

    fn face(&self, body: usize, triangle: u32) -> Face {
        let shape = &self.shapes[body];
        Face {
            corners: shape.corners(triangle),
            forward: [0, 1, 2].map(|k| shape.forward(triangle, k)),
            normal: shape.normal(triangle),
        }
    }

    fn meet_triangles(&mut self, pair: [u32; 2], fences: &[Fence; 2], margin: f64, tolerance: f64) {
        if (0..2).any(|body| fences[body].is_beside(&fences[1 - body].corners, margin)) {
            return;
        }
        let bounds = [0, 1].map(|body: usize| Bounds::of(&fences[body].corners).grown(margin));
        for body in 0..2 {
            self.near[body][pair[body] as usize] = true;
            for (k, &point) in fences[body].corners.iter().enumerate() {
                if bounds[1 - body].holds(point) {
                    let corner = self.shapes[body].mesh.triangles[pair[body] as usize][k];
                    self.close[body][corner as usize] = true;
                }
            }
        }
        // Most pairs end here: two triangles of nearly the same plane, next to each other.
        if (0..2).any(|body| fences[body].is_outside(&fences[1 - body].corners, margin)) {
            return;
        }
        let faces = [self.face(0, pair[0]), self.face(1, pair[1])];
        for body in 0..2 {
            let own = pair[body] as usize;
            for k in 0..3 {
                // Each edge once: with the triangle that it was first found in.
                if !faces[body].forward[k] {
                    continue;
                }
                let ends = [faces[body].corners[k], faces[body].corners[(k + 1) % 3]];
                let points = ends.map(|c| c.point);
                let fence = &fences[1 - body];
                if !Bounds::of(&points).meets(&bounds[1 - body])
                    || fence.is_beside(&points, margin)
                    || fence.is_outside(&points, margin)
                {
                    continue;
                }
                if let Some(found) = hit(&ends, &faces[1 - body], body == 0, tolerance) {
                    self.hits[body].push(Hit {
                        edge: self.shapes[body].edges.of[own][k],
                        triangle: pair[1 - body],
                        count: found.count,
                        t: found.t,
                        point: NONE,
                    });
                }
            }
        }
    }

    /// The line in which two triangles cross starts and ends where an edge of one goes through the other.
    fn find_lines(&mut self) -> Result<(), String> {
        let mut ends: Vec<([u32; 2], u32, i32)> = Vec::with_capacity(2 * (self.hits[0].len() + self.hits[1].len()));
        for body in 0..2 {
            for hit in &self.hits[body] {
                let edge = &self.shapes[body].edges.edges[hit.edge as usize];
                for (side, &own) in edge.triangles.iter().enumerate() {
                    if own != NONE {
                        let pair = if body == 0 { [own, hit.triangle] } else { [hit.triangle, own] };
                        let count = if side == body { hit.count } else { -hit.count };
                        ends.push((pair, hit.point, count));
                    }
                }
            }
        }
        ends.sort_unstable();
        let mut start = 0;
        while start < ends.len() {
            let pair = ends[start].0;
            let mut end = start;
            while end < ends.len() && ends[end].0 == pair {
                end += 1;
            }
            let group = &mut ends[start..end];
            start = end;
            if group.iter().map(|end| end.2).sum::<i32>() != 0 {
                return Err(format!("triangles {} and {} cross in a line without an end", pair[0], pair[1]));
            }
            if group.len() > 2 {
                let from = self.point(group[0].1);
                let mut far = Vec3::ZERO;
                for end in group.iter() {
                    let way = self.point(end.1) - from;
                    if way.dot(way) > far.dot(far) {
                        far = way;
                    }
                }
                let place = |i: u32| (self.point(i) - from).dot(far);
                group.sort_by(|a, b| place(a.1).total_cmp(&place(b.1)).then_with(|| a.1.cmp(&b.1)));
            }
            let mut count = 0;
            for i in 1..group.len() {
                count -= group[i - 1].2;
                if count != 0 {
                    self.lines.push(Line { triangles: pair, from: group[i - 1].1, to: group[i].1, count });
                }
            }
        }
        Ok(())
    }

    /// How often each point of a body lies inside the other one. Points that hang together without a hit between them
    /// have the same answer, and a hit says by how much it changes. So few points need to look at the whole other body.
    fn depths(&self, body: usize, tolerance: f64) -> Result<Vec<i32>, String> {
        let (shape, other) = (&self.shapes[body], &self.shapes[1 - body]);
        let count = shape.mesh.points.len();
        let mut group = Groups::new(count);
        // Whoever has a point outside the box of the other body is known at once. All points there are one group.
        let around = other.bounds.grown(4.0 * tolerance);
        let outside: Vec<bool> = shape.mesh.points.iter().map(|&p| !around.holds(p)).collect();
        let far = outside.iter().position(|&outside| outside).map(|i| i as u32);
        // Between two groups: where the edge comes from, where it goes, what it gains.
        let mut steps: Vec<(u32, u32, i32)> = Vec::new();
        for hits in self.hits[body].chunk_by(|a, b| a.edge == b.edge) {
            let [a, b] = shape.edges.edges[hits[0].edge as usize].ends;
            let gain = hits.iter().map(|hit| hit.count).sum();
            steps.push((a, b, gain));
            steps.push((b, a, -gain));
        }
        let mut hit = self.hits[body].iter().map(|hit| hit.edge as usize).peekable();
        for (i, edge) in shape.edges.edges.iter().enumerate() {
            let [a, b] = edge.ends;
            if outside[a as usize] && outside[b as usize] {
                continue;
            }
            while hit.next_if(|&edge| edge < i).is_some() {}
            if hit.peek() != Some(&i) {
                group.join(a, b);
            }
        }
        if let Some(far) = far {
            for i in (0..count as u32).filter(|&i| outside[i as usize]) {
                group.join(far, i);
            }
        }
        for step in &mut steps {
            step.0 = group.of(step.0);
            step.1 = group.of(step.1);
        }
        steps.sort_unstable();
        let mut depth: Vec<Option<i32>> = vec![None; count];
        if let Some(far) = far {
            spread(&steps, &mut depth, group.of(far), 0)?;
        }
        let mut tree = None;
        let mut searches = 0;
        let mut found = Vec::new();
        for i in 0..count as u32 {
            let own = group.of(i);
            if depth[own as usize].is_some() {
                continue;
            }
            let v = shape.corner(i);
            let mut place = Bounds { low: v.point, high: v.point }.grown(4.0 * tolerance);
            place.high.z = f64::INFINITY;
            let all = 0..other.mesh.triangles.len() as u32;
            searches += 1;
            if searches > 16 && tree.is_none() {
                tree = Some(Tree::new(all.clone().map(|t| (t, Bounds::of(&other.points_of(t)))).collect()));
            }
            found.clear();
            match &tree {
                Some(tree) => tree.find(&place, &mut found),
                None => found.extend(all.filter(|&t| Bounds::of(&other.points_of(t)).meets(&place))),
            }
            let sum: i32 = found.iter().map(|&t| covers(&v, &self.face(1 - body, t), tolerance)).sum();
            spread(&steps, &mut depth, own, sum)?;
        }
        Ok((0..count as u32).map(|i| depth[group.of(i) as usize].unwrap_or(0)).collect())
    }
}

/// Gives a group its depth, and from there every other one that the steps lead to.
fn spread(steps: &[(u32, u32, i32)], depth: &mut [Option<i32>], start: u32, value: i32) -> Result<(), String> {
    depth[start as usize] = Some(value);
    let mut waiting = vec![(start, value)];
    while let Some((at, own)) = waiting.pop() {
        let first = steps.partition_point(|step| step.0 < at);
        for &(_, to, gain) in steps[first..].iter().take_while(|step| step.0 == at) {
            match depth[to as usize] {
                None => {
                    depth[to as usize] = Some(own + gain);
                    waiting.push((to, own + gain));
                }
                Some(known) if known != own + gain => {
                    return Err("the depths do not add up".to_string());
                }
                Some(_) => {}
            }
        }
    }
    Ok(())
}

/// Things that belong together. The lowest number stands for a group.
pub struct Groups {
    parent: Vec<u32>,
}

impl Groups {
    pub fn new(count: usize) -> Groups {
        Groups { parent: (0..count as u32).collect() }
    }

    pub fn of(&mut self, i: u32) -> u32 {
        let mut i = i as usize;
        while self.parent[i] as usize != i {
            self.parent[i] = self.parent[self.parent[i] as usize];
            i = self.parent[i] as usize;
        }
        i as u32
    }

    pub fn join(&mut self, a: u32, b: u32) {
        let (a, b) = (self.of(a), self.of(b));
        self.parent[a.max(b) as usize] = a.min(b);
    }
}
