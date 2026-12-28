# Letters

Draws a text as Autodesk Fusion does: every letter in its place, as areas with exact borders and holes. The font comes in through the small trait `Font`, which `io::font::Face` fills, so `sketch` needs no font files.

```rust
use sketch::letters::{Align, Place, Text, TextBox, TextPath, draw};

let face = io::font::Library::read(&folders)?.face("Arial", true, false)?;      // family, bold, italic
let place = TextBox { low, high, across: Align::Middle, down: Align::Middle, mirrored: false, upside_down: false, angle: 0.0 };
let text = Text { text: "HELLO".to_string(), height: 31.0, spacing: 0.0, place: Place::Box(place) };
let drawn = draw(&text, &face)?;                                                // drawn.areas, drawn.bounds

let ring = TextPath { path: vec![arc], above: true, across: Align::Middle };    // lines and arcs, one after the other
```

- `draw_in` takes a `Style` as well: see "More than Fusion" below. `draw` is `draw_in` with `Style::default()`.
- `draw` gives one `sketch::Area` for each separate part of a letter: two for an i. `spots` gives only the letters and their places.
- Lengths are in millimetres, in the plane z = 0. The pieces of all borders are numbered from 0, so each has its own number.
- Lines become `Curve::Line`. Each parabola and each cubic curve of the font becomes a `Curve::Spline` of degree 2 or 3 with 3 or 4 points. Files that Fusion wrote with Autodesk Translation Framework 15.15 have the same parabolas. Those written with 15.8 have a cubic spline in place of each parabola: through its two ends and its middle, with the lengths between these points as parameters and without curvature at the ends. In one file 263 of the 265 whole splines with three points are this curve to 1e-5 mm; the other two were not explained. Sharp bends have more points between, and which is not known. The splines leave the parabolas by up to 0.18 mm in letters 11 mm high, so letters in such files can only be compared at the ends and middles of their curves. The version stands in the header of a STEP file.

## What Fusion does

Measured in STEP files that Fusion wrote in 2026: 57 letters on two arcs and two centred lines, in three faces, stand within 2e-5 mm of where `spots` puts them. Of five more, in a fourth face, the distances between them agree as well. 51 letters of 17 short texts along lines showed the box around them.

1. **The height of a text is the drawn height of its A.** Not of the H: Palatino's H is 1413 high, its A 1427.
2. **Spacing is in percent of the font's average width** (`xAvgCharWidth`) and comes after every letter, spaces too. 0.2 in Palatino is 1.8 of 2048 units, so it can hardly be seen.
3. **Pairs come from table `kern`**, never from `GPOS`, and only in boxes. Along a path there are none.
4. **A centred line is centred by what is drawn**, to 2e-6 mm, not by the widths of its letters.
5. **Along a path letters stay stiff.** The middle of a letter's width touches the path, and the letter is turned as the path is there. Centred means by the widths. Above is the left side of the path's direction. **The width is larger where a letter reaches out of it**, by as much as it does on the left and on the right: Arial's _ has 1139 units and takes 1193, and r, which ends 16 units after its width, takes these too. The letter's origin stays at the beginning. In a box the widths stay as the font has them.
6. **The outlines are those that Windows gives after running the font's own programs** at one pixel for each unit. `io::font` runs them too. They change about half of the letters of Impact, Arial Black and Georgia, mostly by less than 2 units, few or none of other fonts, and no width in any of the 18 that were checked.
7. **A space counts in the box around a text**, as a square of one unit of the font below the baseline. Windows gives that square for every sign without an outline. A line of 31 mm in Impact without letters that reach below the baseline therefore has a box that begins 0.0191 mm below it. Seen in one file of Fusion, to 3e-6 mm; in four other lines letters reach lower and nothing is to be seen.
8. **The box around a text is made of the boxes that Windows tells of its letters**, `Outline::frame`. These hold all points of an outline, also those that only pull a curve: Arial's J has such a point 3.8 units to the left of what is drawn.
9. **Along a path the box of each letter after the first is 0.01 mm larger on every side.** So the box of "B1" begins at the B and ends 0.01 mm after the 1. This explains the places of 17 texts that a design puts in the middle of something by their boxes, to 1e-5 mm. Why Fusion does it is not known, and only letters of 2 mm were measured.

Measured in pictures that Fusion drew of a sketch with texts in frames, in Arial. The size of a pixel comes from a rectangle of known size in the same picture, and the outlines of whole lines were fitted to the pixels. Numbers are in units of the font, where the A is 1466 high:

