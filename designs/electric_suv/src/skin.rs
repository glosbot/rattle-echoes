// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Panels cut out of the forms of `form`.
//!
//! A panel is a net of rays from inside to a form: where they meet it lies its outer face, a little deeper its inner
//! face, each a spline surface of its own.

pub use crate::form::{Form, belt, body, cabin, ease, flank, roof, screen, soft};
use echoes_kernel::{
    Body, Error, Result, Shapes, Vec3,
    curve::{Ends, Segment, Way},
    file::faces::Piece,
    surface::{
        SplineSurface,
        patches::{Pairing, ruled},
        stitch_pieces,
    },
};
use std::f64::consts::FRAC_PI_2;

/// A ray from a place inside.
#[derive(Clone, Copy, Debug)]
pub struct Ray {
    /// Where it begins.
    pub from: Vec3,
    /// Where it goes.
    pub way: Vec3,
}

/// A short way to write a ray.
pub fn ray(from: Vec3, way: Vec3) -> Ray {
    Ray { from, way }
}

/// Where a ray meets the form pushed out by `level`.
pub fn meet(form: Form, ray: &Ray, level: f64) -> Result<Vec3> {
    let way = ray.way.unit().ok_or_else(|| Error::argument("a ray without a direction"))?;
    let place = |t: f64| ray.from + way * t;
    if !ray.from.is_finite() {
        return Err(Error::argument("a ray without a beginning: the one that gives its place missed the form"));
    }
    let (mut near, mut far) = (0.0, 25.0);
    if form(ray.from) > level {
        return Err(Error::argument(format!("a ray begins outside of the form at {:?}", ray.from)));
    }
    while form(place(far)) < level {
        near = far;
        far += 25.0;
        if far > 4_000.0 {
            return Err(Error::argument(format!("a ray from {:?} never leaves the form", ray.from)));
        }
    }
    for _ in 0..60 {
        let middle = (near + far) / 2.0;
        if form(place(middle)) < level { near = middle } else { far = middle }
    }
    Ok(place((near + far) / 2.0))
}

/// The direction square to a form at a place on it, looking out.
pub fn square_to(form: Form, place: Vec3) -> Vec3 {
    let slope = |way: Vec3| form(place + way * 0.1) - form(place - way * 0.1);
    Vec3::new(slope(Vec3::X), slope(Vec3::Y), slope(Vec3::Z)).unit().unwrap_or(Vec3::Z)
}

/// A net of rays: `u` and `v` run from 0 to 1.
pub type Net<'a> = &'a dyn Fn(f64, f64) -> Ray;

/// So many rays along a direction of a net look at the form before its rows are chosen, on so many lines side by side.
const LOOKS: (usize, usize) = (121, 7);
/// The most that a net may turn from one row to the next, as an angle.
const TURN: f64 = 0.08;
/// The space between two rows grows by no more than this part of the way.
const GROW: f64 = 0.4;
/// The space between the first two rows and between the last two, as a part of the whole way. The slope at the end of a
/// surface comes from a polynomial through the points next to it: over wide steps that polynomial swings out.
const END: f64 = 0.012;

/// What the looks found along one direction of a net: the mean way from each to the next, and the most that it turns there.
struct Course {
    ways: Vec<f64>,
    turns: Vec<f64>,
}

fn course(form: Form, level: Level, rays: Net, across: bool) -> Result<Course> {
    let (looks, lines) = LOOKS;
    let part = |i: usize, count: usize| i as f64 / (count - 1) as f64;
    let mut points = Vec::with_capacity(looks * lines);
    for i in 0..looks {
        for j in 0..lines {
            let (long, wide) = (part(i, looks), part(j, lines));
            let (u, v) = if across { (wide, long) } else { (long, wide) };
            points.push(meet(form, &rays(u, v), level(u, v))?);
        }
    }
    let step = |i: usize, j: usize| points[(i + 1) * lines + j] - points[i * lines + j];
    let ways = (0..looks - 1).map(|i| (0..lines).map(|j| step(i, j).length()).sum::<f64>() / lines as f64);
    let turn = |i: usize, j: usize| {
        let (one, two) = (step(i, j), step((i + 1).min(looks - 2), j));
        one.cross(two).length().atan2(one.dot(two))
    };
    let turns = (0..looks - 1).map(|i| (0..lines).map(|j| turn(i, j)).fold(0.0, f64::max));
    Ok(Course { ways: ways.collect(), turns: turns.collect() })
}

