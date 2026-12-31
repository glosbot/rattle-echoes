// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The borders of an area as rings of points, and the triangles between them. All steps that push, turn or carry an
//! area along start here.

use area2d::triangulate;
use geom::{Curve, DISTANCE, Frame, Segment};
use num::{Error, Matrix, Result, Vec2, Vec3};
use sketch::Border;
use std::collections::BTreeMap;

/// Places closer together than this, in millimetres, are one.
pub(crate) const SAME: f64 = 1e-6;
/// Facets stay within a tenth of the thinnest wall or gap, so that its two sides never meet. Only what is thinner than
/// this, in millimetres, needs finer ones than `DISTANCE`.
const THIN: f64 = 10.0 * DISTANCE;

pub(crate) struct Outline {
    /// In the plane of the sketch.
    pub points: Vec<Vec2>,
    pub sides: Vec<Side>,
    /// They fill the area, counter-clockwise seen from the side to which z points.
    pub triangles: Vec<[u32; 3]>,
    /// How far the finest facets may lie from their curve.
    pub distance: f64,
}

/// One piece of a border.
pub(crate) struct Side {
    /// The place of its piece among those of all borders.
    pub number: usize,
    pub piece: Segment,
    /// Its points from end to end; the area lies to the left. The first point is the last one again when the piece is a
    /// whole border that nothing touches at its start.
    pub points: Vec<u32>,
    /// The side that goes on from its last point; at the end of an open outline the side itself.
    pub next: usize,
}

/// The borders of an area without the small gaps that `area2d::closed` closes. Larger ones are refused, and so are
/// borders that cross themselves or each other. The steps start with it.
pub(crate) fn closed(borders: &[Border]) -> Result<Vec<Border>> {
    let closed = borders.iter().map(|border| area2d::closed(border)).collect::<Result<Vec<Border>>>()?;
    area2d::check_area(&closed)?;
    Ok(closed)
}

/// The same for the outlines of a surface body, which may be open: a line leads from the end of an open one back to its
/// start and goes again. Outlines that cross or touch themselves or each other are refused.
pub(crate) fn joined(borders: &[Border]) -> Result<Vec<Border>> {
    let one = |border: &Border| {
        let (Some((_, first)), Some((_, last))) = (border.first(), border.last()) else {
            return area2d::closed(border);
        };
        let (from, back) = (last.end_point(), first.start_point() - last.end_point());
        let length = back.length();
        if length <= area2d::OPEN {
            return area2d::closed(border);
        }
        let mut whole = border.clone();
        whole.push((
            0,
            Segment { curve: Curve::Line { origin: from, direction: back / length }, start: 0.0, end: length },
        ));
        let mut whole = area2d::closed(&whole)?;
        whole.pop();
        Ok(whole)
    };
    let joined = borders.iter().map(one).collect::<Result<Vec<Border>>>()?;
    area2d::check_lines(&joined)?;
    Ok(joined)
}

/// What an outline is made for.
#[derive(Clone, Copy, PartialEq)]
enum For {
    /// An area that is pushed along its normal.
    Push,
    /// An area that is turned around the y axis.
    Turn,
    /// A surface body: the outlines need not close and have no inside.
    Wall,
    /// The outlines of a surface body that are turned around the y axis.
    TurnedWall,
}

impl For {
    fn turns(self) -> bool {
        matches!(self, For::Turn | For::TurnedWall)
    }

    fn is_open(self) -> bool {
        matches!(self, For::Wall | For::TurnedWall)
    }
}

/// A line or an arc?
pub(crate) fn plain(piece: &Segment) -> bool {
    matches!(piece.curve, Curve::Line { .. } | Curve::Circle { .. })
}

impl Side {
    /// A border of its own that nothing touches.
    pub fn whole(&self) -> bool {
        self.points[0] == self.points[self.points.len() - 1]
    }

    /// Does the outline go on in the same direction, within 1 degree? There nobody can find the border between the two
    /// surfaces afterwards, so the step has to store it.
    pub fn touches(&self, next: &Side) -> bool {
        let heading = |piece: &Segment, t: f64| {
            let tangent = piece.curve.tangent(t)?;
            Some(if piece.end < piece.start { -tangent } else { tangent })
        };
        match (heading(&self.piece, self.piece.end), heading(&next.piece, next.piece.start)) {
            (Some(a), Some(b)) => a.cross(b).length() < 1f64.to_radians().sin() && a.dot(b) > 0.0,
            _ => false,
        }
    }
}

