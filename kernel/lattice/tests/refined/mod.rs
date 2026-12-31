// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Measures the true body behind a mesh: its triangles are divided, and all corners put onto the surfaces that they stand
//! for. The error falls with the square of the size of the triangles, so three sizes lead to the value without any.

use crate::judged::{self, Case, Ours};
use body::measure::inertia;
use body::{Body, Mesh};
use lattice::Lattice;
use num::{Result, Vec3};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

/// So many cases are compared at the same time.
const AT_ONCE: usize = 4;

/// One smooth part of the surface, as a function.
pub type Piece = Box<dyn Fn(Vec3) -> f64 + Send + Sync>;

fn slope(f: &dyn Fn(Vec3) -> f64, p: Vec3) -> Vec3 {
    let h = 1e-6 * (1.0 + p.length()).sqrt();
    let along = |axis: Vec3| (f(p + axis * h) - f(p - axis * h)) / (2.0 * h);
    Vec3::new(along(Vec3::X), along(Vec3::Y), along(Vec3::Z))
}

/// The place near p on all these pieces.
fn seated(pieces: &[Piece], on: &[usize], mut p: Vec3) -> Vec3 {
    // Where two of them nearly touch, their common line can be far to the side: there the outer one of bars that are joined
    // is the surface.
    let slopes: Vec<Vec3> = on.iter().map(|&i| slope(&pieces[i], p)).collect();
    let touch = (0..on.len()).any(|a| (0..a).any(|b| slopes[a].dot(slopes[b]) > 0.99));
    let outer = on.iter().copied().min_by(|&a, &b| pieces[a](p).total_cmp(&pieces[b](p)));
    let outer = outer.map(|i| [i]);
    let on = if let (true, Some(outer)) = (touch, &outer) { outer } else { on };
    for _ in 0..200 {
        let mut most = 0.0_f64;
        for &i in on {
            let (far, slope) = (pieces[i](p), slope(&pieces[i], p));
            p = p - slope * (far / slope.dot(slope));
            most = most.max(far.abs());
        }
        if most < 1e-11 {
            break;
        }
    }
    p
}

/// One value for each number, on all cores, in their order.
fn each<T: Send>(count: usize, make: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let part = count.div_ceil(4).max(1);
    std::thread::scope(|scope| {
        let make = &make;
        let run = |k: usize| scope.spawn(move || (k * part..count.min((k + 1) * part)).map(make).collect::<Vec<T>>());
        let all: Vec<_> = (0..count.div_ceil(part)).map(run).collect();
        all.into_iter().flat_map(|thread| thread.join().unwrap()).collect()
    })
}

fn side(a: u32, b: u32) -> [u32; 2] {
    [a.min(b), a.max(b)]
}

struct Fine {
    points: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
    /// The piece of each triangle.
    of: Vec<usize>,
}

impl Fine {
    /// The sides of the triangles, sorted, and the pieces at each of them: those of side `i` begin at `start[i]`.
    fn sides(&self) -> (Vec<[u32; 2]>, Vec<usize>, Vec<usize>) {
        let mut all: Vec<([u32; 2], usize)> = Vec::with_capacity(3 * self.triangles.len());
        for (t, &piece) in self.triangles.iter().zip(&self.of) {
            all.extend((0..3).map(|k| (side(t[k], t[(k + 1) % 3]), piece)));
        }
        all.sort_unstable();
        all.dedup();
        let (mut sides, mut start) = (Vec::new(), Vec::new());
        for (i, (own, _)) in all.iter().enumerate() {
            if sides.last() != Some(own) {
                sides.push(*own);
                start.push(i);
            }
        }
        start.push(all.len());
        (sides, start, all.into_iter().map(|(_, piece)| piece).collect())
    }

    fn quartered(&self, pieces: &[Piece]) -> Fine {
        let (sides, start, on) = self.sides();
        let first = self.points.len() as u32;
        let mut points = self.points.clone();
        points.extend(each(sides.len(), |i| {
            let [a, b] = sides[i].map(|corner| self.points[corner as usize]);
            seated(pieces, &on[start[i]..start[i + 1]], (a + b) * 0.5)
        }));
        let middle = |a: u32, b: u32| first + sides.binary_search(&side(a, b)).unwrap() as u32;
        let new = each(self.triangles.len(), |i| {
            let [a, b, c] = self.triangles[i];
            let [d, e, f] = [middle(a, b), middle(b, c), middle(c, a)];
            [[a, d, f], [d, b, e], [f, e, c], [d, e, f]]
        });
        let of = self.of.iter().flat_map(|&piece| [piece; 4]).collect();
        Fine { points, triangles: new.concat(), of }
    }

