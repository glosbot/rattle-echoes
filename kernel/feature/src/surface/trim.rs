// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surface bodies divided by planes, bodies and sketches, and the pieces that are kept.
//!
//! Each face of the sheet is crossed with each face of the cutters, which gives curves on it, and `divide` cuts it along
//! them. Pieces of neighbouring faces hang together where they share an edge of the sheet and no curve runs along it.

use super::divide::{Region, Source, divide};
use super::parts::{Part, part, walks};
use super::stitch::{joined, place};
use crate::checks::finite;
use crate::{Extrude, extrude};
use body::measure::{Bounds, Patch, Place, Thing, Tree, bounds, exact_place};
use body::{Body, Mesh, Shapes, Topology, topology};
use geom::crossing::{Area, Borders, Touch, surfaces};
use geom::{Frame, Segment, Surface};
use num::{Error, Result, Vec3};
use sketch::Border;
use std::ops::Range;

/// How far apart ends may lie that belong together, in millimetres: more than `area2d` moves an end.
pub(super) const CLOSE: f64 = 1e-4;
/// How exactly a curve follows the crossing of two surfaces, in millimetres.
const EXACT: f64 = 1e-6;
/// What is this close to a cutter lies on it, in millimetres.
const ON: f64 = 1e-5;
/// So many places of a piece are asked on which side they are.
const LOOKS: usize = 40;
/// The sine of the angle between a face and a plane from which on the border says on which side the face goes on.
const STEEP: f64 = 0.05;

/// What divides a surface body.
#[derive(Clone, Copy, Debug)]
pub enum Cutter<'a> {
    /// The endless x-y plane of a frame. Its front is where z points.
    Plane(&'a Frame),
    /// A solid cuts with its skin, a surface body with its faces.
    Body(&'a Body),
    /// Curves in the x-y plane of a frame, thrown along z in both directions. Each chain cuts by itself, open or
    /// closed. The front of an open one is on its right, as for the walls that `extrude` makes. When all are closed,
    /// `Back` is what lies in an odd number of them, so that rings and holes work, and `Front` is the rest.
    Sketch {
        /// Where the plane is.
        place: &'a Frame,
        /// The chains of curves.
        chains: &'a [Border],
    },
}

/// Where a piece lies, seen from one cutter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lies {
    /// Where the plane, or the faces of the surface body, look.
    Front,
    /// On the other side.
    Back,
    /// In the solid.
    Inside,
    /// Out of the solid.
    Outside,
    /// In the plane, or on the skin of the body.
    On,
    /// The cutter has no two sides for this piece: it reaches around its end.
    Around,
}

/// A piece of a divided surface body.
#[derive(Clone, Debug)]
pub struct Piece {
    /// The piece hangs together and looks to where the whole one did.
    pub body: Body,
    /// Where it lies, for each cutter.
    pub lies: Vec<Lies>,
}

