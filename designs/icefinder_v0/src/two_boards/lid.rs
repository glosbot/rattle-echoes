// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The Lid for two boards.
//!
//! The lower board stands on three posts with brass inserts, and a screw through both boards goes into each of them
//! The two switches and the USB socket rest on blocks of the Lid, so that the finger and the plug push
//! against plastic and not against solder. The battery lies between fences on the Lid.

use super::{TwoBoards, coax};
use crate::base::Base;
use crate::changes::{Change, Overlap, without_button_cradle, without_xiao_bed};
use crate::contract::Entry;
use crate::flat::{DRAWER, Ray, Span, Xy, both_sides, polar, radius_of, turn_of};
use crate::shapes::Shape;
use cad::{Result, Stop};

/// All changes in their order: first what goes, then what comes, then the pockets and holes.
pub fn changes(base: &Base, plan: &TwoBoards, overlap: Overlap) -> Result<Vec<Change>> {
    let Overlap { margin, .. } = overlap;
    let mut changes = vec![antenna_relief(base, plan, margin)?, without_xiao_bed(base, margin)?];
    changes.extend(without_button_cradle(base, margin)?);
    changes.push(without_slide_cradle(base, margin)?);
    changes.push(without_usb_tongue(base, margin)?);
    changes.extend(without_sleeve_posts(base, margin)?);

    changes.push(switch_block(base, plan, "mode", overlap)?);
    changes.push(switch_block(base, plan, "slide", overlap)?);
    changes.push(usb_shelf(base, plan, overlap)?);
    changes.extend(posts(base, plan, overlap)?);
    changes.extend(battery_fences(plan, overlap)?);

    changes.extend(insert_holes(plan, margin)?);
    changes.push(microphone_groove(plan, margin)?);
    changes.extend(moved_screw(base, plan, margin)?);
    changes.extend(coax::reliefs(&plan.wifi)?);
    changes.push(coil_pocket(plan, margin)?);
    changes.push(coil_lead_groove(base, plan, margin)?);
    Ok(changes)
}

/// The GNSS antenna is glued to the wall of the bore, so the ring of the Lid makes room for it.
fn antenna_relief(base: &Base, plan: &TwoBoards, margin: f64) -> Result<Change> {
    let r = [base.lip[0] - 0.1, base.lip[1] + 0.1];
    let degrees = plan.at("reservations.rf.lid_lip_relief.deg")?.span("")?;
    let ring = Shape::sector(r, degrees, [base.lid_face, base.lip_top + margin])?;
    Ok(Change::remove("Lid lip relief for the GNSS flex", ring))
}

/// The cradle of the wired power switch.
fn without_slide_cradle(base: &Base, margin: f64) -> Result<Change> {
    let switch = base.at("power_switch.base_part")?;
    let r = [switch.number("cradle.d.0")? - margin, base.outer + margin];
    let half = switch.number("cradle.t_half")? + margin;
    let z = [base.lid_face, switch.number("cradle.z.1")? + margin];
    let piece = beside_lip(base, Ray::at(switch.number("angle_deg")?), r, half, z)?;
    Ok(Change::remove("remove the wired slide cradle 265.6", piece))
}

/// The tongue that closed the USB opening from below. A shelf for the new socket replaces it.
fn without_usb_tongue(base: &Base, margin: f64) -> Result<Change> {
    let tongue = base.at("lid.usb_tongue")?;
    let r = [tongue.number("r_in")? - 1.2, base.outer + margin];
    let half = tongue.number("wing_s")? + margin;
    let z = [base.lid_face, tongue.number("upper_z_top")? + margin];
    let piece = beside_lip(base, TwoBoards::usb_ray(), r, half, z)?;
    Ok(Change::remove("remove the USB tongue 150", piece))
}

/// A block along a ray that leaves the ring of the Lid alone: it is whole above the ring, and beside it inside and
/// outside.
fn beside_lip(base: &Base, ray: Ray, r: Span, half: f64, [low, high]: Span) -> Result<Shape> {
    let ([inner, outer], top) = (base.lip, base.lip_top);
    let s = both_sides(half);
    let mut pieces = Vec::new();
    if high > top {
        pieces.push(Shape::block(ray, r, s, [low.max(top), high])?);
    }
    if low < top {
        let z = [low, high.min(top)];
        if r[0] < inner {
            pieces.push(Shape::block_within(ray, r, s, z, Some([0.0, inner]))?);
        }
        if r[1] > outer {
            pieces.push(Shape::block_within(ray, r, s, z, Some([outer, 60.0]))?);
        }
    }
    Shape::joined(pieces)
}

