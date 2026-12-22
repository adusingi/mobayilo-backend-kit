// The official MCP TypeScript client (@modelcontextprotocol/client) against
// the example server: it negotiates every mode, lists the tools, calls a
// public tool, checks that a tool error is a result with isError, and that
// a token tool without a token is refused.
//
//   node conformance/mcp_sdk.mjs http://127.0.0.1:8794
import { Client, StreamableHTTPClientTransport } from "@modelcontextprotocol/client";

const base = (process.argv[2] ?? "http://127.0.0.1:8794").replace(/\/+$/, "");
const TOOLS = ["get_item", "list_items", "list_tags", "rename_item", "save_item", "search_items"];

function check(condition, message) {
  if (!condition) throw new Error(message);
}

async function run(mode, token) {
  const client = new Client({ name: "conformance", version: "1.0.0" }, { versionNegotiation: { mode } });
  const requestInit = token ? { headers: { authorization: `Bearer ${token}` } } : undefined;
  await client.connect(new StreamableHTTPClientTransport(new URL(`${base}/mcp`), { requestInit }));
  try {
    const version = client.getNegotiatedProtocolVersion();
    const server = client.getServerVersion();
    const { tools } = await client.listTools();
    const names = tools.map((t) => t.name).sort();
    check(JSON.stringify(names) === JSON.stringify(TOOLS), `tools/list: ${names.join(", ")}`);
    const found = await client.callTool({ name: "search_items", arguments: { q: "saw" } });
    check(!found.isError && found.structuredContent?.items?.[0]?.slug === "saw", JSON.stringify(found));
    const bad = await client.callTool({ name: "get_item", arguments: { id: 99 } });
    check(bad.isError === true, "an unknown item must give isError: true");
    let refused = false;
    try {
      const saved = await client.callTool({ name: "save_item", arguments: { id: 9, slug: "plane", title: "Plane", tags: [] } });
      check(token && saved.structuredContent?.created === true, `save_item: ${JSON.stringify(saved)}`);
    } catch (error) {
      refused = true;
      check(!token, `save_item with a token failed: ${error}`);
    }
    check(refused === !token, "save_item without a token must be refused");
    console.log(`${JSON.stringify(mode)}${token ? " (token)" : ""}: protocol ${version} (era ${client.getProtocolEra()}), server ${server?.name} ${server?.version}, ${names.length} tools`);
  } finally {
    await client.close();
  }
}

try {
  // The client pins only modern revisions; check.py covers the older ones.
  for (const mode of ["auto", "legacy", { pin: "2026-07-28" }]) {
    await run(mode);
  }
  await run("auto", "test-token");
  await run("legacy", "test-token");
  console.log("OK");
} catch (error) {
  console.error(`FAIL: ${error instanceof Error ? error.stack : error}`);
  process.exit(1);
}
