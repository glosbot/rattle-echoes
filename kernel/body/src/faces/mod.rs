// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From exact faces to a body: triangles on every face, closed where the faces meet.
//!
//! 1. Every edge is divided into points once (`edges`), so the faces beside it share them.
//! 2. A face is laid out on a flat map of its surface (`sheet`), where its borders enclose one area (`outline`).
//! 3. The area is cut into triangles between the points of its borders, and these are divided until they lie on the
//!    surface (`net`). Where borders cross on the map because their steps are too long, their edges are divided more.
//! 4. The faces are put together (`join`). Where two surfaces only touch, the edge between them is stored.

mod away;
mod beside;
mod edges;
mod flat;
mod join;
mod kept;
mod net;
pub(crate) mod outline;
mod queue;
mod sew;
pub(crate) mod sheet;
mod tube;

use crate::exact::{self, Loop, Side};
use crate::{Body, Mesh, Shapes};
pub use away::away_from;
use edges::Edges;
pub(crate) use edges::borders;
use geom::{DISTANCE, SplineSurface, Surface};
pub use kept::Kept;
use net::{Facets, Finished, Net};
use num::{Error, Fault, Result, Vec2, Vec3};
use outline::{Ring, outline};
pub use sew::{Piece, Sewn, sew};
use sheet::{Egg, Sheet, is_spindle};
pub(crate) use sheet::{tips, tips_of_tube};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;
use tube::between_rings;

/// A body from the exact faces of a file. Its triangles lie within `geom::DISTANCE` of the surfaces, which are put
/// into `shapes`; the points on an edge are the same for both faces beside it.
///
/// - Corners and edges keep the places that the body gives them. Where these are more than 1e-6 mm beside the surfaces
///   that meet there, because a file is less exact, they move closer to them. Surfaces that do not meet leave a gap; it
///   is always at the curved one, and `measure` refuses a wide one.
/// - Neighbouring faces on one surface become one face, because a body tells faces apart by their surfaces.
/// - Names and colors are left out.
/// - Refused: a body whose faces do not fit together, a flat face whose borders cross, an edge at which more than two
///   faces meet. A solid is always closed.
/// - A `Limit`: a face that needs more than four million triangles, an edge with a radius from 1e9 mm on, and a curved
///   face for which no triangles were found, because its borders cross or because it bends too much beside them: which
///   of the two it is cannot be told.
pub fn body(shapes: &mut Shapes, exact: &exact::Body) -> Result<Body> {
    body_with(shapes, exact, &Kept::nothing(&Mesh::default()))
}

/// The same for a body some of whose faces are those of an old one: they keep their triangles. Only where a face beside
/// them needs closer points on its borders are they cut anew.
pub fn body_with(shapes: &mut Shapes, exact: &exact::Body, kept: &Kept) -> Result<Body> {
    outwards(made(shapes, exact, kept, None)?)
}

/// The same where the caller says which faces of the tables are one: those with the same entry in `groups`, which begin with 0
/// and leave none out. Each group gets a number of its own in `shapes`, with the surface of its first face, even where a
/// surface is there already or where neighbours lie on the same one.
pub(crate) fn body_in_groups(shapes: &mut Shapes, exact: &exact::Body, groups: &[u32]) -> Result<Body> {
    outwards(made(shapes, exact, &Kept::nothing(&Mesh::default()), Some(groups))?)
}

fn outwards((body, outwards): (Body, bool)) -> Result<Body> {
    if !outwards {
        return Err(Error::refused("the faces of the solid look inwards"));
    }
    Ok(body)
}

/// Farther from the origin than this, in millimetres, nothing is a body any more.
const FARTHEST: f64 = 1e12;

/// How far the ends of a surface that closes may be apart, in millimetres.
const SEAM: f64 = 1e-6;

