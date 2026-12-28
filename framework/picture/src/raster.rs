// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Which triangle is seen where. Each dot is looked at in 16 places, so edges come out soft. The picture is made in
//! bands of a few rows, so a large one needs no more memory than a small one.

use crate::camera::{NEAREST, View};
use crate::line::{HALF, Line};
use crate::scene::Scene;
use num::Vec3;

/// How many places of a dot are looked at.
pub(crate) const PLACES: usize = 16;
/// The rows of a band.
pub(crate) const ROWS: usize = 16;
/// Nothing is seen at this place.
pub(crate) const NOTHING: u32 = u32::MAX;
/// An edge is seen at this place.
pub(crate) const EDGE: u32 = u32::MAX - 1;
/// An edge is seen although a surface lies this much nearer, in millimetres: facets lie up to 0.002 mm beside the true
/// shape. Half of the size of a dot is added to it, because a line lies beside its edge.
const NEARER: f64 = 0.01;

/// The places in a dot, from its middle: 16 different columns, 16 different rows, and one place in each sixteenth of
/// the square (the points of Hammersley).
pub(crate) const PATTERN: [[f64; 2]; PLACES] = {
    let mut places = [[0.0; 2]; PLACES];
    let mut i = 0;
    while i < PLACES {
        let turned = (i & 1) << 3 | (i & 2) << 1 | (i & 4) >> 1 | (i & 8) >> 3;
        places[i] = [(i as f64 + 0.5) / 16.0 - 0.5, (turned as f64 + 0.5) / 16.0 - 0.5];
        i += 1;
    }
    places
};

/// The smallest and the largest of a coordinate.
pub(crate) fn reach(points: &[[f64; 3]], axis: usize) -> [f64; 2] {
    let all = points.iter().map(|point| point[axis]);
    [all.clone().fold(f64::INFINITY, f64::min), all.fold(f64::NEG_INFINITY, f64::max)]
}

/// Things that lie in the picture, and in which bands they are.
pub(crate) struct Shelves<T> {
    width: f64,
    height: f64,
    pub all: Vec<T>,
    bands: Vec<Vec<u32>>,
}

impl<T> Shelves<T> {
    pub fn new(width: usize, height: usize) -> Shelves<T> {
        let bands = vec![Vec::new(); height.div_ceil(ROWS)];
        Shelves { width: width as f64, height: height as f64, all: Vec::new(), bands }
    }

    /// Leaves out what lies beside the picture. `around` are the first and the last column, then the rows.
    pub fn add(&mut self, thing: T, [[left, right], [top, bottom]]: [[f64; 2]; 2]) {
        if right < 0.0 || bottom < 0.0 || left > self.width || top > self.height {
            return;
        }
        let number = self.all.len() as u32;
        let last = self.bands.len() - 1;
        // A number that is too large or below 0 becomes the nearest one that there is
        for band in &mut self.bands[(top as usize / ROWS).min(last)..=(bottom as usize / ROWS).min(last)] {
            band.push(number);
        }
        self.all.push(thing);
    }

    /// The numbers of what lies in the band that begins with this row.
    fn band(&self, top: usize) -> &[u32] {
        &self.bands[top / ROWS]
    }
}

/// A triangle, or what is left of it in front of the eye, as it lies in the picture.
pub(crate) struct Facet {
    /// The number of the body in the scene, and that of the triangle in its mesh.
    pub item: u32,
    pub triangle: u32,
    /// A solid turns it away from the eye.
    pub back: bool,
    /// Light comes through.
    pub clear: bool,
    /// The corners as `View::place` gives them, turned so that the inside lies on the same side of all three sides.
    corners: [[f64; 3]; 3],
}

/// All triangles of a scene that can be seen; `clear` says through which looks light comes. Those that a solid turns away
/// from the eye are left out when it is opaque: others of it lie before them.
pub(crate) fn facets(scene: &Scene, view: &View, clear: &[bool], width: usize, height: usize) -> Shelves<Facet> {
    let mut facets = Shelves::new(width, height);
    for (item, thing) in scene.items.iter().enumerate() {
        let mesh = &thing.body.mesh;
        let points: Vec<Vec3> = mesh.points.iter().map(|&point| thing.place.point(point)).collect();
        let mirrored = thing.place.determinant() < 0.0;
        for (triangle, corners) in mesh.triangles.iter().enumerate() {
            let clear = thing.opacity < 1.0 || clear[scene.look(item as u32, triangle as u32)];
            let corners = corners.map(|corner| points[corner as usize]);
            let clipped = if view.has_front() { in_front(corners, view) } else { corners.to_vec() };
            let places: Vec<[f64; 3]> = clipped.iter().map(|&corner| view.place(corner)).collect();
            for i in 2..places.len() {
                let corners = [places[0], places[i - 1], places[i]];
                let twice = side(corners[0], corners[1], corners[2][0], corners[2][1]);
                // Rows count downwards, so what goes counter-clockwise in space has a negative area here
                let back = (twice > 0.0) != mirrored && thing.body.solid;
                if twice == 0.0 || !twice.is_finite() || back && !clear {
                    continue;
                }
                let corners = if twice > 0.0 { corners } else { [corners[0], corners[2], corners[1]] };
                let around = [0, 1].map(|axis| reach(&corners, axis));
                facets.add(Facet { item: item as u32, triangle: triangle as u32, back, clear, corners }, around);
            }
        }
    }
    facets
}