10. **Lines follow each other by ascent + descent, without the gap** that the font asks for. In Arial that is 2288 (2355 with the gap); eleven distances in two pictures give 2286 on average. It makes no difference whether a line ends with `\n` or was broken.
11. **At the top, the A of the first line touches the edge**: its baseline lies 1473 below in one picture and 1436 in the other, where a pixel is 82 and 140. The ascent is 1854.
12. **In the middle stands what lies between the top of the first line's A and the last baseline.** In 18 frames with one line the baseline lies 731 ± 2 below the middle, half an A is 733. With the lines' ascent and descent it would be 710. A frame with two lines fits as well, to 0.4 of a pixel.
13. **A line wider than its frame takes as many words as fit; the next begins with the word after them**, at the edge where a line begins. It may run out of the frame below. Two broken lines were seen.

## Assumed

None of the files that were measured shows these:

- At the bottom, the last baseline touches the edge.
- Left puts the first letter's origin on the left edge, right the end of the last letter's width on the right edge.
- Whether a word still fits goes by the widths of its letters, and only a space is a place to break. The spaces there are left out, also from the box around the text. Neither of the two lines that were seen was a close case.
- Outlines that cross or touch inside one letter, as in Å, Ç and ą, are joined by `area2d::join`. A point belongs to the letter unless as many loops go around it one way as the other.
- Below a path: the letters read the same way, and the top of the A touches the path.
- Spacing along a path, and left and right along a path.
- In a box no letter has the margin of point 9. In the centred lines that were measured it would not show.

## Not done

These end with an error that says so. Nothing is drawn differently instead.

- A word wider than its box, because it isn't known where Fusion breaks it. `Style::words` says what to do instead.
- A text longer than its path. `TextAlong::fit` says what to do instead.
- Text that is read from right to left. `Setting::Font` sets it.
- Lines, accents and tabs with letters that stand below each other, and such letters in a box or along a path.
- Room between the letters of a joined script, such as Arabic: it would tear them apart. `Fit::Letters` stretches them.
- A line beside a path at a corner sharper than about 29 degrees.

## More than Fusion

`Style` says how a text is set and drawn. None of this was measured in Fusion.

- `setting`: `Setting::Font` sets by the rules of the font: ligatures, pairs along paths too, accents, joined letters. `Flow::Mixed` puts both directions in order by the algorithm of Unicode (UAX #9, checked with all of its test cases); other flows force one direction, also down and up.
- `curves`: `Curves::Cubic` puts a cubic spline in the place of each parabola of the font, one curve with one knot between its ends: through the ends and the middle, with the distances between them as parameters, and without curvature at the ends. It is for letters that have to agree with those of a program that draws them so. `Curves::Font`, the font's own curves, is the default.
- `bold` adds a square to each letter. The new border is exact: moved curves of the font and straight pieces. `slant` leans, `width` narrows, `size` takes the em instead of the A.
- `underlined`, `struck`: areas of their own behind those of the letters. `Lettering::joined` makes one area of what overlaps. Beside a path the line follows it, with sharp corners. Beside an ellipse or a spline no spline is exact; the border lies within 1e-7 mm of its place.
- `Place::Point` puts a text beside a point: OpenSCAD's `halign` and `valign` and the alignments of OpenCascade.
- `Place::Along` fits a text to its path: more room between the letters, wider letters, or a larger text. A closed path gets the same room between the last letter and the first. It also mirrors text along the path.
- Along an ellipse or a spline the distance is the length of the curve. A letter stands where it would on a line, stiff, with the direction that the curve has in the middle of the letter.

## For a program that takes over texts from Fusion

- Fusion rounds a text's height to 0.001 of the document's unit. In a document in inches 3 mm become 0.118 in = 2.9972 mm. Round before you call `draw`.

## Checks

- `sketch/tests/letters.rs`: letters and a font of rectangles, worked out by hand.
- `sketch/tests/letters_styled.rs`: the same for everything that a `Style` can do.
- `sketch/tests/bidi.rs`: both directions, with the test cases of Unicode.
- `io/tests/font_shaping.rs`: lines in 40 fonts against HarfBuzz.
- `io/tests/judged_text.rs`: texts against OpenCascade and OpenSCAD.
- `io/tests/letters.rs`: an invented font, from its file to the areas.
