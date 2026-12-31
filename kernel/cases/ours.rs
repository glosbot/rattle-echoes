// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Measures a body of ours for `judged.rs`. It needs the crates `body`, `geom` and `num`; include it beside the other:
//! `#[path = "../../cases/judged.rs"] mod judged;` and `#[path = "../../cases/ours.rs"] mod ours;`.
#![allow(dead_code)]

use crate::judged::Ours;
use body::measure::{Tree, inertia};
use body::{Body, Edge, Mesh, Shapes, Topology, measure, topology};
use geom::{DISTANCE, Finder, Foot, Surface};
use num::{Result, Vec3};
use std::cell::Cell;
use std::collections::HashMap;

/// Two faces that meet with a smaller angle, in radians, pass smoothly into each other: 1 degree, as for the judges.
const SHARP: f64 = std::f64::consts::PI / 180.0;
/// So many points of our surface are written for `judge.py ours`.
const POINTS: usize = 300;
/// Bodies with more triangles are divided once and not twice for the moments of inertia.
const MANY: usize = 20_000;
/// Those with fewer are divided a third time: where facets end in the tip of a cone, each division halves the size of
/// the last ones but not their angle, so that the values run to their end more slowly there.
const FEW: usize = 2_000;

/// Everything about a solid or a sheet that the judges measure too.
pub fn body(shapes: &Shapes, body: &Body) -> Result<Ours> {
    if body.mesh.triangles.is_empty() {
        return Ok(Ours::default());
    }
    let (size, parts) = (measure(shapes, body)?, topology(shapes, body)?);
    let list = |v: Vec3| vec![v.x, v.y, v.z];
    let mut values = vec![
        ("area".to_string(), vec![size.area]),
        ("centre".to_string(), list(size.centre)),
        ("box".to_string(), [list(size.low), list(size.high)].concat()),
    ];
    let mut faces: Vec<_> = parts.faces.iter().map(|f| [f.area, f.centre.x, f.centre.y, f.centre.z]).collect();
    let mut sharp = parts.edges.iter().filter(|edge| is_sharp(shapes, &parts, edge)).count();
    if let Some(shared) = Shared::new(shapes, body, &parts) {
        faces = shared.faces(shapes, &parts);
        sharp = shared.edges();
    }
    let mut counts = vec![("faces".to_string(), faces.len()), ("edges".to_string(), sharp)];
    if body.solid {
        values.push(("volume".into(), vec![size.volume]));
        values.push(("inertia".into(), moments(shapes, body, &parts)?));
        let (bodies, cavities) = shells(&body.mesh);
        counts.extend([("bodies".into(), bodies), ("cavities".into(), cavities)]);
    }
    let points = spread(shapes, &body.mesh);
    Ok(Ours { values, counts, faces, beside: Some(beside(shapes, &body.mesh, &parts)?), points, without: &[] })
}

/// The normal out of the body on one of its faces.
fn outwards(surface: &Surface, reversed: bool, p: Vec3) -> Option<Vec3> {
    let foot = surface.nearest(p);
    surface.normal(foot.u, foot.v).map(|n| if reversed { -n } else { n })
}

fn angle(a: Vec3, b: Vec3) -> f64 {
    a.cross(b).length().atan2(a.dot(b))
}

/// In its middle or beside an end: where a curve folds on its way, an edge begins smooth and becomes sharp. A judge has
/// two edges there and counts the second one.
fn is_sharp(shapes: &Shapes, parts: &Topology, edge: &Edge) -> bool {
    [0.5, 0.0625, 0.9375].into_iter().any(|share| {
        let place = edge.curve.curve.point(edge.curve.start + (edge.curve.end - edge.curve.start) * share);
        let normal = |&face: &u32| {
            let face = &parts.faces[face as usize];
            outwards(&shapes.surfaces[face.surface as usize], face.reversed, place)
        };
        match edge.faces.iter().map(normal).collect::<Vec<_>>()[..] {
            [Some(a), Some(b)] => angle(a, b) >= SHARP,
            _ => true,
        }
    })
}

/// A solid that touches itself, or another solid of the same body, along a line, as the judges count it.
///
/// A body of ours has two triangles at every side, so such a line is there twice, once for each wall or each solid, or
/// not at all where both walls run through it smoothly. The judges have one edge there, at which four faces meet. It
/// divides a face through which it runs, and every edge on which it ends. So here the points at one place become one, and
/// faces and edges are counted anew by the same rules as `sharp_edges` in `judges/occt.py`. The kernel's own counts
/// stay as they are for every body without such a line.
struct Shared {
    /// The triangles after places closer than `ONE` have become one point, and after flat faces were cut along the lines
    /// at which something else touches them.
    mesh: Mesh,
    /// The triangle of the body from which each comes.
    from: Vec<usize>,
    /// The face of each triangle, and how many there are.
    face_of: Vec<usize>,
    count: usize,
    /// The pieces of all sharp edges: both ends, and the faces that meet there.
    sides: Vec<([u32; 2], Vec<usize>)>,
}

/// Points of a mesh that are closer together, in millimetres, are one place.
const ONE: f64 = 1e-6;

