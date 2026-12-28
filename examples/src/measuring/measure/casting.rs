// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A cast gearbox cover whose faces get a colour by their slope: does it come out of its mould?

use super::paint;
use crate::draw::{arrow, at, circle, level, raise, rod, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Result, Shapes, Vec3, cut, join,
    mould::slopes,
    sketch::Border,
    solid::{Extrude, extrude},
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "casting",
    name: "Cast cover, coloured by slope",
    about: "A cover for a gearbox is cast in sand. The upper half of the mould is lifted off along the arrow, and every \
            wall has to lean a little, or it tears the sand away. The operation gives the slope of each face. Green \
            faces lean enough, yellow ones too little, and red ones stand upright or hang over. Blue ones look down and \
            belong to the lower half of the mould.",
    look_at: "Ask for more slope and the walls turn yellow. Tilt the arrow: on one side the walls become steep and then \
              red, on the other side they get better.",
    variants: &["slope of every face for a direction"],
    settings: &[
        Setting::angle("wished", "Slope that is wanted", 3.0, 0.5, 8.0),
        Setting::angle("walls", "Slope of the housing and its ribs", 5.0, 1.0, 10.0),
        Setting::angle("posts", "Slope of the screw posts", 2.0, 0.0, 6.0),
        Setting::angle("tilt", "Mould opens tilted by", 0.0, 0.0, 12.0),
    ],
    build,
};

/// The flange: half its length, half its width, its thickness.
const LONG: f64 = 80.0;
const WIDE: f64 = 52.0;
const FLANGE: f64 = 10.0;
/// The top of the housing, of the round seat for the bearing, and of the screw posts.
const HOUSING: f64 = 40.0;
const SEAT: f64 = 56.0;
const POSTS: f64 = 24.0;
/// Where the seat stands.
const MIDDLE: Vec3 = Vec3::new(-14.0, 0.0, 0.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (walls, posts) = (values.angle("walls")?, values.angle("posts")?);
    stage.step(
        "Cover",
        "A flange, a housing with a round seat for a bearing, ribs, and four posts for screws. All walls get narrower \
         on their way up.",
    );
    let cover = cover(&mut stage.shapes, walls, posts)?;
    stage.tool("Cover as one body", cover.clone())?;

    let tilt = values.angle("tilt")?;
    let pull = Vec3::new(tilt.sin(), 0.0, tilt.cos());
    stage.step("Ask for the slopes", "The question names the body and the direction in which the mould opens.");
    let faces = topology(&stage.shapes, &cover)?;
    let found = slopes(&stage.shapes, &cover, &faces, pull)?;

    // The post at the front stands free, so its face looks to all sides. Tilting takes from one side what it gives to the other.
    let corner = Vec3::new(LONG - 13.0, 13.0 - WIDE, 0.0);
    let is_post = |face: &echoes_kernel::Face| {
        let flat = face.centre - corner;
        flat.x.hypot(flat.y) < 2.0 && face.centre.z > FLANGE + 1.0 && face.centre.z < POSTS - 1.0
    };
    let around = faces.faces.iter().zip(&found).filter(|(face, _)| is_post(face));
    // The wall of the post, and not that of the hole in it
    if let Some((_, slope)) = around.max_by(|a, b| a.0.area.total_cmp(&b.0.area)) {
        stage.proof("Screw post, smallest slope", slope.least.to_degrees(), "deg", (posts - tilt).to_degrees());
        stage.proof("Screw post, largest slope", slope.most.to_degrees(), "deg", (posts + tilt).to_degrees());
    }

    stage.step("Colours", "Every face goes into one of four groups by its smallest slope.");
    let wished = values.angle("wished")?;
    let group = |face: usize| match found[face] {
        slope if slope.most < -0.3 => 3,
        slope if slope.least < 1e-6 => 2,
        slope if slope.least < wished - 1e-6 => 1,
        _ => 0,
    };
    let names = [
        ("Leans enough", Look::Green),
        ("Leans too little", Look::Yellow),
        ("Upright or hanging over", Look::Red),
        ("Looks down, for the lower half", Look::Blue),
    ];
    for (number, (name, look)) in names.into_iter().enumerate() {
        paint(stage, (&cover, &faces), name, look, |face| group(face) == number)?;
        let count = (0..found.len()).filter(|face| group(*face) == number).count();
        stage.note(format!("Faces: {}", name.to_lowercase()), count as f64, "");
    }
    let corner = at(LONG + 14.0, WIDE + 14.0);
    let board = raise(&mut stage.shapes, &level(-10.0), &[rounded_rectangle(-corner, corner, 6.0)?], 9.8)?;
    stage.show("Board under the lower side", Look::Wood, board)?;
    let start = Vec3::new(34.0, 0.0, HOUSING + 6.0);
    let way = arrow(&mut stage.shapes, start, start + pull * 46.0, 4.0)?;
    stage.mark("The mould opens this way", way)
}

fn cover(shapes: &mut Shapes, walls: f64, posts: f64) -> Result<Body> {
    let mut leaning = |outline: Border, from: f64, to: f64, slope: f64| {
        let step = Extrude {
            place: level(from),
            borders: &[outline],
            start: 0.0,
            end: to - from,
            taper: [0.0, -slope],
            solid: true,
        };
        extrude(shapes, &step)
    };
    let corner = at(LONG, WIDE);
    let mut parts = vec![
        leaning(rounded_rectangle(-corner, corner, 13.0)?, 0.0, FLANGE, walls)?,
        leaning(rounded_rectangle(at(-62.0, -30.0), at(62.0, 30.0), 14.0)?, 4.0, HOUSING, walls)?,
        leaning(circle(MIDDLE, 27.0), 20.0, SEAT, walls)?,
    ];
    // Ribs from the housing out to the edge of the flange
    for x in [-38.0, -14.0, 10.0, 34.0] {
        let rib = rounded_rectangle(at(x - 4.0, -46.0), at(x + 4.0, 46.0), 3.0)?;
        parts.push(leaning(rib, 5.0, 31.0, walls.min(0.1))?);
    }
    let places = [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)];
    let places = places.map(|(x, y)| Vec3::new(x * (LONG - 13.0), y * (WIDE - 13.0), 0.0));
    for place in places {
        parts.push(leaning(circle(place, 9.0), 5.0, POSTS, posts)?);
    }
    let bearing = leaning(circle(MIDDLE, 14.0), 30.0, SEAT + 1.0, -walls)?;
    let mut holes = vec![bearing];
    for place in places.into_iter().chain([MIDDLE]) {
        holes.push(rod(shapes, place - Vec3::Z, place + Vec3::Z * 60.0, 4.0)?);
    }
    let whole = join(shapes, &parts.iter().collect::<Vec<_>>())?;
    cut(shapes, &whole, &holes.iter().collect::<Vec<_>>())
}
