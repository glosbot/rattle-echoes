// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A curve or a surface cut into cells, coarse to fine, each inside the hull of a few points. Cells are cut when
//! somebody asks for their halves, and kept, because most cells are compared with several of the other side.

use crate::spline::net::{Piece, bounds, grown};
use crate::spline::search::{cone, ways};
use crate::spline::surface::Pieces;
use crate::{Spline, SplineSurface};
use num::Vec3;

/// A cell whose normals turn less than this is cut across its longer way.
const FLAT: f64 = 2e-4;

pub struct Cell {
    pub low: Vec3,
    pub high: Vec3,
    /// The longest edge of the box.
    pub size: f64,
    /// `None` for a block of whole pieces, which has only a box.
    pub shape: Option<Shape>,
    halves: Option<[usize; 2]>,
    what: What,
}

pub struct Shape {
    pub hull: Vec<Vec3>,
    /// The middle normal of a surface, the middle direction of a curve, and the largest angle to it. `None` when they
    /// point too far apart to say.
    pub cone: Option<(Vec3, f64)>,
    /// Every normal of a surface is a sum of these with positive factors. Much narrower than the cone where the surface
    /// bends only one way.
    pub fan: Option<[Vec3; 4]>,
    /// How far it goes along u and along v, seen from corner to corner.
    pub edges: [Vec3; 2],
    /// Every direction of a curve is a sum of these with positive factors. Empty for a surface.
    pub ways: Vec<Vec3>,
    /// Cutting across u (or v) makes the cone narrower than cutting across the other one.
    along_u: bool,
}

#[derive(Clone)]
enum What {
    /// Pieces from `u.0` to `u.1` and from `v.0` to `v.1`.
    Block {
        u: (usize, usize),
        v: (usize, usize),
    },
    Piece(Piece),
}

enum Source {
    Curve(Vec<Piece>),
    Surface(Pieces),
}

pub struct Cells {
    source: Source,
    all: Vec<Cell>,
}

impl Cells {
    pub fn of_curve(curve: &Spline) -> Cells {
        let pieces = curve.pieces();
        let count = pieces.len();
        Cells::new(Source::Curve(pieces), count, 1)
    }

    pub fn of_surface(surface: &SplineSurface) -> Cells {
        let pieces = surface.pieces_net();
        let (nu, nv) = (pieces.spans_u.len(), pieces.spans_v.len());
        Cells::new(Source::Surface(pieces), nu, nv)
    }

    fn new(source: Source, nu: usize, nv: usize) -> Cells {
        let mut cells = Cells { source, all: Vec::new() };
        let first = cells.cell(What::Block { u: (0, nu), v: (0, nv) });
        cells.all.push(first);
        cells
    }

    /// Cell 0 is the whole.
    pub fn get(&self, cell: usize) -> &Cell {
        &self.all[cell]
    }

    /// First and last parameters: of a spline surface its own, of an exact arc nearly the angle.
    pub fn middle(&self, cell: usize) -> (f64, f64) {
        match &self.all[cell].what {
            What::Block { .. } => (0.0, 0.0),
            What::Piece(piece) => {
                let [a, b, c, d] = piece.window;
                ((a + b) * 0.5, (c + d) * 0.5)
            }
        }
    }

    pub fn window(&self, cell: usize) -> [f64; 4] {
        match &self.all[cell].what {
            What::Block { .. } => [0.0; 4],
            What::Piece(piece) => piece.window,
        }
    }

    pub fn halves(&mut self, cell: usize) -> [usize; 2] {
        if let Some(halves) = self.all[cell].halves {
            return halves;
        }
        let along_u = self.all[cell].shape.as_ref().is_none_or(|shape| shape.along_u);
        let parts = match self.all[cell].what.clone() {
            What::Block { u, v } => {
                if u.1 - u.0 >= v.1 - v.0 {
                    let middle = (u.0 + u.1) / 2;
                    [What::Block { u: (u.0, middle), v }, What::Block { u: (middle, u.1), v }]
                } else {
                    let middle = (v.0 + v.1) / 2;
                    [What::Block { u, v: (v.0, middle) }, What::Block { u, v: (middle, v.1) }]
                }
            }
            What::Piece(piece) => (if along_u { piece.halves_u() } else { piece.halves_v() }).map(What::Piece),
        };
        let halves = [self.all.len(), self.all.len() + 1];
        for part in parts {
            let part = self.cell(part);
            self.all.push(part);
        }
        self.all[cell].halves = Some(halves);
        halves
    }