/// What is left after trimming.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Keep<'a> {
    /// What lies in front of every plane, surface body and sketch, and outside of every solid.
    Front,
    /// What lies behind every plane, surface body and sketch, and inside of every solid.
    Back,
    /// What lies in one of the solids or on its skin.
    Inside,
    /// What lies outside of all solids.
    Outside,
    /// The pieces nearest to these points.
    At(&'a [Vec3]),
    /// All but the pieces nearest to these points.
    Without(&'a [Vec3]),
}

/// Divides a surface body into the pieces between its borders and the cutters, which work together. They come in the
/// order of the faces of the sheet. A cutter that ends inside of the sheet divides it only as far as others go on; one
/// that misses it or only touches it divides nothing.
///
/// Refused: a solid as the sheet. Missing: surfaces that nearly touch, where it cannot be told whether they cross.
pub fn divided(shapes: &mut Shapes, sheet: &Body, cutters: &[Cutter]) -> Result<Vec<Piece>> {
    Ok(pieces(shapes, sheet, cutters)?.0)
}

/// Divides a surface body and keeps some of the pieces. Pieces that are kept side by side stay one, without an edge
/// between them. What comes out can be in several parts or empty.
///
/// Refused: a solid as the sheet, a side to keep of a cutter that ends inside of the sheet or has no such side, no point
/// for a choice by points.
pub fn trim(shapes: &mut Shapes, sheet: &Body, cutters: &[Cutter], keep: &Keep) -> Result<Body> {
    let all = found(shapes, sheet, cutters)?;
    if matches!(keep, Keep::Inside | Keep::Outside) && !cutters.iter().any(is_solid) {
        return Err(Error::refused("trim: only a solid has an inside, and there is none among the cutters"));
    }
    let wanted = wanted(shapes, &all, cutters, keep)?;
    if wanted.iter().all(|own| *own) {
        return Ok(sheet.clone());
    }
    let mut parts = Vec::new();
    for (wanted, own) in wanted.iter().zip(&all.groups) {
        if *wanted {
            parts.extend(own.iter().copied());
        }
    }
    parts.sort_unstable();
    let mut mesh = Mesh::default();
    if !parts.is_empty() {
        // A piece of one face alone has its triangles already
        if let [region] = parts[..] {
            return all.regions[region].made(shapes);
        }
        let parts: Vec<Part> = parts.into_iter().map(|region| all.regions[region].region.part.clone()).collect();
        for body in joined(shapes, &parts, CLOSE, false)?.bodies {
            let first = mesh.points.len() as u32;
            mesh.points.extend(body.mesh.points);
            mesh.triangles.extend(body.mesh.triangles.into_iter().map(|t| t.map(|corner| corner + first)));
            mesh.surfaces.extend(body.mesh.surfaces);
        }
    }
    Ok(Body { mesh, solid: false })
}

fn is_solid(cutter: &Cutter) -> bool {
    matches!(cutter, Cutter::Body(body) if body.solid)
}

/// The pieces, and a place where a cutter ends inside of the sheet.
pub(crate) fn pieces(shapes: &mut Shapes, sheet: &Body, cutters: &[Cutter]) -> Result<(Vec<Piece>, Option<Vec3>)> {
    let all = found(shapes, sheet, cutters)?;
    if all.groups.len() == 1 && all.whole {
        let lies = all.lies(&all.groups[0]);
        return Ok((vec![Piece { body: sheet.clone(), lies }], all.loose));
    }
    let mut result = Vec::with_capacity(all.groups.len());
    for own in &all.groups {
        if let [region] = own[..] {
            result.push(Piece { body: all.regions[region].made(shapes)?, lies: all.lies(own) });
            continue;
        }
        let parts: Vec<Part> = own.iter().map(|region| all.regions[*region].region.part.clone()).collect();
        let mut made = joined(shapes, &parts, CLOSE, false)?;
        let (Some(body), true) = (made.bodies.pop(), made.bodies.is_empty()) else {
            return Err(Error::broken("trim: a piece of the sheet falls apart"));
        };
        result.push(Piece { body, lies: all.lies(own) });
    }
    Ok((result, all.loose))
}

/// Which pieces are to be kept.
fn wanted(shapes: &mut Shapes, all: &Found, cutters: &[Cutter], keep: &Keep) -> Result<Vec<bool>> {
    let lies: Vec<Vec<Lies>> = all.groups.iter().map(|own| all.lies(own)).collect();
    let side = |test: &dyn Fn(&[Lies]) -> bool| -> Result<Vec<bool>> {
        if let Some(p) = all.loose {
            return Err(Error::refused(format!("trim: a cutter ends inside of the sheet at {}", place(p))));
        }
        if lies.iter().flatten().any(|own| *own == Lies::Around) {
            return Err(Error::refused("trim: a cutter does not part the sheet into two sides; choose by points"));
        }
        Ok(lies.iter().map(|own| test(own)).collect())
    };
    let is_front = |own: &Lies| matches!(own, Lies::Front | Lies::Outside);
    let is_back = |own: &Lies| matches!(own, Lies::Back | Lies::Inside | Lies::On);
    match keep {
        Keep::Front => side(&|own| own.iter().all(is_front)),
        Keep::Back => side(&|own| own.iter().all(is_back)),
        Keep::Inside => side(&|own| own.iter().zip(cutters).any(|(own, cutter)| is_solid(cutter) && is_back(own))),
        Keep::Outside => side(&|own| own.iter().zip(cutters).all(|(own, cutter)| !is_solid(cutter) || is_front(own))),
        Keep::At(points) | Keep::Without(points) => {
            if points.is_empty() || !points.iter().all(|p| finite(*p)) {
                return Err(Error::refused("trim: there is no point to choose a piece by"));
            }
            let trees =
                all.regions.iter().map(|own| Tree::new(&own.made(shapes)?.mesh)).collect::<Result<Vec<Tree>>>()?;
            let mut near = vec![false; all.groups.len()];
            for p in *points {
                let far =
                    |own: &Vec<usize>| own.iter().map(|i| trees[*i].nearest(*p).distance).fold(f64::INFINITY, f64::min);
                let far: Vec<f64> = all.groups.iter().map(far).collect();
                let best = (0..far.len()).min_by(|a, b| far[*a].total_cmp(&far[*b]));
                let Some(best) = best else { return Err(Error::refused("trim: the sheet is empty")) };
                let as_near = (0..far.len()).filter(|i| *i != best && far[*i] - far[best] < 1e-6).count();
                if as_near > 0 {
                    let text = format!("trim: the point {} is as near to one piece as to another", place(*p));
                    return Err(Error::refused(text));
                }
                near[best] = true;
            }
            Ok(near.into_iter().map(|near| near == matches!(keep, Keep::At(_))).collect())
        }
    }
}

/// A piece of one face.
struct Own {
    face: usize,
    region: Region,
    /// Its triangles, if they were needed already.
    body: Option<Body>,
    lies: Vec<Lies>,
}

impl Own {
    fn made(&self, shapes: &mut Shapes) -> Result<Body> {
        match &self.body {
            Some(body) => Ok(body.clone()),
            None => alone(shapes, &self.region),
        }
    }
}

/// The triangles of a piece of one face.
fn alone(shapes: &mut Shapes, region: &Region) -> Result<Body> {
    let made = joined(shapes, std::slice::from_ref(&region.part), CLOSE, false)?;
    made.bodies.into_iter().next().ok_or_else(|| Error::broken("trim: a piece of a face without triangles"))
}

/// The sheet, divided.
struct Found {
    regions: Vec<Own>,
    /// The regions of each piece that hangs together.
    groups: Vec<Vec<usize>>,
    /// No face was divided.
    whole: bool,
    /// Where a cutter ends inside of the sheet.
    loose: Option<Vec3>,
    cutters: usize,
}

impl Found {
    /// Where a piece lies: where its regions do that lie on one side.
    fn lies(&self, own: &[usize]) -> Vec<Lies> {
        let one = |cutter: usize| {
            let mut result = Lies::On;
            for region in own {
                match (result, self.regions[*region].lies[cutter]) {
                    (_, Lies::On) => {}
                    (Lies::On, other) => result = other,
                    (known, other) if known != other => return Lies::Around,
                    _ => {}
                }
            }
            result
        };
        (0..self.cutters).map(one).collect()
    }
}

/// A cutter, ready for questions.
enum Tool {
    Plane(Frame),
    Skin(Box<Skin>),
}

/// The faces of a body, ready for questions.
struct Skin {
    body: Body,
    topology: Topology,
    tree: Tree,
    /// The box around each face.
    boxes: Vec<Bounds>,
    sides: Sides,
}

fn tool(shapes: &mut Shapes, cutter: &Cutter, around: &Bounds) -> Result<Vec<Tool>> {
    let skin = |shapes: &Shapes, body: Body| -> Result<Tool> {
        let topology = topology(shapes, &body)?;
        let of = |face: &body::Face| {
            let points = face.triangles.iter().flat_map(|t| body.mesh.triangles[*t as usize]);
            around_all(points.map(|i| body.mesh.points[i as usize]))
        };
        let boxes = topology.faces.iter().map(of).collect();
        let (tree, sides) = (Tree::new(&body.mesh)?, Sides::new(&body.mesh));
        Ok(Tool::Skin(Box::new(Skin { body, topology, tree, boxes, sides })))
    };
    match cutter {
        Cutter::Plane(frame) => {
            if !(finite(frame.origin) && (frame.z.length() - 1.0).abs() < 1e-9) {
                return Err(Error::argument("trim: a plane needs a normal of length 1"));
            }
            Ok(vec![Tool::Plane(**frame)])
        }
        Cutter::Body(body) => {
            if body.mesh.triangles.is_empty() {
                return Err(Error::refused("trim: a cutter is empty"));
            }
            Ok(vec![skin(shapes, (*body).clone())?])
        }
        Cutter::Sketch { place, chains } => {
            // As high as the sheet, and a little more
            let corner = |i: usize| {
                let pick = |bit: usize, low: f64, high: f64| if i >> bit & 1 == 0 { low } else { high };
                let (a, b) = (around.min, around.max);
                place.local(Vec3::new(pick(0, a.x, b.x), pick(1, a.y, b.y), pick(2, a.z, b.z))).z
            };
            let heights: Vec<f64> = (0..8).map(corner).collect();
            let low = heights.iter().copied().fold(f64::INFINITY, f64::min) - 1.0;
            let high = heights.iter().copied().fold(f64::NEG_INFINITY, f64::max) + 1.0;
            let mut tools = Vec::new();
            for chain in *chains {
                let solid = is_closed(chain);
                let mut chain = chain.clone();
                if solid && turns(&chain) < 0.0 {
                    chain = chain.into_iter().rev().map(|(number, curve)| (number, curve.reversed())).collect();
                }
                let borders = &[chain][..];
                let step = Extrude { place: **place, borders, start: low, end: high, taper: [0.0; 2], solid };
                let wall = extrude(shapes, &step)?;
                tools.push(skin(shapes, wall)?);
            }
            if tools.is_empty() {
                return Err(Error::refused("trim: a sketch without curves"));
            }
            Ok(tools)
        }
    }
}

fn is_closed(chain: &Border) -> bool {
    let ends = chain.first().zip(chain.last());
    ends.is_some_and(|((_, a), (_, b))| (a.start_point() - b.end_point()).length() < ON)
}

/// Twice the area in a closed chain, roughly: above zero when it runs counter-clockwise.
fn turns(chain: &Border) -> f64 {
    let at = |curve: &Segment, i: u32| curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(i) / 32.0);
    let points: Vec<Vec3> = chain.iter().flat_map(|(_, curve)| (0..32).map(move |i| at(curve, i))).collect();
    let next = points.iter().cycle().skip(1);
    points.iter().zip(next).map(|(a, b)| a.x * b.y - a.y * b.x).sum()
}

