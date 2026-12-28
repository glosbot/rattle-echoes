// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A lantern throws a star in a ring, drawn on a small pane, onto a ball and the wall behind it.

use super::throw::{closed, line, off, places, thrown};
use crate::draw::{block, dots, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    join,
    solid::sphere,
    view::Throw,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "lantern",
    name: "Lantern that throws a star onto a ball",
    about: "A star in a ring is drawn on a pane before a lantern. Thrown from the lamp point, the star lands large on the \
            ball, and the ring passes the ball and lands on the wall. The rays also meet the far side of the ball and the \
            back of the wall: these curves are given too, and the switch shows them.",
    look_at: "Follow the thin rays from the lamp through the pane: they end at the tips of the blue star on the ball and on \
              the blue ring on the wall. Move the pane, and the ring on the wall changes its size.",
    variants: &["along a direction or from a point, onto all faces that are met"],
    settings: &[
        Setting::length("star", "Size of the drawn star", 12.0, 9.0, 13.0),
        Setting::length("pane", "Distance from the pane to the wall", 175.0, 165.0, 180.0),
        Setting::length("ball", "Radius of the ball", 40.0, 36.0, 42.0),
        Setting::switch("far", "Show what the rays meet further on", false),
    ],
    build,
};

/// The middle of the ball, the face of the wall, and the radius of the drawn ring.
const BALL: Vec3 = Vec3::new(0.0, 0.0, 96.0);
const WALL: f64 = 70.0;
const RING: f64 = 26.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (star, radius, far) = (values.number("star")?, values.number("ball")?, values.is_on("far")?);
    let pane = WALL - values.number("pane")?;
    // The lamp point stands 230 mm before the ball, to the left and a little higher.
    let out = Vec3::new(-0.35, -1.0, 0.25);
    let lamp = BALL + out * (230.0 / out.length());
    let way = (BALL - lamp) * (1.0 / 230.0);
    let middle = lamp + (BALL - lamp) * ((pane - lamp.y) / (BALL.y - lamp.y));

    stage.step("Ball and wall", "A ball on a thin stem, and behind it a floor with a plain wall.");
    let ball = sphere(&mut stage.shapes, BALL, radius)?;
    let room = room(&mut stage.shapes, BALL.z - radius)?;
    stage.show("Ball", Look::White, ball.clone())?;
    stage.show("Wall and stem", Look::Grey, room.clone())?;

    stage.step("Lantern and pane", "The lamp point of the lantern, and before it a pane with a star in a ring.");
    let lantern = lantern(&mut stage.shapes, lamp, way)?;
    stage.show("Lantern", Look::Black, lantern)?;
    let bulb = dots(&mut stage.shapes, &[lamp], 13.0)?;
    stage.show("Lamp point", Look::Yellow, bulb)?;
    let flat = |angle: f64, size: f64| middle + Vec3::new(angle.cos(), 0.0, angle.sin()) * size;
    let tips: Vec<Vec3> = (0..10)
        .map(|i| flat(PI / 2.0 + f64::from(i) * PI / 5.0, if i % 2 == 0 { star } else { 0.42 * star }))
        .collect();
    let drawn_star = closed(&tips)?;
    let upright = Frame { origin: middle, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let drawn_ring = [Segment { curve: Curve::Circle { frame: upright, radius: RING }, start: 0.0, end: TAU }];
    let drawing = wires(&mut stage.shapes, drawn_star.iter().chain(&drawn_ring), 1.0)?;
    stage.mark("Drawing", drawing)?;
    let holder = holder(&mut stage.shapes, middle)?;
    stage.show("Pane", Look::Steel, holder)?;

    stage.step("Throw", "Each ray starts at the lamp point, passes the drawing and goes on to the faces behind it.");
    let on_ball = thrown(&stage.shapes, &ball, None, &drawn_star, Throw::From(lamp))?;
    let on_room = thrown(&stage.shapes, &room, None, &drawn_ring, Throw::From(lamp))?;
    let halfway = |c: &Segment| c.curve.point((c.start + c.end) / 2.0);
    let (front, back): (Vec<_>, Vec<_>) =
        on_ball.into_iter().partition(|c| (halfway(c) - BALL).dot(lamp - halfway(c)) > 0.0);
    let (near, beyond): (Vec<_>, Vec<_>) = on_room.into_iter().partition(|c| halfway(c).y < WALL + 1.0);
    let shown = wires(&mut stage.shapes, &front, 2.6)?;
    stage.show("Star on the ball", Look::Blue, shown)?;
    let shown = wires(&mut stage.shapes, &near, 2.6)?;
    stage.show("Ring on the wall", Look::Blue, shown)?;
    if far {
        let shown = wires(&mut stage.shapes, back.iter().chain(&beyond), 1.0)?;
        stage.show("What the rays meet further on", Look::Red, shown)?;
    }
    // Rays to the five tips of the star on the ball, and to four places of the ring on the wall.
    let mut rays = Vec::new();
    for tip in tips.iter().step_by(2) {
        rays.push(line(lamp, first_on_ball(lamp, *tip, radius))?);
    }
    let onto_wall = |p: Vec3| lamp + (p - lamp) * ((WALL - lamp.y) / (p.y - lamp.y));
    for i in 0..4 {
        rays.push(line(lamp, onto_wall(flat(PI / 4.0 + f64::from(i) * PI / 2.0, RING)))?);
    }
    let shown = wires(&mut stage.shapes, &rays, 0.5)?;
    stage.mark("Rays", shown)?;

    // Seen from the lamp point, every place of the star on the ball lies on the drawing.
    let back_to_pane = |p: Vec3| lamp + (p - lamp) * ((pane - lamp.y) / (p.y - lamp.y));
    let worst = places(&front).map(|p| off(&drawn_star, back_to_pane(p))).fold(0.0, f64::max);
    stage.proof("Largest distance of the star from the drawing, seen from the lamp point", worst, "mm", 0.0);
    // Similar triangles: the pane and the wall are parallel, so the ring on the wall is a larger circle.
    let grown = (WALL - lamp.y) / (pane - lamp.y);
    let on_wall: f64 = near.iter().filter(|c| (halfway(c).y - WALL).abs() < 1e-6).map(Segment::length).sum();
    stage.proof("Length of the ring on the wall", on_wall, "mm", TAU * RING * grown);
    stage.note("Curves on the far side of the ball", back.len() as f64, "");
    stage.note("Curves behind the face of the wall", beyond.len() as f64, "");
    Ok(())
}