impl Outline {
    /// The borders of an area, `closed`: the outer one counter-clockwise, holes clockwise. Where the points of a curve
    /// stand depends on where `place` puts it in space.
    pub fn new(borders: &[Border], place: &Frame) -> Result<Outline> {
        Outline::build(borders, place, For::Push, None)
    }

    /// The same without triangles, for the outlines of a surface body, `joined`.
    pub fn wall(borders: &[Border], place: &Frame) -> Result<Outline> {
        Outline::build(borders, place, For::Wall, None)
    }

    /// The same, but all curves get the finest facets that one place needs, or those that stay within `distance` if
    /// they are finer. A surface that has edges in several outlines needs that.
    pub fn even(borders: &[Border], place: &Frame, distance: f64) -> Result<Outline> {
        Outline::build(borders, place, For::Push, Some(distance))
    }

    /// The same for an area that is turned around the y axis, or without `solid` for the outlines of a surface body,
    /// `joined`. That makes lines round too, all but the level ones, and as they share their circles, everything gets
    /// the finest facets that one place needs.
    pub fn turned(borders: &[Border], place: &Frame, solid: bool) -> Result<Outline> {
        Outline::build(borders, place, if solid { For::Turn } else { For::TurnedWall }, Some(DISTANCE))
    }

    fn build(borders: &[Border], place: &Frame, aim: For, even: Option<f64>) -> Result<Outline> {
        let all: Vec<&Segment> = borders.iter().flatten().map(|(_, piece)| piece).collect();
        let mut corners = Corners::new(&all)?;
        // A piece that is hardly longer than nothing vanishes in its corner.
        let kept = |i: &usize| corners.ends[*i][0] != corners.ends[*i][1] || all[*i].length() > 4.0 * SAME;
        let (mut pieces, mut ends, mut next, mut halfway) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut numbers = Vec::new();
        let mut from = 0;
        for border in borders {
            let first = pieces.len();
            for i in (from..from + border.len()).filter(kept) {
                let (piece, [start, end]) = (all[i], corners.ends[i]);
                if start == end && corners.shared(i) {
                    // A whole circle that is touched at its start needs a point there. In halves it gets one.
                    let middle = (piece.start + piece.end) / 2.0;
                    let half = (corners.places.len() + halfway.len()) as u32;
                    halfway.push(flat(piece.curve.point(middle))?);
                    pieces
                        .extend([Segment { end: middle, ..piece.clone() }, Segment { start: middle, ..piece.clone() }]);
                    ends.extend([[start, half], [half, end]]);
                    next.push(pieces.len() - 1);
                    numbers.push(i);
                } else {
                    pieces.push(piece.clone());
                    ends.push([start, end]);
                }
                next.push(pieces.len());
                numbers.push(i);
            }
            if pieces.len() > first {
                let last = pieces.len() - 1;
                next[last] = if aim.is_open() && ends[last][1] != ends[first][0] { last } else { first };
            }
            from += border.len();
        }
        if pieces.is_empty() {
            return Err(Error::refused("the outline has no curves"));
        }
        corners.ends = ends;
        corners.places.append(&mut halfway);
        if next.iter().enumerate().any(|(i, &next)| next != i && corners.ends[i][1] != corners.ends[next][0]) {
            return Err(Error::broken("the outline of a step was not closed before"));
        }
        let level = |piece: &Segment| (piece.end_point() - piece.start_point()).y.abs() <= SAME;
        let round = |piece: &Segment| !matches!(piece.curve, Curve::Line { .. }) || aim.turns() && !level(piece);
        let distances = thinnest(&pieces, &corners, round)?.into_iter().map(|thin| (thin / 10.0).clamp(SAME, DISTANCE));
        let mut distances: Vec<f64> = distances.collect();
        let mut distance = distances.iter().copied().fold(even.unwrap_or(DISTANCE), f64::min);
        if even.is_some() {
            distances.fill(distance);
        }
        let space = Matrix { x: place.x, y: place.y, z: place.z, origin: place.origin };
        let there = pieces.iter().map(|piece| piece.moved(&space)).collect::<Option<Vec<_>>>();
        let there = there.ok_or_else(|| Error::argument("the axes of a sketch do not fit"))?;
        // How far the facets of two curves can reach over each other when the curves only touch.
        let mut reach = 2.0 * DISTANCE;
        loop {
            let points = corners.places.clone();
            let mut outline = Outline { points, sides: Vec::new(), triangles: Vec::new(), distance };
            for (i, piece) in pieces.iter().enumerate() {
                let points = outline.walk(piece, &there[i].facets(distances[i], &[])?, corners.ends[i])?;
                outline.sides.push(Side { number: numbers[i], piece: piece.clone(), points, next: next[i] });
            }
            outline.tidy();
            if aim.is_open() {
                return if outline.turns_round() {
                    Err(Error::refused("two outlines of a surface body begin or end in the same corner"))
                } else {
                    Ok(outline)
                };
            }
            let filled = triangulate(&outline.points, &outline.rings())?;
            if filled.fault <= SAME {
                outline.triangles = filled.triangles;
                outline.separate()?;
                return Ok(outline);
            }
            if filled.fault > reach || reach < 2.0 * SAME || !pieces.iter().any(round) {
                return Err(Error::refused(format!("the outline crosses itself by {} mm", filled.fault)));
            }
            // Perhaps only the facets cross, beside a corner where two curves leave in the same direction.
            reach /= 4.0;
            distance = (distance / 4.0).max(SAME);
            distances.iter_mut().for_each(|distance| *distance = (*distance / 4.0).max(SAME));
        }
    }

