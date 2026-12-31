// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whether the smooth surface of a cage goes through itself.

use crate::cage::Cage;
use num::{Error, Result, Vec2, Vec3, side_of_line, side_of_plane};
use std::cmp::Ordering;

/// Steps of refinement before the surface is looked at: every face with four corners becomes 64.
const STEPS: u32 = 3;
/// So many more steps, one after the other, say whether triangles that meet stand for a surface that does.
const MORE: u32 = 2;
/// The most triangles that are looked at. A larger cage gets fewer steps.
const MOST: usize = 400_000;
/// Triangles in a leaf of the tree of boxes.
const LEAF: usize = 4;

/// A place where the smooth surface of a cage crosses or touches itself, or `None`.
///
/// The surface is looked at through the triangles between the places of its points after three steps of refinement (fewer
/// for a cage of more than about 6000 faces): 128 triangles for a face with four corners. Every question about a side is
/// decided with exact signs. Triangles with a common point or edge count only where they meet beyond it.
///
/// Where triangles meet, the surface is looked at again after up to two steps more: skins that lie closer to each other than
/// their triangles lie beside them are not said to cross.
///
/// What it can miss: parts that go through each other by less than the triangles lie beside the true surface (about a
/// thousandth of the size of a face of the cage where the surface is round), and triangles without an area. The place that
/// is given back lies on the triangles, not exactly on the surface.
pub fn crossing(cage: &Cage) -> Result<Option<Vec3>> {
    cage.check()?;
    let corners: usize = cage.faces.iter().map(Vec::len).sum();
    if corners > MOST / 2 {
        return Err(Error::limit("a cage with more than 200000 corners of faces"));
    }
    let mut steps = STEPS;
    while steps > 1 && corners * 2 * (1 << (2 * (steps - 1))) > MOST {
        steps -= 1;
    }
    let mut found = None;
    for more in 0..=MORE {
        if more > 0 && corners * 2 * (1 << (2 * (steps + more - 1))) > MOST * 4 {
            break;
        }
        found = meeting_after(cage, steps + more)?;
        if found.is_none() {
            break;
        }
    }
    Ok(found)
}

/// Refuses a new cage whose smooth surface goes through itself or touches itself.
pub(crate) fn uncrossed(cage: &Cage, what: &str) -> Result<()> {
    match crossing(cage)? {
        None => Ok(()),
        Some(Vec3 { x, y, z }) => {
            Err(Error::refused(format!("{what} goes through itself or touches itself near ({x:.3}, {y:.3}, {z:.3})")))
        }
    }
}

/// `crossing` through the triangles after so many steps.
fn meeting_after(cage: &Cage, steps: u32) -> Result<Option<Vec3>> {
    let fine = cage.refined(steps)?;
    let points = fine.on_surface()?;
    let mut triangles = Vec::with_capacity(2 * fine.faces.len());
    for face in &fine.faces {
        triangles.extend(halves(&points, [face[0], face[1], face[2], face[3]]));
    }
    triangles.retain(|t| !is_flat(corner(&points, *t)));
    Ok(first_meeting(&points, &triangles))
}

/// The two triangles of a face with four corners, divided along the diagonal that keeps them facing more the same way.
fn halves(points: &[Vec3], [a, b, c, d]: [u32; 4]) -> [[u32; 3]; 2] {
    let normal = |t: [u32; 3]| {
        let [p, q, r] = corner(points, t);
        (q - p).cross(r - p).unit().unwrap_or(Vec3::ZERO)
    };
    let one = [[a, b, c], [a, c, d]];
    let two = [[a, b, d], [b, c, d]];
    if normal(one[0]).dot(normal(one[1])) >= normal(two[0]).dot(normal(two[1])) { one } else { two }
}

fn corner(points: &[Vec3], t: [u32; 3]) -> [Vec3; 3] {
    t.map(|i| points[i as usize])
}

/// The plane without the axis `drop`.
fn flatten(p: Vec3, drop: usize) -> Vec2 {
    match drop {
        0 => Vec2::new(p.y, p.z),
        1 => Vec2::new(p.z, p.x),
        _ => Vec2::new(p.x, p.y),
    }
}