fn around_all(points: impl Iterator<Item = Vec3>) -> Bounds {
    let far = f64::INFINITY;
    let start = Bounds { min: Vec3::new(far, far, far), max: Vec3::new(-far, -far, -far) };
    points.fold(start, |b, p| Bounds {
        min: Vec3::new(b.min.x.min(p.x), b.min.y.min(p.y), b.min.z.min(p.z)),
        max: Vec3::new(b.max.x.max(p.x), b.max.y.max(p.y), b.max.z.max(p.z)),
    })
}

/// Do two boxes come within a hundredth of a millimetre? Facets lie less than that beside their surface.
fn meet(a: &Bounds, b: &Bounds) -> bool {
    let near = |low: f64, high: f64| low <= high + 0.01;
    near(a.min.x, b.max.x)
        && near(b.min.x, a.max.x)
        && near(a.min.y, b.max.y)
        && near(b.min.y, a.max.y)
        && near(a.min.z, b.max.z)
        && near(b.min.z, a.max.z)
}

fn found(shapes: &mut Shapes, sheet: &Body, cutters: &[Cutter]) -> Result<Found> {
    if sheet.solid {
        return Err(Error::refused("trim: a solid cannot be trimmed; body::cut and feature::split divide solids"));
    }
    if sheet.mesh.triangles.is_empty() {
        return Err(Error::refused("trim: the sheet is empty"));
    }
    let own = topology(shapes, sheet)?;
    let whole = bounds(&sheet.mesh, &Frame::WORLD)?;
    // A sketch with several chains is several tools; `of` says where the ones of each cutter begin
    let (mut tools, mut of) = (Vec::new(), vec![0]);
    for cutter in cutters {
        tools.extend(tool(shapes, cutter, &whole)?);
        of.push(tools.len());
    }
    let mut result = Found { regions: Vec::new(), groups: Vec::new(), whole: true, loose: None, cutters: tools.len() };
    let mut curves: Vec<Vec<Segment>> = Vec::new();
    for face in 0..own.faces.len() {
        let part = part(shapes, sheet, &own, face);
        let corners = own.faces[face].triangles.iter().flat_map(|t| sheet.mesh.triangles[*t as usize]);
        let around = around_all(corners.map(|i| sheet.mesh.points[i as usize]));
        let (mut cuts, mut first) = (Vec::new(), vec![0]);
        for tool in &tools {
            cuts.extend(crossings(shapes, &part, &around, tool)?);
            first.push(cuts.len());
        }
        let regions = if cuts.is_empty() { vec![untouched(&part)] } else { divide(&part, &cuts)? };
        if regions.is_empty() {
            return Err(Error::broken("trim: nothing is left of a face"));
        }
        result.whole &= regions.len() == 1;
        if result.loose.is_none() {
            result.loose = loose_end(&Patch::new(shapes, &sheet.mesh, &own, face)?, &cuts, &regions);
        }
        for region in regions {
            // The triangles of a large piece take long. A piece that is thrown away needs none, as long as its borders
            // tell where it lies
            let known = tools.iter().zip(first.windows(2)).map(|(tool, own)| beside(&region, own[0]..own[1], tool));
            let (body, lies) = match known.collect::<Option<Vec<Lies>>>() {
                Some(lies) => (None, lies),
                None => {
                    let body = alone(shapes, &region)?;
                    let lies = tools.iter().map(|tool| lies(shapes, &body, tool)).collect::<Result<Vec<Lies>>>()?;
                    (Some(body), lies)
                }
            };
            result.regions.push(Own { face, region, body, lies });
        }
        curves.push(cuts);
    }
    result.groups = groups(&own, &result.regions, &curves);
    // One answer for each cutter
    for region in &mut result.regions {
        let one = |(cutter, range): (&Cutter, &[usize])| {
            let own = &region.lies[range[0]..range[1]];
            let Cutter::Sketch { chains, .. } = cutter else { return own[0] };
            if own.contains(&Lies::On) {
                Lies::On
            } else if chains.iter().all(is_closed) {
                let inside = own.iter().filter(|one| **one == Lies::Inside).count();
                if inside % 2 == 1 { Lies::Back } else { Lies::Front }
            } else if own.iter().all(|one| *one == own[0]) {
                own[0]
            } else {
                Lies::Around
            }
        };
        region.lies = cutters.iter().zip(of.windows(2)).map(one).collect();
    }
    result.cutters = cutters.len();
    Ok(result)
}

