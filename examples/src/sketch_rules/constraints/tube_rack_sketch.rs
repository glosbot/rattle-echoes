// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The plan of the rack as it was drawn, and the rules that put it right.

use echoes_kernel::{
    Vec2,
    sketch::solver::{Along, Constraint, Entity, Shape, Size, Sketch},
};
use std::f64::consts::TAU;

use super::tube_rack::{MARGIN, PIPETTES, RING};

pub(super) struct Rack {
    pub(super) sketch: Sketch,
    /// Front, right, back and left edge; the two label strips.
    pub(super) edges: [usize; 4],
    pub(super) strips: [usize; 2],
    /// Holes by row, pegs, and the small holes around the station.
    pub(super) holes: Vec<Vec<usize>>,
    pub(super) pegs: Vec<usize>,
    pub(super) ring: Vec<usize>,
    pub(super) station: usize,
}

/// The plan as drawn by eye: a crooked plate and holes scattered about their places.
pub(super) fn rough(columns: usize, rows: usize, pitch: f64, wide: f64, deep: f64) -> Rack {
    let mut sketch = Sketch::default();
    let wrong = |i: usize, j: usize| Vec2::new(((i * 5 + j * 3) % 7) as f64 - 3.0, ((i * 3 + j * 5) % 7) as f64 - 3.0);
    let corner = sketch.fixed_point(0.0, 0.0);
    let others = [(wide * 1.05, 6.0), (wide * 0.97, deep * 1.12), (-7.0, deep * 0.9)].map(|(x, y)| sketch.point(x, y));
    let corners = [corner, others[0], others[1], others[2]];
    let edges = [0, 1, 2, 3].map(|i| sketch.line(corners[i], corners[(i + 1) % 4]));
    let strips = [(5.0, 2.0, wide * 0.4, 8.0), (wide * 0.62, 1.0, wide - 6.0, 6.0)].map(|(x, y, u, v)| {
        let (from, to) = (sketch.point(x, y), sketch.point(u, v));
        sketch.line(from, to)
    });
    let mut hole = |x: f64, y: f64, r: f64, i: usize, j: usize| {
        let first = i == 0 && j == 0;
        let off = if first { Vec2::ZERO } else { wrong(i, j) * 1.6 };
        let centre = sketch.point(x + off.x, y + off.y);
        sketch.circle(centre, if first { r } else { r * 0.7 })
    };
    let spot = |i: usize, start: f64| start + pitch * i as f64;
    let holes = (0..rows).map(|j| (0..columns).map(|i| hole(spot(i, MARGIN), spot(j, MARGIN), 7.0, i, j)).collect());
    let holes: Vec<Vec<usize>> = holes.collect();
    let pegs = (0..columns).map(|i| hole(spot(i, MARGIN), deep - 9.0, 2.0, i, 0)).collect();
    let middle = Vec2::new(wide - 22.0, deep / 2.0);
    let ring = (0..PIPETTES).map(|k| {
        let turn = TAU * k as f64 / PIPETTES as f64;
        hole(middle.x + RING * turn.cos(), middle.y + RING * turn.sin(), 2.2, k, 0)
    });
    let ring = ring.collect();
    let station = sketch.point(middle.x + 4.0, middle.y - 5.0);
    Rack { sketch, edges, strips, holes, pegs, ring, station }
}

pub(super) fn centre(sketch: &Sketch, curve: usize) -> usize {
    match sketch.curves[curve].shape {
        Shape::Circle { centre, .. } => centre,
        _ => 0,
    }
}

/// The rules and sizes of the plan.
pub(super) fn rules(rack: &mut Rack, pitch: f64, tube: f64, wide: f64, deep: f64) {
    let sketch = &mut rack.sketch;
    let [front, right, back, left] = rack.edges;
    sketch.constrain(Constraint::Horizontal(front));
    sketch.constrain(Constraint::Parallel(back, front));
    sketch.constrain(Constraint::Perpendicular(left, front));
    sketch.constrain(Constraint::Parallel(right, left));
    sketch.dimension(Size::Length(front), wide);
    sketch.dimension(Size::Length(left), deep);
    let [one, two] = rack.strips;
    sketch.constrain(Constraint::Horizontal(one));
    sketch.constrain(Constraint::Collinear(one, two));
    let first_end = sketch.curves[one].shape.points()[0];
    sketch.dimension(Size::Offset { line: front, to: Entity::Point(first_end) }, 3.0);
    let (rows, grid) = (rack.holes.len(), &rack.holes);
    let entity = |c: &usize| Some(Entity::Curve(*c));
    let along_rows = grid.iter().map(|row| row.iter().map(entity).collect()).collect();
    let row = sketch.constrain(Constraint::Row { along: Some(front), sets: along_rows });
    sketch.dimension(Size::StepOf(row), pitch);
    let columns = (0..grid[0].len()).map(|i| (0..rows).map(|j| entity(&grid[j][i])).collect()).collect();
    let column = sketch.constrain(Constraint::Row { along: Some(left), sets: columns });
    sketch.dimension(Size::StepOf(column), pitch);
    let pegs = vec![rack.pegs.iter().map(entity).collect()];
    let peg_row = sketch.constrain(Constraint::Row { along: Some(front), sets: pegs });
    sketch.dimension(Size::StepOf(peg_row), pitch);
    let first = centre(sketch, rack.holes[0][0]);
    let peg = centre(sketch, rack.pegs[0]);
    sketch.dimension(Size::Distance { from: 0, to: first, along: Along::Horizontal }, MARGIN);
    sketch.dimension(Size::Distance { from: 0, to: first, along: Along::Vertical }, MARGIN);
    sketch.constrain(Constraint::VerticalPoints(peg, first));
    sketch.dimension(Size::Distance { from: 0, to: peg, along: Along::Vertical }, deep - 9.0);
    sketch.dimension(Size::Radius(rack.holes[0][0]), tube);
    sketch.dimension(Size::Radius(rack.pegs[0]), 2.0);
    // The station: level with the middle of the left edge, a ring of small holes around it.
    let middle = sketch.point(-3.0, deep / 2.0);
    sketch.constrain(Constraint::MidPoint(middle, left));
    sketch.constrain(Constraint::HorizontalPoints(rack.station, middle));
    sketch.dimension(Size::Distance { from: 0, to: rack.station, along: Along::Horizontal }, wide - 22.0);
    let ring = vec![rack.ring.iter().map(entity).collect()];
    let turned = sketch.constrain(Constraint::Ring { centre: rack.station, sets: ring });
    sketch.dimension(Size::StepOf(turned), TAU / PIPETTES as f64);
    let east = centre(sketch, rack.ring[0]);
    sketch.constrain(Constraint::HorizontalPoints(east, rack.station));
    sketch.dimension(Size::Distance { from: rack.station, to: east, along: Along::Horizontal }, RING);
    sketch.dimension(Size::Radius(rack.ring[0]), 2.2);
}
