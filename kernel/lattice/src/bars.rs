// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Round bars, as one function in space.

use num::{Error, Result, Vec3};

/// A round bar with flat ends, as thick at each end as its radius there and evenly thinner in between, and a ball of the
/// same radius around each end. With both ends in one place it is a ball.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    /// The middle of the first end, in millimetres.
    pub from: Vec3,
    /// The middle of the other end.
    pub to: Vec3,
    /// The radius at the first and at the other end.
    pub radius: [f64; 2],
}

impl Bar {
    /// How far a point is from the surface of the bar, below 0 inside.
    fn distance(&self, p: Vec3) -> f64 {
        let [first, last] = self.radius;
        let way = self.to - self.from;
        let square = way.dot(way);
        let part = (p - self.from).dot(way) / square;
        if first == last {
            // Also for a ball, where the part is no number
            let part = if part >= 0.0 { part.min(1.0) } else { 0.0 };
            return (p - self.from - way * part).length() - first;
        }
        let balls = ((p - self.from).length() - first).min((p - self.to).length() - last);
        if square == 0.0 {
            return balls;
        }
        // In the half plane through the axis: along it, and away from it
        let long = square.sqrt();
        let (x, y) = (part * long, (p - self.from - way * part).length());
        let to_disc = |x: f64, radius: f64| x.hypot((y - radius).max(0.0));
        let lean = last - first;
        let along = ((x * long + (y - first) * lean) / (square + lean * lean)).clamp(0.0, 1.0);
        let to_side = (x - along * long).hypot(y - first - along * lean);
        let border = to_side.min(to_disc(x, first)).min(to_disc(x - long, last));
        let is_in = x > 0.0 && x < long && y < first + part * lean;
        balls.min(if is_in { -border } else { border })
    }

    fn low(&self) -> Vec3 {
        let [a, b] = self.radius;
        let (from, to) = (self.from - Vec3::new(a, a, a), self.to - Vec3::new(b, b, b));
        Vec3::new(from.x.min(to.x), from.y.min(to.y), from.z.min(to.z))
    }

    fn high(&self) -> Vec3 {
        let [a, b] = self.radius;
        let (from, to) = (self.from + Vec3::new(a, a, a), self.to + Vec3::new(b, b, b));
        Vec3::new(from.x.max(to.x), from.y.max(to.y), from.z.max(to.z))
    }

    pub(crate) fn check(&self) -> Result<()> {
        let [a, b] = self.radius;
        if !(self.from.is_finite() && self.to.is_finite() && a.is_finite() && b.is_finite()) {
            return Err(Error::argument("a bar whose ends or radii are no numbers"));
        }
        if a < 0.0 || b < 0.0 || a + b == 0.0 {
            return Err(Error::argument(format!(
                "a bar with the radii {a} and {b} mm: one has to be above 0, none below"
            )));
        }
        Ok(())
    }
}

/// A box around some bars that stand beside each other in the list. The left half of them is in the next node, the right
/// half in the node `right`; 0 where there are no halves.
struct Node {
    low: Vec3,
    high: Vec3,
    thickest: f64,
    start: usize,
    end: usize,
    right: usize,
}

/// Bars sorted into boxes.
struct Pile {
    bars: Vec<Bar>,
    nodes: Vec<Node>,
}

impl Pile {
    /// A node holds at most so many bars itself.
    const FEW: usize = 3;

    fn new(bars: Vec<Bar>) -> Pile {
        let mut pile = Pile { nodes: Vec::new(), bars };
        pile.add(0, pile.bars.len());
        pile
    }

    fn add(&mut self, start: usize, end: usize) -> usize {
        let own = &mut self.bars[start..end];
        let far = f64::INFINITY;
        let (mut low, mut high, mut thickest) = (Vec3::new(far, far, far), Vec3::new(-far, -far, -far), 0.0f64);
        for bar in own.iter() {
            let (a, b) = (bar.low(), bar.high());
            low = Vec3::new(low.x.min(a.x), low.y.min(a.y), low.z.min(a.z));
            high = Vec3::new(high.x.max(b.x), high.y.max(b.y), high.z.max(b.z));
            thickest = bar.radius.iter().fold(thickest, |most, r| most.max(*r));
        }
        let number = self.nodes.len();
        self.nodes.push(Node { low, high, thickest, start, end, right: 0 });
        if end - start > Pile::FEW {
            let size = high - low;
            let along = move |bar: &Bar| {
                let middle = bar.from + bar.to;
                if size.x >= size.y.max(size.z) {
                    middle.x
                } else if size.y >= size.z {
                    middle.y
                } else {
                    middle.z
                }
            };
            // Half of them on each side, so the depth is that of the logarithm.
            own.sort_by(|a, b| along(a).total_cmp(&along(b)));
            let half = (start + end) / 2;
            self.add(start, half);
            self.nodes[number].right = self.add(half, end);
        }
        number
    }

