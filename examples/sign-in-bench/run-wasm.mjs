// Runs the sign-in benchmark as Wasm on V8 (the engine of Workers) with
// Node.js's WASI. Build first:
//   cargo build --release -p sign-in-bench --target wasm32-wasip1
// then, from the repository root:
//   node examples/sign-in-bench/run-wasm.mjs
import { readFile } from "node:fs/promises";
import { WASI } from "node:wasi";

const path = new URL("../../target/wasm32-wasip1/release/sign-in-bench.wasm", import.meta.url);
const wasi = new WASI({ version: "preview1", args: ["sign-in-bench"] });
const module = await WebAssembly.compile(await readFile(path));
const instance = await WebAssembly.instantiate(module, wasi.getImportObject());
wasi.start(instance);
