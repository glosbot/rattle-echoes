// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The bodies that the judged cases of housing parts begin with: `scene` in `cases/judges/ops/holes_rib.py`.
#![allow(dead_code)]

use crate::judged::Case;
use crate::parts::{arc, block, lines, round};
use body::{Body, Shapes, cut, join};
use geom::Segment;
use num::{Result, Vec3};
use sketch::Border;

/// The rows of a parameter; none for an empty list.
pub fn rows(case: &Case, name: &str) -> Vec<Vec<f64>> {
    case.rows(name).into_iter().filter(|row| !row.is_empty()).collect()
}

/// Blocks and posts joined, others taken away.
pub fn scene(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let mut make = |blocks: &str, posts: &str| -> Result<Vec<Body>> {
        let mut all = Vec::new();
        for b in rows(case, blocks) {
            all.push(block(shapes, [b[3], b[4], b[5]], [b[0], b[1], b[2]])?);
        }
        for c in rows(case, posts) {
            let low = Vec3::new(c[0], c[1], c[2]);
            all.push(round(shapes, c[3], low, low + Vec3::Z * c[4])?);
        }
        Ok(all)
    };
    let (whole, gone) = (make("blocks", "posts")?, make("gone", "bores")?);
    let whole = join(shapes, &whole.iter().collect::<Vec<_>>())?;
    if gone.is_empty() { Ok(whole) } else { cut(shapes, &whole, &gone.iter().collect::<Vec<_>>()) }
}

/// An arc from its centre, radius and two angles in degrees.
pub fn arc_of(row: &[f64]) -> Segment {
    arc(row[0], row[1], row[2], row[3].to_radians(), row[4].to_radians())
}

/// The open line of a rib: an arc, if there is one, and then the corners.
pub fn open_line(case: &Case) -> Border {
    let mut line: Vec<Segment> = rows(case, "arc").iter().map(|row| arc_of(row)).collect();
    let corners: Vec<[f64; 2]> = rows(case, "line").iter().map(|p| [p[0], p[1]]).collect();
    line.extend(lines(&corners).into_iter().map(|(_, piece)| piece));
    (0..).zip(line).collect()
}

/// Single lines, from x and y to x and y, and arcs.
pub fn net(case: &Case) -> Border {
    let mut net: Vec<Segment> = rows(case, "arcs").iter().map(|row| arc_of(row)).collect();
    for row in rows(case, "lines") {
        net.extend(lines(&[[row[0], row[1]], [row[2], row[3]]]).into_iter().map(|(_, piece)| piece));
    }
    (0..).zip(net).collect()
}
