// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The exact faces: walls between two levels, and the two ends.

use super::motion::{Motion, Place, Stretch, level_curve, line, longer, plane_point};
use super::rings::{Ring, split};
use super::{grid, on_axis};
use crate::outline::SAME;
use body::exact::{self, Edge, Face, Loop, Side};
use body::{Body, Shapes, faces};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

/// A plane through points given counter-clockwise seen from outside.
fn plane(points: &[Vec3]) -> Result<Surface> {
    let mut normal = Vec3::ZERO;
    for (i, &p) in points.iter().enumerate() {
        normal = normal + (p - points[0]).cross(points[(i + 1) % points.len()] - points[0]);
    }
    let normal = normal.unit().ok_or_else(|| Error::refused("a wall without an area"))?;
    let along = (points[1] - points[0]).unit().ok_or_else(|| Error::refused("a wall without an edge"))?;
    let frame = Frame::new(points[0], normal, along).ok_or_else(|| Error::refused("a wall without a plane"))?;
    Ok(Surface::Plane { frame })
}

fn is_flat(points: &[Vec3; 4]) -> bool {
    let [a, b, c, d] = *points;
    let normal = (c - a).cross(d - b);
    let size = (c - a).length().max((d - b).length());
    match normal.unit() {
        Some(n) => (b - a).dot(n).abs() <= 1e-9 * size.max(1.0),
        None => true,
    }
}

/// What a wall of a circle is when it is a cylinder or a cone: a circle about the axis that keeps its shape, or any
/// circle that only goes straight up.
fn round_wall(motion: &Motion, piece: &Segment, twist: f64, layered: bool) -> Option<(Surface, bool)> {
    let Curve::Circle { frame, radius } = &piece.curve else { return None };
    let [a, b] = motion.scale;
    let centred = on_axis(plane_point(frame.origin));
    let keeps = a == 1.0 && b == 1.0;
    let turns = twist != 0.0;
    if !(keeps && (!turns || centred && !layered) || a == b && centred && !(turns && layered)) {
        return None;
    }
    let around = frame.z.z * (piece.end - piece.start);
    let origin = Vec3::new(frame.origin.x, frame.origin.y, 0.0);
    let base = Frame { origin, ..Frame::WORLD };
    let surface = if keeps {
        Surface::Cylinder { frame: base, radius: *radius }
    } else {
        let half_angle = ((a - 1.0) * radius / motion.height).atan();
        Surface::Cone { frame: base, radius: *radius, half_angle }
    };
    Some((surface, around < 0.0))
}

struct Build<'a> {
    motion: &'a Motion,
    layered: bool,
    body: exact::Body,
    /// For each edge at the bottom of a smooth twisted wall: the piece of the border there and the wall that ends with it.
    bottom: BTreeMap<u32, (Segment, Surface)>,
    /// The edges of the ridge, between two of its corners, the lower number first.
    ridge: BTreeMap<(u32, u32), u32>,
}

impl Build<'_> {
    fn corner(&mut self, p: Vec3) -> u32 {
        self.body.corners.push(p);
        self.body.corners.len() as u32 - 1
    }

    fn edge(&mut self, curve: Segment, start: u32, end: u32) -> Side {
        self.body.edges.push(Edge { curve, start, end });
        Side { edge: self.body.edges.len() as u32 - 1, forward: true }
    }

    fn face(&mut self, surface: Surface, flipped: bool, loops: Vec<Vec<Side>>) {
        let loops = loops.into_iter().map(Loop::Edges).collect();
        self.body.faces.push(Face { name: String::new(), color: None, surface, flipped, loops });
    }
}

/// A side walked the other way.
fn back(side: Side) -> Side {
    Side { forward: !side.forward, ..side }
}

fn backwards(sides: &[Side]) -> Vec<Side> {
    sides.iter().rev().map(|&s| back(s)).collect()
}

/// The points and edges of one level of one ring.
struct Level {
    corners: Vec<u32>,
    /// For each piece the sides from its start to its end; empty where it has shrunk to a point.
    pieces: Vec<Vec<Side>>,
}