/// A face that nothing divides.
fn untouched(part: &Part) -> Region {
    let border = |(i, own): (usize, &Vec<Segment>)| {
        let side = |(k, segment): (usize, &Segment)| super::divide::Side {
            source: Source::Border(i, k),
            segment: segment.clone(),
        };
        own.iter().enumerate().map(side).collect()
    };
    Region { part: part.clone(), sides: part.borders.iter().enumerate().map(border).collect() }
}

/// The curves in which a tool crosses a face, also those that run along its borders.
fn crossings(shapes: &Shapes, own: &Part, around: &Bounds, tool: &Tool) -> Result<Vec<Segment>> {
    let area = area(own);
    let mut cuts = Vec::new();
    let mut add = |other: &Area, borders: &[Vec<Segment>]| -> Result<()> {
        if own.surface.same(&other.surface).is_some() {
            // The same surface: the borders of the tool divide the face
            cuts.extend(borders.iter().flatten().cloned());
            return Ok(());
        }
        let unknown =
            |why: &str| Error::missing(&format!("trimming where two surfaces nearly touch ({why})"), "feature");
        let found = surfaces(&area, other, EXACT).map_err(unknown)?;
        if let Some(p) = found.unclear.first() {
            return Err(unknown(&format!("near {}", place(*p))));
        }
        if found.touches.iter().any(|touch| matches!(touch, Touch::Area { .. })) {
            return Err(unknown("they lie on each other in a part"));
        }
        cuts.extend(found.lines.into_iter().map(|line| line.segment));
        Ok(())
    };
    match tool {
        Tool::Plane(frame) => add(&Area::whole(Surface::Plane { frame: *frame }), &[])?,
        Tool::Skin(skin) => {
            let Skin { body, topology, boxes, .. } = &**skin;
            for (face, bounds) in boxes.iter().enumerate() {
                if meet(around, bounds) {
                    let other = part(shapes, body, topology, face);
                    add(&self::area(&other), &other.borders)?;
                }
            }
        }
    }
    Ok(cuts)
}

