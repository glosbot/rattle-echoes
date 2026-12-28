// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The list of parts, and the few kinds of bodies they are made of.

use crate::looks::Look;
use echoes_kernel::{
    Body, Error, Frame, Mesh, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    edge::{Radius, Rounding, fillet},
    sketch::Border,
    solid::{End, Extrude, PathCorners, Pipe, PipeSection, cone, extrude, pipe},
    surface::Surface,
    topology,
};
use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, TAU};

/// The parts of one trade that arrive together, in the order of the building work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// Footings and stem wall.
    Footing,
    /// Drains and water pipes below the slab.
    Pipes,
    /// Gravel and slab.
    Slab,
    /// Walls of studs. The group is the number of the wall.
    Studs,
    /// Outlets and cables.
    Wires,
    /// Insulation between the studs.
    Batts,
    /// Plasterboard on the walls.
    Drywall,
    /// Boards and tiles.
    Floor,
    /// Windows and doors. The group is the number of the opening.
    Openings,
    /// Kitchen and baths.
    Fixtures,
    /// Furniture.
    Furniture,
    /// Boards around the walls.
    Sheathing,
    /// Plasterboard of the ceilings.
    Ceiling,
    /// Trusses and rafters. The group is the number of the truss.
    Trusses,
    /// Boards on the roof.
    Deck,
    /// The sheet below the shingles.
    Membrane,
    /// Shingles and the caps on the ridges.
    Shingles,
    /// Siding, boards of the gables, corner boards, eaves.
    Siding,
    /// Stones around the foot of the house and on the chimney.
    Stones,
    /// The porch with its posts.
    Porch,
    /// Lawn, paths, terrace.
    Ground,
    /// Trees and shrubs. The group is the number of the plant.
    Plants,
}

/// What a part is, and when it comes.
#[derive(Clone, Copy, Debug)]
pub struct Tag {
    /// Its name.
    pub name: &'static str,
    /// Its material.
    pub look: Look,
    /// Its stage.
    pub stage: Stage,
    /// Which parts of the stage move together; 0 where each moves alone.
    pub group: u32,
}

/// A short way to write a tag.
pub fn tag(name: &'static str, look: Look, stage: Stage, group: u32) -> Tag {
    Tag { name, look, stage, group }
}

/// One part of the house.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    /// What it is.
    pub tag: Tag,
    /// The number of its body in `House::bodies`.
    pub body: usize,
    /// Where the middle of its body goes.
    pub at: Vec3,
}

/// All parts. Parts of the same shape share one body, whose middle is the origin.
#[derive(Debug, Default)]
pub struct House {
    /// The surfaces of all bodies.
    pub shapes: Shapes,
    /// The bodies.
    pub bodies: Vec<Body>,
    /// The parts.
    pub parts: Vec<Part>,
    known: BTreeMap<String, usize>,
}

/// A height over the plan that changes evenly: z = x * 0 + y * 1 + 2.
#[derive(Clone, Copy, Debug)]
pub struct Slope(pub f64, pub f64, pub f64);

impl Slope {
    /// The height over a point of the plan.
    pub fn at(&self, (x, y): (f64, f64)) -> f64 {
        self.0 * x + self.1 * y + self.2
    }

    /// The same, so much higher.
    pub fn up(&self, by: f64) -> Slope {
        Slope(self.0, self.1, self.2 + by)
    }
}

/// The direction in which an outline is pushed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Along x; the outline holds (y, z).
    X,
    /// Along y; the outline holds (x, z).
    Y,
    /// Upward; the outline holds (x, y).
    Z,
}

