// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies to call with, wrong numbers, and the run of a table.

use body::{Body, Mesh, Shapes, Topology, measure, topology};
use feature::{End, cone, cuboid};
use geom::Frame;
use num::{Error, Fault, Result, Vec3};

pub const NAN: f64 = f64::NAN;
pub const INF: f64 = f64::INFINITY;
/// Numbers that are no size of anything.
pub const BAD: [f64; 7] = [NAN, INF, -INF, 1e300, -1e300, -1.0, 0.0];

/// A block of 40 x 30 x 20 mm around the origin, a bar through it, a flat sheet across it, and a block in another table
/// of surfaces.
pub struct Fix {
    pub shapes: Shapes,
    pub block: Body,
    pub parts: Topology,
    pub bar: Body,
    pub sheet: Body,
    pub sheet_parts: Topology,
    pub other: Body,
    pub other_parts: Topology,
    pub empty: Body,
}

impl Fix {
    pub fn new() -> Fix {
        let mut shapes = Shapes::default();
        let block = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(40.0, 30.0, 20.0)).expect("a block");
        let parts = topology(&shapes, &block).expect("its faces");
        let end = |z: f64| End { centre: Vec3::new(0.0, 0.0, z), radius: 5.0 };
        let bar = cone(&mut shapes, end(-20.0), end(20.0)).expect("a bar");
        let flat = |x: f64, y: f64| Vec3::new(x, y, 2.0);
        let sheet = feature::sew(
            &mut shapes,
            &[vec![vec![flat(-30.0, -20.0), flat(30.0, -20.0), flat(30.0, 20.0), flat(-30.0, 20.0)]]],
        )
        .expect("a sheet");
        let sheet_parts = topology(&shapes, &sheet).expect("its face");
        let mut others = Shapes::default();
        // Surfaces that the first table does not have
        for turn in 0..40 {
            let at = Vec3::new(f64::from(turn), 0.0, 100.0);
            feature::sphere(&mut others, at, 2.0).expect("a ball");
        }
        let other = cuboid(&mut others, &Frame::WORLD, Vec3::new(7.0, 7.0, 7.0)).expect("a block");
        let other_parts = topology(&others, &other).expect("its faces");
        let empty = Body { mesh: Mesh::default(), solid: true };
        Fix { shapes, block, parts, bar, sheet, sheet_parts, other, other_parts, empty }
    }
}

/// Every point of a body is a number, every triangle has its points, a solid is closed and holds a volume above 0.
pub fn sound(shapes: &Shapes, body: &Body) -> std::result::Result<(), String> {
    let finite = |p: &Vec3| p.x.is_finite() && p.y.is_finite() && p.z.is_finite();
    if !body.mesh.points.iter().all(finite) {
        return Err("a point that is no number".into());
    }
    if body.mesh.triangles.is_empty() {
        return Ok(());
    }
    if body.solid {
        body.mesh.check().map_err(|why| why.to_string())?;
        let size = measure(shapes, body).map_err(|error| error.to_string())?;
        if !(size.volume > 0.0 && size.volume.is_finite() && size.area.is_finite()) {
            return Err(format!("a solid with the volume {}", size.volume));
        }
    }
    Ok(())
}

pub type Call = Box<dyn Fn(&mut Fix) -> Result<()>>;

/// The name of the call, a word that its error has to hold, and the call. An empty word stands for an input that has to
/// be taken. "?" stands for an input that may be taken or refused, but never ends in a fault of the kernel.
pub struct Table(pub Vec<(String, &'static str, Call)>);

impl Table {
    pub fn add(
        &mut self,
        name: impl Into<String>,
        word: &'static str,
        call: impl Fn(&mut Fix) -> Result<()> + 'static,
    ) {
        self.0.push((name.into(), word, Box::new(call)));
    }

    /// The same call with each of the wrong numbers.
    pub fn each(
        &mut self,
        name: &str,
        word: &'static str,
        numbers: &[f64],
        call: impl Fn(&mut Fix, f64) -> Result<()> + Clone + 'static,
    ) {
        for &number in numbers {
            let call = call.clone();
            self.add(format!("{name} {number:e}"), word, move |f| call(f, number));
        }
    }

    pub fn run(self) {
        let mut wrong = Vec::new();
        for (name, word, call) in self.0 {
            eprintln!("CALL {name}");
            let mut fix = Fix::new();
            let started = std::time::Instant::now();
            let result = call(&mut fix);
            eprintln!("TOOK {:.1} {name}", started.elapsed().as_secs_f64());
            match (result, word) {
                (Ok(()), "" | "?") => {}
                (Ok(()), _) => wrong.push(format!("{name}: taken, though wrong")),
                (Err(error), "?") if error.fault != Fault::Broken => {}
                (Err(error), "" | "?") => wrong.push(format!("{name}: refused: {:?} {error}", error.fault)),
                (Err(error), _) => {
                    let text = error.to_string();
                    if error.fault == Fault::Broken || !text.contains(word) {
                        wrong.push(format!("{name}: {:?} {text}", error.fault));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} calls answer otherwise:\n{}", wrong.len(), wrong.join("\n"));
    }
}

/// Small numbers from a fixed seed, the same on every computer.
pub struct Random(pub u64);

impl Random {
    pub fn next(&mut self, below: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % below as u64) as usize
    }

    /// An ordinary number, or now and then a wrong one.
    pub fn number(&mut self) -> f64 {
        const SOME: [f64; 17] =
            [1.0, 2.5, 5.0, 10.0, 12.0, 20.0, 0.3, 45.0, 0.0, -3.0, 1e-7, 1e-300, NAN, INF, -INF, 1e300, 1e9];
        SOME[self.next(SOME.len())]
    }

    pub fn vector(&mut self) -> Vec3 {
        Vec3::new(self.number(), self.number(), self.number())
    }

    /// Mostly a number that a body of this test has, sometimes one that it has not.
    pub fn index(&mut self) -> u32 {
        [0, 1, 2, 3, 4, 5, 6, 12, 99, u32::MAX][self.next(10)]
    }
}

/// Taken with sound bodies, or refused; never a fault of the kernel. For inputs of which some programs take some.
pub fn either<T>(f: &Fix, result: Result<T>, bodies: impl Fn(&T) -> Vec<&Body>) -> Result<()> {
    let made = result?;
    bodies(&made).into_iter().try_for_each(|body| sound(&f.shapes, body).map_err(Error::broken))
}

/// Numbers of faces and edges that a block does and does not have.
pub const PLACES: [u32; 6] = [0, 3, 6, 12, 99, u32::MAX];
