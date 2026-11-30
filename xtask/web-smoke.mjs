// Dev tool for `cargo xtask web-smoke` (and CI's `web-smoke` job): drive headless Chromium over
// CDP, load the web build, and walk character creation by its signals, not by counting keys
// (#2234): press Enter (every step has its choice preselected: New run, which a release build
// skips as it lists one scenario; race, the stars, gender, class, faith, talents (Random), name
// (empty: a random one), summary) until the new character's save appears in localStorage
// (`ascmearc/saves/<id>.sav`, written as the run starts). Then the story opens once over the
// run's first turn: press `s` (Wait/search) and check a turn passed, pressing Enter while none
// does. "A turn passed" is read from the save the page writes when it is hidden: the script
// fakes the page being hidden (`document.hidden` true for one `visibilitychange` event; the
// game's own listener, `storage.rs`, then writes the run's latest turn) before and after the key,
// and the save changes only when the turn did. (Not a `pagehide` event: winit takes one that is
// not from the back-forward cache as the page unloading and stops the game.) A creation step or
// a screen Enter does not pass fails with a message after a bounded number of tries.
// Then wait four more turns (turn 5), reload the page (its pagehide hook must write the run to
// that save), choose Continue and check the run resumed at turn 5 (the game logs `resumed <id>
// at turn N`); then pause, Quit and confirm: the page must reload to the main menu (a web page
// cannot quit), where Continue resumes the run again; screenshot, write the browser's console
// log beside it (`<out>.log`), and fail if errors were logged. With a language code
// (`--lang fi`) the settings are first written to show the game in it
// (`ascmearc/settings.toml` in localStorage, `language = "<code>"` base64-encoded), the page
// reloaded, and the same keys pressed: the screenshot shows the run in that language.
// Chromium's GPU flags: ANGLE on Metal on macOS; elsewhere (CI's Linux runner, no GPU) WebGPU on
// SwiftShader, Chromium's own software Vulkan.
// The script serves the build directory itself (`node:http`, on a free port), so `cargo xtask
// web-smoke` and CI's job run the same one command. Chromium runs in its own process group,
// killed on every exit: the end, a failure, a throw, Ctrl-C or SIGTERM. It refuses to start
// while something answers on the debugging port (9333): a browser left over would be driven.
// Usage: node xtask/web-smoke.mjs <chrome-binary> <web-dir> <out.png> <profile-dir> [lang]
import { spawn } from 'node:child_process';
import { readFile, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join, resolve, sep } from 'node:path';
const [chrome, dir, out, profile, lang] = process.argv.slice(2);
if (!profile) {
  console.error('usage: node xtask/web-smoke.mjs <chrome-binary> <web-dir> <out.png> <profile-dir> [lang]');
  process.exit(2);
}
const DEBUG = 'http://127.0.0.1:9333';
try {
  await fetch(`${DEBUG}/json/version`, { signal: AbortSignal.timeout(1000) });
  console.error(`something already answers on ${DEBUG} (a Chromium left by an earlier run?); `
    + 'stop it first (`lsof -i :9333` names it)');
  process.exit(1);
} catch {}
// The build, served as a static site.
const root = resolve(dir);
const MIME = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.mjs': 'text/javascript',
  '.wasm': 'application/wasm', '.css': 'text/css', '.json': 'application/json', '.png': 'image/png',
  '.svg': 'image/svg+xml', '.ico': 'image/x-icon', '.ttf': 'font/ttf', '.otf': 'font/otf',
  '.woff2': 'font/woff2', '.txt': 'text/plain; charset=utf-8' };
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
const proc = spawn(chrome, ['--headless=new', `--user-data-dir=${profile}`, '--enable-unsafe-webgpu',
  ...gpu, '--window-size=1280,720', '--remote-debugging-port=9333', 'about:blank'],
  { stdio: 'ignore', detached: true });
