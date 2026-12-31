// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From a solid of even thickness, as it comes out of a file or of a shell, to a sheet with its flat pattern.

use crate::flat::{Axes, Borders, NEAR, down, left, less, size, up, upright};
use crate::part::{Bend, Panel, Sheet, way_of};
use crate::roll::{Roll, fitted};
use crate::rule::{Rule, to_corner};
use area2d::Border;
use body::{Body, Mesh, Shapes, Topology, topology};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Result, Vec3};
use std::f64::consts::{PI, TAU};

/// Directions that differ by less are one, in radians.
const SAME_WAY: f64 = 1e-6;

/// The thickness of the solid behind a flat face: the distance to the nearest flat face that looks the other way and lies
/// behind it.
///
/// Refused: a face that is not flat, and one with nothing parallel behind it.
pub fn wall_thickness(shapes: &Shapes, body: &Body, face: u32) -> Result<f64> {
    let own = topology(shapes, body)?;
    let Some(outer) = plane(shapes, &own, face)? else { return Err(Error::refused("the face is not flat")) };
    let mesh = &body.mesh;
    let mut best = f64::INFINITY;
    for number in 0..own.faces.len() as u32 {
        let Some(inner) = plane(shapes, &own, number)? else { continue };
        let depth = -outer.local(inner.origin).z;
        if inner.z.dot(outer.z) < -1.0 + 1e-12 && depth > NEAR && depth < best {
            // Behind means that a ray from it meets the face, at a place that the net of triangles tells
            let corners = |triangle: &u32| mesh.triangles[*triangle as usize].map(|p| mesh.points[p as usize]);
            let meets = own.faces[number as usize].triangles.iter().any(|triangle| {
                let [a, b, c] = corners(triangle);
                let middle = (a + b + c) / 3.0 + outer.z * depth;
                own.faces[face as usize].triangles.iter().any(|other| within(&outer, corners(other), middle))
            });
            // A large face lies behind a small one: then a place of the outer one has to lie on the inner one
            let meets = meets
                || own.faces[face as usize].triangles.iter().any(|triangle| {
                    let [a, b, c] = corners(triangle);
                    let middle = (a + b + c) / 3.0 - outer.z * depth;
                    own.faces[number as usize].triangles.iter().any(|other| within(&outer, corners(other), middle))
                });
            if meets {
                best = depth;
            }
        }
    }
    if best.is_finite() { Ok(best) } else { Err(Error::refused("no flat face lies behind this one")) }
}

fn within(frame: &Frame, corners: [Vec3; 3], p: Vec3) -> bool {
    let [a, b, c] = corners.map(|p| down(frame.local(p)));
    let p = down(frame.local(p));
    let sides = [(b - a).cross(p - a), (c - b).cross(p - b), (a - c).cross(p - c)];
    // A place on a side counts
    sides.iter().all(|x| *x > -1e-12) || sides.iter().all(|x| *x < 1e-12)
}

/// The plane of a face with its normal out of the body. `None` for a round one.
fn plane(shapes: &Shapes, own: &Topology, face: u32) -> Result<Option<Frame>> {
    let face = own.faces.get(face as usize).ok_or_else(|| Error::refused(format!("the body has no face {face}")))?;
    let Some(Surface::Plane { frame }) = shapes.surfaces.get(face.surface as usize) else { return Ok(None) };
    Ok(Some(if face.reversed { Frame { y: -frame.y, z: -frame.z, ..*frame } } else { *frame }))
}

/// The work so far.
struct Walk<'a> {
    shapes: &'a Shapes,
    mesh: &'a Mesh,
    own: &'a Topology,
    rule: Rule,
    /// The inner radius that sharp edges get.
    sharp: Option<f64>,
    /// Whether walls lose what reaches past the ends of their sharp edges.
    ears: bool,
    /// The panel of each face that is one.
    panel_of: Vec<Option<usize>>,
    /// The bend of each face that is one.
    bend_of: Vec<Option<usize>>,
    /// The place of each panel in space, as `Sheet::frames` gives it.
    frames: Vec<Frame>,
    panels: Vec<Panel>,
    bends: Vec<Bend>,
    /// The bends at sharp edges: their number, the length of the edge, and how far the walls end before it.
    creases: Vec<(usize, f64, f64)>,
    /// By how much the volume shrinks where sharp edges become round, how far this may be wrong, and how far the largest
    /// sharp corner reaches out over its bend.
    rounded: [f64; 3],
}

