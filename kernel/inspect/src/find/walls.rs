// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Round walls about one axis, gathered from their faces: the start of holes and of bosses.

use super::look::{Form, Line, Look, SAME};
use num::Vec3;

/// The round faces of one hole or pin, and the line that they turn around.
pub(super) struct Wall {
    pub line: Line,
    /// In rising order.
    pub faces: Vec<u32>,
}

impl Look<'_, '_> {
    /// Every group of round faces about one axis, hollow ones or the others. They hang together over a common edge, over a
    /// flat step between them, or, being parts of one surface, over a wall that crosses both.
    pub(super) fn walls(&self, hollow: bool) -> Vec<Wall> {
        let mut members = Vec::new();
        let mut lines: Vec<Option<Line>> = vec![None; self.faces.len()];
        for (number, face) in (0..).zip(&self.faces) {
            if let Some(line) = face.form.line()
                && self.hollow(number, &line) == hollow
            {
                lines[number as usize] = Some(line);
                members.push(number);
            }
        }
        // A ball has no axis of its own: it takes that of a neighbour through whose centre it goes.
        for (number, face) in (0..).zip(&self.faces) {
            let Form::Sphere { centre, .. } = face.form else { continue };
            let own = face.next.iter().filter_map(|&(other, _)| lines[other as usize]);
            let through =
                own.filter(|line| line.across(centre).length() < SAME).find(|line| self.hollow(number, line) == hollow);
            if let Some(line) = through {
                lines[number as usize] = Some(line);
                members.push(number);
            }
        }
        members.sort_unstable();
        let steps = if hollow { self.steps() } else { Vec::new() };
        let joins = |a: u32, b: u32| {
            let (Some(one), Some(two)) = (lines[a as usize], lines[b as usize]) else { return false };
            if !one.same(&two) {
                return false;
            }
            let stepped = |x: u32, y: u32| steps.iter().any(|s| s.0.contains(&x) && s.1.contains(&y));
            self.adjacent(a, b) || stepped(a, b) || stepped(b, a) || self.crossed(a, b, &one)
        };
        let groups = self.groups(&members, joins);
        groups.into_iter().filter_map(|faces| Some(Wall { line: lines[faces[0] as usize]?, faces })).collect()
    }

    /// Of every flat face the faces beyond its outer border and those beyond its holes.
    pub(super) fn steps(&self) -> Vec<(Vec<u32>, Vec<u32>)> {
        let mut found = Vec::new();
        for (number, face) in (0..).zip(&self.faces) {
            if matches!(face.form, Form::Plane { .. }) {
                let [outer, inner] = self.rim(number);
                if !inner.is_empty() {
                    found.push((outer, inner));
                }
            }
        }
        found
    }

    /// The faces beyond the outer borders of a face, and those beyond its inner ones.
    pub(super) fn rim(&self, face: u32) -> [Vec<u32>; 2] {
        let mut sides = [Vec::new(), Vec::new()];
        for own in &self.s.topology.faces[face as usize].loops {
            let side = &mut sides[usize::from(!own.outer)];
            for &(edge, _) in &own.edges {
                side.extend(self.s.topology.edges[edge as usize].faces.iter().copied().filter(|&f| f != face));
            }
        }
        sides
    }

    /// Whether two parts of one surface are cut apart by a wall that crosses it, as where a larger bore goes through.
    fn crossed(&self, a: u32, b: u32, line: &Line) -> bool {
        let forms = [a, b].map(|f| self.faces[f as usize].form);
        if !forms[0].same(&forms[1]) {
            return false;
        }
        self.faces[a as usize].next.iter().any(|&(other, _)| {
            let form = self.faces[other as usize].form;
            let across = match form {
                Form::Sphere { .. } => true,
                _ => form.line().is_some_and(|own| !own.same(line)),
            };
            other != b && across && self.adjacent(b, other) && self.hollow_alone(other)
        })
    }

    /// Whether a round face is hollow about its own axis, or a ball seen from inside.
    fn hollow_alone(&self, face: u32) -> bool {
        match self.faces[face as usize].form.line() {
            Some(line) => self.hollow(face, &line),
            None => self.faces[face as usize].reversed,
        }
    }

    /// The mean place of the points of an edge along a line, and their least and greatest.
    pub(super) fn places(&self, edge: u32, line: &Line) -> [f64; 3] {
        let [low, high] = self.range_of_edge(edge, line.dir, line.origin);
        let points: Vec<Vec3> = self.edge_points(edge, 16);
        let mean = points.iter().map(|&p| line.along(p)).sum::<f64>() / points.len() as f64;
        [low, mean, high]
    }
}
