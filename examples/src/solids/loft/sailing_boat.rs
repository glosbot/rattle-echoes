// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A model sailing boat: the hull and the sails are skins through outlines.

use super::boat_parts::{bulb, foil, frustum, placed, sail, spline, station};
use crate::draw::{at, border, line, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Vec3,
    curve::Segment,
    cut, measure,
    solid::{Loft, LoftWays, Section, loft_with},
};

pub(super) const EXAMPLE: Example = Example {
    key: "sailing_boat",
    name: "Model sailing boat",
    about: "A boat for a shelf. The hull is one loft through five frames that ends in the sharp edge of the stem. \
            The two sails are surfaces through curved lines that follow mast, stay and the curved back edge. Keel, \
            cabin and bulb are lofts, too.",
    look_at: "Turn it to see the frames of the hull from the front and the bulge of the sails from above. Switch on the \
              frames, and change the belly of the sails or the depth of the keel.",
    variants: &[
        "many outlines",
        "an edge as the first or last section",
        "corners of the outlines joined by hand",
        "open outlines, gives a surface",
        "along rails",
        "to a point at an end",
        "two outlines of lines, same number of corners",
        "round tip at a point",
        "straight (ruled) between all outlines",
    ],
    settings: &[
        Setting::length("beam", "Width of the hull", 13.0, 10.0, 16.0),
        Setting::length("depth", "Depth of the hull", 6.5, 5.0, 8.5),
        Setting::length("belly", "Belly of the sails", 3.0, 1.0, 4.5),
        Setting::length("keel", "Depth of the keel", 8.0, 4.5, 10.5),
    ],
    build,
};

