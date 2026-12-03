// Dev tool for `cargo xtask engine-web-smoke`: load the engine's web host (#2227; the `web-host`
// example, built by `cargo xtask engine-web` into `target/engine-web`) in headless Chromium and
// check what the host does on a page, each step by the example's own signals: it logs every
// input event it is given (`input: ...`) and draws four cells over the whole canvas, red and
// green above blue and white, turned one cell on by each key pressed. The picture is read from
// screenshots of single pixels at the cells' centres.
// Chromium runs with a device pixel ratio of 2 (`--force-device-scale-factor`; CDP's emulated
// ratio would not do: the size a page observes in device pixels ignores it). The viewports are
// small: on CI's SwiftShader a frame costs about its pixels, and at 1600x1200 the steps came to
// minutes each (#2547).
// - The first frame: `Resized` with the viewport in device pixels and its scale (400x300 CSS
//   pixels: 800x600 at 2), and the four colours.
// - A key: `s` pressed and released reaches the page as `KeyS` twice, and the colours turn.
// - A resize: the viewport made 500x250 is a `Resized` of 1000x500 at 2, and the cells fill
//   the new canvas.
// - The keyboard lost (`blur`) and the page hidden (`visibilitychange`): a `FocusLost` each.
// - The device lost: the page's device destroyed (the script keeps every `GPUDevice` the page
//   asks for) is a warning, a `SurfaceLost`, and the same picture from a new device.
// - The back-forward cache: a page put into it and brought back (`pagehide` and `pageshow`,
//   both persisted) is told nothing, and goes on: a key after it turns the colours again.
// - Leaving: a `pagehide` that is not into the back-forward cache is a `CloseRequested`.
// Then the console's log (`<out>.log`) is written beside the page's screenshot (taken before
// the page is left), and errors logged fail the run. The server, Chromium, and CDP are
// `web-driver.mjs`'s.
// Usage: node xtask/engine-web-smoke.mjs <chrome-binary> <site-dir> <out.png> <profile-dir>
import { inflateSync } from 'node:zlib';
import { open, sleep } from './web-driver.mjs';
const [chrome, dir, out, profile] = process.argv.slice(2);
if (!profile) {
  console.error('usage: node xtask/engine-web-smoke.mjs <chrome-binary> <site-dir> <out.png> <profile-dir>');
  process.exit(2);
}
const { url, logs, send, evaluate, key, screenshot, finish, fail, LOAD_MS } = await open({
  chrome, dir, out, profile, ok: 'no errors logged; the host drew, resized, lost and found its device, came back from the back-forward cache, and closed',
  // The host's own warning of the device the script destroys.
  expected: [/the graphics device was lost; starting it again/],
  flags: ['--force-device-scale-factor=2'] });

// Waits until `test()` holds, at most `ms`.
const until = async (test, ms = LOAD_MS) => {
  for (const end = Date.now() + ms; Date.now() < end; await sleep(100)) if (await test()) return true;
  return false;
};
// How many input events matching `pattern` the example has logged.
const count = (pattern) => logs.filter((l) => l.includes('input: ') && pattern.test(l)).length;
// `act()` makes the example log an input event matching `pattern`: one more than it had.
const told = async (pattern, what, act) => {
  const before = count(pattern);
  await act();
  if (!(await until(() => count(pattern) > before))) fail(`the page was never told ${what}`);
};
// The colour of the page's pixel at (x, y) in CSS pixels: a screenshot of that pixel alone (a
// PNG of 8-bit RGB or RGBA; its first pixel follows the first row's filter byte, unfiltered:
// nothing is left of it or above it).
const pixel = async (x, y) => {
  const shot = await send('Page.captureScreenshot', { format: 'png', clip: { x, y, width: 1, height: 1, scale: 1 } });
  const png = Buffer.from(shot.result.data, 'base64');
  const data = [];
  for (let at = 8; at < png.length;) {
    const length = png.readUInt32BE(at);
    if (png.toString('latin1', at + 4, at + 8) === 'IDAT') data.push(png.subarray(at + 8, at + 8 + length));
    at += 12 + length;
  }
  return [...inflateSync(Buffer.concat(data)).subarray(1, 4)];
};
const [RED, GREEN, BLUE, WHITE] = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]];
// The four cells of a canvas of `width` by `height` CSS pixels show `colors`, row by row.
const shows = async (width, height, colors, what) => {
  const centres = [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]];
  let seen;
  const right = async () => {
    seen = [];
    for (const [fx, fy] of centres) seen.push(await pixel(Math.round(width * fx), Math.round(height * fy)));
    return seen.every((c, i) => c.every((v, j) => Math.abs(v - colors[i][j]) <= 3));
  };
  if (await until(right)) return;
  await screenshot();   // what is there instead, to look at
  fail(`${what}: the cells are ${JSON.stringify(seen)}, not ${JSON.stringify(colors)}`);
};
// The viewport in CSS pixels, at Chromium's own device pixel ratio.
const viewport = (width, height) =>
  send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 0, mobile: false });

