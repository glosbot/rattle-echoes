// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The cells, smaller where they have to be, and the tetrahedra between them.

use super::decide::{is_too_wide, places};
use super::grid::{Grid, Map, Node, node, place};
use super::many::{each, pieces};
use num::{Error, Result, Vec3};

/// So many cells are halved at most.
const MOST: usize = 1 << 20;

/// A cell by its lowest corner. On level 1 it is half as wide as on level 0, and so on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cell {
    pub level: u32,
    pub corner: [u32; 3],
}

impl Cell {
    pub fn size(self, grid: &Grid) -> u32 {
        grid.unit >> self.level
    }

    fn children(self, grid: &Grid) -> [Cell; 8] {
        let half = self.size(grid) / 2;
        std::array::from_fn(|i| {
            let corner = std::array::from_fn(|axis| self.corner[axis] + (i as u32 >> axis & 1) * half);
            Cell { level: self.level + 1, corner }
        })
    }
}

/// What the tetrahedra give for the surface.
#[derive(Default)]
pub struct Pieces {
    /// Tetrahedra with corners on both sides, turned so that the last corner is above the first three as seen from outside
    /// of them.
    pub tets: Vec<[Node; 4]>,
    /// Triangles on the sides of the box with a corner in the material, counter-clockwise from outside, and the number of
    /// the side.
    pub sides: Vec<([Node; 3], u8)>,
}

pub struct Net<'a> {
    pub grid: Grid<'a>,
    limit: f64,
    /// The cells that were halved, on each level, by their corners.
    split: Vec<Map<Node, ()>>,
    /// The same in the order in which it was done, and how many of them are known at all places.
    order: Vec<Cell>,
    known: usize,
    /// For each cell of the first level, whether one that touches it or it itself is halved.
    beside: Vec<bool>,
    /// What was changed for edges of the surface, and the cells of the first level that touch such a place.
    changes: Changes,
    touched: Map<usize, ()>,
}

/// Places that were moved onto an edge of the surface, and sides of tetrahedra that got a new place there.
#[derive(Clone, Default)]
pub struct Changes {
    pub moved: Map<Node, Vec3>,
    /// The two ends of a side, the smaller one first, and the new place. Its number is the one between the two; where it
    /// really is stands in `moved`.
    pub sides: Map<(Node, Node), Node>,
    /// Ways across the squares between a small cell and a large one that are not to be taken: the two ends, the smaller one
    /// first.
    pub across: Map<(Node, Node), ()>,
    /// Places for which this was tried in vain.
    tried: Map<Node, ()>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.moved.is_empty()
    }

    /// How many changes there are.
    pub fn count(&self) -> usize {
        self.moved.len() + self.across.len()
    }

    /// Whether a place was changed, or it was tried.
    pub fn is_known(&self, node: Node) -> bool {
        self.moved.contains_key(&node) || self.tried.contains_key(&node)
    }

    /// Takes a change back for good.
    pub fn undo(&mut self, node: Node) {
        self.tried.insert(node, ());
        self.moved.remove(&node);
        self.sides.retain(|_, middle| *middle != node);
    }
}