/// The rows of a net in one direction: their places in the net, and the way to each as a part of the whole way.
#[derive(Debug)]
pub struct Rows {
    /// Values of `u` or `v`.
    pub at: Vec<f64>,
    /// How far each is along the surface, from 0 to 1.
    pub way: Vec<f64>,
    /// The length of the whole way.
    pub length: f64,
}

/// The rows of all sections of an axis in one line, and the places on its way where sections begin and end. One spline
/// goes through all of them, so that its parts agree in direction and bend where they meet.
fn joined(sections: &[(f64, f64)], rows: &[Rows]) -> (Rows, Vec<f64>) {
    let whole: f64 = rows.iter().map(|part| part.length).sum();
    let mut all = Rows { at: vec![0.0], way: vec![0.0], length: whole };
    let (mut borders, mut before) = (vec![0.0], 0.0);
    for ((from, wide), part) in sections.iter().zip(rows) {
        for (at, way) in part.at.iter().zip(&part.way).skip(1) {
            all.at.push(from + wide * at);
            all.way.push((before + part.length * way) / whole);
        }
        before += part.length;
        borders.extend(all.way.last());
    }
    (all, borders)
}

/// The rows of a net in one direction: close where the form bends, wide where it is calm, and nowhere a sudden change.
/// `ends` says on which sides the whole surface ends.
fn spread(courses: &[Course], ends: [bool; 2]) -> Rows {
    let looks = LOOKS.0;
    let ways: Vec<f64> =
        (0..looks - 1).map(|i| courses.iter().map(|course| course.ways[i]).sum::<f64>().max(1e-9)).collect();
    let whole: f64 = ways.iter().sum();
    let turn = |i: usize| courses.iter().map(|course| course.turns[i]).fold(1e-9, f64::max);
    let mut room: Vec<f64> =
        (0..looks - 1).map(|i| (TURN * ways[i] / turn(i)).clamp(whole / 300.0, whole / 36.0)).collect();
    let last = room.len() - 1;
    for (i, _) in [0, last].into_iter().zip(ends).filter(|(_, is_end)| *is_end) {
        room[i] = room[i].min(END * whole);
    }
    for i in 1..room.len() {
        room[i] = room[i].min(room[i - 1] + GROW * ways[i]);
    }
    for i in (1..room.len()).rev() {
        room[i - 1] = room[i - 1].min(room[i] + GROW * ways[i - 1]);
    }
    let steps: Vec<f64> = ways.iter().zip(&room).map(|(way, room)| way / room).collect();
    let sum: f64 = steps.iter().sum();
    let count = sum.ceil().max(4.0) as usize;
    let mut found = Rows { at: vec![0.0], way: vec![0.0], length: whole / courses.len() as f64 };
    let (mut passed, mut walked, mut i) = (0.0, 0.0, 0);
    for k in 1..count {
        let wanted = sum * k as f64 / count as f64;
        while passed + steps[i] < wanted {
            passed += steps[i];
            walked += ways[i];
            i += 1;
        }
        let part = (wanted - passed) / steps[i];
        found.at.push((i as f64 + part) / (looks - 1) as f64);
        found.way.push((walked + part * ways[i]) / whole);
    }
    found.at.push(1.0);
    found.way.push(1.0);
    found
}

/// The spline surface through the places where the rows of a net of rays meet a form. `level` says how far outside of
/// the form.
pub fn sheet(form: Form, (us, vs): (&Rows, &Rows), level: Level, rays: Net) -> Result<SplineSurface> {
    let mut points = Vec::with_capacity(us.at.len() * vs.at.len());
    for u in &us.at {
        for v in &vs.at {
            points.push(meet(form, &rays(*u, *v), level(*u, *v))?);
        }
    }
    let way = |rows: &Rows| Way { places: rows.way.clone(), ends: Ends::Open };
    SplineSurface::through_grid(&points, &way(us), &way(vs)).map_err(Error::broken)
}

