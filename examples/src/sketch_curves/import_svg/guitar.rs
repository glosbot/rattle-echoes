// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An electric guitar: the body, its pockets and the neck out of the layers of one file.

use super::svg_help::{only, raised};
use crate::draw::{at, block, circle, level, line, raise, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Matrix, Result, Vec3, cut, file::svg, measure};

pub(super) const EXAMPLE: Example = Example {
    key: "guitar",
    name: "Electric guitar body",
    about: "The plan of a guitar as a drawing program saves it: one layer with the outline of the body, one with the pockets \
            that a router takes out, one with the holes that go through, one with the neck. Every layer is read by its \
            name and gets its own depth.",
    look_at: "The outline is one chain of Bézier curves without a corner in the waist. Change the number of pickups and the \
              depth of the pockets, or take the neck away and look into them.",
    variants: &["SVG paths as sketch curves"],
    settings: &[
        Setting::count("pickups", "Pickups", 3, 1, 3),
        Setting::length("thickness", "Thickness of the body", 42.0, 34.0, 50.0),
        Setting::length("depth", "Depth of the pockets", 19.0, 12.0, 24.0),
        Setting::switch("neck", "Neck, pickups and strings", true),
    ],
    build,
};

/// A pickup is a slot with round ends, and lies at one of these places: middle, turn in degrees.
const PICKUPS: [([f64; 2], f64); 3] = [([165.0, 166.0], 0.0), ([165.0, 212.0], 0.0), ([165.0, 258.0], -9.0)];
/// The height of the page. The body fills its lower part.
const PAGE: f64 = 980.0;

