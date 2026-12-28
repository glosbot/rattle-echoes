// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What equal bevels around the loops of a flat face take away, added up in thin layers without the kernel.

use body::{Shapes, Topology};
use feature::{Bevel, BevelSize};
use geom::{Curve, Frame, Surface};
use num::Vec3;

/// A rectangle whose corners may be round. A circle is one whose radius is as large as its half sides.
#[derive(Clone, Copy, Debug)]
struct Outline {
    centre: [f64; 2],
    half: [f64; 2],
    /// Left below, right below, left above, right above.
    radius: [f64; 4],
    bevelled: bool,
}

impl Outline {
    /// Moved outwards. Round corners stay round, sharp ones stay sharp.
    fn moved(&self, by: f64) -> Outline {
        let radius = self.radius.map(|radius| if radius > 0.0 { (radius + by).max(0.0) } else { 0.0 });
        Outline { half: self.half.map(|half| half + by), radius, ..*self }
    }

    fn row(&self, y: f64) -> Option<[f64; 2]> {
        let off = y - self.centre[1];
        let above = if off > 0.0 { 2 } else { 0 };
        let half = |side: usize| {
            let radius = self.radius[above + side];
            let round = (off.abs() - self.half[1] + radius).max(0.0);
            self.half[0] - radius + (radius * radius - round * round).max(0.0).sqrt()
        };
        (off.abs() < self.half[1]).then(|| [self.centre[0] - half(0), self.centre[0] + half(1)])
    }

    fn breaks(&self) -> [f64; 7] {
        let [y, half] = [self.centre[1], self.half[1]];
        let [a, b, c, d] = self.radius;
        [y - half, y - half + a, y - half + b, y, y + half - c, y + half - d, y + half]
    }
}

/// Places between -1 and 1 and their shares of 2, after Fejér: denser at both ends, where circles begin steeply.
fn places() -> Vec<[f64; 2]> {
    const PARTS: u32 = 96;
    let one = |part: u32| {
        let turn = std::f64::consts::PI * (f64::from(part) + 0.5) / f64::from(PARTS);
        let waves = (1..=PARTS / 2).map(f64::from).map(|j| (2.0 * j * turn).cos() / (4.0 * j * j - 1.0));
        [-turn.cos(), 2.0 / f64::from(PARTS) * (1.0 - 2.0 * waves.sum::<f64>())]
    };
    (0..PARTS).map(one).collect()
}

/// The area inside of the first outline and outside of the others.
fn area(outlines: &[Outline], places: &[[f64; 2]]) -> f64 {
    let mut breaks: Vec<f64> = outlines.iter().flat_map(Outline::breaks).collect();
    breaks.sort_by(f64::total_cmp);
    let mut sum = 0.0;
    for ends in breaks.windows(2) {
        let (middle, half) = ((ends[0] + ends[1]) / 2.0, (ends[1] - ends[0]) / 2.0);
        if half < 1e-12 {
            continue;
        }
        for [place, share] in places {
            let y = middle + half * place;
            let Some([left, right]) = outlines[0].row(y) else { continue };
            let mut holes: Vec<[f64; 2]> = outlines[1..].iter().filter_map(|hole| hole.row(y)).collect();
            holes.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let (mut at, mut free) = (left, 0.0);
            for [from, to] in holes {
                free += (from.min(right) - at).max(0.0);
                at = at.max(to);
            }
            sum += (free + (right - at).max(0.0)) * share * half;
        }
    }
    sum
}

/// None when the bevels do not run around whole loops of one flat face.
pub fn volume(shapes: &Shapes, topology: &Topology, bevels: &[Bevel]) -> Option<f64> {
    let BevelSize::Equal(size) = bevels[0].size else { return None };
    if bevels.iter().any(|bevel| bevel.size != BevelSize::Equal(size)) {
        return None;
    }
    let edges: Vec<u32> = bevels.iter().flat_map(|bevel| bevel.edges.iter().copied()).collect();
    let of = |edge: u32| &topology.edges[edge as usize].faces;
    let flat =
        |face: &&u32| edges.iter().all(|edge| of(*edge).contains(face)) && plane(shapes, topology, **face).is_some();
    let face = *of(edges[0]).iter().find(flat)?;
    let frame = plane(shapes, topology, face)?;
    let face = &topology.faces[face as usize];
    let mut outlines = Vec::new();
    for border in &face.loops {
        let count = border.edges.iter().filter(|(edge, _)| edges.contains(edge)).count();
        if count != 0 && count != border.edges.len() {
            return None;
        }
        let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
        for (edge, _) in &border.edges {
            let curve = &topology.edges[*edge as usize].curve;
            let mut add = |p: Vec3| {
                let local = frame.local(p);
                for (k, value) in [local.x, local.y].into_iter().enumerate() {
                    low[k] = low[k].min(value);
                    high[k] = high[k].max(value);
                }
            };
            match &curve.curve {
                Curve::Circle { frame: own, radius } if border.edges.len() == 1 => {
                    add(own.origin - (frame.x + frame.y) * *radius);
                    add(own.origin + (frame.x + frame.y) * *radius);
                }
                other => {
                    add(other.point(curve.start));
                    add(other.point(curve.end));
                }
            }
        }
        let half = [0, 1].map(|k| (high[k] - low[k]) / 2.0);
        let centre = [0, 1].map(|k| (high[k] + low[k]) / 2.0);
        let mut round = [0.0; 4];
        for (edge, _) in &border.edges {
            if let Curve::Circle { frame: own, radius } = &topology.edges[*edge as usize].curve.curve {
                if border.edges.len() == 1 {
                    round = [*radius; 4];
                } else {
                    let local = frame.local(own.origin);
                    round[usize::from(local.x > centre[0]) + 2 * usize::from(local.y > centre[1])] = *radius;
                }
            }
        }
        let one = Outline { centre, half, radius: round, bevelled: count != 0 };
        if border.outer { outlines.insert(0, one) } else { outlines.push(one) }
    }
    let places = places();
    let whole = area(&outlines, &places);
    // A thin ring is the small difference of two large discs.
    if (whole - face.area).abs() > 1e-5 * area(&outlines[..1], &places) {
        return None;
    }
    const LAYERS: u32 = 200;
    let step = size / f64::from(LAYERS);
    let left = |layer: u32| {
        let by = step * (f64::from(layer) + 0.5);
        let mut all = outlines.clone();
        for (number, one) in all.iter_mut().enumerate().filter(|(_, one)| one.bevelled) {
            *one = one.moved(if number == 0 { -by } else { by });
        }
        area(&all, &places)
    };
    Some((0..LAYERS).map(|layer| (whole - left(layer)) * step).sum())
}

fn plane<'a>(shapes: &'a Shapes, topology: &Topology, face: u32) -> Option<&'a Frame> {
    match &shapes.surfaces[topology.faces[face as usize].surface as usize] {
        Surface::Plane { frame } => Some(frame),
        _ => None,
    }
}
