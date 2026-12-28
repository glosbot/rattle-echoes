// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The words over a film of modules: what is done now, how far it is, and names at single modules.

function words(world, moves, script, canvas) {
  const pen = canvas.getContext('2d'), sans = '"Segoe UI", system-ui, -apple-system, "Helvetica Neue", sans-serif';
  const told = (text, t) => (typeof text === 'function' ? text(t) : text ?? '');
  return function draw(t, { camera, night, plain }) {
    const w = canvas.width, h = canvas.height, tall = h > w, u = tall ? w / 1080 * 1.35 : Math.max(Math.min(w / 1920, h / 1080), 0.5);
    const ink = night > 0.5 ? { name: '#f6f3ee', more: '#d8cdbd', halo: 'rgb(12 10 14 / .9)', line: 'rgb(255 255 255 / .75)' } : { name: '#21160c', more: '#4c3b2b', halo: 'rgb(255 247 234 / .95)', line: 'rgb(40 28 18 / .8)' };
    const text = (words, x, y, size, color, { align = 'left', weight = 400, halo = 10 } = {}) => {
      pen.font = `${weight} ${size * u}px ${sans}`; pen.textAlign = align; pen.textBaseline = 'alphabetic'; pen.fillStyle = color; pen.shadowColor = ink.halo; pen.shadowBlur = halo * u;
      pen.fillText(words, x, y); pen.fillText(words, x, y); pen.shadowBlur = 0;
      return pen.measureText(words).width;
    };
    pen.clearRect(0, 0, w, h);
    if (plain) return;
    const edge = (tall ? 40 : 60) * u, shown = ({ from, to }) => Math.min(span(t, from, from + 0.35), 1 - span(t, to - 0.35, to));
    for (const { from, to, module, name, more, side = 1, lift = -90 } of script.names ?? []) {
      const alpha = shown({ from, to });
      if (alpha <= 0) continue;
      const v = new THREE.Vector3(...moves.middle(module, t)).project(camera), x = (v.x + 1) / 2 * w, y = (1 - v.y) / 2 * h;
      const end = [clamp(x + side * 90 * u, edge, w - edge), y + lift * u];
      pen.globalAlpha = alpha; pen.strokeStyle = ink.line; pen.fillStyle = ink.name; pen.lineWidth = Math.max(1, 1.4 * u);
      pen.beginPath(); pen.moveTo(x, y); pen.lineTo(...end); pen.stroke(); pen.beginPath(); pen.arc(x, y, 4 * u, 0, 7); pen.fill();
      const align = side > 0 ? 'left' : 'right', gap = 10 * u * side;
      text(told(name, t), end[0] + gap, end[1] + 6 * u, 24, ink.name, { align, weight: 650 });
      if (more) text(told(more, t), end[0] + gap, end[1] + 34 * u, 19, ink.more, { align });
      pen.globalAlpha = 1;
    }
    // On a phone the controls of its player cover the lowest part of the picture
    const base = h - (tall ? 210 : 84) * u;
    for (const line of script.lines) {
      const alpha = shown(line);
      if (alpha <= 0) continue;
      pen.globalAlpha = alpha;
      const small = told(line.small, t), x = edge;
      // A soft patch behind them, so that they can be read over dark timber as well
      pen.save(); pen.translate(edge + 190 * u, base - 14 * u); pen.scale(1, 0.27);
      const patch = pen.createRadialGradient(0, 0, 0, 0, 0, 470 * u), shade = night > 0.5 ? '12 10 14' : '255 247 234';
      for (const [at, much] of [[0, 0.62], [0.45, 0.5], [0.75, 0.2], [1, 0]]) patch.addColorStop(at, `rgb(${shade} / ${much})`);
      pen.fillStyle = patch; pen.fillRect(-470 * u, -470 * u, 940 * u, 940 * u); pen.restore();
      text(told(line.big, t), x, base - (small ? 38 * u : 0), line.size ?? 50, ink.name, { weight: 700, halo: 16 });
      if (small) text(small, x, base, 26, ink.more, { halo: 12 });
      pen.globalAlpha = 1;
    }
    if (script.note) { const alpha = shown(script.note); if (alpha > 0) { pen.globalAlpha = alpha; text(script.note.text, edge, base + 38 * u, 17, ink.more); pen.globalAlpha = 1; } }
  };
}
