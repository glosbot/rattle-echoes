// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A phone stand bent from one strip of sheet, beside the flat strip that is cut for it.

use super::beside::Beside;
use crate::draw::{at, raise, rectangle, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Vec2, Vec3, measure,
    sheet_metal::{Allowance, Fold, FoldLine, Rule, Sheet},
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "phone_stand",
    name: "Folded phone stand",
    about: "A phone stand bent from one strip of aluminium sheet with four bends. The cable slot is cut while the strip is \
            flat and runs on across two of the bends, and the flat strip beside it shows where each bend line lies.",
    look_at: "Move the share of the fold from flat to finished and watch the strip stand up. A larger K factor makes the flat \
              strip longer although the folded stand keeps its size; red lines bend up, blue ones down.",
    variants: &["bend along a line", "unfold with K factor, fold back", "flat pattern with bend lines"],
    settings: &[
        Setting::factor("folded", "Share of the fold that is made", 1.0, 0.0, 1.0),
        Setting::factor("k", "K factor", 0.45, 0.3, 0.5),
        Setting::angle("lean", "Angle of the backrest", 65.0, 55.0, 72.0),
        Setting::length("thickness", "Thickness of the sheet", 1.5, 1.0, 2.0),
    ],
    build,
};

/// Width of the strip, and the straight parts from the foot to the lip.
const WIDTH: f64 = 76.0;
const FOOT: f64 = 22.0;
const BACKREST: f64 = 92.0;
const LEDGE: f64 = 13.0;
const LIP: f64 = 11.0;
/// The angle of the rear leg to the table, and the slot for the charging cable.
const REAR: f64 = 70.0;
const SLOT: f64 = 15.0;
const SLOT_BACK: f64 = 20.0;
const SLOT_LIP: f64 = 4.0;
const ROUND: f64 = 6.0;

