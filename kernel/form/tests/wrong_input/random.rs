// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Mixtures of ordinary and wrong values, from a generator with a fixed start: whatever comes back is a sound cage, and a
//! sound body where it can have one.

use crate::bad::*;
use body::{Body, Shapes, examine};
use form::{
    Cage, Chain, Creased, Cut, End, Ends, Faces, Fill, Inset, Limits, Meets, Node, PipeOptions, Station, TCage, Wall,
    Way, WeldAt, ball, bevel_edges, bridge, crease, crease_angle, crease_border, cuboid, cut_face, cylinder,
    delete_faces, divide_all_flat, divide_faces, erase_edges, erase_points, extrude_edges, extrude_faces, extruded,
    fill_hole, flatten, insert_loop, insert_point, inset, lofted, mirrored_half, move_points, pipe, quad_ball, ring,
    sharp_points, sheet, slide_edges, smooth_body, smoothen, swept, thicken, turned, turned_copies, unweld_edges,
    weld_near, weld_points,
};
use form::{Falloff, Onto, Straight, along_normals, cylindrify, pull_soft, round_loop, straighten};
use geom::Frame;
use num::{Matrix, Result, Vec2, Vec3};

/// A small generator of numbers (xorshift of G. Marsaglia), so that every run tries the same.
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(seed | 1)
    }

    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    /// A length: mostly ordinary, sometimes wrong.
    fn length(&mut self) -> f64 {
        let wrong = [0.0, -1.0, NAN, INF, 1e300, 1e-300, 1e12];
        if self.below(8) == 0 {
            wrong[self.below(wrong.len() as u64) as usize]
        } else {
            0.5 + self.below(200) as f64 / 10.0
        }
    }

    /// A count: mostly small, sometimes none or 4 billion.
    fn count(&mut self) -> u32 {
        match self.below(12) {
            0 => 0,
            1 => NO,
            2 => 1,
            _ => 1 + self.below(6) as u32,
        }
    }

    /// A number of a point or a face: mostly one that is there.
    fn number(&mut self, n: usize) -> u32 {
        if self.below(10) == 0 || n == 0 { NO } else { self.below(n as u64) as u32 }
    }

    fn numbers(&mut self, n: usize) -> Vec<u32> {
        (0..self.below(4)).map(|_| self.number(n)).collect()
    }

    fn place(&mut self) -> Vec3 {
        let mut c = || self.below(21) as f64 - 10.0;
        let p = Vec3::new(c(), c(), c());
        match self.below(20) {
            0 => Vec3::new(NAN, p.y, p.z),
            1 => p * 1e300,
            _ => p,
        }
    }

    fn edges(&mut self, cage: &Cage) -> Vec<[u32; 2]> {
        let all = cage.edges();
        (0..self.below(4))
            .map(|_| {
                if self.below(10) == 0 || all.is_empty() {
                    [self.number(cage.points.len()), self.number(cage.points.len())]
                } else {
                    all[self.below(all.len() as u64) as usize]
                }
            })
            .collect()
    }
}

