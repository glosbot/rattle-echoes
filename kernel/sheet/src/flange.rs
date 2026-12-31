// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Flanges at the edges of a sheet: one bend, or a chain of bends, that begins at a free edge.

use crate::flat::{Axes, FAR, NEAR, both, down, less, polygon, up};
use crate::part::{Bend, Panel, Sheet, way_of};
use crate::rule::{Relief, ReliefShape, TEAR, to_corner};
use area2d::Border;
use geom::Curve;
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::{FRAC_PI_2, PI};

/// A free straight edge of a panel in the flat pattern. The sheet lies to the left of the way from `start` to `end`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    /// The panel, as a place in [`Sheet::panels`].
    pub panel: usize,
    /// Where it begins, in the flat pattern.
    pub start: Vec2,
    /// Where it ends.
    pub end: Vec2,
}

/// From where the height of a flange is measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Datum {
    /// From the corner that the outer sides of the two legs would have without the radius. For less than half a turn.
    Outer,
    /// From the corner of their inner sides. For less than half a turn.
    Inner,
    /// From the line where the bend ends: the height is the length of the flat leg.
    Leg,
}

/// Where the bend begins, as seen from the edge at which the flange is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    /// The sharp outer corner lies in the edge: the part does not grow. For less than half a turn.
    Inside,
    /// The sharp inner corner lies in the edge: the flange stands beside it. For less than half a turn.
    Outside,
    /// The bend begins in the edge.
    Adjacent,
    /// The outermost place of the bend lies above the edge. For any angle, and so for hems.
    Tangent,
}

/// How much of the edge a flange takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Extent {
    /// All of it.
    Full,
    /// This width in the middle, in millimetres.
    Middle(f64),
    /// All but these lengths at the start and at the end of the edge. Below 0 the flange reaches beyond the edge.
    Offsets(f64, f64),
}

/// A flange at an edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flange {
    /// By how much the sheet turns, in radians: above 0 up, to its upper side, below 0 down.
    pub angle: f64,
    /// In millimetres, measured as `datum` says.
    pub height: f64,
    /// See [`Datum`].
    pub datum: Datum,
    /// See [`Position`].
    pub position: Position,
    /// See [`Extent`].
    pub extent: Extent,
    /// The inner radius; the one of the rule when there is none.
    pub radius: Option<f64>,
    /// The cut beside the bend where the edge goes on; the one of the rule when there is none.
    pub relief: Option<Relief>,
    /// By how much the two sides of the leg lean inwards, at the start and at the end of the edge, in radians. Below 0 the
    /// leg grows wider.
    pub lean: [f64; 2],
}

impl Flange {
    /// A quarter turn up along the whole edge, measured outside, that keeps the size of the part.
    pub fn new(height: f64) -> Flange {
        Flange {
            angle: FRAC_PI_2,
            height,
            datum: Datum::Outer,
            position: Position::Inside,
            extent: Extent::Full,
            radius: None,
            relief: None,
            lean: [0.0; 2],
        }
    }
}

/// One bend of a chain and the flat leg behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    /// By how much the sheet turns, in radians, above 0 up. The upper side stays the same one along the chain.
    pub angle: f64,
    /// The inner radius of the bend, in millimetres.
    pub radius: f64,
    /// The length of the flat leg behind the bend, in millimetres. 0 only for the last one, whose sheet ends in the bend.
    pub length: f64,
}

/// A chain of bends at an edge.
#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
    /// One after the other from the edge on.
    pub legs: Vec<Leg>,
    /// Where the first bend begins.
    pub position: Position,
    /// How much of the edge it takes.
    pub extent: Extent,
    /// The cut beside the first bend; the one of the rule when there is none.
    pub relief: Option<Relief>,
    /// How the sides of the last leg lean, as in [`Flange::lean`].
    pub lean: [f64; 2],
}

impl Edge {
    /// Axes that begin at the end of the edge and lead back to its start: outside lies to the left.
    pub(crate) fn axes(&self) -> Result<Axes> {
        Axes::new(self.end, self.start - self.end)
    }

    /// In millimetres.
    pub fn length(&self) -> f64 {
        (self.end - self.start).length()
    }
}

