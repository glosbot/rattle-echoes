// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The workshop drawing of a pump cover: front view, section with hatching, dimensions and title block on an A4 sheet.

use super::lay;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::drawing::notes::{
    Direction, HoleNote, Label, Style, centre_mark, chain, diameter, hole_note, linear, pitch_circle,
};
use echoes_kernel::drawing::sheet::{Paper, PartView, Placed, Sheet, TitleBlock};
use echoes_kernel::drawing::{self, Along, Cut, Section, Shown, View, cut_sign, hidden_lines, section_view};
use echoes_kernel::{
    Body, Result, Shapes, Vec2, Vec3, cut,
    hole::{Depth, Hole},
    join, moved, solid,
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "pump_cover",
    name: "Workshop drawing of a pump cover",
    about: "The drawing that goes to the workshop with the order for a pump cover: the face with its bolt holes, the \
            section through its axis with the bore and the spigot, the sizes, and the title block. It is written as a \
            PDF or an SVG file, and the sheet on the board shows what those bytes hold.",
    look_at: "Read the sheet: every black stroke on it was read back out of the file, and the real cover stands beside \
              it. Change the number of bolt holes or the flange, switch hidden lines off, or take a half section.",
    variants: &["SVG and PDF out"],
    settings: &[
        Setting::choice("format", "Written as", &["PDF", "SVG"]),
        Setting::count("holes", "Bolt holes", 4, 3, 8),
        Setting::length("flange", "Diameter of the flange", 90.0, 74.0, 96.0),
        Setting::switch("hidden", "Hidden lines in the front view", true),
        Setting::switch("half", "Half section instead of a full one", false),
    ],
    build,
};

/// Diameters of the bore, of its counterbore and of the bolt holes.
const BORE: f64 = 16.0;
const SEAT: f64 = 26.0;
const BOLT: f64 = 7.0;
/// Along the axis: the boss before the flange, the flange, the spigot behind it, and the depth of the counterbore.
const BOSS: f64 = 14.0;
const THICK: f64 = 10.0;
const SPIGOT: f64 = 6.0;
const SEAT_DEPTH: f64 = 6.0;

/// The sizes that follow from the flange: diameters of boss and spigot and of the circle of the bolt holes.
fn sizes(flange: f64) -> [f64; 3] {
    [(0.44 * flange).round(), (0.55 * flange).round(), (0.78 * flange).round()]
}

/// Where the bolt holes are, seen from the front: the first one at the top, on the cutting line.
fn places(holes: u32, pitch: f64) -> Vec<Vec2> {
    let angle = |k: u32| FRAC_PI_2 + TAU * f64::from(k) / f64::from(holes);
    (0..holes).map(|k| Vec2::new(angle(k).cos(), angle(k).sin()) * (pitch / 2.0)).collect()
}

/// The cover with its axis along y, the face with the boss towards the front.
fn cover(shapes: &mut Shapes, flange: f64, holes: u32) -> Result<Body> {
    let [boss, spigot, pitch] = sizes(flange);
    let bar = |shapes: &mut Shapes, at: Vec2, from: f64, to: f64, diameter: f64| {
        let end = |y: f64| solid::End { centre: Vec3::new(at.x, y, at.y), radius: diameter / 2.0 };
        solid::cone(shapes, end(from), end(to))
    };
    let disc = bar(shapes, Vec2::ZERO, 0.0, THICK, flange)?;
    let front = bar(shapes, Vec2::ZERO, -BOSS, 0.0, boss)?;
    let back = bar(shapes, Vec2::ZERO, THICK, THICK + SPIGOT, spigot)?;
    let body = join(shapes, &[&disc, &front, &back])?;
    let mut tools = vec![
        bar(shapes, Vec2::ZERO, -BOSS - 2.0, THICK + SPIGOT + 2.0, BORE)?,
        bar(shapes, Vec2::ZERO, -BOSS - 2.0, -BOSS + SEAT_DEPTH, SEAT)?,
    ];
    for place in places(holes, pitch) {
        tools.push(bar(shapes, place, -2.0, THICK + 2.0, BOLT)?);
    }
    cut(shapes, &body, &tools.iter().collect::<Vec<_>>())
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (flange, holes) = (values.number("flange")?, values.count("holes")?);
    let (hidden, half) = (values.is_on("hidden")?, values.is_on("half")?);

    stage.step("The cover", format!("A flange of {flange} mm with a boss, a spigot, a bore and {holes} bolt holes."));
    let body = cover(&mut stage.shapes, flange, holes)?;

    stage.step("Front view", "One looks at the face with the boss. What lies behind is dashed.");
    let mut sheet = Sheet::new(Paper::Free(297.0, 210.0))?;
    sheet.group = 0.6;
    sheet.title_block(title())?;
    let lines = hidden_lines(&stage.shapes, &[&body], &View::front())?;
    let front = PartView::new(drawing::ink(&lines, Shown { hidden, smooth: false }))?;
    let front = sheet.place(&front, 1.0, Vec2::new(88.0, 134.0))?;

    stage.step("Section A-A", "The cover is cut through its axis, and the cut faces are hatched.");
    let cut_by = if half {
        Cut::Half { along: Along::Y, middle: 0.0, depth: 0.0, upper: true }
    } else {
        Cut::Whole { depth: 0.0 }
    };
    // ISO 128-44: a half section of a part that is symmetric needs no cutting line and no letters
    let letter = if half { String::new() } else { "A".to_string() };
    let section = Section { letter, ..Section::new(cut_by) };
    let view = section_view(&mut stage.shapes, &[&body], &View::left(), &section)?;
    let side = PartView::new(view.ink)?;
    let side = sheet.place(&side, 1.0, Vec2::new(180.0, 134.0))?;
    let far = flange / 2.0 + 3.0;
    let way = [Vec3::new(0.0, 0.0, -far), Vec3::new(0.0, 0.0, far)];
    if !half {
        sheet.add(cut_sign(&View::front(), &way, Vec3::X, "A")?.placed(1.0, 0.0, front.origin)?);
    }

    stage.step("Picture", "A small isometric view, for whoever does not read views.");
    let lines = hidden_lines(&stage.shapes, &[&body], &View::isometric())?;
    let picture = PartView::new(drawing::ink(&lines, Shown { hidden: false, smooth: false }))?;
    sheet.place(&picture, 0.6, Vec2::new(250.0, 134.0))?;

    stage.step("Sizes", "Diameters, the steps along the axis, the bolt circle and the note of the holes.");
    dimensions(&mut sheet, front, side, flange, holes)?;
    let page = sheet.page()?;

    let place = lay::board(Vec3::ZERO);
    lay::sheet(stage, &page, values.choice("format")?, 1.5, &place)?;
    lay::backing(stage, page.size, 8.0, &place)?;
    stage.step("The part", "The cover as it comes out of the workshop, beside its drawing.");
    let spot =
        echoes_kernel::Matrix { origin: place.point(Vec3::new(358.0, 70.0, 20.0)), ..echoes_kernel::Matrix::IDENTITY };
    let real = moved(&mut stage.shapes, &body, &spot)?;
    stage.show("Pump cover", Look::Aluminium, real)
}

