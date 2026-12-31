// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The faces of the cage on each face of the body: grids, stars, strips, spheres and tori.

use super::plan::{Plan, Side};
use super::{Division, FACES, STEPS, on};
use body::{Body, Face, Shapes};
use geom::Surface;
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, PI};

/// The growing net: points, faces and the face of the body of each.
#[derive(Default)]
pub(super) struct Net {
    pub(super) points: Vec<Vec3>,
    pub(super) faces: Vec<Vec<u32>>,
    pub(super) home: Vec<usize>,
}

impl Net {
    pub(super) fn point(&mut self, p: Vec3) -> u32 {
        self.points.push(p);
        self.points.len() as u32 - 1
    }
}

/// A grid between four sides of points that run around: `s0` and `s2` with n + 1, `s1` and `s3` with m + 1 points. The
/// inner places are blended and then changed by `put`.
pub(super) fn grid(net: &mut Net, [s0, s1, s2, s3]: [&[u32]; 4], home: usize, put: &dyn Fn(Vec3, f64, f64) -> Vec3) {
    let (n, m) = (s0.len() - 1, s1.len() - 1);
    let at: Vec<Vec3> = net.points.clone();
    let p = |i: u32| at[i as usize];
    let (b00, bn0, bnm, b0m) = (p(s0[0]), p(s0[n]), p(s1[m]), p(s3[0]));
    let mut ids = vec![vec![0u32; m + 1]; n + 1];
    for i in 0..=n {
        for j in 0..=m {
            ids[i][j] = if j == 0 {
                s0[i]
            } else if i == n {
                s1[j]
            } else if j == m {
                s2[n - i]
            } else if i == 0 {
                s3[m - j]
            } else {
                let (s, t) = (i as f64 / n as f64, j as f64 / m as f64);
                let edges = p(s0[i]) * (1.0 - t) + p(s2[n - i]) * t + p(s3[m - j]) * (1.0 - s) + p(s1[j]) * s;
                let ends =
                    b00 * ((1.0 - s) * (1.0 - t)) + bn0 * (s * (1.0 - t)) + b0m * ((1.0 - s) * t) + bnm * (s * t);
                net.point(put(edges - ends, s, t))
            };
        }
    }
    for i in 0..n {
        for j in 0..m {
            net.faces.push(vec![ids[i][j], ids[i + 1][j], ids[i + 1][j + 1], ids[i][j + 1]]);
            net.home.push(home);
        }
    }
}

/// The points along a side from the points of the edges.
pub(super) fn gather(side: &Side, edges: &[Vec<u32>]) -> Vec<u32> {
    let mut all: Vec<u32> = Vec::new();
    for run in side {
        let ids = &edges[run.edge];
        let steps = (ids.len() - 1) / run.of as usize;
        // The parts are counted the way the face walks the edge
        let mut ids = ids.clone();
        if run.back {
            ids.reverse();
        }
        let from = run.part as usize * steps;
        let skip = usize::from(!all.is_empty());
        all.extend(&ids[from + skip..=from + steps]);
    }
    all
}

/// The rounded sphere or cube: a lattice on the sides of a cube, put onto the sphere.
pub(super) fn sphere(net: &mut Net, surface: &Surface, reversed: bool, k: usize, home: usize) {
    let Surface::Sphere { frame, radius } = surface else { return };
    let mut known: BTreeMap<[usize; 3], u32> = BTreeMap::new();
    for axis in 0..3 {
        for high in [false, true] {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            for a in 0..k {
                for b in 0..k {
                    let mut face: Vec<u32> = [(a, b), (a + 1, b), (a + 1, b + 1), (a, b + 1)]
                        .iter()
                        .map(|&(a, b)| {
                            let mut key = [0; 3];
                            (key[axis], key[u], key[v]) = (if high { k } else { 0 }, a, b);
                            *known.entry(key).or_insert_with(|| {
                                let d = key.map(|i| ((2.0 * i as f64 / k as f64 - 1.0) * PI / 4.0).tan());
                                let d = frame.vector(Vec3::new(d[0], d[1], d[2]));
                                net.point(frame.origin + d * (*radius / d.length()))
                            })
                        })
                        .collect();
                    if high == reversed {
                        face.reverse();
                    }
                    net.faces.push(face);
                    net.home.push(home);
                }
            }
        }
    }
}