impl House {
    /// A solid with flat faces. Every face is convex and lists its corners in walking order; which way round does not
    /// matter as long as all faces agree. A shape that is there already is used again.
    pub fn facets(&mut self, tag: Tag, points: &[Vec3], faces: &[Vec<usize>]) -> Result<()> {
        let (low, high) = bounds(points);
        let middle = (low + high) / 2.0;
        let local: Vec<Vec3> = points.iter().map(|p| *p - middle).collect();
        let round = |x: f64| (x * 1e3).round() as i64;
        let mut key = format!("{}:", faces.len());
        for p in &local {
            key.push_str(&format!("{},{},{};", round(p.x), round(p.y), round(p.z)));
        }
        self.made(tag, &key, middle, |shapes| flat(shapes, &local, faces))
    }

    /// A body that the kernel makes, unless one with this key is there already. It goes to `at`.
    pub fn made(
        &mut self,
        tag: Tag,
        key: &str,
        at: Vec3,
        make: impl FnOnce(&mut Shapes) -> Result<Body>,
    ) -> Result<()> {
        let body = match self.known.get(key) {
            Some(number) => *number,
            None => {
                let body = make(&mut self.shapes)
                    .map_err(|error| Error::refused(format!("{} at {at:?}: {error}", tag.name)))?;
                self.bodies.push(body);
                self.known.insert(key.to_string(), self.bodies.len() - 1);
                self.bodies.len() - 1
            }
        };
        self.parts.push(Part { tag, body, at });
        Ok(())
    }

    /// A box by its low corner and its high one.
    pub fn block(&mut self, tag: Tag, low: (f64, f64, f64), high: (f64, f64, f64)) -> Result<()> {
        let outline = [(low.0, low.1), (high.0, low.1), (high.0, high.1), (low.0, high.1)];
        self.prism(tag, Axis::Z, &outline, low.2, high.2)
    }

    /// A box over a rectangle of the plan.
    pub fn over(&mut self, tag: Tag, plan: ((f64, f64), (f64, f64)), low: f64, high: f64) -> Result<()> {
        self.block(tag, (plan.0.0, plan.0.1, low), (plan.1.0, plan.1.1, high))
    }

    /// A convex outline pushed along an axis from one place to another.
    pub fn prism(&mut self, tag: Tag, axis: Axis, outline: &[(f64, f64)], from: f64, to: f64) -> Result<()> {
        let point = |(u, v): (f64, f64), w: f64| match axis {
            Axis::X => Vec3::new(w, u, v),
            Axis::Y => Vec3::new(u, w, v),
            Axis::Z => Vec3::new(u, v, w),
        };
        let low = outline.iter().map(|p| point(*p, from));
        let high = outline.iter().map(|p| point(*p, to));
        self.facets(tag, &low.chain(high).collect::<Vec<_>>(), &walls(outline.len()))
    }

    /// The space over a convex piece of the plan between two slopes.
    pub fn slab(&mut self, tag: Tag, outline: &[(f64, f64)], low: Slope, high: Slope) -> Result<()> {
        let bottom = outline.iter().map(|p| Vec3::new(p.0, p.1, low.at(*p)));
        let top = outline.iter().map(|p| Vec3::new(p.0, p.1, high.at(*p)));
        self.facets(tag, &bottom.chain(top).collect::<Vec<_>>(), &walls(outline.len()))
    }

    /// A round bar between two points, or a cone.
    pub fn rod(&mut self, tag: Tag, from: Vec3, to: Vec3, radii: (f64, f64)) -> Result<()> {
        let middle = (from + to) / 2.0;
        let half = (to - from) / 2.0;
        let key = format!("rod {:.3} {:.3} {:.3} {:.3} {:.3}", half.x, half.y, half.z, radii.0, radii.1);
        self.made(tag, &key, middle, |shapes| {
            cone(shapes, End { centre: -half, radius: radii.0 }, End { centre: half, radius: radii.1 })
        })
    }

