// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Letters pushed along one direction onto whatever faces lie there.
//!
//! The letters come from the side to which z of the frame points. A letter goes onto the first faces that a line against
//! z meets; faces behind them, as the floor of a hollow or the underside, stay as they are. Every letter has to lie on
//! the body with all of its area: one that reaches over a rim is refused, as Fusion's EmbossFeatures refuses text that
//! runs off its face. Raised letters never hang in the air. A cut letter may go right through a thin wall.

use super::{Relief, asked};
use crate::checks::{known, missing};
use crate::extrude::{Extrude, extrude};
use crate::moved::moved;
use body::measure::{Bounds, bounds};
use body::{Body, Shapes, cut, intersect, join, pieces};
use geom::{DISTANCE, Frame};
use num::{Error, Matrix, Result, Vec3};
use sketch::Area;
use std::collections::BTreeSet;

/// Where the letters end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ends {
    /// All letters end in one plane, the height above the plane of the frame for raised letters and below it for cut
    /// ones.
    Flat,
    /// They end in a copy of the body's skin, shifted by the height along the push: equally high everywhere, on any face.
    Along,
}

/// A body thinner than the height of raised letters along the push is filled in so many steps at most.
const STEPS: [usize; 4] = [1, 2, 4, 8];

/// How far a triangle has to lean for its side to count, as the z of its unit normal in the frame of the letters.
const LEVEL: f64 = 1e-6;

/// The body with letters pushed along the normal of `place` onto it. The areas lie in the plane of x and y of `place`
/// (as `sketch::letters::draw` gives them), the letters come from the side of its z. `height` is above 0, in millimetres;
/// with `Ends::Flat` it counts from the plane of the frame, with `Ends::Along` from the faces.
///
/// Refused: a letter that does not lie on the body with all of its area (it reaches over a rim, or onto a wall along the
/// push), a flat end that lies below a face under a raised letter or above one under a cut letter, a body thinner than
/// an eighth of the height under raised letters with `Ends::Along`, and a surface body. Missing: a letter that reaches
/// under another part of the body.
pub fn letters_straight(
    shapes: &mut Shapes,
    body: &Body,
    areas: &[Area],
    place: &Frame,
    height: f64,
    relief: Relief,
    end: Ends,
) -> Result<Body> {
    known(shapes, Some(body), None)?;
    asked(areas, height)?;
    if !body.solid || body.mesh.triangles.is_empty() {
        return Err(Error::refused("letters need a solid body"));
    }
    let Bounds { min, max } = bounds(&body.mesh, place)?;
    let skin = Skin::new(body, place);
    let mut tools = Vec::new();
    for (number, area) in areas.iter().enumerate() {
        let own = area.place_in(place);
        let (from, to) = match (end, relief) {
            (Ends::Flat, Relief::Raised) => (min.z - 1.0, height),
            (Ends::Flat, Relief::Cut) => (-height, max.z + 1.0),
            (Ends::Along, _) => (min.z - 1.0, max.z + height + 1.0),
        };
        if from >= to {
            return Err(off(number));
        }
        let step = Extrude { place: own, borders: &area.borders, start: from, end: to, taper: [0.0; 2], solid: true };
        let prism = extrude(shapes, &step)?;
        tools.extend(skin.letter(shapes, body, &prism, number, area, height, relief, end)?);
    }
    let tools: Vec<&Body> = tools.iter().collect();
    match relief {
        Relief::Raised => {
            let all: Vec<&Body> = std::iter::once(body).chain(tools).collect();
            join(shapes, &all)
        }
        Relief::Cut => cut(shapes, body, &tools),
    }
}

fn off(number: usize) -> Error {
    Error::refused(format!(
        "letter {number} does not lie on the body with all of its area: it reaches over a rim, onto a wall along the \
         push, or past the plane where it should end"
    ))
}

/// The body as seen along the push.
struct Skin {
    place: Frame,
    /// The triangles of the body in coordinates of the frame.
    triangles: Vec<[Vec3; 3]>,
    /// The numbers of the surfaces of the body.
    surfaces: BTreeSet<u32>,
}

impl Skin {
    fn new(body: &Body, place: &Frame) -> Skin {
        let triangles = body.mesh.triangles.iter();
        let triangles = triangles.map(|t| t.map(|i| place.local(body.mesh.points[i as usize]))).collect();
        Skin { place: *place, triangles, surfaces: body.mesh.surfaces.iter().copied().collect() }
    }

    /// Whether a line from here towards the letters meets the body.
    fn hidden(&self, from: Vec3) -> bool {
        let above = from.z + 4.0 * DISTANCE;
        self.triangles.iter().any(|[a, b, c]| {
            let side = |p: &Vec3, q: &Vec3| (q.x - p.x) * (from.y - p.y) - (q.y - p.y) * (from.x - p.x);
            let [u, v, w] = [side(b, c), side(c, a), side(a, b)];
            let all = u + v + w;
            if all == 0.0 || !((u >= 0.0 && v >= 0.0 && w >= 0.0) || (u <= 0.0 && v <= 0.0 && w <= 0.0)) {
                return false;
            }
            (a.z * u + b.z * v + c.z * w) / all > above
        })
    }

