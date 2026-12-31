// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What keeps a part in a mould of two halves.

use crate::checks::{finite, known};
use body::measure::{Patch, bounds};
use body::{Body, Shapes, Topology};
use geom::{DISTANCE, Frame};
use num::{Error, Result, Vec2, Vec3};
use std::collections::BTreeMap;

/// Two faces with a gap between them that neither half of a mould can leave: `front` looks along the pull, and `back` lies
/// above it and looks against the pull.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Undercut {
    /// The number of the lower face in `Topology::faces`.
    pub front: u32,
    /// The number of the upper one. It can be the same face, as in a round hole across the pull.
    pub back: u32,
    /// Where the gap is widest, on the lower face.
    pub place: Vec3,
    /// How wide it is there along the pull, in millimetres.
    pub gap: f64,
}

/// The faces that the two halves of a mould cannot leave when they open along `pull` and against it, the widest gaps first.
/// None means that the part comes out.
///
/// The triangles of the body say which faces have a gap; the widest place is then looked for on the exact surfaces around the
/// widest place of the triangles. An undercut that is less than about 0.002 mm deep or wide is left out, because the triangles themselves have such ones; on a body of less than 20 mm the limit
/// is a ten-thousandth of its size.
pub fn undercuts(shapes: &Shapes, body: &Body, topology: &Topology, pull: Vec3) -> Result<Vec<Undercut>> {
    known(shapes, Some(body), Some(topology))?;
    let frame = pull.unit().filter(|pull| finite(*pull)).and_then(|pull| Frame::around(Vec3::ZERO, pull));
    let frame = frame.ok_or_else(|| Error::refused("undercuts need a pull with a direction"))?;
    if !body.solid {
        return Err(Error::refused("only a solid has undercuts"));
    }
    let mesh = &body.mesh;
    let mut face_of = vec![0u32; mesh.triangles.len()];
    for (number, face) in topology.faces.iter().enumerate() {
        for t in &face.triangles {
            face_of[*t as usize] = number as u32;
        }
    }
    let points: Vec<Vec3> = mesh.points.iter().map(|p| frame.local(*p)).collect();
    let extent = bounds(mesh, &frame)?;
    let (low, size) = (extent.min, extent.size());
    let least = DISTANCE.min(1e-4 * size.x.max(size.y).max(size.z));
    let mut sides: [Vec<Seen>; 2] = [Vec::new(), Vec::new()];
    for (t, corners) in mesh.triangles.iter().enumerate() {
        let [a, b, c] = corners.map(|i| points[i as usize]);
        let up = (b - a).cross(c - a);
        // Upright triangles cover nothing
        if up.z.abs() <= 1e-6 * up.length() || up.length() == 0.0 {
            continue;
        }
        let slope = Vec2::new(-up.x / up.z, -up.y / up.z);
        let flat = [a, b, c].map(|p| Vec2::new(p.x, p.y));
        let seen = Seen { flat, height: a.z - slope.x * a.x - slope.y * a.y, slope, face: face_of[t] };
        sides[usize::from(up.z < 0.0)].push(seen);
    }
    // The upper ones in a grid of cells, so that not every pair has to be looked at
    let cells = (sides[1].len() as f64).sqrt().ceil().clamp(1.0, 400.0);
    let cell =
        |x: f64, low: f64, size: f64| ((x - low) / size.max(1e-9) * cells).floor().clamp(0.0, cells - 1.0) as usize;
    let cover = |seen: &Seen| {
        let (a, b) = seen.bounds();
        let x = cell(a.x, low.x, size.x)..=cell(b.x, low.x, size.x);
        (x, cell(a.y, low.y, size.y)..=cell(b.y, low.y, size.y))
    };
    let mut grid: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (number, back) in sides[1].iter().enumerate() {
        let (x, y) = cover(back);
        for i in x {
            for j in y.clone() {
                grid.entry((i, j)).or_default().push(number);
            }
        }
    }
    // Whether another face hangs between two heights, so that there is no gap from one to the other
    let hidden = |p: Vec2, one: f64, two: f64| {
        let place = (cell(p.x, low.x, size.x), cell(p.y, low.y, size.y));
        let between = |number: &usize| {
            let other = &sides[1][*number];
            let height = other.at(p);
            height > one + least && height < two - least && other.covers(p)
        };
        grid.get(&place).is_some_and(|own| own.iter().any(between))
    };
    let mut found: BTreeMap<(u32, u32), Found> = BTreeMap::new();
    for front in &sides[0] {
        let (x, y) = cover(front);
        let mut others: Vec<usize> = Vec::new();
        for i in x {
            for j in y.clone() {
                others.extend(grid.get(&(i, j)).into_iter().flatten());
            }
        }
        others.sort_unstable();
        others.dedup();
        for back in others.into_iter().map(|number| &sides[1][number]) {
            let common = front.common(back);
            let across = width(&common);
            if across < least / 4.0 {
                continue;
            }
            // A little inside of the border, where only one triangle lies over the other
            let middle = common.iter().fold(Vec2::new(0.0, 0.0), |sum, p| sum + *p) / common.len() as f64;
            for p in common.iter().map(|p| *p + (middle - *p) * 1e-6).chain([middle]) {
                let (one, two) = (front.at(p), back.at(p));
                if two - one <= least || hidden(p, one, two) {
                    continue;
                }
                let known =
                    found.entry((front.face, back.face)).or_insert(Found { gap: 0.0, place: Vec3::ZERO, width: 0.0 });
                known.width = known.width.max(across);
                if two - one > known.gap {
                    (known.gap, known.place) = (two - one, frame.point(Vec3::new(p.x, p.y, one)));
                }
            }
        }
    }
    let step = 0.02 * size.x.max(size.y);
    let mut result = Vec::with_capacity(found.len());
    for ((front, back), found) in found {
        let one = Patch::new(shapes, mesh, topology, front as usize)?;
        let two = if front == back { None } else { Some(Patch::new(shapes, mesh, topology, back as usize)?) };
        // Beside a silhouette the triangles of both sides reach over each other a little, which is no undercut. What is so
        // narrow counts only if the exact surfaces have the gap, too
        let exact = widest(&one, two.as_ref().unwrap_or(&one), &frame, (found.place, found.gap), step);
        let coarse = (found.width > 4.0 * least).then_some((found.place, found.gap));
        if let Some((place, gap)) = exact.or(coarse) {
            result.push(Undercut { front, back, place, gap });
        }
    }
    result.sort_by(|a, b| b.gap.total_cmp(&a.gap));
    Ok(result)
}