    /// A pipe along straight pieces, cut to fit at the corners.
    pub fn pipe(&mut self, tag: Tag, path: &[Vec3], size: f64) -> Result<()> {
        let (low, high) = bounds(path);
        let middle = (low + high) / 2.0;
        let local: Vec<Vec3> = path.iter().map(|p| *p - middle).collect();
        let key = format!("pipe {size} {local:?}");
        self.made(tag, &key, middle, |shapes| {
            let path: Vec<Segment> = local.windows(2).map(|w| line(w[0], w[1])).collect::<Result<_>>()?;
            pipe(
                shapes,
                &Pipe {
                    path: &path,
                    section: PipeSection::Round,
                    size,
                    wall: None,
                    corners: PathCorners::Cut,
                    part: 1.0,
                },
            )
        })
    }

    /// A box with all its edges rounded: a cushion, a mattress, a tub.
    pub fn soft(&mut self, tag: Tag, low: (f64, f64, f64), high: (f64, f64, f64), radius: f64) -> Result<()> {
        let (low, high) = (Vec3::new(low.0, low.1, low.2), Vec3::new(high.0, high.1, high.2));
        let half = (high - low) / 2.0;
        let key = format!("soft {:.3} {:.3} {:.3} {radius}", half.x, half.y, half.z);
        self.made(tag, &key, (low + high) / 2.0, |shapes| {
            let outline = [(-half.x, -half.y), (half.x, -half.y), (half.x, half.y), (-half.x, half.y)];
            let body = raise(shapes, &[straight(&outline)?], -half.z, half.z)?;
            round(shapes, &body, radius, |_| true)
        })
    }
}

/// The faces of a prism with so many corners below and as many above.
fn walls(count: usize) -> Vec<Vec<usize>> {
    let mut faces = vec![(0..count).rev().collect::<Vec<_>>(), (count..2 * count).collect()];
    faces.extend((0..count).map(|i| {
        let next = (i + 1) % count;
        vec![i, next, count + next, count + i]
    }));
    faces
}

/// The body of convex flat faces, turned the right way out.
fn flat(shapes: &mut Shapes, points: &[Vec3], faces: &[Vec<usize>]) -> Result<Body> {
    let volume = |corners: &[usize]| {
        let first = points[corners[0]];
        corners[1..].windows(2).map(|w| first.dot(points[w[0]].cross(points[w[1]]))).sum::<f64>()
    };
    let inside_out = faces.iter().map(|face| volume(face)).sum::<f64>() < 0.0;
    let mut mesh = Mesh { points: points.to_vec(), ..Mesh::default() };
    for face in faces {
        let mut corners = face.clone();
        if inside_out {
            corners.reverse();
        }
        let first = points[corners[0]];
        let mut normal = Vec3::ZERO;
        for w in corners[1..].windows(2) {
            normal = normal + (points[w[0]] - first).cross(points[w[1]] - first);
        }
        let frame = Frame::new(first, normal, points[corners[1]] - first)
            .ok_or_else(|| Error::argument("a face without an area"))?;
        let number = shapes.number(Surface::Plane { frame });
        for w in corners[1..].windows(2) {
            mesh.triangles.push([corners[0] as u32, w[0] as u32, w[1] as u32]);
            mesh.surfaces.push(number);
        }
    }
    mesh.check().map_err(Error::refused)?;
    Ok(Body { mesh, solid: true })
}

/// The low corner and the high one of a box around points.
pub fn bounds(points: &[Vec3]) -> (Vec3, Vec3) {
    let mut low = Vec3::new(f64::MAX, f64::MAX, f64::MAX);
    let mut high = -low;
    for p in points {
        low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
        high = Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
    }
    (low, high)
}

/// The part of a convex outline where a x + b y + c is not below 0.
pub fn keep(outline: &[(f64, f64)], (a, b, c): (f64, f64, f64)) -> Vec<(f64, f64)> {
    let side = |p: &(f64, f64)| a * p.0 + b * p.1 + c;
    let mut kept: Vec<(f64, f64)> = Vec::new();
    for (p, q) in outline.iter().zip(outline.iter().cycle().skip(1)) {
        let (at_p, at_q) = (side(p), side(q));
        if at_p >= 0.0 {
            kept.push(*p);
        }
        if (at_p > 0.0 && at_q < 0.0) || (at_p < 0.0 && at_q > 0.0) {
            let t = at_p / (at_p - at_q);
            kept.push((p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t));
        }
    }
    tidy(kept)
}