    fn cell(&self, what: What) -> Cell {
        let what = match what {
            What::Block { u, v } if u.1 - u.0 == 1 && v.1 - v.0 == 1 => What::Piece(match &self.source {
                Source::Curve(pieces) => pieces[u.0].clone(),
                Source::Surface(pieces) => pieces.piece(u.0, v.0),
            }),
            what => what,
        };
        let (low, high, shape) = match &what {
            What::Block { u, v } => {
                let (low, high) = match &self.source {
                    Source::Curve(pieces) => pieces[u.0..u.1].iter().fold(bounds(&[]), |(low, high), piece| {
                        piece.net.iter().fold((low, high), |(low, high), q| grown(low, high, q.point()))
                    }),
                    Source::Surface(pieces) => pieces.bounds(*u, *v),
                };
                (low, high, None)
            }
            What::Piece(piece) => {
                let hull = piece.hull();
                let (low, high) = bounds(&hull);
                (low, high, Some(shape(piece, hull)))
            }
        };
        let edges = high - low;
        Cell { low, high, size: edges.x.max(edges.y).max(edges.z), shape, halves: None, what }
    }
}

fn shape(piece: &Piece, hull: Vec<Vec3>) -> Shape {
    let ways_u = ways(piece, true);
    let cone_u = cone(&ways_u);
    if piece.count_v == 1 {
        let edges = [hull[hull.len() - 1] - hull[0], Vec3::ZERO];
        return Shape { hull, cone: cone_u, fan: None, edges, ways: ways_u, along_u: true };
    }
    let ways_v = ways(piece, false);
    let cone_v = cone(&ways_v);
    let fan = match (cone_u, cone_v) {
        (Some((x, _)), Some((y, _))) => fan(x, y, &ways_u, &ways_v),
        _ => None,
    };
    // With u at most α from a and v at most β from b, u x v is at most 2 sin(α/2) + 2 sin(β/2) from a x b
    let cone = match (cone_u, cone_v) {
        (Some((a, alpha)), Some((b, beta))) => {
            let across = a.cross(b);
            let off = 2.0 * (alpha * 0.5).sin() + 2.0 * (beta * 0.5).sin();
            let sine = across.length();
            if off < sine { Some((across / sine, (off / sine).asin())) } else { None }
        }
        _ => None,
    };
    // How much the normal turns along u and along v, on a coarse grid of the points
    let (nu, nv) = (piece.count_u, piece.count_v);
    let at = |i: usize, j: usize| hull[i * nv + j];
    let row = |count: usize| [0, (count - 1) / 2, count - 1];
    let step = |i: usize, count: usize| {
        if i + 1 < count { (i, i + 1) } else { (i - 1, i) }
    };
    let mut normals = [[None; 3]; 3];
    for (k, i) in row(nu).into_iter().enumerate() {
        for (l, j) in row(nv).into_iter().enumerate() {
            let ((i0, i1), (j0, j1)) = (step(i, nu), step(j, nv));
            let (way_u, way_v) = (at(i1, j) - at(i0, j), at(i, j1) - at(i, j0));
            normals[k][l] = way_u.cross(way_v).unit();
        }
    }
    let turn = |a: Option<Vec3>, b: Option<Vec3>| match (a, b) {
        (Some(a), Some(b)) => (a - b).length(),
        // Where an edge shrinks to a point
        _ => 0.0,
    };
    let (mut turn_u, mut turn_v) = (0.0f64, 0.0f64);
    for k in 0..3 {
        for l in 0..3 {
            for m in 0..k.max(l) {
                if m < k {
                    turn_u = turn_u.max(turn(normals[k][l], normals[m][l]));
                }
                if m < l {
                    turn_v = turn_v.max(turn(normals[k][l], normals[k][m]));
                }
            }
        }
    }
    let (long_u, long_v) = piece.extent();
    let along_u = if turn_u.max(turn_v) < FLAT || long_u.max(long_v) > 50.0 * long_u.min(long_v) {
        long_u >= long_v
    } else {
        turn_u >= turn_v
    };
    let (a, b, c, d) = (at(0, 0), at(0, nv - 1), at(nu - 1, 0), at(nu - 1, nv - 1));
    Shape { hull, cone, fan, edges: [c + d - a - b, b + d - a - c], ways: Vec::new(), along_u }
}

