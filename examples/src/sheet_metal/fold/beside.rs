// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The flat pattern of a sheet, shown beside the folded part.

use crate::draw::{line, wires};
use crate::{Look, Stage};
use echoes_kernel::{Frame, Matrix, Result, Vec3, curve::Segment, moved, sheet_metal::Sheet};

/// Where the flat pattern lies: that of the standing panel, moved by `off`.
pub(super) struct Beside {
    frame: Frame,
    off: Vec3,
    height: f64,
}

impl Beside {
    /// Shows the flat sheet, moved by `off`, as a part with this name.
    pub(super) fn show(stage: &mut Stage, sheet: &Sheet, off: Vec3, name: &str) -> Result<Beside> {
        let body = sheet.flat_body(&mut stage.shapes)?;
        let body = moved(&mut stage.shapes, &body, &Matrix { origin: off, ..Matrix::IDENTITY })?;
        stage.show(name, Look::Steel, body)?;
        let frame = sheet.panel_frame(sheet.standing())?;
        Ok(Beside { frame, off, height: sheet.rule().thickness })
    }

    /// Lines of the pattern as thin wires on the upper side of the flat sheet.
    pub(super) fn wires(&self, stage: &mut Stage, name: &str, look: Look, pieces: &[Segment]) -> Result<()> {
        if pieces.is_empty() {
            return Ok(());
        }
        let place = |p: Vec3| self.frame.point(p + Vec3::Z * (self.height + 0.3)) + self.off;
        let lines = pieces.iter().map(|piece| line(place(piece.start_point()), place(piece.end_point())));
        let lines = lines.collect::<Result<Vec<_>>>()?;
        let body = wires(&mut stage.shapes, &lines, 0.9)?;
        stage.show(name, look, body)
    }
}