/// Pieces of skin that are joined within this distance, in millimetres, do not touch: they are one. No edge is shorter.
const HANGS: f64 = 0.01;

/// The highest of the numbers that hang together with this one.
fn top(group: &mut [usize], mut i: usize) -> usize {
    while group[i] != i {
        group[i] = group[group[i]];
        i = group[i];
    }
    i
}

/// The mesh with one point for each place.
fn welded(mesh: &Mesh) -> Mesh {
    let cell = |p: Vec3| [p.x, p.y, p.z].map(|x| (x / (4.0 * ONE)).floor() as i64);
    let (mut points, mut cells) = (Vec::<Vec3>::new(), HashMap::<[i64; 3], Vec<u32>>::new());
    let mut number = |p: Vec3| {
        let near = [-1, 1].map(|side| cell(p + Vec3::new(1.0, 1.0, 1.0) * (side as f64 * ONE)));
        for x in near[0][0]..=near[1][0] {
            for y in near[0][1]..=near[1][1] {
                for z in near[0][2]..=near[1][2] {
                    let known = cells.get(&[x, y, z]).into_iter().flatten();
                    if let Some(&one) = known.into_iter().find(|&&i| (points[i as usize] - p).length() < ONE) {
                        return one;
                    }
                }
            }
        }
        points.push(p);
        cells.entry(cell(p)).or_default().push(points.len() as u32 - 1);
        points.len() as u32 - 1
    };
    let place_of: Vec<u32> = mesh.points.iter().map(|p| number(*p)).collect();
    let triangles = mesh.triangles.iter().map(|t| t.map(|i| place_of[i as usize])).collect();
    Mesh { points, triangles, surfaces: mesh.surfaces.clone() }
}

/// The mesh of the body as the kernel made it. There each side has two triangles, so it says which pieces of skin hang
/// together, also where thin triangles lie on each other.
struct Skin<'a> {
    mesh: &'a Mesh,
    /// The triangles at each side, made when it is asked for
    across: std::cell::OnceCell<HashMap<[u32; 2], Vec<usize>>>,
}

impl Skin<'_> {
    /// The triangles to which one comes from `start` without going farther away from `p` than `HANGS`. Points along a
    /// finely divided curve lie on each other's sides, over thin triangles, and an edge can fold back by a hair. Where
    /// something else touches the skin, the two do not hang together so close to `p`.
    fn around(&self, start: &[usize], p: Vec3) -> std::collections::BTreeSet<usize> {
        let sides = |t: usize| {
            let [a, b, c] = self.mesh.triangles[t];
            [(a, b), (b, c), (c, a)].map(|(a, b)| [a.min(b), a.max(b)])
        };
        let across = self.across.get_or_init(|| {
            let mut across: HashMap<_, Vec<usize>> = HashMap::new();
            for t in 0..self.mesh.triangles.len() {
                sides(t).into_iter().for_each(|side| across.entry(side).or_default().push(t));
            }
            across
        });
        let far = |side: [u32; 2]| {
            let [a, b] = side.map(|i| self.mesh.points[i as usize]);
            let way = b - a;
            let along = if a == b { 0.0 } else { ((p - a).dot(way) / way.dot(way)).clamp(0.0, 1.0) };
            (a + way * along - p).length()
        };
        let mut seen: std::collections::BTreeSet<usize> = start.iter().copied().collect();
        let mut open = start.to_vec();
        while let Some(t) = open.pop() {
            for side in sides(t).into_iter().filter(|side| far(*side) < HANGS) {
                open.extend(across[&side].iter().filter(|other| seen.insert(**other)));
            }
        }
        seen
    }
}