/// How far outside of the form a place of a net lies.
pub type Level<'a> = &'a dyn Fn(f64, f64) -> f64;

/// Where a net bends: values of `u`, and values of `v`.
pub type Bends<'a> = (&'a [f64], &'a [f64]);

/// A net as a part of a quilt. `axes` are the numbers of the rows across its `u` and its `v`: cells with the same
/// number have the same rows, so their edges fit where they meet.
pub struct Cell<'a> {
    /// The rays of the cell.
    pub rays: Net<'a>,
    /// Which rows it has along `u` and along `v`.
    pub axes: (usize, usize),
    /// At which borders another cell goes on smoothly: at the first and the last `u`, at the first and the last `v`.
    /// There the rays have to go on, too: the surface is made a little larger and then cut, for the bend at the end of
    /// a spline is the least certain thing about it.
    pub goes_on: [bool; 4],
}

/// Rows with three more before the first and after the last one, where the net goes on.
fn beyond(rows: &Rows, goes_on: [bool; 2]) -> Rows {
    let more = |of: &[f64]| {
        let last = of.len() - 1;
        let before = (1..=3).rev().filter(|_| goes_on[0]).map(|k| of[0] - f64::from(k) * (of[1] - of[0]));
        let after = (1..=3).filter(|_| goes_on[1]).map(|k| of[last] + f64::from(k) * (of[last] - of[last - 1]));
        before.chain(of.iter().copied()).chain(after).collect()
    };
    Rows { at: more(&rows.at), way: more(&rows.way), length: rows.length }
}

/// The pieces of the way from 0 to 1 between some places: where each begins, and how long it is.
fn parts(places: &[f64]) -> Vec<(f64, f64)> {
    let mut ends = vec![0.0];
    ends.extend_from_slice(places);
    ends.push(1.0);
    ends.windows(2).map(|pair| (pair[0], pair[1] - pair[0])).collect()
}

/// The solid between two levels of a form, over one net or over several that meet at their edges. `bends` are the places
/// on each axis where its nets bend: there the solid is made of several surfaces.
pub fn quilt(
    shapes: &mut Shapes,
    form: Form,
    levels: (Level, Level),
    bends: &[&[f64]],
    cells: &[Cell],
) -> Result<Body> {
    let sections: Vec<Vec<(f64, f64)>> = bends.iter().map(|places| parts(places)).collect();
    let mut courses: Vec<Vec<Vec<Course>>> =
        sections.iter().map(|axis| axis.iter().map(|_| Vec::new()).collect()).collect();
    for Cell { rays, axes: (a, b), .. } in cells {
        for (i, column) in sections[*a].iter().enumerate() {
            for (j, row) in sections[*b].iter().enumerate() {
                let place = |u: f64, v: f64| (column.0 + column.1 * u, row.0 + row.1 * v);
                let local = |u: f64, v: f64| rays(place(u, v).0, place(u, v).1);
                let level = |u: f64, v: f64| levels.0(place(u, v).0, place(u, v).1);
                courses[*a][i].push(course(form, &level, &local, false)?);
                courses[*b][j].push(course(form, &level, &local, true)?);
            }
        }
    }
    let rows = courses.iter().map(|axis| {
        let last = axis.len() - 1;
        axis.iter().enumerate().map(|(i, found)| spread(found, [i == 0, i == last])).collect()
    });
    let rows: Vec<Vec<Rows>> = rows.collect();
    let lines: Vec<(Rows, Vec<f64>)> = sections.iter().zip(&rows).map(|(axis, rows)| joined(axis, rows)).collect();
    let mut faces = Vec::new();
    let mut rims: Vec<Segment> = Vec::new();
    for level in [levels.0, levels.1] {
        for Cell { rays, axes: (a, b), goes_on: [first, last, low, high] } in cells {
            let ((us, columns), (vs, rows)) = (&lines[*a], &lines[*b]);
            let (us, vs) = (beyond(us, [*first, *last]), beyond(vs, [*low, *high]));
            let whole = sheet(form, (&us, &vs), level, rays)?;
            for column in columns.windows(2) {
                for row in rows.windows(2) {
                    let face = Piece::whole(whole.piece((column[0], column[1]), (row[0], row[1])))?;
                    rims.extend(face.borders.iter().flatten().cloned());
                    faces.push(face);
                }
            }
        }
    }
    let half = rims.len() / 2;
    let middles: Vec<Vec3> = rims.iter().map(|rim| rim.curve.point((rim.start + rim.end) / 2.0)).collect();
    let open = |i: usize| (0..half).filter(|k| *k != i).all(|k| (middles[k] - middles[i]).length() > 1e-3);
    for i in (0..half).filter(|i| open(*i)) {
        faces.push(Piece::whole(ruled(&rims[i], &rims[half + i], Pairing::Parameter)?)?);
    }
    let sewn = stitch_pieces(shapes, &faces, 1e-5, true)?;
    let (count, closed) = (sewn.bodies.len(), sewn.bodies.iter().all(|body| body.solid));
    match sewn.bodies.into_iter().next() {
        Some(body) if count == 1 && closed && sewn.free.is_empty() => Ok(body),
        _ => Err(Error::broken(format!(
            "{} surfaces make {count} pieces with {} free edges instead of one closed solid",
            faces.len(),
            sewn.free.len()
        ))),
    }
}