impl Sheet {
    /// All free straight edges, panel by panel: what no bend goes on from. Edges of holes are among them.
    pub fn edges(&self) -> Result<Vec<Edge>> {
        let mut edges = Vec::new();
        for (i, panel) in self.panels.iter().enumerate() {
            for (_, piece) in panel.areas.iter().flatten().flatten() {
                let Some((way, _)) = way_of(piece) else { continue };
                let (start, end) = (down(piece.start_point()), down(piece.end_point()));
                let is_bent = self.bends_of(i).any(|b| {
                    let bend = &self.bends[b];
                    let (v, forwards) = if bend.from == i { (0.0, false) } else { (bend.width, true) };
                    let ends = [start, end].map(|p| bend.axes().local(p));
                    let [[low, high], _] = bend.axes().span(bend.areas.iter().flatten());
                    let is_beside = ends[0].x.max(ends[1].x) > low + NEAR && ends[0].x.min(ends[1].x) < high - NEAR;
                    is_beside && ends.iter().all(|p| (p.y - v).abs() < NEAR) && (way.dot(bend.along) > 0.0) == forwards
                });
                if !is_bent {
                    edges.push(Edge { panel: i, start, end });
                }
            }
        }
        Ok(edges)
    }

    /// The free edge nearest to a point in space, near which the folded sheet has it. The middle of the thickness counts.
    pub fn edge_near(&self, point: Vec3) -> Result<Edge> {
        if !point.is_finite() {
            return Err(Error::refused("a place that is no number"));
        }
        let frames = self.frames(&self.folded())?;
        let mut best: Option<(f64, Edge)> = None;
        for edge in self.edges()? {
            let place = |p: Vec2| frames[edge.panel].point(up(p) + Vec3::Z * (self.rule.thickness / 2.0));
            let (a, b) = (place(edge.start), place(edge.end));
            let along = ((point - a).dot(b - a) / (b - a).dot(b - a)).clamp(0.0, 1.0);
            // Of two edges that meet at the nearest corner the one counts that points past it less
            let middle = (point - (a + b) * 0.5).length() * 1e-9;
            let distance = (a + (b - a) * along - point).length() + middle;
            if best.is_none_or(|(least, _)| distance < least) {
                best = Some((distance, edge));
            }
        }
        best.map(|(_, edge)| edge).ok_or_else(|| Error::refused("the sheet has no free straight edge"))
    }

    /// The free edge nearest to a point of the flat pattern.
    pub fn edge_at(&self, flat: Vec2) -> Result<Edge> {
        if !(flat.x.is_finite() && flat.y.is_finite()) {
            return Err(Error::refused("a place that is no number"));
        }
        let mut best: Option<(f64, Edge)> = None;
        for edge in self.edges()? {
            let axes = edge.axes()?;
            let p = axes.local(flat);
            let distance = Vec2::new(p.x - p.x.clamp(0.0, edge.length()), p.y).length();
            if best.is_none_or(|(least, _)| distance < least) {
                best = Some((distance, edge));
            }
        }
        best.map(|(_, edge)| edge).ok_or_else(|| Error::refused("the sheet has no free straight edge"))
    }

    /// The sheet with a flange at an edge. The new panel is the last one of [`Sheet::panels`].
    ///
    /// Refused: a height that ends within the bend, a position or a datum that needs a corner where the sheet turns by half a
    /// turn or more, a flange wider than the edge allows, one whose flat pattern would lie on another part.
    pub fn flange(&self, edge: &Edge, flange: &Flange) -> Result<Sheet> {
        self.chain(edge, &self.flange_chain(flange)?)
    }

    pub(crate) fn flange_chain(&self, flange: &Flange) -> Result<Chain> {
        let radius = flange.radius.unwrap_or(self.rule.radius);
        let length = flange.height
            - match flange.datum {
                Datum::Leg => 0.0,
                Datum::Inner => to_corner(flange.angle, radius)?,
                Datum::Outer => to_corner(flange.angle, radius + self.rule.thickness)?,
            };
        if !(length > NEAR) {
            return Err(Error::refused(format!(
                "a flange of {} mm ends within its bend: its leg would be {length:.4} mm long",
                flange.height
            )));
        }
        Ok(Chain {
            legs: vec![Leg { angle: flange.angle, radius, length }],
            position: flange.position,
            extent: flange.extent,
            relief: flange.relief,
            lean: flange.lean,
        })
    }