/// Divides every side on which other points of the mesh lie. Where two walls touch along a line, each can have its own points
/// on it.
fn divide_sides(mesh: &mut Mesh, from: &mut Vec<usize>, skin: &Skin) {
    // The points in cells about as large as their distance from each other; they lie on surfaces, not in all the room
    let (mut low, mut high) = (mesh.points[0], mesh.points[0]);
    for p in &mesh.points {
        low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
        high = Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
    }
    let size = (2.0 * (high - low).length() / (mesh.points.len() as f64).sqrt()).max(1e-3);
    let cell = |p: Vec3| [p.x - low.x, p.y - low.y, p.z - low.z].map(|x| (x / size).floor() as i64);
    let mut cells: HashMap<[i64; 3], Vec<u32>> = HashMap::new();
    for (i, p) in (0..).zip(&mesh.points) {
        cells.entry(cell(*p)).or_default().push(i);
    }
    let mut across: HashMap<[u32; 2], Vec<usize>> = HashMap::new();
    for (number, t) in mesh.triangles.iter().enumerate() {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            across.entry([a.min(b), a.max(b)]).or_default().push(number);
        }
    }
    let mut stops: HashMap<[u32; 2], Vec<(f64, u32)>> = HashMap::new();
    for (side, own) in &across {
        let [a, b] = side.map(|i| mesh.points[i as usize]);
        let way = b - a;
        let mut near = Vec::new();
        let [low, high] = [-1.0, 1.0].map(|one| {
            let end = |a: f64, b: f64| if one < 0.0 { a.min(b) - ONE } else { a.max(b) + ONE };
            cell(Vec3::new(end(a.x, b.x), end(a.y, b.y), end(a.z, b.z)))
        });
        if (0..3).map(|k| high[k] - low[k] + 1).product::<i64>() <= 27 {
            for x in low[0]..=high[0] {
                for y in low[1]..=high[1] {
                    near.extend((low[2]..=high[2]).map(|z| [x, y, z]));
                }
            }
        } else {
            let steps = (way.length() / size).ceil().max(1.0) as usize;
            for step in 0..=steps {
                let [x, y, z] = cell(a + way * (step as f64 / steps as f64));
                near.extend((0..27).map(|i| [x + i % 3 - 1, y + i / 3 % 3 - 1, z + i / 9 - 1]));
            }
            near.sort_unstable();
            near.dedup();
        }
        for &i in near.iter().filter_map(|at| cells.get(at)).flatten() {
            let place = mesh.points[i as usize];
            let p = place - a;
            let along = p.dot(way) / way.dot(way);
            let inside = along * way.length() > ONE && (1.0 - along) * way.length() > ONE;
            let hangs_together = || {
                let start: Vec<usize> = own.iter().map(|&t| from[t]).collect();
                let has = |t: usize| {
                    skin.mesh.triangles[t].iter().any(|&i| (skin.mesh.points[i as usize] - place).length() < ONE)
                };
                skin.around(&start, place).into_iter().any(has)
            };
            if inside && (p - way * along).length() < ONE && !hangs_together() {
                stops.entry(*side).or_default().push((along, i));
            }
        }
    }
    stops.values_mut().for_each(|on| on.sort_by(|a, b| a.0.total_cmp(&b.0)));
    let mut t = 0;
    while t < mesh.triangles.len() {
        let triangle = mesh.triangles[t];
        let found = (0..3).find_map(|k| {
            let [a, b, c] = [0, 1, 2].map(|step| triangle[(k + step) % 3]);
            Some(([a, b, c], stops.get(&[a.min(b), a.max(b)])?))
        });
        let Some(([a, b, c], on)) = found else {
            t += 1;
            continue;
        };
        let mut row: Vec<u32> = on.iter().map(|(_, i)| *i).collect();
        if a > b {
            row.reverse();
        }
        let row = [vec![a], row, vec![b]].concat();
        mesh.triangles[t] = [row[0], row[1], c];
        for pair in row.windows(2).skip(1) {
            mesh.triangles.push([pair[0], pair[1], c]);
            mesh.surfaces.push(mesh.surfaces[t]);
            from.push(from[t]);
        }
    }
}

/// Where a flat face has the point `p`, as shares of the corners of one of its triangles; `None` outside of it.
fn shares(corners: [Vec3; 3], p: Vec3) -> Option<[f64; 3]> {
    let [a, b, c] = corners;
    let n = (b - a).cross(c - a);
    let height = |a: Vec3, b: Vec3| (b - a).cross(p - a).dot(n) / n.dot(n);
    let own = [height(b, c), height(c, a), height(a, b)];
    // How far inside of each side, in millimetres
    let far = [(b, c), (c, a), (a, b)].map(|(a, b)| n.length() / (b - a).length());
    (own.iter().zip(far).all(|(share, far)| share * far > -ONE)).then_some(own)
}

