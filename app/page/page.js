// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The page: the settings of a design, its last build in the 3D view, and its files. The program behind it does the work.
import { Viewer3D } from './viewer3d/viewer3d.js';

const at = (id) => document.getElementById(id);
const FOR = { step: 'for CAD programs', '3mf': 'for a slicer', stl: 'a mesh, for nearly everything', glb: 'a scene, for Blender and web pages' };
const CLEAR = 0.35;     // how much is left of a part that one looks through
const PAUSE = 400;      // ms between two questions whether a build is ready

const dark = matchMedia('(prefers-color-scheme: dark)');
const viewer = new Viewer3D(at('view'), { still: matchMedia('(prefers-reduced-motion: reduce)').matches });
const theme = () => viewer.setDisplay({ theme: dark.matches ? 'dark' : 'light' });
dark.addEventListener('change', theme);
theme();
viewer.on('ask', () => {        // its button for looking through the chosen parts, or through all
  const ids = viewer.selected.size ? [...viewer.selected] : [...viewer.objects.keys()];
  viewer.setOpacity(ids, ids.every((id) => viewer.objects.get(id).opacity < 1) ? 1 : CLEAR);
});

let designs = [], design = null, state = { running: null, built: [] }, shown = 0, waiting = false;
const chosen = new Map();       // the name of a design -> its settings that are not the usual ones

/** Asks the program. What it refuses is an Error with its words. */
async function ask(path, body) {
  let answer;
  try {
    answer = await fetch(path, body && { method: 'POST', headers: { 'X-Page': 'yes' }, body: JSON.stringify(body) });
  } catch {
    throw new Error('The program does not answer. Start it again, then reload this page.');
  }
  if (!answer.ok) throw new Error(await answer.text());
  return answer.json();
}

function say(text, bad = false) {
  at('status').textContent = text;
  at('status').classList.toggle('bad', bad);
}

function el(name, props = {}, ...inside) {
  const made = Object.assign(document.createElement(name), props);
  made.append(...inside);
  return made;
}

// ---------- settings ----------

const values = () => chosen.get(design.id);

/** The settings of the design, one group for each of its parts. Those that only tell a result are left out. */
function fill() {
  at('picture').src = design.picture ?? 'data:,';
  at('picture').alt = design.about ? `${design.title}, finished` : '';
  if (design.about) {       // an example: there is nothing to choose
    at('settings').replaceChildren(el('p', { className: 'about', textContent: design.about }));
    at('reset').hidden = true;
    return;
  }
  const groups = (design.schema?.components ?? []).map((part, i) => {
    const rows = part.params.filter((it) => !it.readonly).map((it) => (it.type === 'header' ? el('p', { className: 'title', textContent: it.label }) : row(it)));
    const own = part.param_key_enable && !part.params.some((it) => it.key === part.param_key_enable);
    if (own) rows.unshift(row({ type: 'bool', key: part.param_key_enable, label: 'Build this part', default: part.enabled_by_default }));
    return rows.length ? el('details', { open: i === 0 }, el('summary', { textContent: part.name }), ...rows) : '';
  });
  at('settings').replaceChildren(...groups);
  at('reset').hidden = !values().size;
}

