// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Splice plates: boards on the rear face of the back panel, across the seam. They hold its halves together, lie outside
//! of the light and cannot be seen from the front.

use crate::artwork::Size;
use crate::body::{Names, combine, is_piece_of, only_body, prism};
use crate::layer::{draw, inward, only_profile, plane_at, polygon, sketch_on, whole_profiles};
use crate::outline::outline;
use crate::plane::{Point, point_inside};
use crate::seam::Seam;
use crate::stack::BACK_PANEL;
use cad::shared::Extrude;
use cad::*;

/// The plates, in millimetres.
#[derive(Clone, Copy, Debug)]
pub struct Plates {
    /// How many there are.
    pub count: i64,
    /// Their side along the seam.
    pub width: f64,
    /// How far they stand out at the rear.
    pub thickness: f64,
    /// Their side across the seam.
    pub span: f64,
    /// They end so far within the border of the sign.
    pub inset: f64,
}

impl Plates {
    /// Builds the plates. Each is cut to the shape of the sign, so that none looks out behind it.
    pub fn build(&self, component: &Component, size: Size, seam: &Seam, seam_mode: &str) -> Result<Vec<BRepBody>> {
        if self.count < 1 {
            return Err(Stop::value(format!("back_brace_count must be >= 1, got {}", self.count)));
        }
        let border = outline(size);
        let inside = point_inside(&border, 2.0 * self.inset.max(1.0))?;
        let back = BACK_PANEL.back - self.thickness;
        let plane = plane_at(component, "00_back_braces", back)?;
        let room = self.room(component, &plane, &border, inside)?;

        let mut plates = Vec::new();
        for (number, corners) in (1..).zip(self.places(seam, seam_mode == "horizontal")) {
            let (sketch, name) = (format!("00_brace_{number:02}"), format!("back_brace_{number:02}"));
            let (feature, what) = (format!("{sketch}_extrude"), format!("back brace {number}"));
            let names = Names { feature: &feature, body: &name, what: &what };
            let sketch = sketch_on(component, &plane, &sketch)?;
            let plate = prism(component, &sketch, &corners, back, self.thickness, names)?;
            let common = FeatureOperations::IntersectFeatureOperation;
            combine(component, &plate, std::slice::from_ref(&room), common, true)?;
            let plate = largest_piece(component, &name)?;
            plates.push(
                plate.ok_or_else(|| Stop::runtime(format!("back brace {number} vanished after silhouette clip")))?,
            );
        }
        component.features()?.remove_features()?.add(&room)?;
        Ok(plates)
    }

    /// The room behind the sign that the plates may fill.
    fn room(
        &self,
        component: &Component,
        plane: &ConstructionPlane,
        border: &[Point],
        inside: Point,
    ) -> Result<BRepBody> {
        let back = BACK_PANEL.back - self.thickness;
        let sketch = sketch_on(component, plane, "00_brace_clip")?;
        let loops = draw(&sketch, || polygon(&sketch, border, back))?;
        let area = if self.inset > 0.0 {
            inward(&sketch, &loops, inside, back, self.inset)?;
            let mut areas = whole_profiles(&sketch)?;
            let found = areas.len();
            let only = areas.pop().filter(|_| found == 1);
            only.ok_or_else(|| Stop::runtime(format!("Expected 1 inset profile in 00_brace_clip, found {found}")))?
        } else {
            only_profile(&sketch, "00_brace_clip")?
        };
        let feature = component.extrude_mm(&area, self.thickness, Extrude::body("00_brace_clip_extrude"))?;
        only_body(&feature, "00_brace_clip_body")
    }

    /// The corners of each plate. They stand in equal steps along the part of the seam that lies within the sign, and away
    /// from its ends, where the sign is pointed and little would be left of a plate.
    fn places(&self, seam: &Seam, lies: bool) -> Vec<[Point; 4]> {
        // Along a seam that lies, one steps in x, along all others in y.
        let step = |point: Point| if lies { point.0 } else { point.1 };
        let (one, other) = (step(seam.crossings.0), step(seam.crossings.1));
        let margin = (2.0 * self.inset).max(120.0);
        let (from, to) = (one.min(other) + margin, one.max(other) - margin);
        let length = (to - from).max(0.0);
        let half = if lies { (self.width / 2.0, self.span / 2.0) } else { (self.span / 2.0, self.width / 2.0) };

        let mut places = Vec::new();
        for number in 0..self.count {
            let at = from + length * ((number as f64 + 0.5) / self.count as f64);
            if let Some(across) = across(&seam.line, at, lies) {
                let (x, y) = if lies { (at, across) } else { (across, at) };
                places.push([
                    (x - half.0, y - half.1),
                    (x + half.0, y - half.1),
                    (x + half.0, y + half.1),
                    (x - half.0, y + half.1),
                ]);
            }
        }
        places
    }
}