fn title() -> TitleBlock {
    let text = str::to_string;
    TitleBlock {
        owner: text("Example Works"),
        title: text("PUMP COVER"),
        number: text("EW-1042"),
        revision: text("A"),
        date: text("2026-03-14"),
        creator: text("drawing office"),
        approver: text("workshop"),
        kind: text("Part drawing"),
        material: text("EN AW-6082"),
        paper: text("A4"),
        tolerances: text("ISO 2768-mK"),
        ..TitleBlock::default()
    }
}

fn dimensions(sheet: &mut Sheet, front: Placed, side: Placed, flange: f64, holes: u32) -> Result<()> {
    let [boss, spigot, pitch] = sizes(flange);
    let style = Style { decimals: 1, ..Style::default() };
    let round = Label { prefix: "⌀".to_string(), ..Label::default() };
    let none = Label::default();
    // In the section x runs against the y of space: the boss is on the right
    let at = |x: f64, z: f64| side.point(Vec2::new(x, z));
    let upright = |x: f64, size: f64, line: f64, label: &Label| {
        let (low, high) = (at(x, -size / 2.0), at(x, size / 2.0));
        linear(low, high, Direction::Vertical, at(line, 0.0), label, &style)
    };
    sheet.add(upright(-THICK, flange, -THICK - SPIGOT - 10.0, &round)?);
    sheet.add(upright(BOSS, SEAT, BOSS + 10.0, &round)?);
    sheet.add(upright(BOSS, boss, BOSS + 20.0, &round)?);
    let under = -flange / 2.0 - 9.0;
    let steps = [at(-THICK - SPIGOT, -spigot / 2.0), at(-THICK, -flange / 2.0), at(0.0, -flange / 2.0)];
    let steps = [steps[0], steps[1], steps[2], at(BOSS, -boss / 2.0)];
    sheet.add(chain(&steps, Direction::Horizontal, at(0.0, under), &none, &style)?);

    let centres: Vec<Vec2> = places(holes, pitch).iter().map(|p| front.point(*p)).collect();
    let middle = front.point(Vec2::ZERO);
    sheet.add(centre_mark(middle, flange / 2.0, 0.0, &style)?);
    sheet.add(pitch_circle(middle, pitch / 2.0, &centres, BOLT / 2.0, &style)?);
    let on = |angle: f64, radius: f64| middle + Vec2::new(angle.cos(), angle.sin()) * radius;
    let ring = drawing::arc(middle, pitch / 2.0, 0.0, TAU);
    sheet.add(diameter(&ring, on(-0.82, flange / 2.0 + 9.0), &none, &style)?);
    let bore = drawing::arc(middle, BORE / 2.0, 0.0, TAU);
    sheet.add(diameter(&bore, on(-2.42, flange / 2.0 + 9.0), &none, &style)?);
    // The hole farthest to the left carries the note, the upper one of two
    let left = |a: &Vec2, b: &Vec2| b.x.total_cmp(&a.x).then(a.y.total_cmp(&b.y));
    let hole = centres.iter().copied().max_by(|a, b| left(a, b)).unwrap_or(middle);
    let note = HoleNote::new(Hole::new(BOLT, Depth::Through), holes);
    let tip = hole + Vec2::new(-1.0, 1.0) * (BOLT / 2.0 * 0.5f64.sqrt());
    // The elbow stands left of the hole, so that the words run away from the cutting line and its letter
    sheet.add(hole_note(tip, Vec2::new(tip.x - 2.0, 190.0), &note, &style)?);
    Ok(())
}
