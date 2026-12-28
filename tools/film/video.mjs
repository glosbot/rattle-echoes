// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The video of a film, or pictures of it, taken one by one in a browser without a window.
//
//   node tools/film/video.mjs PAGE.html OUT.mp4 [--size 1920x1080] [--fps 60] [--from S] [--to S] [--samples 16] [--crf 18]
//   node tools/film/video.mjs PAGE.html OUT     --at 1,2.5,46      writes OUT-0001.png and so on
//
// --samples: how many times each picture is drawn, for soft shadows and smooth edges.
// It needs Node 22, Chrome, Chromium or Edge (--browser FILE), and ffmpeg with libx264 for videos. A graphics card makes it fast.
import { spawn } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { once } from 'node:events';
import { readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { openPage } from './browser.mjs';

const [pageFile, out, ...rest] = process.argv.slice(2);
if (!out) { console.log(readFileSync(new URL(import.meta.url), 'utf8').match(/(?<=^\/\/ ?).*$/gm).join('\n')); process.exit(2); }
const word = (name, other) => { const i = rest.indexOf(`--${name}`); return i < 0 ? other : rest[i + 1]; };
const [width, height] = word('size', '1920x1080').split('x').map(Number), samples = Number(word('samples', 16)), fps = Number(word('fps', 60));
// Only our own page knows the secret: another one in a browser on this computer could send pictures here too.
const secret = randomUUID(), most = 64 << 20;
let take = null;
const server = createServer(async (request, response) => {
  if (request.method === 'POST') {
    const asked = new URL(request.url, 'http://127.0.0.1').searchParams, n = Number(asked.get('n') ?? NaN);
    if (!take || asked.get('secret') !== secret || !Number.isInteger(n) || n < 0) { response.statusCode = 403; response.end('not from our page'); request.destroy(); return; }
    const chunks = [];
    let size = 0;
    for await (const chunk of request) { if ((size += chunk.length) > most) { request.destroy(); return; } chunks.push(chunk); }
    await take(Buffer.concat(chunks), n);
    response.end('ok');
  } else { response.setHeader('content-type', 'text/html; charset=utf-8'); response.end(readFileSync(pageFile)); }
});
await new Promise((done) => server.listen(0, '127.0.0.1', done));
const page = await openPage(`http://127.0.0.1:${server.address().port}/?render=1`, { width, height, browser: word('browser') });
try {
  await page.ready();
  await page.run(`film.size(${width}, ${height});
    const sheet = new OffscreenCanvas(${width}, ${height}), pen = sheet.getContext('2d');
    window.shot = async (t, shutter, type, n) => {
      film.show(t, ${samples}, shutter); pen.drawImage(document.getElementById('picture'), 0, 0); pen.drawImage(document.getElementById('words'), 0, 0);
      return fetch('/shot?secret=${secret}&n=' + n, { method: 'POST', body: await sheet.convertToBlob({ type, quality: 0.96 }) });
    }; 1`);
  const shutter = samples > 1 ? 0.5 / fps : 0;
  if (word('at')) {
    const times = word('at').split(',').map(Number);
    take = (data, n) => { if (n < times.length) writeFileSync(`${out}-${String(times[n]).padStart(4, '0')}.png`, data); };
    for (let n = 0; n < times.length; n++) await page.run(`await shot(${times[n]}, ${shutter}, 'image/png', ${n}); 1`);
    console.log(`${times.length} pictures`);
  } else {
    const from = Number(word('from', 0)), to = Number(word('to', await page.run('T.end'))), count = Math.round((to - from) * fps);
    const video = spawn('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-framerate', String(fps), '-c:v', 'mjpeg', '-i', '-', '-vf', 'scale=in_range=full:out_range=tv:in_color_matrix=bt601:out_color_matrix=bt709,format=yuv420p',
      '-c:v', 'libx264', '-preset', 'slow', '-crf', word('crf', '18'), '-color_primaries', 'bt709', '-color_trc', 'bt709', '-colorspace', 'bt709', '-movflags', '+faststart', out], { stdio: ['pipe', 'inherit', 'inherit'] });
    const over = new Promise((done, fail) => { video.once('close', done); video.once('error', (error) => fail(new Error(`ffmpeg cannot start: ${error.message}`))); });
    over.catch(() => {}); video.stdin.on('error', () => {});
    const waiting = new Map();
    let next = 0;
    take = async (data, n) => {
      waiting.set(n, data);
      while (waiting.has(next)) { const picture = waiting.get(next); waiting.delete(next++); if (!video.stdin.write(picture)) await Promise.race([once(video.stdin, 'drain'), over]); }
    };
    const began = Date.now();
    for (let first = 0; first < count; first += fps) {
      const last = Math.min(first + fps, count);
      await page.run(`{ const flying = []; for (let n = ${first}; n < ${last}; n++) { flying.push(shot(${from} + n / ${fps}, ${shutter}, 'image/jpeg', n)); if (flying.length > 3) await flying.shift(); await new Promise((r) => setTimeout(r)); } await Promise.all(flying); } 1`);
      if (first % (fps * 10) === 0 || last === count) console.log(`${last} of ${count} pictures, ${((Date.now() - began) / 1000).toFixed(0)} s`);
    }
    video.stdin.end();
    const code = await over;
    if (code || next !== count) throw new Error(`ffmpeg ended with ${code}, ${next} of ${count} pictures arrived`);
    console.log(out);
  }
  if (page.errors.length) throw new Error(page.errors.join('\n'));
} finally { await page.close(); server.close(); }