/// How deep two borders may cross each other by rounding alone, in millimetres.
const CROSSED: f64 = 1e-9;
/// The same once the steps along them were halved `CLOSE` times. An edge may lie 0.0001 mm beside its surface without a
/// note in the file, so two that come to one corner along each other can cross by twice that however close their points
/// are.
const UNDER: f64 = 2e-4;
const CLOSE: u8 = 2;

/// A border with more points than this is long.
const LONG: usize = 1000;
/// The farthest point of a ball or a ring needs no corner of its own when a border passes it this close, in millimetres: around
/// 2 mm its box is then no more than 0.0001 mm smaller.
const CLEAR: f64 = 0.02;

/// The body, and whether its faces look outwards; those of a surface body always count as such. `groups` as in
/// `body_in_groups`.
pub(crate) fn made(
    shapes: &mut Shapes,
    exact: &exact::Body,
    kept: &Kept,
    groups: Option<&[u32]>,
) -> Result<(Body, bool)> {
    let count = exact.corners.len() as u32;
    if exact.edges.iter().any(|edge| edge.start >= count || edge.end >= count) {
        return Err(Error::broken("an edge names a corner that does not exist"));
    }
    let finite = |p: &Vec3| p.x.is_finite() && p.y.is_finite() && p.z.is_finite();
    if !exact.corners.iter().all(finite) {
        return Err(Error::refused("a corner is infinite or not a number"));
    }
    let far = |p: &Vec3| p.length() > FARTHEST;
    for edge in &exact.edges {
        let curve = &edge.curve;
        curve.check().map_err(|what| Error::refused(format!("a curve of an edge: {what}")))?;
        if far(&curve.start_point()) || far(&curve.end_point()) {
            return Err(Error::refused(format!("an edge lies more than {FARTHEST:e} mm away")));
        }
    }
    if exact.corners.iter().any(far) {
        return Err(Error::refused(format!("a corner lies more than {FARTHEST:e} mm away")));
    }
    for (number, face) in exact.faces.iter().enumerate() {
        face.surface.check().map_err(|what| Error::refused(format!("face {number}: {what}")))?;
    }
    let loops = borders(exact)?;
    kept.check(exact, &loops)?;
    let mut edges = Edges::new(exact, &loops, &kept.places(exact.edges.len(), &loops))?;
    let mut facets: Vec<Option<Facets>> =
        loops.iter().enumerate().map(|(face, loops)| kept.facets(face, loops, &edges)).collect();
    let mut apart: Vec<Vec<[u32; 2]>> = vec![Vec::new(); exact.faces.len()];
    let mut finished: Vec<Option<Finished>> = exact.faces.iter().map(|_| None).collect();
    for _ in 0..16 {
        let mut again = false;
        // Faces with long borders take longest. They come last, and only once no other face asks for closer points: those
        // would be on their borders, too.
        for (long, number) in [false, true].into_iter().flat_map(|long| (0..loops.len()).map(move |face| (long, face)))
        {
            if facets[number].is_some() || (edges.count(&loops[number]) > LONG) != long || (long && again) {
                continue;
            }
            let face = &exact.faces[number];
            let under = if edges.halved(&loops[number]) < CLOSE { CROSSED } else { UNDER };
            let wish = Wish { apart: &apart[number], under };
            let found = cut(face, &loops[number], &edges, wish, &mut finished[number])
                .map_err(|error| named(error, number, face))?;
            if found.is_none() {
                if !edges.finer(&loops[number])? {
                    // A plane does not bend, so there it can only be the borders. Elsewhere it may be this program.
                    let why = match face.surface {
                        Surface::Plane { .. } => Error::refused("its borders cross each other"),
                        _ => Error::limit("its borders cross each other, or the surface bends too much beside them"),
                    };
                    return Err(named(why, number, face));
                }
                again = true;
                // The faces beside it have other points now
                for (other, sides) in loops.iter().enumerate() {
                    if sides.iter().flatten().any(|a| loops[number].iter().flatten().any(|b| a.edge == b.edge)) {
                        facets[other] = None;
                        apart[other].clear();
                        finished[other] = None;
                    }
                }
            }
            facets[number] = found;
        }
        if again {
            continue;
        }
        // Two faces with the same straight way across could not be told apart there
        let twice = join::twice(&facets);
        if twice.iter().all(Vec::is_empty) {
            return join::body(shapes, exact, &edges, &facets, groups);
        }
        for (number, pairs) in twice.into_iter().enumerate().filter(|(_, pairs)| !pairs.is_empty()) {
            facets[number] = None;
            apart[number].extend(pairs);
        }
    }
    Err(Error::broken("the faces of a body could not be cut into triangles that fit together"))
}