pub(super) fn area(part: &Part) -> Area {
    let borders = if part.borders.is_empty() { Borders::None } else { Borders::Loops(part.borders.clone()) };
    Area { surface: part.surface.clone(), borders }
}

/// A place of a curve in the face that is on the border of no piece.
fn loose_end(face: &Patch, cuts: &[Segment], regions: &[Region]) -> Option<Vec3> {
    let sides: Vec<&Segment> = regions.iter().flat_map(|region| region.part.borders.iter().flatten()).collect();
    let far = |side: &Segment, p: Vec3| (side.curve.point(side.nearest(p)) - p).length();
    let places = cuts.iter().flat_map(|cut| {
        (0..24).map(|i| cut.curve.point(cut.start + (cut.end - cut.start) * (f64::from(i) + 0.5) / 24.0))
    });
    let is_loose = |p: &Vec3| {
        let foot = face.surface().nearest(*p);
        sides.iter().all(|side| far(side, *p) > ON) && face.has(foot.u, foot.v)
    };
    places.into_iter().find(is_loose)
}

/// On which side of a plane a piece lies that ends at it, from the way in which it begins there. Nothing else of the
/// plane is in the piece, because the plane was one of the things that divided the face. `None` for other tools, for a
/// piece that does not end at the plane, and where the face nearly runs along it.
fn beside(region: &Region, cuts: Range<usize>, tool: &Tool) -> Option<Lies> {
    let Tool::Plane(frame) = tool else { return None };
    let mut found = None;
    for side in region.sides.iter().flatten() {
        if !matches!(side.source, Source::Cut(number) if cuts.contains(&number)) {
            continue;
        }
        let Segment { curve, start, end } = &side.segment;
        for part in [0.25, 0.5, 0.75] {
            let at = start + (end - start) * part;
            let along = curve.tangent(at)? * (end - start).signum();
            let foot = region.part.surface.nearest(curve.point(at));
            // The piece is on the left of its border, seen against the normal
            let into = region.part.surface.normal(foot.u, foot.v)?.cross(along).dot(frame.z);
            let lies = if into > 0.0 { Lies::Front } else { Lies::Back };
            if into.is_nan() || into.abs() < STEEP || found.is_some_and(|known| known != lies) {
                return None;
            }
            found = Some(lies);
        }
    }
    found
}