/// Cuts the triangles of a flat face so that the line between two points of the mesh, both on it, is made of their sides.
fn cut_along(mesh: &mut Mesh, from: &mut Vec<usize>, is_own: impl Fn(usize) -> bool, ends: [u32; 2]) {
    let mut replace = |mesh: &mut Mesh, t: usize, new: Vec<[u32; 3]>| {
        for (k, triangle) in new.into_iter().enumerate() {
            if k == 0 {
                mesh.triangles[t] = triangle;
            } else {
                mesh.triangles.push(triangle);
                mesh.surfaces.push(mesh.surfaces[t]);
                from.push(from[t]);
            }
        }
    };
    let mut own: Vec<bool> = (0..mesh.triangles.len()).map(is_own).collect();
    let mut stops = ends.to_vec();
    // First where the line crosses the sides, then both ends: each point goes into the triangles that have it.
    let [p, q] = ends.map(|i| mesh.points[i as usize]);
    for t in (0..own.len()).filter(|&t| own[t]) {
        for k in 0..3 {
            let [a, b] = [mesh.triangles[t][k], mesh.triangles[t][(k + 1) % 3]];
            let [a, b] = [a, b].map(|i| mesh.points[i as usize]);
            let (way, side) = (q - p, b - a);
            let across = way.cross(side);
            if a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)).then(a.z.total_cmp(&b.z)).is_gt()
                || across.length() < 1e-9 * way.length() * side.length()
            {
                continue;
            }
            let on_way = (a - p).cross(side).dot(across) / across.dot(across);
            let on_side = (a - p).cross(way).dot(across) / across.dot(across);
            let inside = |share: f64, length: f64| share * length > ONE && (1.0 - share) * length > ONE;
            if inside(on_way, way.length()) && inside(on_side, side.length()) {
                let at = p + way * on_way;
                if stops.iter().all(|&i| (mesh.points[i as usize] - at).length() > ONE) {
                    mesh.points.push(at);
                    stops.push(mesh.points.len() as u32 - 1);
                }
            }
        }
    }
    for stop in stops.iter().copied() {
        for t in 0..mesh.triangles.len() {
            let triangle = mesh.triangles[t];
            if !own[t] || triangle.contains(&stop) {
                continue;
            }
            let corners = triangle.map(|i| mesh.points[i as usize]);
            let Some(share) = shares(corners, mesh.points[stop as usize]) else { continue };
            let size = (corners[1] - corners[0]).cross(corners[2] - corners[0]).length();
            // Without the parts that would have no width, where the point lies on a side
            let new: Vec<[u32; 3]> = (0..3)
                .filter(|&k| {
                    let side = corners[(k + 2) % 3] - corners[(k + 1) % 3];
                    share[k] * size / side.length() > ONE
                })
                .map(|k| [stop, triangle[(k + 1) % 3], triangle[(k + 2) % 3]])
                .collect();
            own.extend(std::iter::repeat_n(true, new.len() - 1));
            replace(mesh, t, new);
        }
    }
    // Between two points on the line in one triangle there is a side already, or the two triangles beside it need the
    // other diagonal.
    let along = |i: u32| (mesh.points[i as usize] - p).dot(q - p);
    stops.sort_by(|a, b| along(*a).total_cmp(&along(*b)));
    for pair in stops.windows(2) {
        let has = |t: &[u32; 3]| t.contains(&pair[0]) && t.contains(&pair[1]);
        if (0..own.len()).any(|t| own[t] && has(&mesh.triangles[t])) {
            continue;
        }
        let beside =
            |i: u32| -> Vec<usize> { (0..own.len()).filter(|&t| own[t] && mesh.triangles[t].contains(&i)).collect() };
        let others = beside(pair[1]);
        let found = beside(pair[0]).into_iter().find_map(|one| {
            let shared = |two: usize| mesh.triangles[one].iter().filter(|i| mesh.triangles[two].contains(i)).count();
            others.iter().find(|&&two| shared(two) == 2).map(|&two| (one, two))
        });
        let Some((one, two)) = found else { continue };
        let at = (0..3).find(|&k| mesh.triangles[one][k] == pair[0]).unwrap_or(0);
        let [b, c] = [1, 2].map(|step| mesh.triangles[one][(at + step) % 3]);
        mesh.triangles[one] = [pair[0], b, pair[1]];
        mesh.triangles[two] = [pair[0], pair[1], c];
    }
}

/// The lines at which something touches a flat face whose triangles have no sides there: the number of the face, and both
/// ends. `home` has the face of each triangle. Of a wall that touches a round face from outside, the kernel gives both the same sides.
fn laid_on(shapes: &Shapes, mesh: &Mesh, home: &[usize], parts: &Topology) -> Vec<(usize, [u32; 2])> {
    let mut beside: HashMap<[u32; 2], Vec<usize>> = HashMap::new();
    for (number, t) in mesh.triangles.iter().enumerate() {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            beside.entry([a.min(b), a.max(b)]).or_default().push(number);
        }
    }
    let mut found = Vec::new();
    let mut own = vec![Vec::new(); parts.faces.len()];
    (0..home.len()).for_each(|t| own[home[t]].push(t));
    for (number, face) in parts.faces.iter().enumerate() {
        let Surface::Plane { .. } = shapes.surfaces[face.surface as usize] else { continue };
        let surface = &shapes.surfaces[face.surface as usize];
        let (mut low, mut high) = (Vec3::new(1.0, 1.0, 1.0) * f64::INFINITY, Vec3::new(1.0, 1.0, 1.0) * -f64::INFINITY);
        for i in own[number].iter().flat_map(|&t| mesh.triangles[t]) {
            let p = mesh.points[i as usize];
            low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
            high = Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
        }
        let holds = |p: Vec3| {
            let is_in = |x: f64, low: f64, high: f64| x > low - ONE && x < high + ONE;
            is_in(p.x, low.x, high.x) && is_in(p.y, low.y, high.y) && is_in(p.z, low.z, high.z)
        };
        let on: Vec<bool> = mesh.points.iter().map(|p| holds(*p) && surface.nearest(*p).distance.abs() < ONE).collect();
        for (side, around) in &beside {
            if !(on[side[0] as usize] && on[side[1] as usize]) {
                continue;
            }
            let lies = |t: &usize| mesh.triangles[*t].iter().all(|i| on[*i as usize]);
            let middle = (mesh.points[side[0] as usize] + mesh.points[side[1] as usize]) * 0.5;
            if around.iter().any(lies) {
                continue;
            }
            let has = |t: &usize| shares(mesh.triangles[*t].map(|i| mesh.points[i as usize]), middle).is_some();
            if own[number].iter().any(has) {
                found.push((number, *side));
            }
        }
    }
    found.sort_unstable();
    found
}

