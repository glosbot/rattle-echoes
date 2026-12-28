// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// A film of modules: one time says everything, as in the film of a build, but there is no drawing.

async function film() {
  const $ = (id) => document.getElementById(id), big = new URLSearchParams(location.search).has('render');
  const data = await unpack($('data').textContent), design = assemble(data);
  const world = stock(data, design), script = SCRIPT(world), moves = motion(world, script.tracks);
  // A key may say in `tall` what is different in an upright picture
  const pathOf = track(script.keys), upright = track(script.keys.map((key) => ({ ...key, ...key.tall })));
  $('words').setAttribute('aria-label', ABOUT.text);
  const openings = data.plan.walls.flatMap((wall) => wall.openings.map((opening) => ({ ...opening, wall })));
  const stageOf = scene(data, design, { folds: [], pen: [], views: [], openings }, $('picture'), { big });
  const hud = words(world, moves, script, $('words'));
  const turned = { yaw: 0, pitch: 0, zoom: 1 }, never = [1e6, 1e6 + 1];
  const { uniforms, edgeUniforms, camera } = stageOf;
  uniforms.uWipe.value = 99; uniforms.uSpread.value = 9000; uniforms.uOpen.value = 1;
  let plain = false;

  function look(t) {
    moves.pose(stageOf.state, t);
    const [w, h] = stageOf.size2, tall = h > w, view = (tall ? upright : pathOf)(t), pitch = clamp(view.pitch + turned.pitch, 1, 90);
    aim(camera, { ...view, w: view.w * turned.zoom, h: view.h * turned.zoom, yaw: view.yaw + turned.yaw, pitch }, tall ? 0.8 : 0.92, 0, 0);
    const night = soft(span(t, ...(T.dusk ?? never))) * (1 - soft(span(t, ...(T.dawn ?? never))));
    const lamp = (from, to) => span(t, from, to) * (1 - span(t, ...(T.off ?? never))), [on, all] = T.lamps ?? never;
    uniforms.uNight.value = night;
    stageOf.rooms.forEach((_, i) => { const from = mix(on, all, i / stageOf.rooms.length); uniforms.uBulbs.value[i].w = lamp(from, from + 0.25) * 2.7; });
    stageOf.panes.forEach((pane, i) => { uniforms.uPaneN.value[i].w = uniforms.uBulbs.value[pane.room].w; });
    uniforms.uPorch.value.forEach((light, i) => { light.w = lamp(all, all + 0.3) * (stageOf.porch[i]?.power ?? 1); });
    edgeUniforms.uEdge.value = 0.16 * (1 - 0.6 * night);
    // The shadows are made for what one sees
    const wide = Math.max(view.w, view.h) * turned.zoom;
    return { apart: 0, night, view, gust: T.gust && span(t, ...T.gust), focus: [view.at[0], view.at[1], Math.max(view.at[2], 0)], reach: clamp(Math.ceil(wide / 4) * 3.4, 6, 44) };
  }
  let last = null;
  const show = (t, samples = 1, shutter = 0) => {
    stageOf.draw(t, (s) => (last = look(s)), samples, shutter);
    hud(t, { camera, night: last.night, plain });
  };
  return { show, turned, stageOf, moves, design, world, set plain(v) { plain = v; }, size(w, h) { stageOf.size(w, h); $('words').width = w; $('words').height = h; } };
}
