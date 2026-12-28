// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The border of an area: the corners of all its loops, one after the other.

use crate::boxes::{Box2, Tree};
use crate::groups::Groups;
use crate::lines::{area_of, cross_inside, crossing_depth, height};
use num::{Error, Result, Vec2};

pub struct Border {
    pub at: Vec<Vec2>,
    /// The number of the point that a corner stands for.
    pub name: Vec<u32>,
    pub loop_of: Vec<u32>,
    /// The first corner of each loop, and the end of the last one.
    pub starts: Vec<u32>,
    pub places: Tree,
    /// Boxes of the edges; edge i starts at corner i.
    pub edges: Tree,
}

/// A border that was moved a little, so that what almost touches has the same corners.
pub struct Settled {
    pub border: Border,
    /// Each edge from a to b that got a corner p leaves the triangle a b p between its old way and the new one.
    pub splits: Vec<[u32; 3]>,
    /// How far corners and edges moved at most.
    pub moved: f64,
}

impl Border {
    pub fn new(points: &[Vec2], loops: &[Vec<u32>]) -> Result<Border> {
        let (mut at, mut name, mut starts) = (Vec::new(), Vec::new(), vec![0]);
        for border in loops.iter().filter(|border| border.len() >= 3) {
            for &i in border {
                let p = *points.get(i as usize).ok_or_else(|| {
                    Error::broken(format!("the border of a flat area names point {i}, which does not exist"))
                })?;
                if !(p.x.is_finite() && p.y.is_finite()) {
                    return Err(Error::refused("a point of a flat area is infinite or not a number"));
                }
                at.push(p);
                name.push(i);
            }
            starts.push(at.len() as u32);
        }
        Ok(Border::of_corners(at, name, starts))
    }

    fn of_corners(at: Vec<Vec2>, name: Vec<u32>, starts: Vec<u32>) -> Border {
        let mut loop_of = Vec::with_capacity(at.len());
        for (number, range) in starts.windows(2).enumerate() {
            loop_of.resize(range[1] as usize, number as u32);
        }
        let places = Tree::new(at.iter().map(|&p| Box2 { low: p, high: p }).collect());
        let mut border = Border { at, name, loop_of, starts, places, edges: Tree::new(Vec::new()) };
        border.edges = Tree::new((0..border.at.len()).map(|i| Box2::around(&border.edge(i))).collect());
        border
    }

    /// The same loops, each walked the other way.
    pub fn turned(&self) -> Border {
        let (mut at, mut name) = (Vec::with_capacity(self.at.len()), Vec::with_capacity(self.name.len()));
        for range in self.starts.windows(2) {
            let corners = range[0] as usize..range[1] as usize;
            at.extend(self.at[corners.clone()].iter().rev());
            name.extend(self.name[corners].iter().rev());
        }
        Border::of_corners(at, name, self.starts.clone())
    }

    /// Do the loops run the wrong way round, so that the area lies on their right? Not when a fault of up to `reach`
    /// could have turned them.
    pub fn is_turned(&self, reach: f64) -> bool {
        let rings = self.starts.windows(2).map(|range| &self.at[range[0] as usize..range[1] as usize]);
        let area: f64 = rings.map(area_of).sum();
        let long: f64 = (0..self.at.len()).map(|corner| self.edge(corner)).map(|[a, b]| (b - a).length()).sum();
        area < -reach * long
    }

    /// The end of the edge that starts at a corner.
    pub fn end_of(&self, corner: usize) -> usize {
        let border = self.loop_of[corner] as usize;
        if corner + 1 == self.starts[border + 1] as usize { self.starts[border] as usize } else { corner + 1 }
    }

    pub fn edge(&self, corner: usize) -> [Vec2; 2] {
        [self.at[corner], self.at[self.end_of(corner)]]
    }

    /// Pairs of edges that cross, both ways round, sorted; and how deep the deepest crossing is.
    pub fn crossings(&self) -> (Vec<(u32, u32)>, f64) {
        let (mut found, mut depth) = (Vec::new(), 0f64);
        for i in 0..self.at.len() {
            let [a, b] = self.edge(i);
            self.edges.visit(&Box2::around(&[a, b]), &mut |j| {
                let [c, d] = self.edge(j);
                if i < j && cross_inside(a, b, c, d) {
                    depth = depth.max(crossing_depth(a, b, c, d));
                    found.push((i as u32, j as u32));
                    found.push((j as u32, i as u32));
                }
                true
            });
        }
        found.sort_unstable();
        (found, depth)
    }

    /// Corners closer than `reach` move into one place, and an edge that passes a corner closer than that goes
    /// through it.
    pub fn settled(&self, reach: f64) -> Settled {
        let mut groups = Groups::new(self.at.len());
        for (i, &p) in self.at.iter().enumerate() {
            self.places.visit(&Box2::around(&[p]).wider(reach), &mut |j| {
                if j < i && (self.at[j] - p).length() <= reach {
                    groups.join(i as u32, j as u32);
                }
                true
            });
        }
        let first: Vec<u32> = (0..self.at.len() as u32).map(|corner| groups.of(corner)).collect();
        let place = |corner: usize| self.at[first[corner] as usize];

        let mut moved = (0..self.at.len()).map(|i| (place(i) - self.at[i]).length()).fold(0.0, f64::max);
        let (mut at, mut name, mut starts, mut splits) = (Vec::new(), Vec::new(), vec![0], Vec::new());
        for i in 0..self.at.len() {
            let (mut a, b) = (place(i), place(self.end_of(i)));
            let mut a_name = self.name[i];
            at.push(a);
            name.push(a_name);
            loop {
                // The corner nearest to a. It lies closer to both ends than they are apart, so this comes to an end.
                let length = (b - a).length();
                let mut nearest: Option<(f64, usize)> = None;
                self.places.visit(&Box2::around(&[a, b]).wider(reach), &mut |j| {
                    let p = self.at[j];
                    if first[j] as usize == j && p != a && p != b && height(a, b, p) <= reach {
                        let far = (p - a).length();
                        let between = far < length && (p - b).length() < length;
                        if between && nearest.is_none_or(|best| (far, j) < best) {
                            nearest = Some((far, j));
                        }
                    }
                    true
                });
                let Some((_, j)) = nearest else { break };
                moved = moved.max(height(a, b, self.at[j]));
                splits.push([a_name, self.name[self.end_of(i)], self.name[j]]);
                (a, a_name) = (self.at[j], self.name[j]);
                at.push(a);
                name.push(a_name);
            }
            if self.end_of(i) <= i {
                starts.push(at.len() as u32);
            }
        }
        Settled { border: Border::of_corners(at, name, starts), splits, moved }
    }
}
