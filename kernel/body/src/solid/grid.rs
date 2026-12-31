// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Gives a cylinder or a cone the same facets in all bodies of an operation.
//!
//! Two bodies can follow one round surface with facets that begin at different angles: an arc of one of them ends
//! where the other has no line, or they were made with facets of different sizes. Their facets then lie up to a few
//! thousandths of a millimetre apart, cross each other, and leave slivers. So before the operation every body gets the
//! lines of all of them. A line runs on the surface along its axis; between two neighbouring lines there is one flat
//! facet, and the points of all bodies are put on it.
//!
//! A body can also touch a round surface that it does not have: the edges of a block end in the rounded corner of
//! another one. Where such an edge runs along the surface, the surface gets a line as well. So it does where another
//! surface touches it, see `beside`, or has a circle in common with it, see `ring`; and balls that go into a wall get
//! corners there, see `cap`. Balls and rings that touch another curved face are done last, see `kiss`.

use super::beside::{Beside, exchange};
use super::bounds::{Bounds, Tree};
use super::cap::sink;
use super::kiss::kiss;
use super::poles;
use super::refine::refine;
use super::rim::match_rims;
use super::ring::{self, Ring};
use super::shape::NONE;
use super::walls::{neighbours, walls};
use crate::Mesh;
use geom::{Frame, Surface};
use num::{Vec2, Vec3};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{PI, TAU};

/// A cylinder or a cone with the angles of its lines, from 0 to a full turn.
pub struct Grid {
    pub surface: u32,
    pub frame: Frame,
    /// At height 0 of the frame.
    radius: f64,
    /// What the radius gains per height.
    slope: f64,
    pub angles: Vec<f64>,
    /// The widest facet of the bodies, as an angle, and how far a facet comes from the exact surface at most.
    pub widest: f64,
    pub reach: f64,
    pub tolerance: f64,
}

/// Where a point is around the axis: 2 i on line i, 2 i + 1 between line i and the next one.
pub type Place = i64;

/// All lines of a cone run through its tip.
pub const TIP: Place = Place::MAX;

/// Points in the axes of the grid's frame are called `local` here.
impl Grid {
    pub fn new(surface: u32, surfaces: &[Surface], tolerance: f64) -> Option<Grid> {
        let (frame, radius, slope) = match surfaces[surface as usize] {
            Surface::Cylinder { frame, radius } => (frame, radius, 0.0),
            Surface::Cone { frame, radius, half_angle } => (frame, radius, half_angle.tan()),
            _ => return None,
        };
        Some(Grid { surface, frame, radius, slope, angles: Vec::new(), widest: 0.0, reach: 0.0, tolerance })
    }

    /// Adds a line unless there is one already.
    pub fn insert(&mut self, angle: f64) -> bool {
        let near = 2.0 * self.tolerance / self.radius.abs().max(self.tolerance);
        let is_new = !self.angles.iter().any(|&line| way(line, angle).abs() <= near);
        if is_new {
            let place = self.angles.partition_point(|&line| line < angle);
            self.angles.insert(place, angle);
        }
        is_new
    }

    pub fn radius_at(&self, height: f64) -> f64 {
        (self.radius + height * self.slope).abs()
    }

    pub fn angle(&self, local: Vec3) -> f64 {
        // Behind the tip of a cone a line goes on at the other side of the axis.
        let sign = if self.radius + local.z * self.slope < 0.0 { -1.0 } else { 1.0 };
        (sign * local.y).atan2(sign * local.x).rem_euclid(TAU)
    }

    /// Is the point so near to the axis that its angle means nothing?
    pub fn is_tip(&self, local: Vec3) -> bool {
        local.x.hypot(local.y) <= 2.0 * self.tolerance
    }

    /// From one point to another around the axis, the short way. To the tip of a cone and from there it is 0.
    fn way(&self, from: Vec3, to: Vec3) -> f64 {
        if self.is_tip(from) || self.is_tip(to) { 0.0 } else { way(self.angle(from), self.angle(to)) }
    }

    /// From the exact surface outwards, square to the axis.
    pub fn off(&self, local: Vec3) -> f64 {
        local.x.hypot(local.y) - self.radius_at(local.z)
    }

    /// The point of the exact surface at an angle and a height.
    pub fn on(&self, angle: f64, height: f64) -> Vec3 {
        let radius = self.radius + height * self.slope;
        Vec3::new(radius * angle.cos(), radius * angle.sin(), height)
    }