/// A cage from sizes, outlines or a network.
fn made(dice: &mut Dice) -> Result<Cage> {
    let frame = Frame::WORLD;
    let meets = if dice.below(4) == 0 { Meets::Surface } else { Meets::Cage };
    let outline: Vec<Vec3> = (0..dice.below(7)).map(|_| dice.place()).collect();
    match dice.below(10) {
        0 => {
            let low = dice.place();
            let high = low + Vec3::new(dice.length(), dice.length(), dice.length());
            cuboid(low, high, [dice.count(), dice.count(), dice.count()])
        }
        1 => sheet(&frame, [dice.length(), dice.length()], [dice.count(), dice.count()]),
        2 => {
            let ends = if dice.below(2) == 0 { Ends::Open } else { Ends::Fan { sharp: dice.below(2) == 0 } };
            cylinder(&frame, dice.length(), dice.length(), dice.count() + 1, dice.count(), ends, meets)
        }
        3 => ball(&frame, dice.length(), dice.count() + 1, dice.count(), meets),
        4 => quad_ball(dice.place(), dice.length(), dice.count(), meets),
        5 => ring(&frame, dice.length(), dice.length(), dice.count() + 1, dice.count() + 1, meets),
        6 => {
            let square = [v(0.0, 0.0, 0.0), v(9.0, 0.0, 0.0), v(9.0, 9.0, 0.0), v(0.0, 9.0, 0.0)];
            let outline = if dice.below(2) == 0 { square.to_vec() } else { outline };
            extruded(&outline, dice.below(2) == 0, v(1.0, 0.0, dice.length()), dice.count(), dice.below(2) == 0)
        }
        7 => {
            let square = [v(3.0, 0.0, 0.0), v(6.0, 0.0, 0.0), v(6.0, 0.0, 3.0), v(3.0, 0.0, 3.0)];
            let outline = if dice.below(2) == 0 { square.to_vec() } else { outline };
            let angle = if dice.below(2) == 0 { std::f64::consts::TAU } else { dice.length() / 3.0 };
            turned(&outline, dice.below(2) == 0, &frame, angle, dice.count() + 2, dice.below(2) == 0)
        }
        8 => {
            if dice.below(2) == 0 {
                let section: Vec<Vec2> = vec![Vec2::new(-1.0, -1.0), Vec2::new(1.0, -1.0), Vec2::new(0.0, 1.0)];
                let path: Vec<Vec3> = (0..dice.below(5)).map(|_| dice.place()).collect();
                let station = Station { scale: dice.length() / 5.0, twist: dice.length() / 5.0 };
                let stations = vec![station; path.len()];
                let stations = if dice.below(2) == 0 { Some(&stations[..]) } else { None };
                swept(&section, true, &path, dice.below(4) == 0, stations, dice.below(2) == 0)
            } else {
                let sections: Vec<Vec<Vec3>> = (0..dice.below(4))
                    .map(|k| outline.iter().map(|p| *p + v(0.0, 0.0, 5.0 * k as f64)).collect())
                    .collect();
                lofted(&sections, dice.below(2) == 0, dice.below(4) == 0, dice.below(2) == 0)
            }
        }
        _ => {
            let nodes: Vec<Node> =
                (0..dice.below(5)).map(|_| Node { place: dice.place(), radius: dice.length() / 10.0 }).collect();
            let links: Vec<[u32; 2]> =
                (0..dice.below(5)).map(|_| [dice.number(nodes.len()), dice.number(nodes.len())]).collect();
            pipe(&nodes, &links, &PipeOptions { along: dice.count() })
        }
    }
}