fn drawing(pickups: u32) -> String {
    let mut slots = String::new();
    for ([x, y], turn) in PICKUPS.iter().take(pickups as usize) {
        slots += &format!(
            "<rect class=\"pickup\" x=\"-44\" y=\"-10\" width=\"88\" height=\"20\" rx=\"10\" \
             transform=\"translate({x} {y}) rotate({turn})\"/>\n"
        );
    }
    let mut holes = String::new();
    for i in 0..6 {
        holes += &format!("<circle cx=\"{}\" cy=\"312\" r=\"2\"/>\n", 139.0 + 10.4 * f64::from(i));
    }
    let mut pegs = String::new();
    for i in 0..6 {
        pegs += &format!("<circle cx=\"{}\" cy=\"{}\" r=\"4\"/>\n", 145.0 - 1.6 * f64::from(i), -430 - 19 * i);
    }
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="330mm" height="{PAGE}mm" viewBox="0 -560 330 {PAGE}">
<title>Guitar</title>
<path id="body" d="M140 70C118 70 112 30 88 14C61-4 36 24 36 70C36 110 62 130 56 170C50.8 205 14 225 14 290
  C14 365 80 410 165 410S316 365 316 290C316 225 279.2 205 274 170C268 130 290 116 290 84C290 52 262 40 244 52
  C226 64 214 70 190 70z"/>
<g id="pockets">
{slots}<path d="M215 300C228.75 280 262 282 274 304C286 326 262 352 240 372C229 382 212 372 216 356C220 340 204 316 215 300z"/>
</g>
<path id="seat" d="M137 60H193V126a8 8 0 0 1-8 8H145a8 8 0 0 1-8-8z"/>
<g id="through">
{holes}<circle cx="56" cy="78" r="3"/><circle cx="165" cy="392" r="3"/></g>
<path id="neck" d="M137.5 133.5L143.5-392C143.66-406 130-410 128-424L118-536C120-552 142-556 158-546C174-536 172-500 174-470
  C176-440 186.7-420 187-392L192.5 133.5z"/>
<g id="pegs">
{pegs}</g>
</svg>"##
    )
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (pickups, thickness) = (values.count("pickups")?, values.number("thickness")?);
    let depth = values.number("depth")?;
    let text = drawing(pickups);
    // The guitar stands on the origin of the page; its middle comes to x = 0
    let place = Matrix { origin: at(-165.0, -150.0), ..Matrix::IDENTITY };

    stage.step("Body", format!("The layer \"body\": one outline of Bézier curves, {thickness} mm thick."));
    let (blank, area) = raised(&mut stage.shapes, &only(&text, "body")?, [0.0, thickness], &place)?;
    stage.proof("Volume of the blank", measure(&stage.shapes, &blank)?.volume, "mm³", area * thickness);
    stage.before("Blank", blank.clone())?;

    stage.step(
        "Pockets",
        format!("The layer \"pockets\" goes {depth} mm deep from above, for {pickups} pickups and the controls."),
    );
    let above = thickness + 1.0;
    let pockets = only(&text, "pockets")?;
    let (router, cleared) = raised(&mut stage.shapes, &pockets, [thickness - depth, above], &place)?;
    stage.tool("Pockets as one body", router.clone())?;
    let routed = cut(&stage.shapes, &blank, &[&router])?;
    let taken = measure(&stage.shapes, &blank)?.volume - measure(&stage.shapes, &routed)?.volume;
    stage.proof("Wood taken out for the pockets", taken, "mm³", cleared * depth);

    stage.step("Seat of the neck, and holes", "The seat is 16 mm deep. The strings and two buttons go right through.");
    let (seat, _) = raised(&mut stage.shapes, &only(&text, "seat")?, [thickness - 16.0, above], &place)?;
    let (holes, _) = raised(&mut stage.shapes, &only(&text, "through")?, [-1.0, above], &place)?;
    let body = cut(&stage.shapes, &routed, &[&seat, &holes])?;
    stage.show("Body", Look::Red, body)?;
    if !values.is_on("neck")? {
        return Ok(());
    }

    stage.step(
        "Neck",
        "The layer \"neck\", 25 mm thick, lies in its seat. The pegs of the strings go through its head.",
    );
    let low = thickness - 16.0;
    let (neck, _) = raised(&mut stage.shapes, &only(&text, "neck")?, [low, low + 24.0], &place)?;
    let pegs = only(&text, "pegs")?;
    let (bores, _) = raised(&mut stage.shapes, &pegs, [low - 1.0, low + 25.0], &place)?;
    let neck = cut(&stage.shapes, &neck, &[&bores])?;
    stage.show("Neck", Look::Wood, neck)?;
    let mut posts = Vec::new();
    let mut ends = Vec::new();
    for shape in &pegs.shapes {
        let centre = shape.areas()?[0].centre + place.origin;
        ends.push(centre);
        posts.push(raise(&mut stage.shapes, &level(low), &[circle(centre, 3.5)], 34.0)?);
    }
    stage.show("Pegs", Look::Steel, crate::draw::together(&posts)?)?;

    stage.step("Pickups and strings", "The same slots once more, a little smaller, hold the pickups.");
    let mut coils = Vec::new();
    for shape in pockets.shapes.iter().take(pickups as usize) {
        let mut one = svg::Svg { shapes: vec![shape.clone()], ..svg::Svg::default() };
        // Smaller around its own middle, so that it goes into its pocket
        let middle = shape.areas()?[0].centre;
        let scale = echoes_kernel::scale(middle, 0.97)?.then(&place);
        one.name = "pickup".into();
        coils.push(raised(&mut stage.shapes, &one, [(thickness - depth) / 0.97, thickness + 5.0], &scale)?.0);
    }
    stage.show("Pickups", Look::White, crate::draw::together(&coils)?)?;
    let mut low_block = |name: &str, look, [x, y]: [f64; 2], [wide, long]: [f64; 2], [from, to]: [f64; 2]| {
        let half = at(wide / 2.0, long / 2.0);
        let body = block(&mut stage.shapes, at(x, y) - half + Vec3::Z * from, at(x, y) + half + Vec3::Z * to)?;
        stage.show(name, look, body)
    };
    // The strings leave the body through the holes behind the bridge
    low_block("Bridge", Look::Steel, [0.0, -32.0], [76.0, 9.0], [thickness, thickness + 11.0])?;
    low_block("Nut", Look::White, [0.0, 650.0], [44.0, 5.0], [thickness + 8.0, thickness + 9.4])?;
    let (mut long, mut short) = (Vec::new(), Vec::new());
    for (i, end) in (0..).zip(&ends) {
        let start = Vec3::new(-26.0 + 10.4 * f64::from(i), -36.0, thickness + 11.6);
        let nut = Vec3::new(-17.5 + 7.0 * f64::from(i), 650.0, thickness + 10.0);
        long.push(line(start, nut)?);
        // Each one passes beside the pegs of the others
        short.push(line(nut, Vec3::new(end.x + 4.2, end.y, thickness + 10.0 + 1.1 * f64::from(i)))?);
    }
    let long = wires(&mut stage.shapes, &long, 1.0)?;
    stage.show("Strings", Look::Brass, long)?;
    let short = wires(&mut stage.shapes, &short, 1.0)?;
    stage.show("Strings over the head", Look::Brass, short)
}
