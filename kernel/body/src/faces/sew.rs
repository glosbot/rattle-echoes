// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A closed solid from pieces of surfaces whose borders lie side by side.
//!
//! 1. The ends of the borders that lie in one place become one corner.
//! 2. Two borders between the same corners, or two closed ones, are measured against each other: at the points of
//!    their facets and at three more between each two. Each is looked for near the place found before it, and only if
//!    that is farther than the limit, on the whole of the other. Within the limit they are one edge.
//! 3. The pieces are turned, neighbour by neighbour, until every edge is walked once in each direction. Then all look
//!    outwards or all inwards; the volume tells which.

use super::{Kept, made, sheet};
use crate::exact::{self, Edge, Face, Loop, Shell, Side};
use crate::{Body, Mesh, Shapes};
use geom::{Curve, DISTANCE, Segment, SplineSurface, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::sync::Arc;

/// How exactly a border follows what is drawn in the parameters of a surface, in millimetres.
const DRAWN: f64 = 1e-6;

/// The smallest limit that can be asked for, in millimetres. The boxes of the borders are not more exact.
const LEAST: f64 = 1e-9;

/// A piece of a surface with its borders.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// It may reach further than the piece.
    pub surface: Surface,
    /// Closed chains of curves in space, in millimetres: each curve begins where the one before ends. Seen against the
    /// normal of the surface, the piece lies on the left of them: an outline runs counter-clockwise, a hole clockwise.
    /// Which side of the piece is the outside of the solid is not said here; `sew` finds it.
    pub borders: Vec<Vec<Segment>>,
}

impl Piece {
    /// The piece inside an outline that is drawn in the parameters of the surface (u is x, v is y, z is 0), without the
    /// holes that the other chains go around. Their directions do not matter. The borders lie within 1e-6 mm of what is
    /// drawn, see `Surface::drawn`.
    pub fn outlined(surface: Surface, outline: &[Segment], holes: &[Vec<Segment>]) -> Result<Piece> {
        let mut borders = Vec::with_capacity(1 + holes.len());
        for (number, chain) in std::iter::once(outline).chain(holes.iter().map(|hole| &hole[..])).enumerate() {
            let left = area(chain)?;
            let mut border = Vec::with_capacity(chain.len());
            for path in chain {
                border.push(surface.drawn(path, DRAWN)?);
            }
            if (left > 0.0) != (number == 0) {
                border = border.iter().rev().map(Segment::reversed).collect();
            }
            borders.push(border);
        }
        Ok(Piece { surface, borders })
    }

    /// All of a spline surface. Where it is closed it has no border: a tube has two, one at each end. A side that
    /// shrinks to a point has none either.
    pub fn whole(surface: SplineSurface) -> Result<Piece> {
        surface.check().map_err(Error::refused)?;
        let (u, v) = (surface.domain_u(), surface.domain_v());
        let (round_u, round_v) = (surface.is_closed_u(), surface.is_closed_v());
        let segment = |curve: geom::Spline| {
            let (start, end) = curve.domain();
            let same = curve.points.iter().all(|p| (*p - curve.points[0]).length() < sheet::SAME);
            (!same).then(|| Segment { curve: Curve::Spline(Arc::new(curve)), start, end })
        };
        let bottom = segment(surface.line_at_v(v.0));
        let right = segment(surface.line_at_u(u.1));
        let top = segment(surface.line_at_v(v.1)).map(|side| side.reversed());
        let left = segment(surface.line_at_u(u.0)).map(|side| side.reversed());
        let chains = match (round_u, round_v) {
            (true, true) => Vec::new(),
            (true, false) => vec![vec![bottom], vec![top]],
            (false, true) => vec![vec![right], vec![left]],
            (false, false) => vec![vec![bottom, right, top, left]],
        };
        let chains = chains.into_iter().map(|chain| chain.into_iter().flatten().collect::<Vec<_>>());
        let borders = chains.filter(|chain| !chain.is_empty()).collect();
        Ok(Piece { surface: Surface::Spline(Arc::new(surface)), borders })
    }
}