    /// Volume, area, centre and inertia in one row.
    ///
    /// A corner that goes onto an edge can turn a small triangle beside it over. It then lies twice on its piece, so its
    /// area counts with a sign, as its volume does by itself.
    fn sizes(&self, pieces: &[Piece]) -> Vec<f64> {
        let surfaces = vec![0; self.triangles.len()];
        let mesh = Mesh { points: self.points.clone(), triangles: self.triangles.clone(), surfaces };
        // Near the origin, for the digits of a body far away
        let home = self.points[0];
        let (mut volume, mut area, mut first) = (0.0, 0.0, Vec3::ZERO);
        // Volume, signed area and first moment of each triangle
        let parts = each(self.triangles.len(), |i| {
            let [a, b, c] = self.triangles[i].map(|k| self.points[k as usize] - home);
            let (part, across) = (a.dot(b.cross(c)) / 6.0, (b - a).cross(c - a));
            let out = slope(&pieces[self.of[i]], home + (a + b + c) * (1.0 / 3.0));
            let own = if across.dot(out) < 0.0 { -across.length() / 2.0 } else { across.length() / 2.0 };
            (part, own, (a + b + c) * (part / 4.0))
        });
        for (part, own, moment) in parts {
            (volume, area, first) = (volume + part, area + own, first + moment);
        }
        let centre = home + first * (1.0 / volume);
        let i = inertia(&Body { mesh, solid: true }).unwrap();
        vec![volume, area, centre.x, centre.y, centre.z, i.xx, i.yy, i.zz, i.xy, i.yz, i.zx]
    }
}

/// What the judges measure, but for faces and edges. `whole` is the function of the body, below 0 inside, and
/// `limit` how far the mesh may be from its surface, as the function that made it promises.
pub fn refined(mesh: &Lattice, pieces: &[Piece], whole: impl Fn(Vec3) -> f64 + 'static, limit: f64) -> Ours {
    mesh.check().unwrap();
    // The mesh itself keeps its promise, at its corners and in the middle of each triangle.
    let corners = |t: &[u32; 3]| t.map(|k| mesh.points[k as usize]);
    let middle = |t: &[u32; 3]| corners(t).into_iter().fold(Vec3::ZERO, |sum, p| sum + p * (1.0 / 3.0));
    let far = mesh.points.iter().copied().chain(mesh.triangles.iter().map(middle));
    let far = far.map(|p| whole(p).abs()).fold(0.0, f64::max);
    assert!(far <= 1.01 * limit, "the mesh is {far} from the surface, allowed is {limit}");
    let of = each(mesh.triangles.len(), |i| {
        let t = &mesh.triangles[i];
        let ([a, b, c], p) = (corners(t), middle(t));
        let normal = (b - a).cross(c - a).unit().unwrap_or(Vec3::ZERO);
        let near = |i: &usize| pieces[*i](p).abs();
        let close: Vec<usize> = (0..pieces.len()).filter(|i| near(i) <= 4.0 * limit).collect();
        let same = |i: &usize| slope(&pieces[*i], p).dot(normal);
        let fits: Vec<usize> = close.iter().copied().filter(|i| same(i) > 0.7).collect();
        let among = if fits.is_empty() { &close } else { &fits };
        among.iter().copied().min_by(|a, b| near(a).total_cmp(&near(b))).expect("a triangle far from every piece")
    });
    let mut fine = Fine { of, points: mesh.points.clone(), triangles: mesh.triangles.clone() };
    let mut on: Vec<Vec<usize>> = vec![Vec::new(); fine.points.len()];
    for (t, &piece) in fine.triangles.iter().zip(&fine.of) {
        for &k in t {
            if !on[k as usize].contains(&piece) {
                on[k as usize].push(piece);
            }
        }
    }
    fine.points = each(fine.points.len(), |i| seated(pieces, &on[i], fine.points[i]));
    let sizes = {
        let zero = fine.sizes(pieces);
        let one = fine.quartered(pieces);
        let two = one.quartered(pieces);
        let (first, second) = (one.sizes(pieces), two.sizes(pieces));
        let better = |a: &[f64], b: &[f64], n: f64| -> Vec<f64> {
            a.iter().zip(b).map(|(a, b)| (n * b - a) / (n - 1.0)).collect()
        };
        better(&better(&zero, &first, 4.0), &better(&first, &second, 4.0), 16.0)
    };
    // The box: from the outermost corner along the surface as far as it goes.
    // A corner just beside a third surface can have gone through it on the way onto two others: it is no place of the body.
    let there: Vec<usize> = (0..fine.points.len()).filter(|&k| whole(fine.points[k]).abs() < 1e-7).collect();
    let outermost = |way: Vec3| {
        let k = there.iter().copied().max_by(|a, b| fine.points[*a].dot(way).total_cmp(&fine.points[*b].dot(way)));
        let k = k.unwrap();
        let (mut p, mut step) = (fine.points[k], 0.2);
        while step > 1e-7 {
            let up = slope(&pieces[on[k][0]], p);
            let next = seated(pieces, &on[k], p + (way - up * way.dot(up)) * step);
            if next.dot(way) > p.dot(way) && whole(next).abs() < 1e-7 { p = next } else { step /= 2.0 }
        }
        p.dot(way)
    };
    let [x, y, z] = [Vec3::X, Vec3::Y, Vec3::Z];
    let low = [x, y, z].map(|way| -outermost(way * -1.0));
    let shells = shells(mesh);
    let count = |is_room: bool| shells.iter().filter(|shell| (shell.0 < 0.0) == is_room).count();
    Ours {
        values: vec![
            ("volume".into(), vec![sizes[0]]),
            ("area".into(), vec![sizes[1]]),
            ("centre".into(), sizes[2..5].to_vec()),
            ("inertia".into(), sizes[5..].to_vec()),
            ("box".into(), [low, [x, y, z].map(outermost)].concat()),
        ],
        counts: vec![("bodies".into(), count(false)), ("cavities".into(), count(true))],
        without: &["faces", "edges"],
        beside: Some(Box::new(move |p, n| {
            let [p, n] = [p, n].map(|[x, y, z]| Vec3::new(x, y, z));
            let up = slope(&whole, p);
            (whole(p).abs(), up.cross(n).length().atan2(up.dot(n)))
        })),
        ..Ours::default()
    }
}