pub(super) fn torus(net: &mut Net, surface: &Surface, reversed: bool, [n, m]: [usize; 2], home: usize) {
    let first = net.points.len() as u32;
    for i in 0..n {
        for j in 0..m {
            let (u, v) = (2.0 * PI * i as f64 / n as f64, 2.0 * PI * j as f64 / m as f64);
            net.point(surface.point(u, v));
        }
    }
    let id = |i: usize, j: usize| first + ((i % n) * m + j % m) as u32;
    for i in 0..n {
        for j in 0..m {
            let mut face = vec![id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1)];
            if reversed {
                face.reverse();
            }
            net.faces.push(face);
            net.home.push(home);
        }
    }
}

/// The mean direction out of a face and how much its triangles look to one side, from 0 to 1.
pub(super) fn facing(body: &Body, face: &Face) -> (Vec3, f64, Vec<Vec3>) {
    let mut sum = Vec3::ZERO;
    let mut size = 0.0;
    let mut corners = Vec::new();
    for &t in &face.triangles {
        let p = body.mesh.triangles[t as usize].map(|i| body.mesh.points[i as usize]);
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        sum = sum + n;
        size += n.length();
        corners.extend(p);
    }
    let share = if size > 0.0 { sum.length() / size } else { 0.0 };
    (sum.unit().unwrap_or(Vec3::ZERO), share, corners)
}

/// How many steps a stretch of this length gets, with `Division::Steps` the number given there.
pub(super) fn count(division: Division, length: f64, least: u32) -> Result<u32> {
    let steps = match division {
        Division::Steps(d) => d,
        Division::Side(side) => (length / side).ceil().min(f64::from(STEPS) + 1.0) as u32,
    };
    if steps > STEPS {
        return Err(Error::limit("a cage with more than 1000 steps on one edge"));
    }
    Ok(steps.max(least))
}

pub(super) struct Work<'a> {
    pub(super) shapes: &'a Shapes,
    pub(super) body: &'a Body,
    pub(super) division: Division,
    pub(super) edges: Vec<Vec<u32>>,
    pub(super) net: Net,
}