pub(super) fn body(shapes: &mut Shapes, motion: &Motion, rings: Vec<Ring>, steps: Option<u32>) -> Result<Body> {
    let layers = steps.map_or(1, |n| n as usize);
    let ridge = (motion.scale[0] == 0.0) != (motion.scale[1] == 0.0);
    let tip = motion.scale == [0.0; 2];
    let mut build = Build {
        motion,
        layered: steps.is_some(),
        body: exact::Body::default(),
        bottom: BTreeMap::new(),
        ridge: BTreeMap::new(),
    };
    build.body.solid = true;
    let mut rings_done = Vec::new();
    let mut ridge_points: Vec<(f64, u32)> = Vec::new();
    for ring in &rings {
        let mut pieces = ring.pieces.clone();
        // A circle about the axis looks the same however it turns, so its smooth wall does not turn
        let still = steps.is_none()
            && motion.scale[0] == motion.scale[1]
            && pieces.len() == 1
            && matches!(&pieces[0].curve, Curve::Circle { frame, .. } if on_axis(plane_point(frame.origin)))
            && ((pieces[0].end - pieces[0].start).abs() - TAU).abs() < 1e-9;
        let twist = if still { 0.0 } else { motion.twist };
        // A ridge runs along x or y; its pieces must rise or fall along it
        let along = if motion.scale[0] == 0.0 {
            let (s, c) = twist.sin_cos();
            Vec2::new(s, c)
        } else {
            let (s, c) = twist.sin_cos();
            Vec2::new(c, -s)
        };
        if ridge {
            pieces = split(pieces, along);
        }
        let n = pieces.len();
        let points: Vec<Vec2> = pieces.iter().map(|p| plane_point(p.start_point())).collect();
        let stretches = match steps {
            Some(count) => (0..count)
                .map(|k| {
                    let at = |i: u32| motion.place(f64::from(i) / f64::from(count), twist);
                    Stretch::straight(at(k), at(k + 1))
                })
                .collect(),
            None if twist == 0.0 => vec![Stretch::straight(motion.place(0.0, 0.0), motion.place(1.0, 0.0))],
            None => vec![Stretch::helix(motion, twist, motion.spans()?)],
        };
        let mut levels: Vec<Level> = Vec::new();
        for k in 0..=layers {
            let at = if k == 0 { stretches[0].first() } else { stretches[k - 1].last() };
            let top = k == layers;
            let level = if top && tip {
                let apex = build.corner(at.of(Vec2::ZERO));
                Level { corners: vec![apex; n], pieces: vec![Vec::new(); n] }
            } else if top && ridge {
                top_ridge(&mut build, at, &points, along, &mut ridge_points)
            } else {
                let corners: Vec<u32> = points.iter().map(|&p| build.corner(at.of(p))).collect();
                let sides = (0..n)
                    .map(|i| vec![build.edge(level_curve(&pieces[i], at), corners[i], corners[(i + 1) % n])])
                    .collect();
                Level { corners, pieces: sides }
            };
            levels.push(level);
        }
        for (k, stretch) in stretches.iter().enumerate() {
            walls(&mut build, stretch, [&levels[k], &levels[k + 1]], &pieces, twist)?;
        }
        let top = levels.pop().ok_or_else(|| Error::broken("a twisted extrusion without a level"))?;
        let bottom = levels.swap_remove(0);
        rings_done.push((bottom, top));
    }
    if ridge {
        check_ridge(&build)?;
    }
    // The ends: one face for each outer border with its holes
    let ends = [(false, -Vec3::Z, 0.0), (true, Vec3::Z, motion.height)];
    for (is_top, normal, z) in ends {
        if is_top && (tip || ridge) {
            continue;
        }
        for (i, _) in rings.iter().enumerate().filter(|(_, r)| !r.hole) {
            let group = rings.iter().enumerate().filter(|(j, r)| *j == i || r.hole && r.around == i);
            let loops = group
                .map(|(j, _)| {
                    let level = if is_top { &rings_done[j].1 } else { &rings_done[j].0 };
                    let sides: Vec<Side> = level.pieces.iter().flatten().copied().collect();
                    if is_top { sides } else { backwards(&sides) }
                })
                .collect();
            let frame =
                Frame::new(Vec3::Z * z, normal, Vec3::X).ok_or_else(|| Error::broken("an end without a plane"))?;
            build.face(Surface::Plane { frame }, false, loops);
        }
    }
    if steps.is_some() || motion.twist == 0.0 || ridge {
        return faces::body(shapes, &build.body);
    }
    let [a, b] = motion.scale;
    let turning = grid::Turning {
        twist: motion.twist,
        size: a.max(b).max(1.0),
        change: (a - 1.0).abs().max((b - 1.0).abs()),
        reach: motion.reach,
        scale: motion.scale,
    };
    grid::body(shapes, &build.body, &turning, &build.bottom)
}