/// The four posts that carried the sleeve. The ring of the Lid and the rib that guides the bolt stay.
fn without_sleeve_posts(base: &Base, margin: f64) -> Result<Vec<Change>> {
    let rib = base.at("lid.rib")?;
    let below = base.lid_face - 1.0;
    let ring = Shape::ring(base.lip, [below, base.lip_top]);
    let rib = Shape::sector(rib.span("R")?, rib.span("deg")?, [below, rib.number("z.1")?])?;
    let gone = base.sleeve_posts()?.into_iter().map(|post| {
        let piece = Shape::post(post.centre(), post.radius + margin, [base.lid_face, post.z[1] + margin]);
        let name = format!("remove base boss {}", post.degrees);
        Change::remove(name, piece.without(vec![ring.clone(), rib.clone()]))
    });
    Ok(gone.collect())
}

/// The block under a switch and the post behind it, against which the finger pushes.
fn switch_block(base: &Base, plan: &TwoBoards, switch: &str, overlap: Overlap) -> Result<Change> {
    let block = plan.at("supports")?.at(switch)?;
    let ray = TwoBoards::switch_ray(switch)?;
    let root = base.lid_face - overlap.fuse;
    let top = block.number("block_top_z")?;
    let s = both_sides(block.number("block_s_half")?);
    // Outside it ends flush with the round shell.
    let block_under = Shape::block_within(ray, block.span("block_R")?, s, [root, top], Some([0.0, base.outer]))?;
    let mut pieces = vec![block_under];

    let s = both_sides(block.number("post_s_half")?);
    for piece in block.list("post")? {
        let (r, [low, high]) = (piece.span("R")?, piece.span("z")?);
        if piece.find("chamfer45_from_RZ").is_some() {
            let (from, to) = (piece.span("chamfer45_from_RZ")?, piece.span("chamfer45_to_RZ")?);
            pieces.push(overhang(ray, r, s, high, from, to)?);
        } else {
            let low = if low <= base.lid_face + 1e-6 { root } else { low };
            pieces.push(Shape::block(ray, r, s, [low, high])?);
        }
    }
    if let Some(cheeks) = block.find("cheeks") {
        let z = [top - overlap.fuse, cheeks.number("z.1")?];
        for side in cheeks.list("s")? {
            pieces.push(Shape::block(ray, cheeks.span("R")?, side.span("")?, z)?);
        }
    }
    Ok(Change::add(format!("{switch} Lid block + back-stop post"), Shape::joined(pieces)?))
}

/// A block that leans over the edge of the board. Its underside runs along a line from one point to another, given by
/// radius and height, at 45°, so that it prints without support.
fn overhang(ray: Ray, r: Span, s: Span, top: f64, from: Xy, to: Xy) -> Result<Shape> {
    let block = Shape::block(ray, r, s, [from[1].min(to[1]), top])?;
    let mut upward = [from[1] - to[1], to[0] - from[0]];
    if upward[1] < 0.0 {
        upward = [-upward[0], -upward[1]];
    }
    let length = radius_of(upward);
    let toward = ray.lift(upward[0] / length, 0.0, upward[1] / length);
    Ok(block.beside(ray.lift(from[0], 0.0, from[1]), toward))
}

/// The shelf under the USB socket. It has the outline of the pocket in the shell with a little air around, and ends
/// just below the board.
fn usb_shelf(base: &Base, plan: &TwoBoards, overlap: Overlap) -> Result<Change> {
    const AIR: f64 = 0.15;
    let pocket = plan.usb_pocket()?;
    let z = [base.lid_face - overlap.fuse, plan.at("brain")?.number("z.0")? - 0.10];
    let ray = TwoBoards::usb_ray();
    let inner = base.at("lid.usb_tongue")?.number("r_in")?;
    let wide_end = pocket.wide_to - AIR;
    let wide = Shape::block(ray, [inner, wide_end], both_sides(pocket.half_wide - AIR), z)?;
    let r = [wide_end - 0.5, pocket.narrow_to - AIR];
    let narrow = Shape::block(ray, r, both_sides(pocket.half_narrow - AIR), z)?;
    Ok(Change::add("USB shelf under the brain tab", Shape::joined(vec![wide, narrow])?))
}

/// The three posts under the boards.
fn posts(base: &Base, plan: &TwoBoards, overlap: Overlap) -> Result<Vec<Change>> {
    let radius = plan.insert()?.number("boss_d")? / 2.0;
    let mut posts = Vec::new();
    for (name, station) in plan.stations()? {
        let z = [base.lid_face - overlap.fuse, station.number("lid_boss.Z.1")?];
        let post = Shape::post(station.span("centre_xy")?, radius, z);
        posts.push(Change::add(format!("station {name} Lid boss"), post));
    }
    Ok(posts)
}

