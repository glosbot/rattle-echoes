// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From the flat pattern to a solid: every panel and every bend becomes its exact faces, and these are sewn together. No
//! face lies between a bend and its panels, so nothing has to be joined.

use crate::bands::{Bands, is_cut};
use crate::flat::{Borders, NEAR, down, line, up, upright};
use crate::part::{Part, Sheet, way_of};
use crate::roll::Roll;
use body::faces::{Piece, sew};
use body::measure::{Overlap, Tree};
use body::{Body, Shapes, join};
use geom::{Curve, Frame, Segment, SplineSurface, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::sync::Arc;

/// How far two borders of neighbouring faces may lie apart, in millimetres: curves on a bend are followed to 5e-7.
const SEWN: f64 = 1e-5;

/// How much further than a wall its spline surface reaches on both sides, as a part of its height: at the very end of a
/// surface the kernel finds places badly.
const MORE: f64 = 0.25;

/// Where a part of the sheet lies in space.
#[derive(Clone, Copy)]
enum Place {
    Flat(Frame),
    Rolled(Roll),
}

/// What lies behind a piece of a border.
#[derive(Clone, Copy, PartialEq)]
enum Beyond {
    /// Nothing.
    Air,
    /// Another part of the sheet.
    Part,
    /// The next band of the same bend.
    Band,
}

/// A piece of a border.
struct Side {
    piece: Segment,
    beyond: Beyond,
}

/// The sides of one area: its borders.
type Sides = Vec<Vec<Side>>;

/// A part of the sheet in space.
struct Placed {
    part: Part,
    place: Place,
    /// Its areas, those together that are bands of one.
    groups: Vec<Vec<Sides>>,
}

/// Where a panel and a bend meet: the parts of the line that both have, as ranges along it.
struct Seam {
    /// The number of the bend, and whether it is its line towards `to`.
    bend: usize,
    behind: bool,
    panel: usize,
    /// Counted along the line of the bend: the area of the panel, that of the bend, and the range.
    shared: Vec<(usize, usize, [f64; 2])>,
}

impl Sheet {
    /// The folded sheet as a solid.
    ///
    /// Refused: a sheet that runs into itself, and a sharp fold (radius 0) with a cut across it that is not square to the
    /// line. Parts that touch, as in a hem without a gap, become one there, and the faces between them are gone.
    pub fn body(&self, shapes: &mut Shapes) -> Result<Body> {
        self.body_at(shapes, &self.folded())
    }

    /// The flat pattern as a solid, where the panel that stands still lies. Louvres and dimples are left out.
    pub fn flat_body(&self, shapes: &mut Shapes) -> Result<Body> {
        Sheet { forms: Vec::new(), ..self.clone() }.body_at(shapes, &vec![0.0; self.bends.len()])
    }

    /// The sheet with some bends open: for each bend the share of its angle that is bent, 0 for flat and 1 for folded. The
    /// flat strip keeps its width, so the radius of a bend that is half open is larger.
    pub fn body_at(&self, shapes: &mut Shapes, shares: &[f64]) -> Result<Body> {
        if shares.len() != self.bends.len() || !shares.iter().all(|share| (0.0..=1.0).contains(share)) {
            return Err(Error::refused("unfolding needs a share from 0 to 1 for every bend"));
        }
        let frames = self.frames(shares)?;
        let (sheet, bands) = self.in_bands(shares)?;
        let parts = sheet.placed(&frames, shares, &bands)?;
        let whole = if self.touches(shapes, &parts, shares)? {
            let bodies = parts.iter().map(|part| self.solid(shapes, part).map_err(|error| named(error, part.part)));
            let bodies = bodies.collect::<Result<Vec<_>>>()?;
            join(shapes, &bodies.iter().collect::<Vec<_>>())?
        } else {
            let mut pieces = Vec::new();
            for part in &parts {
                for sides in part.groups.iter().flatten() {
                    let faces = self.faces(part.place, sides, &[Beyond::Part, Beyond::Band]);
                    pieces.extend(faces.map_err(|error| named(error, part.part))?);
                }
            }
            sew(shapes, &pieces, SEWN)?.body
        };
        self.formed(shapes, whole, &frames)
    }

    /// Every part with its place in space and its sides. `bands` says how the bends of this sheet are divided.
    fn placed(&self, frames: &[Frame], shares: &[f64], bands: &[Bands]) -> Result<Vec<Placed>> {
        let seams = self.seams()?;
        let place = |part: Part| match part {
            Part::Panel(i) => Place::Flat(frames[i]),
            Part::Bend(i) => {
                let roll = self.roll(i, frames[self.bends[i].from], shares[i]);
                if roll.is_flat() { Place::Flat(frames[self.bends[i].from]) } else { Place::Rolled(roll) }
            }
        };
        let placed = |(part, areas): (Part, &Vec<Borders>)| {
            let sides = self.sides(part, areas, &seams, bands);
            let groups = match part {
                Part::Panel(_) => sides.into_iter().map(|sides| vec![sides]).collect(),
                Part::Bend(i) => {
                    let mut groups: Vec<Vec<Sides>> = Vec::new();
                    for (sides, of) in sides.into_iter().zip(&bands[i].of) {
                        if groups.len() <= *of {
                            groups.resize_with(of + 1, Vec::new);
                        }
                        groups[*of].push(sides);
                    }
                    groups
                }
            };
            Placed { part, place: place(part), groups }
        };
        Ok(self.parts().map(placed).collect())
    }

    /// Where each bend meets its panels.
    fn seams(&self) -> Result<Vec<Seam>> {
        let mut seams = Vec::new();
        for (i, bend) in self.bends.iter().enumerate() {
            for (behind, panel) in [(false, Some(bend.from)), (true, bend.to)] {
                let Some(panel) = panel else { continue };
                let v = if behind { bend.width } else { 0.0 };
                let axes = bend.axes();
                // The way around the strip leads along its first line and back along its second one
                let ranges = |areas: &[Borders], forwards: bool| -> Vec<(usize, [f64; 2])> {
                    let mut found = Vec::new();
                    for (number, borders) in areas.iter().enumerate() {
                        for (_, piece) in borders.iter().flatten() {
                            let Some((way, _)) = way_of(piece) else { continue };
                            let ends =
                                [piece.start_point(), piece.end_point()].map(|p| axes.local(Vec2::new(p.x, p.y)));
                            let is_there = ends.iter().all(|p| (p.y - v).abs() < NEAR);
                            if is_there && (way.dot(axes.along) > 0.0) == forwards {
                                found.push((number, [ends[0].x.min(ends[1].x), ends[0].x.max(ends[1].x)]));
                            }
                        }
                    }
                    found
                };
                let own = ranges(&bend.areas, !behind);
                let others = ranges(&self.panels[panel].areas, behind);
                let mut shared = Vec::new();
                for (area, one) in &others {
                    for (strip, two) in &own {
                        let range = [one[0].max(two[0]), one[1].min(two[1])];
                        if range[1] - range[0] > NEAR {
                            shared.push((*area, *strip, range));
                        }
                    }
                }
                seams.push(Seam { bend: i, behind, panel, shared });
            }
        }
        Ok(seams)
    }

    /// Every part hangs on the others: refused when a cut goes right through, or when a bend has nothing to hold on to.
    pub(crate) fn hangs_together(&self) -> Result<()> {
        let mut first = Vec::new();
        let mut count = 0;
        for (_, areas) in self.parts() {
            first.push(count);
            count += areas.len();
        }
        let mut group: Vec<usize> = (0..count).collect();
        for seam in self.seams()? {
            for (area, strip, _) in seam.shared {
                let (a, b) = (first[seam.panel] + area, first[self.panels.len() + seam.bend] + strip);
                let (a, b) = (group[a], group[b]);
                group.iter_mut().filter(|g| **g == a).for_each(|g| *g = b);
            }
        }
        if group.iter().any(|g| *g != group[0]) {
            return Err(Error::refused("the sheet would fall into pieces that do not hang together"));
        }
        Ok(())
    }

    /// The borders of each area of a part, divided where other parts begin and end beside it.
    fn sides(&self, part: Part, areas: &[Borders], seams: &[Seam], bands: &[Bands]) -> Vec<Sides> {
        let own: Vec<&Seam> = seams
            .iter()
            .filter(|seam| match part {
                Part::Panel(i) => seam.panel == i,
                Part::Bend(i) => seam.bend == i,
            })
            .collect();
        // Behind a cut between two bands the bend goes on
        let behind = |piece: &Segment| {
            let Part::Bend(i) = part else { return Beyond::Air };
            let (axes, width) = (self.bends[i].axes(), self.bends[i].width);
            let goes_on = bands[i].at.iter().any(|u| is_cut(&axes, width, piece, *u));
            if goes_on { Beyond::Band } else { Beyond::Air }
        };
        let divided = |piece: &Segment, area: usize| -> Vec<Side> {
            let whole = || vec![Side { piece: piece.clone(), beyond: behind(piece) }];
            let Some((way, _)) = way_of(piece) else { return whole() };
            let from = down(piece.start_point());
            // The parts of this piece that other parts share, from its beginning to its end. Several bends may begin at it.
            // The places are those that the bend gives, so both parts beside a seam have the same ones
            let mut found: Vec<(f64, [Vec2; 2])> = Vec::new();
            for seam in &own {
                let bend = &self.bends[seam.bend];
                let axes = bend.axes();
                let v = if seam.behind { bend.width } else { 0.0 };
                let ends = [piece.start_point(), piece.end_point()].map(|p| axes.local(down(p)));
                let forwards = matches!(part, Part::Bend(_)) != seam.behind;
                if ends.iter().any(|p| (p.y - v).abs() >= NEAR) || (way.dot(axes.along) > 0.0) != forwards {
                    continue;
                }
                let (low, high) = (ends[0].x.min(ends[1].x), ends[0].x.max(ends[1].x));
                for (panel, strip, [a, b]) in &seam.shared {
                    let mine = if matches!(part, Part::Panel(_)) { *panel == area } else { *strip == area };
                    if mine && *a < high - NEAR && *b > low + NEAR {
                        let places = [axes.point(*a, v), axes.point(*b, v)];
                        let places = if forwards { places } else { [places[1], places[0]] };
                        found.push(((places[0] - from).dot(way), places));
                    }
                }
            }
            if found.is_empty() {
                return whole();
            }
            found.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut sides: Vec<Side> = Vec::new();
            let mut last = from;
            let mut side = |a: Vec2, b: Vec2, beyond: Beyond| {
                if (b - a).length() > NEAR
                    && let Ok(piece) = line(up(a), up(b))
                {
                    sides.push(Side { piece, beyond });
                }
            };
            for (_, [a, b]) in found {
                side(last, a, Beyond::Air);
                side(a, b, Beyond::Part);
                last = b;
            }
            let end = down(piece.end_point());
            if (end - from).dot(way) - (last - from).dot(way) > NEAR {
                side(last, end, Beyond::Air);
            }
            sides
        };
        let areas = areas.iter().enumerate();
        areas
            .map(|(number, borders)| {
                let border = |b: &area2d::Border| {
                    b.iter().flat_map(|(_, piece)| divided(&upright(piece.clone()), number)).collect()
                };
                borders.iter().map(border).collect()
            })
            .collect()
    }

    /// The faces of one area. It stays open towards what `open` names.
    fn faces(&self, place: Place, sides: &Sides, open: &[Beyond]) -> Result<Vec<Piece>> {
        let t = self.rule.thickness;
        let mut faces = Vec::new();
        let (mut below, mut above) = (Vec::new(), Vec::new());
        for border in sides {
            let (mut low, mut high) = (Vec::new(), Vec::new());
            for side in border {
                let [under, over] = match place {
                    Place::Flat(frame) => flat_curves(&frame, &side.piece, t)?,
                    Place::Rolled(roll) => curves_on(&roll, &side.piece)?,
                };
                if !open.contains(&side.beyond) {
                    faces.push(wall(&place, &side.piece, under.as_ref(), over.as_ref(), t)?);
                }
                low.extend(under);
                high.extend(over);
            }
            below.push(low);
            above.push(high);
        }
        for (height, mut borders) in [(0.0, below), (t, above)] {
            let (surface, mirrored) = match place {
                Place::Flat(frame) => {
                    (Some(Surface::Plane { frame: Frame { origin: frame.point(Vec3::Z * height), ..frame } }), false)
                }
                Place::Rolled(roll) => (roll.surface(height), roll.looks_down()),
            };
            let Some(surface) = surface else { continue };
            if mirrored {
                for border in &mut borders {
                    *border = border.iter().rev().map(Segment::reversed).collect();
                }
            }
            faces.push(Piece { surface, borders });
        }
        Ok(faces)
    }

    /// One part alone as a solid, with walls all around.
    fn solid(&self, shapes: &mut Shapes, part: &Placed) -> Result<Body> {
        let mut bodies = Vec::new();
        for bands in &part.groups {
            let mut pieces = Vec::new();
            for sides in bands {
                pieces.extend(self.faces(part.place, sides, &[Beyond::Band])?);
            }
            bodies.push(sew(shapes, &pieces, SEWN)?.body);
        }
        if bodies.len() == 1 { Ok(bodies.remove(0)) } else { join(shapes, &bodies.iter().collect::<Vec<_>>()) }
    }

    /// Whether parts that are no neighbours touch each other. Refused when they overlap.
    fn touches(&self, shapes: &mut Shapes, parts: &[Placed], shares: &[f64]) -> Result<bool> {
        for (bend, share) in self.bends.iter().zip(shares) {
            let (r, t) = (bend.radius, self.rule.thickness);
            // Where the outer side of a loop comes back to the panel in which it began
            let most = std::f64::consts::TAU - if r > 0.0 { (r / (r + t)).acos() } else { std::f64::consts::FRAC_PI_2 };
            if bend.angle.abs() * share > most + 1e-9 {
                return Err(Error::refused(format!(
                    "a bend by {:.1} degrees runs into the sheet in which it begins",
                    (bend.angle * share).to_degrees()
                )));
            }
        }
        let t = self.rule.thickness;
        let boxes: Vec<[Vec3; 2]> = parts.iter().map(|part| around(part, t)).collect();
        let mut solids: Vec<Option<(Body, Tree)>> = parts.iter().map(|_| None).collect();
        let mut touching = false;
        for i in 0..parts.len() {
            for j in i + 1..parts.len() {
                if self.are_neighbours(parts[i].part, parts[j].part) || apart(&boxes[i], &boxes[j]) {
                    continue;
                }
                for k in [i, j] {
                    if solids[k].is_none() {
                        let body = self.solid(shapes, &parts[k]);
                        let body = body.map_err(|error| named(error, parts[k].part))?;
                        let tree = Tree::new(&body.mesh)?;
                        solids[k] = Some((body, tree));
                    }
                }
                let (Some(one), Some(two)) = (&solids[i], &solids[j]) else { continue };
                let common = || body::intersect(shapes, &one.0, &two.0).map(|body| body.mesh);
                match one.1.overlap(&two.1, common)? {
                    Overlap::Apart => {}
                    Overlap::Touching => touching = true,
                    Overlap::Common { volume, .. } if volume < 1e-4 * t * t => touching = true,
                    Overlap::Common { volume, .. } => {
                        return Err(Error::refused(format!(
                            "the folded sheet runs into itself: {} and {} share {volume:.3} mm³",
                            name(parts[i].part),
                            name(parts[j].part)
                        )));
                    }
                }
            }
        }
        Ok(touching)
    }

    fn are_neighbours(&self, one: Part, two: Part) -> bool {
        match (one, two) {
            (Part::Panel(p), Part::Bend(b)) | (Part::Bend(b), Part::Panel(p)) => {
                self.bends[b].from == p || self.bends[b].to == Some(p)
            }
            _ => false,
        }
    }
}

fn name(part: Part) -> String {
    match part {
        Part::Panel(i) => format!("panel {i}"),
        Part::Bend(i) => format!("bend {i}"),
    }
}

fn named(error: Error, part: Part) -> Error {
    Error { text: format!("{}: {}", name(part), error.text), ..error }
}

/// A box around a part, no smaller than it is.
fn around(part: &Placed, t: f64) -> [Vec3; 2] {
    let mut low = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut high = -low;
    let mut add = |p: Vec3, by: f64| {
        low = Vec3::new(low.x.min(p.x - by), low.y.min(p.y - by), low.z.min(p.z - by));
        high = Vec3::new(high.x.max(p.x + by), high.y.max(p.y + by), high.z.max(p.z + by));
    };
    const STEPS: usize = 32;
    for side in part.groups.iter().flatten().flatten().flatten() {
        let mut last: Option<[Vec3; 2]> = None;
        let straight = matches!((&part.place, &side.piece.curve), (Place::Flat(_), Curve::Line { .. }));
        let steps = if straight { 1 } else { STEPS };
        for i in 0..=steps {
            let at = side.piece.start + (side.piece.end - side.piece.start) * i as f64 / steps as f64;
            let flat = side.piece.curve.point(at);
            let places = [0.0, t].map(|h| match &part.place {
                Place::Flat(frame) => frame.point(flat + Vec3::Z * h),
                Place::Rolled(roll) => roll.point(down(flat), h),
            });
            // Between two places a curve bulges by less than an eighth of their distance
            let by = last.map_or(0.0, |last| (0..2).map(|k| (last[k] - places[k]).length()).fold(0.0, f64::max) / 8.0);
            places.iter().chain(last.iter().flatten()).for_each(|p| add(*p, if straight { 0.0 } else { by }));
            last = Some(places);
        }
    }
    // Inside of its borders a strip runs straight from one to the other, along the axis
    [low, high]
}

fn apart(one: &[Vec3; 2], two: &[Vec3; 2]) -> bool {
    let clear = |a: [f64; 2], b: [f64; 2]| a[1] < b[0] - NEAR || b[1] < a[0] - NEAR;
    clear([one[0].x, one[1].x], [two[0].x, two[1].x])
        || clear([one[0].y, one[1].y], [two[0].y, two[1].y])
        || clear([one[0].z, one[1].z], [two[0].z, two[1].z])
}

fn flat_curves(frame: &Frame, piece: &Segment, t: f64) -> Result<[Option<Segment>; 2]> {
    let matrix = |h: f64| num::Matrix { x: frame.x, y: frame.y, z: frame.z, origin: frame.point(Vec3::Z * h) };
    let at = |h: f64| piece.moved(&matrix(h)).ok_or_else(|| Error::broken("a border does not follow its panel"));
    Ok([Some(at(0.0)?), Some(at(t)?)])
}

/// The curves on both sides of a bend. A side without a radius has none where the flat curve leads around the axis.
fn curves_on(roll: &Roll, piece: &Segment) -> Result<[Option<Segment>; 2]> {
    let [under, over] = roll.curves(piece)?;
    let mut both = [Some(under), Some(over)];
    if roll.radius < 1e-9 {
        match &both[0] {
            Some(Segment { curve: Curve::Line { .. }, .. }) => {}
            Some(Segment { curve: Curve::Circle { .. }, .. }) => both[usize::from(roll.looks_down())] = None,
            _ => return Err(Error::missing("a cut across a fold without a radius that is not square to it", "sheet")),
        }
    }
    Ok(both)
}

/// The wall between the two curves of a border piece.
fn wall(place: &Place, piece: &Segment, low: Option<&Segment>, high: Option<&Segment>, t: f64) -> Result<Piece> {
    let normal = |at: Vec3| match place {
        Place::Flat(frame) => frame.z,
        Place::Rolled(roll) => {
            let p = down(at);
            (roll.point(p, t) - roll.point(p, 0.0)).unit().unwrap_or(Vec3::Z)
        }
    };
    let [from, to] = [piece.start_point(), piece.end_point()];
    let ends = |at: Vec3| match place {
        Place::Flat(frame) => [frame.point(at), frame.point(at + Vec3::Z * t)],
        Place::Rolled(roll) => [roll.point(down(at), 0.0), roll.point(down(at), t)],
    };
    let ([a0, a1], [b0, b1]) = (ends(from), ends(to));
    let closed = (b0 - a0).length() < NEAR && (b1 - a1).length() < NEAR;
    let given = low.or(high).ok_or_else(|| Error::broken("a wall without a curve"))?;
    let forwards = given.end > given.start;
    // The surface and whether its normal points to the right of the way along the piece, seen from above
    let tangent = given.curve.tangent(given.start).ok_or_else(|| Error::broken("a border that stands still"))?;
    let tangent = if forwards { tangent } else { -tangent };
    let right = tangent.cross(normal(from));
    let plane = |normal: Vec3| {
        let frame = Frame::around(a0, normal).ok_or_else(|| Error::broken("a wall without a direction"))?;
        Ok::<_, Error>(Surface::Plane { frame })
    };
    let (surface, agrees) = match (&given.curve, place) {
        (Curve::Line { .. }, _) => (plane(right)?, true),
        (Curve::Circle { .. }, Place::Rolled(_)) => (plane(right)?, true),
        (Curve::Circle { frame, radius }, Place::Flat(flat)) => {
            let frame = Frame { origin: frame.origin, ..*flat };
            (Surface::Cylinder { frame, radius: *radius }, forwards)
        }
        (Curve::Ellipse { .. }, _) | (Curve::Spline(_), Place::Flat(_)) => {
            let Place::Flat(flat) = place else { return Err(Error::broken("an ellipse on a bend")) };
            let whole = Segment { start: given.start.min(given.end), end: given.start.max(given.end), ..given.clone() };
            let mut spline =
                if let Curve::Spline(spline) = &given.curve { (**spline).clone() } else { whole.to_spline() };
            spline.points.iter_mut().for_each(|p| *p = *p - flat.z * (MORE * t));
            let surface = SplineSurface::extruded(&spline, flat.z * (t * (1.0 + 2.0 * MORE)));
            (Surface::Spline(Arc::new(surface)), forwards)
        }
        (Curve::Spline(_), Place::Rolled(_)) => {
            let (Some(Curve::Spline(low)), Some(Curve::Spline(high))) = (low.map(|s| &s.curve), high.map(|s| &s.curve))
            else {
                return Err(Error::broken("a wall on a bend with one curve"));
            };
            let pairs = low.points.iter().zip(&high.points);
            let surface = SplineSurface {
                degree_u: 3,
                degree_v: 1,
                knots_u: low.knots.clone(),
                knots_v: vec![0.0, 0.0, 1.0, 1.0],
                points: pairs.flat_map(|(a, b)| [*a - (*b - *a) * MORE, *b + (*b - *a) * MORE]).collect(),
                weights: Vec::new(),
            };
            (Surface::Spline(Arc::new(surface)), true)
        }
    };
    let borders = if closed {
        let (Some(low), Some(high)) = (low, high) else { return Err(Error::broken("a closed border on an axis")) };
        vec![vec![low.clone()], vec![high.reversed()]]
    } else {
        let mut chain: Vec<Segment> = low.cloned().into_iter().collect();
        chain.push(line(b0, b1)?);
        chain.extend(high.map(Segment::reversed));
        chain.push(line(a1, a0)?);
        vec![chain]
    };
    let turned = |border: &Vec<Segment>| border.iter().rev().map(Segment::reversed).collect();
    let borders = if agrees { borders } else { borders.iter().map(turned).collect() };
    Ok(Piece { surface, borders })
}
