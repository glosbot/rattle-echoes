// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Corners where three roundings of the same radius meet: the ball rests there on three flat faces, and what it leaves
//! behind is a part of a sphere. The three tools along the edges end where it begins.

use super::corner::End;
use super::cut::Cut;
use super::path::Path;
use super::skin::Skin;
use super::{SAME, missing};
use body::{Mesh, Shapes, Topology};
use geom::{DISTANCE, Frame, Surface};
use num::{Error, Result, Vec3};

/// A ball in a corner of three flat faces. Edge `k` lies between the faces `k - 1` and `k`, counted round.
pub(crate) struct Rest {
    pub outer: bool,
    /// The edges by their places in the list, each with the end in the corner.
    pub ends: [End; 3],
    /// How far the tool along each edge goes, as a parameter of the edge.
    pub stops: [f64; 3],
    pub centre: Vec3,
    pub radius: f64,
    /// Where the ball touches the faces.
    pub touches: [Vec3; 3],
    /// The places on the edges beside the centre.
    feet: [Vec3; 3],
    corner: Vec3,
    pub faces: [u32; 3],
    pub surface: u32,
    /// In how many steps the arcs around it are divided.
    pub steps: usize,
    /// Further places on each arc, where the rounding beside it has some of its own.
    pub more: [Vec<Vec3>; 3],
}

impl Rest {
    pub fn new(shapes: &mut Shapes, topology: &Topology, cuts: &[Cut], ends: [End; 3]) -> Result<Rest> {
        let three = ends.map(|(number, _)| &cuts[number]);
        let flat = |cut: &Cut| {
            matches!(cut.site.path, Path::Line(_)) && (0..2).all(|side| cut.site.flat(shapes, topology, side))
        };
        if !three.iter().all(|cut| flat(cut)) {
            return Err(missing("a corner of three roundings beside a round face"));
        }
        let balls = three.map(|cut| cut.ball);
        let [Some(ball), Some(second), Some(third)] = balls else {
            return Err(Error::broken("a corner of three roundings has one without a radius"));
        };
        if second.radius != ball.radius || third.radius != ball.radius {
            return Err(missing("a corner of three roundings with different radii"));
        }
        // The middle of the ball runs along three lines, which meet where it rests.
        let lines = [(three[0], ball), (three[1], second)].map(|(cut, ball)| cut.site.path.point(0.0, ball.centre));
        let [along, other] = [0, 1].map(|k| three[k].site.path.frame().z);
        let square = along.cross(other);
        if square.length() < 0.1 {
            return Err(missing("a corner of three roundings of edges that meet at less than 6 degrees"));
        }
        let centre = lines[0] + along * ((lines[1] - lines[0]).cross(other).dot(square) / square.dot(square));

        let stops = three.map(|cut| cut.site.path.place(centre).0);
        for k in 0..3 {
            let (site, end) = (&three[k].site, ends[k].1);
            if site.away(end).dot(site.path.frame().z) * (stops[k] - site.ends[end]) < SAME {
                return Err(missing("a corner of three roundings that is wide and narrow at the same time"));
            }
        }
        let shared = |one: usize, two: usize| {
            let mut faces = three[one].site.faces.into_iter().enumerate();
            faces.find(|(_, face)| three[two].site.faces.contains(face))
        };
        let (mut faces, mut touches) = ([0; 3], [Vec3::ZERO; 3]);
        for k in 0..3 {
            let (side, face) =
                shared(k, (k + 1) % 3).ok_or_else(|| Error::broken("a corner of three edges is open"))?;
            faces[k] = face;
            touches[k] = three[k].site.path.point(stops[k], three[k].contact[side]);
        }
        let foot = |k: usize| three[k].site.path.point(stops[k], three[k].site.at);
        let corner = three[0].site.path.point(three[0].site.ends[ends[0].1], three[0].site.at);
        let frame = Frame::new(centre, touches[2] - centre, touches[0] - centre);
        let frame = frame.ok_or_else(|| Error::broken("a ball touches two faces at the same place"))?;
        let surface = shapes.number(Surface::Sphere { frame, radius: ball.radius });
        let outer = three[0].site.outer;
        let feet = [foot(0), foot(1), foot(2)];
        let (radius, more) = (ball.radius, <[Vec<Vec3>; 3]>::default());
        Ok(Rest { outer, ends, stops, centre, radius, touches, feet, corner, faces, surface, steps: 1, more })
    }

