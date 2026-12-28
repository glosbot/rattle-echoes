// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From exact faces to a body: triangles on every face, closed where the faces meet.
//!
//! 1. Every edge is divided into points once (`edges`), so the faces beside it share them.
//! 2. A face is laid out on a flat map of its surface (`sheet`), where its borders enclose one area (`outline`).
//! 3. The area is cut into triangles between the points of its borders, and these are divided until they lie on the
//!    surface (`net`). Where borders cross on the map because their steps are too long, their edges are divided more.
//! 4. The faces are put together (`join`). Where two surfaces only touch, the edge between them is stored.

mod beside;
mod edges;
mod join;
mod kept;
mod net;
mod outline;
mod sew;
mod sheet;

use crate::exact::{self, Loop, Side};
use crate::{Body, Mesh, Shapes};
use edges::{Edges, borders};
use geom::{DISTANCE, Surface};
pub use kept::Kept;
use net::{Facets, Finished, Net};
use num::{Error, Result, Vec2, Vec3};
use outline::{Ring, outline};
pub use sew::{Piece, Sewn, sew};
use sheet::Sheet;
pub(crate) use sheet::tips;
use std::f64::consts::{FRAC_PI_2, TAU};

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
    let (body, outwards) = made(shapes, exact, kept)?;
    if !outwards {
        return Err(Error::refused("the faces of the solid look inwards"));
    }
    Ok(body)
}

/// A border with more points than this is long.
const LONG: usize = 1000;