    /// How many places there are in a full turn.
    pub fn turn(&self) -> i64 {
        2 * self.angles.len() as i64
    }

    pub fn place(&self, local: Vec3) -> Place {
        let angle = self.angle(local);
        let count = self.angles.len();
        let after = self.angles.partition_point(|&line| line < angle);
        let (before, after) = ((after + count - 1) % count, after % count);
        let distance = |line: usize| way(self.angles[line], angle).abs() * self.radius_at(local.z);
        let nearest = if distance(before) <= distance(after) { before } else { after };
        if distance(nearest) <= 2.0 * self.tolerance { 2 * nearest as i64 } else { 2 * before as i64 + 1 }
    }

    /// How many places it is from one point to another, the short way round.
    pub fn steps(&self, from: Vec3, to: Vec3) -> i64 {
        if self.is_tip(from) || self.is_tip(to) {
            return 0;
        }
        let forward = (self.place(to) - self.place(from)).rem_euclid(self.turn());
        let way = self.way(from, to);
        // Two points on the same line can seem to be in the wrong order.
        let same = way.abs() * self.radius_at(from.z).max(self.radius_at(to.z)) <= 4.0 * self.tolerance;
        let is_forward = if same { 2 * forward <= self.turn() } else { way > 0.0 };
        if is_forward || forward == 0 { forward } else { forward - self.turn() }
    }

    pub fn line(&self, place: Place) -> f64 {
        self.angles[(place.rem_euclid(self.turn()) / 2) as usize]
    }

    /// A point and the outer normal of the facet between two lines.
    fn facet(&self, place: Place) -> Option<(Vec3, Vec3)> {
        let (from, to) = (self.line(place - 1), self.line(place + 1));
        // Two heights where the radius is not 0.
        let heights = if self.slope == 0.0 { [0.0, 1.0] } else { [1.0, 2.0].map(|r| (r - self.radius) / self.slope) };
        let [a, b] = heights.map(|height| self.on(from, height));
        let normal = (self.on(to, heights[1]) - b).cross(b - a).unit()?;
        Some((a, if normal.x * a.x + normal.y * a.y < 0.0 { -normal } else { normal }))
    }

    /// The point nearby that lies on the line or facet of this place and still on the other faces a point belongs to.
    /// `None` if there is none.
    pub fn target(&self, local: Vec3, place: Place, others: &[Vec3]) -> Option<Vec3> {
        let found = if place % 2 == 0 {
            let on = self.on(self.line(place), local.z);
            let along = self.on(self.line(place), local.z + 1.0) - on;
            match others {
                [] => on,
                [other] => on + along * (other.dot(local - on) / sure(other.dot(along), along.length())?),
                _ => return None,
            }
        } else {
            let (start, normal) = self.facet(place)?;
            let way = match others {
                [] => Vec3::new(local.x, local.y, 0.0).unit()?,
                [other] => normal - *other * normal.dot(*other),
                [a, b] => a.cross(*b).unit()?,
                _ => return None,
            };
            local + way * (normal.dot(start - local) / sure(way.dot(normal), 1.0)?)
        };
        let same = self.place(found) == place.rem_euclid(self.turn());
        if same && (found - local).length() <= 20.0 * self.reach { Some(found) } else { None }
    }

    /// How far a point is from the line or facet of its place.
    pub fn gap(&self, local: Vec3) -> f64 {
        let place = self.place(local);
        if place % 2 == 0 {
            self.off(local).abs()
        } else {
            self.facet(place).map_or(0.0, |(start, normal)| normal.dot(local - start).abs())
        }
    }

    /// The normal of a triangle on the surface as its corners go round the axis; right also for very thin triangles.
    pub fn front(&self, t: [Vec3; 3]) -> Option<Vec3> {
        let first = (0..3).find(|&k| !self.is_tip(t[k]))?;
        let t = [0, 1, 2].map(|k| t[(first + k) % 3]);
        let angle = self.angle(t[0]);
        let flat = t.map(|p| Vec2::new(self.way(t[0], p) * self.radius_at(p.z), p.z));
        let area = (flat[1] - flat[0]).cross(flat[2] - flat[0]);
        let middle = angle + (flat[1].x + flat[2].x) / 3.0 / self.radius_at(t[0].z);
        let out = Vec3::new(middle.cos(), middle.sin(), -self.slope).unit()?;
        let sign = if self.radius + t[0].z * self.slope < 0.0 { -1.0 } else { 1.0 };
        if area == 0.0 || !area.is_finite() { None } else { Some(out * (area.signum() * sign)) }
    }
}

