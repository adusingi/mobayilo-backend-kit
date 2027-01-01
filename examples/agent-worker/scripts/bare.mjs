// Runs the last build on the local Workers runtime without `wrangler dev`, which reads the
// whole body of a request before it gives the answer of the Worker. So only here a test can
// see that an answer comes before the body. The argument is the port; it stops when its
// input closes. The database is empty.
import { createRequire } from "node:module";

const root = new URL("../", import.meta.url);
const need = createRequire(new URL("../worker-starter/package.json", root));
const { Miniflare, convertV4MiniflareOptions } = need("miniflare");
const { unstable_getMiniflareWorkerOptions: read } = need("wrangler");

const { workerOptions } = read(new URL("wrangler.jsonc", root).pathname);
const file = (type, name) => ({ type, path: new URL(`build/${name}`, root).pathname });
const miniflare = new Miniflare(
  convertV4MiniflareOptions({
    ...workerOptions,
    port: Number(process.argv[2]),
    modulesRoot: new URL("build", root).pathname,
    modules: [file("ESModule", "index.js"), file("CompiledWasm", "index_bg.wasm")],
  }),
);
await miniflare.ready;
console.log("ready");
process.stdin.resume().on("end", () => miniflare.dispose());