// Chromium and every process it started (its group): none outlives the script, however it ends.
process.on('exit', () => { try { process.kill(-proc.pid, 'SIGKILL'); } catch {} });
process.on('SIGINT', () => process.exit(130));
process.on('SIGTERM', () => process.exit(143));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const logs = [];
const finish = (failures) => {
  try { writeFileSync(out.replace(/\.png$/, '') + '.log', logs.join('\n') + '\n'); } catch {}
  // Bevy warns that a software adapter is slow: on CI's runner that is the point.
  const bad = [...failures, ...logs.filter((l) => /error|panic|EXCEPTION|warn/i.test(l)
    && !/only supports software rendering/.test(l))].slice(0, 15);
  console.log(bad.join('\n') || 'no errors logged; reload and Quit both resumed the run');
  process.exit(bad.length ? 1 : 0);
};
// A step that never gets where it should: stop here, saying which and what was logged.
const fail = (why) => finish([why, 'logs: ' + logs.slice(-20).join(' | ')]);
let target;
for (let i = 0; i < 50 && !target; i++) {
  await sleep(200);
  try { target = (await (await fetch(`${DEBUG}/json`)).json()).find((t) => t.type === 'page'); } catch {}
}
if (!target) fail('Chromium did not open a page to drive (is the binary right?)');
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
// A key a frame at least: two in one software-rendered frame could be read as one.
const KEY_MS = soft ? 1500 : 600;
await send('Page.navigate', { url });
await sleep(LOAD_MS);
if (lang) {
  // Browser storage holds each file base64-encoded (`storage.rs`).
  await evaluate(`localStorage.setItem('ascmearc/settings.toml', btoa('language = "${lang}"\\n'))`);
  await send('Page.reload');
  await sleep(LOAD_MS);
}
const focus = () => evaluate("document.querySelector('canvas')?.focus()");
const key = async (k, code, vk) => {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: k, code, windowsVirtualKeyCode: vk });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code, windowsVirtualKeyCode: vk });
  await sleep(KEY_MS);
};
const enter = () => key('Enter', 'Enter', 13);
const wait = () => key('s', 'KeyS', 83);   // Wait/search (`s`; `.` is no default key since #1326)
// The characters' saves: [[key, value] of each `ascmearc/saves/*.sav`, every key].
const saves = async () => JSON.parse(await evaluate(
  "JSON.stringify([Object.keys(localStorage).filter((k) => /^ascmearc\\/saves\\/[^/]+\\.sav$/.test(k)).map((k) => [k, localStorage.getItem(k)]), Object.keys(localStorage)])"));
// The run's latest turn, as the page writes it on hiding: the one save's text.
const hidden = async () => {
  await evaluate("Object.defineProperty(document, 'hidden', { configurable: true, get: () => true });"
    + "document.dispatchEvent(new Event('visibilitychange')); delete document.hidden");
  const [found] = await saves();
  return found.length === 1 ? found[0][1] : null;
};
await focus();
// Character creation: Enter until the run has started (its save is written), at most 30 steps
// (twelve-odd are needed; the rest allow a slow start).
let steps = 0;
while ((await saves())[0].length === 0) {
  if (++steps > 30) fail('character creation did not start a run after 30 Enters (a creation step Enter does not pass, or the page never loaded)');
  await enter();
}
console.log(`the run started after ${steps} Enters`);
// Into the run: the story is up. `s` until a turn passes, Enter (closing the story) while none does.
// Software rendering draws a frame a second or slower, so each key is given a few seconds to
// pass its turn, and the next is pressed only once it has: one `s`, one turn.
const turn = async () => {
  const before = await hidden();
  await wait();
  for (let i = 0; i < 20; i++) {
    if (before !== null && (await hidden()) !== before) return true;
    await sleep(250);
  }
  return false;
};
let turned = false;
for (let tries = 0; tries < 5 && !turned; tries++) {
  turned = await turn();
  if (!turned) await enter();
}
if (!turned) fail('the run never took a turn: Wait/search (`s`) passed none after five tries (a screen over the run Enter does not close?)');
for (let i = 1; i < 5; i++) {   // four more: turn 5
  if (!(await turn())) fail(`Wait/search (\`s\`) passed no turn after turn ${i}`);
}
const failures = [];
await send('Page.reload');
await sleep(LOAD_MS);
const after = await saves();
if (after[0].length !== 1) failures.push('expected one character save after reload; keys: ' + after[1]);
else console.log(`${after[0][0][0]} in localStorage after reload: ${after[0][0][1].length} base64 chars`);
// Continue (preselected), and wait for the game to say it resumed.
const resumedAt5 = (l) => /resumed \S+ at turn 5\b/.test(l);
const resumes = async (n) => {
  await focus();
  await enter();
  for (let i = 0; i < 30 && logs.filter((l) => /resumed \S+ at turn/.test(l)).length < n; i++) await sleep(500);
  return logs.filter(resumedAt5).length >= n;
};
if (!(await resumes(1))) failures.push('Continue did not resume at turn 5');
// Quit from the pause menu (Esc, Up wraps to Quit, Enter asks, y confirms): the page reloads.
await evaluate('window.__beforeQuit = 1');
await key('Escape', 'Escape', 27);
await key('ArrowUp', 'ArrowUp', 38);
await enter();
await key('y', 'KeyY', 89);
await sleep(LOAD_MS);
if (String(await evaluate('window.__beforeQuit')) !== 'undefined') failures.push('Quit did not reload the page');
if (!(await resumes(2))) failures.push('Continue after Quit did not resume at turn 5');
const shot = await send('Page.captureScreenshot', { format: 'png' });
writeFileSync(out, Buffer.from(shot.result.data, 'base64'));
ws.close();
finish(failures.length ? [...failures, 'logs: ' + logs.join(' | ')] : []);
