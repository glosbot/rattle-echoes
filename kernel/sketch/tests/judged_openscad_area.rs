// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Convex hull and Minkowski sum of flat areas against OpenCascade and OpenSCAD: the cases
//! `kernel/cases/judged/openscad_area_*.txt`. The areas are pushed up by 10 mm so that they can be measured.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use area2d::{Border, cut, hull, join, minkowski};
use body::{Body, Shapes};
use feature::{Extrude, extrude};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::TAU;

const HEIGHT: f64 = 10.0;

fn line(a: Vec2, b: Vec2) -> Result<Segment> {
    let (a, b) = (Vec3::new(a.x, a.y, 0.0), Vec3::new(b.x, b.y, 0.0));
    let direction = (b - a).unit().ok_or_else(|| Error::refused("a side of no length"))?;
    Ok(Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() })
}

/// The border of one row of a case: [0, x, y, r] a disc, [2, x, y, ...] a polygon, [1 or 3, x, y, a, b] an ellipse.
fn part(row: &[f64]) -> Result<Border> {
    let whole = |curve| vec![(0, Segment { curve, start: 0.0, end: TAU })];
    let frame = |x, y| Frame::new(Vec3::new(x, y, 0.0), Vec3::Z, Vec3::X).ok_or_else(|| Error::broken("no frame"));
    Ok(match row[0] as i32 {
        0 => whole(Curve::Circle { frame: frame(row[1], row[2])?, radius: row[3] }),
        2 => {
            let corners: Vec<Vec2> = row[1..].chunks(2).map(|c| Vec2::new(c[0], c[1])).collect();
            (0..corners.len())
                .map(|i| Ok((0, line(corners[i], corners[(i + 1) % corners.len()])?)))
                .collect::<Result<Border>>()?
        }
        _ => whole(Curve::Ellipse { frame: frame(row[1], row[2])?, major: row[3], minor: row[4] }),
    })
}

/// The union of the parts, as the borders of its areas.
fn union(rows: &[Vec<f64>]) -> Result<Vec<Border>> {
    let parts = rows.iter().map(|row| part(row)).collect::<Result<Vec<_>>>()?;
    Ok(join(&parts)?.into_iter().flat_map(|area| area.borders).collect())
}

/// Each area pushed up, all as one body.
fn raised(areas: &[Vec<Border>]) -> Result<judged::Ours> {
    let mut shapes = Shapes::default();
    let place = Frame::new(Vec3::ZERO, Vec3::Z, Vec3::X).ok_or_else(|| Error::broken("no frame"))?;
    let bodies = areas
        .iter()
        .map(|borders| {
            let raise = Extrude { place, borders, start: 0.0, end: HEIGHT, taper: [0.0; 2], solid: true };
            extrude(&mut shapes, &raise)
        })
        .collect::<Result<Vec<Body>>>()?;
    match &bodies[..] {
        [] => Ok(judged::Ours::default()),
        [body] => ours::body(&shapes, body),
        many => {
            let all: Vec<&Body> = many.iter().collect();
            ours::body(&shapes, &body::join(&shapes, &all)?)
        }
    }
}

#[test]
fn hulls() {
    judged::compare("openscad_area_hull", |case| {
        let curves: Vec<(u32, Segment)> = case
            .rows("parts")
            .iter()
            .filter(|row| !row.is_empty())
            .map(|row| part(row))
            .collect::<Result<Vec<_>>>()?
            .concat();
        let with_points = ["disc_and_point", "on_one_line"].contains(&case.name.as_str());
        let points = if with_points { case.rows("points") } else { Vec::new() };
        let points: Vec<Vec2> = points.iter().map(|p| Vec2::new(p[0], p[1])).collect();
        raised(&[vec![hull(&curves, &points)?]])
    });
}

#[test]
fn sums() {
    judged::compare("openscad_area_minkowski", |case| {
        let (rows_a, rows_b) = (case.rows("a"), case.rows("b"));
        // A ring and a notch are the first part without the second.
        let less = case.name.starts_with("ring") || case.name == "arc_notch";
        let a = if less {
            cut(&part(&rows_a[0]).map(|b| vec![b])?, &[part(&rows_a[1])?])?
                .into_iter()
                .flat_map(|x| x.borders)
                .collect()
        } else {
            union(&rows_a)?
        };
        let sum = minkowski(&a, &union(&rows_b)?)?;
        raised(&sum.into_iter().map(|area| area.borders).collect::<Vec<_>>())
    });
}