/// Do two surfaces go round the same axis?
pub fn have_one_axis(one: &Grid, other: &Grid) -> bool {
    let away = other.frame.origin - one.frame.origin;
    let aside = away - one.frame.z * away.dot(one.frame.z);
    one.frame.z.cross(other.frame.z).length() <= 1e-9 && aside.length() <= 2.0 * one.tolerance
}

/// From one angle to another, the short way: between minus and plus half a turn.
pub fn way(from: f64, to: f64) -> f64 {
    let way = to - from;
    if way > PI {
        way - TAU
    } else if way <= -PI {
        way + TAU
    } else {
        way
    }
}

/// A divisor, unless it is so small that the result would run away.
fn sure(value: f64, size: f64) -> Option<f64> {
    if value.abs() > 0.05 * size { Some(value) } else { None }
}

/// A round surface of a body that other bodies have in the same place or touch with an edge, and where they do.
struct Shared {
    body: usize,
    regions: Vec<Bounds>,
}

/// A round surface, the bodies that have it, and the angles at which edges of other bodies run along it.
struct Group {
    surface: u32,
    shared: Vec<Shared>,
    touching: Vec<Mark>,
}

/// For one body: the grid of each of its shared surfaces, and the regions in which it counts.
pub type Own = BTreeMap<u32, (usize, Vec<Bounds>)>;

/// The bodies with common facets on their common round surfaces. `None` for a body that stays as it is.
pub fn share(surfaces: &[Surface], bodies: &[&Mesh], tolerance: f64) -> Vec<Option<Mesh>> {
    let turned = poles::turned(surfaces, bodies, tolerance);
    let bodies: Vec<&Mesh> = turned.iter().zip(bodies).map(|(turned, body)| turned.as_ref().unwrap_or(body)).collect();
    let made = share_turned(surfaces, &bodies, tolerance);
    made.into_iter().zip(turned).map(|(made, turned)| made.or(turned)).collect()
}

fn share_turned(surfaces: &[Surface], bodies: &[&Mesh], tolerance: f64) -> Vec<Option<Mesh>> {
    let walls = walls(surfaces, bodies);
    let pairs = neighbours(&walls, tolerance);
    let besides: Vec<Beside> =
        pairs.iter().filter_map(|&[a, b]| Beside::new(&walls[a], &walls[b], tolerance)).collect();
    let rings: Vec<Ring> =
        pairs.iter().filter_map(|&[a, b]| Ring::new(surfaces, &walls[a], &walls[b], tolerance)).collect();
    let owners = owners(surfaces, bodies, tolerance);
    let along = touches(bodies, &owners, tolerance);
    // Surfaces that only touch get common lines if their facets cross with the lines that they have without it. New lines
    // can bring another pair out of order.
    let mut used: Vec<bool> = besides.iter().map(Beside::crosses).collect();
    let on_rim: Vec<Vec<bool>> = bodies.iter().map(|body| on_rim(body, surfaces)).collect();
    let (grids, own) = loop {
        let chosen = besides.iter().zip(&used).filter(|(_, used)| **used).map(|(beside, _)| beside).collect::<Vec<_>>();
        let groups = common(&owners, &along, &chosen, &rings);
        let (grids, own) = lines(surfaces, bodies, groups, &chosen, &rings, &on_rim, tolerance);
        let mut done = true;
        for (beside, used) in besides.iter().zip(&mut used) {
            if !*used && !beside.is_in_order(&grids) {
                (*used, done) = (true, false);
            }
        }
        if done {
            break (grids, own);
        }
    };
    let refined = |(body, own): (&&Mesh, &Own)| {
        if own.is_empty() { None } else { refine(body, surfaces, &grids, own, Vec::new(), tolerance) }
    };
    let mut made: Vec<Option<Mesh>> = bodies.iter().zip(&own).map(refined).collect();
    sink(bodies, &mut made, &walls, &pairs, tolerance);
    kiss(bodies, &mut made, &walls, &pairs, tolerance);
    match_rims(surfaces, bodies, &mut made, tolerance);
    made
}