fn battery_fences(plan: &TwoBoards, overlap: Overlap) -> Result<Vec<Change>> {
    let fence = plan.at("pack.platform.fence")?;
    let within = Some([0.0, fence.number("clip_R")?]);
    let mut fences = Vec::new();
    for wall in fence.list("boxes_dt")? {
        let [low, high] = wall.span("z")?;
        let (d, t) = (sorted(wall.span("d")?), sorted(wall.span("t")?));
        let piece = Shape::block_within(DRAWER, d, t, [low - overlap.fuse, high], within)?;
        fences.push(Change::add(format!("pack fence {}", wall.text("name")?), piece));
    }
    Ok(fences)
}

fn sorted([a, b]: Span) -> Span {
    [a.min(b), a.max(b)]
}

/// The holes into which the brass inserts are melted.
fn insert_holes(plan: &TwoBoards, margin: f64) -> Result<Vec<Change>> {
    let insert = plan.insert()?;
    let (radius, [low, high]) = (insert.number("hole_d")? / 2.0, insert.span("hole_z")?);
    let mut holes = Vec::new();
    for (name, station) in plan.stations()? {
        let hole = Shape::post(station.span("centre_xy")?, radius, [low, high + margin]);
        holes.push(Change::remove(format!("station {name} insert hole"), hole));
    }
    Ok(holes)
}

/// The microphone hears through the window of the power switch. The groove leads there over the post of the switch.
fn microphone_groove(plan: &TwoBoards, margin: f64) -> Result<Change> {
    let block = plan.at("supports.slide")?;
    let groove = block.at("mic_groove")?;
    let top = block.number("post_top_z")?;
    let z = [top - groove.number("depth")?, top + margin];
    let piece = Shape::block(TwoBoards::switch_ray("slide")?, groove.span("R")?, groove.span("s")?, z)?;
    Ok(Change::remove("slide post mic groove", piece))
}

/// One of the screws of the Lid moves away from the GNSS antenna. Its old hole is filled, and the new one has the same
/// profile: wide for the head, then narrow.
fn moved_screw(base: &Base, plan: &TwoBoards, margin: f64) -> Result<[Change; 2]> {
    let screws = plan.at("lid_screws")?;
    let away = screws.number("R")?;
    let (old, new) = (screws.number("moved.from_deg")?, screws.number("moved.to_deg")?);
    let profile = screws.list("lid")?;
    let (head, shaft) = (step(&profile, 2.1)?, step(&profile, 1.15)?);
    let (wide, head_end) = (head.number("r")?, head.number("z.1")?);

    let fill = Shape::post(polar(away, old), wide, [base.lid_rear, base.lid_face]);
    let at = polar(away, new);
    let hole = Shape::joined(vec![
        Shape::post(at, wide, [base.lid_rear - margin, head_end]),
        Shape::post(at, shaft.number("r")?, [head_end - 0.01, base.lid_face + margin]),
    ])?;
    Ok([
        Change::add(format!("fill Lid screw hole {old:.1}"), fill),
        Change::remove(format!("Lid screw hole {new:.1}"), hole),
    ])
}

/// The part of a hole's profile that has this radius.
fn step<'a>(profile: &[Entry<'a>], radius: f64) -> Result<Entry<'a>> {
    for step in profile {
        if (step.number("r")? - radius).abs() < 1e-6 {
            return Ok(*step);
        }
    }
    Err(Stop::new("IndexError", "list index out of range"))
}

/// The pocket for the NFC coil under the battery.
fn coil_pocket(plan: &TwoBoards, margin: f64) -> Result<Change> {
    let pocket = plan.at("pack.platform.coil_pocket")?;
    let [low, high] = pocket.span("z")?;
    let piece = Shape::block(DRAWER, pocket.span("d")?, pocket.span("t")?, [low, high + margin])?;
    Ok(Change::remove("NFC coil pocket", piece))
}

/// The groove for the coil's two twisted wires, 1 mm wide and 0.5 deep. At the bends it is round.
fn coil_lead_groove(base: &Base, plan: &TwoBoards, margin: f64) -> Result<Change> {
    const HALF: f64 = 0.5;
    let z = [base.lid_face - 0.5, base.lid_face + margin];
    let route = plan.at("reservations.rf.nfc_lead")?.outline("route_xy")?;
    let mut pieces = Vec::new();
    for ends in route.windows(2) {
        let [from, to] = [ends[0], ends[1]];
        let ray = Ray::at(turn_of([to[0] - from[0], to[1] - from[1]]));
        let ([start, s], [end, _]) = (ray.read(from), ray.read(to));
        pieces.push(Shape::block(ray, sorted([start, end]), [s - HALF, s + HALF], z)?);
    }
    let bends = route.iter().take(route.len().saturating_sub(1)).skip(1);
    pieces.extend(bends.map(|bend| Shape::post(*bend, HALF, z)));
    Ok(Change::remove("NFC coil cable groove", Shape::joined(pieces)?))
}
