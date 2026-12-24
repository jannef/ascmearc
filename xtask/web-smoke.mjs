// Dev tool for `cargo xtask web-smoke` (and CI's `web-smoke` job): drive headless Chromium over
// CDP, load the web build, and walk character creation by its signals, not by counting keys:
// press Enter (every step has its choice preselected: New run, which a release build
// skips as it lists one scenario; race, the stars, class, talents (Random), name
// (empty: a random one), summary) until the new character's save appears in localStorage
// (`ascmearc/saves/<id>.sav`, written as the run starts). Then the story opens once over the
// run's first turn: press `s` (Wait/search) and check a turn passed, pressing Enter while none
// does. "A turn passed" is read from the save the page writes when it is hidden: the script
// fakes the page being hidden (`document.hidden` true for one `visibilitychange` event; the
// game's own listener, `page.rs`, then saves the run's latest turn) before and after the key,
// and the save changes only when the turn did. (Not a `pagehide` event: winit takes one that is
// not from the back-forward cache as the page unloading and stops the game.) A creation step or
// a screen Enter does not pass fails with a message after a bounded number of tries.
// The page's sound must be running after those keys (its context runs on the first gesture).
// Then wait four more turns (turn 5), reload the page (its pagehide hook must write the run to
// that save), choose Continue and check the run resumed at turn 5 (the game logs `resumed <id>
// at turn N`); then pause, Save and quit to menu (the web's pause menu has no Quit: a page
// cannot quit) and confirm: back on the main menu, Continue resumes the run again; screenshot, write the browser's console
// log beside it (`<out>.log`), and fail if errors were logged. With a language code
// (`--lang fi`) the settings are first written to show the game in it
// (`ascmearc/settings.toml` in localStorage, `language = "<code>"` base64-encoded), the page
// reloaded, and the same keys pressed: the screenshot shows the run in that language.
// First of all, a start that fails: the page's `requestDevice` made to reject, the page must tell
// the player and stay (it once reloaded for ever, #3863).
// Last of all the device lost in mid-run with no other to be had: the page tells it, and its
// sound stops.
// The script serves the build directory itself, so `cargo xtask web-smoke` and CI's job run the
// same one command; the server, Chromium (its GPU flags, its end), and CDP are `web-driver.mjs`'s,
// shared with the engine's own check (`engine-web-smoke.mjs`).
// Usage: node xtask/web-smoke.mjs <chrome-binary> <web-dir> <out.png> <profile-dir> [lang]
import { open, sleep } from './web-driver.mjs';
const [chrome, dir, out, profile, lang] = process.argv.slice(2);
if (!profile) {
  console.error('usage: node xtask/web-smoke.mjs <chrome-binary> <web-dir> <out.png> <profile-dir> [lang]');
  process.exit(2);
}
const { url, logs, send, evaluate, key, screenshot, finish, fail, LOAD_MS } = await open({
  chrome, dir, out, profile, ok: 'no errors logged; reload and Save and quit to menu both resumed the run',
  // The host's own words for the devices the script refuses and destroys.
  expected: [/no graphics device: /, /the graphics device was lost; starting it again/] });
const { result: { identifier } } = await send('Page.addScriptToEvaluateOnNewDocument', { source: `
  sessionStorage.loads = Number(sessionStorage.loads ?? 0) + 1;
  GPUAdapter.prototype.requestDevice = () => Promise.reject(new Error('refused by the smoke test'));` });
await send('Page.navigate', { url });
const told = () => evaluate("(document.querySelector('#message:not([hidden], .loading)')?.innerText ?? '')");
for (const end = Date.now() + LOAD_MS; Date.now() < end && !(await told()); await sleep(250));
await sleep(2000);   // a reload would come at once
const [loads, message] = [await evaluate('sessionStorage.loads'), await told()];
if (loads !== '1' || !message) fail(`a start with no graphics device: ${loads} page loads, and the page says "${message}"`);
console.log(`a start with no graphics device: "${message.replace(/\s+/g, ' ')}"`);
await send('Page.removeScriptToEvaluateOnNewDocument', { identifier });
// The page's device, for the script to destroy at the end.
await send('Page.addScriptToEvaluateOnNewDocument', { source: `
  const request = GPUAdapter.prototype.requestDevice;
  GPUAdapter.prototype.requestDevice = async function (...args) {
    return (window.__device = await request.apply(this, args));
  };` });
await send('Page.navigate', { url });
await sleep(LOAD_MS);
if (lang) {
  // Browser storage holds each file base64-encoded (`storage.rs`).
  await evaluate(`localStorage.setItem('ascmearc/settings.toml', btoa('language = "${lang}"\\n'))`);
  await send('Page.reload');
  await sleep(LOAD_MS);
}
const focus = () => evaluate("document.querySelector('canvas')?.focus()");
const enter = () => key('Enter', 'Enter', 13);
const wait = () => key('s', 'KeyS', 83);   // Wait/search (`s`; `.` is no default key)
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
// The page's sound (docs/design/audio.md §6.6): its context runs after the player's first keys,
// and the host told the game (it logs the rate). The muted browser plays nothing aloud.
const audio = await evaluate('document.documentElement.dataset.audio');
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
if (audio !== 'running') failures.push(`the page's sound is ${audio} after the first keys, not running`);
if (!logs.some((l) => /audio open: \d+ Hz/.test(l))) failures.push('the host never said the sound opened');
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
// Save and quit to menu from the pause menu (Esc, Up wraps to it, the last row on the web;
// Enter asks, y confirms): back on the main menu, without a reload.
await key('Escape', 'Escape', 27);
await key('ArrowUp', 'ArrowUp', 38);
await enter();
await key('y', 'KeyY', 89);
await sleep(1000);
if (!(await resumes(2))) failures.push('Continue after Save and quit to menu did not resume at turn 5');
await screenshot();
// The device lost in mid-run, and no other to be had: the sound stops with the game.
const sound = () => evaluate('document.documentElement.dataset.audio');
const playing = await sound();
await evaluate(`GPUAdapter.prototype.requestDevice = () => Promise.reject(new Error('refused by the smoke test'));
  window.__device.destroy()`);
// As long as a start may take: the runner draws on its CPU, and asks for the graphics anew here.
for (const end = Date.now() + LOAD_MS; Date.now() < end && !(await told()); await sleep(250));
await sleep(500);
const ended = await sound();
if (playing !== 'running' || !(await told()) || ended !== 'closed') failures.push(`the graphics lost for good: the page says "${await told()}", its sound went from ${playing} to ${ended}, not from running to closed`);
else console.log('the graphics lost for good: the page tells it, its sound closed');
finish(failures.length ? [...failures, 'logs: ' + logs.join(' | ')] : []);
