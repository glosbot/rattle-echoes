// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A kettle on its stand: spout, handle, rail and shields are each turned until they meet something.

use super::vessel::{kettle_outline, lid_outline};
use super::{axis, round};
use crate::draw::{at, border, circle, line, polygon, round_hole};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Error, Frame, Result, Shapes, Vec3, measure,
    solid::{RevolveTo, TurnUntil, revolve_thin_to, revolve_to},
    surface::Surface,
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "kettle",
    name: "Kettle on a stand with a wind shield",
    about: "Nothing here is told how far to turn. The spout turns until it meets the body, the handle turns both ways, \
            to a flat seat on one side and to the body on the other, and the front rail runs from one post to the next. \
            The wind shield stops at a point and the thin reflector at a plane.",
    look_at: "Change the bend of the spout or the height of the handle: their ends follow the walls that they meet. \
              The switched-off parts show the point and the plane that stop the shields.",
    variants: &[
        "up to a body",
        "up to a face",
        "up to a plane or a point",
        "to both sides, each up to its own limit",
        "from one limit until another",
        "thin walls up to a limit",
        "surface body up to a limit",
        "outline with a hole",
        "outline with arcs",
        "outline that touches the axis",
        "full turn",
        "open outline, gives a surface",
    ],
    settings: &[
        Setting::length("bend", "Radius of the spout's bend", 60.0, 55.0, 68.0),
        Setting::length("handle", "Radius of the handle's arch", 50.0, 46.0, 58.0),
        Setting::angle("shield", "Where the wind shield ends", 180.0, 120.0, 200.0),
        Setting::length("plane", "Where the plane stands that ends the reflector", -40.0, -70.0, 40.0),
    ],
    build,
};

