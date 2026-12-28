// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A water tap between the pipe in the wall and a garden hose, all cut open: two kinds of pipe thread.

use super::{half, hexagon};
use crate::draw::rod;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Vec3, cut, join,
    solid::{End, cone, sphere},
    thread::{self, Finish, Side, Thread, find},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "tap_connection",
    name: "Water tap with hose union",
    about: "The tap screws into the wall fitting with a sealing pipe thread that lies on a slight cone, R 1/2 in Rc 1/2. \
            The hose is held by a fluted union nut with a parallel pipe thread inside, which turns freely on the thread \
            of the spout and presses a rubber washer tight.",
    look_at: "Look into the cut at both ends of the tap: the rounded crests of the pipe threads, outside and inside. \
              Turn the lever, or screw the union nut back to see the thread of the spout.",
    variants: &[
        "table of sizes: ISO metric, UN, pipe, trapezoid",
        "cut into the body: outside and inside, left and right, with run-out",
    ],
    settings: &[
        Setting::choice("spout", "Thread of the hose union", &["G 3/4", "G 1"]),
        Setting::count("back", "Union nut screwed back, turns", 0, 0, 3),
        Setting::angle("lever", "Turn of the lever", 0.0, 0.0, 90.0),
    ],
    build,
};

/// Where the parts stand along the pipe, from the face of the wall fitting.
const BALL: f64 = 28.0;
const END: f64 = 58.0;

fn along(x: f64) -> Vec3 {
    Vec3::X * x
}

/// The frame of a thread that runs along the pipe, one way or the other.
fn axis(x: f64, way: f64) -> Result<Frame> {
    Frame::new(along(x), Vec3::X * way, Vec3::Z).ok_or_else(|| Error::broken("the axis of a pipe thread"))
}