/// Twice the area to the left of a closed chain of flat curves.
fn area(chain: &[Segment]) -> Result<f64> {
    let mut points: Vec<Vec2> = Vec::new();
    for path in chain {
        let steps = if let Curve::Spline(spline) = &path.curve { 4 * spline.points.len() } else { 32 };
        for i in 0..steps {
            let p = path.curve.point(path.start + (path.end - path.start) * i as f64 / steps as f64);
            points.push(Vec2::new(p.x, p.y));
        }
    }
    let Some(&first) = points.first() else { return Err(Error::refused("an outline without curves")) };
    let area: f64 = points.windows(2).map(|pair| (pair[0] - first).cross(pair[1] - first)).sum();
    if area == 0.0 || !area.is_finite() {
        return Err(Error::refused("an outline without an area"));
    }
    Ok(area)
}

/// What `sew` makes.
#[derive(Clone, Debug)]
pub struct Sewn {
    /// The faces with their common edges, as a file holds them.
    pub faces: exact::Body,
    /// The solid.
    pub body: Body,
    /// The largest distance between two borders that became one edge, in millimetres.
    pub gap: f64,
}

/// Joins the pieces along their borders to one closed solid.
///
/// Two curves become one edge when they run beside each other over their whole length, no more than `limit` millimetres
/// apart; the edge is the curve of the piece that comes first. A closed curve may begin at another place than its
/// partner; when another edge ends where one of them begins, that one becomes the edge. One curve does not become an
/// edge with two halves. Pieces are turned so that all look outwards. The triangles meet in points that lie as near to
/// both surfaces as they can, see `faces::body`.
///
/// Refused, with the place and the distance that was found: a border without a partner within the limit, one with
/// several, pieces that cannot all look outwards, pieces that make more than one shell, two closed curves that begin
/// in different places with other edges at both, a limit below 1e-9 mm.
pub fn sew(shapes: &mut Shapes, pieces: &[Piece], limit: f64) -> Result<Sewn> {
    if !(limit >= LEAST && limit.is_finite()) || pieces.is_empty() {
        return Err(Error::refused(format!("sew: there are no pieces, or the limit is below {LEAST} mm")));
    }
    let curves = Curves::new(pieces, limit)?;
    let (edges, gap) = curves.edges(limit)?;
    let flipped = turned(pieces.len(), &curves, &edges)?;
    let mut faces = curves.body(pieces, &edges, &flipped);
    let (mut body, outwards) = made(shapes, &faces, &Kept::nothing(&Mesh::default()))?;
    if !outwards {
        for face in &mut faces.faces {
            turn(face);
        }
        for t in &mut body.mesh.triangles {
            t.swap(1, 2);
        }
    }
    Ok(Sewn { faces, body, gap })
}

/// The face seen from its other side.
fn turn(face: &mut Face) {
    face.flipped = !face.flipped;
    for border in &mut face.loops {
        if let Loop::Edges(sides) = border {
            sides.reverse();
            for side in sides {
                side.forward = !side.forward;
            }
        }
    }
}

/// One curve of a border.
struct Own<'a> {
    piece: usize,
    curve: &'a Segment,
    /// The corners where it starts and ends; the same one twice for a closed curve.
    ends: [u32; 2],
    /// Points on it, close enough to show its shape.
    points: Vec<Vec3>,
    /// Its box.
    low: Vec3,
    high: Vec3,
}

/// The curves of all borders, border by border.
struct Curves<'a> {
    all: Vec<Own<'a>>,
    corners: Vec<Vec3>,
}

/// Two curves that are one edge.
struct Pair {
    curves: [usize; 2],
    /// They run in opposite directions.
    against: bool,
}

