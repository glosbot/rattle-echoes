// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Triangles as fine as one wants: what they promise, on bodies of every kind.

#[path = "triangles/check.rs"]
mod check;
#[path = "triangles/shapes.rs"]
mod shapes;

use body::triangles::{Fineness, Pattern, Triangles};
use check::made;
use shapes::all;

/// The wishes that every body gets.
fn wishes() -> Vec<(&'static str, Fineness)> {
    let few = |distance: f64, degrees: f64| Fineness { distance, angle: degrees.to_radians(), ..Fineness::default() };
    vec![
        ("widest", Fineness::within(6.25)),
        ("wide", Fineness::within(0.3)),
        ("coarse", few(0.3, 40.0)),
        ("usual", few(0.05, 15.0)),
        ("fine", few(0.004, 8.0)),
        ("short", Fineness { longest: 3.0, ..few(0.1, 30.0) }),
        ("even", Fineness { longest: 2.5, pattern: Pattern::Even { growth: 1.3 }, ..few(0.1, 30.0) }),
        ("quads", Fineness { longest: 2.5, pattern: Pattern::Quads { growth: 1.3 }, ..few(0.1, 30.0) }),
    ]
}

#[test]
fn every_kind_of_body_with_every_kind_of_wish() {
    // `ONLY=ring` looks at one body, `ONLY=ring_even` at one wish of it
    let only = std::env::var("ONLY").unwrap_or_default();
    let mut wrong = Vec::new();
    for (name, shapes, body) in all() {
        for (wish, fineness) in wishes() {
            let full = format!("{name}_{wish}");
            if !full.starts_with(&only) {
                continue;
            }
            println!("{full}");
            let begin = std::time::Instant::now();
            let made = std::panic::catch_unwind(|| made(&shapes, &body, &fineness).1);
            let Ok(made) = made else {
                wrong.push(full);
                continue;
            };
            show(&full, &made);
            let (triangles, quads, time) = (made.triangles.len(), made.quads.len(), begin.elapsed());
            println!("    {triangles} + {quads} in {time:.0?}: {:.4?}", made.found);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Writes the pieces as an OBJ file when `TRIANGLES` names a folder, to look at them.
fn show(name: &str, made: &Triangles) {
    let Ok(folder) = std::env::var("TRIANGLES") else { return };
    let mut text = String::new();
    for p in &made.points {
        text += &format!("v {} {} {}\n", p.x, p.y, p.z);
    }
    let point = |corner: &u32| (made.corners[*corner as usize].point + 1).to_string();
    let line = |corners: &[u32]| format!("f {}\n", corners.iter().map(point).collect::<Vec<_>>().join(" "));
    made.triangles.iter().for_each(|t| text += &line(t));
    made.quads.iter().for_each(|q| text += &line(q));
    std::fs::write(format!("{folder}/{name}.obj"), text).unwrap();
}
