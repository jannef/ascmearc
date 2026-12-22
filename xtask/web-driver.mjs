// What the scripts that drive a web build in headless Chromium share (`web-smoke.mjs`: the
// game; `engine-web-smoke.mjs`: the engine's web host): the build directory served as a static
// site (`node:http`, on a free port), Chromium started headless with WebGPU and driven over
// CDP, the console's lines kept, and the end (the log and Chromium's own output written beside
// the screenshot, errors logged failing the run).
// Chromium's GPU flags: ANGLE on Metal on macOS; elsewhere (CI's Linux runner, no GPU) WebGPU on
// SwiftShader, Chromium's own software Vulkan.
// Chromium runs in its own process group, killed on every exit: the end, a failure, a throw,
// Ctrl-C or SIGTERM. Nothing starts while something answers on the debugging port (9333): a
// browser left over would be driven.
import { spawn } from 'node:child_process';
import { existsSync, readFile, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join, resolve, sep } from 'node:path';

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const DEBUG = 'http://127.0.0.1:9333';
const MIME = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.mjs': 'text/javascript',
  '.wasm': 'application/wasm', '.css': 'text/css', '.json': 'application/json', '.png': 'image/png',
  '.svg': 'image/svg+xml', '.ico': 'image/x-icon', '.ttf': 'font/ttf', '.otf': 'font/otf',
  '.woff2': 'font/woff2', '.txt': 'text/plain; charset=utf-8' };

