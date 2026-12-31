// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The signs of a section: the cutting line on the parent view with its arrows and letters, the title over the section,
//! and removed or revolved sections, which show the cut face alone (ISO 128-40, 128-44).

use crate::hatch::{Hatching, hatch, neighbours, spacing_for};
use crate::ink::{Anchor, Ink, Pen};
use crate::view::View;
use body::{Body, Shapes, section_of_bodies};
use geom::{Frame, Segment};
use num::{Error, Result, Vec2, Vec3};

/// The height of the letters of a sign, in millimetres.
const HIGH: f64 = 5.0;

/// The sign of a cut on the parent view: the line in long dashes and dots, thick at its ends and bends, arrows in the
/// direction of looking and the letter at both of them. `path` is the way of the cutting plane in space, `looking` the
/// direction in which one looks at the cut (from the viewer). Refused when the parent looks along that direction.
pub fn cut_sign(parent: &View, path: &[Vec3], looking: Vec3, letter: &str) -> Result<Ink> {
    parent.check()?;
    if path.len() < 2 || letter.is_empty() {
        return Err(Error::argument("a cutting line needs two places and a letter"));
    }
    let flat = |p: Vec3| {
        let q = parent.point(p);
        Vec2::new(q.x, q.y)
    };
    let mut points: Vec<Vec2> = Vec::new();
    for &p in path {
        let q = flat(p);
        if points.last().is_none_or(|&last| (q - last).length() > 1e-6) {
            points.push(q);
        }
    }
    let ahead = flat(path[0] + looking) - flat(path[0]);
    let size = ahead.length();
    if points.len() < 2 || size < 1e-6 {
        return Err(Error::refused("the parent view looks along the cutting plane or along the arrows"));
    }
    let way = ahead * (1.0 / size);
    let mut ink = Ink::default();
    ink.path(&points, Pen::Cut);
    let unit = |v: Vec2| v * (1.0 / v.length());
    for (i, two) in points.windows(2).enumerate() {
        let along = unit(two[1] - two[0]);
        let thick = 4.0f64.min((two[1] - two[0]).length() / 3.0);
        if i == 0 {
            ink.line(two[0], two[0] + along * (2.0 * thick), Pen::Visible);
        } else {
            ink.line(two[0], two[0] + along * thick, Pen::Visible);
        }
        if i + 2 == points.len() {
            ink.line(two[1], two[1] - along * (2.0 * thick), Pen::Visible);
        } else {
            ink.line(two[1], two[1] - along * thick, Pen::Visible);
        }
    }
    let ends = [
        (points[0], unit(points[0] - points[1])),
        (points[points.len() - 1], unit(points[points.len() - 1] - points[points.len() - 2])),
    ];
    for (end, outward) in ends {
        // The arrow touches the end of the cutting line and points where one looks (ISO 128-44)
        let tail = end - way * 10.0;
        let side = Vec2::new(-way.y, way.x);
        ink.line(tail, end - way * 3.0, Pen::Thin);
        let head = end - way * 3.5;
        ink.fill(&[end, head + side * 0.9, head - side * 0.9]);
        let letter_at = tail + outward * (HIGH * 0.9) + way * (HIGH * 0.5);
        ink.write(letter_at - Vec2::new(0.0, HIGH / 2.0), HIGH, Anchor::Middle, letter);
    }
    Ok(ink)
}

/// Writes "A-A" over everything that is drawn.
pub fn title(ink: &mut Ink, letter: &str) -> Result<()> {
    let bounds = ink
        .strokes
        .iter()
        .map(|s| crate::flat::bounds(&s.curve))
        .reduce(|[a, b], [c, d]| [Vec2::new(a.x.min(c.x), a.y.min(c.y)), Vec2::new(b.x.max(d.x), b.y.max(d.y))]);
    let Some([low, high]) = bounds else { return Err(Error::refused("there is nothing to write a title over")) };
    ink.write(Vec2::new((low.x + high.x) / 2.0, high.y + 4.0), HIGH, Anchor::Middle, format!("{letter}-{letter}"));
    Ok(())
}

/// A removed section, or a revolved one: only the faces that the plane z = 0 of a frame cuts out of the bodies, in the x
/// and y of the frame, outlined and hatched, each body in its own way. A removed section has wide outlines (it stands
/// beside the view), a revolved one narrow (it is turned into the view). Empty where the plane misses.
pub fn removed_section(
    shapes: &Shapes,
    bodies: &[&Body],
    place: &Frame,
    revolved: bool,
    base: &Hatching,
) -> Result<Ink> {
    let cut = section_of_bodies(shapes, bodies, place)?;
    let parts: Vec<Vec<Vec<Segment>>> = cut
        .iter()
        .map(|areas| {
            areas.iter().flat_map(|a| a.borders.iter().map(|b| b.iter().map(|(_, s)| s.clone()).collect())).collect()
        })
        .collect();
    let chosen = neighbours(&parts, base);
    let pen = if revolved { Pen::Thin } else { Pen::Visible };
    let mut ink = Ink::default();
    for (areas, how) in cut.iter().zip(&chosen) {
        let mut how = *how;
        how.spacing.get_or_insert(spacing_for(areas.iter().map(|a| a.size).sum()));
        for area in areas {
            let loops: Vec<Vec<Segment>> =
                area.borders.iter().map(|b| b.iter().map(|(_, s)| s.clone()).collect()).collect();
            ink.add(hatch(&loops, &how, &[])?);
            loops.into_iter().flatten().for_each(|curve| ink.draw(curve, pen));
        }
    }
    Ok(ink)
}
