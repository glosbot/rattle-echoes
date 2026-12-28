// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a mould needs: where a part has to be divided so that its halves come out, and whether they do.

mod halves;
mod parting;
mod sheet;
mod shrink;
mod silhouette;
mod slope;
mod split;
mod trace;
mod undercut;

pub use halves::{Halves, split_mould};
pub use parting::{Parting, PartingLine, parting};
pub use sheet::parting_surface;
pub use shrink::allow_shrinkage;
pub use slope::{Slope, slopes};
pub use split::split_silhouette;
pub use undercut::{Undercut, undercuts};
