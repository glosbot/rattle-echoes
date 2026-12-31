# drawing: views with hidden lines, and drawings on paper

Shows a body from any direction as exact lines, arcs and splines, visible and hidden, and writes them as SVG, DXF or PDF.

Lengths in millimetres, angles in radians. Everything that is drawn is `Ink`: curves with a `Pen`, words and black areas.

| What one wants | How |
| --- | --- |
| look at a body | `View`: front, back, left, right, top, bottom, isometric, along any direction, from an eye (perspective) |
| its lines | `hidden_lines`: sharp and smooth edges and the outlines of round faces, of one body or of many that hide each other. Curves are cut where others cross them, not at triangles. Each `Line` knows its curve in space, its curves on the drawing, whether it is visible, and its faces. `ink` gives them their pens |
| the same for a picture or a large assembly | `quick_lines`: polylines from the triangles of a body or of any mesh |
| look inside | `section_view`: whole, half, stepped, turned and broken-out sections with hatching, parts that stay uncut; `removed_section`, `cut_sign`, `title`; `hatch` alone |
| parts of a view | `detail`, `broken` along x or y, `clipped`, `exploded` with trails |
| dimensions and signs | `notes`: linear, aligned, angular, radius, diameter, arc length, chains, running and baseline dimensions, tolerances, fits of ISO 286, centre lines and marks, leaders, hole and bend notes, thread signs (ISO 6410), surface texture (ISO 1302), tolerance frames and datums (ISO 1101), edges (ISO 13715), welds (ISO 2553). All places are on paper; `Style::scale` gives the sizes of the part |
| a sheet | `sheet`: A0 to A4 and ANSI papers, frame with zones, title block, views in first or third angle at a scale that fits, tables, parts list with balloons, revisions, hole and bend tables, notes |
| a file | `svg`, `pdf` (many pages, words can be searched), `dxf` (layers and line types of AutoCAD 2000). Curves are exact where the format knows them, elsewhere within 0.001 mm |
| letters | `font`: our own strokes, upright, for ASCII, Latin-1 and the signs of drawings |

## What it cannot do

- `hidden_lines`: things less than about 0.006 mm before a line do not hide it. Where two bodies go into each other, the curve in which they cross is not drawn: join them first. `hidden_lines_and_grid` adds lines of equal u and v on round and free faces (`Kind::Grid`, drawn with `Shown::smooth`); the quick view has none. Refused when a body reaches behind the eye.
- `quick_lines` is as exact as the triangles: an outline can lie a few facet distances inside the true one, with short whiskers at its cusps.
- Sections: no perspective; a rib that is part of a body is hatched like the rest; steps only at right angles; one bend in a turned cut.
- Notes: nothing is moved out of the way of other ink; no jogged dimensions, no composite tolerance frames, no J welds; fits only for the common classes, grades 5 to 11, up to 500 mm.
- Files: nothing is read, DWG is not written. PDF uses its built-in letters and refuses more than 94 different ones outside of Latin-1.

What other programs say about them is in [`cases/judged`](../cases/judged), the files `drawings_*`.
