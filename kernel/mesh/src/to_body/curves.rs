// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The exact curve of a border: a line, a circle, an ellipse, or a spline through places on both surfaces.

use super::build::Seam;
use super::groups::Skin;
use super::round::{Kind, Round};
use super::small::onto;
use geom::{Curve, Frame, Segment, Spline};
use num::{Error, Result, Vec3};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// So far, in millimetres, an exact curve may lie from the two surfaces.
const EXACT: f64 = 1e-6;
/// Surfaces that meet with a smaller sine between their normals only touch each other: then only the points of the mesh say
/// where the border runs.
const TOUCH: f64 = 0.02;

/// The place on all surfaces that is nearest to a point, no farther than `most` from it.
pub fn seated(p: Vec3, skins: &[Skin], most: f64) -> Vec3 {
    let mut q = p;
    for _ in 0..30 {
        let planes: Vec<(Vec3, f64)> = skins.iter().filter_map(|s| s.beside(q)).map(|(far, n)| (n, far)).collect();
        let step = onto(&planes, most);
        q = q + step;
        if step.length() < 1e-14 * (1.0 + q.length()) {
            break;
        }
    }
    if (q - p).length() <= 2.0 * most { q } else { p }
}

/// What is known about a border.
pub struct Border<'a> {
    /// The points of the mesh along it, both ends in their final places. A closed one ends where it begins.
    pub points: &'a [Vec3],
    pub closed: bool,
    pub skins: &'a [Skin],
    /// How far the points of the mesh lie beside the surfaces.
    pub near: f64,
    /// It divides one smooth skin.
    pub seam: Option<&'a Seam>,
    /// So far, at most, a point on a flat side is moved to the surface.
    pub most: f64,
}

impl Border<'_> {
    /// Its curve, from the first point to the last.
    pub fn curve(&self) -> Result<Segment> {
        if let Some(seam) = self.seam {
            return self.through_skin(seam);
        }
        let ends = [self.points[0], self.points[self.points.len() - 1]];
        let touches = self.skins.len() == 2
            && self.points.iter().any(|p| match [self.skins[0].beside(*p), self.skins[1].beside(*p)] {
                [Some((_, n)), Some((_, m))] => n.cross(m).length() < TOUCH,
                _ => false,
            });
        let mut points = self.points.to_vec();
        let last = points.len() - 1;
        if !touches {
            points[1..last].iter_mut().for_each(|p| *p = seated(*p, self.skins, self.most));
        }
        let flat = self.skins.iter().all(|skin| matches!(skin, Skin::Flat(_)));
        let within = if touches || flat { 4.0 * self.near } else { (self.near / 4.0).max(EXACT * 5.0) };
        if let Some(line) = self.line(ends, &points, within) {
            return Ok(line);
        }
        if let Some(circle) = self.circle(&points, within) {
            return Ok(circle);
        }
        if touches || self.skins.iter().all(|skin| *skin == Skin::Free) {
            return self.near_curve(&points);
        }
        self.through(points)
    }

    /// The smooth curve through points of a skin, square to its normals at both ends.
    fn through_skin(&self, seam: &Seam) -> Result<Segment> {
        let points = spaced(self.points, &seam.fixed);
        if self.closed {
            return Ok(whole(Spline::through_closed(&points[..points.len() - 1]).map_err(Error::refused)?));
        }
        let first = whole(Spline::through(&points, None, None).map_err(Error::refused)?);
        let mut ways = vec![None; points.len()];
        for (i, t, normal) in [(0, first.start, seam.normals[0]), (points.len() - 1, first.end, seam.normals[1])] {
            let [_, speed, _] = first.curve.derivatives(t);
            ways[i] = (speed - normal * speed.dot(normal)).unit();
        }
        Ok(whole(Spline::through_with(&points, false, &ways)?))
    }

    /// A straight border, when both surfaces hold it.
    fn line(&self, [a, b]: [Vec3; 2], points: &[Vec3], within: f64) -> Option<Segment> {
        let (length, way) = ((b - a).length(), (b - a).unit()?);
        if self.closed || !self.skins.iter().all(|skin| holds_line(skin, a, way, length, within)) {
            return None;
        }
        let beside = |p: &Vec3| (*p - a - way * (*p - a).dot(way)).length();
        let straight = points.iter().all(|p| beside(p) <= within);
        straight.then_some(Segment { curve: Curve::Line { origin: a, direction: way }, start: 0.0, end: length })
    }

    /// A circle around the axis of one of the surfaces, or the ellipse of a plane that cuts a cylinder.
    fn circle(&self, points: &[Vec3], within: f64) -> Option<Segment> {
        for (i, skin) in self.skins.iter().enumerate() {
            let Skin::Round(round, _) = skin else { continue };
            let other = self.skins.get(1 - i);
            let round = match (round.kind, other) {
                // Every circle on a ball has the axis that its other surface gives
                (Kind::Ball, Some(Skin::Flat(flat))) => Round { axis: flat.normal, ..*round },
                (Kind::Ball, Some(Skin::Round(other, _))) => Round { axis: (other.at - round.at).unit()?, ..*round },
                (Kind::Ball, _) => continue,
                _ => *round,
            };
            let (_, far, height) = round.local(points[0]);
            let same = |p: &Vec3| {
                let (_, f, h) = round.local(*p);
                (f - far).abs() <= within && (h - height).abs() <= within
            };
            let origin = round.at + round.axis * height;
            if far > 4.0 * within && points.iter().all(same) {
                let frame = Frame::new(origin, round.axis, points[0] - origin)?;
                let curve = Curve::Circle { frame, radius: far };
                if self.holds(&curve, points, within) {
                    return self.piece(curve, points);
                }
            }
            if let (Kind::Cylinder, Some(Skin::Flat(flat))) = (round.kind, other) {
                let slope = flat.normal.dot(round.axis);
                let along = (round.axis - flat.normal * slope).unit()?;
                if slope.abs() < 1e-3 {
                    continue;
                }
                let centre = round.at - round.axis * (flat.above(round.at) / slope);
                let frame = Frame::new(centre, flat.normal, along)?;
                let curve = Curve::Ellipse { frame, major: round.radius / slope.abs(), minor: round.radius };
                if points.iter().all(|p| (curve.point(curve.nearest(*p)) - *p).length() <= within) {
                    return self.piece(curve, points);
                }
            }
        }
        None
    }

    /// Whether a curve lies on both surfaces between the points, too.
    fn holds(&self, curve: &Curve, points: &[Vec3], within: f64) -> bool {
        points.windows(2).all(|pair| {
            let p = curve.point(curve.nearest((pair[0] + pair[1]) / 2.0));
            self.skins.iter().filter_map(|skin| skin.beside(p)).all(|(beside, _)| beside.abs() <= 4.0 * within)
        })
    }

    /// The part of a round curve along the points.
    fn piece(&self, curve: Curve, points: &[Vec3]) -> Option<Segment> {
        let start = curve.nearest(points[0]);
        let mut end = start;
        for p in &points[1..] {
            let step = curve.nearest(*p) - end;
            end += step - (step / TAU).round() * TAU;
        }
        if self.closed {
            end = start + if end > start { TAU } else { -TAU };
        }
        let turn = (end - start).abs();
        // Two points of half a circle leave open which half it is
        (turn > 0.0 && turn <= TAU + 1e-9 && points.len() > if turn > 0.9 * PI { 3 } else { 1 }).then_some(Segment {
            curve,
            start,
            end,
        })
    }

    /// The spline through places on both surfaces, as many as it takes to stay on them in between.
    fn through(&self, mut points: Vec<Vec3>) -> Result<Segment> {
        let mut worst = f64::INFINITY;
        for _ in 0..9 {
            let count = points.len();
            let curve = match self.closed {
                true if count > 3 => Spline::through_closed(&points[..count - 1]),
                _ => Spline::through(&points, None, None),
            };
            let curve = curve.map_err(Error::refused)?;
            let mut places = vec![0.0];
            for pair in points.windows(2) {
                places.push(places[places.len() - 1] + (pair[1] - pair[0]).length());
            }
            let scale = (curve.knots[curve.knots.len() - 1 - curve.degree] - curve.knots[curve.degree])
                / places[places.len() - 1];
            let from = curve.knots[curve.degree];
            let mut more = vec![points[0]];
            worst = 0.0;
            for (pair, place) in points.windows(2).zip(places.windows(2)) {
                let middle = curve.point(from + (place[0] + place[1]) / 2.0 * scale);
                let far = self.skins.iter().filter_map(|s| s.beside(middle)).map(|b| b.0.abs()).fold(0.0, f64::max);
                worst = worst.max(far);
                if far > EXACT {
                    more.push(seated(middle, self.skins, self.most));
                }
                more.push(pair[1]);
            }
            if worst <= EXACT {
                return Ok(whole(curve));
            }
            points = more;
        }
        Err(Error::limit(format!("a border between two faces stays {worst:.1e} mm beside their surfaces")))
    }

    /// A smooth curve near the points, where nothing else says where the border runs.
    fn near_curve(&self, points: &[Vec3]) -> Result<Segment> {
        let own = if self.closed { &points[..points.len() - 1] } else { points };
        Ok(whole(Spline::near_points(own, self.closed && own.len() > 2, [None; 2], self.near)?.curve))
    }
}

