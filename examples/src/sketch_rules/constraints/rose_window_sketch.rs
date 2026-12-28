// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The drawing of the round window, and the rules that put it right.

use echoes_kernel::{
    Vec2,
    sketch::solver::{Along, Constraint, Entity, Shape, Size, Sketch},
};
use std::f64::consts::{PI, TAU};

use super::rose_window::LEAD;

pub(super) struct Window {
    pub(super) sketch: Sketch,
    pub(super) outer: usize,
    pub(super) inner: usize,
    pub(super) corners: Vec<usize>,
    /// The spoke and its two sides.
    pub(super) spoke: [usize; 3],
    /// The ends of the sides of all spokes: left low, left high, right low, right high.
    pub(super) sides: Vec<[usize; 4]>,
    pub(super) panes: Vec<usize>,
    pub(super) leads: Vec<usize>,
}

/// The drawing by eye: circles off centre, a lopsided hub, a slanting spoke and panes of all sizes.
pub(super) fn rough(count: usize, radius: f64, pane: f64) -> Window {
    let mut sketch = Sketch::default();
    let origin = sketch.fixed_point(0.0, 0.0);
    let outer = sketch.circle(origin, radius * 0.95);
    let off = sketch.point(3.0, -2.0);
    let inner = sketch.circle(off, radius * 0.75);
    let way = |turns: f64| Vec2::new((PI / 2.0 + turns).cos(), (PI / 2.0 + turns).sin());
    let corners: Vec<usize> = (0..count)
        .map(|k| {
            let turns = TAU * k as f64 / count as f64 + if k == 0 { 0.1 } else { 0.0 };
            let far = radius * (0.2 + 0.03 * (k % 3) as f64);
            let p = way(turns) * far;
            sketch.point(p.x, p.y)
        })
        .collect();
    for k in 0..count {
        sketch.line(corners[k], corners[(k + 1) % count]);
    }
    let tip = sketch.point(10.0, radius * 0.8);
    let spoke = sketch.line(corners[0], tip);
    let mut side = |x: f64| {
        let (low, high) = (sketch.point(x, radius * 0.24), sketch.point(x * 2.0 + 8.0, radius * 0.72));
        sketch.line(low, high)
    };
    let spoke = [spoke, side(-7.0), side(3.0)];
    let mut sides = vec![[0; 4]; count];
    for (k, ends) in sides.iter_mut().enumerate().skip(1) {
        let turns = TAU * k as f64 / count as f64;
        for (i, (x, y)) in [(-4.0, 0.3), (-3.0, 0.75), (4.0, 0.22), (5.0, 0.7)].into_iter().enumerate() {
            let p = way(turns) * (radius * y) + way(turns + PI / 2.0) * (x * 1.4);
            ends[i] = sketch.point(p.x, p.y);
        }
        sketch.line(ends[0], ends[1]);
        sketch.line(ends[2], ends[3]);
    }
    let [mut panes, mut leads] = [Vec::new(), Vec::new()];
    for k in 0..count {
        let turns = TAU * (k as f64 + 0.5) / count as f64 + 0.07 * ((k % 3) as f64 - 1.0);
        let p = way(turns) * (radius * 0.57);
        let centre = sketch.point(p.x, p.y);
        panes.push(sketch.circle(centre, pane * (0.6 + 0.15 * (k % 3) as f64)));
        let shifted = sketch.point(p.x + 1.5, p.y - 1.0);
        leads.push(sketch.circle(shifted, pane * (1.15 + 0.1 * (k % 3) as f64) + 2.0));
    }
    Window { sketch, outer, inner, corners, spoke, sides, panes, leads }
}

pub(super) fn centre(sketch: &Sketch, curve: usize) -> usize {
    match sketch.curves[curve].shape {
        Shape::Circle { centre, .. } => centre,
        _ => 0,
    }
}

pub(super) fn rules(window: &mut Window, radius: f64, rim: f64, bar: f64, pane: f64) {
    let count = window.corners.len();
    let step = TAU / count as f64;
    let sketch = &mut window.sketch;
    let [spoke, left, right] = window.spoke;
    let ends = |sketch: &Sketch, curve: usize| sketch.curves[curve].shape.points();
    sketch.constrain(Constraint::Concentric(window.outer, window.inner));
    sketch.dimension(Size::Radius(window.outer), radius);
    sketch.dimension(Size::Gap(window.outer, window.inner), rim);
    sketch.constrain(Constraint::Polygon { centre: 0, corners: window.corners.clone() });
    sketch.constrain(Constraint::VerticalPoints(window.corners[0], 0));
    sketch.dimension(Size::Distance { from: 0, to: window.corners[0], along: Along::Aligned }, 0.24 * radius);
    let tip = ends(sketch, spoke)[1];
    sketch.constrain(Constraint::Vertical(spoke));
    sketch.constrain(Constraint::Coincident(tip, Entity::Curve(window.inner)));
    let offset = sketch.constrain(Constraint::Offset(vec![(spoke, left), (spoke, right)]));
    sketch.dimension(Size::OffsetOf(offset), bar / 2.0);
    for (side, first) in [(left, 0), (right, 2)] {
        let [low, high] = [ends(sketch, side)[0], ends(sketch, side)[1]];
        sketch.constrain(Constraint::HorizontalPoints(low, window.corners[0]));
        sketch.constrain(Constraint::HorizontalPoints(high, tip));
        window.sides[0][first] = low;
        window.sides[0][first + 1] = high;
    }
    for k in 1..count {
        let copies = (0..4).map(|i| (window.sides[0][i], window.sides[k][i])).collect();
        sketch.constrain(Constraint::Turned { centre: 0, angle: step * k as f64, copies });
    }
    let first = centre(sketch, window.panes[0]);
    sketch.dimension(Size::Distance { from: 0, to: first, along: Along::Aligned }, 0.6 * radius);
    sketch.dimension(Size::AngleAt { corner: 0, from: window.corners[0], to: first }, step / 2.0);
    sketch.dimension(Size::Radius(window.panes[0]), pane);
    let lead = sketch.constrain(Constraint::Offset(vec![(window.panes[0], window.leads[0])]));
    sketch.dimension(Size::OffsetOf(lead), LEAD);
    let sets = [&window.panes, &window.leads].map(|set| set.iter().map(|&c| Some(Entity::Curve(c))).collect());
    let ring = sketch.constrain(Constraint::Ring { centre: 0, sets: sets.into_iter().collect() });
    sketch.dimension(Size::StepOf(ring), step);
}