/// A body with a round surface, and the box of its triangles there. The grid has no lines yet; its reach is how far
/// the facets are from the exact surface.
struct Owner {
    body: usize,
    bounds: Bounds,
    grid: Grid,
}

/// The lines of the common surfaces, in the order of the surfaces, and for each body those that it has.
fn lines(
    surfaces: &[Surface],
    bodies: &[&Mesh],
    groups: Vec<Group>,
    besides: &[&Beside],
    rings: &[Ring],
    on_rim: &[Vec<bool>],
    tolerance: f64,
) -> (Vec<Grid>, Vec<Own>) {
    let (mut found, mut places) = (Vec::new(), Vec::new());
    for Group { surface, shared: group, touching } in groups {
        let Some(mut grid) = Grid::new(surface, surfaces, tolerance) else {
            continue;
        };
        let mut marks = touching;
        for shared in &group {
            mark(&mut grid, bodies[shared.body], &shared.regions, &on_rim[shared.body], &mut marks);
        }
        if rings.iter().any(|ring| ring.surfaces.contains(&surface)) {
            for shared in &group {
                ring::mark_cut_facets(&grid, bodies[shared.body], &shared.regions, &mut marks);
            }
        }
        settle(&mut grid, marks);
        found.push(grid);
        places.push(group);
    }
    ring::exchange(&mut found, rings);
    let mut grids: Vec<Grid> = Vec::new();
    let mut own = vec![Own::new(); bodies.len()];
    for (grid, group) in found.into_iter().zip(places).filter(|(grid, _)| grid.angles.len() > 1) {
        for shared in group {
            own[shared.body].insert(grid.surface, (grids.len(), shared.regions));
        }
        grids.push(grid);
    }
    exchange(&mut grids, besides);
    ring::exchange(&mut grids, rings);
    // A round surface that is not much wider than the tolerance can have lost all its lines, and keeps its facets
    for own in &mut own {
        own.retain(|_, (number, _)| grids[*number].angles.len() > 1);
    }
    (grids, own)
}

/// The bodies that have each round surface.
fn owners(surfaces: &[Surface], bodies: &[&Mesh], tolerance: f64) -> BTreeMap<u32, Vec<Owner>> {
    let mut owners: BTreeMap<u32, Vec<Owner>> = BTreeMap::new();
    let mut place = vec![NONE; surfaces.len()];
    for (i, body) in bodies.iter().enumerate() {
        let mut found: Vec<Owner> = Vec::new();
        for (t, &surface) in body.triangles.iter().zip(&body.surfaces) {
            if surface as usize >= surfaces.len() || t.iter().any(|&corner| corner as usize >= body.points.len()) {
                continue;
            }
            let slot = &mut place[surface as usize];
            if *slot == NONE {
                let Some(grid) = Grid::new(surface, surfaces, tolerance) else {
                    continue;
                };
                *slot = found.len() as u32;
                found.push(Owner { body: i, bounds: Bounds::NOTHING, grid });
            }
            let owner = &mut found[*slot as usize];
            let corners = t.map(|corner| body.points[corner as usize]);
            for k in 0..3 {
                owner.bounds.add(corners[k]);
                let middle = (corners[k] + corners[(k + 1) % 3]) / 2.0;
                owner.grid.reach = owner.grid.reach.max(owner.grid.off(owner.grid.frame.local(middle)).abs());
            }
        }
        for mut owner in found {
            place[owner.grid.surface as usize] = NONE;
            owner.bounds = owner.bounds.grown(4.0 * tolerance);
            owners.entry(owner.grid.surface).or_default().push(owner);
        }
    }
    owners
}

/// The round surfaces that a body has where another one has them too, runs along them with an edge or touches them.
fn common(owners: &BTreeMap<u32, Vec<Owner>>, along: &Along, besides: &[&Beside], rings: &[Ring]) -> Vec<Group> {
    let mut along = along.clone();
    for ring in rings {
        for i in 0..2 {
            let (_, places) = along.entry(ring.surfaces[i]).or_default();
            places.push((ring.bodies[1 - i], ring.region));
        }
    }
    for beside in besides {
        for i in 0..2 {
            let (angles, places) = along.entry(beside.surfaces[i]).or_default();
            angles.extend(beside.lines[i].iter().map(|&angle| (angle, true, 0.0)));
            places.push((beside.bodies[1 - i], beside.region));
        }
    }
    let mut groups = Vec::new();
    for (&surface, owners) in owners {
        let (touching, places) = along.get(&surface).map_or((&[][..], &[][..]), |found| (&found.0, &found.1));
        let mut shared = Vec::new();
        for own in owners {
            let others = owners.iter().map(|other| (other.body, other.bounds)).chain(places.iter().copied());
            let near = others.filter(|(other, bounds)| *other != own.body && bounds.meets(&own.bounds));
            let regions: Vec<Bounds> = near.map(|(_, bounds)| bounds).collect();
            if !regions.is_empty() {
                shared.push(Shared { body: own.body, regions });
            }
        }
        if !shared.is_empty() {
            groups.push(Group { surface, shared, touching: touching.to_vec() });
        }
    }
    groups
}