    /// How far before the edge the first bend of a chain begins, in millimetres.
    pub(crate) fn setback(&self, first: &Leg, position: Position) -> Result<f64> {
        let outer = first.radius + self.rule.thickness;
        match position {
            Position::Adjacent => Ok(0.0),
            Position::Inside => to_corner(first.angle, outer),
            Position::Outside => to_corner(first.angle, first.radius),
            Position::Tangent if first.angle.abs() >= FRAC_PI_2 => Ok(outer),
            Position::Tangent => Ok(outer * first.angle.abs().sin()),
        }
    }

    /// The sheet with a chain of bends at an edge: a hem, a hook, a rim. Each leg becomes a panel of its own.
    pub fn chain(&self, edge: &Edge, chain: &Chain) -> Result<Sheet> {
        let first = chain.legs.first().ok_or_else(|| Error::refused("a chain without a bend"))?;
        let back = self.setback(first, chain.position)?;
        let length = edge.length();
        let [from, to] = match chain.extent {
            Extent::Full => [0.0, length],
            Extent::Middle(width) => [(length - width) / 2.0, (length + width) / 2.0],
            Extent::Offsets(start, end) => [end, length - start],
        };
        self.attached(edge, chain, back, [from, to])
    }

    /// The same for a range that is known already, counted from the end of the edge.
    pub(crate) fn attached(&self, edge: &Edge, chain: &Chain, back: f64, range: [f64; 2]) -> Result<Sheet> {
        self.is_free(edge)?;
        if !(range[1] - range[0] > NEAR && range.iter().all(|u| u.is_finite())) {
            return Err(Error::refused("nothing of the edge is left for a flange"));
        }
        if !(range.iter().all(|u| u.abs() <= FAR) && chain.legs.iter().all(|leg| !(leg.length > FAR))) {
            return Err(Error::refused("a flange goes too far: more than 1e9 mm"));
        }
        if range[1] <= NEAR || range[0] >= edge.length() - NEAR {
            return Err(Error::refused("the flange does not touch its edge"));
        }
        let axes = edge.axes()?;
        let mut sheet = self.clone();
        // What the bend takes from the panel, and the cuts beside it
        let mut away: Vec<Border> = Vec::new();
        let panel = &self.panels[edge.panel].areas;
        let relief = chain.relief.unwrap_or(self.rule.relief);
        // One that is torn has no width or depth of its own
        let sizes = [relief.width, relief.depth];
        if relief.shape != ReliefShape::Tear && !sizes.iter().all(|x| (0.0..1e6).contains(x)) {
            return Err(Error::refused(format!(
                "a relief {} mm wide and {} mm deep: its sizes are 0 or more",
                relief.width, relief.depth
            )));
        }
        if back > NEAR {
            away.push(axes.rectangle(range, [-back, 0.0])?);
        }
        for (u, side) in [(range[0], -1.0), (range[1], 1.0)] {
            // Only where the sheet goes on beside the flange
            let beside = if back > NEAR {
                axes.rectangle([u, u + side * 1e-2], [-back * 0.99, 0.0])?
            } else {
                axes.rectangle([u + side * 5e-3, u + side * 1e-2], [-1e-3, 0.0])?
            };
            if both(panel, &[beside])?.is_empty() {
                continue;
            }
            let cut = relief_cut(&axes, &relief, u, side, back)?;
            match cut {
                Some(cut) => away.push(cut),
                None if back > NEAR => {
                    return Err(Error::refused("a bend within the sheet needs a relief cut with a width beside it"));
                }
                None => {}
            }
        }
        let areas = less(panel, &away)?;
        sheet.panels[edge.panel].areas = areas;
        let start = Axes { at: axes.point(0.0, -back), ..axes };
        let (mut from, mut v) = (edge.panel, 0.0);
        for (i, leg) in chain.legs.iter().enumerate() {
            let is_last = i + 1 == chain.legs.len();
            let width = self.rule.width(leg.angle, leg.radius)?;
            if !(leg.length > NEAR || (is_last && leg.length == 0.0)) {
                return Err(Error::refused(format!("a leg of {} mm between two bends", leg.length)));
            }
            let next = sheet.panels.len();
            let to = (leg.length > 0.0).then_some(next);
            sheet.bends.push(Bend {
                at: start.point(0.0, v),
                along: start.along,
                width,
                angle: leg.angle,
                radius: leg.radius,
                from,
                to,
                areas: vec![vec![start.rectangle(range, [v, v + width])?]],
            });
            v += width;
            if to.is_some() {
                let lean = if is_last { chain.lean } else { [0.0; 2] };
                if !lean.iter().all(|a| a.abs() < FRAC_PI_2 - 1e-6) {
                    return Err(Error::refused("the side of a flange leans by less than a quarter turn"));
                }
                // The start of the edge lies at the far end of the range
                let by = lean.map(|a| a.tan() * leg.length);
                let (low, high) = (range[0] + by[1], range[1] - by[0]);
                if high - low < -NEAR {
                    return Err(Error::refused("the sides of the flange lean so much that they cross"));
                }
                let end = v + leg.length;
                let corners = [(range[0], v), (range[1], v), (high.max(low), end), (low, end)];
                sheet.panels.push(Panel { areas: vec![vec![polygon(&corners.map(|(u, v)| start.point(u, v)))?]] });
                v = end;
            }
            from = next;
        }
        sheet.checked()
    }

