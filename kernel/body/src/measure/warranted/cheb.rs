// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Polynomials over a step from -1 to 1 as sums of Chebyshev's, and how large they are beside the real line.

use std::f64::consts::PI;

/// So many places tell a polynomial: its degree is one less.
pub(super) const NODES: usize = 8;

/// The radii of the ellipses around the step, as the sum of their half axes, on which functions are bounded. An
/// integral or an interpolation is as exact as the best of them says. The large ones are for polynomials.
pub(super) const ELLIPSES: [f64; 13] = [1.2, 1.5, 2.0, 3.0, 4.5, 7.0, 11.0, 18.0, 30.0, 60.0, 1e3, 1e6, 1e9];

/// The larger half axis of the ellipse with the foci -1 and 1 and this radius. On it |T_k| is at most `wide(radius^k)`.
pub(super) fn wide(radius: f64) -> f64 {
    0.5 * (radius + 1.0 / radius)
}

/// Its smaller half axis: so far does it reach beside the real line.
pub(super) fn high(radius: f64) -> f64 {
    0.5 * (radius - 1.0 / radius)
}

/// The sum of `self.0[k]` times T_k.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Cheb(pub [f64; NODES]);

impl Cheb {
    pub fn constant(value: f64) -> Cheb {
        Cheb::line(value, value)
    }

    /// From one value at -1 to another at 1.
    pub fn line(from: f64, to: f64) -> Cheb {
        let mut own = [0.0; NODES];
        own[0] = 0.5 * (from + to);
        own[1] = 0.5 * (to - from);
        Cheb(own)
    }

    /// The place of a node, from -1 to 1; the first and the last are the ends.
    pub fn node(i: usize) -> f64 {
        lobatto(i, NODES)
    }

    /// Through values at the nodes.
    pub fn through(values: &[f64; NODES]) -> Cheb {
        let last = NODES - 1;
        let mut own = [0.0; NODES];
        for (k, own) in own.iter_mut().enumerate() {
            let term = |i: usize| {
                let half = if i == 0 || i == last { 0.5 } else { 1.0 };
                // Node i lies at -cos(π i / last).
                let sign = if k % 2 == 1 { -1.0 } else { 1.0 };
                sign * half * values[i] * (PI * (i * k % (2 * last)) as f64 / last as f64).cos()
            };
            let sum: f64 = (0..NODES).map(term).sum();
            *own = sum * if k == 0 || k == last { 1.0 } else { 2.0 } / last as f64;
        }
        Cheb(own)
    }

    pub fn at(&self, t: f64) -> f64 {
        // Clenshaw's sum.
        let (mut b, mut c) = (0.0, 0.0);
        for &own in self.0[1..].iter().rev() {
            (b, c) = (own + 2.0 * t * b - c, b);
        }
        self.0[0] + t * b - c
    }

    /// The derivative.
    pub fn slope(&self) -> Cheb {
        let mut own = [0.0; NODES];
        for k in (1..NODES).rev() {
            let beyond = if k + 1 < NODES { own[k + 1] } else { 0.0 };
            own[k - 1] = beyond + 2.0 * k as f64 * self.0[k];
        }
        own[0] *= 0.5;
        Cheb(own)
    }

    /// The same between two of its places, again over -1 to 1.
    pub fn part(&self, from: f64, to: f64) -> Cheb {
        if from == -1.0 && to == 1.0 {
            return *self;
        }
        Cheb::through(&std::array::from_fn(|i| self.at(between(from, to, Cheb::node(i)))))
    }

    pub fn plus(&self, shift: f64) -> Cheb {
        let mut own = *self;
        own.0[0] += shift;
        own
    }

    pub fn middle(&self) -> f64 {
        self.0[0]
    }

    /// How far the values on an ellipse can be from `middle`. A radius of 1 is the step itself.
    pub fn reach(&self, radius: f64) -> f64 {
        let mut power = 1.0;
        let mut sum = 0.0;
        for own in &self.0[1..] {
            power *= radius;
            // Nothing times an endless power is nothing.
            if *own != 0.0 {
                sum += own.abs() * wide(power);
            }
        }
        sum
    }
}

/// The place in a step that belongs to one between -1 and 1. The ends are met exactly.
pub(super) fn between(from: f64, to: f64, t: f64) -> f64 {
    if t == 1.0 { to } else { from + (to - from) * (0.5 * (t + 1.0)) }
}

/// The i-th of `count` places at which Chebyshev's polynomials turn.
pub(super) fn lobatto(i: usize, count: usize) -> f64 {
    if i == 0 {
        -1.0
    } else if i + 1 == count {
        1.0
    } else {
        -(PI * i as f64 / (count - 1) as f64).cos()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_polynomial_of_degree_seven() {
        let f = |t: f64| 3.0 - t + 2.0 * t.powi(3) - 0.5 * t.powi(7);
        let slope = |t: f64| -1.0 + 6.0 * t.powi(2) - 3.5 * t.powi(6);
        let own = Cheb::through(&std::array::from_fn(|i| f(Cheb::node(i))));
        let part = own.part(-0.25, 0.5);
        for i in 0..=20 {
            let t = f64::from(i) / 10.0 - 1.0;
            assert!((own.at(t) - f(t)).abs() < 1e-14);
            assert!((own.slope().at(t) - slope(t)).abs() < 1e-13);
            assert!((part.at(t) - f(between(-0.25, 0.5, t))).abs() < 1e-14);
            assert!((own.at(t) - own.middle()).abs() <= own.reach(1.0));
        }
    }

    #[test]
    fn the_reach_holds_on_the_ellipse() {
        // t² on the ellipse with radius 2: the point farthest from 1/2 is its tip at 1.25.
        let own = Cheb::through(&std::array::from_fn(|i| Cheb::node(i).powi(2)));
        assert!((own.reach(2.0) - (1.25f64.powi(2) - 0.5 + 0.5625)).abs() < 1e-13 || own.reach(2.0) >= 1.0625);
        assert!((own.reach(2.0) - 0.5 * wide(4.0)).abs() < 1e-13);
    }
}