/// The places of the two posts of the front rail, as angles around the kettle, and the angle of the rail's outline.
const POSTS: [f64; 2] = [232.0, 308.0];
const BEFORE: f64 = 212.0;
/// The radius of the posts' circle, of the wind shield and of the reflector.
const RAIL: f64 = 100.0;
const SHIELD: f64 = 98.0;
const REFLECTOR: f64 = 90.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Stand", "A round board with a sunk rim, one outline turned all the way.");
    let stand = polygon(&[at(0.0, 0.0), at(106.0, 0.0), at(110.0, 4.0), at(110.0, 10.0), at(0.0, 10.0)])?;
    let body = round(&mut stage.shapes, Vec3::ZERO, &stand)?;
    stage.show("Stand", Look::Wood, body)?;

    stage.step("Kettle", "Body and lid: lines and arcs from the axis and back to it.");
    let kettle = round(&mut stage.shapes, Vec3::ZERO, &kettle_outline()?)?;
    stage.show("Kettle", Look::Steel, kettle.clone())?;
    let lid = round(&mut stage.shapes, Vec3::ZERO, &lid_outline()?)?;
    stage.show("Lid", Look::Copper, lid)?;

    let bend = values.number("bend")?;
    stage.step(
        "Spout",
        format!(
            "A ring of two circles at the mouth, turned around a level axis {bend} mm away until it meets the body."
        ),
    );
    let mouth = Vec3::new(115.0, 0.0, 125.0);
    let outline = [circle(at(0.0, 0.0), 10.0), round_hole(at(0.0, 0.0), 8.0)];
    let step = RevolveTo {
        place: Frame { origin: mouth, ..Frame::WORLD },
        borders: &outline,
        axis: Axis { origin: mouth - Vec3::X * bend, direction: Vec3::Y },
        start: TurnUntil::Angle(0.0),
        end: TurnUntil::Body(&kettle),
        ahead: false,
        solid: true,
    };
    let spout = revolve_to(&mut stage.shapes, &step)?;
    stage.show("Spout", Look::Steel, spout)?;

    stage.step("Seat", "A short post on the shoulder with a flat top: one end of the handle goes there.");
    let arch = values.number("handle")?;
    let centre = Vec3::new(0.0, 0.0, 125.0);
    // The seat stands where the arch comes down to this height.
    let seat_top: f64 = 112.0;
    let reach = -(arch * arch - (centre.z - seat_top).powi(2)).sqrt();
    let seat = polygon(&[at(0.0, 0.0), at(9.0, 0.0), at(9.0, 22.0), at(0.0, 22.0)])?;
    let seat = round(&mut stage.shapes, Vec3::new(reach, 0.0, seat_top - 22.0), &seat)?;
    stage.show("Seat", Look::Copper, seat.clone())?;

    stage.step("Handle", "A circle at the top of the arch, turned both ways: backwards up to the flat face of the seat, forwards up to the body.");
    let faces = topology(&stage.shapes, &seat)?;
    let top = top_face(&stage.shapes, &faces)?;
    let across = [circle(at(0.0, 0.0), 6.0)];
    let place = Frame { origin: centre + Vec3::Z * arch, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let step = RevolveTo {
        place,
        borders: &across,
        axis: Axis { origin: centre, direction: Vec3::Y },
        start: TurnUntil::Face { body: &seat, topology: &faces, face: top },
        end: TurnUntil::Body(&kettle),
        ahead: false,
        solid: true,
    };
    let handle = revolve_to(&mut stage.shapes, &step)?;
    stage.show("Handle", Look::Black, handle)?;

    stage.step(
        "Posts and rail",
        "Two posts, and a square drawn before the first one: the rail begins at one post and ends at the next.",
    );
    let mut posts = Vec::new();
    for (number, angle) in POSTS.into_iter().enumerate() {
        let (sin, cos) = angle.to_radians().sin_cos();
        let post = polygon(&[at(0.0, 0.0), at(5.0, 0.0), at(5.0, 26.0), at(3.0, 28.0), at(0.0, 28.0)])?;
        let post = round(&mut stage.shapes, Vec3::new(RAIL * cos, RAIL * sin, 10.0), &post)?;
        stage.show(format!("Post {}", number + 1), Look::Black, post.clone())?;
        posts.push(post);
    }
    let square = [polygon(&[at(RAIL - 3.0, 22.0), at(RAIL + 3.0, 22.0), at(RAIL + 3.0, 28.0), at(RAIL - 3.0, 28.0)])?];
    let step = RevolveTo {
        place: aside(BEFORE),
        borders: &square,
        axis: axis(Vec3::ZERO),
        start: TurnUntil::Body(&posts[0]),
        end: TurnUntil::Body(&posts[1]),
        ahead: true,
        solid: true,
    };
    let rail = revolve_to(&mut stage.shapes, &step)?;
    stage.show("Rail", Look::Brass, rail)?;

    let until = values.angle("shield")?;
    let begins = 15f64.to_radians();
    stage.step("Wind shield", "An upright line behind the kettle gets a wall of 2 mm and turns up to a point.");
    let point = Vec3::new(SHIELD * until.cos(), SHIELD * until.sin(), 50.0);
    let upright_line = [border([line(at(SHIELD, 10.0), at(SHIELD, 96.0))?])];
    let step = RevolveTo {
        place: aside(begins.to_degrees()),
        borders: &upright_line,
        axis: axis(Vec3::ZERO),
        start: TurnUntil::Angle(0.0),
        end: TurnUntil::Point(point),
        ahead: false,
        solid: true,
    };
    let shield = revolve_thin_to(&mut stage.shapes, &step, [2.0, 0.0])?;
    let size = (until - begins) * (SHIELD - 1.0) * 2.0 * 86.0;
    stage.proof("Volume of the wind shield", measure(&stage.shapes, &shield)?.volume, "mm³", size);
    stage.show("Wind shield", Look::Blue, shield)?;
    let dot = crate::draw::dots(&mut stage.shapes, &[point], 7.0)?;
    stage.tool("Point where the shield ends", dot)?;

    let x = values.number("plane")?;
    stage.step("Reflector", "A line without thickness inside the shield turns until it meets the plane: a surface.");
    let wall = Frame::new(Vec3::new(x, 0.0, 0.0), Vec3::X, Vec3::Y).ok_or_else(|| Error::broken("a plane"))?;
    let inner = [border([line(at(REFLECTOR, 10.0), at(REFLECTOR, 84.0))?])];
    let step = RevolveTo {
        place: aside(begins.to_degrees()),
        borders: &inner,
        axis: axis(Vec3::ZERO),
        start: TurnUntil::Angle(0.0),
        end: TurnUntil::Plane(&wall),
        ahead: false,
        solid: false,
    };
    let sheet = revolve_to(&mut stage.shapes, &step)?;
    let turn = (x / REFLECTOR).acos() - begins;
    stage.proof("Area of the reflector", measure(&stage.shapes, &sheet)?.area, "mm²", turn * REFLECTOR * 74.0);
    stage.show("Reflector", Look::Yellow, sheet)?;
    let low = Vec3::new(x - 1.0, 40.0, 10.0);
    let pane = crate::draw::block(&mut stage.shapes, low, Vec3::new(x, 104.0, 90.0))?;
    stage.tool("The plane", pane)?;
    Ok(())
}

/// The upright plane through the kettle's axis at an angle around it.
fn aside(angle: f64) -> Frame {
    let (sin, cos) = angle.to_radians().sin_cos();
    Frame { origin: Vec3::ZERO, x: Vec3::new(cos, sin, 0.0), y: Vec3::Z, z: Vec3::new(sin, -cos, 0.0) }
}

/// The flat face of a round post that looks up.
fn top_face(shapes: &Shapes, faces: &echoes_kernel::Topology) -> Result<u32> {
    let flat = |n: &usize| matches!(shapes.surfaces[faces.faces[*n].surface as usize], Surface::Plane { .. });
    let found = (0..faces.faces.len())
        .filter(flat)
        .max_by(|a, b| faces.faces[*a].centre.z.total_cmp(&faces.faces[*b].centre.z));
    let found = found.ok_or_else(|| Error::broken("the post has no flat face"))?;
    Ok(found as u32)
}
