// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Compares the cells of two sides, coarse to fine.

use super::area::{GRAZE, TOUCH};
use super::cells::{Cells, Shape, boxes_apart, fans_apart, goes_through, hulls_apart};
use num::Vec3;

/// Two cells that may meet.
pub struct Pair<'a> {
    pub a: (&'a Cells, usize),
    pub b: (&'a Cells, usize),
    /// Inside these cells the two sides meet at most once: a surface and a curve in one place, two surfaces in one line
    /// that never turns back.
    pub simple: bool,
    /// For two surfaces that are simple: the direction in which that line runs, more or less.
    pub line: Option<Vec3>,
    /// Both cells are nearly flat (or straight).
    pub calm: bool,
    /// The longer one of the two boxes.
    pub size: f64,
    /// How often cells were cut to get here.
    pub depth: usize,
}

/// More pairs than any sound input with a surface needs. The largest search in our tests looks at 100 000.
pub const MOST: usize = 1_000_000;

/// What `each` answers when it gives up, and `thread_and_thread` when curves touch in too many places.
pub const TOO_CLOSE: &str = "the sides run along each other too closely to tell where they cross";

/// Goes through all pairs of cells that are not visibly apart, and cuts each until `settled` says that nothing more
/// is to be found in it. `angle` is 0 where the two middle directions of the cells would let the sides run along each
/// other, up to a right angle. Simple pairs are dropped when they are more than `margin` apart. An error when that takes
/// more than `most` pairs.
pub fn each(
    a: &mut Cells,
    b: &mut Cells,
    angle: &dyn Fn(Vec3, Vec3) -> f64,
    margin: f64,
    most: usize,
    settled: &mut dyn FnMut(&Pair) -> bool,
) -> Result<(), &'static str> {
    let mut waiting = vec![(0, 0, 0)];
    let mut seen = 0;
    while let Some((i, j, depth)) = waiting.pop() {
        seen += 1;
        if seen > most {
            return Err(TOO_CLOSE);
        }
        let (one, two) = (a.get(i), b.get(j));
        if boxes_apart(one, two, TOUCH) {
            continue;
        }
        let size = one.size.max(two.size);
        let cut_a = match (&one.shape, &two.shape) {
            (None, None) => one.size >= two.size,
            (None, Some(_)) => true,
            (Some(_), None) => false,
            (Some(shape), Some(other)) => {
                let mut directions = Vec::with_capacity(3);
                directions.extend(shape.cone.map(|cone| cone.0));
                directions.extend(other.cone.map(|cone| cone.0));
                if let [x, y] = directions[..] {
                    directions.extend(x.cross(y).unit());
                }
                let spread = |cone: Option<(Vec3, f64)>| cone.map_or(4.0, |cone| cone.1);
                let (alpha, beta) = (spread(shape.cone), spread(other.cone));
                let between = match (shape.cone, other.cone) {
                    (Some((x, _)), Some((y, _))) => angle(x, y),
                    _ => 0.0,
                };
                let line = match (&shape.fan, &other.fan) {
                    (Some(a), Some(b)) => fans_apart(a, b),
                    _ => None,
                };
                // A curve that leaves the other side at a tinier angle stays within `TOUCH` for too long: whether it lies
                // on it has to be asked first
                let curves = !shape.ways.is_empty() || !other.ways.is_empty();
                let steep = between > alpha + beta + if curves { GRAZE } else { 1e-9 };
                let line = match (shape.cone, other.cone) {
                    (Some((x, _)), Some((y, _))) if line.is_none() && steep => x.cross(y).unit(),
                    _ => line,
                };
                let through = match (&shape.fan, &other.fan) {
                    (None, Some(fan)) => goes_through(&shape.ways, fan, GRAZE),
                    _ => false,
                };
                let simple = steep || through || line.is_some();
                if simple {
                    // Two flat pieces that are apart are so along a normal or across an edge of each
                    let across = shape.edges.iter().flat_map(|x| other.edges.iter().map(|y| x.cross(*y)));
                    directions.extend(across.filter_map(|way| way.unit()));
                }
                if !shape.ways.is_empty() && !other.ways.is_empty() {
                    // Curves side by side are apart straight across one of them. No other direction shows it before the
                    // cells are as short as the gap is wide
                    let middle = |shape: &Shape| (shape.hull[0] + shape.hull[shape.hull.len() - 1]) * 0.5;
                    let gap = middle(other) - middle(shape);
                    let along = [shape.edges[0], other.edges[0]].map(|edge| edge.unit());
                    directions.extend(along.into_iter().flatten().filter_map(|way| (gap - way * gap.dot(way)).unit()));
                }
                if hulls_apart(shape, other, &directions, if simple { margin } else { TOUCH }) {
                    continue;
                }
                let pair = Pair { a: (a, i), b: (b, j), simple, line, calm: alpha < 0.2 && beta < 0.2, size, depth };
                if settled(&pair) {
                    continue;
                }
                if pair.simple || (alpha - beta).abs() < 0.05 || one.size.min(two.size) < 1e-3 * size {
                    one.size >= two.size
                } else {
                    alpha > beta
                }
            }
        };
        if cut_a {
            let [first, second] = a.halves(i);
            waiting.push((second, j, depth + 1));
            waiting.push((first, j, depth + 1));
        } else {
            let [first, second] = b.halves(j);
            waiting.push((i, second, depth + 1));
            waiting.push((i, first, depth + 1));
        }
    }
    Ok(())
}
