// Live test: a client's guide is used only for a client the user names; everything else is designed from scratch.
// Runs in its own app window (own port, settings folder and token).     node test/client-live.js
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const work = fs.mkdtempSync(path.join(os.tmpdir(), "client-live-"));
const client = new Client({ name: "client-live", version: "0" });
await client.connect(new StdioClientTransport({
  command: process.execPath, args: [path.join(ROOT, "src", "server.js")],
  env: { ...process.env, DESIGN_CANVAS_PORT: "7993", LUMEN_CONFIG_DIR: path.join(work, "settings") },
}));

let failed = 0;
const check = (cond, msg) => { console.log((cond ? "ok   " : "FAIL ") + msg); if (!cond) failed++; };
async function call(action, args) {
  const r = await client.callTool({ name: "design", arguments: { action, args } });
  const text = r.content.filter((c) => c.type === "text").map((c) => c.text).join("\n");
  if (r.isError) return { error: text };
  try { return JSON.parse(text); } catch { return text; }
}
const post = (name, extra = {}, title = "Diwali sale is here") => ({
  name, width: 1080, height: 1080, props: { fill: "#2B0A3D" },
  children: [{ type: "text", name: "Title", x: 80, y: 120, width: 700, text: title, props: { fontFamily: "Georgia", fontSize: 96, fill: "#FFD27A" } }],
  ...extra,
});
const BRAND = /palette|not a brand|no logo|casing|type-scale|aptiva|fcc/i;

try {
  // No client
  const plan = await call("plan_design", { brief: "Instagram post about our Diwali sale, purple and gold" });
  check(plan.canvas?.width === 1080 && !plan.brand && !plan.colors, `plan without a client: ${JSON.stringify(plan.canvas || plan)}`);
  await call("new_file", { name: "client live test" });
  const free = await call("create_design", post("Diwali"));
  check(/looks good/.test(free.observer), `no client: ${free.observer || JSON.stringify(free)}`);
  check(/read_skill/.test(JSON.stringify(free.copilot_hints || "")), "drew without reading a skill: reminded once");
  check(!BRAND.test(JSON.stringify(free)), "no client: no client is mentioned and no brand rule applied");
  const reviewed = await call("review_design", { id: free.design });
  check(/looks good/.test(reviewed.observer), "no client: review_design works");
  const icon = await call("place_icon", { icon: "lucide:gift", parent: free.design, x: 80, y: 800, size: 96, color: "#FFD27A" });
  check(icon.id != null, `no client: icon placed ${JSON.stringify(icon).slice(0, 100)}`);
  check(/client/.test((await call("place_logo", { parent: free.design })).error || ""), "no client: no client logo can be placed");

  // Wording given: kept word for word, client or not
  const worded = await call("create_design", post("Worded", { copy: "Diwali sale is here" }, "Hurry, Diwali sale ends"));
  check(/approved copy/.test(JSON.stringify(worded.findings)), "given wording: changed text is reported");

  // Low contrast is still caught without a client
  const dim = await call("create_design", post("Dim", { props: { fill: "#FFFFFF" }, children: [{ type: "text", name: "T", x: 80, y: 80, width: 700, text: "Hard to read", props: { fontSize: 40, fill: "#EEEEEE" } }] }));
  check(/contrast/.test(JSON.stringify(dim.findings)), "no client: unreadable text is reported");

  // A named client, by its name rather than its id
  const planned = await call("plan_design", { brief: "Diwali sale is here", design_system: "Aptiva" });
  check(planned.colors && planned.checklist?.length > 3, `client: plan uses ${planned.brand}`);
  const apt = await call("create_design", post("Aptiva post", { design_system: "Aptiva" }));
  check(/palette/.test(JSON.stringify(apt.findings)) && /font/.test(JSON.stringify(apt.findings)), `client: held to the guide, ${apt.observer || JSON.stringify(apt).slice(0, 300)}`);
  const kept = await call("review_design", { id: apt.design, keep: ["palette", "font"] });
  check(!/ (palette|font)\b/.test(JSON.stringify(kept.findings)), "client: rules the user overrides can be left out");

  // Another design in the same file, with no client: Aptiva must not follow it there
  const after = await call("create_design", post("Holiday"));
  check(/looks good/.test(after.observer) && !BRAND.test(JSON.stringify(after)), `after a client in the same file: ${after.observer}`);
  const old = await call("review_design", { id: apt.design });
  check(/palette/.test(JSON.stringify(old.findings)), "the client's own design is still held to its guide");

  // A client without a guide
  const unknown = await call("create_design", post("Zomato post", { design_system: "Zomato" }));
  check(/no guide for the client "Zomato"/.test(unknown.error || "") && /without design_system/.test(unknown.error || ""), "unknown client: says so and how to carry on");
} catch (e) {
  check(false, e.message);
} finally {
  await call("run_command", { command: "app.quit" }).catch(() => {});
  await client.close();
}
console.log(failed ? `FAILED ${failed}` : "ALL PASSED");
process.exit(failed ? 1 : 0);