/// For a round surface: the angles at which edges of bodies run along it that do not have it there, and for each such
/// body where they do.
type Along = BTreeMap<u32, (Vec<Mark>, Vec<(usize, Bounds)>)>;

fn touches(bodies: &[&Mesh], owners: &BTreeMap<u32, Vec<Owner>>, tolerance: f64) -> Along {
    let owners: Vec<&Owner> = owners.values().flatten().collect();
    // The exact surface can be outside of the box of its facets, but not farther than their reach.
    let item = |(i, owner): (usize, &&Owner)| (i as u32, owner.bounds.grown(owner.grid.reach));
    let tree = Tree::new(owners.iter().enumerate().map(item).collect());
    let mut along = Along::new();
    let mut found = Vec::new();
    for (i, body) in bodies.iter().enumerate() {
        // The points that lie on a round surface of another body: the point, the place, and the point in its frame.
        let mut on: Vec<(u32, u32, Vec3)> = Vec::new();
        let mut first = vec![0u32; body.points.len() + 1];
        for (corner, &p) in body.points.iter().enumerate() {
            found.clear();
            tree.find(&Bounds { low: p, high: p }, &mut found);
            found.sort_unstable();
            for &place in &found {
                let Owner { body: owner, grid, .. } = owners[place as usize];
                let local = grid.frame.local(p);
                if *owner != i && grid.off(local).abs() <= 2.0 * tolerance {
                    on.push((corner as u32, place, local));
                }
            }
            first[corner + 1] = on.len() as u32;
        }
        if on.is_empty() {
            continue;
        }
        let of = |corner: u32| match (first.get(corner as usize), first.get(corner as usize + 1)) {
            (Some(&start), Some(&end)) => &on[start as usize..end as usize],
            _ => &[],
        };
        for t in &body.triangles {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                // Each edge has a triangle on either side, one of which runs along it upwards.
                if a >= b || of(a).is_empty() {
                    continue;
                }
                for &(_, place, from) in of(a) {
                    let Some(&(_, _, to)) = of(b).iter().find(|end| end.1 == place) else {
                        continue;
                    };
                    let grid = &owners[place as usize].grid;
                    let radius = grid.radius_at(from.z).max(grid.radius_at(to.z));
                    if from.z == to.z || grid.way(from, to).abs() * radius > 2.0 * tolerance {
                        continue;
                    }
                    let ends = [a, b].map(|corner| body.points[corner as usize]);
                    let bounds = Bounds::of(&ends).grown(grid.reach + 4.0 * tolerance);
                    let (angles, places) = along.entry(grid.surface).or_default();
                    // The end farther from the tip of a cone knows the angle better.
                    let end = if grid.radius_at(from.z) < grid.radius_at(to.z) { to } else { from };
                    angles.push((grid.angle(end), true, 2.0 * tolerance / radius));
                    match places.last_mut() {
                        Some((body, all)) if *body == i => {
                            all.add(bounds.low);
                            all.add(bounds.high);
                        }
                        _ => places.push((i, bounds)),
                    }
                }
            }
        }
    }
    along
}

pub fn takes_part(mesh: &Mesh, triangle: usize, regions: &[Bounds]) -> bool {
    let bounds = Bounds::of(&mesh.triangles[triangle].map(|i| mesh.points[i as usize]));
    regions.iter().any(|region| region.meets(&bounds))
}

/// An angle at which a body has a point on the exact surface, whether an edge runs along the surface there, and how much
/// the angle can be wrong.
pub type Mark = (f64, bool, f64);