/// The top of a ridge: the corners lie on one line, shared where they fall together.
fn top_ridge(build: &mut Build, at: Place, points: &[Vec2], along: Vec2, shared: &mut Vec<(f64, u32)>) -> Level {
    // Where a point lies along the ridge
    let scale = build.motion.scale[0].max(build.motion.scale[1]);
    let value = |p: Vec2| (p.x * along.x + p.y * along.y) * scale;
    let corners: Vec<u32> = points
        .iter()
        .map(|&p| {
            let v = value(p);
            match shared.iter().find(|(w, _)| (w - v).abs() < SAME) {
                Some(&(_, corner)) => corner,
                None => {
                    let corner = build.corner(at.of(p));
                    shared.push((v, corner));
                    corner
                }
            }
        })
        .collect();
    let n = points.len();
    let pieces = (0..n)
        .map(|i| {
            let (from, to) = (corners[i], corners[(i + 1) % n]);
            let (a, b) = (value(points[i]), value(points[(i + 1) % n]));
            // All corners between the ends, in walking order
            let mut way: Vec<(f64, u32)> =
                shared.iter().copied().filter(|(w, _)| (w - a) * (w - b) < 0.0 && (w - a).abs() > SAME).collect();
            way.sort_by(|x, y| (x.0 - a).abs().total_cmp(&(y.0 - a).abs()));
            let mut stops = vec![from];
            stops.extend(way.into_iter().map(|(_, c)| c));
            stops.push(to);
            stops.dedup();
            stops
        })
        .collect::<Vec<_>>();
    // A corner of a later ring between two of these is found by `check_ridge`
    let sides = pieces
        .into_iter()
        .map(|stops| {
            stops
                .windows(2)
                .map(|pair| {
                    let (low, high) = (pair[0].min(pair[1]), pair[0].max(pair[1]));
                    let known = build.ridge.get(&(low, high)).copied();
                    let edge = known.unwrap_or_else(|| {
                        let curve = line(build.body.corners[low as usize], build.body.corners[high as usize]);
                        let side = build.edge(curve, low, high);
                        build.ridge.insert((low, high), side.edge);
                        side.edge
                    });
                    Side { edge, forward: pair[0] == low }
                })
                .collect()
        })
        .collect();
    Level { corners, pieces: sides }
}

/// Each edge of a ridge must lie between exactly two walls.
fn check_ridge(build: &Build) -> Result<()> {
    for (&(low, high), &edge) in &build.ridge {
        let uses = build.body.faces.iter().flat_map(|f| &f.loops).flat_map(|l| match l {
            Loop::Edges(sides) => sides.clone(),
            Loop::Corner(_) => Vec::new(),
        });
        let uses: Vec<bool> = uses.filter(|s| s.edge == edge).map(|s| s.forward).collect();
        let span = line(build.body.corners[low as usize], build.body.corners[high as usize]);
        let covered = build.body.corners.iter().enumerate().any(|(i, &p)| {
            let i = i as u32;
            i != low && i != high && {
                let along = p - span.start_point();
                let dir = (span.end_point() - span.start_point()).unit().unwrap_or(Vec3::Z);
                let t = along.dot(dir);
                t > SAME && t < span.end - SAME && (along - dir * t).length() < SAME
            }
        });
        if uses.len() != 2 || uses[0] == uses[1] || covered {
            return Err(Error::refused(
                "the walls would touch along the ridge: it needs an outline that each line across it crosses once",
            ));
        }
    }
    Ok(())
}

