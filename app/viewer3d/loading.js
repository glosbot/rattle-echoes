// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Files read into a viewer: an STL as one part, or the parts of a scene, in the place of those that were there.
import { STLLoader } from '../vendor/three/examples/jsm/loaders/STLLoader.js';

import { readScene } from './scene.js';

/** How the ids of the parts of the other build start. */
export const OTHER = 'other:';

/** As `Viewer3D.loadSTL`. */
export async function loadSTL(viewer, url, { id, name = id, material = null, matrix, meta = {} } = {}) {
  const t = performance.now();
  const geometry = await read(viewer, url, 'main', viewer.loads.main, (data) => new STLLoader().parse(data));
  if (!geometry) return false;
  id ??= new URL(url, document.baseURI).pathname.split('/').pop().replace(/\.stl$/i, '');
  const first = !viewer.objects.size;
  viewer.addObject({ id, name: name ?? id, positions: geometry.getAttribute('position').array, matrix, material, meta });
  loaded(viewer, url, [id], t, first);
  return true;
}

/** As `Viewer3D.loadGLB`. `url` may be the file itself, an ArrayBuffer, for a page that shows it in several ways. */
export async function loadGLB(viewer, url, { replace = true, layer = 'main', joined = false, only = null } = {}) {
  if (!viewer.layers[layer]) throw new Error(`Unknown layer: ${layer}`);
  const t = performance.now(), load = replace ? ++viewer.loads[layer] : viewer.loads[layer];
  const found = await read(viewer, url, layer, load, (data) => readScene(data, url instanceof ArrayBuffer ? 'The file' : url, { joined, only }));
  if (!found) return false;
  const { about, parts } = found, first = !viewer.objects.size, { selection, isolated } = viewer, selected = selection.parts, states = new Map();
  if (replace) {
    const gone = [...viewer.objects.values()].filter((o) => o.layer === layer);
    // A part that nobody has hidden or shown takes what the new scene says.
    for (const { id, visible, opacity, color, stated } of gone) states.set(id, { ...(visible !== stated && { visible }), opacity, color });
    selection.parts = new Set(selected);
    for (const { id } of gone) viewer._remove(id);
    viewer.about[layer] = about;
    if (layer === 'main') viewer.pose = null;
  }
  const ids = parts.map((p) => (layer === 'other' ? OTHER : '') + p.id);
  parts.forEach(({ visible, ...part }, i) => viewer._add({ ...part, id: ids[i], layer, state: { visible, stated: visible, ...states.get(ids[i]) } }));
  if (replace) {
    selection.parts = new Set([...selected].filter((id) => viewer.objects.has(id)));
    if (isolated) {
      const left = [...isolated].filter((id) => viewer.objects.has(id));
      viewer.isolate(left.length ? left : null);
    }
    viewer.focus.keep();
    viewer._dressAll();
  }
  viewer._takePose();
  loaded(viewer, url, ids, t, first, layer);
  return about;
}

/** What `parse` makes of a file, or null when the load was dropped: then it does not matter that the file is bad. */
async function read(viewer, url, layer, load, parse) {
  let made;
  try { made = await parse(url instanceof ArrayBuffer ? url : await fileOf(url)); } catch (e) { if (load === viewer.loads[layer]) throw e; }
  return load === viewer.loads[layer] ? made : null;
}

/** The bytes of a file, unpacked. */
export async function fileOf(url) {
  const answer = await fetch(url);
  if (!answer.ok) throw new Error(`${url}: HTTP ${answer.status}`);
  return bytesOf(answer);
}

/** A file can come packed. */
async function bytesOf(answer) {
  if (answer.headers.get('content-type') !== 'application/gzip') return answer.arrayBuffer();
  try { return await new Response(answer.body.pipeThrough(new DecompressionStream('gzip'))).arrayBuffer(); } catch { throw new Error('The scene did not arrive whole.'); }
}

/** Only the first parts in an empty viewer move the view. */
function loaded(viewer, url, ids, start, first, layer = 'main') {
  if (first) viewer.fit(null, { animate: false });
  viewer.toolbar?.sync();
  viewer._emit('load', { url: url instanceof ArrayBuffer ? null : String(url), layer, ids, triangles: ids.reduce((n, id) => n + viewer.objects.get(id).part.triangles, 0), ms: Math.round(performance.now() - start) });
}
