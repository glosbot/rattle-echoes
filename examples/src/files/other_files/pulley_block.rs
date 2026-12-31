// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The assembly sheet of a pulley block: the parts moved apart with their trails, balloons and the parts list.

use super::lay;
use super::pulley_parts::parts;
use crate::{Example, Setting, Stage, Values};
use echoes_kernel::drawing::sheet::{
    Align, Balloon, Balloons, Column, Mark, Paper, PartView, PartsList, Piece, Reading, Sheet, Table, TitleBlock,
};
use echoes_kernel::drawing::{Explosion, Shown, View, exploded};
use echoes_kernel::{Body, Matrix, Result, Vec2, Vec3, moved};

pub(super) const EXAMPLE: Example = Example {
    key: "pulley_block",
    name: "Assembly sheet of a pulley block",
    about: "The sheet that goes into the box with a pulley block: every part moved along the axle, a trail back to where \
            it belongs, a balloon with its number, and the list that says what each number is and how many there are. It \
            is written as an SVG or a PDF file.",
    look_at: "The sheet on the board is read back out of the file; the assembled block stands beside it. Spread the parts \
              farther apart, take the trails or the balloons away, or ask for the PDF.",
    variants: &["SVG and PDF out"],
    settings: &[
        Setting::choice("format", "Written as", &["SVG", "PDF"]),
        Setting::length("spread", "Distance between the parts", 22.0, 17.0, 24.0),
        Setting::switch("trails", "Trails", true),
        Setting::switch("balloons", "Balloons and parts list", true),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let spread = values.number("spread")?;
    let (trails, balloons) = (values.is_on("trails")?, values.is_on("balloons")?);

    stage.step(
        "The parts",
        "Two cheeks, a grooved sheave, the axle with washers and nut, and two tie bolts with tubes.",
    );
    let parts = parts(&mut stage.shapes)?;

    stage.step(
        "Take it apart",
        format!("Each part moves along the axle, {spread} mm for each place it has in the row."),
    );
    let ways: Vec<Vec3> = parts.iter().map(|part| Vec3::Y * (part.way * spread)).collect();
    let bodies: Vec<&Body> = parts.iter().map(|part| &part.body).collect();
    let apart = exploded(&mut stage.shapes, &bodies, &Explosion::Given(ways.clone()))?;

    stage.step("The view", "Seen a little from the front and above, with the hidden lines left out.");
    let view = View::along(Vec3::new(-1.0, 0.62, -0.32), Vec3::Z)?;
    let shown = Shown { hidden: false, smooth: false };
    let mut ink = if trails { apart.trail_ink(&view)? } else { Default::default() };
    let moved_apart: Vec<&Body> = apart.bodies.iter().collect();
    let lines = echoes_kernel::drawing::hidden_lines(&stage.shapes, &moved_apart, &view)?;
    ink.add(echoes_kernel::drawing::ink(&lines, shown));

    let mut sheet = Sheet::new(Paper::Free(297.0, 210.0))?;
    sheet.group = 0.6;
    sheet.title_block(title())?;
    let mut items = PartsList::default();
    if balloons {
        stage.step("Parts list", "Equal parts are counted together; the list stands at the foot of the sheet.");
        // Numbered so that the balloons count clockwise round the view (ISO 6433)
        const ORDER: [&str; 8] = [
            "Nut M6",
            "Distance tube",
            "Nut M10",
            "Cheek plate",
            "Axle bolt M10",
            "Washer 10",
            "Sheave",
            "Tie bolt M6",
        ];
        let pieces = ORDER.iter().flat_map(|name| parts.iter().filter(move |part| part.name == *name));
        let pieces = pieces.map(|part| Piece { name: part.name.to_string(), ..Piece::default() });
        items = PartsList::collect(&pieces.collect::<Vec<_>>())?;
        let mut table = Table::new(vec![
            Column::new("Item", 13.0, Align::Middle),
            Column::new("Qty", 12.0, Align::Middle),
            Column::new("Designation", 55.0, Align::Left),
        ]);
        (table.row, table.header) = (6.0, 7.0);
        table.rows =
            items.items.iter().map(|i| vec![i.item.to_string(), i.pieces.to_string(), i.name.clone()]).collect();
        sheet.table(&table, Reading::Up, Vec2::new(20.0, 10.0))?;
    }
    let view_of = PartView::new(ink)?;
    let placed = sheet.place(&view_of, 1.0, Vec2::new(153.5, 133.0))?;

    if balloons {
        stage.step("Balloons", "One balloon for each line of the list, on the first part of its kind.");
        let mut marks = Vec::new();
        for (part, way) in parts.iter().zip(&ways) {
            let Some(point) = part.point else { continue };
            let item = items.items.iter().find(|item| item.name == part.name).map_or(0, |item| item.item);
            let on = view.point(point + *way);
            marks.push(Balloon::new(item, placed.point(Vec2::new(on.x, on.y)), Mark::Dot));
        }
        sheet.balloons(&marks, placed.rect, &Balloons { away: 5.0, all_sides: false, ..Balloons::default() })?;
    }
    let page = sheet.page()?;

    let place = lay::board(Vec3::ZERO);
    lay::sheet(stage, &page, values.choice("format")?, 1.5, &place)?;
    lay::backing(stage, page.size, 8.0, &place)?;

    stage.step("The block", "The same parts put together, standing beside their sheet.");
    let spot = Matrix { origin: place.point(Vec3::new(342.0, 75.0, 20.0)), ..Matrix::IDENTITY };
    for (number, part) in parts.iter().enumerate() {
        let body = moved(&mut stage.shapes, &part.body, &spot)?;
        stage.show(format!("{} {}", part.name, number + 1), part.look, body)?;
    }
    Ok(())
}

fn title() -> TitleBlock {
    let text = str::to_string;
    TitleBlock {
        owner: text("Example Works"),
        title: text("PULLEY BLOCK"),
        supplementary: text("Assembly"),
        number: text("EW-2001"),
        revision: text("A"),
        date: text("2026-03-14"),
        creator: text("drawing office"),
        approver: text("workshop"),
        kind: text("Assembly drawing"),
        paper: text("A4"),
        ..TitleBlock::default()
    }
}
