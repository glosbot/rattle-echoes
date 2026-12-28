// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The design as the page has it: all its parts, in metres, in one mesh. page.py has packed them.

/** Read the packed file: a line of JSON, then the arrays. */
async function unpack(text) {
  const raw = Uint8Array.from(atob(text.trim()), (c) => c.charCodeAt(0));
  const whole = await new Response(new Blob([raw]).stream().pipeThrough(new DecompressionStream('gzip'))).arrayBuffer();
  const bytes = new Uint8Array(whole);
  const line = bytes.indexOf(10);
  const head = JSON.parse(new TextDecoder().decode(bytes.subarray(0, line)));
  let at = line + 1;
  const sum = (n) => head.shapes.reduce((all, shape) => all + shape[n], 0);
  const take = (Kind, count) => {
    const array = new Kind(whole, at, count);
    at += Math.ceil(array.byteLength / 4) * 4;
    return array;
  };
  head.points = take(Int16Array, sum(0) * 3);
  head.normals = take(Int8Array, sum(0) * 2);
  head.indices = take(Uint16Array, sum(1));
  head.edges = take(Int16Array, sum(2) * 3);
  return head;
}

/** What a part is, where it rests, and the arrays that draw all parts at once. */
function assemble(data) {
  const first = { point: [], index: [], edge: [] };
  let point = 0, index = 0, edge = 0;
  for (const [points, indices, edges] of data.shapes) {
    first.point.push(point); first.index.push(index); first.edge.push(edge);
    point += points; index += indices; edge += edges;
  }
  const parts = data.parts.map(([shape, look, stage, group, name, x, y, z, turned], number) => {
    const s = data.shapes[shape], turn = data.turns?.[turned];
    let low = [s[4] + x, s[5] + y, s[6] + z].map((v) => v / 1000), high = [s[7] + x, s[8] + y, s[9] + z].map((v) => v / 1000);
    let size = high.map((v, i) => v - low[i]), grain = size.indexOf(Math.max(...size));
    const at = [x / 1000, y / 1000, z / 1000], part = { number, shape, look, stage, group, name: data.names[name], at };
    if (turn) {
      // The grain of a slanted part goes along its own longest side, not along an axis of the design
      const axis = (a) => turn.slice(a % 3 * 3, a % 3 * 3 + 3), middle = [0, 1, 2].map((a) => (s[4 + a] + s[7 + a]) / 2000);
      const reach = [0, 1, 2].map((a) => size.reduce((sum, wide, k) => sum + Math.abs(turn[k * 3 + a]) * wide / 2, 0));
      const heart = [0, 1, 2].map((a) => at[a] + middle.reduce((sum, v, k) => sum + turn[k * 3 + a] * v, 0));
      Object.assign(part, { turn, along: axis(grain), wide: axis(grain + 1) });
      low = heart.map((v, a) => v - reach[a]); high = heart.map((v, a) => v + reach[a]); size = reach.map((v) => v * 2); grain = 3;
    }
    Object.assign(part, { low, high, size, center: low.map((v, i) => (v + high[i]) / 2), grain });
    if (typeof stageOf === 'function') part.stage = stageOf(part);
    return part;
  });
  const clear = (part) => data.looks[part.look][4] < 1;
  const solid = mesh(parts.filter((part) => !clear(part))), glass = mesh(parts.filter(clear));
  return { parts, solid, glass, edges: lines(parts), first };

  /** Turn numbers of three into the directions of a slanted part. */
  function lean(numbers, from, turn) {
    const [x, y, z] = [numbers[from], numbers[from + 1], numbers[from + 2]];
    for (let a = 0; a < 3; a++) numbers[from + a] = turn[a] * x + turn[3 + a] * y + turn[6 + a] * z;
  }

  function mesh(list) {
    const corners = list.reduce((all, part) => all + data.shapes[part.shape][0], 0);
    const count = list.reduce((all, part) => all + data.shapes[part.shape][1], 0);
    const position = new Float32Array(corners * 3), normal = new Int8Array(corners * 4), kind = new Uint16Array(corners * 2), order = new Uint32Array(count);
    const grain = data.turns ? new Int16Array(corners * 8) : null, own = [0, 0, 0];
    let v = 0, n = 0;
    for (const part of list) {
      const [points, indices, , half] = data.shapes[part.shape];
      const from = first.point[part.shape], start = first.index[part.shape];
      for (let i = 0; i < indices; i++) order[n++] = data.indices[start + i] + v;
      for (let i = 0; i < points; i++, v++) {
        for (let a = 0; a < 3; a++) position[v * 3 + a] = data.points[(from + i) * 3 + a] / 32767 * half / 1000 + (part.turn ? 0 : part.at[a]);
        if (part.turn) { lean(position, v * 3, part.turn); for (let a = 0; a < 3; a++) position[v * 3 + a] += part.at[a]; }
        let x = data.normals[(from + i) * 2] / 127, y = data.normals[(from + i) * 2 + 1] / 127;
        const z = 1 - Math.abs(x) - Math.abs(y);
        if (z < 0) [x, y] = [(1 - Math.abs(y)) * (x >= 0 ? 1 : -1), (1 - Math.abs(x)) * (y >= 0 ? 1 : -1)];
        const length = Math.hypot(x, y, z);
        own[0] = x / length * 127; own[1] = y / length * 127; own[2] = z / length * 127;
        if (part.turn) { lean(own, 0, part.turn); for (let a = 0; a < 3; a++) { grain[v * 8 + a] = part.along[a] * 32767; grain[v * 8 + 4 + a] = part.wide[a] * 32767; } }
        normal[v * 4] = own[0]; normal[v * 4 + 1] = own[1]; normal[v * 4 + 2] = own[2];
        kind[v * 2] = part.number; kind[v * 2 + 1] = part.look * 4 + part.grain;
      }
    }
    return { position, normal, kind, order, grain };
  }

  function lines(list) {
    const count = list.reduce((all, part) => all + data.shapes[part.shape][2], 0);
    const position = new Float32Array(count * 3), kind = new Uint16Array(count * 2);
    let v = 0;
    for (const part of list) {
      const [, , edges, half] = data.shapes[part.shape];
      const from = first.edge[part.shape];
      for (let i = 0; i < edges; i++, v++) {
        for (let a = 0; a < 3; a++) position[v * 3 + a] = data.edges[(from + i) * 3 + a] / 32767 * half / 1000 + (part.turn ? 0 : part.at[a]);
        if (part.turn) { lean(position, v * 3, part.turn); for (let a = 0; a < 3; a++) position[v * 3 + a] += part.at[a]; }
        kind[v * 2] = part.number; kind[v * 2 + 1] = part.look * 4 + part.grain;
      }
    }
    return { position, kind };
  }
}

const clamp = (x, low = 0, high = 1) => Math.min(high, Math.max(low, x));
const span = (t, from, to) => clamp((t - from) / (to - from));
const soft = (k) => k * k * (3 - 2 * k);
const out = (k) => 1 - (1 - k) ** 3;
const mix = (a, b, k) => a + (b - a) * k;
/** A number between 0 and 1 that always is the same for the same n. */
const chance = (n) => { const x = Math.sin(n * 127.1 + 11.7) * 43758.5453; return x - Math.floor(x); };