/// The walls of one stretch of one ring.
fn walls(build: &mut Build, stretch: &Stretch, [low, high]: [&Level; 2], pieces: &[Segment], twist: f64) -> Result<()> {
    let n = pieces.len();
    let ups: Vec<Side> = (0..n)
        .map(|i| {
            let p = plane_point(pieces[i].start_point());
            build.edge(stretch.path(p), low.corners[i], high.corners[i])
        })
        .collect();
    for (i, piece) in pieces.iter().enumerate() {
        let next = (i + 1) % n;
        let (bottom, top) = (&low.pieces[i], &high.pieces[i]);
        let mut around = bottom.clone();
        around.push(ups[next]);
        around.extend(backwards(top));
        around.push(back(ups[i]));
        if let Some((surface, flipped)) = round_wall(build.motion, piece, twist, build.layered) {
            build.face(surface, flipped, vec![around]);
            continue;
        }
        let corners = [low.corners[i], low.corners[next], high.corners[next], high.corners[i]];
        let [a, b, c, d] = corners.map(|c| build.body.corners[c as usize]);
        // Flat walls of straight pieces; a smooth wall that is twisted never is one
        let is_line = matches!(piece.curve, Curve::Line { .. }) && (build.layered || twist == 0.0);
        let flat = is_line && (corners[2] == corners[3] || is_flat(&[a, b, c, d]));
        if flat {
            let points: &[Vec3] = if corners[2] == corners[3] { &[a, b, c] } else { &[a, b, c, d] };
            build.face(plane(points)?, false, vec![around]);
        } else if !(is_line && build.layered) {
            if stretch.degree == 1 {
                build.face(stretch.wall(piece), false, vec![around]);
                continue;
            }
            if let Some(side) = bottom.first() {
                build.bottom.insert(side.edge, (piece.clone(), stretch.wall(piece)));
            }
            build.face(stretch.wall(&longer(piece)), false, vec![around]);
        } else if diagonal(build.motion.twist, [a, b, c, d]) {
            // From the start below to the end above
            let cross = build.edge(line(a, c), corners[0], corners[2]);
            let mut one = bottom.clone();
            one.extend([ups[next], back(cross)]);
            build.face(plane(&[a, b, c])?, false, vec![one]);
            let mut two = vec![cross];
            two.extend(backwards(top));
            two.push(back(ups[i]));
            build.face(plane(&[a, c, d])?, false, vec![two]);
        } else {
            // From the end below to the start above
            let cross = build.edge(line(b, d), corners[1], corners[3]);
            let mut one = bottom.clone();
            one.extend([cross, back(ups[i])]);
            build.face(plane(&[a, b, d])?, false, vec![one]);
            let mut two = vec![ups[next]];
            two.extend(backwards(top));
            two.push(back(cross));
            build.face(plane(&[b, c, d])?, false, vec![two]);
        }
    }
    Ok(())
}

/// Whether the wall `a, b` below, `c, d` above is cut along `a`-`c` and not along `b`-`d`: the shorter one, as OpenSCAD
/// 2021.01 cuts it (tried with the finished program on 3600 walls). Where both are equally long, OpenSCAD's choice
/// follows the twist where the edge does not point at the axis: with our twist below 0 the diagonal goes from the bottom
/// point to the top of the point that lies counter-clockwise from it about the axis, above 0 clockwise. Where the edge
/// points at the axis its choice comes from the last digits; here the diagonal then starts at `a` below a twist of 0.
fn diagonal(twist: f64, [a, b, c, d]: [Vec3; 4]) -> bool {
    let (one, two) = ((c - a).length(), (d - b).length());
    if (one - two).abs() > 1e-9 * one.max(two) {
        return one < two;
    }
    let turn = if twist < 0.0 { 1.0 } else { -1.0 };
    let (p, q) = (plane_point(a), plane_point(b));
    let cross = p.x * q.y - p.y * q.x;
    if cross.abs() > 1e-9 * (p.length() * q.length()).max(1.0) { cross * turn > 0.0 } else { turn > 0.0 }
}
