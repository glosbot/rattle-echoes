// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Threads, coils and springs: `cargo run --release -p show --example threads FOLDER`.

use body::Shapes;
use feature::thread::{Family, Finish, Fit, Side, Thread, cut, find, rod, shown, sizes};
use feature::{
    Across, Beside, Coil, CoilSize, End, Hook, Spring, SpringEnd, Wire, coil, compression, cone, cuboid, tension, wire,
};
use geom::Frame;
use num::{Result, Vec3};
use show::Show;

/// A place beside the others.
fn beside(x: f64) -> Frame {
    Frame { origin: Vec3::X * x, ..Frame::WORLD }
}

fn pin(shapes: &mut Shapes, at: &Frame, ends: [f64; 2], radius: f64) -> Result<body::Body> {
    let end = |height: f64| End { centre: at.point(Vec3::Z * height), radius };
    cone(shapes, end(ends[0]), end(ends[1]))
}

/// The part of a body behind the plane of x and z: so one sees into it.
fn half(shapes: &mut Shapes, body: &body::Body) -> Result<body::Body> {
    let front = Frame { origin: Vec3::Y * -500.0, ..Frame::WORLD };
    let front = cuboid(shapes, &front, Vec3::new(1000.0, 1000.0, 1000.0))?;
    body::cut(shapes, body, &[&front])
}

/// A pin with a thread.
fn bolt(shapes: &mut Shapes, at: &Frame, name: &str, left: bool, finish: [Finish; 2]) -> Result<body::Body> {
    let size = find(name)?;
    let length = 6.0 * size.pitch;
    let mut thread = Thread::new(*at, size, Side::Outside, length)?;
    (thread.left, thread.finish) = (left, finish);
    if name.starts_with("R ") {
        return rod(shapes, &thread, [0.0; 2]); // the thread lies on a cone
    }
    let blank = pin(shapes, at, [0.0, 1.5 * length], thread.crest_diameter()? / 2.0)?;
    cut(shapes, &blank, &thread)
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut show = Show::new()?;
    show.from(Vec3::new(0.2, -1.6, 0.6));
    threads(&mut show)?;
    coils(&mut show)?;
    springs(&mut show)?;
    Ok(())
}

fn threads(show: &mut Show) -> Result<()> {
    let table = "table of sizes: ISO metric, UN, pipe, trapezoid";
    let run = [Finish::Through, Finish::RunOut(4.0)];
    let mut shapes = Shapes::default();
    let mut all = Vec::new();
    for (i, name) in ["M20", "3/4-10 UNC", "G 1/2", "R 1/2", "Tr 20x4"].iter().enumerate() {
        all.push(bolt(&mut shapes, &beside(30.0 * i as f64), name, false, run)?);
    }
    show.add("thread", table, &shapes, &all.iter().collect::<Vec<_>>())?;
    let mut others = Vec::new();
    for (i, name) in ["3/4-6 ACME", "Sq 20x4", "Sq 20x8 P4", "S 20x4", "Rd 20x1/8"].iter().enumerate() {
        others.push(bolt(&mut shapes, &beside(30.0 * i as f64), name, false, run)?);
    }
    show.add(
        "thread",
        "ACME, square with one and two starts, buttress, round",
        &shapes,
        &others.iter().collect::<Vec<_>>(),
    )?;
    let count: usize = [Family::Metric, Family::Unified, Family::Pipe, Family::TaperedPipe, Family::Trapezoid]
        .iter()
        .map(|family| sizes(*family).map(|all| all.len()))
        .sum::<Result<usize>>()?;
    println!("{count} sizes in the first five tables");

    // Smooth beside cut
    let mut shapes = Shapes::default();
    let size = find("M20")?;
    let smooth = pin(&mut shapes, &beside(0.0), [0.0, 30.0], 10.0)?;
    let words = shown(&shapes, &smooth, &Thread::new(beside(0.0), size.clone(), Side::Outside, 20.0)?, "6g")?;
    println!(
        "shown only by its data: {}, diameter {}, whole from {} to {}",
        words.text, words.wall, words.whole[0], words.whole[1]
    );
    // The two circles of the drawing as thin rings beside the pin
    let mut rings = Vec::new();
    for circle in &words.ground {
        let geom::Curve::Circle { frame, radius } = &circle.curve else { continue };
        let axis = feature::Axis { origin: frame.origin + Vec3::X * 25.0, direction: frame.z };
        rings.push(feature::torus(&mut shapes, &axis, *radius, 0.15)?);
    }
    show.add("thread", "shown only by its data", &shapes, &[&smooth, &rings[0], &rings[1]])?;

    let variant = "cut into the body: outside and inside, left and right, with run-out";
    let mut shapes = Shapes::default();
    let right = bolt(&mut shapes, &beside(0.0), "M20", false, [Finish::RunOut(4.0); 2])?;
    let left = bolt(&mut shapes, &beside(28.0), "M20", true, [Finish::Through, Finish::Wall])?;
    let mut nuts = Vec::new();
    for (i, left) in [false, true].into_iter().enumerate() {
        let at = beside(60.0 + 32.0 * i as f64);
        let mut thread = Thread::new(at, size.clone(), Side::Inside, 15.0)?;
        (thread.left, thread.finish) = (left, [Finish::Through, Finish::RunOut(4.0)]);
        let block =
            cuboid(&mut shapes, &Frame { origin: at.origin + Vec3::Z * 11.0, ..at }, Vec3::new(28.0, 28.0, 22.0))?;
        let nut = cut(&mut shapes, &block, &thread)?;
        nuts.push(half(&mut shapes, &nut)?);
    }
    show.add("thread", variant, &shapes, &[&right, &left, &nuts[0], &nuts[1]])?;

    // A bolt in its nut, both cut open
    let mut shapes = Shapes::default();
    let mut thread = Thread::new(beside(0.0), size.clone(), Side::Outside, 24.0)?;
    thread.shape = size.made(Side::Outside, "6g", Fit::Tight)?;
    thread.air = 0.15;
    let bolt = rod(&mut shapes, &thread, [1.5, 1.5])?;
    let mut inside = Thread { side: Side::Inside, shape: size.made(Side::Inside, "6H", Fit::Tight)?, ..thread.clone() };
    (inside.ends, inside.finish) = ([4.0, 20.0], [Finish::Through; 2]);
    let place = Frame { origin: Vec3::Z * 12.0, ..Frame::WORLD };
    let block = cuboid(&mut shapes, &place, Vec3::new(30.0, 30.0, 16.0))?;
    let nut = cut(&mut shapes, &block, &inside)?;
    let bodies = [half(&mut shapes, &bolt)?, half(&mut shapes, &nut)?];
    show.add("thread", "bolt in its nut with a gap for printing, cut open", &shapes, &[&bodies[0], &bodies[1]])
}