// Serves `dir`, starts `chrome` on the profile directory `profile`, and connects to its page.
// `out` is the screenshot's path (the log goes beside it), `ok` what a clean run prints, and
// `expected` the logged lines that would read as errors and are none, `flags` more of Chromium's,
// and `page` the page the site must have (`index.html`, or a test's own).
// Returns the site's `url`, the console's `logs` so far (it grows), `send` (a CDP command),
// `evaluate` (an expression in the page), `key` (a key pressed and released, then a frame's
// wait), `screenshot` (the page into `out`), `finish(failures)` and `fail(why)` (both end the
// process), and the waits: `soft` (software rendering), `LOAD_MS`, `KEY_MS`.
export async function open({ chrome, dir, out, profile, ok, expected = [], flags = [], page = 'index.html' }) {
  try {
    await fetch(`${DEBUG}/json/version`, { signal: AbortSignal.timeout(1000) });
    console.error(`something already answers on ${DEBUG} (a Chromium left by an earlier run?); `
      + 'stop it first (`lsof -i :9333` names it)');
    process.exit(1);
  } catch {}
  // The build, served as a static site. No page there is a build that failed or never ran:
  // said as that, not as a page that never answered.
  const root = resolve(dir);
  if (!existsSync(join(root, page))) {
    console.error(`${root} has no ${page}: the build failed or was not run`);
    process.exit(1);
  }
  const server = createServer((req, res) => {
    const path = decodeURIComponent(new URL(req.url, 'http://x').pathname);
    const file = join(root, path.endsWith('/') ? path + 'index.html' : path);
    if (file !== root && !file.startsWith(root + sep)) { res.writeHead(403).end(); return; }
    readFile(file, (err, data) => {
      if (err) { res.writeHead(404).end(); return; }
      res.writeHead(200, { 'Content-Type': MIME[extname(file)] ?? 'application/octet-stream' }).end(data);
    });
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const url = `http://127.0.0.1:${server.address().port}/`;
  const gpu = process.platform === 'darwin'
    ? ['--use-angle=metal']
    : ['--no-sandbox', '--enable-features=Vulkan', '--use-vulkan=swiftshader',
      '--use-webgpu-adapter=swiftshader', '--use-angle=swiftshader'];
  // Muted: a page's sound never reaches a speaker (the audio smoke test plays some). The
  // autoplay policy is the desktop browser's: a context runs only after the user's activation.
  const started = Date.now();
  // The mock keychain: on macOS Chromium asks for the login keychain's password otherwise, in a
  // dialog on the desktop.
  const proc = spawn(chrome, ['--headless=new', '--use-mock-keychain', `--user-data-dir=${profile}`,
    '--enable-unsafe-webgpu', '--mute-audio', '--autoplay-policy=document-user-activation-required',
    ...gpu, ...flags, '--window-size=1280,720', '--remote-debugging-port=9333', 'about:blank'],
    { stdio: ['ignore', 'ignore', 'pipe'], detached: true });
  // Chromium and every process it started (its group): none outlives the script, however it ends.
  process.on('exit', () => { try { process.kill(-proc.pid, 'SIGKILL'); } catch {} });
  process.on('SIGINT', () => process.exit(130));
  process.on('SIGTERM', () => process.exit(143));
  // Chromium's own output (its stderr, read as it comes so the pipe never fills): the last
  // 256 KiB of it are written beside the screenshot as `<out>-chromium.log`, so what it said
  // when it did not start can be read.
  let said = '';
  proc.stderr.setEncoding('utf8');
  proc.stderr.on('data', (text) => { said = (said + text).slice(-262144); });
  const logs = [];
  const finish = (failures) => {
    const base = out.replace(/\.png$/, '');
    try { writeFileSync(base + '.log', logs.join('\n') + '\n'); } catch {}
    try { writeFileSync(base + '-chromium.log', said); } catch {}
    // A warning that a software adapter is slow is no failure: on CI's runner that is the point.
    const bad = [...failures, ...logs.filter((l) => /error|panic|EXCEPTION|warn/i.test(l)
      && !/only supports software rendering/.test(l) && !expected.some((e) => e.test(l)))].slice(0, 15);
    console.log(bad.join('\n') || ok);
    process.exit(bad.length ? 1 : 0);
  };
  // A step that never gets where it should: stop here, saying which and what was logged.
  const fail = (why) => finish([why, 'logs: ' + logs.slice(-20).join(' | ')]);
  // Chromium's start, by its own signal: it prints `DevTools listening on ws://...` once its
  // debugging port answers. A fixed budget can't tell a slow start from a dead one, and the
  // first Chromium on a fresh CI runner sometimes took over 10 s while a second one on the same
  // runner minutes later did not. So the script waits for the signal, or for
  // Chromium's exit (a failure at once, with what it printed); START_MS only bounds a hang.
  const START_MS = 60000;
  const tail = () => said.trim().split('\n').slice(-10).join(' | ');
  const listening = () => /DevTools listening on ws:/.test(said);
  const up = await new Promise((r) => {
    const timer = setTimeout(() => r('timeout'), START_MS);
    const done = (how) => { clearTimeout(timer); r(how); };
    if (listening()) done('up');
    proc.stderr.on('data', () => { if (listening()) done('up'); });
    proc.on('exit', (code, signal) => done(`exited (${signal ?? `code ${code}`})`));
    proc.on('error', (e) => done(`could not start (${e.message})`));
  });
  if (up === 'timeout') fail(`Chromium did not answer on its debugging port in ${START_MS / 1000} s; it said: ${tail()}`);
  if (up !== 'up') fail(`Chromium ${up} before its debugging port answered (is the binary right?); it said: ${tail()}`);
  // Every run's start time is in its output: how long CI's runners take is read from there.
  console.log(`Chromium answered after ${Date.now() - started} ms`);
  // Its first page (`about:blank`), listed once the port answers.
  let target;
  for (let i = 0; i < 50 && !target; i++) {
    try { target = (await (await fetch(`${DEBUG}/json`)).json()).find((t) => t.type === 'page'); } catch {}
    if (!target) await sleep(200);
  }
  if (!target) fail(`Chromium listed no page to drive; it said: ${tail()}`);
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((r) => ws.addEventListener('open', r));
  let id = 0; const pending = new Map();
  ws.addEventListener('message', (e) => {
    const m = JSON.parse(e.data);
    if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); }
    if (m.method === 'Runtime.consoleAPICalled') logs.push(m.params.args.map((a) => a.value ?? a.description).join(' '));
    if (m.method === 'Runtime.exceptionThrown') logs.push('EXCEPTION ' + JSON.stringify(m.params.exceptionDetails.text));
  });
  const send = (method, params = {}) => new Promise((r) => { const i = ++id; pending.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
  const evaluate = async (expression) => (await send('Runtime.evaluate', { expression, returnByValue: true })).result.result?.value;
  await send('Runtime.enable'); await send('Page.enable');
  // Software rendering is slow to start: allow it a while, but not forever.
  const soft = process.platform !== 'darwin';
  const LOAD_MS = soft ? 20000 : 12000;
  // A key a frame at least: keys that reach the game in one frame are read in that frame, the
  // second by the screen the first left (the `y` that saves and leaves the run, then the Enter
  // meant for the main menu: the pause menu takes it). A fixed pause is no frame: software
  // rendering's animation frames can come seconds apart. So each key waits for the page's next
  // two animation frames, of which the host's tick (`host/web.rs`) that reads it is one, and
  // then the pause the steps' own waits are counted in. At most 30 s: a hidden page has none.
  const KEY_MS = soft ? 1500 : 600;
  const read = 'new Promise((r) => { requestAnimationFrame(() => requestAnimationFrame(r)); setTimeout(r, 30000); })';
  const key = async (k, code, vk) => {
    await send('Input.dispatchKeyEvent', { type: 'keyDown', key: k, code, windowsVirtualKeyCode: vk });
    await send('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code, windowsVirtualKeyCode: vk });
    await send('Runtime.evaluate', { expression: read, awaitPromise: true });
    await sleep(KEY_MS);
  };
  const screenshot = async () => {
    const shot = await send('Page.captureScreenshot', { format: 'png' });
    writeFileSync(out, Buffer.from(shot.result.data, 'base64'));
  };
  return { url, logs, send, evaluate, key, screenshot, finish, fail, soft, LOAD_MS, KEY_MS };
}