/// The body, and whether its faces look outwards; those of a surface body always count as such.
fn made(shapes: &mut Shapes, exact: &exact::Body, kept: &Kept) -> Result<(Body, bool)> {
    let count = exact.corners.len() as u32;
    if exact.edges.iter().any(|edge| edge.start >= count || edge.end >= count) {
        return Err(Error::broken("an edge names a corner that does not exist"));
    }
    let finite = |p: &Vec3| p.x.is_finite() && p.y.is_finite() && p.z.is_finite();
    if !exact.corners.iter().all(finite) {
        return Err(Error::refused("a corner is infinite or not a number"));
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
            let found = cut(face, &loops[number], &edges, &apart[number], &mut finished[number])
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
            return join::body(shapes, exact, &edges, &facets);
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

/// The triangles of one face, seen from outside. `None` when its borders need closer points: they cross each other on the
/// map, or the surface bends too much beside them. `apart` names pairs of points that must not be joined. `finished` is
/// what the last cutting of this face has left, between the same points on its borders and without such pairs.
fn cut(
    face: &exact::Face,
    loops: &[Vec<Side>],
    edges: &Edges,
    apart: &[[u32; 2]],
    finished: &mut Option<Finished>,
) -> Result<Option<Facets>> {
    let mut facets = if loops.is_empty() {
        whole(&face.surface)?
    } else {
        // Seen from the side to which the normal points, a flipped face lies on the right
        let turned: Vec<Vec<Side>> =
            if face.flipped { loops.iter().map(|sides| reversed(sides)).collect() } else { loops.to_vec() };
        let borders: Vec<Border> = turned.iter().map(|sides| Border::new(edges, sides)).collect();
        let corner = face
            .loops
            .iter()
            .find_map(|l| if let Loop::Corner(i) = l { Some(edges.points[*i as usize]) } else { None });
        match on_map(&face.surface, &borders, corner, apart, finished)? {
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
    apart: &[[u32; 2]],
    finished: &mut Option<Finished>,
) -> Result<Option<Facets>> {
    let sheet = match surface {
        Surface::Plane { frame } => Sheet::Flat(*frame),
        Surface::Sphere { frame, radius } => ball(frame, *radius, borders)?,
        _ => {
            let near =
                |p: Vec3| borders.iter().flat_map(|b| &b.points).chain(&corner).any(|q| (p - *q).length() < 1e-4);
            let tips = tips(surface);
            let places: Vec<Vec3> = borders.iter().flat_map(|border| border.points.iter().copied()).collect();
            let rolled = Sheet::rolled(surface, &places);
            let alone = || borders.iter().filter(|border| border.ring(&rolled).runs_around()).count() == 1;
            if tips.iter().any(|tip| near(tip.point)) || (!tips.is_empty() && alone()) {
                return fan(surface, &tips, borders, apart);
            }
            rolled
        }
    };
    if let Some(finished) = finished.take_if(|_| !apart.is_empty()) {
        let mut net = Net::again(&sheet, finished);
        return Ok(net.divide_all(apart)?.then(|| net.facets()));
    }
    let Some(net) = net(&sheet, borders, None, apart)? else { return Ok(None) };
    let facets = net.facets();
    // Finding points of the other surfaces is quick
    *finished = (apart.is_empty() && matches!(surface, Surface::Spline(_))).then(|| net.finished());
    Ok(Some(facets))
}

/// The triangles of a face that has a tip of its surface inside or in its border.
fn fan(surface: &Surface, tips: &[sheet::Tip], borders: &[Border], apart: &[[u32; 2]]) -> Result<Option<Facets>> {
    // Of the two sides of a cone, and the ends of a spline surface, the one on which the borders lie on their right side
    let mut found = None;
    let mut again = None;
    for tip in tips {
        let sheet = Sheet::fan(surface, *tip);
        let rings: Vec<Ring> = borders.iter().map(|border| border.ring(&sheet)).collect();
        let area: f64 = rings.iter().map(Ring::area).sum();
        let touches = rings.iter().flat_map(|ring| &ring.at).filter(|at| **at == Vec2::ZERO).count();
        let around = rings.iter().any(|ring| ring.holds(Vec2::ZERO));
        if area > 0.0 && touches < 2 && (touches == 1 || around) && found.is_none() {
            found = Some((*tip, touches == 0));
        }
        if touches > 1 {
            again = Some(tip.point);
        }
    }
    let Some((tip, inside)) = found else {
        let what = match again {
            Some(Vec3 { x, y, z }) => {
                format!("a face whose border comes to the tip of its surface more than once, at {x:.4} {y:.4} {z:.4},")
            }
            None => "a face around both ends of a surface that shrinks to a point".to_string(),
        };
        return Err(Error::missing(&what, "body"));
    };
    let sheet = Sheet::fan(surface, tip);
    Ok(net(&sheet, borders, inside.then_some(tip.point), apart)?.map(|net| net.facets()))
}

fn net<'a>(sheet: &'a Sheet<'a>, borders: &[Border], tip: Option<Vec3>, apart: &[[u32; 2]]) -> Result<Option<Net<'a>>> {
    let rings: Vec<Ring> = borders.iter().map(|border| border.ring(sheet)).collect();
    // Steps along a border are nowhere farther off than `DISTANCE`. A face that is still less than nothing with a strip
    // of that width all along its borders does not get right with closer points.
    let strip: f64 = rings.iter().map(Ring::length).sum::<f64>() * DISTANCE;
    if matches!(sheet, Sheet::Flat(_)) && rings.iter().map(Ring::area).sum::<f64>() < -strip {
        return Err(Error::refused("its borders lie the wrong way round"));
    }
    let outline = outline(rings, sheet)?;
    let places = borders.iter().flat_map(|border| border.numbers.iter().copied().zip(border.points.iter().copied()));
    let Some(mut net) = Net::new(sheet, &outline, &places.collect())? else { return Ok(None) };
    if let Some(tip) = tip {
        net.insert(Vec2::ZERO, tip);
    }
    let fine = matches!(sheet, Sheet::Flat(_)) || net.refine()?;
    let fine = fine && (apart.is_empty() || net.divide_all(apart)?);
    Ok(fine.then_some(net))
}

/// The map of a ball from a middle that leaves out a point outside of the face, as far from its borders as can be.
fn ball<'a>(frame: &geom::Frame, radius: f64, borders: &[Border]) -> Result<Sheet<'a>> {
    let mut ways = Vec::new();
    for i in 0..27 {
        ways.extend(Vec3::new((i % 3) as f64 - 1.0, (i / 3 % 3) as f64 - 1.0, (i / 9) as f64 - 1.0).unit());
    }
    for border in borders {
        let sum = border.points.iter().fold(Vec3::ZERO, |sum, p| sum + (*p - frame.origin));
        if let Some(way) = sum.unit() {
            ways.extend([way, -way]);
        }
    }
    let far = |way: Vec3| {
        let points = borders.iter().flat_map(|border| &border.points);
        points.map(|p| (*p - (frame.origin + way * radius)).length()).fold(f64::INFINITY, f64::min)
    };
    let mut ways: Vec<(f64, Vec3)> = ways.into_iter().map(|way| (far(way), way)).collect();
    ways.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (distance, way) in ways {
        let sheet = Sheet::ball(frame, radius, -way)?;
        if distance < 1e-6 * radius {
            break;
        }
        // The point is outside when the borders enclose an area to their left that does not reach it
        let area: f64 = borders.iter().map(|border| border.ring(&sheet).area()).sum();
        if area > 0.0 {
            return Ok(sheet);
        }
    }
    Err(Error::missing("a face that covers almost all of a sphere", "body"))
}

/// A surface without borders, closed on all sides.
fn whole(surface: &Surface) -> Result<Facets> {
    let (u, v) = match surface {
        Surface::Sphere { .. } => ((0.0, TAU), (-FRAC_PI_2, FRAC_PI_2)),
        Surface::Torus { .. } => ((0.0, TAU), (0.0, TAU)),
        Surface::Spline(spline) => (spline.domain_u(), spline.domain_v()),
        _ => return Err(Error::refused("a face without a border on a surface that has no end")),
    };
    let patch = surface.facets(u, v, DISTANCE, (&[], &[]))?;
    let triangles = patch.triangles.iter().map(|t| t.map(|i| net::OWN + i)).collect();
    Ok(Facets { triangles, own: patch.points })
}
