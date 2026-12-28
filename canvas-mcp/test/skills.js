// The design skills reach Claude over the connection, with no app window needed.     node test/skills.js
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const client = new Client({ name: "skills", version: "0" });
await client.connect(new StdioClientTransport({ command: process.execPath, args: [path.join(ROOT, "src", "server.js")] }));
let failed = 0;
const check = (cond, msg) => { console.log((cond ? "ok   " : "FAIL ") + msg); if (!cond) failed++; };
const read = async (names) => {
  const r = await client.callTool({ name: "design", arguments: { action: "read_skill", args: names ? { names } : {} } });
  return { error: !!r.isError, text: r.content.map((c) => c.text).join("\n") };
};
const files = fs.readdirSync(path.join(ROOT, "skills")).filter((f) => f.endsWith(".md")).map((f) => f.slice(0, -3));
const told = client.getInstructions() || "";
const tool = (await client.listTools()).tools[0].description;
check(files.length > 10, `${files.length} skills in the folder`);
check(files.every((f) => told.includes(`- ${f}: `)), "Claude is told about every skill when it connects");
check(files.every((f) => tool.includes(`- ${f}: `)), "and again in the tool description");
for (const f of files) { const r = await read([f]); check(!r.error && r.text.length > 800, `read ${f} (${r.text.length} characters)`); }
const two = await read(["understand-the-brief", "Inspiration Image"]);
check(/# Understand the brief/.test(two.text) && /# Work from an inspiration image/.test(two.text), "several at once, names written loosely");
check((await read()).text.includes("logos"), "no name: the list");
const bad = await read(["nope"]);
check(bad.error && /have: understand-the-brief/.test(bad.text), "unknown name: says which exist");
console.log(`instructions ${told.length} characters, tool description ${tool.length}`);
await client.close();
console.log(failed ? `FAILED ${failed}` : "ALL PASSED");
process.exit(failed ? 1 : 0);