    /// How many steps the arcs need, at least `count`, for facets that are near enough to the sphere.
    pub fn needs(&self, count: usize) -> usize {
        const LIMIT: f64 = 0.9 * DISTANCE;
        let mut count = count.max(1);
        loop {
            let points = self.points(count);
            let off = |t: &[u32; 3]| {
                let [a, b, c] = t.map(|point| points[point as usize]);
                let height =
                    (b - a).cross(c - a).unit().map_or(self.radius, |normal| normal.dot(a - self.centre).abs());
                self.radius - height
            };
            let off = net(&self.rows(count)).iter().map(off).fold(0.0, f64::max);
            if off <= LIMIT {
                return count;
            }
            count = (count + 1).max((count as f64 * (off / LIMIT).sqrt()) as usize);
        }
    }

    /// The face from whose place the rows of facets go out: the one opposite to the widest arc.
    fn first(&self) -> usize {
        let width = |k: usize| {
            let [from, to] = [(k + 1) % 3, (k + 2) % 3].map(|face| self.touches[face] - self.centre);
            from.cross(to).length().atan2(from.dot(to))
        };
        // Among almost equal ones the first
        (1..3).fold(0, |best, k| if width(k) > width(best) + 1e-6 { k } else { best })
    }

    /// Is the arc opposite to the first face much longer than a quarter of a circle?
    fn is_wide(&self) -> bool {
        let [b, c] = [1, 2].map(|k| self.touches[(self.first() + k) % 3] - self.centre);
        b.dot(c) < -0.2 * b.dot(b)
    }

    /// How many steps each row of facets has: one more than the row before. Beside a wide arc the rows begin with two,
    /// and the last two are equal: a single facet with a wide angle would lie so far beside the sphere that there
    /// would have to be four times as many.
    fn rows(&self, count: usize) -> Vec<usize> {
        if self.is_wide() && count > 1 {
            (0..=count).map(|row| if row == 0 { 0 } else { (row + 1).min(count) }).collect()
        } else {
            (0..=count).collect()
        }
    }

    /// Places on the sphere in rows, from the first face to the arc between the other two. All arcs of the border are
    /// divided in equal steps. A row runs straight across the sphere. Beside a wide arc it is a circle of latitude
    /// instead, because the straight way between two places there leads almost over the first one.
    fn points(&self, count: usize) -> Vec<Vec3> {
        let first = self.first();
        let [a, b, c] = [0, 1, 2].map(|k| self.touches[(first + k) % 3] - self.centre);
        let is_wide = self.is_wide();
        let mut points = Vec::new();
        for (row, steps) in self.rows(count).into_iter().enumerate() {
            let share = row as f64 / count as f64;
            let (from, to) = (turned(a, b, share), turned(a, c, share));
            let places = (0..=steps).map(|k| {
                let part = k as f64 / steps.max(1) as f64;
                if is_wide { turned(a, turned(b, c, part), share) } else { turned(from, to, part) }
            });
            points.extend(places.map(|place| self.centre + place));
        }
        points
    }