function row(it) {
  const [name, ...more] = (it.label ?? it.name ?? it.key).split(' — ');
  const now = values().has(it.key) ? values().get(it.key) : it.default, id = `set-${it.key}`;
  const yes = it.type === 'bool' || it.type === 'layer_enable', number = it.type === 'float' || it.type === 'int';
  let field;
  if (yes) field = el('input', { id, type: 'checkbox', checked: now });
  else if (it.options?.length) field = el('select', { id }, ...it.options.map((one) => new Option(one, one, false, one === now)));
  else if (number) field = el('input', { id, type: 'number', required: true, step: it.step ?? 'any', min: it.min ?? '', max: it.max ?? '', value: now });
  else field = el('input', { id, type: 'text', value: now });
  const range = it.min !== undefined && it.max !== undefined ? `${it.min} to ${it.max}${it.unit ? ` ${it.unit}` : ''}` : '';
  const made = el('div', { className: 'row' }, el('label', { htmlFor: id, textContent: name, title: it.tip ?? '' }), field);
  const note = [range, ...more].filter(Boolean).join('. ');
  if (note) made.append(el('small', { id: `${id}-note`, textContent: note })), field.setAttribute('aria-describedby', `${id}-note`);
  const mark = () => {
    const { badInput, valueMissing, rangeUnderflow, rangeOverflow } = field.validity;      // any step between is welcome
    field.setAttribute('aria-invalid', badInput || valueMissing || rangeUnderflow || rangeOverflow || (it.type === 'int' && !Number.isInteger(+field.value)));
    made.classList.toggle('changed', values().has(it.key));
    at('reset').hidden = !values().size;
  };
  field.addEventListener('input', () => {
    const value = yes ? field.checked : number ? field.valueAsNumber : field.value;
    if (value === it.default) values().delete(it.key); else values().set(it.key, value);
    mark();
  });
  mark();
  return made;
}

at('reset').addEventListener('click', () => { values().clear(); fill(); at('build').focus(); });

// ---------- building ----------

at('form').addEventListener('submit', (event) => {
  event.preventDefault();
  const wrong = at('settings').querySelector('[aria-invalid="true"]');
  if (wrong) {
    wrong.closest('details').open = true;
    wrong.focus();
    say('This value is not possible.', true);
  } else build();
});

async function build() {
  if (state.running) return;
  at('build').disabled = true;
  try {
    state = await ask('build', { design: design.id, values: Object.fromEntries(values()) });
    await follow();
  } catch (error) { say(error.message, true); }
  at('build').disabled = false;
}

/** Waits until nothing is being built, then shows what came out. */
async function follow() {
  if (waiting) return;
  waiting = true;
  at('build').disabled = true;
  try {
    while (state.running) {
      const { design: name, seconds, now } = state.running;
      say(`Building ${name}, ${Math.floor(seconds)} s${now ? `. ${now}` : ''}`);
      await new Promise((done) => { setTimeout(done, PAUSE); });
      state = await ask('state');
    }
  } finally {
    waiting = false;
    at('build').disabled = false;
  }
  await show();
}

/** The last build of the design: its scene, its files, its parts and its words. */
// The first look at an example: the direction, in radians, and the stage that need not be in the picture.
const FIRST = { electric_suv: { azimuth: 5.55, elevation: 0.26, without: 'Ground' } };

async function show() {
  const built = state.built.find((it) => it.design === design.id), wanted = design;
  at('result').hidden = !built;
  at('picture').hidden = !design.picture || !!built?.files.includes('glb');
  if (!built) {
    viewer.clear();
    shown = 0;
    if (!state.running) say('Not built yet.');
    return;
  }
  // Its lines about files are the links above. The columns are for a wide window of text.
  at('says').textContent = built.text.split('\n').filter((line) => !line.startsWith(`${built.folder}/`)).join('\n').replace(/(\S) {2,}/g, '$1  ');
  at('folder').textContent = built.folder;
  const links = ['step', '3mf', 'stl', 'glb'].filter((kind) => built.files.includes(kind)).map((kind) => {
    const name = `${built.design}.${kind}`;
    return el('li', {}, el('a', { href: `files/${built.number}/${name}`, download: name, textContent: kind.toUpperCase() }), el('span', { className: 'quiet', textContent: FOR[kind] }));
  });
  at('files').replaceChildren(...(links.length ? links : [el('li', { className: 'quiet', textContent: 'none' })]));
  if (built.number !== shown) {
    shown = built.number;
    // The parts of the same design keep the view, so that one sees what a value changes.
    if (viewer.about.main?.design !== built.design || !built.files.includes('glb')) viewer.clear();
    if (built.files.includes('glb')) {
      const first = !viewer.objects.size && FIRST[built.design];
      await viewer.loadGLB(`files/${built.number}/${built.design}.glb`, { joined: !!design.about });
      if (wanted !== design) return;
      if (first) viewer.fit([...viewer.objects.values()].filter(({ meta }) => meta.name !== first.without).map(({ id }) => id), { ...first, animate: false });
      viewer.about.main = { ...viewer.about.main, design: built.design };
    }
  }
  parts();
  const time = built.seconds === null ? null : built.seconds < 0.1 ? 'less than 0.1 s' : `${built.seconds.toFixed(built.seconds < 10 ? 1 : 0)} s`;
  say(built.good ? (time ? `Built in ${time}` : 'Built before, by this program') : `Not complete, after ${time}. The build says why.`, !built.good);
}