/// An axis along which a triangle can be looked at without becoming a line; `None` when it is one.
fn view([a, b, c]: [Vec3; 3]) -> Option<usize> {
    (0..3).find(|&drop| side_of_line(flatten(a, drop), flatten(b, drop), flatten(c, drop)) != Ordering::Equal)
}

fn is_flat(t: [Vec3; 3]) -> bool {
    view(t).is_none()
}

/// Whether a point in the plane of the triangle's view lies in it or on its border.
fn in_triangle(p: Vec2, t: [Vec2; 3]) -> bool {
    let sides = [0, 1, 2].map(|i| side_of_line(t[i], t[(i + 1) % 3], p));
    !(sides.contains(&Ordering::Less) && sides.contains(&Ordering::Greater))
}

/// Whether two stretches in a plane have a point in common.
fn segments_meet(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let (abc, abd) = (side_of_line(a, b, c), side_of_line(a, b, d));
    let (cda, cdb) = (side_of_line(c, d, a), side_of_line(c, d, b));
    if abc == Ordering::Equal && abd == Ordering::Equal {
        let apart = |p: f64, q: f64, r: f64, s: f64| p.max(q) < r.min(s) || r.max(s) < p.min(q);
        return !(apart(a.x, b.x, c.x, d.x) || apart(a.y, b.y, c.y, d.y));
    }
    (abc != abd || abc == Ordering::Equal) && (cda != cdb || cda == Ordering::Equal)
}

/// A point that the stretch from `d` to `e` has in common with a triangle that has an area, if there is one.
fn meets(d: Vec3, e: Vec3, t: [Vec3; 3]) -> Option<Vec3> {
    let [a, b, c] = t;
    let (sd, se) = (side_of_plane(a, b, c, d), side_of_plane(a, b, c, e));
    if sd == se && sd != Ordering::Equal {
        return None;
    }
    if sd == Ordering::Equal && se == Ordering::Equal {
        let drop = view(t)?;
        let flat = t.map(|p| flatten(p, drop));
        let (fd, fe) = (flatten(d, drop), flatten(e, drop));
        if in_triangle(fd, flat) {
            return Some(d);
        }
        if in_triangle(fe, flat) {
            return Some(e);
        }
        let hit = (0..3).find(|&i| segments_meet(fd, fe, flat[i], flat[(i + 1) % 3]))?;
        return Some((t[hit] + t[(hit + 1) % 3]) * 0.5);
    }
    let around = [side_of_plane(d, e, a, b), side_of_plane(d, e, b, c), side_of_plane(d, e, c, a)];
    if around.contains(&Ordering::Less) && around.contains(&Ordering::Greater) {
        return None;
    }
    let normal = (b - a).cross(c - a);
    let (hd, he) = ((d - a).dot(normal), (e - a).dot(normal));
    let share = if hd != he { (hd / (hd - he)).clamp(0.0, 1.0) } else { 0.5 };
    Some(d + (e - d) * share)
}

/// Where two triangles meet beyond the points that they share.
fn meeting(points: &[Vec3], one: [u32; 3], two: [u32; 3]) -> Option<Vec3> {
    let shared: Vec<u32> = one.iter().copied().filter(|i| two.contains(i)).collect();
    let (t, u) = (corner(points, one), corner(points, two));
    let edge = |of: [u32; 3], i: usize| [of[i], of[(i + 1) % 3]];
    let across = |of: [u32; 3], against: [Vec3; 3], skip: Option<u32>| {
        (0..3).find_map(|i| {
            let [a, b] = edge(of, i);
            (skip != Some(a) && skip != Some(b)).then(|| meets(points[a as usize], points[b as usize], against))?
        })
    };
    match shared.len() {
        0 => across(one, u, None).or_else(|| across(two, t, None)),
        // Beyond the common point, the common part ends on an edge opposite to it
        1 => across(one, u, Some(shared[0])).or_else(|| across(two, t, Some(shared[0]))),
        2 => {
            // Only triangles in one plane that fold back onto each other meet beyond their common edge
            let other = |of: [u32; 3]| of.into_iter().find(|i| !shared.contains(i));
            let (c, d) = (points[other(one)? as usize], points[other(two)? as usize]);
            let [a, b] = [points[shared[0] as usize], points[shared[1] as usize]];
            if side_of_plane(t[0], t[1], t[2], d) != Ordering::Equal {
                return None;
            }
            let drop = view(t)?;
            let [a2, b2, c2, d2] = [a, b, c, d].map(|p| flatten(p, drop));
            (side_of_line(a2, b2, c2) == side_of_line(a2, b2, d2)).then_some((c + d) * 0.5)
        }
        _ => Some((t[0] + t[1] + t[2]) / 3.0),
    }
}