/// The points without those that lie close beside another one; both ends and what is `fixed` stay.
fn spaced(points: &[Vec3], fixed: &[bool]) -> Vec<Vec3> {
    let mut ways: Vec<f64> = points.windows(2).map(|pair| (pair[1] - pair[0]).length()).collect();
    ways.sort_by(f64::total_cmp);
    let least = 0.35 * ways[ways.len() * 2 / 3];
    let last = points.len() - 1;
    let mut kept: Vec<usize> = vec![0];
    for i in 1..=last {
        let stays = i == last || fixed[i];
        let near = |other: usize| (points[i] - points[other]).length() < least;
        while let Some(&other) = kept.last().filter(|&&other| near(other)) {
            if !stays || other == 0 || fixed[other] {
                break;
            }
            kept.pop();
        }
        if stays || !near(kept[kept.len() - 1]) {
            kept.push(i);
        }
    }
    kept.into_iter().map(|i| points[i]).collect()
}

fn whole(curve: Spline) -> Segment {
    let (start, end) = (curve.knots[curve.degree], curve.knots[curve.knots.len() - 1 - curve.degree]);
    Segment { curve: Curve::Spline(Arc::new(curve)), start, end }
}

/// Whether a surface can hold a straight line from here on.
fn holds_line(skin: &Skin, from: Vec3, way: Vec3, length: f64, within: f64) -> bool {
    match skin {
        Skin::Flat(_) | Skin::Free => true,
        Skin::Round(round, _) => match round.kind {
            Kind::Ball | Kind::Ring => false,
            Kind::Cylinder | Kind::Cone => {
                let on = |share: f64| round.beside(from + way * (length * share)).0.abs() <= within;
                let sideways = round.local(from).0.cross(round.axis).dot(way).abs();
                on(0.25) && on(0.5) && on(0.75) && sideways < 0.05
            }
        },
    }
}