/// The error with the face it is about.
fn named(error: Error, number: usize, face: &exact::Face) -> Error {
    let kind = match face.surface {
        Surface::Plane { .. } => "plane",
        Surface::Cylinder { .. } => "cylinder",
        Surface::Cone { .. } => "cone",
        Surface::Sphere { .. } => "sphere",
        Surface::Torus { .. } => "torus",
        Surface::Spline(_) => "spline surface",
    };
    Error { text: format!("face {number}, on a {kind}: {}", error.text), ..error }
}

/// What a face is cut with, beside its borders.
#[derive(Clone, Copy)]
struct Wish<'a> {
    /// Pairs of points that must not be joined.
    apart: &'a [[u32; 2]],
    /// How deep a border may cross another one, in millimetres.
    under: f64,
}

/// The triangles of one face, seen from outside. `None` when its borders need closer points: they cross each other on the
/// map, or the surface bends too much beside them. `finished` is
/// what the last cutting of this face has left, between the same points on its borders and without such pairs.
fn cut(
    face: &exact::Face,
    loops: &[Vec<Side>],
    edges: &Edges,
    wish: Wish,
    finished: &mut Option<Finished>,
) -> Result<Option<Facets>> {
    // A seam is no border, but it says on which half of a ring that crosses its axis the face lies
    let seams = edges.middles(face);
    let half = if loops.is_empty() { sheet::half_ring(&face.surface, &seams) } else { None };
    let surface = half.as_ref().unwrap_or(&face.surface);
    let tips = tips(surface);
    let is_lemon =
        |tip: &sheet::Tip| matches!(surface, Surface::Torus { .. }) && tips.iter().any(|o| tip.is_opposite(o));
    let mut facets = if loops.is_empty() && tips.iter().any(is_lemon) {
        // Lines all of which run from tip to tip would leave far more triangles there than it needs. A spline surface with
        // two tips needs its own lines: the box around a body is that of its points, and a stretched ball is widest where
        // its pieces meet
        let Some(facets) = fan(surface, &tips, &[], wish)? else { return Ok(None) };
        facets
    } else if loops.is_empty() {
        whole(surface, seams.first().copied())?
    } else {
        // Seen from the side to which the normal points, a flipped face lies on the right
        let turned: Vec<Vec<Side>> =
            if face.flipped { loops.iter().map(|sides| reversed(sides)).collect() } else { loops.to_vec() };
        let borders: Vec<Border> = turned.iter().map(|sides| Border::new(edges, sides)).collect();
        let corner = face
            .loops
            .iter()
            .find_map(|l| if let Loop::Corner(i) = l { Some(edges.points[*i as usize]) } else { None });
        match on_map(&face.surface, &borders, corner, wish, finished)? {
            Some(facets) => facets,
            None => return Ok(None),
        }
    };
    if face.flipped {
        for t in &mut facets.triangles {
            t.swap(1, 2);
        }
    }
    Ok(Some(facets))
}

fn reversed(sides: &[Side]) -> Vec<Side> {
    sides.iter().rev().map(|side| Side { forward: !side.forward, ..*side }).collect()
}

/// The points along a border, and a place between each and the next.
struct Border {
    numbers: Vec<u32>,
    points: Vec<Vec3>,
    between: Vec<Vec3>,
}

