// Dev tool for `cargo xtask web-smoke` (docs/design/audio.md §10, PR 9; docs/dev/client.md "The
// web's output"): the web build's sound in headless Chromium, muted. It serves a site of the
// build's audio module and scripts with the test's page (`web-audio-test.html`), its recorder,
// and its numbers (`audio-test.json`, written by `xtask/src/web_audio.rs` with the desktop
// mixer's hashes), and checks what the page found:
// - through the worklet in an OfflineAudioContext, with the buffers adopted and the plays armed
//   behind a sync answered before any frame is rendered, the desktop mixer's samples, by hash:
//   a mono and a stereo sound with a feed at two and six channels, and with the page relaying
//   the worker's buffers;
// - the music: a piece loaded and played through the worker, its timed score and then its play
//   sent to the worklet, mixes the desktop mixer's samples, by hash, with no allocation in the
//   worklet's module while the context renders;
// - the context the host starts is suspended, still after an Escape (no activation), and runs
//   after a letter;
// - with the page's thread blocked for two seconds while a sound plays, the sound is whole: the
//   samples an offline context makes for it at the same rate.
// Usage: node xtask/web-audio-smoke.mjs <chrome-binary> <site-dir> <out.png> <profile-dir>
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { open, sleep } from './web-driver.mjs';
const [chrome, dir, out, profile] = process.argv.slice(2);
if (!profile) {
  console.error('usage: node xtask/web-audio-smoke.mjs <chrome-binary> <site-dir> <out.png> <profile-dir>');
  process.exit(2);
}
const spec = JSON.parse(readFileSync(join(dir, 'audio-test.json'), 'utf8'));
const page = 'web-audio-test.html';
const { url, send, evaluate, key, finish, fail } = await open({
  chrome, dir, out, profile, page, ok: 'audio: the worklet mixes as the desktop does, music too; the context runs on a gesture; a blocked page plays whole' });
await send('Page.navigate', { url: url + page });
const waitFor = async (expression, what, ms = 60000) => {
  for (let t = 0; t < ms; t += 100) {
    // `done` read first: a page that finishes between the two reads is not taken for a stop.
    const done = await evaluate('window.result?.done');
    if (await evaluate(expression)) return;
    if (done) break;
    await sleep(100);
  }
  const result = await evaluate('JSON.stringify(window.result)');
  fail(`${what} (the page found: ${result})`);
};
await waitFor('window.ready', 'the offline tests did not finish');
await evaluate("document.getElementById('c').focus()");
await key('Escape', 'Escape', 27);
await evaluate('window.escaped = true');
await waitFor('window.waiting', 'the page did not look after the Escape');
await key('a', 'KeyA', 65);
await waitFor('window.result.done', 'the live test did not finish');
const result = JSON.parse(await evaluate('JSON.stringify(window.result)'));
const failures = [];
if (result.error) failures.push(`the page failed: ${result.error}`);
for (const c of result.offline ?? []) {
  const want = spec.cases.find((s) => s.rate === c.rate && s.channels === c.channels && !!s.relay === !!c.relay);
  if (c.got !== want?.hash) {
    failures.push(`offline ${c.rate} Hz, ${c.channels} channels${c.relay ? ', relayed' : ''}: ${c.got}, the desktop's ${want?.hash}`);
  }
}
if ((result.offline ?? []).length !== spec.cases.length) failures.push('not every offline case ran');
if (!result.music || result.music.got !== result.music.want) {
  failures.push(`the music: ${JSON.stringify(result.music)}`);
} else if (result.music.allocations !== 0) {
  failures.push(`the music: ${result.music.allocations} allocations while the context rendered`);
}
if (result.first !== 'suspended') failures.push(`the context began ${result.first}, not suspended`);
if (result.afterEscape !== 'suspended') failures.push(`after Escape the context was ${result.afterEscape}`);
if (result.afterKey !== 'running') failures.push(`after a letter the context was ${result.afterKey}`);
if (!result.live || result.live.got !== result.live.want) {
  failures.push(`a sound played while the page was blocked: ${JSON.stringify(result.live)}`);
}
for (const line of result.steps ?? []) console.log(line);
finish(failures);
