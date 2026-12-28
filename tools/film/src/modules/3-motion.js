// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// A film of modules: big parts that travel, stand and come apart again as one stiff piece. The story says where each of them is and when.

/** What the story works with: all modules, their parts, and the places that the design gives them. Lengths in metres. */
function stock(data, design) {
  const { Matrix4: M, Vector3: V } = THREE, { kit, of } = data;
  const metres = (columns) => { const m = new M().fromArray(columns); for (const i of [12, 13, 14]) m.elements[i] /= 1000; return m; };
  const modules = kit.modules.map((module, number) => ({ ...module, number, parts: [], place: metres(module.place), low: new V(9e9, 9e9, 9e9), high: new V(-9e9, -9e9, -9e9), flat: [new V(9e9, 9e9, 9e9), new V(-9e9, -9e9, -9e9)] }));
  design.parts.forEach((part, i) => { part.module = modules[of[i]]; part.module.parts.push(part); });
  const p = new V();
  for (const { position, kind } of [design.solid, design.glass]) for (let v = 0; v < kind.length / 2; v++) {
    const module = modules[of[kind[v * 2]]];
    p.fromArray(position, v * 3); module.low.min(p); module.high.max(p);
    p.applyMatrix4(module.place); module.flat[0].min(p); module.flat[1].max(p);
  }
  for (const module of modules) module.center = module.low.clone().add(module.high).multiplyScalar(0.5);
  const trailers = kit.trailers.map((trailer) => ({ ...trailer, body: modules[trailer.module] })), at = { on: null, m: new M() };
  const own = modules.filter((module) => module.order !== null).sort((a, b) => a.order - b.order);
  return {
    kit, modules, own, trailers, parts: design.parts,
    /** Its place in the finished design. */
    home: () => at,
    /** Its place on its trailer, wherever that is. */
    loaded: (module) => ({ on: trailers[module.trailer].body, m: module.place }),
    /** Its place in its crate. */
    crated: (module) => ({ on: modules[module.crate], m: module.place }),
    /** On the ground as it lies on the trailer, its length along y, with its middle here. */
    lying(module, x, y, z = 0) {
      const [low, high] = module.flat, across = high.x - low.x > high.y - low.y + 0.01;
      const m = new M().makeTranslation(-(low.x + high.x) / 2, -(low.y + high.y) / 2, -low.z).multiply(module.place);
      if (across) m.premultiply(new M().makeRotationZ(Math.PI / 2));
      return { on: null, m: m.premultiply(new M().makeTranslation(x, y, z)) };
    },
    /** How much ground it needs there: across and along. */
    room: ({ flat: [low, high] }) => [high.x - low.x, high.y - low.y].sort((a, b) => a - b),
    /** On the ground, turned by an angle in degrees: for what drives. */
    spot: (x, y, angle) => ({ on: null, m: new M().makeRotationZ(angle * Math.PI / 180).setPosition(x, y, 0) }),
    /** On another module, as both lie in the design file. */
    with: (carrier) => ({ on: carrier, m: at.m }),
  };
}