impl Border {
    fn new(edges: &Edges, sides: &[Side]) -> Border {
        let (numbers, between) = edges.along(sides);
        let points = numbers.iter().map(|i| edges.points[*i as usize]).collect();
        Border { numbers, points, between }
    }

    /// The border on a map.
    fn ring(&self, sheet: &Sheet) -> Ring {
        let mut at: Vec<Vec2> = Vec::with_capacity(self.points.len());
        let mut last = None;
        let round = sheet.period() != [0.0; 2];
        for (p, middle) in self.points.iter().zip(&self.between) {
            let place = sheet.place(*p, last);
            at.push(place);
            // On the way to the next point, so that no step goes around half of the surface
            last = Some(if round { sheet.place(*middle, Some(place)) } else { place });
        }
        let end = sheet.place(self.points[0], last);
        let period = sheet.period();
        let turns = |d: f64, period: f64| if period > 0.0 { (d / period).round() * period } else { 0.0 };
        let turn = Vec2::new(turns(end.x - at[0].x, period[0]), turns(end.y - at[0].y, period[1]));
        Ring { at, points: self.numbers.clone(), turn }
    }
}

fn on_map(
    surface: &Surface,
    borders: &[Border],
    corner: Option<Vec3>,
    wish: Wish,
    finished: &mut Option<Finished>,
) -> Result<Option<Facets>> {
    let sheet = match surface {
        Surface::Plane { frame } => Sheet::Flat(*frame),
        Surface::Sphere { frame, radius } => {
            let away = |p: Vec3| p - frame.origin;
            let sheet = |way: Vec3| Sheet::ball(frame, *radius, -way);
            match around(borders, *radius, STRETCH, away, sheet)? {
                Some(sheet) => sheet,
                None => {
                    let found = almost_whole(frame, *radius, borders, wish);
                    if !is_missing(&found) {
                        return found;
                    }
                    around(borders, *radius, NARROW, away, sheet)?
                        .ok_or_else(|| Error::missing("a face that covers almost all of a sphere", "body"))?
                }
            }
        }
        Surface::Torus { .. } if is_spindle(surface) => {
            let places: Vec<Vec3> = borders.iter().flat_map(|border| border.points.iter().copied()).collect();
            let found = spindle(borders, wish, |middle| Sheet::spindle(surface, &places, middle));
            return match sheet::half_ring(surface, &places).filter(|_| is_missing(&found)) {
                Some(half) => on_map(&half, borders, corner, wish, finished),
                None => found,
            };
        }
        _ => {
            let near =
                |p: Vec3| borders.iter().flat_map(|b| &b.points).chain(&corner).any(|q| (p - *q).length() < 1e-4);
            let tips = tips(surface);
            let places: Vec<Vec3> = borders.iter().flat_map(|border| border.points.iter().copied()).collect();
            let rolled = Sheet::rolled(surface, &places);
            let alone = || borders.iter().filter(|border| border.ring(&rolled).runs_around()).count() == 1;
            let touches = tips.iter().any(|tip| near(tip.point));
            // From one tip to the other one, or with one in its border and the other inside
            if let Some(egg) = Egg::new(surface, &tips).filter(|_| touches) {
                let found = spindle(borders, wish, |middle| Sheet::egg(surface, egg, middle));
                if !is_missing(&found) {
                    return found;
                }
            }
            // Between two tips on one axis a face without another border than its holes reaches both of them
            let only_holes = || {
                let rings: Vec<Ring> = borders.iter().map(|border| border.ring(&rolled)).collect();
                !rings.iter().any(|ring| ring.runs_around() || ring.area() > 0.0)
            };
            let both = tips.iter().any(|tip| tips.iter().any(|other| tip.is_opposite(other)));
            if touches || (!tips.is_empty() && alone()) || (both && only_holes()) {
                return fan(surface, &tips, borders, wish);
            }
            rolled
        }
    };
    if let Some(finished) = finished.take_if(|_| !wish.apart.is_empty()) {
        let mut net = Net::again(&sheet, finished);
        return Ok(net.divide_all(wish.apart)?.then(|| net.facets()));
    }
    let Some(net) = net(&sheet, borders, &[], None, wish)? else { return Ok(None) };
    let facets = net.facets();
    // Finding points of the other surfaces is quick
    *finished = (wish.apart.is_empty() && matches!(surface, Surface::Spline(_))).then(|| net.finished());
    Ok(Some(facets))
}