    /// Puts the points of a piece between its corners into the list.
    fn walk(&mut self, piece: &Segment, stops: &[f64], ends: [u32; 2]) -> Result<Vec<u32>> {
        let mut put = |stops: &[f64]| -> Result<Vec<u32>> {
            let first = self.points.len() as u32;
            for t in stops {
                self.points.push(flat(piece.curve.point(*t))?);
            }
            Ok((first..self.points.len() as u32).collect())
        };
        let last = stops.len() - 1;
        if ends[0] == ends[1] {
            // Nothing begins or ends here, so its points stand where every such circle has them. The last one is the
            // first one a turn later; it is left out at the same end whichever way the circle is walked.
            let mut points = put(if piece.end < piece.start { &stops[1..] } else { &stops[..last] })?;
            points.push(points[0]);
            return Ok(points);
        }
        Ok([vec![ends[0]], put(&stops[1..last])?, vec![ends[1]]].concat())
    }

    /// Leaves out the points that no side uses, such as the start of a whole circle.
    fn tidy(&mut self) {
        let mut numbers = vec![None; self.points.len()];
        let mut used = Vec::new();
        for point in self.sides.iter_mut().flat_map(|side| &mut side.points) {
            let place = *point as usize;
            *point = *numbers[place].get_or_insert_with(|| {
                used.push(self.points[place]);
                used.len() as u32 - 1
            });
        }
        self.points = used;
    }

    /// Do two sides begin in one corner, or end there? The walls above them would face different ways.
    fn turns_round(&self) -> bool {
        let mut used = vec![[false; 2]; self.points.len()];
        self.sides.iter().any(|side| {
            let ends = [side.points[0], side.points[side.points.len() - 1]];
            (0..2).any(|end| std::mem::replace(&mut used[ends[end] as usize][end], true))
        })
    }

    /// The numbers of the points of each border.
    pub fn rings(&self) -> Vec<Vec<u32>> {
        let mut rings = Vec::new();
        let mut first = 0;
        while first < self.sides.len() {
            let mut ring = Vec::new();
            let mut at = first;
            loop {
                let side = &self.sides[at];
                ring.extend_from_slice(&side.points[..side.points.len() - 1]);
                if side.next <= at {
                    break;
                }
                at = side.next;
            }
            rings.push(ring);
            first = at + 1;
        }
        rings
    }

    /// Where borders touch in a corner, several parts of the area meet there. Each gets its own point, so that what is
    /// made from the area is closed around every part.
    fn separate(&mut self) -> Result<()> {
        let mut starts = vec![0; self.points.len()];
        for side in &self.sides {
            starts[side.points[0] as usize] += 1;
        }
        if starts.iter().all(|count| *count <= 1) {
            return Ok(());
        }
        let shared = |point: u32| starts[point as usize] > 1;
        // The triangle to the left of each edge that leaves a shared point, and the side that comes in along it.
        let old = self.triangles.clone();
        let mut left = BTreeMap::new();
        for (i, t) in old.iter().enumerate() {
            for k in (0..3).filter(|k| shared(t[*k])) {
                left.insert((t[k], t[(k + 1) % 3]), (i, k));
            }
        }
        let mut incoming = BTreeMap::new();
        let mut outgoing = Vec::new();
        for (i, side) in self.sides.iter().enumerate() {
            let last = side.points.len() - 1;
            if shared(side.points[last]) {
                incoming.insert((side.points[last], side.points[last - 1]), i);
            }
            if shared(side.points[0]) {
                outgoing.push((side.points[0], side.points[1], i));
            }
        }
        let mut taken = vec![false; self.points.len()];
        for (point, mut next, side) in outgoing {
            let own = if taken[point as usize] {
                self.points.push(self.points[point as usize]);
                self.points.len() as u32 - 1
            } else {
                point
            };
            taken[point as usize] = true;
            self.sides[side].points[0] = own;
            loop {
                let Some((i, k)) = left.remove(&(point, next)) else {
                    return Err(Error::broken("the triangles of an outline do not fit around a corner"));
                };
                self.triangles[i][k] = own;
                next = old[i][(k + 2) % 3];
                if let Some(side) = incoming.get(&(point, next)) {
                    let points = &mut self.sides[*side].points;
                    let last = points.len() - 1;
                    points[last] = own;
                    break;
                }
            }
        }
        Ok(())
    }
}

