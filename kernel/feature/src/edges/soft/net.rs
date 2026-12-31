// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The patch as a spline surface and as triangles.

use super::form::{Form, HALF, corner};
use body::Mesh;
use geom::{DISTANCE, Ends, SplineSurface, Way};
use num::{Error, Result, Vec2, Vec3};

/// So near, in mm, the spline surface comes to the lines around the patch, and so near, as a sine (0.06 degrees), its
/// normal to those of the roundings and faces.
const NEAR: f64 = 1e-4;
const TURNED: f64 = 1e-3;

/// The spline surface through the places of the formula on a grid over the hexagon. `normals` belong to the sides, each
/// as a function of the place on it.
pub(super) fn spline(form: &Form, normal: impl Fn(usize, f64) -> Vec3) -> Result<SplineSurface> {
    for parts in [32, 48, 72, 108, 160] {
        let ways = [Way::even(parts + 1, -1.0, 1.0, Ends::Open), Way::even(parts + 1, -HALF, HALF, Ends::Open)];
        let places = &ways[0].places;
        let points: Vec<Vec3> =
            places.iter().flat_map(|x| ways[1].places.iter().map(|y| form.at(Vec2::new(*x, *y)))).collect();
        let surface = SplineSurface::through_grid(&points, &ways[0], &ways[1]).map_err(Error::broken)?;
        let fits = (0..6).all(|side| {
            (0..=60).all(|step| {
                let s = f64::from(step) / 60.0;
                let q = corner(side) * (1.0 - s) + corner(side + 1) * s;
                let (p, own) = surface.point_and_normal(q.x, q.y);
                let exact = form.line(side).point(s);
                let turned = own.map_or(1.0, |own| own.cross(normal(side, s)).length());
                (p - exact).length() < NEAR && turned < TURNED
            })
        });
        if fits {
            return Ok(surface);
        }
    }
    Err(super::missing("a soft corner of three roundings with so uneven sizes or angles"))
}

/// The places of a hexagon whose sides are divided into so many steps: rows of points from below, and their numbers.
struct Rows(usize);

impl Rows {
    fn long(&self, row: usize) -> usize {
        2 * self.0 + 1 - row.abs_diff(self.0)
    }

    fn number(&self, row: usize, k: usize) -> u32 {
        ((0..row).map(|row| self.long(row)).sum::<usize>() + k) as u32
    }

    fn place(&self, row: usize, k: usize) -> Vec2 {
        let count = self.0 as f64;
        let x = (k as f64 - (self.long(row) as f64 - 1.0) / 2.0) / count;
        Vec2::new(x, (row as f64 / count - 1.0) * HALF)
    }

    /// The point after `step` steps along a side.
    fn along(&self, side: usize, step: usize) -> u32 {
        let count = self.0;
        let (row, k) = match side {
            0 => (count + step, 2 * count - step),
            1 => (2 * count, count - step),
            2 => (2 * count - step, 0),
            3 => (count - step, 0),
            4 => (0, step),
            _ => (step, count + step),
        };
        self.number(row, k)
    }

    fn triangles(&self) -> Vec<[u32; 3]> {
        let mut all = Vec::new();
        for row in 0..2 * self.0 {
            let (low, high) = (self.number(row, 0), self.number(row + 1, 0));
            let (below, above) = (self.long(row) as u32, self.long(row + 1) as u32);
            // The shorter row begins half a step later
            for k in 0..below.max(above) - 1 {
                if below < above {
                    all.push([low + k, high + k + 1, high + k]);
                    if k + 1 < below {
                        all.push([low + k, low + k + 1, high + k + 1]);
                    }
                } else {
                    all.push([low + k, low + k + 1, high + k]);
                    if k + 1 < above {
                        all.push([low + k + 1, high + k + 1, high + k]);
                    }
                }
            }
        }
        all
    }
}

fn points(form: &Form, count: usize) -> Vec<Vec3> {
    let rows = Rows(count);
    (0..=2 * count)
        .flat_map(|row| (0..rows.long(row)).map(move |k| (row, k)))
        .map(|(row, k)| form.at(rows.place(row, k)))
        .collect()
}

/// Do all places of the patch pass, and do its triangles turn the same side to a direction?
pub(super) fn looks(form: &Form, up: Vec3, within: impl Fn(&Vec3) -> bool) -> bool {
    const COUNT: usize = 24;
    let points = points(form, COUNT);
    let turns = Rows(COUNT).triangles().into_iter().map(|t| {
        let [a, b, c] = t.map(|k| points[k as usize]);
        (b - a).cross(c - a).dot(up)
    });
    let turns: Vec<f64> = turns.collect();
    points.iter().all(within) && (turns.iter().all(|turn| *turn > 0.0) || turns.iter().all(|turn| *turn < 0.0))
}

/// How many steps each side needs, at least `count`, so that the triangles are near enough to the patch.
pub(super) fn needs(form: &Form, count: usize) -> usize {
    const LIMIT: f64 = 0.85 * DISTANCE;
    const MOST: usize = 400;
    let mut count = count.max(4);
    loop {
        // A quarter of the steps shows how much it bends: that goes with the square of the step
        let coarse = count.div_ceil(4);
        let rows = Rows(coarse);
        let points = points(form, coarse);
        let places: Vec<Vec2> = (0..=2 * coarse)
            .flat_map(|row| (0..rows.long(row)).map(move |k| (row, k)))
            .map(|(row, k)| rows.place(row, k))
            .collect();
        let mut off = 0.0f64;
        for t in rows.triangles() {
            let [a, b, c] = t.map(|k| points[k as usize]);
            let [p, q, r] = t.map(|k| places[k as usize]);
            let Some(normal) = (b - a).cross(c - a).unit() else { continue };
            let looks = [
                ((a + b) * 0.5, (p + q) * 0.5),
                ((b + c) * 0.5, (q + r) * 0.5),
                ((c + a) * 0.5, (r + p) * 0.5),
                ((a + b + c) * (1.0 / 3.0), (p + q + r) * (1.0 / 3.0)),
            ];
            off = looks.iter().fold(off, |off, (flat, place)| off.max((form.at(*place) - *flat).dot(normal).abs()));
        }
        let share = coarse as f64 / count as f64;
        off *= share * share;
        if off <= LIMIT || count >= MOST {
            return count;
        }
        count = (count + 1).max((count as f64 * (off / LIMIT).sqrt()).ceil() as usize).min(MOST);
    }
}

/// Puts the patch into an empty mesh. The result are the numbers of the points along each side.
pub(super) fn patch(form: &Form, spline: &SplineSurface, surface: u32, count: usize, mesh: &mut Mesh) -> Vec<Vec<u32>> {
    let rows = Rows(count);
    for row in 0..=2 * count {
        for k in 0..rows.long(row) {
            let q = rows.place(row, k);
            mesh.points.push(spline.point(q.x, q.y));
        }
    }
    mesh.triangles = rows.triangles();
    mesh.surfaces = vec![surface; mesh.triangles.len()];
    let sides: Vec<Vec<u32>> = (0..6).map(|side| (0..=count).map(|step| rows.along(side, step)).collect()).collect();
    for (side, numbers) in sides.iter().enumerate() {
        for (step, number) in numbers.iter().enumerate().take(count) {
            mesh.points[*number as usize] = form.line(side).point(step as f64 / count as f64);
        }
    }
    sides
}