impl Work<'_> {
    pub(super) fn face(&mut self, number: usize, face: &Face, plan: &Plan) -> Result<()> {
        let surface = &self.shapes.surfaces[face.surface as usize];
        let put = |p: Vec3, _: f64, _: f64| on(surface, p);
        match plan {
            Plan::Grid(sides) => {
                let s = sides.each_ref().map(|s| gather(s, &self.edges));
                // A round face with one border: the blend is flat and has to be lifted towards the face
                let round = face.loops.first().is_some_and(|l| l.edges.len() == 1)
                    && matches!(surface, Surface::Sphere { .. } | Surface::Cone { .. });
                if round {
                    let (out, share, corners) = facing(self.body, face);
                    if share < 0.3 {
                        return Err(Error::missing(
                            "a cage from a round face with one border that goes more than half around",
                            "form",
                        ));
                    }
                    let rim: Vec<Vec3> = s.iter().flatten().map(|i| self.net.points[*i as usize]).collect();
                    let middle = rim.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / rim.len() as f64;
                    let high = corners.iter().fold(0.0f64, |h, p| h.max((*p - middle).dot(out)));
                    let lift =
                        |p: Vec3, s: f64, t: f64| on(surface, p + out * (high * 16.0 * s * (1.0 - s) * t * (1.0 - t)));
                    grid(&mut self.net, [&s[0], &s[1], &s[2], &s[3]], number, &lift);
                } else {
                    grid(&mut self.net, [&s[0], &s[1], &s[2], &s[3]], number, &put);
                }
            }
            Plan::Star(sides) => {
                let s: Vec<Vec<u32>> = sides.iter().map(|s| gather(s, &self.edges)).collect();
                let (n, h) = (s.len(), (s[0].len() - 1) / 2);
                let at = |net: &Net, i: u32| net.points[i as usize];
                let mids: Vec<u32> = s.iter().map(|side| side[h]).collect();
                let sum = mids.iter().fold(Vec3::ZERO, |sum, i| sum + at(&self.net, *i));
                let centre = self.net.point(on(surface, sum / n as f64));
                let spokes: Vec<Vec<u32>> = mids
                    .iter()
                    .map(|&mid| {
                        let (from, to) = (at(&self.net, mid), at(&self.net, centre));
                        let mut spoke = vec![mid];
                        for k in 1..h {
                            let p = from + (to - from) * (k as f64 / h as f64);
                            spoke.push(self.net.point(on(surface, p)));
                        }
                        spoke.push(centre);
                        spoke
                    })
                    .collect();
                for i in 0..n {
                    let before = (i + n - 1) % n;
                    let mut back = spokes[before].clone();
                    back.reverse();
                    grid(&mut self.net, [&s[i][..=h], &spokes[i], &back, &s[before][h..]], number, &put);
                }
            }
            Plan::Strip(sides) => self.strip(number, surface, sides)?,
            Plan::Sphere => {
                let Surface::Sphere { radius, .. } = surface else {
                    return Err(Error::broken("a sphere that is none"));
                };
                let k = count(self.division, radius * FRAC_PI_2, 1)? as usize;
                if 6 * k * k > FACES {
                    return Err(Error::limit("a cage with more than 50000 faces"));
                }
                sphere(&mut self.net, surface, face.reversed, k, number);
            }
            Plan::Torus => {
                let Surface::Torus { major, minor, .. } = surface else {
                    return Err(Error::broken("a torus that is none"));
                };
                let around = |radius: f64| match self.division {
                    Division::Steps(d) => count(Division::Steps(d.saturating_mul(4)), 0.0, 4),
                    Division::Side(_) => count(self.division, 2.0 * PI * radius, 4),
                };
                let counts = [around(major + minor)? as usize, around(*minor)? as usize];
                if counts[0] * counts[1] > FACES {
                    return Err(Error::limit("a cage with more than 50000 faces"));
                }
                torus(&mut self.net, surface, face.reversed, counts, number);
            }
        }
        Ok(())
    }

    fn strip(&mut self, number: usize, surface: &Surface, sides: &[Side; 2]) -> Result<()> {
        let mut a = gather(&sides[0], &self.edges);
        let mut b = gather(&sides[1], &self.edges);
        a.pop();
        b.pop();
        let n = a.len();
        if n < 3 || b.len() != n {
            return Err(Error::broken("the two borders of a ring face do not fit"));
        }
        // The second border runs the other way around
        let back: Vec<u32> = (0..n).map(|i| b[(n - i) % n]).collect();
        let at = |i: u32| self.net.points[i as usize];
        let far = |shift: usize| (0..n).map(|i| (at(a[i]) - at(back[(i + shift) % n])).length().powi(2)).sum::<f64>();
        let shift = (0..n).min_by(|&x, &y| far(x).total_cmp(&far(y))).unwrap_or(0);
        let across: Vec<u32> = (0..n).map(|i| back[(i + shift) % n]).collect();
        let long = (0..n).map(|i| (at(a[i]) - at(across[i])).length()).fold(0.0, f64::max);
        let m = count(self.division, long, 1)? as usize;
        if n * m > FACES {
            return Err(Error::limit("a cage with more than 50000 faces"));
        }
        let mut rows = vec![a.clone()];
        for j in 1..m {
            let row = (0..n).map(|i| {
                let (from, to) = (self.net.points[a[i] as usize], self.net.points[across[i] as usize]);
                self.net.point(on(surface, from + (to - from) * (j as f64 / m as f64)))
            });
            rows.push(row.collect());
        }
        rows.push(across);
        for j in 0..m {
            for i in 0..n {
                let next = (i + 1) % n;
                self.net.faces.push(vec![rows[j][i], rows[j][next], rows[j + 1][next], rows[j + 1][i]]);
                self.net.home.push(number);
            }
        }
        Ok(())
    }
}