/// The places where pieces begin and end. All ends in one place get one point, bit for bit the same.
struct Corners {
    places: Vec<Vec2>,
    /// For each piece the numbers of its start and its end in `places`.
    ends: Vec<[u32; 2]>,
    /// How many ends lie in each place.
    count: Vec<u32>,
}

impl Corners {
    fn new(pieces: &[&Segment]) -> Result<Corners> {
        let mut all = Vec::with_capacity(2 * pieces.len());
        for piece in pieces {
            for t in [piece.start, piece.end] {
                // The origin of a line is a point that somebody drew; everywhere else rounding has changed last digits.
                let rank = match piece.curve {
                    Curve::Line { .. } if t == 0.0 => 0,
                    Curve::Line { .. } => 1,
                    _ => 2,
                };
                all.push((rank, flat(piece.curve.point(t))?));
            }
        }
        // The best number first. The order does not depend on which way the pieces are walked, so two areas on both
        // sides of the same curves get the same corners.
        let mut order: Vec<usize> = (0..all.len()).collect();
        order.sort_by(|a, b| {
            let ((a_rank, a), (b_rank, b)) = (all[*a], all[*b]);
            a_rank.cmp(&b_rank).then(a.x.total_cmp(&b.x)).then(a.y.total_cmp(&b.y))
        });
        let cell = |p: Vec2| ((p.x / SAME).floor() as i64, (p.y / SAME).floor() as i64);
        let mut known: BTreeMap<(i64, i64), Vec<u32>> = BTreeMap::new();
        let mut corners = Corners { places: Vec::new(), ends: vec![[0; 2]; pieces.len()], count: Vec::new() };
        for i in order {
            let p = all[i].1;
            let (x, y) = cell(p);
            let around = (-1..2).flat_map(|dx| (-1..2).map(move |dy| (x + dx, y + dy)));
            let near = around.filter_map(|cell| known.get(&cell)).flatten().copied();
            let near = near.filter(|n| (corners.places[*n as usize] - p).length() <= SAME).min();
            let number = near.unwrap_or_else(|| {
                corners.places.push(p);
                corners.count.push(0);
                let number = corners.places.len() as u32 - 1;
                known.entry((x, y)).or_default().push(number);
                number
            });
            corners.count[number as usize] += 1;
            corners.ends[i / 2][i % 2] = number;
        }
        Ok(corners)
    }

    /// Does another piece than this one end at its start?
    fn shared(&self, piece: usize) -> bool {
        let [start, end] = self.ends[piece];
        self.count[start as usize] > if start == end { 2 } else { 1 }
    }
}

fn flat(p: Vec3) -> Result<Vec2> {
    if !(p.x.is_finite() && p.y.is_finite()) {
        return Err(Error::refused("a point of the outline is not a finite number"));
    }
    crate::checks::sized("an outline", &[p.x, p.y])?;
    if p.z.abs() > SAME {
        return Err(Error::refused(format!("the outline leaves its plane by {} mm", p.z)));
    }
    Ok(Vec2::new(p.x, p.y))
}