/// What the triangles say about two faces: the widest gap and its place, and about how wide the area is where one lies over
/// the other.
struct Found {
    gap: f64,
    place: Vec3,
    width: f64,
}

/// The widest gap between two exact faces around a known place, looked for in ever smaller steps. `None` if they have none
/// there.
fn widest(front: &Patch, back: &Patch, frame: &Frame, (place, gap): (Vec3, f64), mut step: f64) -> Option<(Vec3, f64)> {
    let pull = frame.z;
    let measured = |start: Vec3, gap: f64| {
        let low = meets(front, start, pull, 1.0)?;
        let high = meets(back, low + pull * gap, pull, -1.0)?;
        Some((low, (high - low).dot(pull)))
    };
    let ways = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.7, 0.7), (-0.7, 0.7), (0.7, -0.7), (-0.7, -0.7)];
    let beside = |(a, b): (f64, f64), by: f64| (frame.x * a + frame.y * b) * by;
    // The triangles reach over an exact face a little, and beside its outline a line can miss it
    let near = [0.5, 2.0, 8.0].iter().flat_map(|by| ways.map(|way| beside(way, by * DISTANCE)));
    let starts = [Vec3::ZERO].into_iter().chain(near).filter_map(|by| measured(place + by, gap));
    let mut best = starts.filter(|new| (new.1 - gap).abs() < 0.1 * gap + 0.02).max_by(|a, b| a.1.total_cmp(&b.1))?;
    let end = 1e-9 * step;
    while step > end {
        let next = ways.iter().filter_map(|way| {
            let new = measured(best.0 + beside(*way, step), best.1)?;
            // The triangles were nearly right, so what is much wider is another place
            (new.1 - gap < 0.1 * gap + 0.02).then_some(new)
        });
        match next.max_by(|a, b| a.1.total_cmp(&b.1)) {
            Some(new) if new.1 > best.1 => best = new,
            _ => step /= 2.0,
        }
    }
    Some(best)
}