/// Where the seam is at some x (`lies`), or at some y: its other coordinate there. None beside the seam.
fn across(seam: &[Point], at: f64, lies: bool) -> Option<f64> {
    let turned: Vec<Point> = seam.iter().map(|&(x, y)| if lies { (x, y) } else { (y, x) }).collect();
    let (low, high) = turned
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), point| (low.min(point.0), high.max(point.0)));
    if at < low - 1e-6 || at > high + 1e-6 {
        return None;
    }
    for pair in turned.windows(2) {
        let ((a, across_a), (b, across_b)) = (pair[0], pair[1]);
        if a.min(b) - 1e-6 <= at && at <= a.max(b) + 1e-6 && (b - a).abs() > 1e-9 {
            return Some(across_a + (at - a) / (b - a) * (across_b - across_a));
        }
    }
    // The seam does not go on in this direction. The nearer end then.
    let (first, last) = (turned.first()?, turned.last()?);
    Some(if (at - first.0).abs() < (at - last.0).abs() { first.1 } else { last.1 })
}

/// A plate can fall into pieces where the border of the sign has a notch. The largest stays and gets the name of all.
fn largest_piece(component: &Component, name: &str) -> Result<Option<BRepBody>> {
    let mut pieces = pieces_of(component, name, None)?;
    if pieces.len() <= 1 {
        return Ok(pieces.pop());
    }
    let mut volumes = Vec::new();
    for piece in &pieces {
        volumes.push(piece.volume()?);
    }
    // The first of two that are equally large, as Python's stable sorting has it.
    let largest = (0..pieces.len()).rev().max_by(|a, b| volumes[*a].total_cmp(&volumes[*b]));
    let keep = format!("{name}__keep__");
    if let Some(largest) = largest {
        pieces[largest].set_name(&keep)?;
    }
    let remove = component.features()?.remove_features()?;
    while let Some(other) = pieces_of(component, name, Some(&keep))?.first() {
        remove.add(other)?;
    }
    let mut kept = Vec::new();
    for body in component.b_rep_bodies()?.items()? {
        if body.name()? == keep {
            kept.push(body);
        }
    }
    let Some(kept) = kept.into_iter().next() else { return Ok(None) };
    kept.set_name(name)?;
    Ok(Some(kept))
}

/// All bodies with a name, also those that Fusion counted on, but not the one that is called `except`.
fn pieces_of(component: &Component, name: &str, except: Option<&str>) -> Result<Vec<BRepBody>> {
    let mut pieces = Vec::new();
    for body in component.b_rep_bodies()?.items()? {
        if !is_piece_of(&body, name)? {
            continue;
        }
        if let Some(except) = except
            && body.name()? == except
        {
            continue;
        }
        pieces.push(body);
    }
    Ok(pieces)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLATES: Plates = Plates { count: 2, width: 160.0, thickness: 19.05, span: 400.0, inset: 40.0 };

    #[test]
    fn the_seam_at_a_height() {
        let seam = [(100.0, 300.0), (200.0, 200.0), (150.0, 0.0)];
        assert_eq!(across(&seam, 250.0, false), Some(150.0));
        assert_eq!(across(&seam, 100.0, false), Some(175.0));
        assert_eq!(across(&seam, 301.0, false), None);
        assert_eq!(across(&seam, 125.0, true), Some(275.0));
    }

    #[test]
    fn plates_lie_across_the_seam() {
        let seam = |line: [Point; 2]| {
            let sheet = || crate::seam::Half {
                outline: Vec::new(),
                size: Size { width: 0.0, height: 0.0 },
                area: 0.0,
                spare: 0.0,
                fits: true,
            };
            Seam { line: line.to_vec(), crossings: line.into(), nodes: Vec::new(), halves: [sheet(), sheet()] }
        };
        // 120 mm stay free at both ends of the seam, the rest is 800 long: plates at its quarters.
        let upright = PLATES.places(&seam([(500.0, 1040.0), (500.0, 0.0)]), false);
        assert_eq!(upright[0], [(300.0, 240.0), (700.0, 240.0), (700.0, 400.0), (300.0, 400.0)]);
        assert_eq!(upright[1][0], (300.0, 640.0));
        let lying = PLATES.places(&seam([(0.0, 500.0), (1040.0, 500.0)]), true);
        assert_eq!(lying[0], [(240.0, 300.0), (400.0, 300.0), (400.0, 700.0), (240.0, 700.0)]);
    }
}
