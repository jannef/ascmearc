// The abcjs differential oracle (docs/design/music.md §15.2; docs/dev/music.md "The abcjs
// oracle"). For each ABC file named on the command line it asks abcjs (pinned in
// package-lock.json) for the notes it plays and the MIDI file it writes, and writes them,
// normalised, as JSON: `node oracle.mjs OUT_DIR FILE...` writes OUT_DIR/<stem>.abcjs.json.
//
// abcjs gives times as floats rounded to six decimals, in whole notes. They are written here
// as exact fractions, because the crate that reads them does no floating point: the simplest
// fraction within 3e-6 (abcjs sums rounded values, so a run of nine-tuplets drifts by a few
// millionths; 1e-5 would take 1/510 for 1/512). Run by `cargo xtask abc-oracle`; never by the
// game or CI's tests.

import { createRequire } from "node:module";
import { readFileSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";

const require = createRequire(import.meta.url);
const abcjs = require("abcjs");
const version = JSON.parse(
  readFileSync(new URL("./node_modules/abcjs/package.json", import.meta.url), "utf8"),
).version;

// The simplest fraction within `tolerance` of x, by the Stern-Brocot tree.
function fraction(x, tolerance = 3e-6) {
  const negative = x < 0;
  if (negative) x = -x;
  const whole = Math.floor(x);
  let frac = x - whole;
  let [ln, ld, rn, rd] = [0, 1, 1, 0];
  let [n, d] = [0, 1];
  if (frac < tolerance) {
    [n, d] = [0, 1];
  } else if (1 - frac < tolerance) {
    [n, d] = [1, 1];
  } else {
    for (let i = 0; i < 100000; i++) {
      const mn = ln + rn;
      const md = ld + rd;
      if (Math.abs(mn / md - frac) < tolerance) {
        [n, d] = [mn, md];
        break;
      }
      if (mn / md < frac) {
        [ln, ld] = [mn, md];
      } else {
        [rn, rd] = [mn, md];
      }
    }
  }
  n += whole * d;
  if (n === 0) return "0";
  const sign = negative ? "-" : "";
  return d === 1 ? `${sign}${n}` : `${sign}${n}/${d}`;
}

function oracle(text) {
  const out = { abcjs: version };
  let tunes;
  try {
    tunes = abcjs.parseOnly(text);
  } catch (e) {
    out.error = `parse: ${e.message}`;
    return out;
  }
  if (tunes.length === 0) {
    out.error = "no tune";
    return out;
  }
  // The corpus and the game's pieces have one tune each that plays; a file of several is
  // read for its first.
  const tune = tunes[0];
  out.warnings = (tune.warnings || []).length;
  try {
    const audio = tune.setUpAudio({});
    out.tracks = audio.tracks.map((track) =>
      track
        .filter((e) => e.cmd === "note")
        .map((e) => [fraction(e.start), fraction(e.duration), e.pitch]),
    );
  } catch (e) {
    out.error = `audio: ${e.message}`;
  }
  try {
    const midi = abcjs.synth.getMidiFile(text, { midiOutputType: "binary" });
    out.midi = Buffer.from(midi[0]).toString("hex");
  } catch (e) {
    out.midiError = `${e.message}`;
  }
  return out;
}

// One note a line keeps the files diffable.
function write(path, result) {
  const lines = ["{", `  "abcjs": ${JSON.stringify(result.abcjs)},`];
  for (const key of ["error", "midiError", "warnings"]) {
    if (key in result) lines.push(`  ${JSON.stringify(key)}: ${JSON.stringify(result[key])},`);
  }
  if (result.tracks) {
    lines.push('  "tracks": [');
    result.tracks.forEach((track, t) => {
      lines.push("    [");
      track.forEach((note, i) => {
        lines.push(`      ${JSON.stringify(note)}${i + 1 < track.length ? "," : ""}`);
      });
      lines.push(`    ]${t + 1 < result.tracks.length ? "," : ""}`);
    });
    lines.push("  ],");
  }
  lines.push(`  "midi": ${JSON.stringify(result.midi ?? "")}`);
  lines.push("}");
  writeFileSync(path, lines.join("\n") + "\n");
}

const [outDir, ...files] = process.argv.slice(2);
if (!outDir || files.length === 0) {
  console.error("usage: node oracle.mjs OUT_DIR FILE.abc...");
  process.exit(2);
}
for (const file of files) {
  const stem = basename(file).replace(/\.abc$/, "");
  write(join(outDir, `${stem}.abcjs.json`), oracle(readFileSync(file, "utf8")));
}
