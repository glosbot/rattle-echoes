// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A piece of a garden fence: square posts and pickets with four-sided points, their upright edges round.

use super::{edges, round, same};
use crate::draw::{at, block, polygon, raise};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Frame, Matrix, Result, Vec3, intersect, measure, moved};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "fence",
    name: "Garden fence with pointed posts",
    about: "Two posts and some pickets of a garden fence. Each is a square bar whose end is sawn to a point with four \
            faces. The upright edges are made round, so that nobody gets a splinter. At the top each of them runs into a \
            corner where four faces meet: two sides and two slopes of the point. The rounding goes on into that corner \
            and ends on both slopes.",
    look_at: "The two large tops in front are the same, one with the round edges and one sharp. Follow a round edge up: \
              it ends in two curves, one on each slope. Make the point steeper or the radius larger.",
    variants: &["one rounding that ends in a corner of four or more faces"],
    settings: &[
        Setting::length("post", "Radius of the edges of the posts", 9.0, 3.0, 12.0),
        Setting::length("picket", "Radius of the edges of the pickets", 5.0, 2.0, 7.0),
        Setting::length("point", "Height of the points of the posts", 34.0, 16.0, 50.0),
        Setting::count("pickets", "Pickets between the posts", 4, 2, 5),
    ],
    build,
};

/// Half the width of a post and of a picket, their heights up to where the point begins, and how far apart they stand.
const POST: f64 = 30.0;
const PICKET: f64 = 13.0;
const TALL: f64 = 190.0;
const SHORT: f64 = 148.0;
const PITCH: f64 = 40.0;

/// A square bar with a point of four faces on it: two gables that cross.
fn bar(stage: &mut Stage, half: f64, tall: f64, point: f64) -> Result<Body> {
    let shapes = &mut stage.shapes;
    let gable = polygon(&[at(-half, 0.0), at(half, 0.0), at(half, tall), at(0.0, tall + point), at(-half, tall)])?;
    let front = Frame { origin: Vec3::Y * (half + 1.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let side = Frame { origin: Vec3::X * -(half + 1.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let one = raise(shapes, &front, std::slice::from_ref(&gable), 2.0 * half + 2.0)?;
    let other = raise(shapes, &side, &[gable], 2.0 * half + 2.0)?;
    intersect(shapes, &one, &other)
}

/// The four upright edges of a bar.
fn upright(half: f64) -> impl Fn(Vec3) -> bool {
    move |p| same(p.x.abs(), half) && same(p.y.abs(), half)
}

/// What one upright edge of a square bar loses: the cross-section times the height, and the little that the slopes add
/// because the point rises inwards, from the nearer of both sides.
fn lost(radius: f64, half: f64, tall: f64, point: f64) -> f64 {
    let section = (1.0 - PI / 4.0) * radius * radius;
    let nearer = radius.powi(3) * (1.0 / 3.0 - PI / 4.0 + 2f64.sqrt() / 3.0);
    section * tall + point / half * nearer
}

fn put(stage: &mut Stage, body: &Body, name: String, look: Look, to: Vec3) -> Result<()> {
    let body = moved(&mut stage.shapes, body, &Matrix { origin: to, ..Matrix::IDENTITY })?;
    stage.show(name, look, body)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (post_radius, picket_radius) = (values.number("post")?, values.number("picket")?);
    let (point, pickets) = (values.number("point")?, values.count("pickets")?);
    let short_point = 20.0;

    stage.step("Posts and pickets", "Square bars of 60 and 26 mm, each sawn to a point of four faces.");
    let sharp_post = bar(stage, POST, TALL, point)?;
    let sharp_picket = bar(stage, PICKET, SHORT, short_point)?;
    stage.before("Post with sharp edges", sharp_post.clone())?;

    stage.step(
        "Round the upright edges",
        format!("{post_radius} mm on the posts, {picket_radius} mm on the pickets. Each rounding ends in the point."),
    );
    let post = round(&mut stage.shapes, &sharp_post, &[(&upright(POST), post_radius)])?;
    let picket = round(&mut stage.shapes, &sharp_picket, &[(&upright(PICKET), picket_radius)])?;
    for (name, sharp, soft, radius, half, tall, high) in [
        ("post", &sharp_post, &post, post_radius, POST, TALL, point),
        ("picket", &sharp_picket, &picket, picket_radius, PICKET, SHORT, short_point),
    ] {
        let taken = measure(&stage.shapes, sharp)?.volume - measure(&stage.shapes, soft)?.volume;
        let by_hand = 4.0 * lost(radius, half, tall, high);
        stage.proof(format!("Material that a {name} loses"), taken, "mm³", by_hand);
    }
    let corners = edges(&echoes_kernel::topology(&stage.shapes, &sharp_post)?, upright(POST)).len();
    stage.note("Upright edges of a post, each ending in a corner of four faces", corners as f64, "");

    stage.step("Set them up", "Two posts, the pickets between them, and two rails behind the pickets.");
    let gap = f64::from(pickets + 1) * PITCH - 2.0 * PICKET;
    let span = gap + 2.0 * PICKET;
    let posts = [-(span / 2.0 + POST - PICKET), span / 2.0 + POST - PICKET];
    for (number, x) in posts.iter().enumerate() {
        put(stage, &post, format!("Post {}", number + 1), Look::Wood, Vec3::X * *x)?;
    }
    for number in 0..pickets {
        let x = (f64::from(number) - f64::from(pickets - 1) / 2.0) * PITCH;
        put(stage, &picket, format!("Picket {}", number + 1), Look::White, Vec3::new(x, 0.0, 12.0))?;
    }
    let (left, right) = (posts[0] + POST, posts[1] - POST);
    for (number, z) in [40.0, 115.0].into_iter().enumerate() {
        let rail = block(&mut stage.shapes, Vec3::new(left, PICKET, z), Vec3::new(right, PICKET + 14.0, z + 24.0))?;
        stage.show(format!("Rail {}", number + 1), Look::Wood, rail)?;
    }

    stage.step("Two tops, enlarged", "The upper end of a post with round and with sharp edges, made twice as large.");
    let cut_off = 30.0;
    let top = bar(stage, 2.0 * POST, 2.0 * cut_off, 2.0 * point)?;
    let soft = round(&mut stage.shapes, &top, &[(&upright(2.0 * POST), 2.0 * post_radius)])?;
    let side = (posts[1] * 0.62).max(72.0);
    put(stage, &soft, "Top with round edges, twice as large".into(), Look::Blue, Vec3::new(-side, -210.0, 0.0))?;
    put(stage, &top, "Top with sharp edges, twice as large".into(), Look::Grey, Vec3::new(side, -210.0, 0.0))
}