/// Whether one way of making a map does not reach this face, so that the other one has to.
fn is_missing<T>(found: &Result<T>) -> bool {
    found.as_ref().is_err_and(|error| error.fault == Fault::Missing)
}

/// The triangles of a face that has a tip of its surface inside or in its border. Where it has the tip at the other end, too,
/// that one is no point on the map but a circle around everything, see `rings`.
fn fan(surface: &Surface, tips: &[sheet::Tip], borders: &[Border], wish: Wish) -> Result<Option<Facets>> {
    // Of the two sides of a cone, and the ends of a spline surface, the one on which the borders lie on their right side
    let mut found = None;
    let mut again = None;
    for tip in tips {
        let other = tips.iter().find(|other| tip.is_opposite(other));
        let sheet = Sheet::fan(surface, *tip, other.is_some());
        let rings = rings(&sheet, borders);
        let area: f64 = rings.iter().map(Ring::area).sum();
        let count = |point: Vec3| {
            borders.iter().flat_map(|border| &border.points).filter(|p| (**p - point).length() < sheet::SAME).count()
        };
        let touches = rings.iter().flat_map(|ring| &ring.at).filter(|at| **at == Vec2::ZERO).count();
        let at_end = other.map_or(0, |other| count(other.point));
        if touches > 1 {
            again = Some(tip.point);
        }
        if found.is_some() || touches > 1 || at_end > 1 {
            continue;
        }
        let turns = rings.iter().map(|ring| ring.turns_around(Vec2::ZERO)).sum::<i32>();
        // Borders that leave the other tip out have their area on the left. All others lie in the circle that stands for it
        match other.filter(|_| area <= 0.0 && at_end == 0) {
            Some(other) if touches == 1 || turns == 0 => found = Some((*tip, touches == 0, Some(other))),
            None if area > 0.0 && (touches == 1 || rings.iter().any(|ring| ring.holds(Vec2::ZERO))) => {
                found = Some((*tip, touches == 0, None));
            }
            _ => {}
        }
    }
    let Some((tip, inside, other)) = found else {
        let what = match again {
            Some(Vec3 { x, y, z }) => {
                format!("a face whose border comes to the tip of its surface more than once, at {x:.4} {y:.4} {z:.4},")
            }
            None => "a face whose borders come to both tips of its surface apart from each other".to_string(),
        };
        return Err(Error::missing(&what, "body"));
    };
    let both = tips.iter().any(|other| tip.is_opposite(other));
    let sheet = Sheet::fan(surface, tip, both);
    let middle = [(Vec2::ZERO, tip.point)];
    let inner = if inside { &middle[..] } else { &[] };
    Ok(net(&sheet, borders, inner, other.map(|tip| tip.point), wish)?.map(|net| net.facets()))
}

/// The borders on a map. On the one around a tip of a surface that has another tip, that one is a circle: a border which
/// comes to it goes along the circle, with the face on its left, until it leaves. The places there all have the number of
/// that point, so that the triangles between two of them and a third point have two corners alone and fall away.
fn rings(sheet: &Sheet, borders: &[Border]) -> Vec<Ring> {
    let mut rings: Vec<Ring> = borders.iter().map(|border| border.ring(sheet)).collect();
    let Some(end) = sheet.end() else { return rings };
    let is_there = |at: Vec2| at.length() >= end - sheet::SAME;
    for number in 0..rings.len() {
        let Some(at) = rings[number].at.iter().position(|at| is_there(*at)) else { continue };
        let count = rings[number].at.len();
        let [before, after] = [count - 1, 1].map(|step| rings[number].at[(at + step) % count]);
        let first = before.y.atan2(before.x);
        let turn = (after.y.atan2(after.x) - first).rem_euclid(TAU);
        let arc = circle(&rings, end, first, turn);
        let own = rings[number].points[at];
        rings[number].points.splice(at..=at, arc.iter().map(|_| own));
        rings[number].at.splice(at..=at, arc);
    }
    rings
}