/// For each piece that becomes `round` how thin the area or a gap in it is next to it, where that is less than `THIN`.
fn thinnest(pieces: &[Segment], corners: &Corners, round: impl Fn(&Segment) -> bool) -> Result<Vec<f64>> {
    let curved = |i: usize| round(&pieces[i]);
    let mut result = vec![THIN; pieces.len()];
    if !(0..pieces.len()).any(curved) {
        return Ok(result);
    }
    let boxes: Vec<(Vec3, Vec3)> = pieces.iter().map(|piece| piece.bounds()).collect();
    let lines: Vec<Vec<Vec3>> = if pieces.iter().all(plain) {
        Vec::new()
    } else {
        let points = |piece: &Segment| -> Result<Vec<Vec3>> {
            Ok(piece.facets(DISTANCE, &[])?.iter().map(|t| piece.curve.point(*t)).collect())
        };
        pieces.iter().map(points).collect::<Result<_>>()?
    };
    let mut order: Vec<usize> = (0..pieces.len()).collect();
    order.sort_by(|a, b| boxes[*a].0.x.total_cmp(&boxes[*b].0.x));
    for (place, &i) in order.iter().enumerate() {
        let near = order[place + 1..].iter().take_while(|j| boxes[**j].0.x < boxes[i].1.x + THIN);
        for &j in near {
            let apart = boxes[j].0.y > boxes[i].1.y + THIN || boxes[i].0.y > boxes[j].1.y + THIN;
            // Two pieces with a common corner become thin there whatever they do.
            let neighbours = corners.ends[i].iter().any(|corner| corners.ends[j].contains(corner));
            if apart || neighbours || !(curved(i) || curved(j)) {
                continue;
            }
            let circle = matches!(pieces[i].curve, Curve::Circle { .. });
            let (one, other) = if circle { (i, j) } else { (j, i) };
            let gap = if plain(&pieces[i]) && plain(&pieces[j]) {
                distance(&pieces[one], &pieces[other])
            } else {
                narrowest([&pieces[i], &pieces[j]], [&lines[i], &lines[j]])
            };
            result[i] = result[i].min(gap);
            result[j] = result[j].min(gap);
        }
    }
    // Curves that touch in a corner get the same distance. Then the stops of one are stops of the other too, and their
    // facets do not cross next to the corner.
    loop {
        let mut at_corner = vec![THIN; corners.places.len()];
        for i in (0..pieces.len()).filter(|i| curved(*i)) {
            for corner in corners.ends[i] {
                at_corner[corner as usize] = result[i].min(at_corner[corner as usize]);
            }
        }
        let mut changed = false;
        for i in (0..pieces.len()).filter(|i| curved(*i)) {
            let least = corners.ends[i].iter().map(|corner| at_corner[*corner as usize]).fold(result[i], f64::min);
            changed |= least < result[i];
            result[i] = least;
        }
        if !changed {
            return Ok(result);
        }
    }
}

fn foot(piece: &Segment, p: Vec3) -> Vec3 {
    piece.curve.point(piece.nearest(p))
}

/// The distance between two pieces of any kind where it is less than `THIN`, otherwise anything above. `lines` are
/// their facets.
fn narrowest(pieces: [&Segment; 2], lines: [&[Vec3]; 2]) -> f64 {
    let beside = |p: Vec3, line: &[Vec3]| {
        line.windows(2).any(|ends| {
            let along = ends[1] - ends[0];
            let t = ((p - ends[0]).dot(along) / along.dot(along).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
            (ends[0] + along * t - p).length() < THIN + DISTANCE
        })
    };
    let mut least = f64::INFINITY;
    for (own, other) in [(0, 1), (1, 0)] {
        for p in lines[own].iter().filter(|p| beside(**p, lines[other])) {
            // Back and forth, each step comes closer to where the two are nearest.
            let mut p = *p;
            for _ in 0..4 {
                let q = foot(pieces[other], p);
                p = foot(pieces[own], q);
                least = least.min((p - q).length());
            }
        }
    }
    least
}

/// The distance between a line or an arc and another one. If one of them is a line, `other` is.
fn distance(piece: &Segment, other: &Segment) -> f64 {
    let mut places = vec![piece.start_point(), piece.end_point(), other.start_point(), other.end_point()];
    if let Curve::Circle { frame, radius } = &piece.curve {
        let centre = frame.origin;
        let nearest = match &other.curve {
            Curve::Line { origin, direction } => *origin + *direction * (centre - *origin).dot(*direction),
            Curve::Circle { frame, .. } | Curve::Ellipse { frame, .. } => frame.origin,
            Curve::Spline(_) => other.start_point(),
        };
        // Away from the ends, the shortest way between them goes through the centre.
        if let Some(way) = (nearest - centre).unit() {
            places.extend([centre + way * *radius, centre - way * *radius]);
        }
    }
    let away = places.into_iter().map(|p| {
        let q = foot(piece, p);
        (foot(other, q) - q).length()
    });
    away.fold(f64::INFINITY, f64::min)
}
