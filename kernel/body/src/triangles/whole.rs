// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Even nets of a whole tube, a lemon, an apple or a closed free surface: faces without a border. They are cut along one or two circles, each
//! piece gets a net of its own between the same points, and the pieces are joined again.

use super::Pattern;
use super::chart::{Border, chart};
use super::net::Net;
use super::part::{OWN, Part, Spot};
use super::part_of;
use super::refine::{Refined, Wanted, refine, step_by_bend};
use super::wanted::size;
use geom::Surface;
use num::{Error, Result, Vec3};
use std::f64::consts::{PI, TAU};

/// A circle around a surface: the parameter that stays the same along it.
#[derive(Clone, Copy)]
struct Circle {
    /// 0 when u goes around, 1 when v does.
    around: usize,
    /// Where the way around begins, and how long it is.
    turn: (f64, f64),
    /// The value of the other parameter.
    at: f64,
}

impl Circle {
    fn place(&self, part: f64) -> [f64; 2] {
        let turn = self.turn.0 + self.turn.1 * part;
        if self.around == 0 { [turn, self.at] } else { [self.at, turn] }
    }
}

/// The circles along which a surface that covers the whole of its body is cut. Empty when it does not close.
fn circles(surface: &Surface) -> Vec<Circle> {
    match surface {
        Surface::Torus { major, minor, .. } => {
            let circle = |at: f64| Circle { around: 0, turn: (0.0, TAU), at };
            if major > minor { vec![circle(0.0), circle(PI)] } else { vec![circle(0.0)] }
        }
        Surface::Spline(spline) => {
            let sizes = [spline.domain_u(), spline.domain_v()].map(|(first, last)| (first, last - first));
            let closed = [spline.is_closed_u(), spline.is_closed_v()];
            let Some(around) = (0..2).find(|axis| closed[*axis]) else { return Vec::new() };
            let (first, size) = sizes[1 - around];
            let circle = |part: f64| Circle { around, turn: sizes[around], at: first + size * part };
            // Closed the other way as well, or with a tip at each end
            if closed[1 - around] { vec![circle(0.25), circle(0.75)] } else { vec![circle(0.5)] }
        }
        _ => Vec::new(),
    }
}

/// The net of a surface that covers the whole of its body: a tube, one of the two skins of a tube that crosses its axis, or
/// a free surface. `None` for other surfaces.
pub(super) fn whole(surface: &Surface, wanted: &Wanted) -> Result<Option<Part>> {
    let circles = circles(surface);
    if circles.is_empty() {
        return Ok(None);
    }
    let limits = &wanted.limits;
    // How many points each circle needs
    let mut counts: Vec<f64> = Vec::new();
    for circle in &circles {
        let (mut step, mut length) = (f64::INFINITY, 0.0);
        for i in 0..64 {
            let at = circle.place(f64::from(i) / 64.0);
            let place = surface.point(at[0], at[1]);
            let next = circle.place(f64::from(i + 1) / 64.0);
            length += size(surface.point(next[0], next[1]) - place);
            step = step.min(0.75 * wanted.fineness.near(place, &[wanted.face], None).min(limits.longest));
            step = step.min(step_by_bend(surface, limits, place, || at));
        }
        counts.push((length * 1.001 / step).max(TAU / limits.angle.min(1.0)).max(6.0));
    }
    for _ in 0..8 {
        if counts.iter().any(|count| !(*count <= 1e6)) {
            return Err(Error::limit("a whole closed surface needs more than a million points around it"));
        }
        // Four-sided pieces need an even number of points around
        let whole: Vec<usize> = counts.iter().map(|count| (count / 4.0).ceil() as usize * 4).collect();
        let mut points: Vec<Vec3> = Vec::new();
        let rings: Vec<Ring> = circles
            .iter()
            .zip(&whole)
            .map(|(circle, count)| {
                let at = |i: usize, shift: f64| {
                    let [u, v] = circle.place((i as f64 + shift) / *count as f64);
                    surface.point(u, v)
                };
                let first = points.len() as u32;
                points.extend((0..*count).map(|i| at(i, 0.0)));
                Ring { first, between: (0..*count).map(|i| at(i, 0.5)).collect() }
            })
            .collect();
        // The face lies on the left of a circle in the way of u, and on the right of one in the way of v
        let turned = circles[0].around == 1;
        let pieces = if rings.len() == 1 {
            vec![vec![rings[0].border(&points, false)], vec![rings[0].border(&points, true)]]
        } else {
            [[0, 1], [1, 0]]
                .map(|[low, high]| [(low, turned), (high, !turned)].map(|(k, back)| rings[k].border(&points, back)))
                .map(Vec::from)
                .into()
        };
        let mut joined = Part { own: points.clone(), ..Part::default() };
        let mut closer = false;
        for borders in pieces {
            let chart = chart(surface, &borders)?;
            let Some(mut net) = Net::new(&chart, &points, surface)? else {
                closer = true;
                break;
            };
            match refine(&mut net, wanted)? {
                Refined::Yes => {}
                Refined::Closer(_) | Refined::Folded => {
                    closer = true;
                    break;
                }
            }
            let quads = matches!(wanted.fineness.pattern, Pattern::Quads { .. });
            join(&mut joined, part_of(&net, surface, quads, wanted.fineness.threads));
        }
        if !closer {
            return Ok(Some(joined));
        }
        counts.iter_mut().for_each(|count| *count *= 1.4);
    }
    Err(Error::missing("an even net of a whole closed surface this narrow", "body"))
}

/// A circle on which two pieces meet.
struct Ring {
    first: u32,
    between: Vec<Vec3>,
}

impl Ring {
    /// The circle as a border, with rising u or `back`.
    fn border(&self, points: &[Vec3], back: bool) -> Border {
        let count = self.between.len();
        let numbers: Vec<u32> =
            (0..count).map(|i| self.first + if back { (count - i) % count } else { i } as u32).collect();
        Border {
            points: numbers.iter().map(|number| points[*number as usize]).collect(),
            between: (0..count).map(|i| self.between[if back { count - 1 - i } else { i }]).collect(),
            steps: (0..count as u32).map(|i| (0, i)).collect(),
            numbers,
        }
    }
}

/// Adds a piece whose border points are the first ones of the whole.
fn join(whole: &mut Part, piece: Part) {
    let (point, spot) = (whole.own.len() as u32, whole.spots.len() as u32);
    whole.own.extend(piece.own);
    whole.spots.extend(piece.spots.into_iter().map(|own| Spot {
        point: OWN | if own.point & OWN != 0 { point + (own.point ^ OWN) } else { own.point },
        ..own
    }));
    whole.triangles.extend(piece.triangles.into_iter().map(|t| t.map(|i| spot + i)));
    whole.quads.extend(piece.quads.into_iter().map(|q| q.map(|i| spot + i)));
}
