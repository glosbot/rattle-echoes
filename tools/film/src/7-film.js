// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The film: one time says everything. The page plays it; video.mjs takes its pictures one by one.

async function film() {
  const $ = (id) => document.getElementById(id), big = new URLSearchParams(location.search).has('render');
  const data = await unpack($('data').textContent);
  const design = assemble(data);
  $('words').setAttribute('aria-label', counted(ABOUT.text, data));
  design.parts.first = design.first;
  const drawn = drawing(data, design.parts, T), moves = motion(data, design.parts), pathOf = track(KEYS);
  const stageOf = scene(data, design, drawn, $('picture'), { big });
  stageOf.plates(moves.pose);
  const hud = words(data, design, moves, drawn, $('words'));
  const turned = { yaw: 0, pitch: 0, zoom: 1 };
  const order = stageOf.rooms.map((_, i) => i).sort((a, b) => stageOf.rooms[a].box[0] - stageOf.rooms[b].box[0]);
  const ground = STAGES[SITE.ground.stage] ?? { from: T.land?.[0], to: T.land?.[1] - 0.4 };
  let plain = false;

  /** Set everything that changes with the time. */
  function look(t) {
    const apart = moves.pose(stageOf.state, t), { uniforms, edgeUniforms, pens, camera } = stageOf;
    const view = pathOf(t), pitch = clamp(view.pitch + turned.pitch, -4, 90);
    const [w, h] = stageOf.size2, tall = h > w;
    // A tall film leaves room for the names beside the layers
    const beside = tall ? apart : 0;
    aim(camera, { ...view, w: view.w * turned.zoom * (1 + 0.32 * beside), h: view.h * turned.zoom, yaw: view.yaw + turned.yaw, pitch }, tall ? 0.74 : plain ? 0.96 : 0.84, tall ? 0 : -0.03, 0.24 * beside);
    const night = soft(span(t, ...T.dusk));
    uniforms.uNight.value = night;
    order.forEach((room, i) => { const on = span(t, mix(T.lamps[0], T.lamps[1], i / order.length), mix(T.lamps[0], T.lamps[1], i / order.length) + 0.25); uniforms.uBulbs.value[room].w = on * 2.7; });
    stageOf.panes.forEach((pane, i) => { uniforms.uPaneN.value[i].w = uniforms.uBulbs.value[pane.room].w; });
    uniforms.uPorch.value.forEach((lamp, i) => { lamp.w = span(t, T.lamps[1], T.lamps[1] + 0.3) * (stageOf.porch[i]?.power ?? 1); });
    BEAMS.forEach(({ power }, i) => { uniforms.uBeams.value[i * 3].w = power * soft(span(t, T.lamps[0], T.lamps[0] + 0.5)); });
    uniforms.uWipe.value = mix(...SITE.wipe, span(t, ...T.real));
    if (t >= T.real[1]) uniforms.uWipe.value = 99;
    uniforms.uSpread.value = SITE.ground.reach * soft(span(t, ground.from, ground.to + 0.4));
    if (T.open) { uniforms.uSpread.value *= Math.exp(Math.log(9000 / SITE.ground.reach) * span(t, ...T.open) ** 1.5); uniforms.uOpen.value = soft(span(t, ...T.open)); }
    edgeUniforms.uEdge.value = mix(0.62, 0.16, span(t, ...T.real)) * (1 - 0.6 * night);
    // The drawing: the plan goes when the slab comes, the measures when the ground comes
    const plan = 1 - span(t, ...T.paper), rest = 1 - span(t, ...T.freeze), layers = pens.uLayers.value;
    pens.uTime.value = t; pens.uScale.value = Math.max(tall ? w / 1080 * 1.15 : w / 1920, 0.62);
    layers[0] = layers[1] = layers[2] = layers[3] = plan; layers[4] = layers[5] = rest * mix(1, 0.6, span(t, 15, 17)); layers[6] = rest * mix(1, OWN.frame, span(t, 15, 17)); layers[7] = 1 - span(t, T.orbit[0] + 0.4, T.orbit[1]);
    for (const view3 of drawn.views) {
      const { sheet, upright, cut, from, to } = view3, fold = upright && !cut ? soft(span(t, ...T.fold)) : 0, mat = sheet.material.uniforms;
      mat.uShown.value = span(t, from, to);
      mat.uAlpha.value = upright && !cut ? mix(1, 0.75, fold) * (1 - span(t, ...T.unfold)) : 1 - span(t, T.orbit[0] + 0.4, T.orbit[1]);
      sheet.visible = t >= from && mat.uAlpha.value > 0;
      sheet.position.lerpVectors(view3.from3, view3.to3, fold); sheet.position.z += Math.sin(fold * Math.PI) * 4 * SIZE;
      sheet.quaternion.slerpQuaternions(view3.turn, view3.stand, fold);
    }
    drawn.folds.forEach(({ layer, stay }, i) => {
      const fold = stay ? 0 : soft(span(t, ...T.fold));
      layers[layer] = stay ? plan : mix(1, 0.75, fold) * (1 - span(t, ...T.unfold));
      stood(drawn.folds[i], fold, pens.uTurn.value[i]);
    });
    return { apart, night, view, gust: T.gust && span(t, ...T.gust) };
  }
  /** A view on its way from the paper (0) to its place around the design (1). */
  function stood({ on, middle, right, up }, fold, matrix) {
    const { Vector3: V, Quaternion: Q, Matrix4: M } = THREE, [r, u] = [new V(...right), new V(...up)];
    const turn = new Q().slerp(new Q().setFromRotationMatrix(new M().makeBasis(r, u, new V().crossVectors(r, u))), fold);
    const at = new V(...on, 0).lerp(new V(...middle), fold);
    matrix.compose(at, turn, new V(1, 1, 1)).multiply(new M().makeTranslation(-on[0], -on[1], 0));
  }
  let last = null;
  const show = (t, samples = 1, shutter = 0) => {
    stageOf.draw(t, (s) => (last = look(s)), samples, shutter * (t < T.orbit[0] ? 0.4 : 1));
    hud(t, { camera: stageOf.camera, apart: last.apart, night: last.night, plain, open: stageOf.uniforms.uOpen.value });
  };
  return { show, turned, stageOf, moves, drawn, design, set plain(v) { plain = v; }, size(w, h) { stageOf.size(w, h); $('words').width = w; $('words').height = h; } };
}
