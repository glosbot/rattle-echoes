# Film a design

From a wish such as "a house with two bedrooms, and show how it is put together" to a video of its own solids. [The house](../../docs/designs/house.md) is the example for every step: copy from it.

1. **Look at the wish.** When there is a film to follow, take its pictures, `ffmpeg -i GIVEN.mp4 -vf "fps=1,scale=360:-1,tile=6x5" given-%02d.png`, and write down what comes when, how the camera moves, and which words stand in the picture. Follow its order and its rhythm. Do not copy its design, its words or its marks.
2. **Plan.** All sizes into one file of constants, [plan.rs](../../designs/house/src/plan.rs), in millimetres. Test the sums: rooms and walls fill the outline, openings lie inside of their walls and do not touch.
3. **Build.** One solid for each thing that somebody would carry to the site. A part has a name, a look, a stage (the trade it belongs to) and a group (what moves together). Equal parts share one body. [kit.rs](../../designs/house/src/kit.rs), [file.rs](../../designs/house/src/file.rs), [check.rs](../../designs/house/src/check.rs)
4. **Check the solids before you film them.** No two parts share space: the first try of the house had 409 pairs that did. Read the STEP file with another program and compare the number of solids and the volume.
5. **Write the story.** Copy [story.js](../../designs/house/film/story.js) and change it. [The table](../../tools/film/README.md#what-the-story-says) says what each constant does.
6. **Look at single pictures**, one for each stage and one for each turn of the camera, wide and tall:

   ```
   python3 tools/film/page.py out/NAME/NAME.glb designs/NAME/film/story.js out/NAME/film.html
   node tools/film/video.mjs out/NAME/film.html out/NAME/look --at 2,9,14,20,26,33,42,49,58 --samples 4 --size 1280x720
   ```

   Nothing in front of the camera, no words on top of each other, no part that floats or flickers, nothing missing. Correct all that you see, then look again.
7. **Make the video**, look at one picture of every three seconds, and only then hand it over:

   ```
   node tools/film/video.mjs out/NAME/film.html out/NAME/film.mp4                    # --size 1080x1920 for a phone
   ffmpeg -i out/NAME/film.mp4 -vf "fps=1/3,scale=480:-1,tile=5x5" -frames:v 1 out/NAME/sheet.png
   ffmpeg -i out/NAME/film.mp4 -c:v libx264 -b:v 3.6M -maxrate 5M -bufsize 8M -movflags +faststart out/NAME/small.mp4
   ```

   The last line is for places that take no large files: 26 MB for a minute.
8. **Show it on [the page](../../app/README.md)**, under *Examples*. Put all of the build into one function as [make.rs](../../designs/house/src/make.rs) does, with a line said after each trade and `parts.txt` written last. Then the crate into [Cargo.toml](../../app/Cargo.toml), an entry into [examples.rs](../../app/src/examples.rs), and a WebP without a background into `app/page/`. The view joins parts with the same name, look, stage and group: 5,962 single parts were too much for a browser, 707 are not.

## Rules

- **Every number in the picture is true.** Counts come from the design. Sizes that the command line names are compared with the program [in a test](../../designs/house/tests/house.rs); five of them were wrong before that test was there.
- **No claims in the picture** about who made it, how fast or how well, unless you were asked for them.
- When you are asked how long it took, keep the times of the plan and the solids apart from the time of the film.
- A design that is private stays private: its page and its video hold its whole shape.