/// Four directions that enclose the normals of a piece that runs along `ways_u` and `ways_v`, around x and y.
fn fan(x: Vec3, y: Vec3, ways_u: &[Vec3], ways_v: &[Vec3]) -> Option<[Vec3; 4]> {
    let up = x.cross(y);
    let square = up.dot(up);
    let up = up.unit()?;
    // Each way as x (or y) plus a little of the other and a little up: the smallest and largest of both
    let spread = |ways: &[Vec3], own: Vec3, other: Vec3, sign: f64| {
        let longest = ways.iter().map(|way| way.length()).fold(0.0, f64::max);
        let mut range = [f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY];
        for way in ways.iter().filter(|way| way.length() > 1e-10 * longest) {
            let along = way.cross(other).dot(up) * sign * square.sqrt();
            if along <= 1e-6 * way.length() * square {
                return None;
            }
            let aside = own.cross(*way).dot(up) * sign * square.sqrt() / along;
            let rise = way.dot(up) * square / along;
            range = [range[0].min(aside), range[1].max(aside), range[2].min(rise), range[3].max(rise)];
        }
        Some(range)
    };
    let (range_u, range_v) = (spread(ways_u, x, y, 1.0)?, spread(ways_v, y, x, -1.0)?);
    let (e1, e2) = (x, up.cross(x));
    let mut slopes = [f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY];
    for i in 0..16 {
        let pick = |range: &[f64; 4], bit: usize| (range[i >> bit & 1], range[2 + (i >> (bit + 1) & 1)]);
        let ((aside_u, rise_u), (aside_v, rise_v)) = (pick(&range_u, 0), pick(&range_v, 2));
        let normal = (x + y * aside_u + up * rise_u).cross(y + x * aside_v + up * rise_v);
        let high = normal.dot(up);
        if high <= 1e-6 {
            return None;
        }
        let (s, t) = (normal.dot(e1) / high, normal.dot(e2) / high);
        slopes = [slopes[0].min(s), slopes[1].max(s), slopes[2].min(t), slopes[3].max(t)];
    }
    let corner = |s: f64, t: f64| up + e1 * s + e2 * t;
    let [a, b, c, d] = slopes;
    Some([corner(a, c), corner(b, c), corner(b, d), corner(a, d)])
}

/// Can no normal of one fan have the direction of one of the other? Then two surfaces with these normals cross in one
/// line at most, which runs along the direction that is given: in every plane across it the slopes of both surfaces
/// are different everywhere.
pub fn fans_apart(a: &[Vec3; 4], b: &[Vec3; 4]) -> Option<Vec3> {
    let middle = |fan: &[Vec3; 4]| (fan[0] + fan[1] + fan[2] + fan[3]).unit();
    let (up_a, up_b) = (middle(a)?, middle(b)?);
    let sign = if up_a.dot(up_b) < 0.0 { -1.0 } else { 1.0 };
    let up = (up_a + up_b * sign).unit()?;
    let flat = |fan: &[Vec3; 4], sign: f64| {
        let mut result = [Vec3::ZERO; 4];
        for (flat, &normal) in result.iter_mut().zip(fan) {
            let high = normal.dot(up) * sign;
            if high <= 1e-3 * normal.length() {
                return None;
            }
            *flat = normal * (sign / high) - up;
        }
        Some(result)
    };
    let (a, b) = (flat(a, 1.0)?, flat(b, sign)?);
    let center = |fan: &[Vec3; 4]| (fan[0] + fan[1] + fan[2] + fan[3]) * 0.25;
    let ways = [
        center(&b) - center(&a),
        up.cross(a[1] - a[0]),
        up.cross(a[2] - a[1]),
        up.cross(b[1] - b[0]),
        up.cross(b[2] - b[1]),
    ];
    let mut best = (1e-9, None);
    for way in ways.into_iter().filter_map(|way| way.unit()) {
        let extent = |fan: &[Vec3; 4]| {
            fan.iter()
                .map(|p| p.dot(way))
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), t| (low.min(t), high.max(t)))
        };
        let (one, two) = (extent(&a), extent(&b));
        let gap = (two.0 - one.1).max(one.0 - two.1);
        if gap > best.0 {
            best = (gap, Some(up.cross(way)));
        }
    }
    best.1
}

/// Does a curve with these ways go through a surface with these normals to one side only, nowhere at a smaller sine than
/// `least`? Then it meets it once at most.
pub fn goes_through(ways: &[Vec3], fan: &[Vec3; 4], least: f64) -> bool {
    let longest = ways.iter().map(|way| way.length()).fold(0.0, f64::max);
    let mut signs = [false; 2];
    for way in ways.iter().filter(|way| way.length() > 1e-10 * longest) {
        for normal in fan {
            let rise = way.dot(*normal) / (way.length() * normal.length());
            if rise.abs() <= least {
                return false;
            }
            signs[(rise > 0.0) as usize] = true;
        }
    }
    signs[0] != signs[1]
}

/// Are the boxes more than `margin` apart?
pub fn boxes_apart(a: &Cell, b: &Cell, margin: f64) -> bool {
    a.low.x > b.high.x + margin
        || b.low.x > a.high.x + margin
        || a.low.y > b.high.y + margin
        || b.low.y > a.high.y + margin
        || a.low.z > b.high.z + margin
        || b.low.z > a.high.z + margin
}

/// Does a gap of more than `margin` lie between two hulls, seen along one of the directions?
pub fn hulls_apart(a: &Shape, b: &Shape, directions: &[Vec3], margin: f64) -> bool {
    directions.iter().any(|&direction| {
        let extent = |shape: &Shape| {
            shape.hull.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), p| {
                let along = p.dot(direction);
                (along.min(low), along.max(high))
            })
        };
        let ((a_low, a_high), (b_low, b_high)) = (extent(a), extent(b));
        a_low > b_high + margin || b_low > a_high + margin
    })
}

pub fn holds(cell: &Cell, p: Vec3, margin: f64) -> bool {
    crate::spline::net::outside(cell.low, cell.high, p) <= margin
}