/// On which side of a tool a piece lies, asked at many of its places.
fn lies(shapes: &Shapes, own: &Body, tool: &Tool) -> Result<Lies> {
    let mesh = &own.mesh;
    let mut middles: Vec<(f64, Vec3, u32)> = (mesh.triangles.iter().zip(&mesh.surfaces))
        .map(|(t, surface)| {
            let [a, b, c] = t.map(|i| mesh.points[i as usize]);
            ((b - a).cross(c - a).length() / 2.0, (a + b + c) / 3.0, *surface)
        })
        .collect();
    middles.sort_by(|a, b| b.0.total_cmp(&a.0));
    middles.truncate(LOOKS);
    // Only those that are looked at: the way to a free surface takes long
    let points = middles.iter().map(|(_, middle, surface)| {
        let surface = &shapes.surfaces[*surface as usize];
        let foot = surface.nearest(*middle);
        surface.point(foot.u, foot.v)
    });
    match tool {
        Tool::Plane(frame) => {
            let heights: Vec<f64> = points.map(|p| frame.local(p).z).collect();
            sided(&heights, ON).map(|side| side.unwrap_or(Lies::On))
        }
        Tool::Skin(skin) if skin.body.solid => {
            let Skin { body, topology, tree, .. } = &**skin;
            let thing = Thing::Body { shapes, mesh: &body.mesh, topology, tree };
            let (mut inside, mut outside) = (0, 0);
            for p in points {
                match exact_place(&thing, p, ON)? {
                    Some(Place::Inside) => inside += 1,
                    Some(Place::Outside) => outside += 1,
                    _ => {}
                }
            }
            match (inside, outside) {
                (0, 0) => Ok(Lies::On),
                (0, _) => Ok(Lies::Outside),
                (_, 0) => Ok(Lies::Inside),
                _ => Err(Error::broken("trim: a piece lies on both sides of the skin of a solid")),
            }
        }
        Tool::Skin(skin) => {
            let Skin { body, tree, sides, .. } = &**skin;
            let mut heights = Vec::new();
            for p in points {
                let near = tree.nearest(p);
                heights.extend(sides.height(&body.mesh, near.triangle, near.point, p));
            }
            Ok(match sided(&heights, 0.005) {
                Ok(Some(side)) => side,
                Ok(None) if !heights.is_empty() => Lies::On,
                _ => Lies::Around,
            })
        }
    }
}

