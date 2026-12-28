// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// One page in an installed Chrome, Chromium or Edge without a window, driven over the DevTools protocol. It sees nothing but 127.0.0.1.
import { spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const BROWSERS = [
  'C:/Program Files/Google/Chrome/Application/chrome.exe', 'C:/Program Files (x86)/Google/Chrome/Application/chrome.exe',
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', 'C:/Program Files/Microsoft/Edge/Application/msedge.exe',
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', '/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge',
  '/usr/bin/google-chrome', '/usr/bin/chromium', '/usr/bin/chromium-browser', '/usr/bin/microsoft-edge',
];
// Unreferenced: a time that lost its race must not keep the program alive
const sleep = (ms) => new Promise((done) => setTimeout(done, ms).unref());

export async function openPage(url, { width, height, browser = BROWSERS.find(existsSync) }) {
  if (!browser) throw new Error(`No Chrome, Chromium or Edge found. Say where it is with --browser FILE. Looked for:\n${BROWSERS.join('\n')}`);
  const profile = await mkdtemp(join(tmpdir(), 'film-'));
  const child = spawn(browser, [
    '--headless=new', '--remote-debugging-port=0', `--user-data-dir=${profile}`, `--window-size=${width},${height}`, '--no-first-run', '--no-default-browser-check',
    '--disable-extensions', '--disable-sync', '--disable-background-networking', '--disable-component-update', '--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE 127.0.0.1',
    '--hide-scrollbars', '--force-color-profile=srgb', '--ignore-gpu-blocklist', '--enable-unsafe-swiftshader', 'about:blank',
  ], { stdio: ['ignore', 'ignore', 'pipe'] });
  const ended = new Promise((done) => child.once('exit', done)), errors = [];
  let socket, send;
  const close = async () => {
    if (send) await Promise.race([send('Browser.close').catch(() => {}), sleep(2000)]);
    if (await Promise.race([ended.then(() => false), sleep(3000).then(() => true)])) child.kill();
    socket?.close();
    await rm(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }).catch(() => {});
  };
  try {
    const endpoint = await new Promise((done, fail) => {
      let log = '';
      setTimeout(() => fail(new Error(`The browser did not start in 30 seconds. It says:\n${log}`)), 30000).unref();
      child.once('error', fail);
      child.once('exit', (code) => fail(new Error(`The browser ended with ${code}:\n${log}`)));
      child.stderr.on('data', (data) => { const found = /DevTools listening on (ws:\S+)/.exec(log += data); if (found) done(found[1]); });
    });
    socket = new WebSocket(endpoint);
    await new Promise((done, fail) => { socket.onopen = done; socket.onerror = () => fail(new Error('No connection to the browser')); });
    let next = 0, session;
    const waiting = new Map();
    socket.onmessage = ({ data }) => {
      const { id, error, result, method, params } = JSON.parse(data);
      if (id) { const { done, fail } = waiting.get(id); waiting.delete(id); if (error) fail(new Error(error.message)); else done(result); }
      else if (method === 'Runtime.exceptionThrown') errors.push(params.exceptionDetails.exception?.description ?? params.exceptionDetails.text);
      else if (method === 'Runtime.consoleAPICalled' && params.type === 'error') errors.push(params.args.map((a) => a.description ?? a.value).join(' '));
    };
    socket.onclose = () => { for (const { fail } of waiting.values()) fail(new Error('The browser closed')); };
    send = (method, params = {}) => new Promise((done, fail) => {
      waiting.set(++next, { done, fail });
      socket.send(JSON.stringify({ id: next, method, params, ...(session && method !== 'Browser.close' ? { sessionId: session } : {}) }));
    });
    const { targetInfos } = await send('Target.getTargets');
    session = (await send('Target.attachToTarget', { targetId: targetInfos.find((target) => target.type === 'page').targetId, flatten: true })).sessionId;
    await send('Page.enable'); await send('Runtime.enable');
    await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
    await send('Page.navigate', { url });
    /** Run a script; top-level await works, the last value comes back. */
    const run = async (expression) => {
      const { result, exceptionDetails: wrong } = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, replMode: true });
      if (wrong) throw new Error(wrong.exception?.description ?? wrong.text);
      return result.value;
    };
    /** Until the page says that it is ready, or that it failed. */
    const ready = async () => {
      for (const end = Date.now() + 120000; Date.now() < end; await sleep(100)) {
        const state = await run('document.documentElement?.dataset.ready ?? document.documentElement?.dataset.failed');
        if (errors.length) throw new Error(errors.join('\n'));
        if (state) return;
      }
      throw new Error('The page was not ready in two minutes');
    };
    return { run, ready, close, errors };
  } catch (error) { await close(); throw error; }
}