/// Where the line through a point along the pull meets a face, near that point: a place that looks along the pull with the
/// side 1 and against it with -1.
fn meets(face: &Patch, start: Vec3, pull: Vec3, side: f64) -> Option<Vec3> {
    let surface = face.surface();
    let mut p = start;
    for _ in 0..100 {
        let foot = surface.nearest(p);
        let normal = surface.normal(foot.u, foot.v)?;
        let slope = normal.dot(pull);
        if slope.abs() < 1e-6 {
            return None;
        }
        let way = (surface.point(foot.u, foot.v) - p).dot(normal) / slope;
        p = p + pull * way;
        if way.abs() < 1e-10 * (1.0 + (p - start).length()) {
            if face.normal_at(p)?.dot(pull) * side < 0.0 {
                // A line that nearly touches the face meets it twice close together, and this is the wrong one
                p = opposite(face, p, pull * side)?;
            }
            let foot = surface.nearest(p);
            return face.has(foot.u, foot.v).then_some(p);
        }
    }
    None
}

/// From a place where a line enters the material the next one, less than 1 mm away, where it leaves it.
fn opposite(face: &Patch, start: Vec3, way: Vec3) -> Option<Vec3> {
    let outside = |by: f64| {
        let p = start + way * by;
        let foot = face.surface().nearest(p);
        let on = face.surface().point(foot.u, foot.v);
        face.normal_at(on).is_some_and(|normal| normal.dot(p - on) > 0.0)
    };
    let mut high = 1e-6;
    while !outside(high) {
        high *= 2.0;
        if high > 1.0 {
            return None;
        }
    }
    let mut low = high / 2.0;
    for _ in 0..50 {
        let middle = (low + high) / 2.0;
        if outside(middle) { high = middle } else { low = middle }
    }
    Some(start + way * high)
}

/// A triangle seen along the pull: its corners, and its height as a function of them.
struct Seen {
    flat: [Vec2; 3],
    height: f64,
    slope: Vec2,
    face: u32,
}

impl Seen {
    fn at(&self, p: Vec2) -> f64 {
        self.height + self.slope.dot(p)
    }

    fn covers(&self, p: Vec2) -> bool {
        let [a, b, c] = self.flat;
        let turn = (b - a).cross(c - a).signum();
        [(a, b), (b, c), (c, a)].iter().all(|(from, to)| turn * (*to - *from).cross(p - *from) >= 0.0)
    }

    fn bounds(&self) -> (Vec2, Vec2) {
        let [a, b, c] = self.flat;
        let low = Vec2::new(a.x.min(b.x).min(c.x), a.y.min(b.y).min(c.y));
        (low, Vec2::new(a.x.max(b.x).max(c.x), a.y.max(b.y).max(c.y)))
    }

    /// The area that two triangles cover together, as its corners.
    fn common(&self, other: &Seen) -> Vec<Vec2> {
        let mut area = self.flat.to_vec();
        let [a, b, c] = other.flat;
        let turn = (b - a).cross(c - a).signum();
        for (from, to) in [(a, b), (b, c), (c, a)] {
            let side = |p: Vec2| turn * (to - from).cross(p - from);
            let mut left = Vec::with_capacity(area.len() + 1);
            for (i, p) in area.iter().enumerate() {
                let q = area[(i + 1) % area.len()];
                let (one, two) = (side(*p), side(q));
                if one >= 0.0 {
                    left.push(*p);
                }
                if (one > 0.0 && two < 0.0) || (one < 0.0 && two > 0.0) {
                    left.push(*p + (q - *p) * (one / (one - two)));
                }
            }
            area = left;
        }
        area
    }
}

/// About how wide an area is: twice its size, divided by half the way around it.
fn width(area: &[Vec2]) -> f64 {
    if area.len() < 3 {
        return 0.0;
    }
    let next = |i: usize| area[(i + 1) % area.len()];
    let twice: f64 = (0..area.len()).map(|i| (area[i] - area[0]).cross(next(i) - area[0])).sum();
    let around: f64 = (0..area.len()).map(|i| (next(i) - area[i]).length()).sum();
    if around > 0.0 { 2.0 * twice.abs() / around } else { 0.0 }
}