impl<'a> Curves<'a> {
    fn new(pieces: &'a [Piece], limit: f64) -> Result<Curves<'a>> {
        let mut all = Vec::new();
        let mut ends = Vec::new();
        for (piece, Piece { borders, .. }) in pieces.iter().enumerate() {
            for border in borders {
                for (i, curve) in border.iter().enumerate() {
                    let (end, next) = (curve.end_point(), border[(i + 1) % border.len()].start_point());
                    let open = (end - next).length();
                    if open.is_nan() || open > limit {
                        return Err(Error::refused(format!(
                            "sew: a border of piece {piece} is open by {open} mm at {}",
                            place(end)
                        )));
                    }
                    let at = looks(&curve.facets(DISTANCE, &[])?);
                    let points: Vec<Vec3> = at.iter().map(|t| curve.curve.point(*t)).collect();
                    let (low, high) = curve.bounds();
                    if !points.iter().all(|p| p.length().is_finite()) {
                        return Err(Error::refused(format!("sew: a border of piece {piece} has no end or no place")));
                    }
                    ends.extend([curve.start_point(), end]);
                    all.push(Own { piece, curve, ends: [0; 2], points, low, high });
                }
            }
        }
        let (corners, numbers) = corners(&ends, limit);
        for (i, own) in all.iter_mut().enumerate() {
            own.ends = [numbers[2 * i], numbers[2 * i + 1]];
            if own.ends[0] == own.ends[1] && own.curve.length() <= 2.0 * limit {
                return Err(Error::refused(format!(
                    "sew: an edge of piece {} at {} is shorter than the limit of {limit} mm",
                    own.piece,
                    place(corners[own.ends[0] as usize])
                )));
            }
        }
        Ok(Curves { all, corners })
    }

    /// Which curves belong together, and the largest distance between two of them.
    fn edges(&self, limit: f64) -> Result<(Vec<Pair>, f64)> {
        let mut partner: Vec<Option<usize>> = vec![None; self.all.len()];
        let mut pairs = Vec::new();
        let mut gap: f64 = 0.0;
        for i in 0..self.all.len() {
            for j in i + 1..self.all.len() {
                let (a, b) = (&self.all[i], &self.all[j]);
                if !a.may_be(b, limit) {
                    continue;
                }
                let apart = a.apart(b, limit);
                if apart > limit {
                    continue;
                }
                if partner[i].is_some() || partner[j].is_some() {
                    return Err(Error::refused(format!(
                        "sew: more than two borders meet along the edge at {}",
                        a.middle()
                    )));
                }
                (partner[i], partner[j]) = (Some(j), Some(i));
                gap = gap.max(apart);
                let curves = if self.first_leads(a, b)? { [i, j] } else { [j, i] };
                pairs.push(Pair { curves, against: a.against(b) });
            }
        }
        if let Some(i) = partner.iter().position(Option::is_none) {
            let own = &self.all[i];
            let others = (0..self.all.len()).filter(|j| *j != i && partner[*j].is_none());
            let nearest =
                others.map(|j| (own.apart(&self.all[j], limit), self.all[j].piece)).min_by(|a, b| a.0.total_cmp(&b.0));
            let nearest = match nearest {
                Some((apart, piece)) => format!("the nearest one, of piece {piece}, is up to {apart} mm away"),
                None => "there is no other one left".to_string(),
            };
            return Err(Error::refused(format!(
                "sew: a border of piece {} at {} has no partner within {limit} mm; {nearest}",
                own.piece,
                own.middle()
            )));
        }
        Ok((pairs, gap))
    }

    /// Whether the first of two curves that belong together becomes the edge, and not the second one.
    fn first_leads(&self, first: &Own, second: &Own) -> Result<bool> {
        if !first.closed() || first.ends == second.ends {
            return Ok(true);
        }
        let taken = |corner: u32| self.all.iter().any(|own| !own.closed() && own.ends.contains(&corner));
        match (taken(first.ends[0]), taken(second.ends[0])) {
            (true, true) => Err(Error::refused(format!(
                "sew: the closed edge at {} begins at different places in pieces {} and {}, and other edges end in both",
                first.middle(),
                first.piece,
                second.piece
            ))),
            (first, second) => Ok(first || !second),
        }
    }

    fn body(&self, pieces: &[Piece], pairs: &[Pair], flipped: &[bool]) -> exact::Body {
        // Of a closed edge only the corner where the first of the two curves begins is used
        let mut corners = Vec::new();
        let mut known: Vec<Option<u32>> = vec![None; self.corners.len()];
        let mut number = |corner: u32| {
            *known[corner as usize].get_or_insert_with(|| {
                corners.push(self.corners[corner as usize]);
                corners.len() as u32 - 1
            })
        };
        let mut sides = vec![Side { edge: 0, forward: true }; self.all.len()];
        let mut edges = Vec::with_capacity(pairs.len());
        for (edge, pair) in pairs.iter().enumerate() {
            let [first, second] = pair.curves;
            let own = &self.all[first];
            sides[first] = Side { edge: edge as u32, forward: true };
            sides[second] = Side { edge: edge as u32, forward: !pair.against };
            edges.push(Edge { curve: own.curve.clone(), start: number(own.ends[0]), end: number(own.ends[1]) });
        }
        let mut faces = Vec::with_capacity(pieces.len());
        let mut next = sides.into_iter();
        for (piece, flipped) in pieces.iter().zip(flipped) {
            let loops = piece.borders.iter().map(|border| Loop::Edges(next.by_ref().take(border.len()).collect()));
            let loops = loops.collect();
            let mut face =
                Face { name: String::new(), color: None, surface: piece.surface.clone(), flipped: false, loops };
            if *flipped {
                turn(&mut face);
            }
            faces.push(face);
        }
        let ends = |edge: &Edge| {
            let far = |corner: u32, p: Vec3| (corners[corner as usize] - p).length();
            far(edge.start, edge.curve.start_point()).max(far(edge.end, edge.curve.end_point()))
        };
        exact::Body {
            solid: true,
            shells: vec![Shell { closed: true, faces: (0..faces.len() as u32).collect() }],
            faces,
            gap: edges.iter().map(ends).fold(0.0, f64::max),
            edges,
            corners,
            ..exact::Body::default()
        }
    }
}

impl Own<'_> {
    fn closed(&self) -> bool {
        self.ends[0] == self.ends[1]
    }