impl<'a> Net<'a> {
    pub fn new(
        function: &'a (dyn Fn(Vec3) -> f64 + Sync),
        low: Vec3,
        high: Vec3,
        step: f64,
        limit: f64,
    ) -> Result<Net<'a>> {
        let grid = Grid::new(function, low, high, step)?;
        let split = (0..grid.finest).map(|_| Map::default()).collect();
        let beside = vec![false; grid.count.iter().map(|&count| count as usize).product()];
        let mut net = Net {
            grid,
            limit,
            split,
            order: Vec::new(),
            known: 0,
            beside,
            changes: Changes::default(),
            touched: Map::default(),
        };
        let sides = net.sides();
        net.grid.learn(sides)?;
        Ok(net)
    }

    /// The middles of the outer faces of the first cells.
    fn sides(&self) -> Vec<Node> {
        let (unit, end) = (self.grid.unit, self.grid.end());
        let mut nodes = Vec::new();
        for axis in 0..3 {
            let (b, c) = ((axis + 1) % 3, (axis + 2) % 3);
            for (i, j) in (0..self.grid.count[b]).flat_map(|i| (0..self.grid.count[c]).map(move |j| (i, j))) {
                for side in [0, end[axis]] {
                    let mut at = [side; 3];
                    (at[b], at[c]) = (i * unit + unit / 2, j * unit + unit / 2);
                    nodes.push(node(at));
                }
            }
        }
        nodes
    }

    fn first(&self, number: usize) -> Cell {
        let [x, y, _] = self.grid.count.map(|count| count as usize);
        let at = [number % x, number / x % y, number / x / y];
        Cell { level: 0, corner: at.map(|k| k as u32 * self.grid.unit) }
    }

    /// Halves the cells of the first level that are too wide, and their children, as long as it is needed.
    pub fn look_closer(&mut self) -> Result<()> {
        let all = self.beside.len();
        let near = pieces(all, 4096, |range| {
            range.map(|number| self.first(number)).filter(|&cell| self.is_near(cell)).collect::<Vec<_>>()
        });
        self.divide(near.concat())
    }

    /// Whether the values at the corners and in the middle leave it open that the surface comes into a cell.
    fn is_near(&self, cell: Cell) -> bool {
        let (grid, unit) = (&self.grid, self.grid.unit);
        let corners: [f64; 8] = std::array::from_fn(|i| {
            grid.value(node(std::array::from_fn(|axis| cell.corner[axis] + (i as u32 >> axis & 1) * unit)))
        });
        let middle = grid.value(node(cell.corner.map(|k| k + unit / 2)));
        let width = grid.width(0);
        let mut slope = 0.0f64;
        for (axis, length) in [width.x, width.y, width.z].into_iter().enumerate() {
            for i in (0..8).filter(|i| i >> axis & 1 == 0) {
                slope = slope.max((corners[i | 1 << axis] - corners[i]).abs() / length);
            }
        }
        let half = width.length() / 2.0;
        let slope = corners.iter().fold(slope, |slope, corner| slope.max((corner - middle).abs() / half));
        let least = corners.iter().fold(middle.abs(), |least, value| least.min(value.abs()));
        // No place of a cell is farther from the nearest of these nine than 0.56 of its width. Half as much again, for
        // functions whose slope changes.
        corners.iter().any(|value| (*value < 0.0) != (middle < 0.0))
            || least <= 1.5 * 0.56 * width.x.max(width.y).max(width.z) * slope
    }

    /// Looks at these cells, all of one level, halves the ones that are too wide, and goes on with their children.
    fn divide(&mut self, mut cells: Vec<Cell>) -> Result<()> {
        while let Some(first) = cells.first().copied() {
            let nodes = pieces(cells.len(), 1024, |range| {
                let mut nodes: Vec<Node> = cells[range].iter().flat_map(|&cell| places(&self.grid, cell)).collect();
                nodes.sort_unstable();
                nodes.dedup();
                nodes
            });
            self.grid.learn(nodes.concat())?;
            let wide = each(&cells, |&cell| is_too_wide(&self.grid, cell, self.limit));
            let mut next = Vec::new();
            for (&cell, wide) in cells.iter().zip(wide) {
                if wide? {
                    self.halve(cell)?;
                    next.extend(cell.children(&self.grid));
                }
            }
            if first.level + 1 == self.grid.finest && !next.is_empty() {
                // The children are the smallest cells. What is still too wide there is found when the mesh is measured,
                // but a wall that no cell can see would be lost.
                return self.smallest(&next);
            }
            cells = next;
        }
        Ok(())
    }

    fn smallest(&mut self, cells: &[Cell]) -> Result<()> {
        self.grid.learn(cells.iter().flat_map(|&cell| places(&self.grid, cell)).collect())?;
        for (&cell, wide) in cells.iter().zip(each(cells, |&cell| is_too_wide(&self.grid, cell, self.limit))) {
            let inside = places(&self.grid, cell).iter().filter(|&&node| self.grid.is_in(node)).count();
            if wide? && (inside == 0 || inside == 27) {
                return Err(self.too_fine(cell));
            }
        }
        Ok(())
    }

    fn too_fine(&self, cell: Cell) -> Error {
        let Vec3 { x, y, z } = self.grid.point(node(cell.corner));
        let limit = self.limit;
        Error::limit(format!(
            "a mesh of a function: near ({x:.4}, {y:.4}, {z:.4}) its cells get too small or too many for a limit of {limit} mm; \
             a wider limit or a shorter step may help"
        ))
    }

    /// Halves a cell, unless that was done before.
    fn halve(&mut self, cell: Cell) -> Result<bool> {
        if cell.level >= self.grid.finest || self.order.len() >= MOST {
            return Err(self.too_fine(cell));
        }
        if self.split[cell.level as usize].insert(node(cell.corner), ()).is_some() {
            return Ok(false);
        }
        self.order.push(cell);
        if cell.level == 0 {
            let count = self.grid.count.map(|count| count as usize);
            let at = cell.corner.map(|k| (k / self.grid.unit) as usize);
            let near = |axis: usize| at[axis].saturating_sub(1)..(at[axis] + 2).min(count[axis]);
            for z in near(2) {
                for y in near(1) {
                    near(0).for_each(|x| self.beside[x + count[0] * (y + count[1] * z)] = true);
                }
            }
        }
        Ok(true)
    }

    fn is_split(&self, cell: Cell) -> bool {
        self.split.get(cell.level as usize).is_some_and(|split| split.contains_key(&node(cell.corner)))
    }

    /// The cell twice as wide that holds this one, which is not of the first level.
    fn parent(&self, cell: Cell) -> Cell {
        let size = 2 * cell.size(&self.grid);
        Cell { level: cell.level - 1, corner: cell.corner.map(|k| k & !(size - 1)) }
    }

    /// Whether a cell is there, itself or divided further.
    fn exists(&self, cell: Cell) -> bool {
        cell.level == 0 || self.is_split(self.parent(cell))
    }

    /// The cell of the same width so many cells further on, if that is in the box.
    fn beyond(&self, cell: Cell, by: [i32; 3]) -> Option<Cell> {
        let (size, end) = (cell.size(&self.grid) as i32, self.grid.end());
        let mut corner = [0; 3];
        for axis in 0..3 {
            let at = cell.corner[axis] as i32 + by[axis] * size;
            if at < 0 || at as u32 >= end[axis] {
                return None;
            }
            corner[axis] = at as u32;
        }
        Some(Cell { corner, ..cell })
    }

    /// Halves cells until no two that touch, even at a corner, differ by more than one level. Then asks the function at all
    /// corners and middles of the new cells.
    pub fn balance(&mut self) -> Result<()> {
        // The ones found on the way are appended and looked at in their turn. A larger cell is never missing below a
        // smaller one, because it has to be halved before.
        let mut next = self.known;
        while let Some(&cell) = self.order.get(next) {
            next += 1;
            for i in 0..27 {
                let by = [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1];
                if let Some(other) = self.beyond(cell, by) {
                    self.make(other)?;
                }
            }
        }
        let (fresh, end) = (&self.order[self.known..], self.grid.end());
        let nodes = pieces(fresh.len(), 256, |range| {
            let mut nodes = Vec::new();
            for child in fresh[range].iter().flat_map(|cell| cell.children(&self.grid)) {
                let (size, corner) = (child.size(&self.grid), child.corner);
                nodes
                    .extend((0..8u32).map(|i| node(std::array::from_fn(|axis| corner[axis] + (i >> axis & 1) * size))));
                let middle = corner.map(|k| k + size / 2);
                nodes.push(node(middle));
                for axis in 0..3 {
                    for side in [0, end[axis]] {
                        if corner[axis] == side || corner[axis] + size == side {
                            let mut at = middle;
                            at[axis] = side;
                            nodes.push(node(at));
                        }
                    }
                }
            }
            nodes.sort_unstable();
            nodes.dedup();
            nodes
        });
        self.grid.learn(nodes.concat())?;
        self.known = self.order.len();
        Ok(())
    }

    /// Halves larger cells until this one is there.
    fn make(&mut self, cell: Cell) -> Result<()> {
        if !self.exists(cell) {
            let parent = self.parent(cell);
            self.make(parent)?;
            self.halve(parent)?;
        }
        Ok(())
    }

    /// The cell that holds a point and is not halved.
    fn holds(&self, p: Vec3) -> Cell {
        let at = [self.grid.below(0, p.x), self.grid.below(1, p.y), self.grid.below(2, p.z)];
        let mut cell = Cell { level: 0, corner: at.map(|k| k & !(self.grid.unit - 1)) };
        while self.is_split(cell) {
            let level = cell.level + 1;
            cell = Cell { level, corner: at.map(|k| k & !((self.grid.unit >> level) - 1)) };
        }
        cell
    }

    /// The corners and the middle of the cell that holds a point, and its smallest width. On a face between two cells it is
    /// the smaller one of them.
    pub fn around_point(&self, p: Vec3) -> ([Node; 9], f64) {
        let nudge = 1e-3 * self.grid.width(self.grid.finest).length();
        let mut cell = self.holds(p);
        for i in 0..8 {
            let by = |axis: usize| if i >> axis & 1 == 0 { -nudge } else { nudge };
            let other = self.holds(p + Vec3::new(by(0), by(1), by(2)));
            cell = if other.level > cell.level { other } else { cell };
        }
        let (half, width) = (cell.size(&self.grid) / 2, self.grid.width(cell.level));
        let nodes = std::array::from_fn(|i| {
            let step = |axis: usize| if i == 8 { 1 } else { (i as u32 >> axis & 1) * 2 };
            node(std::array::from_fn(|axis| cell.corner[axis] + step(axis) * half))
        });
        (nodes, width.x.min(width.y).min(width.z))
    }

    /// Halves the cells that hold these points, and those with points of `along` in them that are larger than the smallest
    /// of these.
    pub fn split_at(&mut self, points: &[Vec3], along: &[Vec3]) -> Result<()> {
        let mut by_level: Vec<Vec<Cell>> = vec![Vec::new(); self.grid.finest as usize + 1];
        let mut smallest = 0;
        for &p in points {
            let cell = self.holds(p);
            if cell.level >= self.grid.finest {
                return Err(self.too_fine(cell));
            }
            smallest = smallest.max(cell.level);
            by_level[cell.level as usize].push(cell);
        }
        for cell in along.iter().map(|&p| self.holds(p)).filter(|cell| cell.level < smallest) {
            by_level[cell.level as usize].push(cell);
        }
        for mut cells in by_level {
            cells.sort_unstable();
            cells.dedup();
            let mut children = Vec::new();
            for cell in cells {
                if self.halve(cell)? {
                    children.extend(cell.children(&self.grid));
                }
            }
            if children.first().is_some_and(|child| child.level < self.grid.finest) {
                self.divide(children)?;
            }
        }
        Ok(())
    }

    /// Makes these changes and takes back all others.
    pub fn change(&mut self, changes: Changes) {
        self.touched.clear();
        let count = self.grid.count.map(|count| count as usize);
        let ends = changes.sides.keys().flat_map(|&(a, b)| [a, b]);
        for node in changes.moved.keys().copied().chain(ends) {
            let near = place(node).map(|k| [k.saturating_sub(1) / self.grid.unit, k / self.grid.unit]);
            for i in 0..8 {
                let at: [usize; 3] = std::array::from_fn(|axis| near[axis][i >> axis & 1] as usize);
                if (0..3).all(|axis| at[axis] < count[axis]) {
                    self.touched.insert(at[0] + count[0] * (at[1] + count[1] * at[2]), ());
                }
            }
        }
        self.grid.move_only(changes.moved.clone());
        self.changes = changes;
    }

    /// The tetrahedra through which the surface runs, and the sides of the box in the material.
    pub fn pieces(&self) -> Vec<Pieces> {
        let mut all = pieces(self.beside.len(), 4096, |range| {
            let mut made = Pieces::default();
            for number in range {
                let cell = self.first(number);
                if !self.is_split(cell)
                    && (self.beside[number] || self.touched.contains_key(&number) || !self.is_plain(cell))
                {
                    self.fill(cell, &mut made);
                }
            }
            made
        });
        all.extend(pieces(self.order.len(), 256, |range| {
            let mut made = Pieces::default();
            for child in self.order[range].iter().flat_map(|cell| cell.children(&self.grid)) {
                if !self.is_split(child) {
                    self.fill(child, &mut made);
                }
            }
            made
        }));
        all
    }

    /// Whether no surface runs through a cell of the first level or between its middle and the next ones. All cells around
    /// it are of the first level, too.
    fn is_plain(&self, cell: Cell) -> bool {
        let (grid, unit) = (&self.grid, self.grid.unit);
        let middle = cell.corner.map(|k| k + unit / 2);
        let inside = grid.is_in(node(middle));
        let corner = |i: u32| node(std::array::from_fn(|axis| cell.corner[axis] + (i >> axis & 1) * unit));
        (0..8).all(|i| grid.is_in(corner(i)) == inside)
            && (0..3).all(|axis| {
                [-1, 1].into_iter().all(|side| {
                    let mut by = [0; 3];
                    by[axis] = side;
                    match self.beyond(cell, by) {
                        Some(next) => grid.is_in(node(next.corner.map(|k| k + unit / 2))) == inside,
                        None => !inside && !grid.is_in(node(self.on_side(cell, axis, side == 1))),
                    }
                })
            })
    }

    /// The middle of a face of a cell.
    fn on_side(&self, cell: Cell, axis: usize, last: bool) -> [u32; 3] {
        let size = cell.size(&self.grid);
        let mut at = cell.corner.map(|k| k + size / 2);
        at[axis] = cell.corner[axis] + if last { size } else { 0 };
        at
    }

    /// The tetrahedra of a cell that is not halved, those between it and a next one of its size only for one of the two.
    fn fill(&self, cell: Cell, made: &mut Pieces) {
        let size = cell.size(&self.grid);
        let middle = node(cell.corner.map(|k| k + size / 2));
        for axis in 0..3 {
            for side in 0..2u32 {
                let (b, c) = ((axis + 1) % 3, (axis + 2) % 3);
                let corners = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(i, j)| {
                    let mut at = cell.corner;
                    at[axis] += side * size;
                    at[b] += i * size;
                    at[c] += j * size;
                    at
                });
                let mut by = [0; 3];
                by[axis] = if side == 1 { 1 } else { -1 };
                let Some(next) = self.beyond(cell, by) else {
                    let centre = node(self.on_side(cell, axis, side == 1));
                    self.around(cell, corners, axis, |p, q| {
                        self.keep([middle, centre, p, q], made);
                        let triangle = if side == 1 { [centre, p, q] } else { [centre, q, p] };
                        self.keep_side(triangle, 2 * axis as u8 + side as u8, made);
                    });
                    continue;
                };
                if self.exists(next) {
                    if side == 1 && !self.is_split(next) {
                        let other = node(next.corner.map(|k| k + size / 2));
                        self.around(cell, corners, axis, |p, q| self.keep([middle, other, p, q], made));
                    }
                    continue;
                }
                // The next one is twice as wide. The middle of its face is a corner of this one, from which both see the
                // face in two triangles.
                let wide = self.parent(next).corner.map(|k| k + size);
                let first = corners.iter().position(|at| at[b] == wide[b] && at[c] == wide[c]).unwrap_or(0);
                let square: [Node; 4] = std::array::from_fn(|i| node(corners[(first + i) % 4]));
                // Only these two see the way across, so it can go where it is wished, and through a corner that was moved onto
                // an edge.
                let moved = |i: usize| usize::from(self.grid.is_moved(square[i]));
                let is_unwished = |i: usize| {
                    let (a, b) = (square[i], square[i + 2]);
                    self.changes.across.contains_key(&(a.min(b), a.max(b)))
                };
                let turn = match (is_unwished(0), is_unwished(1)) {
                    (true, false) => 1,
                    (false, true) => 0,
                    _ => usize::from(moved(1) + moved(3) > moved(0) + moved(2)),
                };
                let [p, q, r, s] = std::array::from_fn(|i| square[(turn + i) % 4]);
                for apex in [middle, node(wide)] {
                    self.keep([apex, p, q, r], made);
                    self.keep([apex, p, r, s], made);
                }
            }
        }
    }

    /// Goes around a face, side by side, and in two steps along a side that a smaller cell divides.
    fn around(&self, cell: Cell, corners: [[u32; 3]; 4], axis: usize, mut each: impl FnMut(Node, Node)) {
        for i in 0..4 {
            let (from, to) = (corners[i], corners[(i + 1) % 4]);
            let along = if i % 2 == 0 { (axis + 1) % 3 } else { (axis + 2) % 3 };
            let start = if from[along] < to[along] { from } else { to };
            if self.is_halved(Cell { corner: start, ..cell }, along) {
                let mut middle = start;
                middle[along] += cell.size(&self.grid) / 2;
                each(node(from), node(middle));
                each(node(middle), node(to));
            } else {
                each(node(from), node(to));
            }
        }
    }

    /// Whether one of the four cells around a side is halved. The side begins at the corner of `start`.
    fn is_halved(&self, start: Cell, along: usize) -> bool {
        let (size, end) = (start.size(&self.grid), self.grid.end());
        let (b, c) = ((along + 1) % 3, (along + 2) % 3);
        [(0, 0), (0, 1), (1, 0), (1, 1)].into_iter().any(|(i, j)| {
            let mut corner = start.corner;
            if corner[b] < i * size || corner[c] < j * size {
                return false;
            }
            corner[b] -= i * size;
            corner[c] -= j * size;
            corner[b] < end[b] && corner[c] < end[c] && self.is_split(Cell { corner, ..start })
        })
    }

    /// The first side between these corners that got a new place, as numbers of the corners, and the place. The order of the
    /// places decides, so two tetrahedra divide the face between them in the same way.
    fn divided(&self, corners: &[Node]) -> Option<(usize, usize, Node)> {
        if self.changes.sides.is_empty() {
            return None;
        }
        let mut first = None;
        for i in 0..corners.len() {
            for j in 0..i {
                let ends = (corners[i].min(corners[j]), corners[i].max(corners[j]));
                if let Some(&middle) = self.changes.sides.get(&ends)
                    && first.is_none_or(|(_, _, other)| middle < other)
                {
                    first = Some((i, j, middle));
                }
            }
        }
        first
    }

    /// Keeps a triangle on a side of the box, if a corner of it is in the material.
    fn keep_side(&self, triangle: [Node; 3], on: u8, made: &mut Pieces) {
        if let Some((i, j, middle)) = self.divided(&triangle) {
            for end in [i, j] {
                let mut half = triangle;
                half[end] = middle;
                self.keep_side(half, on, made);
            }
        } else if triangle.iter().any(|&node| self.grid.is_in(node)) {
            made.sides.push((triangle, on));
        }
    }

    /// Keeps a tetrahedron with corners on both sides, turned the right way.
    fn keep(&self, mut tet: [Node; 4], made: &mut Pieces) {
        if let Some((i, j, middle)) = self.divided(&tet) {
            for end in [i, j] {
                let mut half = tet;
                half[end] = middle;
                self.keep(half, made);
            }
            return;
        }
        let inside = tet.iter().filter(|&&node| self.grid.is_in(node)).count();
        if inside == 0 || inside == 4 {
            return;
        }
        let [a, b, c, d] = tet.map(|node| place(node).map(i64::from));
        let from = |p: [i64; 3]| [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
        let (b, c, d) = (from(b), from(c), from(d));
        let volume = b[0] * (c[1] * d[2] - c[2] * d[1]) - b[1] * (c[0] * d[2] - c[2] * d[0])
            + b[2] * (c[0] * d[1] - c[1] * d[0]);
        if volume < 0 {
            tet.swap(2, 3);
        }
        made.tets.push(tet);
    }
}