/// Which triangles of a surface body meet at each corner, for the question on which side of it a point is.
struct Sides {
    at: Vec<Vec<u32>>,
}

impl Sides {
    fn new(mesh: &Mesh) -> Sides {
        let mut at = vec![Vec::new(); mesh.points.len()];
        for (i, t) in mesh.triangles.iter().enumerate() {
            t.iter().for_each(|corner| at[*corner as usize].push(i as u32));
        }
        Sides { at }
    }

    /// How far a point is in front of a surface body whose nearest place is `foot`; `None` when it is rather beside
    /// it, beyond a border. Where triangles meet, the mean of their normals counts, each with its angle: that tells the
    /// side also at a sharp edge.
    fn height(&self, mesh: &Mesh, triangle: u32, foot: Vec3, p: Vec3) -> Option<f64> {
        let point = |corner: u32| mesh.points[corner as usize];
        let own = mesh.triangles[triangle as usize];
        // The corners of the smallest part of the triangle on which the foot lies: one, two or all three
        let size = own.iter().map(|c| (point(*c) - foot).length()).fold(0.0, f64::max);
        let is_beside = |k: usize| {
            let (a, b) = (point(own[(k + 1) % 3]), point(own[(k + 2) % 3]));
            (b - a).unit().is_some_and(|along| (foot - a).cross(along).length() < 1e-9 * (1.0 + size))
        };
        let on: Vec<u32> = (0..3).filter(|k| !is_beside(*k)).map(|k| own[k]).collect();
        let on = if on.is_empty() { own.to_vec() } else { on };
        let around: Vec<[u32; 3]> = (self.at[on[0] as usize].iter().map(|t| mesh.triangles[*t as usize]))
            .filter(|t| on.iter().all(|corner| t.contains(corner)))
            .collect();
        let mut normal = Vec3::ZERO;
        let mut turn = 0.0;
        for t in &around {
            let [a, b, c] = t.map(point);
            let Some(unit) = (b - a).cross(c - a).unit() else { continue };
            let angle = match (on.len(), t.iter().position(|corner| *corner == on[0])) {
                (1, Some(k)) => {
                    let (to, from) = (point(t[(k + 1) % 3]) - point(t[k]), point(t[(k + 2) % 3]) - point(t[k]));
                    to.cross(from).length().atan2(to.dot(from))
                }
                _ => 1.0,
            };
            normal = normal + unit * angle;
            turn += angle;
        }
        let is_border = match on.len() {
            1 => around.iter().flatten().any(|c| *c != on[0] && around.iter().filter(|t| t.contains(c)).count() == 1),
            2 => around.len() == 1,
            _ => false,
        };
        let height = normal.unit()?.dot(p - foot);
        let least = if is_border { 0.5 } else { 0.0 };
        (turn > 0.0 && height.abs() >= least * (p - foot).length()).then_some(height)
    }
}