/// The solid between two levels of a form over one net.
pub fn shell(shapes: &mut Shapes, form: Form, levels: (Level, Level), bends: Bends, rays: Net) -> Result<Body> {
    quilt(shapes, form, levels, &[bends.0, bends.1], &[Cell { rays, axes: (0, 1), goes_on: [false; 4] }])
}

/// A panel like the lid of a box: a field in the middle, whose rays go up from `base`, and rims, whose rays turn over to
/// the outside. `rims` says on which sides: towards the left, the right, the front and the rear, which are the ends of
/// `u` and of `v`. The round edge of the lid runs along the rims, also around its corners.
pub fn lid(
    shapes: &mut Shapes,
    form: Form,
    levels: (f64, f64),
    base: &dyn Fn(f64, f64) -> Vec3,
    rims: [bool; 4],
) -> Result<Body> {
    // A rim leaves the field the way its rows go, so that the net has no corner where they meet
    let out_of = |side: usize, along: f64| {
        let far = (side % 2) as f64;
        let near = (far - 0.001).abs();
        let way = if side < 2 { base(far, along) - base(near, along) } else { base(along, far) - base(along, near) };
        way / way.length()
    };
    let turned = |side: usize, along: f64, inward: f64| {
        let near = if side < 2 { [2, 3] } else { [0, 1] };
        let pull = |k: usize, close: f64| {
            out_of(near[k], (side % 2) as f64) * if rims[near[k]] { close.powi(16) } else { 0.0 }
        };
        let out = out_of(side, along) + pull(0, 1.0 - along) + pull(1, along);
        let out = out / out.length();
        let far = (side % 2) as f64;
        let from = if side < 2 { base(far, along) } else { base(along, far) };
        let angle = (1.0 - inward) * FRAC_PI_2;
        ray(from + out * (40.0 * (1.0 - inward).powi(2)), out * angle.sin() + Vec3::Z * angle.cos())
    };
    let field = |u: f64, v: f64| ray(base(u, v), Vec3::Z);
    let left = |u: f64, v: f64| turned(0, v, u);
    let right = |u: f64, v: f64| turned(1, v, u);
    let front = |u: f64, v: f64| turned(2, u, v);
    let rear = |u: f64, v: f64| turned(3, u, v);
    let sides: [(Net, (usize, usize)); 4] = [(&left, (2, 1)), (&right, (2, 1)), (&front, (0, 2)), (&rear, (0, 2))];
    let mut cells = vec![Cell { rays: &field, axes: (0, 1), goes_on: rims }];
    for (side, (rays, axes)) in sides.into_iter().enumerate().filter(|(side, _)| rims[*side]) {
        // A rim goes on in the field, and around the corners in the rims beside it
        let goes_on = if side < 2 { [false, true, rims[2], rims[3]] } else { [rims[0], rims[1], false, true] };
        cells.push(Cell { rays, axes, goes_on });
    }
    quilt(shapes, form, (&|_, _| levels.0, &|_, _| levels.1), &[&[], &[], &[]], &cells)
}