    /// The bodies to join to the body or to cut from it for one letter.
    #[allow(clippy::too_many_arguments)] // what one letter needs, each with its name
    fn letter(
        &self,
        shapes: &mut Shapes,
        body: &Body,
        prism: &Body,
        number: usize,
        area: &Area,
        height: f64,
        relief: Relief,
        end: Ends,
    ) -> Result<Vec<Body>> {
        // The area of the letter as the facets of the prism have it
        let wanted: f64 = self.projected(prism).filter(|(_, _, across)| *across > 0.0).map(|t| t.2).sum();
        let round: f64 = area.borders.iter().flatten().map(|(_, piece)| piece.curve_length()).sum();
        let slack = 2.0 * DISTANCE * round + 1e-9 * wanted;
        let steps: &[usize] = if end == Ends::Along && relief == Relief::Raised { &STEPS } else { &STEPS[..1] };
        let mut floating = false;
        for &count in steps {
            let material = match (end, relief) {
                (Ends::Flat, Relief::Raised) => cut(shapes, prism, &[body])?,
                (Ends::Flat, Relief::Cut) => intersect(shapes, prism, body)?,
                (Ends::Along, Relief::Raised) => {
                    let mut copies = Vec::with_capacity(count);
                    for i in 1..=count {
                        copies.push(self.shifted(shapes, body, height * i as f64 / count as f64)?);
                    }
                    let copies: Vec<&Body> = copies.iter().collect();
                    let whole = join(shapes, &copies)?;
                    let inside = intersect(shapes, prism, &whole)?;
                    cut(shapes, &inside, &[body])?
                }
                (Ends::Along, Relief::Cut) => {
                    let lower = self.shifted(shapes, body, -height)?;
                    let inside = intersect(shapes, prism, body)?;
                    cut(shapes, &inside, &[&lower])?
                }
            };
            let mut kept = Vec::new();
            let mut covered = 0.0;
            let mut thin = false;
            for piece in pieces(&material)? {
                // Raised letters rest on the body with their lower side, cut ones begin in it with their upper side
                let way = if relief == Relief::Raised { -1.0 } else { 1.0 };
                let mut touching = 0.0;
                let (mut seen, mut hidden) = (0, 0);
                for (surface, middle, across) in self.projected(&piece) {
                    if across * way > 0.0 && self.surfaces.contains(&surface) {
                        touching += across * way;
                        if self.hidden(middle) {
                            hidden += 1;
                        } else {
                            seen += 1;
                        }
                    }
                }
                if seen == 0 {
                    continue;
                }
                if hidden > 0 {
                    return Err(missing("a letter that reaches under another part of the body"));
                }
                if end == Ends::Along && relief == Relief::Raised {
                    thin |= self.projected(&piece).any(|(s, _, across)| across < -slack && !self.surfaces.contains(&s));
                }
                covered += touching;
                kept.push(piece);
            }
            // What floats above a thin wall covers nothing: finer steps may still reach down to the body
            floating = thin;
            if !thin && (covered - wanted).abs() <= slack {
                return Ok(kept);
            }
        }
        if floating {
            return Err(Error::refused(format!(
                "letter {number}: the body under it is thinner than an eighth of the height, it would hang in the air"
            )));
        }
        Err(off(number))
    }

    fn shifted(&self, shapes: &mut Shapes, body: &Body, by: f64) -> Result<Body> {
        moved(shapes, body, &Matrix { origin: self.place.z * by, ..Matrix::IDENTITY })
    }

    /// For every triangle of a body its surface, its middle in the frame and its area seen along the push, above 0 when
    /// it looks towards the letters. Triangles along the push are left out.
    fn projected<'a>(&'a self, body: &'a Body) -> impl Iterator<Item = (u32, Vec3, f64)> + 'a {
        body.mesh.triangles.iter().zip(&body.mesh.surfaces).filter_map(|(t, surface)| {
            let [a, b, c] = t.map(|i| self.place.local(body.mesh.points[i as usize]));
            let normal = (b - a).cross(c - a);
            let across = normal.z / 2.0;
            (normal.z.abs() > LEVEL * normal.length()).then(|| (*surface, (a + b + c) / 3.0, across))
        })
    }
}

/// The length of a piece of a border, near enough for a tolerance.
trait Length {
    fn curve_length(&self) -> f64;
}

impl Length for geom::Segment {
    fn curve_length(&self) -> f64 {
        let at = |i: usize| self.curve.point(self.start + (self.end - self.start) * i as f64 / 16.0);
        (0..16).map(|i| (at(i + 1) - at(i)).length()).sum()
    }
}