impl Sheet {
    /// The sheet that a solid of even thickness is. `face` is a flat face of it, by its number in [`body::topology`]: that
    /// side becomes the upper side of the sheet, and its panel stands still. All faces that go on from it are followed:
    /// flat ones become panels, round ones that begin and end without a crease become bends, with their own radii.
    ///
    /// The rule gives K or the bend table. Its thickness is that of the solid: [`wall_thickness`] measures it. With `sharp`
    /// sharp edges between two walls become bends with this inner radius; without it they are refused.
    ///
    /// A wall may reach past the end of its sharp edge, down beside the floor, as [`rip_edge`](crate::rip_edge) leaves it. Where
    /// that would lie on another part of the flat pattern, this small ear is cut off; else it stays.
    ///
    /// The folded sheet is compared with the solid at the end. Refused: a solid that is not of this thickness everywhere, one
    /// that closes in a ring or a box (rip it first), and one with louvres or other pressed forms.
    pub fn from_solid(shapes: &mut Shapes, body: &Body, face: u32, rule: &Rule, sharp: Option<f64>) -> Result<Sheet> {
        rule.check()?;
        if sharp.is_some_and(|radius| !(0.0..1e6).contains(&radius)) {
            return Err(Error::refused("a bend needs a radius of 0 or more"));
        }
        let t = rule.thickness;
        let found = wall_thickness(shapes, body, face)?;
        if (found - t).abs() > 1e-4 {
            return Err(Error::refused(format!(
                "the solid is {found:.4} mm thick behind the face, and the rule says {t} mm"
            )));
        }
        let own = topology(shapes, body)?;
        let first = unfolded(shapes, body, &own, face, rule, sharp, false);
        let (sheet, ends, [less, wrong, corner]) = match first {
            Err(error) if sharp.is_some() => {
                unfolded(shapes, body, &own, face, rule, sharp, true).map_err(|_| error)?
            }
            first => first?,
        };
        for p in ends {
            let lost = |_| Error::refused("a part of a wall hangs on nothing once the sharp edges are bent");
            sheet.flat_point(p).map_err(lost)?;
        }
        let folded = sheet.body(shapes)?;
        let (a, b) = (body::measure(shapes, body)?, body::measure(shapes, &folded)?);
        let off = (a.volume - less - b.volume).abs();
        if off > 1e-5 * a.volume + wrong {
            return Err(Error::refused(format!(
                "the solid is no sheet of {t} mm: folded from its faces it has {:.4} mm³ and not {:.4}",
                b.volume,
                a.volume - less
            )));
        }
        let far = [(a.low - b.low).length(), (a.high - b.high).length()];
        // Along each axis a corner sticks out by at most `corner`, and an ear that is cut off by the radius of the bend
        let ear = if less > 0.0 { sharp.unwrap_or(0.0) + t } else { 0.0 };
        let round = ear.max(corner * 3f64.sqrt());
        if far.iter().any(|x| *x > 1e-3 + round) {
            return Err(Error::refused("the solid reaches further than the sheet that begins at this face"));
        }
        Ok(sheet)
    }
}