/// A panel: `levels` are those of its outer and its inner face, `bends` the values of `v` where its net bends.
pub fn panel(shapes: &mut Shapes, form: Form, levels: (f64, f64), bends: &[f64], rays: Net) -> Result<Body> {
    shell(shapes, form, (&|_, _| levels.0, &|_, _| levels.1), (&[], bends), rays)
}

/// Where a ray of a net meets a form, for the next ray that begins there. If it misses, that place is no number, and
/// `meet` refuses the next ray. Outside of nets `meet` says at once what is wrong.
pub fn surface(form: Form, ray: &Ray) -> Vec3 {
    meet(form, ray, 0.0).unwrap_or(Vec3::new(f64::NAN, f64::NAN, f64::NAN))
}

/// The place in the middle of a net that is turned over at its ends, from 0 to 1, and the angle by which it is turned
/// there: a quarter of a circle back at `t` = 0, and as much ahead at 1. The turns take `first` and `last` of the net.
pub fn dome(t: f64, first: f64, last: f64) -> (f64, f64) {
    if t < first {
        (0.0, -(1.0 - t / first) * FRAC_PI_2)
    } else if t > 1.0 - last {
        (1.0, (t - 1.0 + last) / last * FRAC_PI_2)
    } else {
        ((t - first) / (1.0 - first - last), 0.0)
    }
}

/// One end of the car, front or rear.
#[derive(Clone, Copy, Debug)]
pub struct End {
    /// The direction along the car in which it looks.
    pub ahead: f64,
    /// Horizontal rays from here go to the side, to the corner and ahead.
    pub corner: (f64, f64),
    /// Rays straight ahead begin at this place along the car.
    pub start: f64,
}

/// The front of the car.
pub const FACE: End = End { ahead: -1.0, corner: (-600.0, 640.0), start: -600.0 };
/// The rear of the car.
pub const BACK: End = End { ahead: 1.0, corner: (3_900.0, 640.0), start: 3_800.0 };

impl End {
    /// Horizontal rays from a place `reach` along the right side around the end to the same place on the left side.
    pub fn around(&self, reach: f64, u: f64, z: f64) -> Ray {
        let (corner, half) = self.corner;
        let (side, turn) = (((corner - reach) * self.ahead).max(1.0), 440.0);
        let hand = if u < 0.5 { 1.0 } else { -1.0 };
        let s = (1.0 - (1.0 - 2.0 * u).abs()) * (side + turn + half);
        let (x, y, angle) = if s < side {
            (reach + (corner - reach) * s / side, half, 0.0)
        } else if s < side + turn {
            (corner, half, (s - side) / turn * FRAC_PI_2)
        } else {
            (corner, side + turn + half - s, FRAC_PI_2)
        };
        ray(Vec3::new(x, hand * y, z), Vec3::new(self.ahead * angle.sin(), hand * angle.cos(), 0.0))
    }

    /// Rays straight ahead from a place in the middle.
    pub fn straight(&self, y: f64, z: f64) -> Ray {
        ray(Vec3::new(self.start, y, z), Vec3::new(self.ahead, 0.0, 0.0))
    }
}

/// How a panel is turned in at an edge: the height at which the turn begins, and how far it reaches inward. No reach is
/// no turn.
pub type Turn = (f64, f64);

/// Rays of a panel whose lower and upper edges are turned in: `out` is the horizontal ray for `u` at a height, `turns`
/// are those of the two edges at the place of the panel at the height `middle`, which has to lie on it.
pub fn folded(
    form: Form,
    middle: f64,
    out: impl Fn(f64, f64) -> Ray,
    turns: impl Fn(Vec3) -> (Turn, Turn),
) -> impl Fn(f64, f64) -> Ray {
    move |u, v| {
        let ((low, below), (high, above)) = turns(surface(form, &out(u, middle)));
        let part = |reach: f64| if reach > 0.0 { 0.2 } else { 0.0 };
        let (place, angle) = dome(v, part(below), part(above));
        let flat = out(u, low + (high - low) * place);
        if angle == 0.0 {
            return flat;
        }
        let reach = if angle < 0.0 { below } else { above };
        ray(surface(form, &flat) - flat.way * reach, flat.way * angle.cos() + Vec3::Z * angle.sin())
    }
}