pub fn mark(grid: &mut Grid, mesh: &Mesh, regions: &[Bounds], on_rim: &[bool], marks: &mut Vec<Mark>) {
    for (i, t) in mesh.triangles.iter().enumerate() {
        if mesh.surfaces[i] != grid.surface || !takes_part(mesh, i, regions) {
            continue;
        }
        let local = t.map(|corner| grid.frame.local(mesh.points[corner as usize]));
        let exact = local.map(|p| grid.off(p).abs() <= 2.0 * grid.tolerance);
        for k in 0..3 {
            let j = (k + 1) % 3;
            let radius = grid.radius_at(local[k].z).max(grid.radius_at(local[j].z));
            let way = grid.way(local[k], local[j]).abs();
            let line = exact[k] && exact[j] && way * radius <= 2.0 * grid.tolerance && local[k].z != local[j].z;
            // Where another round surface goes on from an edge around the axis, that has a corner there, too.
            let is_around = (local[k].z - local[j].z).abs() <= 2.0 * grid.tolerance;
            let line = line || is_around && [k, j].iter().all(|&end| exact[end] && on_rim[t[end] as usize]);
            for end in [k, j] {
                if exact[end] && !grid.is_tip(local[end]) {
                    let near = 2.0 * grid.tolerance / grid.radius_at(local[end].z);
                    marks.push((grid.angle(local[end]), line, near));
                }
            }
            if way < 2.0 {
                grid.widest = grid.widest.max(way);
                grid.reach = grid.reach.max(radius * (1.0 - (way / 2.0).cos()));
            }
        }
    }
}

/// The points of a body at which two round surfaces meet.
pub fn on_rim(mesh: &Mesh, surfaces: &[Surface]) -> Vec<bool> {
    let is_flat = |number: u32| matches!(surfaces.get(number as usize), None | Some(Surface::Plane { .. }));
    let mut first = vec![NONE; mesh.points.len()];
    let mut found = vec![false; mesh.points.len()];
    for (t, &surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        if is_flat(surface) {
            continue;
        }
        for &corner in t {
            let Some(first) = first.get_mut(corner as usize) else { continue };
            found[corner as usize] |= *first != NONE && *first != surface;
            *first = surface;
        }
    }
    found
}

/// Near the tip of a cone a corner tells its angle badly. Where another corner, which knows better, is within what it
/// does not know, it takes the angle of that one.
fn join_near(marks: &mut [Mark]) {
    marks.sort_by(|a, b| a.2.total_cmp(&b.2).then_with(|| a.0.total_cmp(&b.0)));
    let mut known: BTreeSet<u64> = BTreeSet::new();
    for mark in marks {
        // The bits of numbers that are not below 0 have the order of the numbers.
        let angle = mark.0.rem_euclid(TAU);
        let (low, high) = ((angle - mark.2).max(0.0), angle + mark.2);
        let near = known.range(low.to_bits()..=high.to_bits()).map(|bits| f64::from_bits(*bits));
        let nearest = near.min_by(|a, b| (a - angle).abs().total_cmp(&(b - angle).abs()));
        match nearest {
            Some(nearest) => mark.0 = nearest,
            None => {
                known.insert(angle.to_bits());
            }
        }
    }
}

/// Chooses the lines: every angle at which an edge runs along the surface, and others only where a facet would become
/// wider than they are now.
pub fn settle(grid: &mut Grid, mut marks: Vec<Mark>) {
    join_near(&mut marks);
    marks.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| b.1.cmp(&a.1)));
    let near = 2.0 * grid.tolerance / grid.radius.abs().max(grid.tolerance);
    let widest = grid.widest + near;
    let start = marks.iter().position(|mark| mark.1).unwrap_or(0);
    let Some(&(first, ..)) = marks.get(start) else {
        return;
    };
    let mut last = first;
    let mut lines = vec![first];
    let mut between = None;
    for i in start + 1..=start + marks.len() {
        let (angle, line, _) = marks[i % marks.len()];
        let angle = if i < marks.len() { angle } else { angle + TAU };
        if let Some(other) = between
            && angle - last > widest
            && angle - other > near
        {
            lines.push(other);
            (last, between) = (other, None);
        }
        if i < start + marks.len() && angle - last > near && first + TAU - angle > near {
            if line {
                lines.push(angle);
                (last, between) = (angle, None);
            } else {
                between = Some(angle);
            }
        }
    }
    grid.angles = lines.into_iter().map(|angle| angle.rem_euclid(TAU)).collect();
    grid.angles.sort_by(f64::total_cmp);
}
