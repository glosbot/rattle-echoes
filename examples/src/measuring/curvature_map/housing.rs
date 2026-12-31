// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The cover of a sensor box, looked at along the pull of its mould: which walls lean enough, and what does not come out.

use super::painted;
use crate::draw::{at, block, level, rod, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Matrix, Result, Shapes, Vec3, cut,
    inspect::Subject,
    join, moved,
    solid::{End, Extrude, cone, extrude},
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "housing",
    name: "Moulded cover, ready for its mould?",
    about: "Every wall of a moulded cover has to lean a little, or it scrapes along the steel when the mould opens. The \
            angle to the pull is read all over the cover, outside for the upper half of the mould and inside for the \
            lower one.",
    look_at: "The covers lie on their backs. Green leaves with the upper half, blue with the lower one. Yellow leans too little: the two straight \
              screw posts and the bores of the screws. Red is held fast: neither half gets out of the four snap windows. Raise the angle that is asked \
              for, or lean the posts.",
    variants: &["draft angle, bend and smoothness of borders over a whole body"],
    settings: &[
        Setting::angle("asked", "Angle that the mould needs", 1.0, 1.0, 4.0),
        Setting::angle("walls", "Lean of the walls", 3.0, 2.0, 6.0),
        Setting::switch("posts", "Two posts without a lean", true),
        Setting::switch("windows", "Snap windows", true),
    ],
    build,
};

/// Half the length and depth of the cover at its open side, its height and the thickness of the wall.
const HALF: Vec3 = Vec3::new(50.0, 32.0, 26.0);
const THICK: f64 = 2.5;
/// Where the posts stand, their radius at the open side, and the snap windows in the long walls.
const POSTS: [(f64, f64); 4] = [(-38.0, -20.0), (38.0, -20.0), (38.0, 20.0), (-38.0, 20.0)];
const POST: f64 = 4.0;
const WINDOW: Vec3 = Vec3::new(12.0, 1.2, 4.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (asked, lean) = (values.angle("asked")?, values.angle("walls")?);

    stage.step("Cover", "A hollow cover, 100 x 64 x 26 mm, whose walls lean inwards on the way up.");
    let shapes = &mut stage.shapes;
    let outside = leaning(shapes, 0.0, HALF.z, lean)?;
    let inside = leaning(shapes, THICK, HALF.z - THICK, lean)?;
    let mut body = cut(shapes, &outside, &[&inside])?;

    stage.step(
        "Posts and windows",
        "Four posts for screws hang from the roof; windows in the long walls take snap hooks.",
    );
    let shapes = &mut stage.shapes;
    let mut posts = Vec::new();
    for (number, (x, y)) in POSTS.into_iter().enumerate() {
        let is_straight = number < 2 && values.is_on("posts")?;
        let high = HALF.z - THICK + 0.5;
        let wide = POST + if is_straight { 0.0 } else { high * lean.tan() };
        let low = End { centre: Vec3::new(x, y, 2.0), radius: POST };
        posts.push(cone(shapes, low, End { centre: Vec3::new(x, y, high), radius: wide })?);
    }
    body = join(shapes, &[&body, &posts[0], &posts[1], &posts[2], &posts[3]])?;
    let holes = POSTS.map(|(x, y)| rod(shapes, Vec3::new(x, y, 1.0), Vec3::new(x, y, 16.0), 1.6));
    let mut tools = holes.into_iter().collect::<Result<Vec<Body>>>()?;
    let windows = if values.is_on("windows")? {
        [(-22.0, -1.0), (22.0, -1.0), (22.0, 1.0), (-22.0, 1.0)]
    } else {
        [(0.0, 0.0); 4]
    };
    for (x, side) in windows.into_iter().filter(|(_, side)| *side != 0.0) {
        // From inside, not through: the hook stays invisible.
        let wall = side * (HALF.y - THICK - 6.0 * lean.tan());
        let (near, far) = (wall - 3.0 * side, wall + WINDOW.y * side);
        let low = Vec3::new(x - WINDOW.x / 2.0, near.min(far), 6.0);
        tools.push(block(shapes, low, Vec3::new(x + WINDOW.x / 2.0, near.max(far), 6.0 + WINDOW.z))?);
    }
    let body = cut(shapes, &body, &tools.iter().collect::<Vec<_>>())?;

    stage.step(
        "Read the angle",
        format!(
            "In every place: the angle to the pull, and whether anything is in the way of the upper or the lower half. {} \
             degrees are asked for.",
            asked.to_degrees()
        ),
    );
    let faces = topology(&stage.shapes, &body)?;
    let subject = Subject::new(&stage.shapes, &body, &faces)?;
    let kind = |spot: &_| -> Result<usize> {
        let (up, down) = (subject.is_seen(spot, Vec3::Z)?, subject.is_seen(spot, -Vec3::Z)?);
        let angle = spot.slant(Vec3::Z)?.abs();
        Ok(match (up, down) {
            (false, false) => 3,
            _ if angle < asked - 1e-9 => 2,
            (true, _) => 0,
            _ => 1,
        })
    };
    let mut kinds = subject.sorted(4.0, 4, kind)?.into_iter();
    let screws = subject.map(1.0, None, |spot| Ok(Some(spot.slant(Vec3::Z)?.abs().to_degrees())))?;
    let least = screws.least().ok_or_else(|| Error::broken("a cover without places"))?.value;
    let mut next = || kinds.next().ok_or_else(|| Error::broken("a kind is missing"));
    let looks = [
        ("Leaves with the upper half", Look::Green),
        ("Leaves with the lower half", Look::Blue),
        ("Leans too little", Look::Yellow),
        ("Is held fast", Look::Red),
    ];
    let mut pieces = Vec::new();
    for (name, look) in looks {
        pieces.push((name.to_owned(), look, next()?));
    }
    // Turned over, so that one looks into it.
    let over = Matrix { x: Vec3::X, y: -Vec3::Y, z: -Vec3::Z, origin: Vec3::Z * HALF.z };
    let mut lying = Vec::new();
    for (name, look, piece) in pieces {
        lying.push((name, look, moved(&mut stage.shapes, &piece, &over)?));
    }
    let body = moved(&mut stage.shapes, &body, &over)?;
    stage.show("Cover", Look::White, body)?;
    painted(stage, lying, Vec3::Y * -78.0)?;
    stage.proof("Smallest angle of a wall", least, "deg", 0.0);
    Ok(())
}

/// The outside of the cover, or with `in_` millimetres less on each side its inside, from the open side up.
fn leaning(shapes: &mut Shapes, in_: f64, height: f64, lean: f64) -> Result<Body> {
    let corner = at(HALF.x - in_, HALF.y - in_);
    let outline = rounded_rectangle(-corner, corner, 9.0 - in_)?;
    let step =
        Extrude { place: level(0.0), borders: &[outline], start: 0.0, end: height, taper: [0.0, -lean], solid: true };
    extrude(shapes, &step)
}