/// The side on which all heights lie; `None` when none is above the limit.
fn sided(heights: &[f64], limit: f64) -> Result<Option<Lies>> {
    let (front, back) = (heights.iter().any(|h| *h > limit), heights.iter().any(|h| *h < -limit));
    match (front, back) {
        (true, true) => Err(Error::broken("trim: a piece lies on both sides of a plane")),
        (true, false) => Ok(Some(Lies::Front)),
        (false, true) => Ok(Some(Lies::Back)),
        (false, false) => Ok(None),
    }
}

/// The pieces of faces that hang together: beside an edge of the sheet, but not where a tool cuts along it. A tool that
/// leaves both sides of the edge on the same side of itself only touches there.
fn groups(topology: &Topology, regions: &[Own], cuts: &[Vec<Segment>]) -> Vec<Vec<usize>> {
    let numbers: Vec<Vec<Vec<(u32, bool)>>> = topology.faces.iter().map(|face| walks(topology, face)).collect();
    let mut on_edge: Vec<Vec<(usize, [f64; 2])>> = vec![Vec::new(); topology.edges.len()];
    for (i, own) in regions.iter().enumerate() {
        for side in own.region.sides.iter().flatten() {
            if let Source::Border(border, at) = side.source {
                let edge = numbers[own.face][border][at].0 as usize;
                let (a, b) = (side.segment.start, side.segment.end);
                on_edge[edge].push((i, [a.min(b), a.max(b)]));
            }
        }
    }
    let mut group: Vec<usize> = (0..regions.len()).collect();
    fn root(group: &mut [usize], mut i: usize) -> usize {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    }
    for (edge, own) in on_edge.iter().enumerate() {
        let curve = &topology.edges[edge].curve;
        for (i, (a, one)) in own.iter().enumerate() {
            for (b, other) in &own[i + 1..] {
                if regions[*a].face == regions[*b].face {
                    continue;
                }
                let turn = curve.curve.period().unwrap_or(0.0);
                let overlap = [-turn, 0.0, turn]
                    .map(|by| [one[0].max(other[0] + by), one[1].min(other[1] + by)])
                    .into_iter()
                    .max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])));
                let Some([from, to]) = overlap else { continue };
                let p = curve.curve.point((from + to) / 2.0);
                if to <= from || (curve.curve.point(from) - p).length() < CLOSE {
                    continue;
                }
                let sides = [&regions[*a].lies, &regions[*b].lies];
                let same = sides[0] == sides[1] && !sides[0].contains(&Lies::Around);
                let touches = same && !sides[0].contains(&Lies::On);
                let is_cut = [regions[*a].face, regions[*b].face]
                    .iter()
                    .any(|face| cuts[*face].iter().any(|cut| (cut.curve.point(cut.nearest(p)) - p).length() < ON));
                if !is_cut || touches {
                    let (a, b) = (root(&mut group, *a), root(&mut group, *b));
                    group[a.max(b)] = a.min(b);
                }
            }
        }
    }
    let mut result: Vec<Vec<usize>> = vec![Vec::new(); regions.len()];
    for i in 0..regions.len() {
        result[root(&mut group, i)].push(i);
    }
    result.retain(|own| !own.is_empty());
    result
}
