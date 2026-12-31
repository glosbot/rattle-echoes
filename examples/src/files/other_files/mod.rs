// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Other formats: drawings that leave as SVG and PDF files, scenes that leave as USD files, exact bodies that go out and
//! come back as IGES and BREP files, and triangles as OBJ, PLY and OFF files both ways.

mod bench_vice;
mod boat_parts;
mod cardan_joint;
mod cardan_parts;
mod exchange;
mod impeller;
mod inflate;
mod lay;
mod lighthouse;
mod pdf;
mod pulley_block;
mod pulley_parts;
mod pump_cover;
mod read;
mod sailing_boat;
mod scene;
mod skateboard;
mod skateboard_parts;
mod spectacles;
mod strips;
mod sundial;
mod svg;
mod usd_text;
mod vice_parts;

use crate::Example;

pub(super) const ABOUT: &str = "Writes a finished sheet, with its views, sections, dimensions, parts list and title block, \
                                as an SVG or a PDF file for a printer, a plotter or an engraving machine. Arcs stay \
                                arcs, and the words of a PDF can be searched. Writes bodies with their names, looks, \
                                places and components as a USD file for programs that light, film or show scenes. Bodies \
                                with their exact faces also go out as IGES 5.3, as solids or as trimmed faces that are \
                                sewn again when read, with names, colours, parts and loose lines, and as the BREP text \
                                of OpenCascade, which keeps faces and parts but no names. Triangles go out and come in \
                                as OBJ, PLY and OFF files.";

pub(super) const EXAMPLES: &[Example] = &[
    pump_cover::EXAMPLE,
    pulley_block::EXAMPLE,
    sundial::EXAMPLE,
    lighthouse::EXAMPLE,
    skateboard::EXAMPLE,
    spectacles::EXAMPLE,
    cardan_joint::EXAMPLE,
    impeller::EXAMPLE,
    bench_vice::EXAMPLE,
    sailing_boat::EXAMPLE,
];