impl Facet {
    /// How the nearness changes from column to column and from row to row.
    fn slope(&self) -> [f64; 2] {
        let [a, b, c] = self.corners;
        let twice = side(a, b, c[0], c[1]);
        let [first, second] = [b[2] - a[2], c[2] - a[2]];
        [
            (first * (c[1] - a[1]) - second * (b[1] - a[1])) / twice,
            (second * (b[0] - a[0]) - first * (c[0] - a[0])) / twice,
        ]
    }
}

/// What of a triangle lies far enough in front of the eye: no corners, three or four.
fn in_front(corners: [Vec3; 3], view: &View) -> Vec<Vec3> {
    let beyond = corners.map(|corner| view.depth(corner) - NEAREST);
    let mut kept = Vec::with_capacity(4);
    for i in 0..3 {
        let next = (i + 1) % 3;
        if beyond[i] >= 0.0 {
            kept.push(corners[i]);
        }
        if (beyond[i] >= 0.0) != (beyond[next] >= 0.0) {
            kept.push(corners[i] + (corners[next] - corners[i]) * (beyond[i] / (beyond[i] - beyond[next])));
        }
    }
    kept
}

/// Twice the area of the triangle from two places to a third one: above 0 when it lies on the inner side.
fn side(from: [f64; 3], to: [f64; 3], x: f64, y: f64) -> f64 {
    (to[0] - from[0]) * (y - from[1]) - (to[1] - from[1]) * (x - from[0])
}

/// A place at which light comes through a triangle.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Layer {
    /// The number of the place in the band.
    place: u32,
    /// How near the triangle is, as `View::place` has it, and its number.
    pub near: f64,
    pub number: u32,
}

impl Layer {
    /// The number of its place in the dot.
    pub fn place(&self) -> usize {
        self.place as usize % PLACES
    }
}

/// What is seen in the rows of one band.
pub(crate) struct Band {
    width: usize,
    /// For each place of each dot how near the nearest opaque triangle is, and its number.
    near: Vec<f64>,
    seen: Vec<u32>,
    /// What is clear and lies before it, place by place, for each from the back to the front.
    layers: Vec<Layer>,
}

impl Band {
    pub fn new(width: usize) -> Band {
        let count = width * ROWS * PLACES;
        Band { width, near: vec![f64::NEG_INFINITY; count], seen: vec![NOTHING; count], layers: Vec::new() }
    }

    /// Looks at the rows from `top` on. Of triangles that are equally near the first one is seen.
    pub fn fill(&mut self, facets: &Shelves<Facet>, lines: &Shelves<Line>, view: &View, top: usize) {
        self.near.fill(f64::NEG_INFINITY);
        self.seen.fill(NOTHING);
        self.layers.clear();
        for &number in facets.band(top) {
            self.put(&facets.all[number as usize], number, top);
        }
        for &number in lines.band(top) {
            self.draw(&lines.all[number as usize], facets, view, top);
        }
        let near = &self.near;
        self.layers.retain(|layer| layer.near > near[layer.place as usize]);
        self.layers.sort_unstable_by(|a, b| {
            a.place.cmp(&b.place).then(a.near.total_cmp(&b.near)).then(a.number.cmp(&b.number))
        });
    }

    /// The triangles in the places of a dot, how near they are, and what is clear before them.
    pub fn at(&self, column: usize, row: usize) -> (&[u32], &[f64], &[Layer]) {
        let start = (row * self.width + column) * PLACES;
        let end = start + PLACES;
        let [first, last] =
            [start, end].map(|place| self.layers.partition_point(|layer| (layer.place as usize) < place));
        (&self.seen[start..end], &self.near[start..end], &self.layers[first..last])
    }