    /// A point in its middle, for messages.
    fn middle(&self) -> String {
        place(self.points[self.points.len() / 2])
    }

    /// Whether the two can be one edge, as far as their ends and boxes tell.
    fn may_be(&self, other: &Own, limit: f64) -> bool {
        let ends = if self.closed() {
            other.closed()
        } else {
            self.ends == other.ends || self.ends == [other.ends[1], other.ends[0]]
        };
        let near = |a: Vec3, b: Vec3| {
            (a.x - b.x).abs() <= 2.0 * limit && (a.y - b.y).abs() <= 2.0 * limit && (a.z - b.z).abs() <= 2.0 * limit
        };
        ends && near(self.low, other.low) && near(self.high, other.high)
    }

    /// The largest distance from a point of one to the other curve.
    fn apart(&self, other: &Own, limit: f64) -> f64 {
        self.off(other, limit).max(other.off(self, limit))
    }

    /// The largest distance from a point of this one to the other curve.
    ///
    /// The border of a wavy surface has thousands of pieces, and a search looks at all of them for every point. The next
    /// point mostly lies beside the last one, so a walk along the curve comes first. A place that it finds within the
    /// limit answers the question; everywhere else the whole curve is searched.
    fn off(&self, other: &Own, limit: f64) -> f64 {
        let curve = other.curve;
        let (low, high) = (curve.start.min(curve.end), curve.start.max(curve.end));
        let far = |p: Vec3, t: f64| (curve.curve.point(t) - p).length();
        let mut last = low;
        let mut most: f64 = 0.0;
        for &p in &self.points {
            let walked = match &curve.curve {
                Curve::Spline(spline) => Some(spline.nearest_from(p, last).clamp(low, high)),
                _ => None,
            };
            last = walked.filter(|t| far(p, *t) <= limit).unwrap_or_else(|| curve.nearest(p));
            most = most.max(far(p, last));
        }
        most
    }

