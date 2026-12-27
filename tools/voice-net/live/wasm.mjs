// node wasm.mjs live.wasm WEIGHTS SONG VOICES [COPIES [whole]]: the timing of `live time` (whole: the network in whole numbers), in the browser's kind of machine.
import { readFileSync } from "node:fs";
const [module, weights, song, voices, copies = "0", whole] = process.argv.slice(2);
const { instance } = await WebAssembly.instantiate(readFileSync(module), {});
const e = instance.exports;
const put = (path) => {
  const bytes = readFileSync(path);
  const at = e.room(bytes.length);
  new Uint8Array(e.memory.buffer).set(bytes, at);
  return [at, bytes.length];
};
const files = [...put(weights), ...put(song)];
if (voices === "perform") {
  // node wasm.mjs live.wasm PERFORMER BREATHS perform ROUNDS: `live perform`
  const rounds = +copies;
  e.perform(...files, 1);
  const begun = performance.now();
  const hash = e.perform(...files, rounds);
  console.log(`${rounds} rounds in ${((performance.now() - begun) / 1000).toFixed(2)} s; ${BigInt.asUintN(64, hash).toString(16).padStart(16, "0")}`);
  process.exit();
}
const once = () => {
  const begun = performance.now();
  const c = e.choir(...files, +voices, +copies, whole ? 1 : 0);
  const silent = e.silent(c);
  const times = [];
  let first = 0;
  for (let more = 1; more; ) {
    const now = performance.now();
    more = e.block(c);
    times.push(performance.now() - now);
    if (times.length === silent + 1) first = performance.now() - begun;
  }
  const sung = times.slice(silent + 1);
  const mean = sung.reduce((a, b) => a + b) / sung.length;
  sung.sort((a, b) => a - b);
  const long = 1760 / 44.1;
  console.log(`${voices} voices, ${copies} copies each: ${((100 * mean) / long).toFixed(2)} % of a thread; middle ${sung[sung.length >> 1].toFixed(2)} ms, worst ${sung.at(-1).toFixed(2)} ms; first sound after ${first.toFixed(0)} ms; ${BigInt.asUintN(64, e.hash(c)).toString(16)}`);
};
once();
once(); // the first run is partly the compiler's
