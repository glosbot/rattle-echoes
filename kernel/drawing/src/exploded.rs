// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies of an assembly moved apart, with trail lines from where each part was to where it is (ISO 128, exploded views).

use crate::ink::{Ink, Pen};
use crate::view::View;
use body::{Body, Shapes};
use feature::moved;
use geom::{Curve, Segment};
use num::{Error, Matrix, Result, Vec3};

/// How the parts are moved apart.
#[derive(Clone, Debug, PartialEq)]
pub enum Explosion {
    /// One way for each body, in the order of the bodies.
    Given(Vec<Vec3>),
    /// Along a direction: the bodies keep their order along it and their place beside it, and the next one starts `gap`
    /// after the one before has ended. The first one stays.
    Along {
        /// The direction; its length does not count.
        axis: Vec3,
        /// The room between the boxes, in millimetres, 0 or more.
        gap: f64,
    },
    /// Away from the middle of all boxes, each as far as its middle is from it, times one factor: the smallest factor,
    /// at least 1, at which no two boxes overlap and `gap` lies between them.
    Outwards {
        /// The room between the boxes, in millimetres, 0 or more.
        gap: f64,
    },
}

/// Bodies moved apart.
#[derive(Clone, Debug, PartialEq)]
pub struct Exploded {
    /// The bodies in their new places, in the order given.
    pub bodies: Vec<Body>,
    /// How far and which way each one went.
    pub moves: Vec<Vec3>,
    /// A straight line in space for each body that moved: from the middle of its box before to that after.
    pub trails: Vec<Segment>,
}

/// The lowest and highest corner of the points of a body.
fn corners(body: &Body) -> Result<[Vec3; 2]> {
    let first = body.mesh.points.first().ok_or_else(|| Error::argument("an empty body has no place"))?;
    let grow = |[low, high]: [Vec3; 2], p: &Vec3| {
        [
            Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z)),
            Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z)),
        ]
    };
    Ok(body.mesh.points.iter().fold([*first, *first], grow))
}

fn middle([low, high]: [Vec3; 2]) -> Vec3 {
    (low + high) / 2.0
}