    /// Whether the other one, which lies beside this one, runs in the opposite direction.
    fn against(&self, other: &Own) -> bool {
        let sign = |curve: &Segment| if curve.end < curve.start { -1.0 } else { 1.0 };
        let way = |curve: &Segment, p: Vec3| curve.curve.tangent(curve.nearest(p)).unwrap_or(Vec3::ZERO) * sign(curve);
        let inner = &self.points[1..self.points.len() - 1];
        inner
            .iter()
            .step_by(inner.len().div_ceil(8))
            .map(|p| way(self.curve, *p).dot(way(other.curve, *p)))
            .sum::<f64>()
            < 0.0
    }
}

/// The parameters of the points of the facets, and three more between each two of them.
fn looks(facets: &[f64]) -> Vec<f64> {
    let between = |step: &[f64]| {
        let (from, width) = (step[0], step[1] - step[0]);
        [0.0, 0.25, 0.5, 0.75].map(|part| from + width * part)
    };
    facets.windows(2).flat_map(between).chain(facets.last().copied()).collect()
}

/// The ends that lie within the limit of each other as one corner, in the place of the first of them, and the number
/// of the corner of each end.
fn corners(ends: &[Vec3], limit: f64) -> (Vec<Vec3>, Vec<u32>) {
    let mut order: Vec<usize> = (0..ends.len()).collect();
    order.sort_by(|a, b| ends[*a].x.total_cmp(&ends[*b].x));
    let mut first: Vec<usize> = (0..ends.len()).collect();
    fn root(first: &[usize], mut i: usize) -> usize {
        while first[i] != i {
            i = first[i];
        }
        i
    }
    for (at, &i) in order.iter().enumerate() {
        for &j in order[..at].iter().rev().take_while(|j| ends[i].x - ends[**j].x <= limit) {
            if (ends[i] - ends[j]).length() <= limit {
                let (a, b) = (root(&first, i), root(&first, j));
                first[a.max(b)] = a.min(b);
            }
        }
    }
    let (mut corners, mut numbers) = (Vec::new(), Vec::<u32>::new());
    for (i, end) in ends.iter().enumerate() {
        let first = root(&first, i);
        if first == i {
            corners.push(*end);
        }
        numbers.push(if first == i { corners.len() as u32 - 1 } else { numbers[first] });
    }
    (corners, numbers)
}

/// Which pieces have to be turned so that all look to the same side of the skin.
fn turned(count: usize, curves: &Curves, pairs: &[Pair]) -> Result<Vec<bool>> {
    let mut beside: Vec<Vec<(usize, bool)>> = vec![Vec::new(); count];
    for pair in pairs {
        let [a, b] = pair.curves.map(|i| curves.all[i].piece);
        if a == b && !pair.against {
            return Err(Error::refused(format!("sew: piece {a} runs twice along an edge in the same direction")));
        }
        beside[a].push((b, !pair.against));
        beside[b].push((a, !pair.against));
    }
    let mut result: Vec<Option<bool>> = vec![None; count];
    result[0] = Some(false);
    let mut waiting = vec![0];
    while let Some(piece) = waiting.pop() {
        let own = result[piece] == Some(true);
        for &(other, differs) in &beside[piece] {
            match result[other] {
                None => {
                    result[other] = Some(own != differs);
                    waiting.push(other);
                }
                Some(known) if known != (own != differs) => {
                    return Err(Error::refused(format!(
                        "sew: pieces {piece} and {other} cannot both look outwards, the skin has only one side"
                    )));
                }
                Some(_) => {}
            }
        }
    }
    if let Some(piece) = result.iter().position(Option::is_none) {
        return Err(Error::refused(format!("sew: piece {piece} does not hang together with piece 0")));
    }
    Ok(result.into_iter().map(|flipped| flipped == Some(true)).collect())
}

fn place(p: Vec3) -> String {
    format!("({:.4}, {:.4}, {:.4})", p.x, p.y, p.z)
}
