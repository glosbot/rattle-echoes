// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Mixtures of ordinary and wrong values, drawn with fixed random numbers. Whatever comes back as an answer is sound.

use crate::cube;
use body::measure::{Tree, exact_inertia};
use body::{Body, Sections, Shapes, common_near, cut_near, join_near, measure};
use feature::{End, cone, sphere};
use geom::Frame;
use num::{Matrix, Vec3};

/// A small generator of its own (xorshift), so that every run draws the same.
struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn of(&mut self, list: &[f64]) -> f64 {
        list[(self.next() % list.len() as u64) as usize]
    }
}

/// Places for a tool beside a cube of 10 mm: ordinary ones, touching ones and ones that are none.
const PLACES: [f64; 10] = [0.0, 2.5, 5.0, -5.0, 7.0, 12.0, 1e-9, 4.999999, f64::NAN, f64::INFINITY];
const NEARS: [f64; 8] = [1e-6, 1e-4, 0.005, 0.0, -1.0, 1.0, f64::NAN, f64::INFINITY];
const HEIGHTS: [f64; 8] = [0.0, 1.0, 5.0, -5.0, 1e300, f64::NAN, f64::NEG_INFINITY, 4.999];

/// A solid that came back: closed, with a finite volume that is not below 0.
fn is_sound(shapes: &Shapes, body: &Body, what: &str) {
    if body.mesh.triangles.is_empty() {
        return;
    }
    body.mesh.check().unwrap_or_else(|why| panic!("{what}: {why}"));
    let size = measure(shapes, body).unwrap_or_else(|why| panic!("{what}: {why}"));
    assert!(size.volume > 0.0 && size.volume.is_finite(), "{what}: {}", size.volume);
    let moments = exact_inertia(shapes, body).unwrap_or_else(|why| panic!("{what}: {why}"));
    assert!(moments.main_axes().iter().all(|(value, _)| *value > 0.0), "{what}: {moments:?}");
}

#[test]
fn what_comes_back_is_sound() {
    let mut draw = Numbers(0x2545_f491_4f6c_dd1d);
    let mut shapes = Shapes::default();
    let block = cube(&mut shapes);
    let (mut answers, mut errors) = (0, 0);
    for round in 0..60 {
        let at = Vec3::new(draw.of(&PLACES), draw.of(&PLACES), draw.of(&PLACES));
        let end = |z: f64| End { centre: at + Vec3::Z * z, radius: 3.0 };
        let tool = if round % 2 == 0 {
            cone(&mut shapes, end(-4.0), end(4.0))
        } else {
            sphere(&mut shapes, at, draw.of(&[0.5, 3.0, 5.0, 8.0, 0.0, -1.0, f64::NAN]))
        };
        let Ok(tool) = tool else {
            errors += 1;
            continue;
        };
        let near = draw.of(&NEARS);
        let found = match round % 3 {
            0 => cut_near(&shapes, &block, &[&tool], near),
            1 => join_near(&shapes, &[&block, &tool], near),
            _ => common_near(&shapes, &[&block, &tool], near),
        };
        match found {
            Ok(body) => {
                answers += 1;
                is_sound(&shapes, &body, &format!("round {round}"));
                let height = draw.of(&HEIGHTS);
                if !body.mesh.triangles.is_empty() {
                    let cuts = Sections::new(&shapes, &body, &Frame::WORLD).and_then(|cuts| cuts.at(height));
                    assert_eq!(cuts.is_ok(), height.is_finite(), "round {round}: section at {height}");
                    let tree = Tree::new(&body.mesh).unwrap();
                    let p = Vec3::new(draw.of(&PLACES), draw.of(&HEIGHTS), 0.0);
                    assert_eq!(tree.place(p, 0.0).is_some(), p.is_finite(), "round {round} at {p:?}");
                    assert!(body::measure::bounds(&body.mesh, &Frame::WORLD).unwrap().size().is_finite());
                    let turned = Matrix { origin: p, ..Matrix::IDENTITY };
                    let thing = body::measure::Thing::Point(Vec3::ZERO);
                    let gap = body::measure::apart(&thing, &thing, &turned);
                    // Places that are too far for the facets are a limit; none that is no number goes through.
                    assert!(p.is_finite() || gap.is_err(), "round {round} at {p:?}");
                }
            }
            Err(error) => {
                errors += 1;
                assert!(!error.text.is_empty(), "round {round}");
            }
        }
    }
    assert!(answers > 5 && errors > 5, "{answers} answers, {errors} errors");
}