/// The finished strip with a rear leg of this length, and where its cable slot begins and ends.
fn stand(rule: &Rule, lean: f64, rear: f64) -> Result<(Sheet, [f64; 2])> {
    let r = rule.radius;
    // From the foot towards the lip: the angle and the flat leg behind each bend
    let turns =
        [(REAR.to_radians(), rear), (-(lean + REAR.to_radians()), BACKREST), (FRAC_PI_2, LEDGE), (FRAC_PI_2, LIP)];
    let mut starts = Vec::new();
    let mut x = FOOT;
    for (angle, leg) in turns {
        let width = rule.width(angle, r)?;
        starts.push((x, width));
        x += width + leg;
    }
    let outline = rectangle(at(0.0, 0.0), at(x, WIDTH))?;
    let mut sheet = Sheet::flat(rule, &Frame::WORLD, &[outline])?;
    let corners = sheet.corners()?;
    sheet = sheet.round_corners(&corners, ROUND)?;
    for ((angle, _), (from, _)) in turns.into_iter().zip(&starts) {
        let fold = Fold {
            panel: sheet.panels().len() - 1,
            at: Vec2::new(*from, 0.0),
            along: Vec2::new(0.0, -1.0),
            angle,
            radius: None,
            line: FoldLine::Start,
        };
        sheet = sheet.fold(&fold)?;
    }
    let slot = [starts[2].0 - SLOT_BACK, starts[3].0 + starts[3].1 + SLOT_LIP];
    Ok((sheet, slot))
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (share, k, t) = (values.number("folded")?, values.number("k")?, values.number("thickness")?);
    let lean = values.angle("lean")?;
    let rule = Rule { radius: 2.0, allowance: Allowance::K(k), ..Rule::new(t) };

    // The rear leg is as long as it has to be for the lower bend of the backrest to rest on the table
    let (trial, _) = stand(&rule, lean, 80.0)?;
    let body = trial.body(&mut stage.shapes)?;
    let low = measure(&stage.shapes, &body)?.low.z;
    let rear = 80.0 - low / REAR.to_radians().sin();
    let (sheet, [from, to]) = stand(&rule, lean, rear)?;

    stage.step("Strip", "The flat strip with round corners, cut to its length for the K factor of the sheet.");
    let whole = sheet.flat_body(&mut stage.shapes)?;
    stage.before("Uncut strip", whole)?;

    stage.step("Cable slot", "A slot of 15 mm for the charging cable, cut in the flat strip across two bend lines.");
    let slot = rectangle(at(from, (WIDTH - SLOT) / 2.0), at(to, (WIDTH + SLOT) / 2.0))?;
    let sheet = sheet.cut(&[slot])?;

    stage.step("Four bends", "Lip, ledge, backrest and rear leg are bent along lines across the strip.");
    let folded = sheet.body_at(&mut stage.shapes, &vec![share; sheet.bends().len()])?;
    stage.show("Stand", Look::Aluminium, folded.clone())?;

    let pattern = sheet.flat_pattern()?;
    let widths = sheet.bends().iter().map(|bend| bend.angle.abs() * (bend.radius + k * t)).sum::<f64>();
    let straight = FOOT + rear + BACKREST + LEDGE + LIP;
    stage.proof("Length of the flat strip", pattern.high.x - pattern.low.x, "mm", straight + widths);
    let area = (straight + widths) * WIDTH - (4.0 - PI) * ROUND * ROUND - (to - from) * SLOT;
    stage.proof("Area of the flat pattern", pattern.area, "mm²", area);
    if share == 1.0 {
        let bow = |angle: f64| angle.abs() / 2.0 * ((2.0 + t).powi(2) - 4.0);
        let bows: f64 = sheet.bends().iter().map(|bend| bow(bend.angle)).sum();
        // The slot takes the straight parts that it covers, and both bends that lie between them
        let gone = SLOT * (t * (SLOT_BACK + LEDGE + SLOT_LIP) + 2.0 * bow(FRAC_PI_2));
        let volume = WIDTH * (t * straight + bows) - (4.0 - PI) * ROUND * ROUND * t - gone;
        stage.proof("Volume of the stand", measure(&stage.shapes, &folded)?.volume, "mm³", volume);
    }

    stage.step(
        "Flat pattern",
        "The strip as it is cut out, with the middle of each bend: red bends up, blue bends down.",
    );
    let beside = Beside::show(stage, &sheet, Vec3::Y * -(WIDTH + 30.0), "Flat strip")?;
    let lines = |up: bool| pattern.lines.iter().filter(move |line| (line.angle > 0.0) == up);
    let up: Vec<_> = lines(true).flat_map(|line| line.middle.iter().cloned()).collect();
    let down: Vec<_> = lines(false).flat_map(|line| line.middle.iter().cloned()).collect();
    beside.wires(stage, "Bend lines up", Look::Red, &up)?;
    beside.wires(stage, "Bend line down", Look::Blue, &down)?;

    if share == 1.0 {
        stage.step("Phone", "A phone of 72 x 146 x 8 mm leans on the backrest and stands on the ledge.");
        let index = sheet.panels().len() - 3;
        let frame = sheet.panel_frame(index)?;
        // The backrest ends where the bend to the ledge begins; the phone stands a little before it
        let end = sheet.bends()[2].at.x;
        let low = end - 146.0;
        let phone = rounded_rectangle(at(low, WIDTH / 2.0 - 36.0), at(end - 0.4, WIDTH / 2.0 + 36.0), 8.0)?;
        let lifted = Frame { origin: frame.point(Vec3::Z * (t + 0.05)), ..frame };
        let body = raise(&mut stage.shapes, &lifted, &[phone], 8.0)?;
        stage.show("Phone", Look::Black, body)?;
        let screen = rounded_rectangle(at(low + 6.0, WIDTH / 2.0 - 32.0), at(end - 9.0, WIDTH / 2.0 + 32.0), 4.0)?;
        let top = Frame { origin: frame.point(Vec3::Z * (t + 8.1)), ..frame };
        let body = raise(&mut stage.shapes, &top, &[screen], 0.2)?;
        stage.show("Screen", Look::Blue, body)?;
    }
    Ok(())
}
