// Runs a wasm32-wasip1 build of an example under Node's WASI, with the current folder
// mounted as /w:  node research/tools/wasi_run.mjs <program.wasm> <args...>
// (paths in args must start with /w/). Used by research/tools/wasm_games.sh.
import { WASI } from 'node:wasi';
import { readFileSync } from 'node:fs';
const [wasm, ...args] = process.argv.slice(2);
const wasi = new WASI({ version: 'preview1', args: ['program', ...args], preopens: { '/w': process.cwd() } });
const mod = await WebAssembly.compile(readFileSync(wasm));
const inst = await WebAssembly.instantiate(mod, wasi.getImportObject());
process.exitCode = wasi.start(inst);