function parts() {
  const all = [...viewer.objects.values()], stages = new Map();
  for (const { id, meta: { stage, name, count } } of all) {
    if (stage === undefined) continue;
    const { ids = [], sum = 0 } = stages.get(stage) ?? {};
    stages.set(stage, { name, ids: [...ids, id], sum: sum + count });
  }
  at('upto').hidden = !stages.size;
  if (stages.size) return byStage([...stages].sort(([a], [b]) => a - b).map(([, stage]) => stage));
  at('parts').replaceChildren(...all.map(({ id, name, visible }) => {
    const box = el('input', { type: 'checkbox', checked: visible });
    box.addEventListener('change', () => viewer.setVisible([id], box.checked));
    const label = el('label', {}, box, name);
    label.addEventListener('pointerenter', () => viewer.setHover(id));
    label.addEventListener('pointerleave', () => viewer.setHover(null));
    return el('li', {}, label);
  }));
}

/** The parts of an example, by the work that puts them there: one line for each, and a slider through all of it. */
function byStage(stages) {
  const lines = stages.map(({ name, ids, sum }) => {
    const box = el('input', { type: 'checkbox', checked: ids.some((id) => viewer.objects.get(id).visible) });
    box.addEventListener('change', () => viewer.setVisible(ids, box.checked));
    return { box, ids, line: el('li', {}, el('label', {}, box, name, el('span', { className: 'quiet', textContent: sum.toLocaleString('en') }))) };
  });
  const range = at('stage'), tell = () => range.setAttribute('aria-valuetext', at('until').textContent = stages[range.value - 1].name);
  range.max = stages.length;
  range.value = stages.length;        // behind its limit, which would cut it
  tell();
  range.oninput = () => {
    tell();
    lines.forEach(({ box, ids }, i) => {
      if (box.checked === i < range.value) return;
      box.checked = i < range.value;
      viewer.setVisible(ids, box.checked);
    });
  };
  at('parts').replaceChildren(...lines.map(({ line }) => line));
}

// ---------- the start ----------

async function choose(id) {
  design = designs.find((it) => it.id === id) ?? designs[0];
  at('design').value = design.id;
  history.replaceState(null, '', `#${design.id}`);
  fill();
  if (state.running) await follow(); else await show();
}

const failed = (error) => say(error.message, true);
at('design').addEventListener('change', (event) => choose(event.target.value).catch(failed));

try {
  let looks;
  [designs, state, { looks }] = await Promise.all([ask('designs'), ask('state'), ask('looks.json')]);
  viewer.setLooks(looks.map((look) => ({ ...look, id: look.name })));       // a scene has the names of looks
  const groups = new Map();
  for (const { id, title, group } of designs) {
    chosen.set(id, new Map());
    if (!groups.has(group)) groups.set(group, el('optgroup', { label: group }));
    groups.get(group).append(new Option(title, id));
  }
  at('design').append(...groups.values());
  await choose(location.hash.slice(1));
  // The first one takes a moment only, so that there is something to see at once.
  if (!state.running && design === designs[0] && !state.built.some((it) => it.design === design.id)) await build();
} catch (error) { failed(error); }
