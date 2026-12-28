// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The small cases with exact answers in `kernel/cases` (its README explains the lines). Where all
//! bodies of a result are straight prisms, they are extruded here again from the outline of their upper end.

use crate::outlines::*;
use body::{Body, Mesh, Shapes, measure};
use geom::Frame;
use num::Vec3;
use sketch::Border;
use std::collections::{BTreeMap, HashMap, HashSet};

struct Answer {
    question: Vec<String>,
    lines: HashMap<String, Vec<f64>>,
}

struct Case {
    thin: bool,
    solids: HashMap<String, Mesh>,
    answers: Vec<Answer>,
}

fn read(text: &str) -> Case {
    let mut case = Case { thin: false, solids: HashMap::new(), answers: Vec::new() };
    let mut name = String::new();
    let mut solid = false;
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let numbers = || words[1..].iter().map(|word| word.parse::<f64>().expect(line)).collect::<Vec<f64>>();
        match words[0] {
            "case" | "why" | "end" | "body" => {}
            "thin" => case.thin = true,
            "solid" | "sheet" | "plane" => (solid, name) = (words[0] == "solid", words[1].to_string()),
            // Nothing here is made from sheets.
            "v" | "t" if !solid => {}
            "v" => case.solids.entry(name.clone()).or_default().points.push({
                let n = numbers();
                Vec3::new(n[0], n[1], n[2])
            }),
            "t" => {
                let n = numbers();
                let mesh = case.solids.get_mut(&name).expect("points come first");
                mesh.triangles.push([n[0] as u32, n[1] as u32, n[2] as u32]);
                mesh.surfaces.push(0);
            }
            "result" => case.answers.push(Answer {
                question: words[1..].iter().map(|word| word.to_string()).collect(),
                lines: HashMap::new(),
            }),
            word => _ = case.answers.last_mut().expect("a result").lines.insert(word.to_string(), numbers()),
        }
    }
    assert!(text.lines().last() == Some("end"), "a file is cut off");
    case
}

/// The frame, the borders and both ends of a mesh that is a straight prism along an axis.
fn outline(mesh: &Mesh) -> Option<(Frame, Vec<Border>, f64, f64)> {
    let axes = [(Vec3::Z, Vec3::X), (Vec3::X, Vec3::Y), (Vec3::Y, Vec3::Z)];
    axes.into_iter().find_map(|(z, x)| {
        let place = Frame::new(Vec3::ZERO, z, x)?;
        let points: Vec<Vec3> = mesh.points.iter().map(|p| place.local(*p)).collect();
        let low = points.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
        let high = points.iter().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max);
        let level = |height: f64| {
            let places = points.iter().filter(|p| p.z == height).map(|p| (p.x.to_bits(), p.y.to_bits()));
            places.collect::<HashSet<_>>()
        };
        if points.iter().any(|p| p.z != low && p.z != high) || level(low) != level(high) {
            return None;
        }
        let mut edges = BTreeMap::new();
        for t in mesh.triangles.iter().filter(|t| t.iter().all(|i| points[*i as usize].z == high)) {
            for k in 0..3 {
                edges.insert((t[k], t[(k + 1) % 3]), ());
            }
        }
        let mut open: BTreeMap<u32, u32> =
            edges.keys().filter(|(a, b)| !edges.contains_key(&(*b, *a))).copied().collect();
        let mut borders = Vec::new();
        while let Some((&first, _)) = open.iter().next() {
            let mut corners = Vec::new();
            let mut at = first;
            while let Some(next) = open.remove(&at) {
                corners.push(v(points[at as usize].x, points[at as usize].y));
                at = next;
            }
            borders.push(polygon(&corners));
        }
        Some((place, borders, low, high))
    })
}