/// Places around a circle, from an angle on. The straight ways between them touch it from outside. They are so many that
/// nothing of these borders comes near those ways but what ends there.
fn circle(rings: &[Ring], end: f64, first: f64, turn: f64) -> Vec<Vec2> {
    let inner = rings.iter().flat_map(|ring| &ring.at).map(|at| at.length()).filter(|far| *far < end - sheet::SAME);
    let room = end - inner.fold(0.0, f64::max);
    let mut steps: u32 = 64;
    let out = |steps: u32| end / (PI / f64::from(steps)).cos();
    while steps < 20_000 && out(steps) - end > room / 4.0 {
        steps *= 4;
    }
    let count = (f64::from(steps) * turn / TAU).ceil() as u32;
    let place = |i: u32| {
        let (sin, cos) = (first + turn * f64::from(i) / f64::from(count.max(1))).sin_cos();
        Vec2::new(cos, sin) * out(steps)
    };
    // A whole circle ends where it began
    let last = if turn < TAU { count } else { count - 1 };
    (0..=last).map(place).collect()
}

/// Cuts the area inside of the borders. `tips` are points inside of the face at which its surface shrinks to nothing, each
/// with its place on the map, and `end` is the one that lies all around it.
fn net<'a>(
    sheet: &'a Sheet<'a>,
    borders: &[Border],
    tips: &[(Vec2, Vec3)],
    end: Option<Vec3>,
    wish: Wish,
) -> Result<Option<Net<'a>>> {
    let mut rings = rings(sheet, borders);
    if let (Some(_), Some(far)) = (end, sheet.end()) {
        let at = circle(&rings, far, 0.0, TAU);
        rings.push(Ring { points: vec![net::OWN; at.len()], at, turn: Vec2::ZERO });
    }
    // Steps along a border are nowhere farther off than `DISTANCE`. A face that is still less than nothing with a strip
    // of that width all along its borders does not get right with closer points.
    let strip: f64 = rings.iter().map(Ring::length).sum::<f64>() * DISTANCE;
    if matches!(sheet, Sheet::Flat(_)) && rings.iter().map(Ring::area).sum::<f64>() < -strip {
        return Err(Error::refused("its borders lie the wrong way round"));
    }
    let tube = between_rings(&rings, sheet)?;
    let mut outline = tube.map_or_else(|| outline(rings, sheet), Ok)?;
    if outline.own.is_empty() {
        outline.own.extend(end);
    }
    let places = borders.iter().flat_map(|border| border.numbers.iter().copied().zip(border.points.iter().copied()));
    let Some(mut net) = Net::new(sheet, &outline, &places.collect(), wish.under)? else { return Ok(None) };
    for &(at, tip) in tips {
        net.insert(at, tip);
    }
    for (at, point) in sheet.outermost() {
        net.insert_beside(at, point, CLEAR);
    }
    let fine = matches!(sheet, Sheet::Flat(_)) || net.refine()?;
    let fine = fine && (wish.apart.is_empty() || net.divide_all(wish.apart)?);
    Ok(fine.then_some(net))
}

/// The map of a ball is not used when the point that it leaves out is closer to a border than this part of the radius. So
/// close to a border it is stretched more than triangles can follow: 5000-fold for a hole in a ball of 40 mm that is 0.6 mm
/// wide.
const STRETCH: f64 = 0.05;
/// The same where no other map is left.
const NARROW: f64 = 1e-6;