    fn put(&mut self, facet: &Facet, number: u32, top: usize) {
        let [a, b, c] = facet.corners;
        // For each side a number that is above 0 inside: its change from column to column and from row to row
        let sides = [(a, b), (b, c), (c, a)].map(|(from, to)| (from, [from[1] - to[1], to[0] - from[0]]));
        let slope = facet.slope();
        let [[left, right], [upper, lower], [low, high]] = [0, 1, 2].map(|axis| reach(&facet.corners, axis));
        for row in rows([upper, lower], top) {
            let y = row as f64 + 0.5;
            // The first and the last column in which a place can lie inside, from the whole and from the sides
            let (mut from, mut to) = (left, right);
            for (start, [across, down]) in sides {
                // At the place of a dot that lies farthest inside the number is at most this much larger than in its middle
                let more = (across.abs() + down.abs()) / 2.0;
                let value = down * (y - start[1]) + more;
                let column = start[0] - value / across - 0.5;
                if across > 0.0 {
                    from = from.max(column);
                } else if across < 0.0 {
                    to = to.min(column);
                } else if value < 0.0 {
                    to = f64::NEG_INFINITY;
                }
            }
            for column in columns([from, to], self.width) {
                let x = column as f64 + 0.5;
                let inside = sides.map(|(start, [across, down])| across * (x - start[0]) + down * (y - start[1]));
                let near = a[2] + slope[0] * (x - a[0]) + slope[1] * (y - a[1]);
                let start = ((row - top) * self.width + column) * PLACES;
                for (i, [dx, dy]) in PATTERN.into_iter().enumerate() {
                    if (0..3).all(|k| inside[k] + sides[k].1[0] * dx + sides[k].1[1] * dy >= 0.0) {
                        // A thin triangle has a steep slope with few right digits, but never leaves its corners
                        let near = (near + slope[0] * dx + slope[1] * dy).clamp(low, high);
                        let place = start + i;
                        if facet.clear {
                            self.layers.push(Layer { place: place as u32, near, number });
                        } else if near > self.near[place] {
                            (self.near[place], self.seen[place]) = (near, number);
                        }
                    }
                }
            }
        }
    }

    /// Draws an edge where no surface hides it.
    fn draw(&mut self, Line([a, b]): &Line, facets: &Shelves<Facet>, view: &View, top: usize) {
        let way = [0, 1, 2].map(|axis| b[axis] - a[axis]);
        let square = way[0] * way[0] + way[1] * way[1];
        let along = |x: f64, y: f64| {
            let share = ((x - a[0]) * way[0] + (y - a[1]) * way[1]) / square;
            if share > 0.0 { share.min(1.0) } else { 0.0 }
        };
        let [upper, lower] = reach(&[*a, *b], 1);
        for row in rows([upper - HALF, lower + HALF], top) {
            // The part of the line that lies near enough to this row
            let ends = [0.0, 1.0].map(|below| {
                let y = row as f64 + below + if below > 0.0 { HALF } else { -HALF };
                let share = (y - a[1]) / way[1];
                a[0] + way[0] * if share.is_finite() { share.clamp(0.0, 1.0) } else { below }
            });
            let more = HALF + 0.5;
            for column in columns([ends[0].min(ends[1]) - more - 0.5, ends[0].max(ends[1]) + more], self.width) {
                let start = ((row - top) * self.width + column) * PLACES;
                for (i, [dx, dy]) in PATTERN.into_iter().enumerate() {
                    let [x, y] = [column as f64 + 0.5 + dx, row as f64 + 0.5 + dy];
                    let share = along(x, y);
                    let [column, row, near] = [0, 1, 2].map(|axis| a[axis] + way[axis] * share);
                    let place = start + i;
                    if (x - column) * (x - column) + (y - row) * (y - row) > HALF * HALF || self.seen[place] == EDGE {
                        continue;
                    }
                    // The surface that is seen here, but where the edge is: one that rises beside the edge does not hide it
                    let there = facets.all.get(self.seen[place] as usize).is_none_or(|facet| {
                        let slope = facet.slope();
                        let [low, high] = reach(&facet.corners, 2);
                        let surface = self.near[place] + slope[0] * (column - x) + slope[1] * (row - y);
                        let (edge, size) = view.beyond(near);
                        edge <= view.beyond(surface.clamp(low, high)).0 + NEARER + size / 2.0
                    });
                    if there {
                        (self.near[place], self.seen[place]) = (self.near[place].max(near), EDGE);
                    }
                }
            }
        }
    }
}

/// The rows of a band between these two places.
fn rows([upper, lower]: [f64; 2], top: usize) -> std::ops::Range<usize> {
    let end = (lower.max(0.0) as usize).saturating_add(1).min(top + ROWS);
    (upper.max(0.0) as usize).max(top)..end
}

/// The columns between these two places.
fn columns([from, to]: [f64; 2], width: usize) -> std::ops::Range<usize> {
    if to < 0.0 {
        return 0..0;
    }
    from.max(0.0) as usize..(to as usize).saturating_add(1).min(width)
}