impl Shared {
    /// `None` when the body touches itself in no side.
    fn new(shapes: &Shapes, body: &Body, parts: &Topology) -> Option<Shared> {
        if !body.solid {
            return None;
        }
        let mut mesh = welded(&body.mesh);
        // What has two corners at one place has no width, and its neighbours meet directly
        let whole = |[a, b, c]: [u32; 3]| a != b && b != c && c != a;
        let mut from: Vec<usize> = (0..mesh.triangles.len()).filter(|&t| whole(mesh.triangles[t])).collect();
        mesh.surfaces = from.iter().map(|&t| mesh.surfaces[t]).collect();
        mesh.triangles.retain(|t| whole(*t));
        let mut home = vec![0; body.mesh.triangles.len()];
        let skin = Skin { mesh: &body.mesh, across: std::cell::OnceCell::new() };
        divide_sides(&mut mesh, &mut from, &skin);
        for (number, face) in parts.faces.iter().enumerate() {
            face.triangles.iter().for_each(|&t| home[t as usize] = number);
        }
        let homes: Vec<usize> = from.iter().map(|&t| home[t]).collect();
        for (face, ends) in laid_on(shapes, &mesh, &homes, parts) {
            let own: Vec<bool> = from.iter().map(|&t| home[t] == face).collect();
            cut_along(&mut mesh, &mut from, |t| own[t], ends);
        }
        let mut around: HashMap<[u32; 2], Vec<usize>> = HashMap::new();
        let mut order = Vec::new();
        for (number, at) in mesh.triangles.iter().enumerate() {
            for (a, b) in [(at[0], at[1]), (at[1], at[2]), (at[2], at[0])] {
                let side = [a.min(b), a.max(b)];
                let beside = around.entry(side).or_default();
                if beside.is_empty() {
                    order.push(side);
                }
                beside.push(number);
            }
        }
        // Of the sides with more than two triangles only those count where the triangles do not hang together
        let touches = |side: &[u32; 2]| {
            let beside = &around[side];
            let [a, b] = side.map(|i| mesh.points[i as usize]);
            beside.len() > 2 && {
                let seen = skin.around(&[from[beside[0]]], (a + b) * 0.5);
                beside.iter().any(|&t| !seen.contains(&from[t]))
            }
        };
        let touched: std::collections::HashSet<[u32; 2]> = order.iter().copied().filter(touches).collect();
        if touched.is_empty() {
            return None;
        }
        let mut group: Vec<usize> = (0..mesh.triangles.len()).collect();
        for side in &order {
            if touched.contains(side) {
                continue;
            }
            let beside = &around[side];
            for (k, &a) in beside.iter().enumerate() {
                for &b in beside[k + 1..].iter().filter(|&&b| mesh.surfaces[a] == mesh.surfaces[b]) {
                    let (a, b) = (top(&mut group, a), top(&mut group, b));
                    group[a.max(b)] = a.min(b);
                }
            }
        }
        let mut numbers = HashMap::new();
        let face_of: Vec<usize> = (0..group.len())
            .map(|i| {
                let next = numbers.len();
                *numbers.entry(top(&mut group, i)).or_insert(next)
            })
            .collect();
        let out = |triangle: usize, p: Vec3| {
            let [a, b, c] = mesh.triangles[triangle].map(|i| mesh.points[i as usize]);
            let surface = &shapes.surfaces[mesh.surfaces[triangle] as usize];
            let normal = outwards(surface, false, p)?;
            Some(if normal.dot((b - a).cross(c - a)) < 0.0 { -normal } else { normal })
        };
        let mut sides = Vec::new();
        for side in order {
            let beside = &around[&side];
            let mut faces: Vec<usize> = beside.iter().map(|&triangle| face_of[triangle]).collect();
            faces.sort_unstable();
            let ends = side.map(|place| mesh.points[place as usize]);
            if !touched.contains(&side) {
                let a = beside[0];
                let Some(&b) = beside.iter().find(|&&b| face_of[b] != face_of[a]) else { continue };
                let middle = (ends[0] + ends[1]) * 0.5;
                let is_smooth = match [out(a, middle), out(b, middle)] {
                    [Some(a), Some(b)] => angle(a, b) < SHARP,
                    _ => false,
                };
                if is_smooth {
                    continue;
                }
            }
            faces.dedup();
            sides.push((side, faces));
        }
        Some(Shared { count: numbers.len(), mesh, from, face_of, sides })
    }

    /// The pieces between the same faces that go on into each other are one edge, where nothing else meets them. At a line
    /// with four faces only when it goes straight on.
    fn edges(&self) -> usize {
        let mut corners: HashMap<u32, Vec<usize>> = HashMap::new();
        for (number, (ends, _)) in self.sides.iter().enumerate() {
            ends.iter().for_each(|end| corners.entry(*end).or_default().push(number));
        }
        let mut group: Vec<usize> = (0..self.sides.len()).collect();
        let mut links = 0;
        for at in corners.values() {
            let [a, b] = at[..] else { continue };
            let way = |side: usize| {
                let [p, q] = self.sides[side].0.map(|end| self.mesh.points[end as usize]);
                q - p
            };
            let turn = angle(way(a), way(b));
            let goes_on = self.sides[a].1.len() == 2 || turn.min(std::f64::consts::PI - turn) < 0.2;
            let (one, two) = (top(&mut group, a), top(&mut group, b));
            if goes_on && self.sides[a].1 == self.sides[b].1 && one != two {
                group[one] = two;
                links += 1;
            }
        }
        self.sides.len() - links
    }

