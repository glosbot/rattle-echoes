// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The 141 small cases with exact answers in `kernel/cases`; the README there says what the lines mean.

use crate::shapes::{area, extent, v, volume};
use body::{Mesh, solid};
use num::Vec3;
use std::collections::HashMap;

/// How far the surface may be from its exact place, in millimetres: this times the area is what the volume may miss.
const NEAR: f64 = 1e-9;
/// The same where something is thinner than the kernel's tolerance, which it may leave out.
const NEAR_IF_THIN: f64 = 1e-6;

pub struct Case {
    pub name: String,
    /// Something in it is so thin that a kernel may leave it out: only the volume counts.
    pub thin: bool,
    /// The kind (solid, sheet or plane), the name and the mesh. That of a plane is a part which is larger than the body.
    pub inputs: Vec<(String, String, Mesh)>,
    pub answers: Vec<Answer>,
}

/// The line after `result`, and the lines below it: their first word and their numbers.
pub struct Answer {
    pub question: Vec<String>,
    lines: Vec<(String, Vec<f64>)>,
}

impl Answer {
    pub fn numbers(&self, word: &str) -> &[f64] {
        self.lines.iter().find(|line| line.0 == word).map_or(&[], |line| &line.1)
    }

    fn count(&self, word: &str) -> usize {
        self.numbers(word)[0] as usize
    }
}

pub fn read(text: &str) -> Case {
    let mut case = Case { name: String::new(), thin: false, inputs: Vec::new(), answers: Vec::new() };
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let numbers = |from: usize| words[from..].iter().map(|w| w.parse::<f64>().expect(line)).collect::<Vec<f64>>();
        match words[0] {
            "case" => case.name = words[1].to_string(),
            "thin" => case.thin = true,
            "why" | "end" => {}
            "solid" | "sheet" | "plane" => {
                let mesh =
                    if words[0] == "plane" { part_of_plane(&numbers(2), &case.inputs[0].2) } else { Mesh::default() };
                case.inputs.push((words[0].to_string(), words[1].to_string(), mesh));
            }
            "v" => {
                let n = numbers(1);
                case.inputs.last_mut().expect("a body").2.points.push(v(n[0], n[1], n[2]));
            }
            "t" => {
                let first = 100 * (case.inputs.len() as u32 - 1);
                let mesh = &mut case.inputs.last_mut().expect("a body").2;
                let t = numbers(1);
                mesh.triangles.push([t[0] as u32, t[1] as u32, t[2] as u32]);
                mesh.surfaces.push(first);
            }
            "result" => {
                let question = words[1..].iter().map(|w| w.to_string()).collect();
                case.answers.push(Answer { question, lines: Vec::new() });
            }
            word => case.answers.last_mut().expect("a result").lines.push((word.to_string(), numbers(1))),
        }
    }
    assert!(text.lines().last() == Some("end"), "{} is cut off", case.name);
    case
}

/// A part of the plane that is larger than the body. The plane is given by a point and a normal.
fn part_of_plane(plane: &[f64], body: &Mesh) -> Mesh {
    let (origin, normal) = (v(plane[0], plane[1], plane[2]), v(plane[3], plane[4], plane[5]).unit().expect("a normal"));
    let side = if normal.x.abs() < 0.6 { Vec3::X } else { Vec3::Y };
    let a = normal.cross(side).unit().expect("a direction");
    let b = normal.cross(a);
    let [low, high] = extent(body);
    let middle = (low + high) / 2.0;
    let middle = middle - normal * normal.dot(middle - origin);
    let size = (high - low).length();
    let points =
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| middle + a * (x * size) + b * (y * size));
    Mesh { points: points.to_vec(), triangles: vec![[0, 1, 2], [0, 2, 3]], surfaces: vec![200, 200] }
}

fn centre(mesh: &Mesh) -> Vec3 {
    let from = mesh.points[0];
    let sum = mesh.triangles.iter().fold(Vec3::ZERO, |sum, t| {
        let [a, b, c] = t.map(|i| mesh.points[i as usize] - from);
        sum + (a + b + c) * (a.dot(b.cross(c)) / 24.0)
    });
    from + sum / volume(mesh)
}

