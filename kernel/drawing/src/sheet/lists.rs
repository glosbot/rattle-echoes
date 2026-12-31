// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The hole table, the revision table and the bend table.

use super::number;
use super::table::{Align, Column, Table};
use num::{Error, Result, Vec2};
use std::collections::BTreeMap;

/// A hole for a hole table.
#[derive(Clone, Debug, PartialEq)]
pub struct Hole {
    /// Where it is, from the origin of the table, in millimetres.
    pub at: Vec2,
    /// What it is, such as "⌀6.6 through".
    pub size: String,
}

/// A hole table with the label of each hole, to be written beside it on the view.
#[derive(Clone, Debug)]
pub struct HoleTable {
    /// Hole, X, Y, size; sorted by label.
    pub table: Table,
    /// The label of each hole, in the order in which the holes were given.
    pub labels: Vec<String>,
}

/// A hole table. Holes of one size get one letter, in the order in which the sizes appear first; holes of one letter are
/// numbered from left to right, then from the bottom up: A1, A2, B1.
pub fn hole_table(holes: &[Hole]) -> Result<HoleTable> {
    if holes.is_empty() {
        return Err(Error::argument("a hole table without holes"));
    }
    if holes.iter().any(|h| !(h.at.x.is_finite() && h.at.y.is_finite())) {
        return Err(Error::argument("a hole has a place"));
    }
    let mut sizes: Vec<&str> = Vec::new();
    for hole in holes {
        if !sizes.contains(&hole.size.as_str()) {
            sizes.push(&hole.size);
        }
    }
    let mut labels = vec![String::new(); holes.len()];
    let mut rows = Vec::new();
    for (letter, size) in sizes.iter().enumerate() {
        let mut same: Vec<usize> = (0..holes.len()).filter(|&i| holes[i].size == *size).collect();
        same.sort_by(|&a, &b| {
            let (a, b) = (holes[a].at, holes[b].at);
            a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y))
        });
        for (i, &hole) in same.iter().enumerate() {
            labels[hole] = format!("{}{}", super::frame::row_letter(letter), i + 1);
            let at = holes[hole].at;
            rows.push(vec![labels[hole].clone(), number(at.x), number(at.y), (*size).to_string()]);
        }
    }
    let mut table = Table::new(vec![
        Column::new("Hole", 16.0, Align::Middle),
        Column::new("X", 22.0, Align::Right),
        Column::new("Y", 22.0, Align::Right),
        Column::new("Size", 60.0, Align::Left),
    ]);
    table.rows = rows;
    Ok(HoleTable { table, labels })
}

/// A change of a drawing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Revision {
    /// Its index, such as "B".
    pub index: String,
    /// What changed.
    pub description: String,
    /// When, as text.
    pub date: String,
    /// Who approved it.
    pub approved: String,
}

/// A revision table, the newest change last. An argument when two have one index.
pub fn revision_table(revisions: &[Revision]) -> Result<Table> {
    let mut seen = BTreeMap::new();
    for revision in revisions {
        if revision.index.is_empty() || seen.insert(&revision.index, ()).is_some() {
            return Err(Error::argument("each revision has an index of its own"));
        }
    }
    let mut table = Table::new(vec![
        Column::new("Rev.", 14.0, Align::Middle),
        Column::new("Description", 94.0, Align::Left),
        Column::new("Date", 30.0, Align::Left),
        Column::new("Approved", 42.0, Align::Left),
    ]);
    table.rows = revisions
        .iter()
        .map(|r| vec![r.index.clone(), r.description.clone(), r.date.clone(), r.approved.clone()])
        .collect();
    Ok(table)
}

/// A bend of a sheet metal part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    /// Folded up towards the viewer of the flat pattern, or down.
    pub up: bool,
    /// The angle of the bend, in radians, above 0 and at most half a turn.
    pub angle: f64,
    /// The inner radius, in millimetres, 0 or more.
    pub radius: f64,
}

/// A bend table, the bends numbered from 1 in the order given. Angles are written in degrees.
pub fn bend_table(bends: &[Bend]) -> Result<Table> {
    let fine = |b: &Bend| b.angle > 0.0 && b.angle <= std::f64::consts::PI && b.radius >= 0.0 && b.radius.is_finite();
    if bends.is_empty() || !bends.iter().all(fine) {
        return Err(Error::argument("a bend has an angle up to 180 degrees and a radius of 0 or more"));
    }
    let mut table = Table::new(vec![
        Column::new("Bend", 14.0, Align::Middle),
        Column::new("Direction", 24.0, Align::Middle),
        Column::new("Angle", 22.0, Align::Right),
        Column::new("Radius", 22.0, Align::Right),
    ]);
    table.rows = bends
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let way = if b.up { "UP" } else { "DOWN" };
            let angle = format!("{}°", number(b.angle.to_degrees()));
            vec![(i + 1).to_string(), way.to_string(), angle, format!("R{}", number(b.radius))]
        })
        .collect();
    Ok(table)
}