/// One operation on a cage, with numbers that are mostly its own.
fn changed(dice: &mut Dice, cage: &Cage) -> Result<Cage> {
    let (points, faces) = (cage.points.len(), cage.faces.len());
    let some = dice.numbers(faces);
    let corners = dice.numbers(points);
    let edges = dice.edges(cage);
    let first = edges.first().copied().unwrap_or([0, NO]);
    let share = dice.length() / 21.0;
    let distance = dice.length() / 10.0 * if dice.below(2) == 0 { 1.0 } else { -1.0 };
    let matrix = Matrix { origin: dice.place() * 0.1, ..Matrix::IDENTITY };
    let chain = Chain { points: dice.numbers(points), closed: dice.below(2) == 0 };
    let way = if dice.below(2) == 0 { Way::Normal(distance) } else { Way::Along(dice.place()) };
    let creased = Creased { foot: dice.below(2) == 0, rim: dice.below(2) == 0 };
    let loop_of_points: Vec<u32> = corners.clone();
    match dice.below(30) {
        0 => insert_point(cage, first, share).map(|c| c.cage),
        1 => insert_loop(cage, first, &[share]).map(|c| c.cage),
        2 => {
            let face = dice.number(faces);
            let of = cage.faces.get(face as usize).cloned().unwrap_or_default();
            let (a, b) = (dice.number(of.len()), dice.number(of.len()));
            let at = |i: u32| of.get(i as usize).copied().unwrap_or(NO);
            cut_face(cage, face, at(a), at(b)).map(|c| c.cage)
        }
        3 => divide_faces(cage, &some, [dice.count(), dice.count()]).map(|c| c.cage),
        4 => divide_all_flat(cage).map(|c| c.cage),
        5 => {
            let by = if dice.below(2) == 0 { Inset::Share(share) } else { Inset::Distance(distance) };
            inset(cage, &some, by).map(|c| c.cage)
        }
        6 => slide_edges(cage, &chain, share - 0.3),
        7 => bevel_edges(cage, &chain, share).map(|c| c.cage),
        8 => extrude_faces(cage, &some, way, dice.count(), creased).map(|c| c.cage),
        9 => extrude_edges(cage, &edges, dice.place(), dice.count(), creased).map(|c| c.cage),
        10 => fill_hole(cage, dice.below(3) as usize, [Fill::Face, Fill::Fan, Fill::Strips][dice.below(3) as usize])
            .map(|c| c.cage),
        11 => {
            let other = dice.numbers(faces);
            let a = if dice.below(3) == 0 { End::Rim(0) } else { End::Faces(&some) };
            let b = if dice.below(3) == 0 { End::Rim(1) } else { End::Faces(&other) };
            bridge(cage, a, b, dice.count(), dice.below(7) as i32 - 3).map(|c| c.cage)
        }
        12 => delete_faces(cage, &some).map(|c| c.cage),
        13 => weld_points(cage, std::slice::from_ref(&corners), WeldAt::Middle).map(|c| c.cage),
        14 => weld_near(cage, dice.length() / 3.0).map(|c| c.cage),
        15 => unweld_edges(cage, &edges),
        16 => erase_edges(cage, &edges, dice.below(2) == 0).map(|c| c.cage),
        17 => erase_points(cage, &corners).map(|c| c.cage),
        18 => thicken(cage, distance, [Wall::Smooth, Wall::Sharp, Wall::Open][dice.below(3) as usize]).map(|c| c.cage),
        19 => move_points(cage, &corners, &matrix),
        20 => pull_soft(cage, &corners, &matrix, dice.length(), Falloff::Smooth),
        21 => along_normals(cage, &corners, distance),
        22 => flatten(cage, &corners, Onto::Fit),
        23 => straighten(cage, &corners, Straight::Fit, dice.below(2) == 0),
        24 => cylindrify(cage, &corners, &Frame::WORLD, Some(dice.length())),
        25 => round_loop(cage, &loop_of_points),
        26 => smoothen(cage, &corners, share, dice.count(), dice.below(2) == 0),
        27 => match dice.below(4) {
            0 => crease(cage, &edges, share * 9.0),
            1 => crease_angle(cage, share, INF).map(|c| c.0),
            2 => crease_border(cage, &some, share * 9.0),
            _ => sharp_points(cage, &corners, share * 9.0),
        },
        28 => mirrored_half(cage, &at(dice.place())),
        _ => turned_copies(cage, &Frame::WORLD, dice.count()),
    }
}

/// Six times the volume inside the flat faces of a closed cage.
fn six_volumes(cage: &Cage) -> f64 {
    let base = cage.points[0];
    let mut all = 0.0;
    for (f, face) in cage.faces.iter().enumerate() {
        let middle = cage.middle(f as u32) - base;
        for (i, &a) in face.iter().enumerate() {
            let b = face[(i + 1) % face.len()];
            all += middle.dot((cage.points[a as usize] - base).cross(cage.points[b as usize] - base));
        }
    }
    all
}

