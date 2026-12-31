// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::plane::given;
use crate::solver::Entity;
use crate::{CurveKind, Drawing};
use num::{Error, Matrix, Result, Vec3};

/// How far a matrix may be from a turn and a shift in the plane before it counts as something else.
const RIGID: f64 = 1e-9;

impl Drawing {
    /// Moves curves with their points, and single points, all together by a turn in the plane and a shift. A line or a
    /// spline that hangs on one of these points without being among `what` follows it. Gives every point that moved.
    ///
    /// Refused: what is not there, and a reference curve. Missing: any other matrix; an arc of which only a part would
    /// move; a curve with a direction of its own that is not among `what`. Then nothing changes.
    pub fn shift(&mut self, what: &[Entity], by: &Matrix) -> Result<Vec<Entity>> {
        let near = |a: Vec3, b: Vec3| (a - b).length() <= RIGID;
        if !near(by.z, Vec3::Z) || !near(by.x.cross(by.y), Vec3::Z) || !near(by.y, Vec3::Z.cross(by.x)) {
            return Err(missing("moving curves by more than a turn in the plane of the sketch and a shift"));
        }
        let mut points = Vec::new();
        for &own in what {
            if !self.has(own) {
                return Err(Error::refused(format!("{own:?} cannot be moved: the drawing does not have it")));
            }
            match own {
                Entity::Point(number) => points.push(number as u32),
                Entity::Curve(number) if self.curves[number].reference => {
                    return Err(Error::refused("a reference curve stays where the edge is that it comes from"));
                }
                Entity::Curve(number) => points.extend(self.curves[number].kind.points()),
            }
        }
        points.sort_unstable();
        points.dedup();
        for &point in &points {
            given(by.point(self.points[point as usize]))?;
        }
        let mut curves = self.curves.clone();
        for (number, curve) in curves.iter_mut().enumerate() {
            let hangs = curve.kind.points();
            let along = hangs.iter().filter(|point| points.contains(point)).count();
            if along == 0 {
                continue;
            }
            let is_named = what.contains(&Entity::Curve(number));
            match &mut curve.kind {
                CurveKind::Line { .. } | CurveKind::Circle { .. } | CurveKind::Control { .. } => {}
                CurveKind::Fitted { directions: [None, None], .. } => {}
                CurveKind::Arc { .. } if along == hangs.len() => {}
                CurveKind::Arc { .. } => return Err(missing("moving a part of an arc")),
                _ if !is_named => return Err(missing("moving a point of a curve that has a direction of its own")),
                CurveKind::Ellipse { major, .. } => *major = by.vector(*major),
                CurveKind::Fitted { directions, .. } => {
                    directions.iter_mut().flatten().for_each(|direction| *direction = by.vector(*direction));
                }
                CurveKind::Exact { curve, .. } => {
                    *curve = curve.moved(by).ok_or_else(|| Error::broken("a curve cannot be moved"))?;
                }
                CurveKind::Gone => {}
            }
        }
        self.curves = curves;
        for &point in &points {
            self.points[point as usize] = by.point(self.points[point as usize]);
        }
        Ok(points.into_iter().map(|point| Entity::Point(point as usize)).collect())
    }
}

fn missing(what: &str) -> Error {
    Error::missing(what, "sketch")
}
