---
name: film
description: Make a film of a design from its own solids, in which the plan is drawn and every part comes to its place, like the one of the house. Use it when somebody asks for an animation, an assembly film, a construction video or an exploded view of a design, or wants the film of the house again.
---

Follow [.agent/skills/04_film_a_design.md](../../../.agent/skills/04_film_a_design.md). What the tool needs from a design, and all constants of a story: [tools/film/README.md](../../../tools/film/README.md).

Only the film of the house again:

```
python3 tools/rattle.py run house out/house
python3 tools/film/page.py out/house/house.glb designs/house/film/story.js out/house/film.html
node tools/film/video.mjs out/house/film.html out/house/film.mp4
```