    pub(crate) fn is_free(&self, edge: &Edge) -> Result<()> {
        let same = |a: Vec2, b: Vec2| (a - b).length() < 1e-4;
        let is_it =
            |other: &Edge| other.panel == edge.panel && same(other.start, edge.start) && same(other.end, edge.end);
        if self.edges()?.iter().any(is_it) {
            Ok(())
        } else {
            Err(Error::refused("the sheet has no such free edge; ask it again after each step"))
        }
    }
}

/// The relief cut beside a bend, from the edge to behind the line where the bend begins. `side` tells to which side of `u`
/// it lies.
fn relief_cut(axes: &Axes, relief: &Relief, u: f64, side: f64, back: f64) -> Result<Option<Border>> {
    let Relief { shape, width, depth } = *relief;
    if shape == ReliefShape::Tear {
        let cut = axes.rectangle([u, u + side * TEAR], [-back, NEAR]);
        return if back > NEAR { cut.map(Some) } else { Ok(None) };
    }
    if !(width > NEAR && back + depth > NEAR) {
        return Ok(None);
    }
    let (deep, far) = (-back - depth, u + side * width);
    let point = |u: f64, v: f64| axes.point(u, v);
    match shape {
        ReliefShape::Straight | ReliefShape::Tear => axes.rectangle([u, far], [deep, 0.0]).map(Some),
        ReliefShape::Pointed => {
            let corners =
                [point(u, 0.0), point(u, -back), point((u + far) / 2.0, deep), point(far, -back), point(far, 0.0)];
            let corners = if back > NEAR { corners.to_vec() } else { vec![corners[0], corners[2], corners[4]] };
            polygon(&corners).map(Some)
        }
        ReliefShape::Round => {
            let radius = width / 2.0;
            if back + depth < radius + NEAR {
                return Err(Error::refused("a round relief is at least as deep as its radius"));
            }
            let ground = deep + radius;
            let slot = axes.rectangle([u, far], [ground, 0.0])?;
            let mut border: Border = Vec::new();
            let centre = point((u + far) / 2.0, ground);
            for (number, piece) in slot {
                let middle = down((piece.start_point() + piece.end_point()) * 0.5);
                if (middle - centre).length() > NEAR {
                    border.push((number, piece));
                    continue;
                }
                let frame = geom::Frame { origin: up(centre), ..geom::Frame::WORLD };
                let way = down(piece.start_point()) - centre;
                let start = way.y.atan2(way.x);
                border.push((0, geom::Segment { curve: Curve::Circle { frame, radius }, start, end: start + PI }));
            }
            Ok(Some(border))
        }
    }
}
