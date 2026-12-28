// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies in random places. The sums over all parts have to be the bodies again, whatever they look like.

use crate::*;
use body::partition::divide;
use feature::{Axis, End, cone, sphere, torus};

/// Always the same numbers.
struct Random(u64);

impl Random {
    fn next(&mut self, low: f64, high: f64) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        low + (high - low) * (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Now and then a whole number, so that things touch and lie on each other.
    fn place(&mut self) -> f64 {
        let x = self.next(-6.0, 6.0);
        if self.next(0.0, 1.0) < 0.5 { x.round() } else { x }
    }

    fn point(&mut self) -> Vec3 {
        Vec3::new(self.place(), self.place(), self.place())
    }

    fn body(&mut self, shapes: &mut Shapes) -> Body {
        let p = self.point();
        let mut size = || (self.next(2.0, 7.0) * 2.0).round() / 2.0;
        let (a, b, c) = (size(), size(), size());
        let way = [Vec3::X, Vec3::Y, Vec3::Z, Vec3::new(0.6, 0.0, 0.8)][self.next(0.0, 4.0) as usize];
        match self.next(0.0, 5.0) as usize {
            0 => cuboid(shapes, &Frame { origin: p, ..Frame::WORLD }, Vec3::new(a, b, c) * 1.5),
            1 => cone(shapes, End { centre: p, radius: a }, End { centre: p + way * (2.0 * b), radius: a }),
            2 => cone(shapes, End { centre: p, radius: a }, End { centre: p + way * (2.0 * b), radius: 0.5 * c }),
            3 => sphere(shapes, p, a),
            _ => torus(shapes, &Axis { origin: p, direction: way }, a + 1.0, 0.4 * a),
        }
        .expect("a body")
    }
}

#[test]
fn parts_of_random_bodies_are_the_bodies_again() {
    let from: u64 = std::env::var("SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let count: u64 = std::env::var("COUNT").ok().and_then(|s| s.parse().ok()).unwrap_or(12);
    let mut faults = Vec::new();
    for seed in from..from + count {
        let mut random = Random(0x9e37_79b9_7f4a_7c15 ^ (seed + 1).wrapping_mul(0x2545_f491_4f6c_dd1d));
        let mut shapes = Shapes::default();
        let bodies: Vec<Body> = (0..2 + seed % 3).map(|_| random.body(&mut shapes)).collect();
        let parts = match divide(&mut shapes, &bodies.iter().collect::<Vec<_>>()) {
            Ok(parts) => parts,
            Err(error) => {
                faults.push(format!("{seed}: {error}"));
                continue;
            }
        };
        let mut sums = vec![0.0; bodies.len()];
        for part in &parts.solids {
            match body::measure(&shapes, &part.body) {
                Ok(size) => part.from.iter().for_each(|&i| sums[i as usize] += size.volume),
                Err(error) => faults.push(format!("{seed}: a part of {:?}: {error}", part.from)),
            }
        }
        for (i, body) in bodies.iter().enumerate() {
            let whole = body::measure(&shapes, body).expect("a volume").volume;
            if (sums[i] - whole).abs() > 1e-5 * whole {
                faults.push(format!("{seed}: body {i} has {whole}, its parts {}", sums[i]));
            }
        }
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}