/// Where the ray from the lamp through a point of the pane first meets the ball.
fn first_on_ball(lamp: Vec3, through: Vec3, radius: f64) -> Vec3 {
    let way = (through - lamp) * (1.0 / (through - lamp).length());
    let along = (BALL - lamp).dot(way);
    let aside = (BALL - lamp - way * along).length();
    lamp + way * (along - (radius * radius - aside * aside).max(0.0).sqrt())
}

fn room(shapes: &mut Shapes, under_ball: f64) -> Result<Body> {
    let v = Vec3::new;
    let parts = [
        block(shapes, v(-60.0, -40.0, -8.0), v(125.0, WALL + 8.0, 0.0))?,
        block(shapes, v(-60.0, WALL, -1.0), v(125.0, WALL + 8.0, 168.0))?,
        rod(shapes, v(0.0, 0.0, -1.0), v(0.0, 0.0, 8.0), 20.0)?,
        rod(shapes, v(0.0, 0.0, 7.0), v(0.0, 0.0, under_ball), 6.0)?,
    ];
    join(shapes, &parts.iter().collect::<Vec<_>>())
}

/// The housing behind the lamp point with its lens ring, on a post with a foot.
fn lantern(shapes: &mut Shapes, lamp: Vec3, way: Vec3) -> Result<Body> {
    let back = |by: f64| lamp - way * by;
    let under = back(32.0) - Vec3::Z * 14.0;
    let v = |z: f64| Vec3::new(under.x, under.y, z);
    let parts = [
        rod(shapes, back(50.0), back(18.0), 17.0)?,
        rod(shapes, back(19.0), back(14.0), 11.0)?,
        rod(shapes, back(56.0), back(49.0), 11.0)?,
        block(shapes, v(under.z - 8.0) - Vec3::new(8.0, 8.0, 0.0), v(under.z) + Vec3::new(8.0, 8.0, 0.0))?,
        rod(shapes, v(-6.0), v(under.z - 7.0), 4.0)?,
        rod(shapes, v(-8.0), v(-4.0), 24.0)?,
    ];
    join(shapes, &parts.iter().collect::<Vec<_>>())
}

/// The frame of the pane on its post.
fn holder(shapes: &mut Shapes, middle: Vec3) -> Result<Body> {
    let at = |x: f64, z: f64| middle + Vec3::new(x, 0.0, z);
    let block_at = |shapes: &mut Shapes, low: (f64, f64), high: (f64, f64)| {
        block(shapes, at(low.0, low.1) - Vec3::Y * 2.0, at(high.0, high.1) + Vec3::Y * 2.0)
    };
    let half = RING + 4.0;
    let outer = block_at(shapes, (-half - 3.0, -half - 3.0), (half + 3.0, half + 3.0))?;
    let window = block(shapes, at(-half, -half) - Vec3::Y * 4.0, at(half, half) + Vec3::Y * 4.0)?;
    let frame = echoes_kernel::cut(shapes, &outer, &[&window])?;
    let foot = Vec3::new(middle.x, middle.y, 0.0);
    let parts = [
        frame,
        rod(shapes, foot - Vec3::Z * 6.0, at(0.0, -half - 1.0), 3.0)?,
        rod(shapes, foot - Vec3::Z * 8.0, foot - Vec3::Z * 4.0, 18.0)?,
    ];
    join(shapes, &parts.iter().collect::<Vec<_>>())
}