/// The common part of a convex outline and a rectangle.
pub fn within(outline: &[(f64, f64)], (low, high): ((f64, f64), (f64, f64))) -> Vec<(f64, f64)> {
    let kept = keep(outline, (1.0, 0.0, -low.0));
    let kept = keep(&kept, (-1.0, 0.0, high.0));
    let kept = keep(&kept, (0.0, 1.0, -low.1));
    keep(&kept, (0.0, -1.0, high.1))
}

/// The pieces of a convex outline outside a rectangle, each convex.
pub fn without(outline: &[(f64, f64)], (low, high): ((f64, f64), (f64, f64))) -> Vec<Vec<(f64, f64)>> {
    let across = keep(&keep(outline, (1.0, 0.0, -low.0)), (-1.0, 0.0, high.0));
    let pieces = vec![
        keep(outline, (-1.0, 0.0, low.0)),
        keep(outline, (1.0, 0.0, -high.0)),
        keep(&across, (0.0, -1.0, low.1)),
        keep(&across, (0.0, 1.0, -high.1)),
    ];
    pieces.into_iter().filter(|piece| size(piece) > 1.0).collect()
}

/// The area of an outline, positive when it runs counter-clockwise.
pub fn size(outline: &[(f64, f64)]) -> f64 {
    let sides = outline.iter().zip(outline.iter().cycle().skip(1));
    sides.map(|(p, q)| p.0 * q.1 - q.0 * p.1).sum::<f64>() / 2.0
}

/// Without corners that lie on each other, and empty when nearly nothing is left.
fn tidy(outline: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    let mut kept: Vec<(f64, f64)> = Vec::new();
    let near = |p: &(f64, f64), q: &(f64, f64)| (p.0 - q.0).hypot(p.1 - q.1) < 0.5;
    for p in outline {
        if kept.last().is_none_or(|last| !near(last, &p)) {
            kept.push(p);
        }
    }
    while kept.len() > 1 && near(&kept[0], &kept[kept.len() - 1]) {
        kept.pop();
    }
    if kept.len() < 3 || size(&kept).abs() < 1.0 { Vec::new() } else { kept }
}

/// The straight piece between two points.
pub fn line(from: Vec3, to: Vec3) -> Result<Segment> {
    let way = to - from;
    let direction = way.unit().ok_or_else(|| Error::argument("a line without a length"))?;
    Ok(Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: way.length() })
}

/// A border of straight pieces through these points of a plane.
pub fn straight(corners: &[(f64, f64)]) -> Result<Border> {
    let at = |p: &(f64, f64)| Vec3::new(p.0, p.1, 0.0);
    let sides = corners.iter().zip(corners.iter().cycle().skip(1));
    let sides = sides.map(|(p, q)| line(at(p), at(q))).collect::<Result<Vec<_>>>()?;
    Ok((0..).zip(sides).collect())
}