/// The triangles of a face on a surface that shrinks to a point at both ends, which may have these points in it or in its
/// border: on a ring whose tube crosses its axis, or on a spline surface. `sheet` makes its map from above a direction.
fn spindle<'a>(borders: &[Border], wish: Wish, sheet: impl Fn(Vec3) -> Result<Sheet<'a>>) -> Result<Option<Facets>> {
    let ball = sheet(Vec3::Z)?;
    let away = |p: Vec3| if let Sheet::Spindle(map) = &ball { map.on_ball(p, None) } else { Vec3::Z };
    let found = around(borders, 1.0, NARROW, away, |way| sheet(-way))?;
    let sheet = found.ok_or_else(|| Error::missing("a face that covers almost all of its surface", "body"))?;
    let Sheet::Spindle(map) = &sheet else { return Err(Error::broken("a map of a ring that is none")) };
    let rings: Vec<Ring> = borders.iter().map(|border| border.ring(&sheet)).collect();
    let inside = |at: Vec2| {
        rings.iter().all(|ring| !ring.at.contains(&at)) && rings.iter().filter(|ring| ring.holds(at)).count() % 2 == 1
    };
    let tips: Vec<(Vec2, Vec3)> = map.tips().into_iter().filter(|(at, _)| inside(*at)).collect();
    Ok(net(&sheet, borders, &tips, None, wish)?.map(|net| net.facets()))
}

/// A map around a ball that leaves out a point outside of the face, as far from its borders as can be, and
/// farther than `closest` times the radius. `away` tells in which direction a point lies, and `sheet` makes the map without
/// the point in a direction.
fn around<'a>(
    borders: &[Border],
    radius: f64,
    closest: f64,
    away: impl Fn(Vec3) -> Vec3,
    sheet: impl Fn(Vec3) -> Result<Sheet<'a>>,
) -> Result<Option<Sheet<'a>>> {
    let mut ways = Vec::new();
    for i in 0..27 {
        ways.extend(Vec3::new((i % 3) as f64 - 1.0, (i / 3 % 3) as f64 - 1.0, (i / 9) as f64 - 1.0).unit());
    }
    for border in borders {
        let sum = border.points.iter().fold(Vec3::ZERO, |sum, p| sum + away(*p));
        if let Some(way) = sum.unit() {
            ways.extend([way, -way]);
        }
    }
    let far = |way: Vec3| {
        let points = borders.iter().flat_map(|border| &border.points);
        points.map(|p| (away(*p) - way * radius).length()).fold(f64::INFINITY, f64::min)
    };
    let first = |ways: Vec<Vec3>| -> Result<Option<Sheet<'a>>> {
        let mut ways: Vec<(f64, Vec3)> = ways.into_iter().map(|way| (far(way), way)).collect();
        ways.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (distance, way) in ways {
            let sheet = sheet(way)?;
            if distance < closest * radius {
                break;
            }
            // The point is outside when the borders enclose an area to their left that does not reach it
            let area: f64 = borders.iter().map(|border| border.ring(&sheet).area()).sum();
            if area > 0.0 {
                return Ok(Some(sheet));
            }
        }
        Ok(None)
    };
    if let Some(sheet) = first(ways)? {
        return Ok(Some(sheet));
    }
    // What the face leaves out can be a narrow window
    let rows: Vec<Vec<Vec3>> = borders.iter().map(|b| b.points.iter().map(|p| away(*p)).collect()).collect();
    first(away_from(&rows))
}