fn parts(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

fn along(boxes: &[[Vec3; 2]], axis: Vec3, gap: f64) -> Result<Vec<Vec3>> {
    let way = axis.unit().ok_or_else(|| Error::argument("an explosion needs a direction"))?;
    // The interval of each box along the direction, from its eight corners
    let spans: Vec<(f64, f64)> = boxes
        .iter()
        .map(|[a, b]| {
            let near = way.x.min(0.0) * b.x + way.y.min(0.0) * b.y + way.z.min(0.0) * b.z;
            let near = near + way.x.max(0.0) * a.x + way.y.max(0.0) * a.y + way.z.max(0.0) * a.z;
            let far = way.x.max(0.0) * b.x + way.y.max(0.0) * b.y + way.z.max(0.0) * b.z;
            let far = far + way.x.min(0.0) * a.x + way.y.min(0.0) * a.y + way.z.min(0.0) * a.z;
            (near, far)
        })
        .collect();
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_by(|&i, &j| {
        let centre = |k: usize| spans[k].0 + spans[k].1;
        centre(i).total_cmp(&centre(j)).then(i.cmp(&j))
    });
    let mut moves = vec![Vec3::ZERO; boxes.len()];
    let mut end = None;
    for i in order {
        let (low, high) = spans[i];
        let shift = end.map_or(0.0, |end: f64| (end + gap - low).max(0.0));
        moves[i] = way * shift;
        end = Some(end.map_or(high + shift, |e: f64| e.max(high + shift)));
    }
    Ok(moves)
}

fn outwards(boxes: &[[Vec3; 2]], gap: f64) -> Result<Vec<Vec3>> {
    let all = boxes.iter().fold(boxes[0], |[low, high], [a, b]| {
        [
            Vec3::new(low.x.min(a.x), low.y.min(a.y), low.z.min(a.z)),
            Vec3::new(high.x.max(b.x), high.y.max(b.y), high.z.max(b.z)),
        ]
    });
    let centre = middle(all);
    let mut factor: f64 = 1.0;
    for i in 0..boxes.len() {
        for j in 0..i {
            let apart = parts(middle(boxes[i]) - middle(boxes[j]));
            let half = |k: usize| parts(boxes[k][1] - boxes[k][0]).map(|x| x / 2.0);
            let (one, two) = (half(i), half(j));
            // Boxes are apart when they are apart along one axis
            let needed = (0..3)
                .filter(|&k| apart[k].abs() > 1e-9)
                .map(|k| (one[k] + two[k] + gap) / apart[k].abs())
                .fold(f64::INFINITY, f64::min);
            if !needed.is_finite() {
                return Err(Error::refused(format!(
                    "bodies {j} and {i} have the same middle and cannot be moved apart from the middle; give an axis"
                )));
            }
            factor = factor.max(needed);
        }
    }
    Ok(boxes.iter().map(|b| (middle(*b) - centre) * (factor - 1.0)).collect())
}

/// Moves bodies apart. An argument: no body or an empty one, a number of ways that does not fit, a gap below 0, a way
/// that is not a number. Refused: two boxes with one middle when moved from the middle outwards.
pub fn exploded(shapes: &mut Shapes, bodies: &[&Body], how: &Explosion) -> Result<Exploded> {
    if bodies.is_empty() {
        return Err(Error::argument("there is no body to move apart"));
    }
    let boxes = bodies.iter().map(|body| corners(body)).collect::<Result<Vec<_>>>()?;
    let gap_ok = |gap: f64| {
        if gap >= 0.0 && gap.is_finite() { Ok(()) } else { Err(Error::argument("a gap is 0 mm or more")) }
    };
    let moves = match how {
        Explosion::Given(ways) => {
            if ways.len() != bodies.len() || !ways.iter().all(|w| w.length().is_finite()) {
                return Err(Error::argument("each body needs one way, a number"));
            }
            ways.clone()
        }
        Explosion::Along { axis, gap } => {
            gap_ok(*gap)?;
            along(&boxes, *axis, *gap)?
        }
        Explosion::Outwards { gap } => {
            gap_ok(*gap)?;
            outwards(&boxes, *gap)?
        }
    };
    let mut result = Exploded { bodies: Vec::new(), moves, trails: Vec::new() };
    for (k, body) in bodies.iter().enumerate() {
        let way = result.moves[k];
        let matrix = Matrix { x: Vec3::X, y: Vec3::Y, z: Vec3::Z, origin: way };
        result.bodies.push(moved(shapes, body, &matrix)?);
        if let Some(direction) = way.unit().filter(|_| way.length() > 1e-6) {
            let from = middle(boxes[k]);
            result.trails.push(Segment {
                curve: Curve::Line { origin: from, direction },
                start: 0.0,
                end: way.length(),
            });
        }
    }
    Ok(result)
}

impl Exploded {
    /// The trails as they look in a view, drawn with the pen of moved parts: only what no part hides.
    pub fn trail_ink(&self, view: &View) -> Result<Ink> {
        view.check()?;
        let ways: Vec<[Vec3; 2]> = self.trails.iter().map(|trail| [trail.start_point(), trail.end_point()]).collect();
        let mut ink = Ink::default();
        for [from, to] in crate::quick::uncovered(&self.bodies, view, &ways)? {
            ink.line(from, to, Pen::Phantom);
        }
        Ok(ink)
    }

    /// The whole view: visible and, when asked for, hidden lines of the moved bodies, and the trails.
    pub fn draw(&self, shapes: &Shapes, view: &View, shown: crate::Shown) -> Result<Ink> {
        let bodies: Vec<&Body> = self.bodies.iter().collect();
        let mut ink = self.trail_ink(view)?;
        ink.add(crate::ink(&crate::hidden_lines(shapes, &bodies, view)?, shown));
        Ok(ink)
    }
}
