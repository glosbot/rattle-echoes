// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Where every part is at a time: three rows of a matrix, and what the picture needs to know about it.

function motion(data, parts) {
  const outline = data.plan.outline.map(([x, y]) => [x / 1000, y / 1000]);
  const sides = outline.map(([x0, y0], i) => {
    const [x1, y1] = outline[(i + 1) % outline.length], length = Math.hypot(x1 - x0, y1 - y0);
    return { x0, y0, dx: (x1 - x0) / length, dy: (y1 - y0) / length, length };
  });
  /** The side of the outline that is nearest to a place: which way is out, and how far along the outline it is. */
  const beside = ([x, y]) => {
    let best = null, before = 0;
    for (const side of sides) {
      const u = (x - side.x0) * side.dx + (y - side.y0) * side.dy, v = (x - side.x0) * side.dy - (y - side.y0) * side.dx;
      const far = Math.hypot(v, Math.max(0, -u, u - side.length));
      if (!best || far < best.far - 1e-6) best = { far, out: [side.dy, -side.dx], along: before + clamp(u, 0, side.length) };
      before += side.length;
    }
    return { ...best, along: best.along / before };
  };
  const deepest = Math.max(...data.plan.walls.map((wall) => wall.depth));
  const walls = data.plan.walls.map((wall) => {
    const length = Math.hypot(wall.end[0] - wall.start[0], wall.end[1] - wall.start[1]);
    return { length: length / 1000, x: wall.start[0] / 1000, y: wall.start[1] / 1000, dx: (wall.end[0] - wall.start[0]) / length, dy: (wall.end[1] - wall.start[1]) / length, depth: wall.depth / 1000, outer: wall.depth === deepest };
  });
  const groups = (stage) => {
    const all = new Map();
    for (const part of parts) if (part.stage === stage) all.set(part.group, [...(all.get(part.group) ?? []), part]);
    return [...all.values()].map((list) => ({ list, group: list[0].group, x: list.reduce((a, p) => a + p.center[0], 0) / list.length, y: list.reduce((a, p) => a + p.center[1], 0) / list.length, low: Math.min(...list.map((p) => p.low[2])) }));
  };
  const rank = (list, key) => [...list].sort((a, b) => key(a) - key(b)).forEach((item, i, all) => { item.rank = all.length > 1 ? i / (all.length - 1) : 0; });

  // The order inside each stage: a number from 0 to 1
  const turn = new Float32Array(parts.length), whole = new Map();
  for (const p of parts) p.side = beside(p.center);
  /** How a part comes, and to which wall it belongs. */
  const ways = parts.map((p) => { const { way } = STAGES[p.stage]; return typeof way === 'function' ? way(p) : way; }), wallOf = (p) => Math.min(STAGES[p.stage].wall?.(p) ?? p.group, walls.length) - 1;
  STAGES.forEach(({ group, way }, stage) => {
    if (!group) return;
    const all = groups(stage);
    rank(all, group);
    for (const g of all) for (const p of g.list) { turn[p.number] = way === 'crane' ? g.rank : g.rank * 0.8 + clamp((p.low[2] - g.low) / 2.4) * 0.2; whole.set(p.number, g); }
  });
  for (const p of parts) if (STAGES[p.stage].order) turn[p.number] = clamp(STAGES[p.stage].order(p));

  const start = new Float32Array(parts.length), end = new Float32Array(parts.length), up = new Float32Array(parts.length);
  const count = walls.length, longest = Math.max(...walls.map((wall) => wall.length));
  for (const p of parts) {
    const { from, to, each } = STAGES[p.stage], i = p.number, way = ways[i];
    start[i] = from + (to - from - each) * turn[i];
    end[i] = start[i] + each;
    if (way === 'wall') {
      // Its parts come to the wall, those with `late` after the others, then the whole wall goes up
      const n = wallOf(p), wall = walls[n], slot = (to - from - 1.5) / (count - 1), at = from + (STAGES[p.stage].turn?.(n) ?? n) * slot;
      const along = (p.center[0] - wall.x) * wall.dx + (p.center[1] - wall.y) * wall.dy;
      start[i] = at + clamp(along / longest) * 0.4 + (STAGES[p.stage].late?.(p) ?? 0) + chance(i) * 0.05;
      up[i] = at + 0.8;
      end[i] = up[i] + 0.7;
    }
  }
  /** From where a part comes, and how far it goes when all is taken apart. */
  const none = [0, 0, 0], by = parts.map((p) => STAGES[p.stage].by?.(p) ?? none), away = parts.map((p) => STAGES[p.stage].apart?.(p) ?? none);

  const finish = [...parts].sort((a, b) => end[a.number] - end[b.number]);
  const m = new Float64Array(9);
  const one = () => { m.fill(0); m[0] = m[4] = m[8] = 1; };

  /** Fill `state` (16 numbers for every part) for a time; `only` leaves out the parts it says no to. */
  function pose(state, t, only) {
    const apart = soft(span(t, ...T.burst)) * (1 - soft(span(t, ...T.close)));
    for (const p of parts) {
      const i = p.number, o = i * 16, age = t - start[i];
      if (only ? !only(p) : age <= 0) { state.fill(0, o, o + 16); continue; }
      let ox = 0, oy = 0, oz = 0, [cx, cy, cz] = p.center;
      const flying = !only && t < end[i], k = flying ? age / (end[i] - start[i]) : 1, left = 1 - out(k);
      one();
      if (flying) switch (ways[i]) {
        case 'rise': cz = p.low[2]; m[8] = Math.max(out(k), 0.001); break;
        case 'grow': oz = -1.2 * left; m[0] = m[4] = m[8] = Math.max(1 - left, 0.001); break;
        case 'wall': {
          const wall = walls[wallOf(p)], come = 1 - out(clamp(age / 0.4)), tilt = soft(span(t, up[i], end[i]));
          if (wall.outer) {
            const a = (1 - tilt) * Math.PI / 2, c = Math.cos(a), s = Math.sin(a), nx = -wall.dy, ny = wall.dx;
            // Turned about the lower edge of the wall, so that it lies on the slab with its outer face down
            m[0] = wall.dx * wall.dx + c * nx * nx; m[1] = wall.dx * wall.dy + c * nx * ny; m[2] = s * nx;
            m[3] = m[1]; m[4] = wall.dy * wall.dy + c * ny * ny; m[5] = s * ny;
            m[6] = -s * nx; m[7] = -s * ny; m[8] = c;
            cx = wall.x; cy = wall.y; cz = 0; oz = s * wall.depth + come * 1.6; ox = come * nx * 0.8; oy = come * ny * 0.8;
          } else oz = come * 1.4 + (1 - tilt) * 1.5;
          break;
        }
        case 'crane': {
          const g = whole.get(i), a = 0.55 * left;
          m[0] = m[4] = Math.cos(a); m[1] = -Math.sin(a); m[3] = Math.sin(a);
          cx = g.x; cy = g.y; ox = by[i][0] * left; oy = by[i][1] * left; oz = by[i][2] * left;
          break;
        }
        case 'sprout': {
          const s = Math.max(1 - (1 - k) ** 3 * (1 + 1.2 * k), 0.001), g = plants.get(p.group);
          m[0] = m[4] = m[8] = s; cx = g.x; cy = g.y; cz = g.z;
          break;
        }
        default: ox = by[i][0] * left; oy = by[i][1] * left; oz = by[i][2] * left; m[0] = m[4] = m[8] = 1 - (STAGES[p.stage].small ?? 0) * left;
      }
      if (apart > 0 && !only) { const a = away[i]; ox += a[0] * apart; oy += a[1] * apart; oz += a[2] * apart; }
      state[o] = m[0]; state[o + 1] = m[1]; state[o + 2] = m[2]; state[o + 3] = cx + ox - m[0] * cx - m[1] * cy - m[2] * cz;
      state[o + 4] = m[3]; state[o + 5] = m[4]; state[o + 6] = m[5]; state[o + 7] = cy + oy - m[3] * cx - m[4] * cy - m[5] * cz;
      state[o + 8] = m[6]; state[o + 9] = m[7]; state[o + 10] = m[8]; state[o + 11] = cz + oz - m[6] * cx - m[7] * cy - m[8] * cz;
      state[o + 12] = 1; state[o + 13] = flying ? 1 - k : 0; state[o + 14] = p.stage >= WHITE ? 1 : 0; state[o + 15] = chance(i);
    }
    return apart;
  }
  const plants = new Map();
  for (const p of parts) if (STAGES[p.stage].way === 'sprout') { const g = plants.get(p.group); if (!g || p.low[2] < g.z) plants.set(p.group, { x: p.center[0], y: p.center[1], z: p.low[2] }); }

  const ends = finish.map((p) => end[p.number]);
  /** How many of a sorted list of times have passed. */
  const passed = (times, t) => { let low = 0, high = times.length; while (low < high) { const middle = (low + high) >> 1; if (times[middle] <= t) low = middle + 1; else high = middle; } return low; };
  /** For the list beside the picture: the materials of each stage with the times at which their parts are in place. */
  const bills = STAGES.map((_, stage) => {
    const looks = new Map();
    for (const p of finish) if (p.stage === stage) looks.set(p.look, [...(looks.get(p.look) ?? []), end[p.number]]);
    return [...looks].map(([look, times]) => ({ look, times })).sort((a, b) => b.times.length - a.times.length);
  });
  return { pose, placed: (t) => passed(ends, t), passed, bills };
}