    /// Area and centre of each face. Those of a face that stays whole come from the kernel. The parts of a divided one are
    /// measured on triangles that are divided and laid onto the exact surface, like the moments of inertia.
    fn faces(&self, shapes: &Shapes, parts: &Topology) -> Vec<[f64; 4]> {
        let of = |mesh: &Mesh, share: usize| -> Vec<[f64; 4]> {
            let mut sums = vec![[0.0; 4]; self.count];
            for (number, triangle) in mesh.triangles.iter().enumerate() {
                let [a, b, c] = triangle.map(|i| mesh.points[i as usize]);
                let (size, middle) = ((b - a).cross(c - a).length() / 2.0, (a + b + c) / 3.0);
                let add = [size, size * middle.x, size * middle.y, size * middle.z];
                sums[self.face_of[number / share]].iter_mut().zip(add).for_each(|(sum, x)| *sum += x);
            }
            sums
        };
        let (under, joints) = (shapes.surfaces.iter().map(Under::new).collect::<Vec<_>>(), joints(parts));
        let whole = seated(&under, &joints, &self.mesh);
        let finer = quartered(&under, &joints, &whole);
        let finest = quartered(&under, &joints, &finer);
        let better = |a: f64, b: f64, n: f64| (n * b - a) / (n - 1.0);
        let steps = of(&whole, 1).into_iter().zip(of(&finer, 4)).zip(of(&finest, 16));
        let mut sizes: Vec<[f64; 4]> = steps
            .map(|((a, b), c)| {
                let sum = [0, 1, 2, 3].map(|i| better(better(a[i], b[i], 4.0), better(b[i], c[i], 4.0), 16.0));
                [sum[0], sum[1] / sum[0], sum[2] / sum[0], sum[3] / sum[0]]
            })
            .collect();
        let mut parts_of = vec![Vec::new(); parts.faces.len()];
        for (number, face) in parts.faces.iter().enumerate() {
            let own: std::collections::HashSet<usize> = face.triangles.iter().map(|&t| t as usize).collect();
            let all = self.from.iter().zip(&self.face_of).filter(|(from, _)| own.contains(from));
            parts_of[number] =
                all.map(|(_, part)| *part).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        }
        for (face, own) in parts.faces.iter().zip(&parts_of) {
            if let [one] = own[..] {
                sizes[one] = [face.area, face.centre.x, face.centre.y, face.centre.z];
            }
        }
        sizes
    }
}

/// A walk along a spline surface that comes this close to a point has found its nearest place: the points here lie at most
/// `DISTANCE` beside it. Farther away it may have ended on another part of the surface, such as the next turn of a coil.
const NEAR: f64 = 1.5 * DISTANCE;

/// A surface that is asked for many places. The search tree of a spline surface is built once, and not for every place, and
/// where the last answer was near, a walk from there leads to the next one.
struct Under<'a> {
    surface: &'a Surface,
    finder: Option<Finder<'a>>,
    last: Cell<Option<(f64, f64)>>,
}