/// The volume inside each closed surface, below 0 for a room, and its points.
pub fn shells(mesh: &Lattice) -> Vec<(f64, Vec<u32>)> {
    let mut root: Vec<usize> = (0..mesh.points.len()).collect();
    fn top(root: &mut [usize], mut k: usize) -> usize {
        while root[k] != k {
            root[k] = root[root[k]];
            k = root[k];
        }
        k
    }
    for t in &mesh.triangles {
        for k in 1..3 {
            let (a, b) = (top(&mut root, t[0] as usize), top(&mut root, t[k] as usize));
            root[a] = b;
        }
    }
    let mut volumes: BTreeMap<usize, (f64, Vec<u32>)> = BTreeMap::new();
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|k| mesh.points[k as usize] - mesh.points[0]);
        volumes.entry(top(&mut root, t[0] as usize)).or_default().0 += a.dot(b.cross(c)) / 6.0;
    }
    for k in 0..mesh.points.len() {
        volumes.entry(top(&mut root, k)).or_default().1.push(k as u32);
    }
    volumes.into_values().collect()
}

/// Compares all cases of a file but for the numbers of faces and edges and the single faces, which a mesh does not have.
/// The limits are those of the judges.
///
/// `differ` names cases that have to differ, each with the beginnings of all that may be said about it: something that the
/// crate says it does not do. They are printed and counted as what they are. `takes` chooses the cases by their names.
pub fn compare(
    name: &str,
    takes: impl Fn(&str) -> bool,
    differ: &[(&str, &[&str])],
    made: impl Fn(&Case) -> Result<Ours> + Sync,
) {
    let only = std::env::var("JUDGED_CASE").unwrap_or_default();
    let mut cases = judged::cases(name);
    cases.retain(|case| (only.is_empty() || only == case.name) && takes(&case.name));
    // Several at the same time, as none of them has work for all cores from its beginning to its end
    let next = AtomicUsize::new(0);
    let work = || {
        let mut own = Vec::new();
        while let Some((i, case)) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|i| Some((i, cases.get(i)?))) {
            let lines = match made(case) {
                Ok(ours) => judged::lines(case, ours),
                Err(error) => vec![(format!("{}: no answer", case.name), vec![error.to_string()])],
            };
            own.push((i, lines));
        }
        own
    };
    let mut answers = std::thread::scope(|scope| {
        let all: Vec<_> = (0..AT_ONCE).map(|_| scope.spawn(work)).collect();
        all.into_iter().flat_map(|thread| thread.join().unwrap()).collect::<Vec<_>>()
    });
    answers.sort_by_key(|(i, ..)| *i);
    let (mut wrong, mut named) = (Vec::new(), 0);
    for (case, (_, lines)) in cases.iter().zip(answers) {
        lines.iter().for_each(|(text, _)| println!("{text}"));
        // The farthest point is only told beside something else that is wrong.
        let said = lines.into_iter().flat_map(|(_, wrong)| wrong);
        let said: Vec<String> = said.filter(|text| !text.starts_with("the farthest point is ")).collect();
        let may = differ.iter().find(|(own, _)| *own == case.name).map(|(_, may)| *may);
        let is_right = match may {
            Some(may) => !said.is_empty() && said.iter().all(|text| may.iter().any(|begin| text.starts_with(begin))),
            None => said.is_empty(),
        };
        named += usize::from(is_right && may.is_some());
        if !is_right {
            wrong.push(case.name.clone());
        }
    }
    let (count, differs) = (cases.len(), wrong.len() + named);
    println!("JUDGED operation={name} cases={count} passes={} differs={differs}", count - differs);
    assert!(count > 0 && wrong.is_empty(), "{wrong:?}");
}
