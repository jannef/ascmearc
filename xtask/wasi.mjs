// Runs a program for wasm32-wasip1, a crate's tests, under Node: cargo's runner (docs/dev/cli.md).
import { readFileSync } from 'node:fs';
import { dirname } from 'node:path';
import { WASI } from 'node:wasi';

const [program, ...args] = process.argv.slice(2);
// insta looks for its snapshots from here; it cannot ask cargo.
const env = { ...process.env, INSTA_WORKSPACE_ROOT: dirname(import.meta.dirname) };
const wasi = new WASI({ version: 'preview1', args: [program, ...args], env, preopens: { '/': '/' } });
const module = new WebAssembly.Module(readFileSync(program));
process.exitCode = wasi.start(new WebAssembly.Instance(module, wasi.getImportObject()));