impl<'a> Under<'a> {
    fn new(surface: &'a Surface) -> Under<'a> {
        let finder = if let Surface::Spline(spline) = surface { Some(spline.finder()) } else { None };
        Under { surface, finder, last: Cell::new(None) }
    }

    fn nearest(&self, p: Vec3) -> Foot {
        let (Surface::Spline(spline), Some(finder)) = (self.surface, &self.finder) else {
            return self.surface.nearest(p);
        };
        let inside = |t: f64, (first, last): (f64, f64)| t > first && t < last;
        let walk = self.last.get().map(|(u, v)| spline.nearest_from(p, u, v)).filter(|foot| {
            // At a border the walk may have to go on from the other end
            foot.distance.abs() < NEAR && inside(foot.u, spline.domain_u()) && inside(foot.v, spline.domain_v())
        });
        let foot = walk.unwrap_or_else(|| finder.nearest(p));
        self.last.set(Some((foot.u, foot.v)));
        foot
    }

    fn normal(&self, foot: &Foot) -> Option<Vec3> {
        self.surface.normal(foot.u, foot.v)
    }
}

/// How many closed skins enclose material, and how many enclose a cavity.
fn shells(mesh: &Mesh) -> (usize, usize) {
    let mut group: Vec<usize> = (0..mesh.triangles.len()).collect();
    let mut sides = HashMap::new();
    for (number, triangle) in mesh.triangles.iter().enumerate() {
        for i in 0..3 {
            let (a, b) = (triangle[i], triangle[(i + 1) % 3]);
            if let Some(other) = sides.insert((a.min(b), a.max(b)), number) {
                let (one, two) = (top(&mut group, number), top(&mut group, other));
                group[one] = two;
            }
        }
    }
    let mut volumes = HashMap::new();
    for (number, triangle) in mesh.triangles.iter().enumerate() {
        let [a, b, c] = triangle.map(|i| mesh.points[i as usize] - mesh.points[0]);
        *volumes.entry(top(&mut group, number)).or_insert(0.0) += a.dot(b.cross(c));
    }
    let bodies = volumes.values().filter(|&&v| v > 0.0).count();
    (bodies, volumes.len() - bodies)
}

/// The moments of inertia of the exact body. The facets alone would be off by a part of 0.0001 and more, so they are
/// divided and laid onto the exact surfaces up to three times, and the values go on to where they run.
pub fn moments(shapes: &Shapes, body: &Body, parts: &Topology) -> Result<Vec<f64>> {
    let of = |mesh: &Mesh| -> Result<Vec<f64>> {
        let i = inertia(&Body { mesh: mesh.clone(), solid: true })?;
        Ok(vec![i.xx, i.yy, i.zz, i.xy, i.yz, i.zx])
    };
    let zero = of(&body.mesh)?;
    if parts.faces.iter().all(|f| matches!(shapes.surfaces[f.surface as usize], Surface::Plane { .. })) {
        return Ok(zero);
    }
    let better = |a: &[f64], b: &[f64], n: f64| -> Vec<f64> {
        let one = |(a, b): (&f64, &f64)| (n * b - a) / (n - 1.0);
        a.iter().zip(b).map(one).collect()
    };
    let joints = joints(parts);
    let under: Vec<Under> = shapes.surfaces.iter().map(Under::new).collect();
    let seated = seated(&under, &joints, &body.mesh);
    let zero = of(&seated)?;
    let finer = quartered(&under, &joints, &seated);
    let one = of(&finer)?;
    let rough = better(&zero, &one, 4.0);
    if body.mesh.triangles.len() > MANY {
        return Ok(rough);
    }
    let finer = quartered(&under, &joints, &finer);
    let two = of(&finer)?;
    let fine = better(&one, &two, 4.0);
    if body.mesh.triangles.len() > FEW {
        return Ok(better(&rough, &fine, 16.0));
    }
    Ok(better(&fine, &better(&two, &of(&quartered(&under, &joints, &finer))?, 4.0), 16.0))
}

/// The edges between two surfaces, the smaller number first.
type Joints<'a> = HashMap<[u32; 2], Vec<&'a Edge>>;

fn joints(parts: &Topology) -> Joints<'_> {
    let mut found = Joints::new();
    for edge in &parts.edges {
        if let [a, b] = edge.faces[..] {
            let [a, b] = [a, b].map(|face| parts.faces[face as usize].surface);
            found.entry([a.min(b), a.max(b)]).or_default().push(edge);
        }
    }
    found
}

/// The place on an edge between two surfaces that is nearest to a point. Where they touch each other without a corner,
/// the surfaces alone do not say where one of them ends.
fn joint(joints: &Joints, [a, b]: [u32; 2], p: Vec3) -> Option<Vec3> {
    let near = joints.get(&[a.min(b), a.max(b)])?.iter().map(|edge| {
        let curve = &edge.curve.curve;
        curve.point(curve.nearest(p))
    });
    near.min_by(|x, y| (*x - p).length().total_cmp(&(*y - p).length()))
}

/// The same triangles with their corners on the exact surfaces. A cut leaves corners on the straight sides of facets; they
/// would stay beside the surface however often the triangles are divided, and the values would not run evenly.
fn seated(under: &[Under], joints: &Joints, mesh: &Mesh) -> Mesh {
    let mut beside: Vec<Vec<u32>> = vec![Vec::new(); mesh.points.len()];
    for (triangle, &surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        for &corner in triangle {
            if !beside[corner as usize].contains(&surface) {
                beside[corner as usize].push(surface);
            }
        }
    }
    let seat = |(p, around): (&Vec3, &Vec<u32>)| {
        let all: Vec<_> = around.iter().map(|s| &under[*s as usize]).collect();
        match all[..] {
            [] => *p,
            [a] => onto(a, a, *p),
            [a, b] => joint(joints, [around[0], around[1]], *p).unwrap_or_else(|| onto(a, b, *p)),
            _ => {
                // From one surface to the next, until none moves it any more
                let mut q = *p;
                for _ in 0..200 {
                    let from = q;
                    for surface in &all {
                        let foot = surface.nearest(q);
                        if let Some(n) = surface.normal(&foot) {
                            q = q - n * foot.distance;
                        }
                    }
                    if (q - from).length() < 1e-12 {
                        break;
                    }
                }
                q
            }
        }
    };
    let points = mesh.points.iter().zip(&beside).map(seat).collect();
    Mesh { points, triangles: mesh.triangles.clone(), surfaces: mesh.surfaces.clone() }
}

/// Every triangle in four, with the new points on the exact surfaces, and on both where two of them meet.
pub fn divided(shapes: &Shapes, mesh: &Mesh) -> Mesh {
    let under: Vec<Under> = shapes.surfaces.iter().map(Under::new).collect();
    quartered(&under, &Joints::new(), mesh)
}

