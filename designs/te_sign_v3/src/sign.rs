// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What all layers of one sign share: its size, its seam, and where its dowels and screws go.

use crate::artwork::Size;
use crate::dowels;
use crate::outline::outline;
use crate::plan::{FILE, Plan};
use crate::plane::{Line, Point, point_inside};
use crate::screws::{Screws, Site, Widths, check};
use crate::seam::Seam;
use crate::stack::{WALL_WIDTH, WallLayers};
use crate::trace::Trace;
use crate::walls::{GROOVE, Piece, boards, pieces};
use cad::{Outside, Result, Stop};
use io::json::Json;

/// One sign, before anything of it is built. Lengths in millimetres.
#[derive(Clone, Debug)]
pub struct Sign {
    /// Its width and height.
    pub size: Size,
    /// The silhouette.
    pub outline: Vec<Point>,
    /// The line on which every layer is cut, so that no piece is larger than a sheet of plywood.
    pub seam: Seam,
    /// The outlines of half A and half B.
    pub halves: [Vec<Point>; 2],
    /// A point well inside of each half.
    pub insides: [Point; 2],
    /// The boards of the outer wall.
    pub wall: WallLayers,
    /// What was drawn for it.
    pub plan: Plan,
    /// The pieces of which each board of the wall is made.
    pieces: Vec<Piece>,
    /// All lights, on a sign of this size.
    lights: Vec<Point>,
    /// The middle lines of the strips of the panels base.
    strips: Vec<Line>,
}

impl Sign {
    /// Reads the plan and lays the seam. `mode` says which seam.
    pub fn read(outside: &dyn Outside, size: Size, mode: &str, wall: WallLayers) -> Result<Sign> {
        let plan = Plan::read(outside)?;
        refuse_what_is_not_written(&plan.content)?;
        let outline = outline(size);
        let seam = Seam::of(outside, mode, size)?;
        let halves = [seam.halves[0].outline.clone(), seam.halves[1].outline.clone()];
        let insides = [point_inside(&halves[0], WALL_WIDTH)?, point_inside(&halves[1], WALL_WIDTH)?];

        let drawn = plan.size()?;
        let walls = plan.content.get("walls").ok_or_else(|| no("walls"))?;
        let pieces = pieces(&boards(walls, drawn, size, &outline)?)?;
        let (across, up) = (size.width / drawn.width, size.height / drawn.height);
        let strands = plan.strands()?;
        let lights: Vec<Point> = strands
            .iter()
            .flat_map(|strand| &strand.lights)
            .map(|light| (light.at.0 * across, light.at.1 * up))
            .collect();
        if lights.is_empty() {
            return Err(no("leds.per_panel"));
        }
        let trace = Trace::of_strokes(&plan.panel_base()?);
        let strips = trace.edges.iter().map(|edge| (size.place(edge.line.0), size.place(edge.line.1))).collect();
        Ok(Sign { size, outline, seam, halves, insides, wall, plan, pieces, lights, strips })
    }

    /// The strokes along which the panels base has its strips.
    pub fn strokes_of_base(&self) -> Result<Trace> {
        Ok(Trace::of_strokes(&self.plan.panel_base()?))
    }

    /// A point of the sign that is well away from its wall.
    pub fn inside(&self) -> Result<Point> {
        point_inside(&self.outline, 2.0 * WALL_WIDTH)
    }

    /// Where the dowels of half A and half B stand in a wall with a groove of this width.
    pub fn dowels(&self, groove: f64) -> Result<[Vec<Point>; 2]> {
        dowels::places(&self.pieces, &self.outline, &self.seam.line, self.insides, groove)
    }

    /// Where the screws go. All layers must have them at the same places; they do, because this always gives the same.
    pub fn screws(&self) -> Result<Screws> {
        Screws::place(&self.site(&self.dowels(GROOVE)?))
    }

    /// Stops when the screws do not go together with the measures that a user chose.
    pub fn check_screws(&self, widths: &Widths) -> Result<()> {
        let dowels = self.dowels(GROOVE)?;
        let site = self.site(&dowels);
        check(self.wall, widths, &Screws::place(&site)?, &site)
    }

    /// The dowels stand here as for a groove of 20.5 mm, whatever the groove of the wall is.
    fn site<'a>(&'a self, dowels: &'a [Vec<Point>; 2]) -> Site<'a> {
        Site {
            outline: &self.outline,
            seam: &self.seam.line,
            halves: &self.halves,
            dowels,
            lights: &self.lights,
            strips: &self.strips,
        }
    }
}

/// The plan can hold two things that this design does not use and that the original would: places of inserts that were
/// chosen by hand, and strokes of the panels base that lie on no stroke of the drawing. In the plan that there is, both
/// lists are empty.
fn refuse_what_is_not_written(plan: &Json) -> Result<()> {
    let list = |thing: Option<&Json>| thing.and_then(Json::as_list).unwrap_or_default().to_vec();
    if !list(plan.get("inserts").and_then(|inserts| inserts.get("points"))).is_empty() {
        return Err(not_written("a place of an insert that was chosen by hand"));
    }
    if list(plan.get("panel_base_drawn")).iter().any(|drawn| drawn.as_text().is_none()) {
        return Err(not_written("a stroke of the panels base that lies on no stroke of the drawing"));
    }
    Ok(())
}

fn no(key: &str) -> Stop {
    Stop::value(format!("{FILE}: no '{key}'"))
}

fn not_written(what: &str) -> Stop {
    Stop::new("NotImplementedError", format!("{FILE}: {what} is not written in Rattle"))
}