fn coils(show: &mut Show) -> Result<()> {
    let mut shapes = Shapes::default();
    let kinds = [Wire::Round(4.0), Wire::Square(4.0), Wire::TipOut(4.0), Wire::TipIn(4.0), Wire::Round(4.0)];
    let mut all = Vec::new();
    for (i, kind) in kinds.into_iter().enumerate() {
        let size = match i {
            0 => CoilSize::TurnsHeight { turns: 4.0, height: 30.0 },
            1 => CoilSize::TurnsPitch { turns: 4.0, pitch: 7.5 },
            _ => CoilSize::HeightPitch { height: 30.0, pitch: 7.5 },
        };
        let (borders, taper) = ([wire(kind, Beside::On)?], if i == 4 { -0.2 } else { 0.0 });
        let axis = beside(32.0 * i as f64);
        let step = Coil { axis, borders: &borders, radius: 10.0, size, taper, across: Across::Wire, left: i == 3 };
        all.push(coil(&mut shapes, &step)?);
    }
    let variant = "spring with round, square or triangular section; by turns and height, turns and pitch, height and pitch; with a taper";
    show.add("coil", variant, &shapes, &all.iter().collect::<Vec<_>>())?;
    let mut shapes = Shapes::default();
    let borders = [wire(Wire::Square(3.0), Beside::On)?];
    let size = CoilSize::Spiral { turns: 4.0, pitch: 5.0 };
    let step = Coil {
        axis: Frame::WORLD,
        borders: &borders,
        radius: 5.0,
        size,
        taper: 0.0,
        across: Across::Axis,
        left: false,
    };
    let spiral = coil(&mut shapes, &step)?;
    show.from(Vec3::new(0.3, -1.0, 1.6)).add("coil", "flat spiral", &shapes, &[&spiral])?;
    show.from(Vec3::new(0.2, -1.6, 0.6));
    Ok(())
}

fn springs(show: &mut Show) -> Result<()> {
    let mut shapes = Shapes::default();
    let closed = SpringEnd::Closed { turns: 1.0, gap: 0.05 };
    let mut all = Vec::new();
    for (i, (end, ground)) in
        [(SpringEnd::Open, false), (SpringEnd::Open, true), (closed, false), (closed, true)].into_iter().enumerate()
    {
        let spring = Spring { axis: beside(26.0 * i as f64), wire: 2.5, diameter: 16.0, left: false };
        all.push(compression(&mut shapes, &spring, 5.0, 45.0, end, ground)?);
    }
    show.add(
        "coil",
        "compression spring, open and closed, as cut and ground",
        &shapes,
        &all.iter().collect::<Vec<_>>(),
    )?;
    let mut shapes = Shapes::default();
    let hooks = [Hook::Side(5.0), Hook::Centre { bend: 3.0, rise: 7.0, angle: 5.0 }, Hook::Leg(14.0)];
    let mut all = Vec::new();
    for (i, hook) in hooks.into_iter().enumerate() {
        let spring = Spring { axis: beside(28.0 * i as f64), wire: 2.0, diameter: 14.0, left: false };
        all.push(tension(&mut shapes, &spring, 9.25, 0.05, [hook; 2])?);
    }
    show.add("coil", "tension spring with hooks, torsion spring with legs", &shapes, &all.iter().collect::<Vec<_>>())
}
