// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The solid inside of a thread, long enough to be cut to size.

use super::profile::Profile;
use crate::coil::helix::wound;
use crate::outline::SAME;
use crate::skin::{Ride, close, finished, round, store, wall_of, weave};
use body::{Body, Mesh, Shapes};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;

/// More turns than any thread has that somebody makes. It keeps a slip of the pen from filling the memory.
const MOST_TURNS: f64 = 5000.0;

/// A solid whose side is a profile wound around the z axis of a frame. It fills at least all heights between `ends`; how
/// it ends beyond them is of no use to anybody. The first ridge goes through the x axis at the height 0.
///
/// It is one strip that winds up around the axis. Each turn stands on the one before, so the lower border of the strip
/// is its upper border one turn later. Below, above and at both ends of the strip it is closed by surfaces that lead to
/// the axis.
///
/// The second result says into how many equal parts its facets divide a turn, from the x axis on.
pub(crate) fn screw(
    shapes: &mut Shapes,
    axis: &Frame,
    profile: &Profile,
    left: bool,
    ends: [f64; 2],
) -> Result<(Body, usize)> {
    let climb = profile.lead / TAU;
    let foot = profile.pieces[0].start_point();
    // The strip covers a height at all angles only one turn after its lower border has passed it
    let first = ((ends[0] - foot.y) / profile.lead).floor() - 2.0;
    let turns = ((ends[1] - ends[0]) / profile.lead).ceil() + 4.0;
    if !(turns < MOST_TURNS) {
        return Err(Error::refused(format!("a thread with {turns} turns: more than {MOST_TURNS} are not made")));
    }
    let narrowest =
        profile.radii[1] + profile.grows * profile.lead * if profile.grows > 0.0 { first } else { first + turns + 1.0 };
    if narrowest <= SAME {
        return Err(Error::refused("the cone of the thread ends before the thread does"));
    }
    let from = first * TAU;
    let away = |angle: f64| {
        let (sin, cos) = if left { (-angle).sin_cos() } else { angle.sin_cos() };
        Vec3::new(cos, sin, 0.0)
    };
    let place = |angle: f64| {
        let out = away(angle);
        [out * (profile.grows * climb * angle) + Vec3::Z * (climb * angle), out, Vec3::Z]
    };
    let reach = profile.radii[0] + profile.lead + profile.grows.abs() * profile.lead * (first.abs() + turns);
    let ride = wound(axis, from, from + turns * TAU, reach, &place)?;

    // Every turn has its rows at the same angles
    let mut columns: Vec<(Vec3, u32)> = Vec::new();
    let mut rows = 24;
    let mut numbers = Vec::new();
    for (i, piece) in profile.pieces.iter().enumerate() {
        let next = profile.smooth[(i + 1) % profile.pieces.len()];
        let (surface, [across, along]) = wall_of(shapes, &longer(piece, [profile.smooth[i], next]), &ride)?;
        rows = rows.max((along as f64 / turns).ceil() as usize);
        let point = |k: usize| piece.curve.point(piece.start + (piece.end - piece.start) * k as f64 / across as f64);
        columns.extend((0..across).map(|k| (point(k), surface)));
        numbers.push(surface);
    }
    for (i, piece) in profile.pieces.iter().enumerate() {
        let before = numbers[(i + numbers.len() - 1) % numbers.len()];
        // Between the last piece and the first one lies a whole turn: the border is that of the lower one
        if profile.smooth[i]
            && let Some(curve) = ride.way(piece.start_point())
        {
            store(shapes, [before, numbers[i]], curve);
        }
    }

    let turns = turns as usize;
    let angle = |row: usize| from + TAU * (row / rows) as f64 + TAU * (row % rows) as f64 / rows as f64;
    let mut mesh = Mesh::default();
    let mut chains: Vec<Vec<u32>> = Vec::new();
    for (k, (p, _)) in columns.iter().enumerate() {
        let last = if k == 0 { (turns + 1) * rows } else { turns * rows };
        chains.push(put(
            &mut mesh,
            axis,
            (0..=last).map(|row| {
                let [origin, x, y] = place(angle(row));
                origin + x * p.x + y * p.y
            }),
        ));
    }
    for k in 0..columns.len() {
        let next = if k + 1 < columns.len() { &chains[k + 1][..] } else { &chains[0][rows..] };
        weave(&mut mesh, [&chains[k][..=turns * rows], &next[..=turns * rows]], |_| columns[k].1);
    }
    // The way to the axis, below the first turn and above the last one
    let floor = {
        let level = |angle: f64| [Vec3::Z * (climb * angle), away(angle), Vec3::Z];
        let ride: Ride = wound(axis, from, from + (turns + 1) as f64 * TAU, reach, &level)?;
        let curve = Curve::Line { origin: Vec3::Y * foot.y, direction: Vec3::X };
        wall_of(shapes, &Segment { curve, start: 0.0, end: reach }, &ride)?.0
    };
    for (end, start) in [(0, 0), (1, turns * rows)] {
        let middle = put(&mut mesh, axis, (start..=start + rows).map(|row| Vec3::Z * (climb * angle(row) + foot.y)));
        let border = chains[0][start..=start + rows].to_vec();
        // Both ends of the border and all points of the axis lie in the plane of the wall, which may join any two of them:
        // so no diagonal here leads from an end of the border to the axis
        for k in 0..rows {
            let (a, b, c, d) = (middle[k], border[k], border[k + 1], middle[k + 1]);
            let pair = if 2 * k < rows { [[a, b, c], [a, c, d]] } else { [[a, b, d], [b, c, d]] };
            for mut triangle in pair {
                if end == 1 {
                    triangle.swap(1, 2);
                }
                mesh.triangles.push(triangle);
                mesh.surfaces.push(floor);
            }
        }
        let rim: Vec<u32> =
            chains.iter().map(|chain| chain[start]).chain([border[rows]]).chain(middle.iter().rev().copied()).collect();
        let normal = axis.vector(away(from).cross(Vec3::Z));
        let wall = Frame::new(axis.origin, normal, axis.vector(away(from)))
            .ok_or_else(|| Error::broken("a wall without a plane"))?;
        let surface = shapes.number(Surface::Plane { frame: wall });
        close(&mut mesh, &wall, [rim].iter(), end == 0, surface)?;
    }
    Ok((finished(mesh, true)?, rows))
}