/// The volumes of the groups of triangles that hang together by edges where `same` holds.
fn groups(mesh: &Mesh, same: impl Fn(usize, usize) -> bool) -> Vec<f64> {
    let mut edges: HashMap<[u32; 2], usize> = HashMap::new();
    for (i, t) in mesh.triangles.iter().enumerate() {
        for k in 0..3 {
            edges.insert([t[k], t[(k + 1) % 3]], i);
        }
    }
    let mut seen = vec![false; mesh.triangles.len()];
    let mut volumes = Vec::new();
    for first in 0..seen.len() {
        if seen[first] {
            continue;
        }
        seen[first] = true;
        let (mut open, mut volume) = (vec![first], 0.0);
        while let Some(i) = open.pop() {
            let t = mesh.triangles[i];
            let [a, b, c] = t.map(|corner| mesh.points[corner as usize] - mesh.points[0]);
            volume += a.dot(b.cross(c)) / 6.0;
            for k in 0..3 {
                let next = edges[&[t[(k + 1) % 3], t[k]]];
                if !seen[next] && same(i, next) {
                    seen[next] = true;
                    open.push(next);
                }
            }
        }
        volumes.push(volume);
    }
    volumes
}

/// Closed empty spaces: shells that look inwards.
fn cavities(mesh: &Mesh) -> usize {
    groups(mesh, |_, _| true).iter().filter(|&&volume| volume < 0.0).count()
}

/// Flat faces, after neighbours in one plane are merged. An edge where the body touches itself divides a face.
fn faces(mesh: &Mesh) -> usize {
    let corners = |i: usize| mesh.triangles[i].map(|corner| mesh.points[corner as usize]);
    let place = |p: Vec3| [p.x, p.y, p.z].map(f64::to_bits);
    let mut uses: HashMap<[[u64; 3]; 2], usize> = HashMap::new();
    let edge = |a: Vec3, b: Vec3| {
        let (a, b) = (place(a), place(b));
        [a.min(b), a.max(b)]
    };
    for i in 0..mesh.triangles.len() {
        let [a, b, c] = corners(i);
        for (a, b) in [(a, b), (b, c), (c, a)] {
            *uses.entry(edge(a, b)).or_default() += 1;
        }
    }
    // Of two edges at the same place, the kernel divides one in the middle. So the other one is twice as long as a half.
    let single = |p: Vec3, q: Vec3| {
        let others = [(p, (p + q) / 2.0), (p, q * 2.0 - p), (q, p * 2.0 - q)];
        uses[&edge(p, q)] == 2 && !others.iter().any(|&(a, b)| uses.contains_key(&edge(a, b)))
    };
    let same = |i: usize, j: usize| {
        let ([a, b, c], other) = (corners(i), corners(j));
        let normal = (b - a).cross(c - a).unit().unwrap_or(Vec3::ZERO);
        let flat = other.iter().all(|&p| (p - a).dot(normal).abs() < NEAR);
        let both = [(a, b), (b, c), (c, a)].into_iter().find(|&(p, q)| other.contains(&p) && other.contains(&q));
        let [d, e, f] = other;
        flat && (e - d).cross(f - d).dot(normal) > 0.0 && both.is_some_and(|(p, q)| single(p, q))
    };
    groups(mesh, |i, j| same(i, j) || same(j, i)).len()
}