/** Its tracks: for each module { start: a place or null, legs: [{ from, to, place, arc, lift, drive }], build: { from, to, each }, shows: [[from, to], ...] }. */
function motion(world, tracks) {
  const { Matrix4: M, Quaternion: Q, Vector3: V } = THREE, one = new V(1, 1, 1);
  const { modules, parts } = world, frames = modules.map(() => new M()), stamp = new Float64Array(modules.length).fill(NaN), size = new Float32Array(modules.length);
  const qa = new Q(), qb = new Q(), pa = new V(), pb = new V(), before = new V(), a = new M(), b = new M(), up = new V();
  const absolute = (place, t, out) => (place.on ? out.multiplyMatrices(frame(place.on.number, t), place.m) : out.copy(place.m));
  /** Where the parts of a module are now. */
  function frame(i, t) {
    if (stamp[i] === t) return frames[i];
    stamp[i] = t;
    const track = tracks.get(modules[i]), out = frames[i];
    size[i] = 0;
    if (!track) return out;
    let n = -1;
    while (n + 1 < track.legs.length && t >= track.legs[n + 1].from) n++;
    const leg = track.legs[n], last = n > 0 ? track.legs[n - 1].place : track.start;
    size[i] = track.shows ? Math.max(0, ...track.shows.map(([from, to]) => Math.min(span(t, from, from + 0.3), 1 - span(t, to - 0.3, to)))) : 1;
    if (!leg || t >= leg.to) { absolute(leg ? leg.place : track.start, t, out); return out; }
    const k = (t - leg.from) / (leg.to - leg.from);
    // The matrices of both ends first: they may lie on something that moves
    const first = new M(), second = new M();
    absolute(last, t, first); absolute(leg.place, t, second);
    const { center } = modules[i];
    if (leg.drive) {
      // Along a straight way, slow at one end
      const s = leg.drive === 'in' ? 1 - (1 - k) ** 2.2 : k ** 2.2;
      pa.setFromMatrixPosition(first).lerp(pb.setFromMatrixPosition(second), s);
      return out.copy(second).setPosition(pa);
    }
    const back = Boolean(leg.back), way = leg.lift ? 0.78 : 1, s = back ? 1 - k : k, turn = soft(clamp(s / way)), rest = leg.lift ? out3(clamp((s - way * 0.94) / (1 - way * 0.94))) : 1;
    const from = back ? second : first, to = back ? first : second;
    qa.setFromRotationMatrix(from); qb.setFromRotationMatrix(to);
    pa.copy(center).applyMatrix4(from); pb.copy(center).applyMatrix4(to);
    if (leg.lift) { before.fromArray(leg.lift).multiplyScalar(leg.far ?? 1); pb.addScaledVector(before, 1 - rest); }
    pa.lerp(pb, turn); pa.z += (leg.arc ?? 0) * 4 * turn * (1 - turn);
    qa.slerp(qb, clamp(turn * 1.15));
    out.compose(pa, qa, one);
    return out.multiply(a.makeTranslation(-center.x, -center.y, -center.z));
  }
  const out3 = (k) => k * k * (3 - 2 * k);

  // In which order the parts of a module come: the lower ones first, as it lies there
  for (const [module, { start, build }] of tracks) {
    if (!build) continue;
    const lies = start.m, key = new Map();
    for (const part of module.parts) { pa.fromArray(part.center).applyMatrix4(lies); key.set(part, Math.round(pa.z / 0.03) * 1000 + pa.y * 10 + pa.x * 2 + (/bolt|plate/.test(part.name) ? 1e6 : 0)); }
    const sorted = [...module.parts].sort((p, q) => key.get(p) - key.get(q)), each = Math.min(build.each ?? 0.7, build.to - build.from);
    sorted.forEach((part, i) => { part.comes = build.from + (build.to - build.from - each) * (sorted.length > 1 ? i / (sorted.length - 1) : 0); part.there = part.comes + each; });
  }
  const seeds = parts.map((_, i) => chance(i));
  /** Fill `state` for a time. */
  function pose(state, t) {
    for (const module of modules) {
      const m = frame(module.number, t).elements, s = size[module.number], c = module.center, track = tracks.get(module);
      for (const part of module.parts) {
        const i = part.number, o = i * 16;
        let k = s, rise = 0, aside = 0;
        if (track?.build) { const age = clamp((t - part.comes) / (part.there - part.comes)); if (age <= 0) k = 0; else { const left = (1 - age) ** 3; rise = left * 1.7; aside = left * (seeds[i] - 0.5) * 2.4; k *= Math.min(1, 0.4 + age * 2.4); } }
        if (k <= 0) { state.fill(0, o, o + 16); continue; }
        // Something that grows or goes does so around the middle: of the part while a module is made, else of the module
        const [cx, cy, cz] = track?.build ? part.center : [c.x, c.y, c.z];
        for (let r = 0; r < 3; r++) {
          const x = m[r], y = m[4 + r], z = m[8 + r];
          state[o + r * 4] = x * k; state[o + r * 4 + 1] = y * k; state[o + r * 4 + 2] = z * k;
          state[o + r * 4 + 3] = m[12 + r] + (x * cx + y * cy + z * cz) * (1 - k) + (r === 2 ? rise : r === 0 ? aside : 0);
        }
        state[o + 12] = 1; state[o + 13] = 0; state[o + 14] = 0; state[o + 15] = seeds[i];
      }
    }
  }
  return { pose, middle: (module, t) => { const { x, y, z } = up.copy(module.center).applyMatrix4(frame(module.number, t)); return [x, y, z]; } };
}