fn sound(cage: &Cage, what: &str) {
    if let Err(error) = cage.check() {
        panic!("{what}: came back Ok but is no cage: {error}");
    }
}

/// The body of a cage, where one comes, is closed, finite and whole, and holds a volume.
fn body_of(cage: &Cage, what: &str) -> bool {
    let mut shapes = Shapes::default();
    let limits = Limits { distance: 0.005, angle: 0.05 };
    let Ok((body, _)) = smooth_body(&mut shapes, cage, Faces::Large, &limits) else { return false };
    whole(&shapes, &body, what);
    true
}

fn whole(shapes: &Shapes, body: &Body, what: &str) {
    assert!(body.mesh.points.iter().all(|p| p.is_finite()), "{what}: a point of the body is not finite");
    let found = examine(shapes, body).unwrap_or_else(|error| panic!("{what}: the body has no faces: {error}"));
    let measure = found.1.unwrap_or_else(|error| panic!("{what}: the body has no measure: {error}"));
    assert!(measure.area > 0.0 && measure.area.is_finite(), "{what}: area {}", measure.area);
    if body.solid {
        assert!(measure.volume > 0.0 && measure.volume.is_finite(), "{what}: volume {}", measure.volume);
    }
}

#[test]
fn random_mixtures() {
    let mut dice = Dice::new(0x5eed_f04a);
    let (mut taken, mut refused, mut bodies) = (0, 0, 0);
    for round in 0..600 {
        let cage = match made(&mut dice) {
            Ok(cage) => cage,
            Err(error) => {
                assert!(!error.text.is_empty());
                refused += 1;
                continue;
            }
        };
        sound(&cage, &format!("round {round}, made"));
        if cage.is_closed() {
            assert!(six_volumes(&cage) > 0.0, "round {round}: a closed cage that looks inwards");
        }
        taken += 1;
        if cage.faces.len() > 400 {
            continue;
        }
        let mut now = cage;
        for step in 0..4 {
            match changed(&mut dice, &now) {
                Ok(next) => {
                    sound(&next, &format!("round {round}, step {step}"));
                    taken += 1;
                    now = next;
                }
                Err(error) => {
                    assert!(!error.text.is_empty());
                    refused += 1;
                }
            }
            if now.faces.len() > 400 {
                break;
            }
        }
        // Bodies take most of the time: of some cages that look outwards and do not cross themselves
        let outwards = now.is_closed() && six_volumes(&now) > 0.0;
        if round % 3 == 0 && now.faces.len() <= 100 && outwards && matches!(form::crossing(&now), Ok(None)) {
            bodies += usize::from(body_of(&now, &format!("round {round}, body")));
        }
    }
    assert!(taken > 500 && refused > 500 && bodies > 10, "{taken} taken, {refused} refused, {bodies} bodies");
}

/// The same for cages with T-junctions.
#[test]
fn random_t_junctions() {
    let mut dice = Dice::new(0x7_7eed);
    let mut taken = 0;
    for round in 0..60 {
        // A ring has no special points: faces can be divided anywhere
        let torus = ring(&Frame::WORLD, 20.0, 5.0, 8, 8, Meets::Cage).unwrap();
        let mut now = TCage::of(&torus).unwrap();
        for step in 0..3 {
            let faces = dice.numbers(now.faces.len());
            let cut = [Cut::First, Cut::Second, Cut::Both][dice.below(3) as usize];
            if let Ok(next) = now.divided(&faces, cut) {
                let what = format!("round {round}, step {step}");
                assert!(next.check().is_ok(), "{what}");
                match next.to_cage() {
                    Ok(cage) => sound(&cage, &what),
                    Err(error) => assert!(!error.text.is_empty(), "{what}"),
                }
                now = next;
                taken += 1;
            }
            if now.faces.len() > 60 {
                break;
            }
        }
    }
    assert!(taken > 20, "{taken} taken");
}