/// A rectangle with round corners, counter-clockwise, or clockwise as a hole.
pub fn rounded(low: (f64, f64), high: (f64, f64), radius: f64, hole: bool) -> Result<Border> {
    let r = radius;
    let arc = |x: f64, y: f64, quarter: f64| {
        let frame = Frame { origin: Vec3::new(x, y, 0.0), ..Frame::WORLD };
        let start = quarter * FRAC_PI_2;
        let (start, end) = if hole { (start + FRAC_PI_2, start) } else { (start, start + FRAC_PI_2) };
        Segment { curve: Curve::Circle { frame, radius: r }, start, end }
    };
    let side = |a: (f64, f64), b: (f64, f64)| {
        let (a, b) = (Vec3::new(a.0, a.1, 0.0), Vec3::new(b.0, b.1, 0.0));
        if hole { line(b, a) } else { line(a, b) }
    };
    let mut pieces = vec![
        side((low.0 + r, low.1), (high.0 - r, low.1))?,
        arc(high.0 - r, low.1 + r, 3.0),
        side((high.0, low.1 + r), (high.0, high.1 - r))?,
        arc(high.0 - r, high.1 - r, 0.0),
        side((high.0 - r, high.1), (low.0 + r, high.1))?,
        arc(low.0 + r, high.1 - r, 1.0),
        side((low.0, high.1 - r), (low.0, low.1 + r))?,
        arc(low.0 + r, low.1 + r, 2.0),
    ];
    if hole {
        pieces.reverse();
    }
    Ok((0..).zip(pieces).collect())
}

/// A whole circle, counter-clockwise, or clockwise as a hole.
pub fn circle((x, y): (f64, f64), radius: f64, hole: bool) -> Border {
    let frame = Frame { origin: Vec3::new(x, y, 0.0), ..Frame::WORLD };
    let (start, end) = if hole { (TAU, 0.0) } else { (0.0, TAU) };
    [(0, Segment { curve: Curve::Circle { frame, radius }, start, end })].into_iter().collect()
}

/// An area pushed up from one height to another. The first border is the outer one.
pub fn raise(shapes: &mut Shapes, borders: &[Border], from: f64, to: f64) -> Result<Body> {
    extrude(shapes, &Extrude { place: Frame::WORLD, borders, start: from, end: to, taper: [0.0; 2], solid: true })
}

/// The body with those edges rounded whose middle is chosen.
pub fn round(shapes: &mut Shapes, body: &Body, radius: f64, choose: impl Fn(Vec3) -> bool) -> Result<Body> {
    let faces = topology(shapes, body)?;
    let middle = |curve: &Segment| curve.curve.point((curve.start + curve.end) / 2.0);
    let edges = (0..).zip(&faces.edges).filter(|(_, edge)| choose(middle(&edge.curve)));
    let edges = edges.map(|(number, _)| number).collect();
    fillet(shapes, body, &faces, &[Rounding { edges, radius: Radius::Constant(radius), smooth: false }], true)
}

/// A rectangle of the plan: its low corner and its high one.
pub type Plan = ((f64, f64), (f64, f64));

/// A straight edge of the plan with the direction away from it: a wall that furniture stands at, or a side of the house.
#[derive(Clone, Copy, Debug)]
pub struct Side {
    /// Where it begins.
    pub at: (f64, f64),
    /// Its direction, along x or y.
    pub along: (f64, f64),
    /// The direction away from it.
    pub out: (f64, f64),
}

impl Side {
    /// The rectangle between two places along the edge and two distances from it.
    pub fn area(&self, (u0, u1): (f64, f64), (n0, n1): (f64, f64)) -> Plan {
        let (a, b) = (self.point(u0, n0), self.point(u1, n1));
        ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)))
    }

    /// A point so far along the edge and so far from it.
    pub fn point(&self, u: f64, n: f64) -> (f64, f64) {
        (self.at.0 + self.along.0 * u + self.out.0 * n, self.at.1 + self.along.1 * u + self.out.1 * n)
    }

    /// The same with a height.
    pub fn over(&self, u: f64, n: f64, z: f64) -> Vec3 {
        let (x, y) = self.point(u, n);
        Vec3::new(x, y, z)
    }

    /// Whether it runs along x.
    pub fn is_level(&self) -> bool {
        self.along.1 == 0.0
    }
}

/// Numbers that look like chance and are the same in every run.
#[derive(Clone, Debug)]
pub struct Chance(pub u64);

impl Chance {
    /// A number between two others.
    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        low + (high - low) * ((self.0 >> 40) as f64 / (1u64 << 24) as f64)
    }
}