    /// The smallest of `best` and the distances to the bars of a node.
    fn nearest(&self, node: usize, p: Vec3, best: f64) -> f64 {
        let own = &self.nodes[node];
        if own.right == 0 {
            return self.bars[own.start..own.end].iter().fold(best, |best, bar| best.min(bar.distance(p)));
        }
        let (left, right) = (self.least(node + 1, p), self.least(own.right, p));
        let order =
            if left <= right { [(left, node + 1), (right, own.right)] } else { [(right, own.right), (left, node + 1)] };
        order
            .into_iter()
            .fold(best, |best, (least, node)| if least < best { self.nearest(node, p, best) } else { best })
    }

    /// No bar of a node is nearer than this.
    fn least(&self, node: usize, p: Vec3) -> f64 {
        let Node { low, high, thickest, .. } = self.nodes[node];
        let out = |low: f64, at: f64, high: f64| (low - at).max(at - high).max(0.0);
        let out = Vec3::new(out(low.x, p.x, high.x), out(low.y, p.y, high.y), out(low.z, p.z, high.z)).length();
        if out > 0.0 { out } else { -thickest }
    }
}

/// All these bars as one body: the distance to the nearest one, below 0 in the material, as a function for
/// [`mesh`](crate::mesh()) and [`fill`](crate::fill()). It takes longer only with the logarithm of their number.
///
/// `Argument` for an empty list, and for a bar without a thickness or with places that are none.
pub fn bars(bars: &[Bar]) -> Result<impl Fn(Vec3) -> f64 + Sync + use<>> {
    if bars.is_empty() {
        return Err(Error::argument("bars: the list is empty"));
    }
    bars.iter().try_for_each(Bar::check)?;
    let pile = Pile::new(bars.to_vec());
    Ok(move |p: Vec3| pile.nearest(0, p, f64::INFINITY))
}

/// The bars of one cell again and again, in all of space: bar for bar as [`bars`] with copies moved by whole cells, but
/// quick however many there are. The bars may reach out of the cell.
///
/// `Argument` as for `bars`, and for a cell without a size; `Limit` for bars that reach over more than some thirty cells.
pub fn bars_everywhere(bars: &[Bar], cell: Vec3) -> Result<impl Fn(Vec3) -> f64 + Sync + use<>> {
    if bars.is_empty() {
        return Err(Error::argument("bars everywhere: the list is empty"));
    }
    bars.iter().try_for_each(Bar::check)?;
    if !(cell.is_finite() && cell.x > 0.0 && cell.y > 0.0 && cell.z > 0.0) {
        return Err(Error::argument("bars everywhere: the cell has to be larger than 0 along x, y and z"));
    }
    // From each point of the cell some bar is no farther than the first one, moved by whole cells so that it begins in the
    // cell. Only copies that come so near to the cell can be the nearest of a point in it.
    let floor = move |p: Vec3| Vec3::new((p.x / cell.x).floor(), (p.y / cell.y).floor(), (p.z / cell.z).floor());
    let whole = move |n: Vec3| Vec3::new(n.x * cell.x, n.y * cell.y, n.z * cell.z);
    let half = (cell.x.hypot(cell.y).hypot(cell.z)) / 2.0;
    let mut near = Vec::new();
    for bar in bars {
        let (low, high) = (bar.low(), bar.high());
        let reach = Vec3::new(half, half, half);
        // Copies whose box meets the cell widened by the reach
        let (first, last) = (floor(-reach - high), floor(cell + reach - low));
        let count = last - first;
        if (count.x + 1.0) * (count.y + 1.0) * (count.z + 1.0) * bars.len() as f64 > 1e6 {
            return Err(Error::limit("bars everywhere: the bars are too long for so small a cell"));
        }
        for i in 0..=count.x as i64 {
            for j in 0..=count.y as i64 {
                for k in 0..=count.z as i64 {
                    let by = whole(first + Vec3::new(i as f64, j as f64, k as f64));
                    near.push(Bar { from: bar.from + by, to: bar.to + by, ..*bar });
                }
            }
        }
    }
    let pile = Pile::new(near);
    Ok(move |p: Vec3| pile.nearest(0, p - whole(floor(p)), f64::INFINITY))
}