/// Everything that is not as it should be.
pub fn compare(mesh: &Mesh, answer: &Answer, bodies: &[&Mesh], thin: bool) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut check = |what: &str, got: f64, wanted: f64, near: f64| {
        // The other way round, a number that is no number would pass.
        if !((got - wanted).abs() <= near) {
            wrong.push(format!("{what} {got}, exactly {wanted}"));
        }
    };
    let surface = answer.numbers("area")[0];
    let near = if thin { NEAR_IF_THIN } else { NEAR };
    check("volume", volume(mesh), answer.numbers("volume")[0], near * surface.max(1e-3));
    if thin {
        return wrong;
    }
    check("area", area(mesh), surface, 100.0 * NEAR * surface.sqrt());
    if let [x, y, z] = *answer.numbers("centre")
        && !mesh.points.is_empty()
    {
        // What the surface may be off, seen from the middle, makes the centre wrong by this much.
        let [low, high] = extent(mesh);
        let near = NEAR * (1.0 + surface * (high - low).length() / answer.numbers("volume")[0]);
        let own = centre(mesh);
        for (got, wanted) in [(own.x, x), (own.y, y), (own.z, z)] {
            check("centre", got, wanted, near);
        }
        let wanted = answer.numbers("box");
        for (i, got) in [low.x, low.y, low.z, high.x, high.y, high.z].into_iter().enumerate() {
            check("box", got, wanted[i], 2.0 * NEAR);
        }
    }
    // Where a tool only touches the body from outside, the program that made the answers counts the place in the face as a
    // face of its own. The body must stay as it is there.
    let untouched =
        answer.question[0] == "cut" && (answer.numbers("volume")[0] / volume(bodies[0]) - 1.0).abs() < 1e-14;
    let flat = if untouched { faces(bodies[0]) } else { answer.count("faces") };
    let pieces = solid::pieces(mesh).unwrap();
    check("bodies", pieces.len() as f64, answer.count("bodies") as f64, 0.0);
    check("cavities", cavities(mesh) as f64, answer.count("cavities") as f64, 0.0);
    check("faces", faces(mesh) as f64, flat as f64, 0.0);
    let mut own: Vec<(f64, Vec3, f64)> = pieces.iter().map(|body| (volume(body), centre(body), area(body))).collect();
    for (_, n) in answer.lines.iter().filter(|line| line.0 == "body") {
        let wanted = v(n[1], n[2], n[3]);
        let fits = |body: &(f64, Vec3, f64)| {
            (body.0 - n[0]).abs() <= NEAR * body.2 && (body.1 - wanted).length() <= NEAR * (1.0 + body.2 * 100.0 / n[0])
        };
        match own.iter().position(fits) {
            Some(i) => _ = own.remove(i),
            None => wrong.push(format!("no body of {} at {wanted:?}", n[0])),
        }
    }
    wrong
}

#[test]
fn the_small_cases_have_their_exact_answers() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../cases");
    let files = std::fs::read_dir(folder).unwrap_or_else(|e| panic!("copy the cases beside rattle/, to {folder}: {e}"));
    let mut files: Vec<_> = files
        .map(|file| file.expect("a file").path())
        .filter(|file| file.extension().is_some_and(|end| end == "txt"))
        .collect();
    files.sort();
    assert!(files.len() > 100, "only {} cases", files.len());
    let (mut right, mut wrong) = (0, Vec::new());
    for file in files {
        let case = read(&std::fs::read_to_string(file).expect("a case"));
        for answer in &case.answers {
            let find = |name: &String| &case.inputs.iter().find(|input| input.1 == *name).expect("an input").2;
            let bodies: Vec<&Mesh> = answer.question[1..].iter().map(find).collect();
            let result = match answer.question[0].as_str() {
                "cut" => solid::cut(&[], bodies[0], &bodies[1..]),
                "join" => solid::join_all(&[], &bodies),
                "common" => solid::intersect(&[], bodies[0], bodies[1]),
                "behind" | "front" => match solid::split(&[], bodies[0], bodies[1]) {
                    Ok(solid::Split::Sides([behind, front])) => {
                        Ok(if answer.question[0] == "front" { front } else { behind })
                    }
                    Ok(solid::Split::Ends(end)) => panic!("{}: the sheet ends at {end:?}", case.name),
                    Err(fault) => Err(fault),
                },
                question => panic!("{}: what is {question}?", case.name),
            };
            let faults = match result {
                Ok(mesh) => mesh.check().err().into_iter().chain(compare(&mesh, answer, &bodies, case.thin)).collect(),
                Err(fault) => vec![fault.to_string()],
            };
            if faults.is_empty() {
                right += 1;
            } else {
                wrong.push(format!("{}, {}: {}", case.name, answer.question.join(" "), faults.join("; ")));
            }
        }
    }
    println!("{right} results right, {} wrong", wrong.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