/// A box with the triangles under it.
struct Node {
    low: Vec3,
    high: Vec3,
    /// A leaf holds the triangles `from..to` of the order; otherwise the halves are the next node and `right`.
    from: usize,
    to: usize,
    right: usize,
}

struct Boxes {
    nodes: Vec<Node>,
    order: Vec<(Vec3, Vec3, u32)>,
}

impl Boxes {
    fn split(&mut self, from: usize, to: usize) {
        let least = |a: Vec3, b: Vec3| Vec3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z));
        let most = |a: Vec3, b: Vec3| Vec3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z));
        let (mut low, mut high) = (self.order[from].0, self.order[from].1);
        for item in &self.order[from..to] {
            (low, high) = (least(low, item.0), most(high, item.1));
        }
        let this = self.nodes.len();
        self.nodes.push(Node { low, high, from, to, right: 0 });
        if to - from <= LEAF {
            return;
        }
        let size = high - low;
        let along = |p: Vec3| {
            if size.x >= size.y && size.x >= size.z {
                p.x
            } else if size.y >= size.z {
                p.y
            } else {
                p.z
            }
        };
        let half = (to - from) / 2;
        self.order[from..to]
            .select_nth_unstable_by(half, |a, b| along(a.0 + a.1).total_cmp(&along(b.0 + b.1)).then(a.2.cmp(&b.2)));
        self.split(from, from + half);
        self.nodes[this].right = self.nodes.len();
        self.split(from + half, to);
    }
}

fn overlap(a: &Node, b: &Node) -> bool {
    a.low.x <= b.high.x
        && b.low.x <= a.high.x
        && a.low.y <= b.high.y
        && b.low.y <= a.high.y
        && a.low.z <= b.high.z
        && b.low.z <= a.high.z
}

/// The first meeting of two triangles that the walk through the tree finds.
fn first_meeting(points: &[Vec3], triangles: &[[u32; 3]]) -> Option<Vec3> {
    if triangles.is_empty() {
        return None;
    }
    let order = triangles.iter().enumerate().map(|(number, t)| {
        let [a, b, c] = corner(points, *t);
        let low = Vec3::new(a.x.min(b.x).min(c.x), a.y.min(b.y).min(c.y), a.z.min(b.z).min(c.z));
        let high = Vec3::new(a.x.max(b.x).max(c.x), a.y.max(b.y).max(c.y), a.z.max(b.z).max(c.z));
        (low, high, number as u32)
    });
    let mut boxes = Boxes { nodes: Vec::new(), order: order.collect() };
    boxes.split(0, triangles.len());
    let mut open = vec![(0usize, 0usize)];
    while let Some((i, j)) = open.pop() {
        let (a, b) = (&boxes.nodes[i], &boxes.nodes[j]);
        if i == j {
            if a.right != 0 {
                open.extend([(i + 1, i + 1), (a.right, a.right), (i + 1, a.right)]);
                continue;
            }
        } else if !overlap(a, b) {
            continue;
        } else if a.right != 0 && (b.right == 0 || a.to - a.from >= b.to - b.from) {
            open.extend([(i + 1, j), (a.right, j)]);
            continue;
        } else if b.right != 0 {
            open.extend([(i, j + 1), (i, b.right)]);
            continue;
        }
        for x in a.from..a.to {
            for y in if i == j { x + 1..a.to } else { b.from..b.to } {
                let (p, q) = (triangles[boxes.order[x].2 as usize], triangles[boxes.order[y].2 as usize]);
                if let Some(place) = meeting(points, p, q) {
                    return Some(place);
                }
            }
        }
    }
    None
}
