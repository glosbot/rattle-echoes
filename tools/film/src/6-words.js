// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// What stands around the picture: the view, the command line, the parts so far and the names of the materials.

/** Puts the numbers of the design into a text. */
function counted(text, data) {
  const openings = data.plan.walls.reduce((sum, wall) => sum + wall.openings.length, 0);
  return text.replace('{parts}', data.parts.length.toLocaleString('en-US')).replace('{materials}', data.looks.length).replace('{openings}', openings);
}

function words(data, design, moves, drawn, canvas) {
  const pen = canvas.getContext('2d');
  const mono = 'ui-monospace, "SF Mono", "Cascadia Mono", Consolas, Menlo, monospace', sans = '"Segoe UI", system-ui, -apple-system, "Helvetica Neue", sans-serif';
  const total = design.parts.length.toLocaleString('en-US');
  const say = [...drawn.events.map(({ time, text }) => ({ t: time, text })),
    ...STAGES.map(({ from, say: text }) => ({ t: from, text })), ...SAY,
  ].map(({ t, text }) => ({ t, text: counted(text, data) })).sort((a, b) => a.t - b.t);
  const names = TAGS.map((tag) => {
    const far = (p) => Math.hypot(...p.center.map((v, a) => v - tag.at[a])), all = design.parts.filter((p) => p.stage === tag.stage && p.name === tag.name);
    if (!all.length) throw new Error(`No part for the name ${tag.text}`);
    return { ...tag, part: all.reduce((best, p) => (far(p) < far(best) ? p : best)) };
  });
  const layers = LAYERS.map((layer) => ({ ...layer, count: design.parts.filter((p) => layer.stages.includes(p.stage)).length }));
  const around = data.plan.outline.map((at) => at.map((v) => v / 1000));
  const css = ([, r, g, b]) => `rgb(${[r, g, b].map((c) => Math.round(255 * (c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055))).join(' ')})`;

  const project = (camera, [x, y, z]) => {
    const v = new THREE.Vector3(x, y, z).project(camera);
    return [(v.x + 1) / 2 * canvas.width, (1 - v.y) / 2 * canvas.height, v.z];
  };

  /** Draw all words for a time. */
  return function draw(t, { camera, apart, night, plain, open = 0 }) {
    // Before a bright sky the words are dark
    const day = open * (1 - night) > 0.5, INK = day ? { line: 'rgb(40 28 18 / .8)', dot: '#2a1d12', name: '#21160c', count: '#5b4a3a', halo: 'rgb(255 246 232 / .95)', view: '#5b4a3a', parts: '#21160c' } : { line: 'rgb(255 255 255 / .75)', dot: '#fff', name: '#f4f6f7', count: '#9fb0bc', halo: 'rgb(10 14 18 / .9)', view: '#8fa0ac', parts: '#eef2f4' };
    const w = canvas.width, h = canvas.height, tall = h > w, u = tall ? w / 1080 * 1.5 : Math.max(Math.min(w / 1920, h / 1080), 0.52);
    const text = (words, x, y, size, color, { font = mono, align = 'left', weight = 400 } = {}) => {
      pen.font = `${weight} ${size * u}px ${font}`; pen.textAlign = align; pen.fillStyle = color; pen.textBaseline = 'alphabetic'; pen.fillText(words, x, y);
      return pen.measureText(words).width;
    };
    pen.clearRect(0, 0, w, h);
    const edge = 26 * u, bar = 40 * u, tabs = 30 * u, bottom = h, begun = STAGES.findLastIndex(({ from }) => t >= from), full = moves.bills.findLastIndex((bill) => bill.some(({ times }) => moves.passed(times, t) > 0)), stage = Math.min(begun, Math.max(full, 0));
    const flat = t < T.orbit[0] + 0.5, real = t > T.real[0] + 1;

    // Names of the materials and of the layers
    const label = (from, to, words, count, alpha, side) => {
      if (alpha <= 0) return;
      pen.globalAlpha = alpha; pen.strokeStyle = INK.line; pen.fillStyle = INK.dot; pen.lineWidth = Math.max(1, 1.3 * u);
      pen.beginPath(); pen.moveTo(...from); pen.lineTo(...to); pen.stroke(); pen.beginPath(); pen.arc(from[0], from[1], 3.6 * u, 0, 7); pen.fill();
      const gap = 9 * u * side, align = side > 0 ? 'left' : 'right';
      pen.shadowColor = INK.halo; pen.shadowBlur = 8 * u;
      const wide = text(words, to[0] + gap, to[1] + 6 * u, 18, INK.name, { font: sans, align, weight: 600 });
      if (count) text(count, to[0] + gap + (wide + 9 * u) * side, to[1] + 6 * u, 16, INK.count, { align });
      pen.shadowBlur = 0; pen.globalAlpha = 1;
    };
    names.forEach(({ part, text: words, side, lift }, i) => {
      const alpha = span(t, T.tags[0] + i * 0.18, T.tags[0] + i * 0.18 + 0.3) * (1 - span(t, T.tags[1] - 0.4, T.tags[1]));
      const from = project(camera, part.center), reach = (tall ? 70 : 120) * u, high = lift[tall ? 1 : 0] * u;
      const to = [clamp(from[0] + side * reach, (side > 0 ? 30 : 210) * u, w - (side > 0 ? 210 : 30) * u), from[1] + high];
      label(from, to, words, '', alpha, side);
    });
    if (apart > 0.5) layers.forEach(({ text: words, count, height }, i) => {
      const alpha = span(apart, 0.72 + i * 0.022, 0.8 + i * 0.022);
      const corner = around.map(([x, y]) => project(camera, [x, y, height])).reduce((a, b) => (b[0] > a[0] ? b : a));
      if (tall) {
        pen.globalAlpha = alpha; pen.shadowColor = INK.halo; pen.shadowBlur = 8 * u;
        const wide = text(count.toLocaleString('en-US'), w - edge, corner[1] + 6 * u, 15, INK.count, { align: 'right' });
        text(words.split(':')[0], w - edge - wide - 9 * u, corner[1] + 6 * u, 16.5, INK.name, { font: sans, align: 'right', weight: 600 }); pen.shadowBlur = 0; pen.globalAlpha = 1;
      } else label(corner, [Math.max(corner[0] + 60 * u, w * (SITE.names ?? 0.70)), corner[1]], words, count.toLocaleString('en-US'), alpha, 1);
    });

    // View and parts
    const top = edge + 14 * u, dim = '#8fa0ac', view = flat ? '[Top] [2D wireframe]' : real ? '[Custom view] [Realistic]' : '[Custom view] [Shaded with edges]';
    if (!plain) text(view, edge, top, 15, INK.view);
    if (stage >= 0 && !plain) {
      const shown = 1 - span(t, T.real[0] + 0.6, T.real[0] + 1.2), placed = moves.placed(t).toLocaleString('en-US'), x = w - edge;
      const alpha = Math.min(span(t, STAGES[0].from, STAGES[0].from + 0.4), 1);
      pen.globalAlpha = alpha;
      const wide = text(` / ${total}`, x, top, 15, INK.view, { align: 'right' }); text(`parts ${placed}`, x - wide, top, 15, INK.parts, { align: 'right', weight: 600 });
      pen.globalAlpha = alpha * shown;
      if (shown > 0) {
        text(STAGES[stage].title, x, top + 40 * u, 25, '#f4f6f7', { font: sans, align: 'right', weight: 600 });
        moves.bills[stage].map(({ look, times }) => ({ look, n: moves.passed(times, t) })).filter(({ n }) => n).slice(0, tall ? 4 : 6).forEach(({ look, n }, i) => {
          const y = top + (70 + i * 27) * u;
          text(`${data.looks[look][0]}  ${String(n).padStart(4, ' ')}`, x - 24 * u, y, 15, '#c9d3da', { align: 'right' });
          pen.fillStyle = css(data.looks[look]); pen.fillRect(x - 15 * u, y - 12 * u, 15 * u, 15 * u); pen.strokeStyle = 'rgb(255 255 255 / .25)'; pen.lineWidth = 1; pen.strokeRect(x - 15 * u, y - 12 * u, 15 * u, 15 * u);
        });
      }
      pen.globalAlpha = 1;
    }

    // Axes
    if (!plain) {
      // On the lawn nobody could read the axes and the last command
      const quiet = 1 - span(t, ...T.real);
      const base = [edge + 26 * u, bottom - bar - tabs - 68 * u], e = camera.matrixWorld.elements;
      for (const [axis, color, name] of [[0, '#e25b5b', 'X'], [1, '#69c46d', 'Y'], [2, '#5b96ea', 'Z']]) {
        const x = e[axis] * 44 * u, y = -e[4 + axis] * 44 * u;
        if (Math.hypot(x, y) < 4 * u) continue;
        pen.globalAlpha = quiet; pen.strokeStyle = color; pen.lineWidth = 2 * u; pen.beginPath(); pen.moveTo(...base); pen.lineTo(base[0] + x, base[1] + y); pen.stroke();
        text(name, base[0] + x * 1.3, base[1] + y * 1.3 + 5 * u, 13, color, { align: 'center' });
      }
      pen.globalAlpha = 1;
      // Command line
      const n = say.findLastIndex((s) => s.t <= t), y = bottom - tabs;
      pen.fillStyle = 'rgb(48 57 66 / .92)'; pen.fillRect(0, y - bar, w, bar); pen.fillStyle = 'rgb(27 33 40 / .96)'; pen.fillRect(0, y, w, h - y);
      if (n > 0) text(say[n - 1].text, edge, y - bar - 10 * u, 13.5, `rgb(143 160 172 / ${0.65 * quiet})`);
      if (n >= 0) {
        const shown = say[n].text.slice(0, Math.floor((t - say[n].t) * 90) + 1), [verb, ...rest] = shown.split('  ');
        const first = text('> ', edge, y - bar * 0.33, 17, '#e06a4a', { weight: 700 }), second = text(verb, edge + first, y - bar * 0.33, 17, '#ffffff', { weight: 700 });
        text(rest.length ? `  ${rest.join('  ')}` : '', edge + first + second, y - bar * 0.33, 17, '#d3dbe0');
      }
      let x = edge;
      const open = t > T.orbit[0] || t < T.sheet[0] ? 'Model' : t < T.elevation[0] - 0.2 ? SHEETS[0].code : t < T.sheets[0] ? SHEETS[VIEWS.find((v) => v.first)?.sheet ?? 0].code : 'Model';
      for (const name of ['Model', ...(tall ? [] : SHEETS.map((s) => s.code))]) { const wide = text(name, x, y + tabs * 0.68, 13.5, name === open ? '#ffffff' : dim, { weight: name === open ? 700 : 400 }); x += wide + 26 * u; }
      text('mm   RattleEchoes', w - edge, y + tabs * 0.68, 13.5, dim, { align: 'right' });
    }
  };
}