/// A round ring along the pipe.
fn tube(stage: &mut Stage, from: f64, to: f64, outer: f64, inner: f64) -> Result<Body> {
    let body = rod(&mut stage.shapes, along(from), along(to), outer)?;
    let bore = rod(&mut stage.shapes, along(from - 1.0), along(to + 1.0), inner)?;
    cut(&stage.shapes, &body, &[&bore])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let spout_size = find(values.choice("spout")?)?;
    let seal = find("R 1/2")?;
    let inner_seal = find("Rc 1/2")?;
    let spout_radius = spout_size.diameter / 2.0;
    let [gauge, useful] = thread::gauge(&seal).ok_or_else(|| Error::broken("no gauge length"))?;

    // Wall fitting: the sealing thread narrows into it.
    stage.step("Wall fitting", "A hexagon with a flange, the end of the water pipe in the wall.");
    let flange = rod(&mut stage.shapes, along(-27.0), along(-21.0), 22.0)?;
    let hex = hexagon(&mut stage.shapes, 30.0, 0.0, 21.0)?;
    let hex = lay(stage, &hex, -21.0)?;
    let block = join(&stage.shapes, &[&flange, &hex])?;
    let bore = rod(&mut stage.shapes, along(-30.0), along(1.0), 7.5)?;
    let block = cut(&stage.shapes, &block, &[&bore])?;
    stage.before("Wall fitting without thread", block.clone())?;
    stage
        .step("Rc 1/2 inside", "The inside thread of the pair, on a cone of 1:16 that gets narrower into the fitting.");
    let mut rc = Thread::new(axis(0.0, -1.0)?, inner_seal, Side::Inside, useful + 2.0)?;
    rc.finish = [Finish::Through, Finish::RunOut(3.0)];
    let wall = thread::cut(&mut stage.shapes, &block, &rc)?;

    // The tap.
    stage.step("Tap body", "A round body with a hexagon, a conical spigot for the wall and a spigot for the hose.");
    let pipe = Thread::new(axis(0.0, 1.0)?, seal.clone(), Side::Outside, useful - gauge)?;
    let cone_at = |h: f64| pipe.shape.major / 2.0 + seal.taper * h;
    let into_wall = cone(
        &mut stage.shapes,
        End { centre: along(-gauge), radius: cone_at(-gauge) },
        End { centre: along(useful - gauge), radius: cone_at(useful - gauge) },
    )?;
    let mut spigot = pipe.clone();
    (spigot.ends, spigot.finish) = ([-gauge, useful - gauge], [Finish::Through, Finish::RunOut(2.5)]);
    stage.step("R 1/2 outside", "Cut into the conical spigot, running out towards the hexagon.");
    let spigot = thread::cut(&mut stage.shapes, &into_wall, &spigot)?;
    let collar = hexagon(&mut stage.shapes, 26.0, 0.0, 9.0)?;
    let collar = lay(stage, &collar, useful - gauge)?;
    let barrel = rod(&mut stage.shapes, along(12.0), along(END - 14.0), 13.0)?;
    let neck = rod(&mut stage.shapes, along(END - 15.0), along(END), spout_radius)?;
    let dome = rod(&mut stage.shapes, Vec3::new(BALL, 0.0, 0.0), Vec3::new(BALL, 0.0, 19.0), 8.0)?;
    let body = join(&stage.shapes, &[&spigot, &collar, &barrel, &neck, &dome])?;
    let mut spout = Thread::new(axis(END, -1.0)?, spout_size.clone(), Side::Outside, 11.0)?;
    spout.finish = [Finish::Through, Finish::RunOut(2.5)];
    stage.step(
        "Thread of the spout",
        format!("{}: parallel, with round crests and roots, run out before the body of the tap.", spout_size.name),
    );
    let body = thread::cut(&mut stage.shapes, &body, &spout)?;
    let water = rod(&mut stage.shapes, along(-30.0), along(END + 1.0), 6.0)?;
    let cavity = sphere(&mut stage.shapes, along(BALL), 9.5)?;
    let stem = rod(&mut stage.shapes, along(BALL), Vec3::new(BALL, 0.0, 25.0), 3.5)?;
    let body = cut(&stage.shapes, &body, &[&water, &cavity, &stem])?;

    // The valve: a ball with a bore, turned by the lever.
    stage.step("Ball valve", "A ball with a bore on a spindle. Turning the lever by 90 degrees shuts the water off.");
    let turned = values.angle("lever")?;
    let ball = sphere(&mut stage.shapes, along(BALL), 9.3)?;
    let way = Vec3::new(-turned.cos(), -turned.sin(), 0.0);
    let through = rod(&mut stage.shapes, along(BALL) - way * 12.0, along(BALL) + way * 12.0, 5.5)?;
    let ball = cut(&stage.shapes, &ball, &[&through])?;
    let spindle = rod(&mut stage.shapes, Vec3::new(BALL, 0.0, 8.0), Vec3::new(BALL, 0.0, 26.0), 3.4)?;
    let ball = join(&stage.shapes, &[&ball, &spindle])?;
    let grip = Vec3::new(BALL, 0.0, 23.5);
    let lever = rod(&mut stage.shapes, grip, grip + way * 24.0, 3.0)?;
    let knob = sphere(&mut stage.shapes, grip + way * 24.0, 6.0)?;
    let hub = rod(&mut stage.shapes, Vec3::new(BALL, 0.0, 20.0), Vec3::new(BALL, 0.0, 27.0), 6.0)?;
    let lever = join(&stage.shapes, &[&hub, &lever, &knob])?;
    let lever = cut(&stage.shapes, &lever, &[&spindle])?;

    // The union nut with the thread inside, screwed back by whole turns.
    stage.step(
        "Union nut",
        format!(
            "{} inside: the same thread as on the spout, so the nut turns on it. A lip holds the hose end.",
            spout_size.name
        ),
    );
    let back = f64::from(values.count("back")?) * spout_size.pitch;
    let (open, lip) = (END - 10.0 + back, END + 6.5 + back);
    let outer = spout_radius + 5.0;
    let mut ring = tube(stage, open, lip + 3.5, outer, 9.6)?;
    let flutes = (0..16)
        .map(|i| {
            let angle = TAU * f64::from(i) / 16.0;
            let side = Vec3::new(0.0, angle.cos(), angle.sin()) * (outer + 1.2);
            rod(&mut stage.shapes, along(open + 2.0) + side, along(lip + 1.5) + side, 2.2)
        })
        .collect::<Result<Vec<_>>>()?;
    ring = cut(&stage.shapes, &ring, &flutes.iter().collect::<Vec<_>>())?;
    // The room for the washer and the collar of the hose end, above the crests of the thread.
    let room = rod(&mut stage.shapes, along(open + 8.0), along(lip), spout_radius - 0.6)?;
    ring = cut(&stage.shapes, &ring, &[&room])?;
    let mut inside = Thread::new(axis(END, -1.0)?, spout_size.clone(), Side::Inside, 1.0)?;
    inside.ends = [END - (open + 12.0), END - open];
    inside.finish = [Finish::Wall, Finish::Through];
    let ring = thread::cut(&mut stage.shapes, &ring, &inside)?;

    // Washer, hose end with ribs, hose and clamp.
    stage.step("Hose end", "A rubber washer, the hose end with its collar and three ribs, the hose and a clamp.");
    let washer = tube(stage, END + back, END + 2.0 + back, spout_radius - 1.6, 6.0)?;
    let start = END + 2.0 + back;
    let flange = rod(&mut stage.shapes, along(start), along(lip), spout_radius - 1.4)?;
    let stem = rod(&mut stage.shapes, along(start + 1.0), along(start + 40.0), 7.5)?;
    let mut parts = vec![flange, stem];
    for i in 0..3 {
        let from = start + 19.0 + 7.0 * f64::from(i);
        let rib = cone(
            &mut stage.shapes,
            End { centre: along(from), radius: 9.0 },
            End { centre: along(from + 5.0), radius: 7.3 },
        )?;
        parts.push(rib);
    }
    let end_piece = join(&stage.shapes, &parts.iter().collect::<Vec<_>>())?;
    let water = rod(&mut stage.shapes, along(start - 2.0), along(start + 42.0), 5.5)?;
    let end_piece = cut(&stage.shapes, &end_piece, &[&water])?;
    let hose = tube(stage, lip + 5.0, start + 62.0, 11.5, 7.5)?;
    let hose = cut(&stage.shapes, &hose, &[&end_piece])?;
    let clamp = tube(stage, start + 23.0, start + 31.0, 13.0, 11.5)?;

    stage.step("Cut open", "The front half of every part is taken away, only the lever stays whole.");
    let show = |stage: &mut Stage, name: &str, look, body: &Body| -> Result<()> {
        let open = half(&mut stage.shapes, body)?;
        stage.show(name, look, open)
    };
    show(stage, "Wall fitting", Look::Aluminium, &wall)?;
    show(stage, "Tap body", Look::Brass, &body)?;
    show(stage, "Ball", Look::Steel, &ball)?;
    stage.show("Lever", Look::Red, lever)?;
    show(stage, "Union nut", Look::Black, &ring)?;
    show(stage, "Washer", Look::Red, &washer)?;
    show(stage, "Hose end", Look::Brass, &end_piece)?;
    show(stage, "Hose", Look::Green, &hose)?;
    show(stage, "Clamp", Look::Steel, &clamp)?;
    stage.note("Pitch of the sealing thread", seal.pitch, "mm");
    stage.note("Pitch of the union thread", spout_size.pitch, "mm");
    Ok(())
}

/// A bar that stands on the z axis, laid along the pipe from a height on.
fn lay(stage: &mut Stage, body: &Body, from: f64) -> Result<Body> {
    let turn = echoes_kernel::Matrix { x: -Vec3::Z, y: Vec3::Y, z: Vec3::X, origin: along(from) };
    echoes_kernel::moved(&mut stage.shapes, body, &turn)
}