/// The same with the edges of the body, which say where two surfaces end that touch without a corner.
fn quartered(under: &[Under], joints: &Joints, mesh: &Mesh) -> Mesh {
    let mut sides: HashMap<(u32, u32), [u32; 2]> = HashMap::new();
    let side = |t: &[u32; 3], i: usize| (t[i].min(t[(i + 1) % 3]), t[i].max(t[(i + 1) % 3]));
    for (triangle, &surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        for i in 0..3 {
            sides.entry(side(triangle, i)).and_modify(|s| s[1] = surface).or_insert([surface; 2]);
        }
    }
    let (mut points, mut triangles, mut surfaces) = (mesh.points.clone(), Vec::new(), Vec::new());
    let mut middles: HashMap<(u32, u32), u32> = HashMap::new();
    for (triangle, &surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        let [x, y, z] = [0, 1, 2].map(|i| {
            let key = side(triangle, i);
            *middles.entry(key).or_insert_with(|| {
                let middle = (points[key.0 as usize] + points[key.1 as usize]) * 0.5;
                let [a, b] = sides[&key].map(|s| &under[s as usize]);
                points.push(joint(joints, sides[&key], middle).unwrap_or_else(|| onto(a, b, middle)));
                points.len() as u32 - 1
            })
        });
        let [a, b, c] = *triangle;
        triangles.extend([[a, x, z], [x, b, y], [z, y, c], [x, y, z]]);
        surfaces.extend([surface; 4]);
    }
    Mesh { points, triangles, surfaces }
}

/// The place on two surfaces that is near a point. Where they touch without crossing, the place on the first.
fn onto(a: &Under, b: &Under, mut p: Vec3) -> Vec3 {
    for _ in 0..8 {
        let (one, two) = (a.nearest(p), b.nearest(p));
        // A point on both stays. Where they are nearly tangent and end there, the step below would carry it away.
        if one.distance.abs().max(two.distance.abs()) < 1e-9 {
            return p;
        }
        let (Some(n), Some(m)) = (a.normal(&one), b.normal(&two)) else { return p };
        let along = n.dot(m);
        let cross = 1.0 - along * along;
        let (x, y) = match cross > 1e-4 {
            true => ((one.distance - two.distance * along) / cross, (two.distance - one.distance * along) / cross),
            false => (one.distance, 0.0),
        };
        p = p - n * x - m * y;
        if x.abs() + y.abs() < 1e-12 {
            break;
        }
    }
    p
}

/// For a point and a normal: how far the point lies from our exact surface, and the angle between the normals. Beside
/// an edge the face counts whose normal fits best.
fn beside(shapes: &Shapes, mesh: &Mesh, parts: &Topology) -> Result<crate::judged::Beside> {
    let mut faces = Vec::new();
    for face in &parts.faces {
        let mut numbers = HashMap::new();
        let mut own = Mesh { points: Vec::new(), triangles: Vec::new(), surfaces: Vec::new() };
        for &t in &face.triangles {
            own.triangles.push(mesh.triangles[t as usize].map(|i| {
                *numbers.entry(i).or_insert_with(|| {
                    own.points.push(mesh.points[i as usize]);
                    own.points.len() as u32 - 1
                })
            }));
            own.surfaces.push(face.surface);
        }
        faces.push((Tree::new(&own)?, shapes.surfaces[face.surface as usize].clone(), face.reversed));
    }
    Ok(Box::new(move |p: [f64; 3], n: [f64; 3]| {
        let (p, n) = (Vec3::new(p[0], p[1], p[2]), Vec3::new(n[0], n[1], n[2]));
        let mut best = (f64::INFINITY, f64::INFINITY);
        for (tree, surface, reversed) in &faces {
            let Some(near) = tree.nearest_within(p, best.0.max(2.0 * DISTANCE)) else { continue };
            // The facets are up to 0.002 mm beside the surface; farther off, the point is not on this face at all.
            let far = if near.distance > 2.0 * DISTANCE { near.distance } else { surface.nearest(p).distance.abs() };
            let turn = outwards(surface, *reversed, p).map_or(0.0, |own| angle(own, n));
            let fits = far <= DISTANCE;
            if (fits && (best.0 > DISTANCE || turn < best.1)) || (!fits && far < best.0) {
                best = (far, turn);
            }
        }
        best
    }))
}

/// Points on our exact surface: the middles of triangles, spread over their list.
fn spread(shapes: &Shapes, mesh: &Mesh) -> Vec<[f64; 3]> {
    let step = mesh.triangles.len().div_ceil(POINTS);
    let middle = |t: usize| {
        let [a, b, c] = mesh.triangles[t].map(|i| mesh.points[i as usize]);
        let surface = &shapes.surfaces[mesh.surfaces[t] as usize];
        let foot = surface.nearest((a + b + c) / 3.0);
        surface.point(foot.u, foot.v)
    };
    (0..mesh.triangles.len()).step_by(step).map(middle).map(|p| [p.x, p.y, p.z]).collect()
}