// Every device the page asks for, for the script to destroy one.
await send('Page.addScriptToEvaluateOnNewDocument', { source: `
  window.__devices = [];
  if (globalThis.GPUAdapter) {
    const request = GPUAdapter.prototype.requestDevice;
    GPUAdapter.prototype.requestDevice = async function (...args) {
      const device = await request.apply(this, args);
      window.__devices.push(device);
      return device;
    };
  }` });
await send('Emulation.setFocusEmulationEnabled', { enabled: true });
await viewport(400, 300);

await told(/Resized \{ size: \[800, 600\], scale: 2\.0 \}/, 'the size of its canvas',
  () => send('Page.navigate', { url }));
await shows(400, 300, [RED, GREEN, BLUE, WHITE], 'the first frames');
console.log('drawn: four cells over a canvas of 800x600 device pixels at a scale of 2');

await evaluate("document.querySelector('canvas').focus()");
const pressed = /Key\(KeyInput \{ key_code: KeyS, logical_key: Character\("s"\), state: Pressed, text: Some\("s"\), repeat: false \}\)/;
await told(pressed, 'of the key pressed', () => key('s', 'KeyS', 83));
const released = /Key\(KeyInput \{ key_code: KeyS, logical_key: Character\("s"\), state: Released/;
if (!(await until(() => count(released) === 1))) fail('the page was not told once of the key released');
await shows(400, 300, [WHITE, RED, GREEN, BLUE], 'after a key');
console.log('a key: pressed, released, and the cells turned');

await told(/Resized \{ size: \[1000, 500\], scale: 2\.0 \}/, 'the new size and scale', () => viewport(500, 250));
await shows(500, 250, [WHITE, RED, GREEN, BLUE], 'after the resize');
console.log('resized: 1000x500 device pixels');

await told(/FocusLost/, 'that the keyboard was lost', () => evaluate("document.querySelector('canvas').blur()"));
await told(/FocusLost/, 'that the page was hidden', () => evaluate(
  "Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => 'hidden' });"
  + "document.dispatchEvent(new Event('visibilitychange')); delete document.visibilityState;"
  + "document.dispatchEvent(new Event('visibilitychange'))"));
console.log('the keyboard lost and the page hidden: a FocusLost each');

const devices = await evaluate('window.__devices.length');
if (devices !== 1) fail(`the page asked for ${devices} devices before any was lost, not 1`);
await told(/SurfaceLost/, 'that its device was lost', () => evaluate('window.__devices[0].destroy()'));
await shows(500, 250, [WHITE, RED, GREEN, BLUE], 'on the new device');
if (await evaluate('window.__devices.length') !== 2) fail('the lost device was not replaced by one new device');
console.log('the device lost: SurfaceLost, and the same cells from a new device');

const closes = count(/CloseRequested/);
await evaluate("window.dispatchEvent(new PageTransitionEvent('pagehide', { persisted: true }));"
  + "window.dispatchEvent(new PageTransitionEvent('pageshow', { persisted: true }))");
await evaluate("document.querySelector('canvas').focus()");
await told(pressed, 'of a key after the back-forward cache', () => key('s', 'KeyS', 83));
await shows(500, 250, [BLUE, WHITE, RED, GREEN], 'after the back-forward cache');
if (count(/CloseRequested/) !== closes) fail('the page was told to close as it went into the back-forward cache');
console.log('the back-forward cache: nothing told, and the page went on');

await screenshot();
await told(/CloseRequested/, 'to close as the page was left',
  () => evaluate("window.dispatchEvent(new PageTransitionEvent('pagehide', { persisted: false }))"));
console.log('the page left: CloseRequested');
finish([]);