fn compare(body: &Body, answer: &Answer, thin: bool) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut check = |what: &str, got: f64, wanted: f64, near: f64| {
        // The other way round, a number that is no number would pass.
        if !((got - wanted).abs() <= near) {
            wrong.push(format!("{what} {got}, exactly {wanted}"));
        }
    };
    let (wanted, surface) = (answer.lines["volume"][0], answer.lines["area"][0]);
    if body.mesh.triangles.is_empty() {
        check("volume", 0.0, wanted, if thin { 1e-6 * surface } else { 0.0 });
        return wrong;
    }
    let solid = size(&body.mesh);
    check("volume", solid.volume, wanted, if thin { 1e-6 } else { 1e-9 } * surface);
    if thin || wanted == 0.0 {
        return wrong;
    }
    check("area", solid.area, surface, 1e-7 * surface.sqrt());
    let bounds = measure::bounds(&body.mesh, &Frame::WORLD).expect("a box");
    let size = (bounds.max - bounds.min).length();
    let near = 1e-9 * (1.0 + surface * size / wanted);
    let of = |p: Vec3| [p.x, p.y, p.z];
    for (got, wanted) in of(solid.centre).into_iter().zip(&answer.lines["centre"]) {
        check("centre", got, *wanted, near);
    }
    for (got, wanted) in of(bounds.min).into_iter().chain(of(bounds.max)).zip(&answer.lines["box"]) {
        check("box", got, *wanted, 2e-9);
    }
    let pieces = body::pieces(body).expect("pieces");
    check("bodies", pieces.len() as f64, answer.lines["bodies"][0], 0.0);
    wrong
}

#[test]
fn extruded_prisms_have_the_exact_answers() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../cases");
    let files = std::fs::read_dir(folder).unwrap_or_else(|e| panic!("copy the cases beside rattle/, to {folder}: {e}"));
    let mut files: Vec<_> = files
        .map(|file| file.expect("a file").path())
        .filter(|file| file.extension().is_some_and(|end| end == "txt"))
        .collect();
    files.sort();
    let (mut extruded, mut right, mut other, mut wrong) = (0, 0, 0, Vec::new());
    for file in files {
        let case = read(&std::fs::read_to_string(&file).expect("a case"));
        let file = file.file_stem().expect("a name").to_string_lossy().to_string();
        let mut shapes = Shapes::default();
        let mut bodies = HashMap::new();
        for (name, mesh) in &case.solids {
            let Some((place, borders, low, high)) = outline(mesh) else { continue };
            match push(&mut shapes, place, &borders, low, high) {
                Ok(body) => {
                    let [own, drawn] = [&body.mesh, mesh].map(|mesh| size(mesh));
                    near(own.volume, drawn.volume, 1e-12 * drawn.volume);
                    near(own.area, drawn.area, 1e-12 * drawn.area);
                    extruded += 1;
                    bodies.insert(name.clone(), body);
                }
                Err(e) => wrong.push(format!("{file}, {name}: {e}")),
            }
        }
        for answer in &case.answers {
            let operands: Vec<&Body> = answer.question[1..].iter().filter_map(|name| bodies.get(name)).collect();
            if operands.len() + 1 < answer.question.len() {
                other += 1;
                continue;
            }
            let result = match answer.question[0].as_str() {
                "cut" => body::cut(&shapes, operands[0], &operands[1..]),
                "join" => body::join(&shapes, &operands),
                "common" => body::intersect(&shapes, operands[0], operands[1]),
                word => panic!("{word} has solids only?"),
            };
            let faults = match result {
                Ok(body) => compare(&body, answer, case.thin),
                Err(e) => vec![e.to_string()],
            };
            if faults.is_empty() {
                right += 1;
            } else {
                wrong.push(format!("{file}, {}: {}", answer.question.join(" "), faults.join("; ")));
            }
        }
    }
    println!("{extruded} bodies extruded, {right} results right, {other} with other bodies left out");
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
    assert!(extruded > 150 && right > 300, "only {extruded} bodies and {right} results");
}
