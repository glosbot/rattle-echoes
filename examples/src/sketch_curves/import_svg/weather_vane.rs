// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A weather vane cut out of copper sheet: a whale of Bézier curves, an arrow and four letters out of one file.

use super::svg_help::{only, raised};
use crate::draw::rod;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Matrix, Result, Vec2, Vec3, curve::Curve, cut, file::svg, join, measure, moved, solid::sphere, turn,
};
use std::f64::consts::FRAC_PI_2;

pub(super) const EXAMPLE: Example = Example {
    key: "weather_vane",
    name: "Weather vane with a whale",
    about: "A whale drawn with Bézier curves turns with the wind over the four quarters of the sky. Whale, arrow and \
            letters are elements of one SVG file; each is taken by its name and cut out of sheet metal.",
    look_at: "The skin of the whale has no facets, because its curves come out of the file as they are. Turn the vane with \
              the wind, and make the whale larger: the sheet keeps its thickness.",
    variants: &["SVG paths as sketch curves"],
    settings: &[
        Setting::factor("size", "Size of the whale", 1.0, 0.7, 1.3),
        Setting::length("sheet", "Thickness of the sheet", 4.0, 2.0, 8.0),
        Setting::angle("wind", "Where the wind comes from", 25.0, 0.0, 360.0),
        Setting::switch("letters", "Letters for the quarters", true),
    ],
    build,
};

/// The whole file, y down, as a drawing program saves it.
const FILE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="250mm" height="190mm" viewBox="0 0 250 190">
<title>Weather vane</title>
<path id="whale" d="M20 90C20 60 50 48 90 50C130 52 158 76 183 72C195 70 198 58 196 48C186 46 176 40 172 30
  C184 28 194 30 201 36C206 27 216 22 228 23C226 34 218 43 208 47C212 68 204 92 180 102C150 114.5 100 122 62 116
  C34 111.6 20 106 20 90z
  M60 56C60 42 52 32 38 30C44 22 58 22 64 31C70 22 84 22 90 30C76 32 68 42 68 56z
  M46 80a4 4 0 1 0 8 0a4 4 0 1 0-8 0z
  M72 92C82 106 96 112 112 109C101 103 93 96 90 87z"/>
<path id="arrow" d="M10 150L40 135V146H196L184 134H214L228 150L214 166H184L196 154H40V165z"/>
<g id="letters">
  <path id="north" d="M0 24V0H4L12 15V0H16V24H12L4 9V24z"/>
  <path id="east" d="M0 0H14V4H4V10H12V14H4V20H14V24H0z"/>
  <path id="south" d="M14 7A7 7 0 1 0 7 14A3 3 0 1 1 4 17H0A7 7 0 1 0 7 10A3 3 0 1 1 10 7z"/>
  <path id="west" d="M0 0H4L7 15L9.5 4H12.5L15 15L18 0H22L17 24H13.2L11 13L8.8 24H5z"/>
</g>
</svg>"##;
/// Where the axis of the vane runs through the drawing, and the height of the page.
const AXIS: f64 = 124.0;
const PAGE: f64 = 190.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (size, sheet) = (values.number("size")?, values.number("sheet")?);
    let wind = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, values.angle("wind")?)?;
    // The drawing stands upright: its x goes along the vane, its y up, and half of the sheet lies on each side
    let upright = |x: f64, z: f64| Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::new(x, 0.0, z) };
    let half = [-sheet / 2.0, sheet / 2.0];

    stage.step(
        "The whale",
        format!("The element \"whale\" of the file, {size} times as large, out of {sheet} mm sheet."),
    );
    let whale = only(FILE, "whale")?;
    let wide = svg::Way {
        only: Some("whale".into()),
        place: [Vec2::new(size, 0.0), Vec2::new(0.0, size), Vec2::ZERO],
        ..svg::Way::default()
    };
    let larger = svg::read(FILE.as_bytes(), &wide)?;
    // The belly lies 72 mm above the lower end of the page
    let over = upright(-AXIS * size, 84.0 - 72.0 * size);
    let (animal, area) = raised(&mut stage.shapes, &larger, half, &over)?;
    let (_, small) = raised(&mut stage.shapes, &whale, half, &Matrix::IDENTITY)?;
    stage.proof("Area of the whale", area, "mm²", small * size * size);
    stage.proof("Volume of the whale", measure(&stage.shapes, &animal)?.volume, "mm³", area * sheet);
    let eye = larger.shapes[0].paths.iter().flat_map(|path| &path.pieces).find_map(|piece| match piece.curve {
        Curve::Circle { radius, .. } => Some(radius),
        _ => None,
    });
    stage.proof("Radius of its eye", eye.unwrap_or(0.0), "mm", 4.0 * size);
    stage
        .step("Arrow and axis", "The arrow points to where the wind comes from. The whale sits in a slot of the tube.");
    let arrow = only(FILE, "arrow")?;
    let (arrow, _) = raised(&mut stage.shapes, &arrow, half, &upright(-AXIS, 58.0 - (PAGE - 150.0)))?;
    let tube = rod(&mut stage.shapes, Vec3::Z * 34.0, Vec3::Z * (84.0 + 14.0 * size), 5.0)?;
    let arrow = join(&stage.shapes, &[&arrow, &tube])?;
    let animal = cut(&stage.shapes, &animal, &[&tube])?;
    let animal = moved(&mut stage.shapes, &animal, &wind)?;
    stage.show("Whale", Look::Copper, animal)?;
    let arrow = moved(&mut stage.shapes, &arrow, &wind)?;
    stage.show("Arrow with its tube", Look::Brass, arrow)?;

    stage.step("The quarters", "A fixed cross under the vane, with a letter from the file at each end.");
    let mut cross = vec![
        rod(&mut stage.shapes, Vec3::Z * -120.0, Vec3::Z * 33.0, 5.0)?,
        sphere(&mut stage.shapes, Vec3::ZERO, 13.0)?,
    ];
    for (quarter, (name, wide)) in (0..).zip([("east", 14.0), ("north", 16.0), ("west", 22.0), ("south", 14.0)]) {
        let way = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, FRAC_PI_2 * f64::from(quarter))?;
        let end = way.x * 92.0;
        cross.push(rod(&mut stage.shapes, Vec3::ZERO, end, 3.0)?);
        if values.is_on("letters")? {
            // Each letter stands at the upper left corner of the page and faces south, or east on the other arm
            let letter = only(FILE, name)?;
            let stand = Matrix { origin: Vec3::new(-wide / 2.0, 0.0, 1.5 - PAGE), ..upright(0.0, 0.0) };
            let (letter, _) = raised(&mut stage.shapes, &letter, [-2.5, 2.5], &stand)?;
            let place = if quarter % 2 == 0 {
                Matrix { origin: end, ..Matrix::IDENTITY }
            } else {
                Matrix { origin: end, x: Vec3::Y, y: -Vec3::X, z: Vec3::Z }
            };
            cross.push(moved(&mut stage.shapes, &letter, &place)?);
        }
    }
    let cross = join(&stage.shapes, &cross.iter().collect::<Vec<_>>())?;
    stage.show("Post with the quarters", Look::Black, cross)
}
