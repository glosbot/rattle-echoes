# Fonts

Reads a font file into exact outlines, widths and pair spacing. Own code, written from the published OpenType format. Drawing a text with it is described in [`sketch/src/letters/README.md`](../../../sketch/src/letters/README.md), with all that is known about how Autodesk Fusion does it.

```rust
use io::font::Library;
use sketch::letters::Font;                                 // the trait with the functions of a face

let library = Library::read(&folders)?;                    // reads names only; look at library.damaged
let face = library.face("Arial", true, false)?;            // family, bold, italic
let measures = face.measures();                            // ascent, descent, gap between lines, average width
let a = face.glyph('A').ok_or("the font has no A")?;
let outline = face.outline(a)?;                            // contours of lines, parabolas and cubic curves
let next = face.advance(a)? + face.kerning(a, v);          // from the origin of A to that of V
```

- **Units**: all lengths are the font's own (`units_per_em`, mostly 2048), y upwards. `sketch::letters` turns them into millimetres.
- **Folders**: the caller names them. On Windows these are `%WINDIR%\Fonts`, then `%LOCALAPPDATA%\Microsoft\Windows\Fonts`.
- **Contours** come as Windows draws them at one pixel for each unit: a TrueType font has programs that move points, and `outline` runs them. `plain_outline` gives a letter as the file has it. Widths are not changed by the programs; in 18 fonts of Windows none of them moves a width at this size.
- **Holes** are not marked. `sketch::letters` finds them.
- **Errors**: a missing family, a missing style and a damaged file are errors with a text for the user. Nothing is replaced.

## What is read

- **Outlines**: `glyf` (lines and parabolas), `CFF ` and `CFF2` (lines and cubic curves), with FontMatrix, groups of letters (FDSelect 0, 3, 4) and letters that old PostScript fonts build from two others. Type 2 arithmetic, storage and conditions are run; `random` is an error.
- **Variable fonts**: `fvar`, `avar` (version 1), `gvar` with points that follow their neighbours, `cvar`, `HVAR`, `VVAR`, `MVAR` and the blends of `CFF2`. `Face::varied` gives the face at a place; the place is rounded to 16384ths as the format says. Changes are not rounded to whole units. A `Library` takes the instances named Bold, Italic and Bold Italic where there is no file of that style.
- **Characters**: `cmap` formats 0, 2, 4, 6, 8, 10, 12, 13 and variants (14, `Face::glyph_variant`). A symbol font answers for a character below 256 with the one at 0xF000 more. The Macintosh's map is the last choice. Maps of other sets (Shift JIS, Big5) are not read.
- **Pairs**: table `kern`, Microsoft's formats 0 and 2 and Apple's 0, 2 and 3. Apple's rules for whole words, format 1, are not read: a text set by the font's rules then ends in `Fault::Missing`, unless `Shaping::kerning` is off.
- **Styles**: `Face::extras` (underline, strike-through, slant, heights of capitals and small letters, upright text), `bold`, `italic`, `family`, `advance_down`, `top_origin`, `left_bearing`.
- **Files**: `.ttf`, `.otf`, collections, and WOFF 1 (`Face::read`; a `Library` does not list WOFF files). WOFF2 and Type 1 fonts are errors that name them.

`post.underlinePosition` is the top of the line in the OpenType text, and `Extras` takes it so. PostScript fonts meant the middle by it, and many fonts still carry that number; FreeType takes it as the top too.

## Not read

- `GPOS`, `GSUB` and `GDEF`: joined and right-to-left text is the business of the part that shapes it.
- `avar` version 2, colour and bitmap letters.

## Programs

The module `program` runs a font's instructions at the one size at which a unit is a pixel. The published description leaves open how the last 64th of a unit is rounded, and Windows differs from it in places. The rules in the code were found with an invented font that Windows drew, and are checked on it and on 49,820 letters of 16 fonts of Windows. What is different or not there:

- **Every letter starts afresh**: when a letter's program changes the font's list of distances, its storage or its own points, Windows keeps that for the letters drawn after it. Here the outline of a letter does not depend on what was drawn before.
- **Variable fonts**: `cvar` changes the distances first, and `GETVARIATION` and `GETINFO` answer for the place. The program moves the points from where they are, and measures what they were in whole units. FreeType 2.13 (version 35) draws an invented font at ten places within a 64th of a unit of ours; what Windows does there was not measured.
- **Stops as missing**: an instruction that this program does not know; a rounding that the format keeps for later; a program for a letter of several parts that is itself a stretched part of another one. No font that was checked has one of these.
- **Exact to a 64th of a unit only**: letters with `S45ROUND`, and parts that are enlarged or turned by something else than a quarter turn and have a program.
- **Not as Windows**: a program inside a stretched part that uses the letter's top or bottom as points.

## Checks

`tests/font.py` lets fontTools write tables, and `tests/font.rs` compares with them: characters, widths, pairs, and for each letter the contours, pieces, area, box and the sum of all points, as the file has them. `tests/font_windows.py` lets Windows draw letters at one pixel for each unit. What `outline` gives has to be equal to that in every bit.

```
cargo test -p io --test font                                              # invented fonts, damaged files
python -I io/tests/font.py installed arial.ttf impact.ttf                 # a table of this computer's fonts, 90 seconds
python -I io/tests/font_windows.py                                        # how Windows draws 16 of its fonts
cargo test -p io --test font -- --include-ignored --nocapture             # those too, 20 seconds
```

`tests/font_variable.py` asks HarfBuzz, fontTools and FreeType about variable fonts, among them every letter of Inter's at seven places; `tests/font_variable.rs` and `tests/font_formats.rs` compare invented fonts with values worked out by hand.

```
python -I io/tests/font_variable.py [inter|hinted]
cargo test -p io --test font_variable -- --include-ignored --nocapture
```

The invented fonts in `tests/font/` belong to the kernel and are in git. One of them, `moved.ttf` of `tests/font_programs.py`, has 28 letters whose programs use every instruction but INSTCTRL, with which the fonts of Windows turn their programs off, and GETVARIATION, for variable fonts. The tables made from real fonts stay in `io/out/`, because of the fonts' licences.