    /// What lies between the ball and the corner. `air` is the surface of the sides to the tools along the edges.
    pub fn tool(&self, skin: &Skin, air: u32) -> Result<Mesh> {
        let count = self.steps;
        let mut mesh = Mesh { points: self.points(count), ..Mesh::default() };
        let rows = self.rows(count);
        for triangle in net(&rows) {
            mesh.triangles.push(triangle);
            mesh.surfaces.push(self.surface);
        }
        let feet = mesh.points.len() as u32;
        mesh.points.extend(self.feet);
        mesh.points.push(self.corner);
        // Three arcs around the sphere, each from the face before an edge to the one behind it.
        let first = self.first();
        let arcs = |edge: usize, k: usize| match (edge + 3 - first) % 3 {
            0 => place(&rows, count - k, rows[count - k]),
            1 => place(&rows, k, 0),
            _ => place(&rows, count, k),
        };
        for k in 0..3 {
            let (foot, next) = (feet + k as u32, feet + (k as u32 + 1) % 3);
            for step in 0..count {
                mesh.triangles.push([foot, arcs(k, step + 1), arcs(k, step)]);
                mesh.surfaces.push(air);
            }
            let around = [self.corner, self.feet[k], self.touches[k], self.feet[(k + 1) % 3]];
            if !skin.touches(self.faces[k], &[self.feet[k], self.touches[k]])
                || skin.in_the_way(self.faces[k], &around, self.outer)
            {
                return Err(missing("a corner of three roundings that runs into something"));
            }
            let touch = arcs(k, count);
            mesh.triangles.extend([[touch, foot, feet + 3], [touch, feet + 3, next]]);
            mesh.surfaces.extend([skin.surface(self.faces[k]); 2]);
        }
        for (k, more) in self.more.iter().enumerate() {
            let mut arc: Vec<u32> = (0..=count).map(|step| arcs(k, step)).collect();
            for p in more {
                let from = mesh.points[arc[0] as usize] - self.centre;
                let turn = |p: Vec3| from.cross(p - self.centre).length().atan2(from.dot(p - self.centre));
                let next = arc.iter().position(|point| turn(mesh.points[*point as usize]) > turn(*p));
                let next = next.filter(|next| *next > 0);
                let next = next.ok_or_else(|| Error::broken("a rounding is wider than the ball at its end"))?;
                let new = split(&mut mesh, [arc[next - 1], arc[next]], *p);
                arc.insert(next, new);
            }
        }
        Ok(mesh)
    }
}

/// Puts a new point between two others, into all triangles that have both.
fn split(mesh: &mut Mesh, ends: [u32; 2], p: Vec3) -> u32 {
    let new = mesh.points.len() as u32;
    mesh.points.push(p);
    for number in 0..mesh.triangles.len() {
        let triangle = mesh.triangles[number];
        if ends.iter().all(|end| triangle.contains(end)) {
            let with = |left_out: u32| triangle.map(|point| if point == left_out { new } else { point });
            mesh.triangles[number] = with(ends[0]);
            mesh.triangles.push(with(ends[1]));
            mesh.surfaces.push(mesh.surfaces[number]);
        }
    }
    new
}

/// The number of a place in a row. `rows` are the steps of each row.
fn place(rows: &[usize], row: usize, k: usize) -> u32 {
    (rows[..row].iter().map(|steps| steps + 1).sum::<usize>() + k) as u32
}

/// The triangles between such rows.
fn net(rows: &[usize]) -> Vec<[u32; 3]> {
    let mut triangles = Vec::new();
    let mut first = 0;
    for pair in rows.windows(2) {
        let next = first + pair[0] as u32 + 1;
        let (here, there) = (|k: usize| first + k.min(pair[0]) as u32, |k: usize| next + k as u32);
        for k in 0..pair[1] {
            triangles.push([here(k), there(k), there(k + 1)]);
            if k < pair[0] {
                triangles.push([here(k), there(k + 1), here(k + 1)]);
            }
        }
        first = next;
    }
    triangles
}

/// The first direction turned by a share of the way to the second one of the same length.
fn turned(from: Vec3, to: Vec3, share: f64) -> Vec3 {
    let width = from.cross(to).length().atan2(from.dot(to));
    if width == 0.0 {
        return from;
    }
    (from * ((1.0 - share) * width).sin() + to * (share * width).sin()) * (1.0 / width.sin())
}