/// The triangles of a face that covers almost all of a ball: its holes are so small or narrow that no point far from its
/// borders lies outside of it. Two opposite points far from the borders count as tips of the surface.
fn almost_whole(frame: &geom::Frame, radius: f64, borders: &[Border], wish: Wish) -> Result<Option<Facets>> {
    let places: Vec<Vec3> = borders.iter().flat_map(|border| &border.points).map(|p| *p - frame.origin).collect();
    // Points spread evenly over half of the ball
    const WAYS: usize = 500;
    let way = |i: usize| {
        let z = (i as f64 + 0.5) / WAYS as f64;
        let (sin, cos) = (i as f64 * PI * (3.0 - 5.0f64.sqrt())).sin_cos();
        let out = (1.0 - z * z).sqrt();
        Vec3::new(out * cos, out * sin, z)
    };
    let far = |way: Vec3| places.iter().map(|p| p.cross(way).length()).fold(f64::INFINITY, f64::min);
    let ways = (0..WAYS).map(way).map(|way| (far(way), way));
    let Some((_, axis)) = ways.max_by(|a, b| a.0.total_cmp(&b.0)) else {
        return Err(Error::broken("a ball has no axis"));
    };
    let frame = geom::Frame::around(frame.origin, axis).ok_or_else(|| Error::broken("a ball without an axis"))?;
    let surface = Surface::Sphere { frame, radius };
    fan(&surface, &sheet::poles(&frame, radius), borders, wish)
}

/// The surface with its opposite ends laid on each other where they are up to `SEAM` apart. A tube along a curve that
/// was itself computed closes no better, and its two ends would be two rows of points.
fn closed(spline: &SplineSurface) -> SplineSurface {
    let mut result = spline.clone();
    let (rows, columns) = (spline.count_u(), spline.count_v());
    let near = |a: usize, b: usize| {
        let weight = |i: usize| spline.weights.get(i).copied().unwrap_or(1.0);
        (spline.points[a] - spline.points[b]).length() <= SEAM && (weight(a) - weight(b)).abs() <= 1e-9 * weight(a)
    };
    // Only a net that begins and ends on the surface has its ends in its first and last points
    let clamped = |knots: &[f64], degree: usize| {
        let last = knots.len() - 1;
        knots[0] == knots[degree] && knots[last] == knots[last - degree]
    };
    let mut lay = |pairs: Vec<(usize, usize)>| {
        if pairs.iter().all(|&(first, last)| near(first, last)) {
            for (first, last) in pairs {
                result.points[last] = result.points[first];
                if !result.weights.is_empty() {
                    result.weights[last] = result.weights[first];
                }
            }
        }
    };
    if clamped(&spline.knots_u, spline.degree_u) {
        lay((0..columns).map(|j| (j, (rows - 1) * columns + j)).collect());
    }
    if clamped(&spline.knots_v, spline.degree_v) {
        lay((0..rows).map(|i| (i * columns, i * columns + columns - 1)).collect());
    }
    result
}

/// A surface without borders, closed on all sides. A ring whose tube crosses its axis is two of them, and the face is the
/// one with the place `on`.
fn whole(surface: &Surface, on: Option<Vec3>) -> Result<Facets> {
    let part = |reach: f64| ((0.0, TAU), (-reach, reach));
    let mut surface = surface.clone();
    let (u, v) = match &surface {
        Surface::Sphere { .. } => part(FRAC_PI_2),
        &Surface::Torus { frame, major, minor } if is_spindle(&surface) => {
            let Some(on) = on else {
                return Err(Error::refused("a whole ring whose tube reaches beyond its axis crosses itself"));
            };
            let is_inner = major + minor * surface.nearest(on).v.cos() < 0.0;
            // The part inside is that around the outer side of a tube on the other side of the axis
            let major = if is_inner { -major } else { major };
            surface = Surface::Torus { frame, major, minor };
            part((-major / minor).acos())
        }
        Surface::Torus { .. } => ((0.0, TAU), (0.0, TAU)),
        Surface::Spline(spline) => {
            let ends = (spline.domain_u(), spline.domain_v());
            surface = Surface::Spline(Arc::new(closed(spline)));
            ends
        }
        _ => return Err(Error::refused("a face without a border on a surface that has no end")),
    };
    let patch = surface.facets(u, v, DISTANCE, (&[], &[]))?;
    let triangles = patch.triangles.iter().map(|t| t.map(|i| net::OWN + i)).collect();
    Ok(Facets { triangles, own: patch.points })
}