/// The sheet, places that have to lie on it, and the numbers of `Walk::rounded`.
fn unfolded(
    shapes: &Shapes,
    body: &Body,
    own: &Topology,
    face: u32,
    rule: &Rule,
    sharp: Option<f64>,
    ears: bool,
) -> Result<(Sheet, Vec<Vec3>, [f64; 3])> {
    let (place, _) = sketch::area_of_face(shapes, own, face)?;
    let place = Frame { origin: place.origin - place.z * rule.thickness, ..place };
    let count = own.faces.len();
    let mut walk = Walk {
        shapes,
        mesh: &body.mesh,
        own,
        rule: rule.clone(),
        sharp,
        ears,
        panel_of: vec![None; count],
        bend_of: vec![None; count],
        frames: vec![place],
        panels: vec![Panel::default()],
        bends: vec![],
        creases: vec![],
        rounded: [0.0; 3],
    };
    walk.add_panel(face, 0)?;
    let mut open = vec![face];
    let mut next = 0;
    // Every face comes once
    while let Some(&face) = open.get(next) {
        next += 1;
        open.extend(walk.follow(face)?);
    }
    walk.close_creases()?;
    let ends = walk.ends()?;
    let Walk { panels, bends, rounded, .. } = walk;
    let sheet = Sheet { rule: rule.clone(), place, root: 0, panels, bends, forms: vec![] }.checked()?;
    Ok((sheet, ends, rounded))
}