/// A piece of the profile that runs on a little at its smooth ends. Facets along a smooth border lie a little beside it. If
/// the surface ended there, no place on it would be found for them, and what cuts the thread would get a wrong edge.
fn longer(piece: &Segment, smooth: [bool; 2]) -> Segment {
    let more = (piece.end - piece.start) / 32.0;
    let [start, end] = smooth.map(|smooth| if smooth { more } else { 0.0 });
    Segment { curve: piece.curve.clone(), start: piece.start - start, end: piece.end + end }
}

/// A ring around the z axis of a frame between two heights, with its facets at the same angles as those of a screw. `radii`
/// are those of the inner and of the outer wall, each at both heights.
pub(crate) fn ring(
    shapes: &mut Shapes,
    axis: &Frame,
    heights: [f64; 2],
    radii: [[f64; 2]; 2],
    rows: usize,
) -> Result<Body> {
    let mut mesh = Mesh::default();
    // Its outline, below and above
    let corners =
        [(radii[0][0], heights[0]), (radii[1][0], heights[0]), (radii[1][1], heights[1]), (radii[0][1], heights[1])];
    let circle = |mesh: &mut Mesh, (radius, height): (f64, f64)| {
        let mut own = put(
            mesh,
            axis,
            (0..rows).map(|row| {
                let (sin, cos) = (TAU * row as f64 / rows as f64).sin_cos();
                Vec3::new(radius * cos, radius * sin, height)
            }),
        );
        own.push(own[0]);
        own
    };
    let chains = corners.map(|corner| circle(&mut mesh, corner));
    for k in 0..4 {
        let [one, two] = [corners[k], corners[(k + 1) % 4]];
        let middle = |height: f64| axis.point(Vec3::Z * height);
        let surface = if one.1 == two.1 {
            Some(Surface::Plane { frame: Frame { origin: middle(one.1), ..*axis } })
        } else {
            round(axis, [middle(one.1), middle(two.1)], [one.0, two.0])
        };
        let number = shapes.number(surface.ok_or_else(|| Error::broken("a ring without a wall"))?);
        weave(&mut mesh, [&chains[k], &chains[(k + 1) % 4]], |_| number);
    }
    finished(mesh, true)
}

/// Points given in the coordinates of a frame. Returns their numbers.
fn put(mesh: &mut Mesh, axis: &Frame, points: impl Iterator<Item = Vec3>) -> Vec<u32> {
    let first = mesh.points.len() as u32;
    mesh.points.extend(points.map(|p| axis.point(p)));
    (first..mesh.points.len() as u32).collect()
}