/// Each frame of the hull: where along x, its share of the width, its share of the depth, the height of its sheer.
const FRAMES: [[f64; 4]; 5] = [
    [-25.0, 0.62, 0.35, 3.25],
    [-16.0, 0.9, 0.8, 2.5],
    [-4.5, 1.0, 1.0, 2.25],
    [7.0, 0.86, 0.92, 2.75],
    [17.5, 0.48, 0.66, 3.5],
];
/// The stem: its foot under water and its head on deck.
const FOOT: [f64; 2] = [24.0, -1.0];
const HEAD: [f64; 2] = [29.0, 4.25];
const MAST: f64 = 3.0;
const DECK: f64 = 0.7;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (half, depth) = (values.number("beam")? / 2.0, values.number("depth")?);

    // The hull: each frame is a curve under water and a straight line across, the last outline is the stem itself.
    let mut outlines = Vec::new();
    let mut lines = vec![Vec::new(); 3];
    for [x, wide, deep, sheer] in FRAMES {
        let (w, k) = (half * wide, sheer - depth * deep - 1.35 * wide);
        let bottom = spline(&[
            at(-w, sheer),
            at(-0.9 * w, sheer - 0.55 * (sheer - k)),
            at(0.0, k),
            at(0.9 * w, sheer - 0.55 * (sheer - k)),
            at(w, sheer),
        ])?;
        outlines.push((station(x)?, border([bottom, line(at(w, sheer), at(-w, sheer))?])));
        // Three lines by hand: the left edge of the deck, the keel, the right edge of the deck
        lines[0].push(Vec3::new(x, -w, sheer));
        lines[1].push(Vec3::new(x, 0.0, k));
        lines[2].push(Vec3::new(x, w, sheer));
    }
    let (foot, head) = (Vec3::new(FOOT[0], 0.0, FOOT[1]), Vec3::new(HEAD[0], 0.0, HEAD[1]));
    let way = head - foot;
    let normal = Vec3::new(way.z, 0.0, -way.x);
    let stem_plane = Frame::new(foot, normal, way.cross(normal)).ok_or_else(|| Error::broken("the stem"))?;
    let local = |p: Vec3| stem_plane.local(p);
    outlines.push((stem_plane, border([line(local(foot), local(head))?])));
    lines[0].push(head);
    lines[1].push(foot);
    lines[2].push(head);

    stage.step("Frames", "Five frames across the boat, each a curve and a straight line, and the stem as a line.");
    let drawn: Vec<Segment> = outlines
        .iter()
        .flat_map(|(place, outline)| outline.iter().map(|(_, piece)| placed(place, piece)))
        .collect::<Result<_>>()?;
    let frames = crate::draw::wires(&mut stage.shapes, &drawn, 0.25)?;
    stage.tool("Frames of the hull", frames)?;

    stage.step(
        "Hull",
        "One skin through the frames to the stem. Lines by hand lead the edges of the deck and the keel to its ends.",
    );
    let sections: Vec<Section> = outlines
        .iter()
        .map(|(place, outline)| Section { place: *place, borders: std::slice::from_ref(outline) })
        .collect();
    let ways = LoftWays { joined: &lines, ..LoftWays::default() };
    let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true };
    let mut hull = loft_with(&mut stage.shapes, &step, &ways)?;
    stage.note("Volume of the hull", measure(&stage.shapes, &hull)?.volume, "mm³");

    stage.step(
        "Deck",
        "A thin deck of straight wooden strips from frame to frame, with a camber, ending in a point at the stem.",
    );
    let mut planks = Vec::new();
    for [x, wide, _, sheer] in FRAMES {
        let w = half * wide;
        let crown = spline(&[at(w, sheer), at(0.0, sheer + DECK), at(-w, sheer)])?;
        planks.push((station(x)?, vec![border([line(at(-w, sheer), at(w, sheer))?, crown])]));
    }
    planks.push((Frame { origin: head, ..station(0.0)? }, vec![]));
    let sections: Vec<Section> = planks.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true };
    let mut deck = loft_with(&mut stage.shapes, &step, &LoftWays { ruled: true, ..LoftWays::default() })?;

    stage.step("Cockpit", "A well for the crew is cut out of deck and hull behind the mast.");
    let well =
        crate::draw::block(&mut stage.shapes, Vec3::new(-19.0, -0.55 * half, 0.9), Vec3::new(-10.5, 0.55 * half, 9.0))?;
    hull = cut(&stage.shapes, &hull, &[&well])?;
    deck = cut(&stage.shapes, &deck, &[&well])?;

    stage.step("Cabin", "Two rectangles with four corners each, the upper one smaller: flat walls that lean.");
    let cabin = frustum(&mut stage.shapes, [-8.0, 1.0, 0.52 * half], [-6.75, -0.4, 0.38 * half], [2.6, 5.6])?;
    let [a0, a1, am] = [9.0 * 1.04 * half, 6.35 * 0.76 * half, 7.675 * 0.90 * half];
    stage.proof("Volume of the cabin", measure(&stage.shapes, &cabin)?.volume, "mm³", 3.0 / 6.0 * (a0 + 4.0 * am + a1));
    let cabin = cut(&stage.shapes, &cabin, &[&deck])?;

    stage.step(
        "Keel",
        "A fin from the widest frame down, and a bulb of lead that is pointed in front and round behind.",
    );
    let under = -depth + 1.75;
    let bottom = under - values.number("keel")?;
    let fin = foil(&mut stage.shapes, [-7.25, 2.75, under], [-6.75, -0.9, bottom])?;
    let fin = cut(&stage.shapes, &fin, &[&hull])?;
    let bulb = bulb(&mut stage.shapes, bottom)?;
    let fin = cut(&stage.shapes, &fin, &[&bulb])?;

    stage.step("Stand", "Two blocks of wood on a board, cut to the shape of the hull, hold the boat.");
    let low = -9.0 - depth;
    let mut blocks =
        vec![crate::draw::block(&mut stage.shapes, Vec3::new(-22.0, -8.5, low - 1.5), Vec3::new(14.0, 8.5, low))?];
    for x in [-19.5, 10.0] {
        let from = Vec3::new(x, -7.5, low - 0.2);
        let block = crate::draw::block(&mut stage.shapes, from, Vec3::new(x + 2.25, 7.5, -1.0))?;
        blocks.push(cut(&stage.shapes, &block, &[&hull, &fin, &bulb])?);
    }
    let stand = echoes_kernel::join(&stage.shapes, &blocks.iter().collect::<Vec<_>>())?;
    stage.show("Stand", Look::Wood, stand)?;
    stage.show("Hull", Look::Blue, hull)?;
    stage.show("Deck", Look::Wood, deck)?;
    stage.show("Cabin", Look::White, cabin)?;
    stage.show("Keel fin", Look::Red, fin)?;
    stage.show("Bulb", Look::Grey, bulb)?;

    stage.step("Mast, boom and stay", "Round bars.");
    let top = Vec3::new(MAST, 0.0, 48.0);
    let mast = rod(&mut stage.shapes, Vec3::new(MAST, 0.0, 2.8), top, 0.55)?;
    let mast = cut(&stage.shapes, &mast, &[&deck_of(stage)?])?;
    stage.show("Mast", Look::Aluminium, mast)?;
    let boom = rod(&mut stage.shapes, Vec3::new(MAST - 0.55, 0.0, 7.25), Vec3::new(-19.0, 0.0, 7.25), 0.4)?;
    stage.show("Boom", Look::Aluminium, boom)?;
    let stay = rod(&mut stage.shapes, Vec3::new(HEAD[0] - 0.5, 0.0, HEAD[1]), top - Vec3::new(-0.35, 0.0, 3.5), 0.12)?;
    stage.show("Stay", Look::Steel, stay)?;

    let belly = values.number("belly")?;
    stage.step(
        "Main sail",
        "A surface through open curves at four heights. Two rails, at the mast and at the curved back edge, shape it.",
    );
    let main = |z: f64| {
        let t = (z - 8.0) / 37.0;
        let luff = MAST - 0.7;
        let leech = luff - 20.5 * (1.0 - t) - 3.5 * (std::f64::consts::PI * t).sin() - 0.7;
        (luff, leech)
    };
    let main = sail(&mut stage.shapes, &[8.0, 18.0, 29.0, 40.5, 45.0], main, belly)?;
    stage.show("Main sail", Look::White, main)?;

    stage.step("Fore sail", "The same along the stay: its front rail leans, its back rail is bent a little.");
    let stay_x = |z: f64| HEAD[0] - 0.5 + (MAST + 0.35 - HEAD[0] + 0.5) * (z - HEAD[1]) / (44.5 - HEAD[1]);
    let fore = |z: f64| {
        let t = (z - 6.75) / 31.0;
        (stay_x(z) - 0.35, 5.0 + (MAST + 1.35 - 5.0) * t + 1.35 * (std::f64::consts::PI * t).sin() - 0.45 * t)
    };
    let fore = sail(&mut stage.shapes, &[6.75, 16.5, 27.0, 37.75], fore, 0.6 * belly)?;
    stage.show("Fore sail", Look::Yellow, fore)
}

fn deck_of(stage: &Stage) -> Result<Body> {
    let part = stage.parts().iter().find(|part| part.name == "Deck");
    Ok(part.ok_or_else(|| Error::broken("the deck"))?.body.clone())
}