impl Walk<'_> {
    /// The borders of a face as its edges run, the face on their left.
    fn borders(&self, face: u32) -> Vec<Vec<(u32, Segment)>> {
        let side = |(edge, backwards): &(u32, bool)| {
            let curve = &self.own.edges[*edge as usize].curve;
            (*edge, if *backwards { curve.reversed() } else { curve.clone() })
        };
        self.own.faces[face as usize].loops.iter().map(|ring| ring.edges.iter().map(side).collect()).collect()
    }

    fn beyond(&self, edge: u32, face: u32) -> Option<u32> {
        self.own.edges[edge as usize].faces.iter().copied().find(|other| *other != face)
    }

    /// The face becomes an area of the panel.
    fn add_panel(&mut self, face: u32, panel: usize) -> Result<()> {
        let frame = self.frames[panel];
        let t = self.rule.thickness;
        let side = plane(self.shapes, self.own, face)?.ok_or_else(|| Error::broken("a panel that is not flat"))?;
        if (side.z - frame.z).length() > SAME_WAY || (frame.local(side.origin).z - t).abs() > 1e-4 {
            return Err(Error::refused("the walls behind a bend do not lie in one plane"));
        }
        // Back from space into the flat pattern
        let row = |pick: fn(Vec3) -> f64| Vec3::new(pick(frame.x), pick(frame.y), pick(frame.z));
        let origin = frame.local(Vec3::ZERO) - Vec3::Z * t;
        let back = num::Matrix { x: row(|v| v.x), y: row(|v| v.y), z: row(|v| v.z), origin };
        let mut borders: Borders = Vec::new();
        for ring in self.borders(face) {
            let mut border: Border = Vec::new();
            for (edge, piece) in ring {
                let piece = piece.moved(&back).ok_or_else(|| Error::broken("a border does not follow its face"))?;
                border.push((edge, upright(piece)));
            }
            borders.push(border);
        }
        self.panels[panel].areas.push(borders);
        self.panel_of[face as usize] = Some(panel);
        Ok(())
    }

    /// Goes over the borders of a flat face. Gives the flat faces behind its bends.
    fn follow(&mut self, face: u32) -> Result<Vec<u32>> {
        let panel = self.panel_of[face as usize].ok_or_else(|| Error::broken("a face without a panel"))?;
        let side = plane(self.shapes, self.own, face)?.ok_or_else(|| Error::broken("a panel that is not flat"))?;
        let mut found = Vec::new();
        for (edge, piece) in self.borders(face).into_iter().flatten() {
            let Some(other) = self.beyond(edge, face) else {
                return Err(Error::refused("a surface body has no thickness"));
            };
            let surface = &self.shapes.surfaces[self.own.faces[other as usize].surface as usize];
            match (surface, &piece.curve) {
                (Surface::Cylinder { frame, radius }, Curve::Line { .. }) => {
                    let out = piece.start_point() - frame.origin;
                    let out = (out - frame.z * out.dot(frame.z)) / *radius;
                    let hollow = self.own.faces[other as usize].reversed;
                    let normal = if hollow { -out } else { out };
                    if (normal - side.z).length() < 1e-5 {
                        if self.bend_of[other as usize].is_none() {
                            let radius = *radius;
                            found.extend(self.bend(panel, &piece, other, radius, hollow)?);
                        }
                        continue;
                    }
                }
                (Surface::Plane { .. }, Curve::Line { .. }) => {
                    let known = self.panel_of[other as usize];
                    let before = self.bends.iter().any(|bend| known == Some(bend.from) && bend.to == Some(panel));
                    // The end of a wall may lie in one plane with this face, beside the corner of a ripped box
                    let next =
                        plane(self.shapes, self.own, other)?.ok_or_else(|| Error::broken("a flat face is round"))?;
                    let is_end = self.is_wall(face, &next, &piece.reversed())?;
                    if !before && !is_end && !self.is_wall(other, &side, &piece)? {
                        found.extend(self.crease(panel, face, other, &piece)?);
                    }
                    continue;
                }
                _ => {}
            }
            // Smoothly on, but no bend
            let p = piece.curve.point((piece.start + piece.end) / 2.0);
            let foot = surface.nearest(p);
            let normal = surface.normal(foot.u, foot.v);
            if normal.is_none_or(|normal| normal.cross(side.z).length() < 1e-4) {
                return Err(Error::refused(format!(
                    "face {other} goes on from the sheet and is neither flat nor a bend"
                )));
            }
        }
        Ok(found)
    }

    /// Whether a flat face is only a side of the sheet: a panel goes on from the edge for more than the thickness, and has
    /// another face behind it at the thickness.
    fn is_wall(&self, face: u32, upper: &Frame, edge: &Segment) -> Result<bool> {
        let Some(own) = plane(self.shapes, self.own, face)? else { return Ok(true) };
        let t = self.rule.thickness;
        let (a, b) = (edge.start_point(), edge.end_point());
        let into = (b - a).cross(own.z).unit().ok_or_else(|| Error::broken("an edge without a length"))?;
        let slope = into.dot(upper.z);
        // Below the upper side the two inner faces meet this far from the edge
        let inner = ((1.0 - own.z.dot(upper.z)) / (1.0 + own.z.dot(upper.z)).max(1e-9)).sqrt();
        let far = if slope > -1e-9 { 0.02 } else { 1.02 * inner.max(-1.0 / slope) };
        let p = (a + b) / 2.0 + into * (t * far);
        let mesh = self.mesh;
        let holds = |face: u32, p: Vec3| {
            let corners = |i: &u32| mesh.triangles[*i as usize].map(|p| mesh.points[p as usize]);
            self.own.faces[face as usize].triangles.iter().any(|i| within(&own, corners(i), p))
        };
        if !holds(face, p) {
            return Ok(true);
        }
        for other in 0..self.own.faces.len() as u32 {
            let Some(back) = plane(self.shapes, self.own, other)? else { continue };
            let is_behind = back.z.dot(own.z) < -1.0 + 1e-12 && (own.local(back.origin).z + t).abs() < 1e-4;
            if is_behind && holds(other, p) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// A round face that begins at a border piece of a panel.
    fn bend(&mut self, panel: usize, piece: &Segment, face: u32, round: f64, hollow: bool) -> Result<Vec<u32>> {
        let t = self.rule.thickness;
        let radius = if hollow { round } else { round - t };
        if radius < -1e-6 {
            return Err(Error::refused(format!("a bend with an outer radius of {round} mm in a sheet of {t} mm")));
        }
        let radius = if radius < 1e-6 { 0.0 } else { radius };
        let frame = self.frames[panel];
        // The strip lies to the right of the border piece
        let flat = |p: Vec3| down(frame.local(p));
        let axes = Axes::new(flat(piece.end_point()), flat(piece.start_point()) - flat(piece.end_point()))?;
        // A roll by one radian tells the axis; its angle then counts from the beginning of the strip
        let side = if hollow { 1.0 } else { -1.0 };
        let axis = Roll::new(frame, axes, 1.0, side, radius, t, 1.0).axis;
        let turn = |p: Vec3| {
            let p = axis.local(p);
            let angle = p.y.atan2(p.x).rem_euclid(TAU);
            // Just before the strip counts as its beginning
            if angle > TAU - 1e-3 { angle - TAU } else { angle }
        };
        let ring = self.borders(face);
        let mut angle: f64 = 0.0;
        for (_, piece) in ring.iter().flatten() {
            for i in 0..=16 {
                angle =
                    angle.max(turn(piece.curve.point(piece.start + (piece.end - piece.start) * f64::from(i) / 16.0)));
            }
        }
        let nice = (angle / (PI / 180.0)).round() * (PI / 180.0);
        let angle = if (angle - nice).abs() < 1e-9 { nice } else { angle };
        let width = self.rule.width(angle, radius)?;
        let mut borders: Borders = Vec::new();
        for ring in &ring {
            let mut border: Border = Vec::new();
            for (edge, piece) in ring {
                border.push((*edge, unrolled(piece, &axis, side, &axes, &turn, angle, width)?));
            }
            borders.push(border);
        }
        self.bend_of[face as usize] = Some(self.bends.len());
        // What lies beyond the far border, and at the near one beside the panel
        let (mut behind, mut beside) = (Vec::new(), Vec::new());
        for (edge, piece) in ring.iter().flatten() {
            let Curve::Line { .. } = piece.curve else { continue };
            let Some(other) = self.beyond(*edge, face) else { continue };
            let Some(next) = plane(self.shapes, self.own, other)? else {
                let at = turn(piece.start_point());
                if (at - angle).abs() < 1e-6 || at.abs() < 1e-6 {
                    let Surface::Cylinder { .. } =
                        self.shapes.surfaces[self.own.faces[other as usize].surface as usize]
                    else {
                        continue;
                    };
                    return Err(Error::missing("a bend that follows another one without a flat part between", "sheet"));
                }
                continue;
            };
            let out = axis.local(piece.start_point());
            let normal = axis.vector(Vec3::new(out.x, out.y, 0.0)).unit().unwrap_or(Vec3::Z) * -side;
            if (next.z - normal).length() > 1e-5 {
                continue;
            }
            if turn(piece.start_point()).abs() < 1e-6 { beside.push(other) } else { behind.push(other) }
        }
        let mut found = Vec::new();
        for other in beside {
            match self.panel_of[other as usize] {
                None => {
                    self.add_panel(other, panel)?;
                    found.push(other);
                }
                Some(there) if there == panel => {}
                Some(_) => return Err(ring_closed()),
            }
        }
        let known = behind.iter().find_map(|other| self.panel_of[*other as usize]);
        if let Some(known) = known {
            // A second strip of a bend that is there already, beside a window in it
            let same = self.bends.iter().position(|bend| {
                let line = bend.axes().local(axes.at);
                bend.from == panel && bend.to == Some(known) && line.y.abs() < 1e-5 && bend.along.dot(axes.along) > 0.0
            });
            let Some(same) = same else { return Err(ring_closed()) };
            self.bend_of[face as usize] = Some(same);
            self.bends[same].areas.push(borders);
            return Ok(found);
        }
        let to = (!behind.is_empty()).then_some(self.panels.len());
        self.bends.push(Bend {
            at: axes.at,
            along: axes.along,
            width,
            angle: angle * side,
            radius,
            from: panel,
            to,
            areas: vec![borders],
        });
        if to.is_some() {
            let frame = Roll::new(frame, axes, width, angle * side, radius, t, 1.0).behind()?;
            self.frames.push(frame);
            self.panels.push(Panel::default());
            for other in behind {
                if self.panel_of[other as usize].is_none() {
                    self.add_panel(other, self.panels.len() - 1)?;
                    found.push(other);
                }
            }
        }
        Ok(found)
    }

    /// Two flat walls that meet in a sharp edge become a bend.
    fn crease(&mut self, panel: usize, face: u32, other: u32, piece: &Segment) -> Result<Vec<u32>> {
        let Some(radius) = self.sharp else {
            return Err(Error::refused("two walls meet in a sharp edge: give a radius for it"));
        };
        if self.panel_of[other as usize].is_some() {
            return Err(ring_closed());
        }
        let t = self.rule.thickness;
        let [one, two] = [face, other].map(|face| plane(self.shapes, self.own, face));
        let (Some(one), Some(two)) = (one?, two?) else { return Err(Error::broken("a crease beside a round wall")) };
        let way = (piece.end_point() - piece.start_point())
            .unit()
            .ok_or_else(|| Error::broken("an edge without a length"))?;
        // The way into the other wall, and whether it rises above the first one
        let into = way.cross(two.z);
        let rises = into.dot(one.z);
        let angle = one.z.dot(two.z).clamp(-1.0, 1.0).acos();
        if angle < SAME_WAY || angle > PI - 1e-3 {
            return Err(Error::refused("two walls meet in an edge that is no bend"));
        }
        let side = if rises > 0.0 { 1.0 } else { -1.0 };
        let back = to_corner(angle, if side > 0.0 { radius } else { radius + t })?;
        let frame = self.frames[panel];
        let flat = |p: Vec3| down(frame.local(p));
        let corner = Axes::new(flat(piece.end_point()), flat(piece.start_point()) - flat(piece.end_point()))?;
        let length = (piece.end_point() - piece.start_point()).length();
        let axes = Axes { at: corner.point(0.0, -back), ..corner };
        let width = self.rule.width(angle, radius)?;
        self.frames.push(Roll::new(frame, axes, width, angle * side, radius, t, 1.0).behind()?);
        self.panels.push(Panel::default());
        let next = self.panels.len() - 1;
        self.add_panel(other, next)?;
        // Both walls end where the bend begins and ends; a hair more goes at the crease, and nothing at the ends of the edge
        let u = [-NEAR / 2.0, length + NEAR / 2.0];
        for (panel, v) in [(panel, [0.0, back + 1e-3]), (next, [width - back - 1e-3, width])] {
            let areas = less(&self.panels[panel].areas, &[axes.rectangle(u, v)?])?;
            if areas.is_empty() {
                return Err(Error::refused("a wall is too short for a bend with this radius at its sharp edge"));
            }
            self.panels[panel].areas = areas;
        }
        if self.ears {
            let before = &self.panels[next].areas;
            let v = [width - back - t - 1e-3, width];
            let reach = back + t;
            let both = [axes.rectangle([-reach, 0.0], v)?, axes.rectangle([length, length + reach], v)?];
            let after = less(before, &both)?;
            self.rounded[1] += (size(before)? - size(&after)?) * t;
            self.panels[next].areas = after;
        }
        self.creases.push((self.bends.len(), length, back));
        self.bends.push(Bend {
            at: axes.at,
            along: axes.along,
            width,
            angle: angle * side,
            radius,
            from: panel,
            to: Some(next),
            areas: vec![],
        });
        Ok(vec![other])
    }

    /// The end of a wall that lay in one plane with another one is no part of that one, once the bend has divided them. Such
    /// areas go, and for each a place on it is given, that has to lie on the wall whose end it is.
    fn ends(&mut self) -> Result<Vec<Vec3>> {
        let mut gone = Vec::new();
        for (number, panel) in self.panels.iter_mut().enumerate() {
            if panel.areas.len() < 2 || self.creases.is_empty() {
                continue;
            }
            let lines: Vec<_> = self
                .bends
                .iter()
                .filter(|bend| bend.from == number || bend.to == Some(number))
                .map(|bend| {
                    (
                        bend.axes(),
                        if bend.from == number { 0.0 } else { bend.width },
                        bend.axes().span(bend.areas.iter().flatten()),
                    )
                })
                .collect();
            let hangs = |borders: &Borders| {
                borders.iter().flatten().any(|(_, piece)| {
                    lines.iter().any(|(axes, v, [u, _])| {
                        let own = [piece.start_point(), piece.end_point()].map(|p| axes.local(down(p)));
                        way_of(piece).is_some()
                            && own.iter().all(|p| (p.y - v).abs() < NEAR)
                            && own[0].x.min(own[1].x) < u[1] - NEAR
                            && own[0].x.max(own[1].x) > u[0] + NEAR
                    })
                })
            };
            let (stay, go): (Vec<Borders>, Vec<Borders>) =
                std::mem::take(&mut panel.areas).into_iter().partition(hangs);
            panel.areas = stay;
            for area in area2d::join(&go.concat())? {
                let middle = area.centre;
                gone.push(self.frames[number].point(Vec3::new(middle.x, middle.y, self.rule.thickness)));
            }
        }
        Ok(gone)
    }

    /// The strips at sharp edges, once both walls beside each have lost what their other bends take: each is as long as both.
    fn close_creases(&mut self) -> Result<()> {
        let t = self.rule.thickness;
        for (number, length, back) in self.creases.clone() {
            let bend = &self.bends[number];
            let axes = bend.axes();
            let ranges = |panel: usize, v: f64| -> Vec<[f64; 2]> {
                let mut found = Vec::new();
                for (_, piece) in self.panels[panel].areas.iter().flatten().flatten() {
                    let own = [piece.start_point(), piece.end_point()].map(|p| axes.local(down(p)));
                    if way_of(piece).is_some() && own.iter().all(|p| (p.y - v).abs() < NEAR) {
                        found.push([own[0].x.min(own[1].x).max(0.0), own[0].x.max(own[1].x).min(length)]);
                    }
                }
                found
            };
            let others = ranges(bend.to.unwrap_or(bend.from), bend.width);
            let mut areas = Vec::new();
            let mut whole = 0.0;
            for one in ranges(bend.from, 0.0) {
                for two in &others {
                    let range = [one[0].max(two[0]), one[1].min(two[1])];
                    if range[1] - range[0] > 1e-3 {
                        areas.push(vec![axes.rectangle(range, [0.0, bend.width])?]);
                        whole += range[1] - range[0];
                    }
                }
            }
            if areas.is_empty() {
                return Err(Error::refused("a wall is too short for a bend with this radius at its sharp edge"));
            }
            // The corner between the tangents, less the ring of the bend
            let (radius, angle) = (bend.radius, bend.angle.abs());
            let corner = (angle / 2.0).tan() * (radius + t).powi(2);
            self.rounded[0] +=
                (corner - (angle / 2.0).tan() * radius * radius - angle / 2.0 * t * (2.0 * radius + t)) * whole;
            // Where the strip is shorter than the edge something of the corner is missing, or of the walls beside it
            self.rounded[1] += (length - whole).max(0.0) * (corner + back * t) + 1e-9;
            self.rounded[2] = self.rounded[2].max((radius + t) * (1.0 / (angle / 2.0).cos() - 1.0));
            self.bends[number].areas = areas;
        }
        Ok(())
    }
}

fn ring_closed() -> Error {
    Error::refused("the walls close in a ring: rip them open first")
}

/// The flat piece that becomes this one when the strip is rolled up.
fn unrolled(
    piece: &Segment,
    axis: &Frame,
    side: f64,
    axes: &Axes,
    turn: &impl Fn(Vec3) -> f64,
    angle: f64,
    width: f64,
) -> Result<Segment> {
    let flat = |p: Vec3| {
        let v = turn(p) / angle * width;
        // The two lines of the bend are met exactly
        let v = if v.abs() < 1e-7 {
            0.0
        } else if (v - width).abs() < 1e-7 {
            width
        } else {
            v
        };
        axes.point(axis.local(p).z * side, v)
    };
    let (from, to) = (flat(piece.start_point()), flat(piece.end_point()));
    let straight = match &piece.curve {
        Curve::Line { .. } => true,
        Curve::Circle { frame, .. } => frame.z.cross(axis.z).length() < SAME_WAY,
        _ => false,
    };
    if straight {
        return crate::flat::line(up(from), up(to));
    }
    let span = piece.end - piece.start;
    let [fit] = fitted(|s| {
        let [p, way, _] = piece.curve.derivatives(piece.start + span * s);
        let (own, way) = (axis.local(p), way * span);
        let out = own.x * own.x + own.y * own.y;
        let round = (own.x * way.dot(axis.y) - own.y * way.dot(axis.x)) / out;
        let flat_way = axes.along * (way.dot(axis.z) * side) + left(axes.along) * (round / angle * width);
        [(up(flat(p)), up(flat_way))]
    })?;
    Ok(fit)
}
